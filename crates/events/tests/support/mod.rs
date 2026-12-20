use async_nats::jetstream::{
    self,
    consumer::{self, PullConsumer},
    stream::StorageType,
};
use fastgentic_events::{Journal, jetstream::Broker};
use std::{
    net::TcpListener,
    process::{Child, Command, Stdio},
    time::Duration,
};
pub struct Server {
    child: Child,
    _dir: tempfile::TempDir,
    worker: async_nats::Client,
    pub client: async_nats::Client,
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Server {
    pub async fn start(j: &Journal) -> Self {
        let binding = j.binding();
        let stream = binding.stream;
        let consumer = binding.consumer;
        let subject = binding.subject;
        let dir = tempfile::tempdir().unwrap();
        let socket = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = socket.local_addr().unwrap();
        let mut bytes = [0; 24];
        getrandom::fill(&mut bytes).unwrap();
        let token = hex::encode(bytes);
        getrandom::fill(&mut bytes).unwrap();
        let admin = hex::encode(bytes);
        let config = dir.path().join("test.conf");
        std::fs::write(
            &config,
            format!(
                r#"listen: "{address}"
max_payload: 8192
jetstream {{store_dir:"{}",max_file_store: 16MB,max_memory_store: 8MB}}
accounts {{
 TEST {{ jetstream: enabled, users: [
 {{user:"setup",password:"{admin}"}},
 {{user:"worker",password:"{token}",permissions:{{
   publish:["{subject}","$JS.API.STREAM.INFO.{stream}","$JS.API.CONSUMER.INFO.{stream}.{consumer}","$JS.API.CONSUMER.MSG.NEXT.{stream}.{consumer}","$JS.ACK.{stream}.{consumer}.>"]
   subscribe:["_INBOX.>"]
 }}}}
 ] }}
}}
"#,
                dir.path().join("js").display()
            ),
        )
        .unwrap();
        drop(socket);
        let mut child = Command::new("nats-server")
            .arg("-c")
            .arg(config)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        for _ in 0..50 {
            tokio::time::sleep(Duration::from_millis(40)).await;
            if child.try_wait().unwrap().is_some() {
                panic!("disposable broker not ready")
            }
            if let Ok(client) =
                async_nats::ConnectOptions::with_user_and_password("setup".into(), admin.clone())
                    .connect(address.to_string())
                    .await
            {
                let worker = async_nats::ConnectOptions::with_user_and_password(
                    "worker".into(),
                    token.clone(),
                )
                .connect(address.to_string())
                .await
                .unwrap();
                return Self {
                    worker,
                    child,
                    _dir: dir,
                    client,
                };
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        panic!("broker timed out")
    }
    pub async fn bind(&self, j: &Journal) -> Broker {
        let binding = j.binding();
        let stream = jetstream::new(self.client.clone())
            .create_stream(jetstream::stream::Config {
                name: binding.stream,
                subjects: vec![binding.subject.clone()],
                storage: StorageType::File,
                max_bytes: 4 << 20,
                max_message_size: 1024,
                ..Default::default()
            })
            .await
            .unwrap();
        let _: PullConsumer = stream
            .create_consumer(consumer::pull::Config {
                durable_name: Some(binding.consumer),
                ack_policy: consumer::AckPolicy::Explicit,
                ack_wait: Duration::from_millis(500),
                filter_subject: binding.subject,
                max_ack_pending: 16,
                ..Default::default()
            })
            .await
            .unwrap();
        Broker::bind(self.worker.clone(), j).await.unwrap()
    }
}
