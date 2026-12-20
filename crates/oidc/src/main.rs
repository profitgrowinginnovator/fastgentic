//! Interactive operator check. Device credentials stay in process memory.
use fastgentic_oidc::client::Login;
use std::{
    io::{IsTerminal, Write},
    time::Duration,
};
use url::Url;
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), &'static str> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [issuer, client, gateway] = args.as_slice() else {
        return Err("usage: fastgentic-oidc ISSUER CLIENT_ID GATEWAY_URL");
    };
    if !std::io::stderr().is_terminal() {
        return Err("device sign-in requires an interactive terminal");
    }
    // Use the controlling console directly. Never put a pairing code on
    // stdout or stderr, which may be copied to an operator log.
    let mut console = std::fs::OpenOptions::new()
        .read(cfg!(windows)) // GetConsoleMode requires read access on CONOUT$
        .write(true)
        .open(if cfg!(windows) { "CONOUT$" } else { "/dev/tty" })
        .ok()
        .filter(|file| file.is_terminal())
        .ok_or("interactive console unavailable")?;
    let mut target = Url::parse(gateway).map_err(|_| "invalid gateway")?;
    if target.scheme() != "https"
        || !target.username().is_empty()
        || target.password().is_some()
        || target.query().is_some()
        || target.fragment().is_some()
    {
        return Err("expected HTTPS gateway origin");
    }
    target.set_path("/capabilities");
    let login = Login::discover(issuer, client)
        .await
        .ok_or("issuer discovery failed")?;
    let session = login
        .try_device(
            &["openid".into(), "profile".into(), "groups".into()],
            |uri, code| {
                for part in ["Open ", uri, " and enter ", code, "\n"] {
                    console.write_all(part.as_bytes()).ok()?;
                }
                console.flush().ok()
            },
        )
        .await
        .ok_or("device login unavailable or denied")?;
    let result = async {
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|_| "transport unavailable")?;
        let response = client
            .get(target)
            .bearer_auth(session.access().ok_or("expired session")?)
            .send()
            .await
            .map_err(|_| "gateway unavailable")?;
        if !response.status().is_success() {
            return Err("gateway denied access");
        }
        println!("Gateway accepted the device session.");
        Ok(())
    }
    .await;
    if !session.logout().await {
        eprintln!("Local session cleared. Provider revocation was not confirmed.")
    }
    result
}
