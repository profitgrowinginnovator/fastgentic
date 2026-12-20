//! Generic bounded HTTP transport under Rig's actual provider wires.
use bytes::Bytes;
use rig_core::{
    http_client::{
        self as http, Error, HttpClientExt, LazyBody, MultipartForm, Request, Response,
        StreamingResponse,
    },
    wasm_compat::WasmCompatSend,
};
use rig_reqwest::reqwest::Client;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
pub const BODY_LIMIT: usize = 1024 * 1024;
#[cfg(test)]
#[path = "native_transport_tests.rs"]
mod tests;
#[derive(Clone)]
pub struct BoundedTransport {
    pub client: Client,
    pub exceeded: Arc<AtomicBool>,
    pub attempted: Option<Arc<AtomicBool>>,
}
fn unavailable(message: &'static str) -> Error {
    #[cfg(feature = "decision-models")]
    return Error::permanent(std::io::Error::other(message));
    #[cfg(not(feature = "decision-models"))]
    Error::instance(std::io::Error::other(message))
}
#[cfg(not(feature = "decision-models"))]
impl HttpClientExt for BoundedTransport {
    fn send<T, U>(
        &self,
        request: Request<T>,
    ) -> impl Future<Output = http::Result<Response<LazyBody<U>>>> + WasmCompatSend + 'static
    where
        T: Into<Bytes> + WasmCompatSend,
        U: From<Bytes> + WasmCompatSend + 'static,
    {
        self.unary(request)
    }
    fn send_multipart<U>(
        &self,
        _: Request<MultipartForm>,
    ) -> impl Future<Output = http::Result<Response<LazyBody<U>>>> + WasmCompatSend + 'static
    where
        U: From<Bytes> + WasmCompatSend + 'static,
    {
        std::future::ready(Err(unavailable(
            "this chat transport does not advertise multipart operations",
        )))
    }
    fn send_streaming<T>(
        &self,
        request: Request<T>,
    ) -> impl Future<Output = http::Result<StreamingResponse>> + WasmCompatSend
    where
        T: Into<Bytes> + WasmCompatSend,
    {
        self.streaming(request)
    }
}
#[cfg(feature = "decision-models")]
impl HttpClientExt for BoundedTransport {
    fn send(
        &self,
        request: Request<Bytes>,
    ) -> impl Future<Output = http::Result<Response<LazyBody>>> + WasmCompatSend + 'static {
        self.unary::<_, Bytes>(request)
    }
    fn send_multipart(
        &self,
        _: Request<MultipartForm>,
    ) -> impl Future<Output = http::Result<Response<LazyBody>>> + WasmCompatSend + 'static {
        std::future::ready(Err(unavailable("multipart unsupported")))
    }
    fn send_streaming(
        &self,
        request: Request<Bytes>,
    ) -> impl Future<Output = http::Result<StreamingResponse>> + WasmCompatSend {
        self.streaming(request)
    }
}
type ReplyBody<U> = std::pin::Pin<Box<dyn Future<Output = http::Result<U>> + Send>>;
impl BoundedTransport {
    fn unary<T, U>(
        &self,
        request: Request<T>,
    ) -> impl Future<Output = http::Result<Response<ReplyBody<U>>>> + WasmCompatSend + 'static
    where
        T: Into<Bytes> + WasmCompatSend,
        U: From<Bytes> + WasmCompatSend + 'static,
    {
        let (parts, body) = request.into_parts();
        let body: Bytes = body.into();
        let this = self.clone();
        async move {
            if body.len() > BODY_LIMIT {
                this.exceeded.store(true, Ordering::SeqCst);
                return Err(unavailable("model request exceeds its byte budget"));
            }
            let request = this
                .client
                .request(parts.method, parts.uri.to_string())
                .headers(parts.headers)
                .body(body)
                .build()
                .map_err(|_| unavailable("model transport failed"))?;
            if let Some(attempted) = &this.attempted {
                attempted.store(true, Ordering::SeqCst);
            }
            let mut response = this
                .client
                .execute(request)
                .await
                .map_err(|_| unavailable("model transport failed"))?;
            if response
                .content_length()
                .is_some_and(|size| size > BODY_LIMIT as u64)
            {
                this.exceeded.store(true, Ordering::SeqCst);
                return Err(unavailable("model response exceeds its byte budget"));
            }
            let status = response.status();
            let headers = response.headers().clone();
            let mut data = Vec::new();
            while let Some(chunk) = response
                .chunk()
                .await
                .map_err(|_| unavailable("model transport failed"))?
            {
                if data.len().saturating_add(chunk.len()) > BODY_LIMIT {
                    this.exceeded.store(true, Ordering::SeqCst);
                    return Err(unavailable("model response exceeds its byte budget"));
                }
                data.extend_from_slice(&chunk);
            }
            if !status.is_success() {
                return Err(Error::non_success_with_details(
                    status,
                    headers,
                    "model endpoint rejected the request".into(),
                ));
            }
            let body: ReplyBody<U> = Box::pin(async move { Ok(U::from(Bytes::from(data))) });
            let mut result = Response::new(body);
            *result.status_mut() = status;
            *result.headers_mut() = headers;
            Ok(result)
        }
    }
    fn streaming<T>(
        &self,
        request: Request<T>,
    ) -> impl Future<Output = http::Result<StreamingResponse>> + WasmCompatSend
    where
        T: Into<Bytes> + WasmCompatSend,
    {
        let (parts, body) = request.into_parts();
        let body: Bytes = body.into();
        let this = self.clone();
        async move {
            if body.len() > BODY_LIMIT {
                this.exceeded.store(true, Ordering::SeqCst);
                return Err(unavailable("model request exceeds its byte budget"));
            }
            let request = this
                .client
                .request(parts.method, parts.uri.to_string())
                .headers(parts.headers)
                .body(body)
                .build()
                .map_err(|_| unavailable("model transport failed"))?;
            if let Some(attempted) = &this.attempted {
                attempted.store(true, Ordering::SeqCst);
            }
            let response = this
                .client
                .execute(request)
                .await
                .map_err(|_| unavailable("model transport failed"))?;
            if response
                .content_length()
                .is_some_and(|size| size > BODY_LIMIT as u64)
            {
                this.exceeded.store(true, Ordering::SeqCst);
                return Err(unavailable("model response exceeds its byte budget"));
            }
            let status = response.status();
            let headers = response.headers().clone();
            if !status.is_success() {
                return Err(Error::non_success_with_details(
                    status,
                    headers,
                    "model endpoint rejected the request".into(),
                ));
            }
            // Pull one HTTP chunk per consumer poll. No producer task, queue,
            // unbounded collect, reconnect or automatic request retry.
            let exceeded = this.exceeded;
            let chunks = futures_util::stream::try_unfold(
                (response, 0usize),
                move |(mut response, total)| {
                    let exceeded = exceeded.clone();
                    async move {
                        let Some(chunk) = response
                            .chunk()
                            .await
                            .map_err(|_| unavailable("model transport failed"))?
                        else {
                            return Ok(None);
                        };
                        let total = total.saturating_add(chunk.len());
                        if total > BODY_LIMIT {
                            exceeded.store(true, Ordering::SeqCst);
                            return Err(unavailable("model response exceeds its byte budget"));
                        }
                        Ok(Some((chunk, (response, total))))
                    }
                },
            );
            let body: http::BoxedStream = Box::pin(chunks);
            let mut result = Response::new(body);
            *result.status_mut() = status;
            *result.headers_mut() = headers;
            Ok(result)
        }
    }
}
