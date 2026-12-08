//! Local integration fixture transport. Injects only the generated test CA.
//! This is not a production provider or a replacement certificate verifier.
use http_body_util::BodyExt;
use std::{future::Future, sync::Arc, time::Duration};
use wasmtime_wasi_http::{Error, RequestOptions, WasiBody, WasiHttpHooks};

pub struct Hooks {
    pub port: u16,
    pub roots: rustls::RootCertStore,
    pub allowed: bool,
}
impl WasiHttpHooks for Hooks {
    fn send_request(
        &mut self,
        mut request: http::Request<WasiBody>,
        _options: Option<RequestOptions>,
        _completion: Box<dyn Future<Output = Result<(), Error>> + Send>,
    ) -> Box<
        dyn Future<
                Output = Result<
                    (
                        http::Response<WasiBody>,
                        Box<dyn Future<Output = Result<(), Error>> + Send>,
                    ),
                    Error,
                >,
            > + Send,
    > {
        let port = self.port;
        let roots = self.roots.clone();
        let allowed = self.allowed;
        Box::new(async move {
            let authority = request
                .uri()
                .authority()
                .ok_or(Error::HttpRequestUriInvalid)?;
            if !allowed
                || authority.port_u16() != Some(port)
                || !["localhost", "127.0.0.1"].contains(&authority.host())
            {
                return Err(Error::HttpRequestDenied);
            }
            let domain = rustls::pki_types::ServerName::try_from(authority.host().to_owned())
                .map_err(Error::InvalidDnsNameError)?;
            let config = rustls::ClientConfig::builder()
                .with_root_certificates(roots)
                .with_no_client_auth();
            tokio::time::timeout(Duration::from_secs(2), async {
                let tcp = tokio::net::TcpStream::connect(("127.0.0.1", port))
                    .await
                    .map_err(Error::Connect)?;
                let tls = tokio_rustls::TlsConnector::from(Arc::new(config))
                    .connect(domain, tcp)
                    .await
                    .map_err(Error::Tls)?;
                *request.uri_mut() = http::Uri::from_static("/");
                let (mut sender, connection) =
                    hyper::client::conn::http1::handshake(hyper_util::rt::TokioIo::new(tls))
                        .await?;
                let task = tokio::spawn(connection);
                let abort = super::AbortChild(task.abort_handle());
                let response = sender.send_request(request).await?;
                let io: Box<dyn Future<Output = Result<(), Error>> + Send> = Box::new(async move {
                    let _abort_on_drop = abort;
                    task.await
                        .map_err(|_| Error::ConnectionTerminated)?
                        .map_err(Error::from)
                });
                Ok((
                    response.map(|body| body.map_err(Error::from).boxed_unsync()),
                    io,
                ))
            })
            .await
            .map_err(|_| Error::ConnectionTimeout)?
        })
    }
}
