use super::*;
use futures_util::StreamExt;
use rig_core::{
    completion::{CompletionRequest, message::StopReason},
    providers::{ollama::OllamaConfig, openai::OpenAIConfig},
    streaming::{Item, StreamEvent},
};
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

async fn request(stream: &mut TcpStream) {
    let mut bytes = Vec::new();
    while !bytes.ends_with(b"\r\n\r\n") {
        bytes.push(stream.read_u8().await.unwrap());
        assert!(bytes.len() <= 8192);
    }
    let headers = std::str::from_utf8(&bytes).unwrap().to_ascii_lowercase();
    let length = headers
        .lines()
        .find_map(|line| line.strip_prefix("content-length: "))
        .unwrap_or("0")
        .parse::<usize>()
        .unwrap();
    assert!(length <= 65536);
    let mut body = vec![0; length];
    stream.read_exact(&mut body).await.unwrap();
    if !body.is_empty() {
        let value: rig_core::serde_json::Value = rig_core::serde_json::from_slice(&body).unwrap();
        assert_eq!(value["stream"], true);
        assert_eq!(value["model"], "stream-fixture");
        assert_eq!(value["max_tokens"], 64);
    }
}
fn transport() -> BoundedTransport {
    BoundedTransport {
        client: Client::builder()
            .no_proxy()
            .redirect(rig_reqwest::reqwest::redirect::Policy::none())
            .retry(rig_reqwest::reqwest::retry::never())
            .connect_timeout(Duration::from_secs(2))
            .build()
            .unwrap(),
        exceeded: Arc::new(AtomicBool::new(false)),
        attempted: None,
    }
}
fn chunk(text: &str, finish: Option<&str>) -> String {
    let value = rig_core::serde_json::json!({"id":"stream-fixture","object":"chat.completion.chunk","created":1,"model":"stream-fixture","choices":[{"index":0,"delta":{"content":text},"finish_reason":finish}],"usage":{"prompt_tokens":3,"completion_tokens":2,"total_tokens":5}});
    format!("data: {value}\n\n")
}

#[tokio::test]
async fn invalid_request_builds_never_mark_an_inference_attempt() {
    for streaming in [false, true] {
        let attempted = Arc::new(AtomicBool::new(false));
        let mut transport = transport();
        transport.attempted = Some(attempted.clone());
        let request = Request::builder()
            .method("POST")
            .uri("/relative")
            .body(Bytes::new())
            .unwrap();
        let rejected = if streaming {
            transport.send_streaming(request).await.is_err()
        } else {
            #[cfg(feature = "decision-models")]
            let result = transport.send(request).await;
            #[cfg(not(feature = "decision-models"))]
            let result = transport.send::<_, Bytes>(request).await;
            result.is_err()
        };
        assert!(rejected);
        assert!(!attempted.load(Ordering::SeqCst));
    }
}

#[tokio::test]
async fn actual_rig_streams_are_incremental_cancel_and_refuse_truncated_success() {
    for ollama in [false, true] {
        // complete, cancelled by the consumer, then truncated after partial text.
        for scenario in 0..3 {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let (release, wait) = tokio::sync::oneshot::channel();
            let server = tokio::spawn(async move {
                tokio::time::timeout(Duration::from_secs(5),async move {
                    let (mut socket,_)=listener.accept().await.unwrap();
                    request(&mut socket).await;
                    socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n").await.unwrap();
                    socket.write_all(chunk("first",None).as_bytes()).await.unwrap();
                    wait.await.unwrap();
                    if scenario==1 {
                        let mut byte=[0];
                        let closed=socket.read(&mut byte).await;
                        assert!(matches!(closed,Ok(0)) || matches!(closed,Err(ref error) if matches!(error.kind(),std::io::ErrorKind::ConnectionReset|std::io::ErrorKind::BrokenPipe)));
                    } else if scenario==0 {
                        socket.write_all(chunk(" second",None).as_bytes()).await.unwrap();
                        socket.write_all(chunk("",Some("stop")).as_bytes()).await.unwrap();
                        socket.write_all(b"data: [DONE]\n\n").await.unwrap();
                    }
                }).await.unwrap();
            });
            let model = if ollama {
                OllamaConfig::new()
                    .with_base_url(format!("http://{address}"))
                    .connect(transport())
                    .completion("stream-fixture")
            } else {
                let mut config = OpenAIConfig::new("");
                config.base_url = format!("http://{address}/v1");
                config.connect(transport()).chat("stream-fixture")
            };
            let mut stream = model
                .stream(CompletionRequest::new("stream fixture").max_tokens(64))
                .unwrap();
            // The server cannot finish until this first real Rig fragment arrives.
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    if let Item::Event(StreamEvent::Text { text, .. }) =
                        stream.next().await.unwrap().unwrap()
                    {
                        assert_eq!(text, "first");
                        break;
                    }
                }
            })
            .await
            .unwrap();
            if scenario == 1 {
                drop(stream);
                release.send(()).unwrap();
            } else {
                release.send(()).unwrap();
                let result = tokio::time::timeout(Duration::from_secs(3), stream.finish())
                    .await
                    .unwrap();
                if scenario == 0 {
                    let response = result.unwrap();
                    assert_eq!(response.text(), "first second");
                    assert_eq!(response.stop(), StopReason::Stop);
                    assert_eq!(response.usage.input_tokens, Some(3));
                } else {
                    assert!(
                        result.is_err() || result.unwrap().stop() != StopReason::Stop,
                        "truncated model stream cannot be completed"
                    );
                }
            }
            server.await.unwrap();
        }
    }
}

#[tokio::test]
async fn streaming_transport_bounds_declared_and_actual_bytes_before_delivery() {
    for declared in [true, false] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            tokio::time::timeout(Duration::from_secs(5), async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                request(&mut socket).await;
                let length = if declared {
                    format!("Content-Length: {}\r\n", BODY_LIMIT + 1)
                } else {
                    String::new()
                };
                socket
                    .write_all(
                        format!("HTTP/1.1 200 OK\r\n{length}Connection: close\r\n\r\n").as_bytes(),
                    )
                    .await
                    .unwrap();
                if !declared && let Err(error) = socket.write_all(&vec![b'x'; BODY_LIMIT + 1]).await
                {
                    assert!(matches!(
                        error.kind(),
                        std::io::ErrorKind::BrokenPipe | std::io::ErrorKind::ConnectionReset
                    ));
                }
            })
            .await
            .unwrap();
        });
        let transport = transport();
        let response = transport
            .send_streaming(
                Request::builder()
                    .method("POST")
                    .uri(format!("http://{address}"))
                    .body(Bytes::new())
                    .unwrap(),
            )
            .await;
        if declared {
            assert!(response.is_err());
        } else {
            let mut body = response.unwrap().into_body();
            let mut delivered = 0;
            let mut refused = false;
            while let Some(next) = body.next().await {
                match next {
                    Ok(bytes) => {
                        delivered += bytes.len();
                        assert!(delivered <= BODY_LIMIT);
                    }
                    Err(_) => {
                        refused = true;
                        break;
                    }
                }
            }
            assert!(refused);
        }
        assert!(transport.exceeded.load(Ordering::SeqCst));
        server.await.unwrap();
    }
    let transport = transport();
    let result = transport
        .send_streaming(
            Request::builder()
                .uri("http://127.0.0.1:9")
                .body(Bytes::from(vec![0; BODY_LIMIT + 1]))
                .unwrap(),
        )
        .await;
    assert!(result.is_err() && transport.exceeded.load(Ordering::SeqCst));
}
