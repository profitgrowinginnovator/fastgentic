//! A scoped durable pull consumer. Only journal references cross the broker.
//! Provision the stream and account separately, never from application JSON.
use super::*;
use async_nats::jetstream::{
    self, AckKind,
    consumer::{AckPolicy, PullConsumer},
    message::PublishMessage,
    stream::StorageType,
};
use futures_util::StreamExt;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub struct Binding {
    pub stream: String,
    pub subject: String,
    pub consumer: String,
}
impl Journal {
    pub fn binding(&self) -> Binding {
        let token = hash(format!("{}:{}", self.tenant, self.name));
        Binding {
            stream: format!("FG_{token}"),
            subject: format!("fg.events.{token}"),
            consumer: format!("fg_{token}"),
        }
    }
}
pub struct Broker {
    js: jetstream::Context,
    binding: Binding,
    consumer: PullConsumer,
}
fn transport<E>(_: E) -> Error {
    Error::Transport
}
impl Broker {
    pub async fn bind(client: async_nats::Client, journal: &Journal) -> Result<Self> {
        let js = jetstream::new(client);
        let binding = journal.binding();
        let stream = js.get_stream(&binding.stream).await.map_err(transport)?;
        let settings = &stream.cached_info().config;
        if settings.subjects != [binding.subject.clone()] || settings.storage != StorageType::File {
            return Err(Error::Denied);
        }
        let consumer: PullConsumer = stream
            .get_consumer(&binding.consumer)
            .await
            .map_err(transport)?;
        let c = &consumer.cached_info().config;
        if c.durable_name.as_deref() != Some(&binding.consumer)
            || c.filter_subject != binding.subject
            || c.ack_policy != AckPolicy::Explicit
            || c.deliver_subject.is_some()
            || !(1..=256).contains(&c.max_ack_pending)
            || c.ack_wait.is_zero()
            || c.max_deliver > 0
        {
            return Err(Error::Denied);
        }
        Ok(Self {
            js,
            binding,
            consumer,
        })
    }
    pub async fn publish(&self, journal: &mut Journal) -> Result<bool> {
        if self.binding != journal.binding() {
            return Err(Error::Denied);
        }
        let Some(id) = journal.pending()? else {
            return Ok(false);
        };
        let message = PublishMessage::build()
            .payload(id.clone().into())
            .expected_stream(&self.binding.stream)
            .message_id(&id);
        let ack = self
            .js
            .send_publish(self.binding.subject.clone(), message)
            .await
            .map_err(transport)?
            .await
            .map_err(transport)?;
        if ack.stream != self.binding.stream {
            return Err(Error::Transport);
        }
        // A lost publish acknowledgement can repeat the notification. An existing
        // inbox row always wins, even after the broker's dedup window expires.
        journal.db.execute("UPDATE deliveries SET state='sent',due=? WHERE id=? AND name=? AND state IN ('outbox','sent')",params![now()?+30000,id,journal.name])?;
        Ok(true)
    }
    pub async fn receive(&self, journal: &mut Journal) -> Result<bool> {
        if self.binding != journal.binding() {
            return Err(Error::Denied);
        }
        let mut batch = self
            .consumer
            .fetch()
            .max_messages(1)
            .expires(Duration::from_secs(2))
            .messages()
            .await
            .map_err(transport)?;
        let Some(message) = batch.next().await else {
            return Ok(false);
        };
        let message = message.map_err(transport)?;
        let id = std::str::from_utf8(&message.payload).unwrap_or("");
        let disposition = if message.subject.as_str() == self.binding.subject {
            journal.receive(id)
        } else {
            Err(Error::Denied)
        };
        match disposition {
            Ok(added) => {
                message.double_ack().await.map_err(transport)?;
                Ok(added)
            }
            Err(Error::Denied | Error::Invalid) => {
                audit(
                    &journal.db,
                    &journal.name,
                    &hash(&message.payload),
                    "quarantine",
                    "transport",
                )?;
                message
                    .double_ack_with(AckKind::Term)
                    .await
                    .map_err(transport)?;
                Err(Error::Denied)
            }
            Err(e) => Err(e),
        }
    }
}
