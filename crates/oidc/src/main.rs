//! Interactive operator check. Device credentials stay in process memory.
use fastgentic_oidc::client::Login;
use std::{io::IsTerminal, time::Duration};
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
        .device(
            &["openid".into(), "profile".into(), "groups".into()],
            |uri, code| eprintln!("Open {uri} and enter {code}"),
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
