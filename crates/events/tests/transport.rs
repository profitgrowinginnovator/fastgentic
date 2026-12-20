#![cfg(feature = "jetstream")]
mod support;
use ed25519_dalek::{Signer, SigningKey};
use fastgentic_events::{Admission, Error, Journal};
use futures_util::StreamExt;
use serde_json::{Value, json};
use std::time::Duration;
#[tokio::test]
#[ignore = "requires local nats-server and loopback"]
async fn redelivery() {
    let dir = tempfile::tempdir().unwrap();
    let key = SigningKey::from_bytes(&[55; 32]);
    let mut bus = Journal::open(
        &dir.path().join("journal"),
        "local",
        "journeys",
        key.verifying_key(),
    )
    .unwrap();
    let mut plan: Value = serde_json::from_str(include_str!("travel/subscription.json")).unwrap();
    plan["digest"] = json!("a".repeat(64));
    plan["webhook_public_key"] = json!(hex::encode(key.verifying_key().as_bytes()));
    let sign = |domain: &[u8], body: &[u8]| key.sign(&[domain, body].concat()).to_bytes();
    let raw = serde_json::to_vec(&plan).unwrap();
    bus.install(&raw, &sign(b"fastgentic.subscription.v1\0", &raw))
        .unwrap();
    let body=serde_json::to_vec(&json!({"specversion":"1.0","id":"abc","source":"urn:operator:rail","subject":"sale","tenant":"local","time":"2026-12-20T09:00:00Z","dataschema":"urn:travel:disruption:1","type":"travel.disruption","correlation":"journey-1","data":{"reference":"abc","service":"FG101","request":"Evening","confirmed":true}})).unwrap();
    let Admission::Queued(id) = bus
        .webhook(&body, &sign(b"fastgentic.webhook.v1\0", &body))
        .unwrap()
    else {
        panic!()
    };
    let server = support::Server::start(&bus).await;
    let broker = server.bind(&bus).await;
    let binding = bus.binding();
    let js = async_nats::jetstream::new(server.client.clone());
    let stream = js.get_stream(&binding.stream).await.unwrap();
    let consumer: async_nats::jetstream::consumer::PullConsumer =
        stream.get_consumer(&binding.consumer).await.unwrap();
    // Simulate a crash after server acceptance, before the sender records its ack.
    let msg = async_nats::jetstream::message::PublishMessage::build()
        .message_id(&id)
        .payload(id.clone().into());
    js.send_publish(binding.subject.clone(), msg)
        .await
        .unwrap()
        .await
        .unwrap();
    drop(bus);
    let reopen = || {
        Journal::open(
            &dir.path().join("journal"),
            "local",
            "journeys",
            key.verifying_key(),
        )
        .unwrap()
    };
    let mut bus = reopen();
    assert!(broker.publish(&mut bus).await.unwrap());
    let mut batch = consumer.fetch().max_messages(1).messages().await.unwrap();
    let message = batch.next().await.unwrap().unwrap();
    assert_eq!(message.payload.as_ref(), id.as_bytes());
    drop(message);
    drop(batch);
    tokio::time::sleep(Duration::from_millis(650)).await;
    assert!(broker.receive(&mut bus).await.unwrap());
    // A notification repeated after the committed inbox survives a restart.
    drop(bus);
    let mut bus = reopen();
    js.publish(binding.subject.clone(), id.clone().into())
        .await
        .unwrap()
        .await
        .unwrap();
    assert!(!broker.receive(&mut bus).await.unwrap());
    // Crash after inbox commit but before broker ack. The local transfer
    // commits the same receive transaction while the pull remains outstanding.
    let mut event: Value = serde_json::from_slice(&body).unwrap();
    event["id"] = json!("ack-lost");
    let body = serde_json::to_vec(&event).unwrap();
    let Admission::Queued(next) = bus
        .webhook(&body, &sign(b"fastgentic.webhook.v1\0", &body))
        .unwrap()
    else {
        panic!()
    };
    js.publish(binding.subject.clone(), next.clone().into())
        .await
        .unwrap()
        .await
        .unwrap();
    let mut batch = consumer.fetch().max_messages(1).messages().await.unwrap();
    let message = batch.next().await.unwrap().unwrap();
    assert_eq!(message.payload.as_ref(), next.as_bytes());
    assert!(bus.transfer_local().unwrap());
    drop(bus);
    drop(message);
    drop(batch);
    tokio::time::sleep(Duration::from_millis(650)).await;
    let mut bus = reopen();
    assert!(!broker.receive(&mut bus).await.unwrap());
    let mut consumer = consumer;
    assert_eq!(consumer.info().await.unwrap().num_ack_pending, 0);
    js.publish(binding.subject, "poison".into())
        .await
        .unwrap()
        .await
        .unwrap();
    assert!(matches!(broker.receive(&mut bus).await, Err(Error::Denied)));
}
