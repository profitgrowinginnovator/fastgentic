use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
wit_bindgen::generate!({ path: "../wit", world: "producer" });
static SENT: AtomicU32 = AtomicU32::new(0);
static ACTIVE: AtomicU32 = AtomicU32::new(0);
static MARK: AtomicU32 = AtomicU32::new(0);
struct Producer;
struct Token(u32);
impl exports::fastgentic::probe::echo::GuestToken for Token {
    fn new(value: u32) -> Self {
        Self(value)
    }
    fn get(&self) -> u32 {
        self.0
    }
}
struct Active;
impl Drop for Active {
    fn drop(&mut self) {
        ACTIVE.fetch_sub(1, SeqCst);
    }
}
impl exports::fastgentic::probe::echo::Guest for Producer {
    type Token = Token;
    async fn exchange(payload: Vec<u8>) -> Vec<u8> {
        payload
    }
    async fn source(
        count: u32,
    ) -> (
        wit_bindgen::StreamReader<u8>,
        wit_bindgen::FutureReader<u32>,
    ) {
        assert!(count <= 100_000);
        SENT.store(0, SeqCst);
        ACTIVE.fetch_add(1, SeqCst);
        let (mut writer, reader) = wit_stream::new::<u8>();
        let (done, result) = wit_future::new(|| 0u32);
        wit_bindgen::spawn_local(async move {
            let active = Active;
            let mut sent = 0;
            for i in 0..count {
                if writer.write_one((i % 256) as u8).await.is_some() {
                    break;
                }
                sent += 1;
                SENT.store(sent, SeqCst);
            }
            drop(writer);
            drop(active);
            let _ = done.write(sent).await;
        });
        (reader, result)
    }
    fn stats() -> (u32, u32) {
        (SENT.load(SeqCst), ACTIVE.load(SeqCst))
    }
    fn mark(value: u32) -> u32 {
        MARK.swap(value, SeqCst)
    }
    fn allocate(bytes: u32) -> u32 {
        let data = vec![7u8; bytes as usize];
        data.iter().map(|b| *b as u32).sum()
    }
}
export!(Producer);
fn main() {}
