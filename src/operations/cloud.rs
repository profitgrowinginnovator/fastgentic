//! Operator-side Google Cloud control plane. No credentials enter a guest or release.
use super::*;
use google_cloud_auth::credentials::{Builder, CacheableResource};
use reqwest::{Client, Method, redirect::Policy};

fn segment<'a>(option: &'a Option<String>, profile: &'a Value, key: &str) -> Result<&'a str> {
    option
        .as_deref()
        .or_else(|| profile[key].as_str())
        .filter(|s| {
            (3..=63).contains(&s.len())
                && s.as_bytes()[0].is_ascii_lowercase()
                && s.as_bytes()[s.len() - 1].is_ascii_alphanumeric()
                && s.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
        .ok_or_else(|| format!("set an explicit GCP {key}").into())
}

struct Api {
    http: Client,
    credentials: google_cloud_auth::credentials::Credentials,
}
impl Api {
    fn new(project: &str) -> Result<Self> {
        if std::env::var_os("GOOGLE_EXTERNAL_ACCOUNT_ALLOW_EXECUTABLES").is_some_and(|v| v == "1") {
            return Err(
                "disable executable-sourced Google credentials for Fastgentic cloud operations"
                    .into(),
            );
        }
        #[allow(deprecated)] // Match the TLS provider used by the qualified workspace.
        let _ = rustls::crypto::ring::default_provider().install_default();
        Ok(Self {
            http: Client::builder()
                .https_only(true)
                .redirect(Policy::none())
                .timeout(Duration::from_secs(45))
                .build()?,
            credentials: Builder::default()
                .with_quota_project_id(project)
                .build()
                .map_err(
                    |_| "configure Google Application Default Credentials for cloud operations",
                )?,
        })
    }
    async fn request(&self, method: Method, url: String, body: Option<Value>) -> Result<Value> {
        let CacheableResource::New { data: headers, .. } = tokio::time::timeout(
            Duration::from_secs(30),
            self.credentials.headers(http::Extensions::new()),
        )
        .await?
        .map_err(|_| "Google authentication failed; verify Application Default Credentials")?
        else {
            return Err("Google authentication returned no credentials".into());
        };
        let mut request = self.http.request(method, url).headers(headers);
        if let Some(value) = body {
            request = request.json(&value);
        }
        let mut response = request.send().await?;
        if !response.status().is_success() {
            return Err(format!("Google control plane returned HTTP {}", response.status()).into());
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if bytes.len() + chunk.len() > 2 << 20 {
                return Err("oversized Google response".into());
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(serde_json::from_slice(&bytes)?)
    }
}

pub(super) async fn observe(options: &crate::Cloud, g: &Value, logs: bool) -> Result<Value> {
    if options.target != "gcp" {
        return Err("expected target gcp".into());
    }
    let project = segment(&options.project, g, "project")?;
    let region = segment(&options.region, g, "region")?;
    let service = segment(&options.service, g, "service")?;
    let api = Api::new(project)?;
    if logs {
        let filter = format!(
            r#"resource.type="cloud_run_revision" AND resource.labels.service_name="{service}" AND resource.labels.location="{region}""#
        );
        let result=api.request(Method::POST,"https://logging.googleapis.com/v2/entries:list?fields=entries(timestamp,severity,resource/labels/revision_name,httpRequest/status)".into(),
            Some(json!({"resourceNames":[format!("projects/{project}")],"filter":filter,"pageSize":100,"orderBy":"timestamp desc"}))).await?;
        return Ok(result.get("entries").cloned().unwrap_or_else(|| json!([])));
    }
    let service=api.request(Method::GET,format!("https://run.googleapis.com/v2/projects/{project}/locations/{region}/services/{service}"),None).await?;
    Ok(
        json!({"endpoint":service["uri"],"revision":service["latestReadyRevision"].as_str().and_then(|n|n.rsplit('/').next()),"ready":service["terminalCondition"]["state"]=="CONDITION_SUCCEEDED"}),
    )
}

fn owned_revision(service: &str, revision: &str) -> bool {
    revision
        .strip_prefix(service)
        .and_then(|s| s.strip_prefix('-'))
        .is_some_and(|suffix| {
            (1..=50).contains(&suffix.len())
                && suffix
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

pub(super) async fn rollback(
    options: &crate::Cloud,
    g: &Value,
    revision: &str,
    dry: bool,
    yes: bool,
) -> Result<Value> {
    if options.target != "gcp" {
        return Err("expected target gcp".into());
    }
    let project = segment(&options.project, g, "project")?;
    let region = segment(&options.region, g, "region")?;
    let service = segment(&options.service, g, "service")?;
    if !owned_revision(service, revision) || g["state_schema"] != 1 {
        return Err("incompatible schema or revision belongs to another service".into());
    }
    let parent = format!("projects/{project}/locations/{region}");
    let resource = format!("{parent}/services/{service}");
    let url = format!("https://run.googleapis.com/v2/{resource}");
    let traffic = json!([{"type":"TRAFFIC_TARGET_ALLOCATION_TYPE_REVISION","revision":revision,"percent":100}]);
    if dry {
        return Ok(
            json!({"project":project,"region":region,"service":service,"mutations":0,"state_schema":1,
          "command":["gcloud","run","services","update-traffic",service,"--project",project,"--region",region,"--to-revisions",format!("{revision}=100")]}),
        );
    }
    if !yes {
        return Err("inspect --dry-run and pass --yes to restore traffic".into());
    }
    let api = Api::new(project)?;
    let live = api.request(Method::GET, url.clone(), None).await?;
    if live["invokerIamDisabled"] == true || live["ingress"] != "INGRESS_TRAFFIC_INTERNAL_ONLY" {
        return Err("rollback requires private ingress and invoker IAM".into());
    }
    let job = id(string(g, "scheduler_job")?)?;
    let scheduler = api
        .request(
            Method::GET,
            format!("https://cloudscheduler.googleapis.com/v1/{parent}/jobs/{job}"),
            None,
        )
        .await?;
    if scheduler["state"] != "ENABLED"
        || scheduler["httpTarget"]["uri"] != g["scheduler_target"]
        || !string(g, "scheduler_target")?.starts_with("https://")
        || !scheduler["httpTarget"]["oidcToken"]["serviceAccountEmail"].is_string()
    {
        return Err("external authenticated scheduler unavailable".into());
    }
    let revisions = live["trafficStatuses"]
        .as_array()
        .ok_or("missing revision traffic")?;
    let mut active = std::collections::BTreeSet::new();
    for r in revisions
        .iter()
        .filter(|r| r["percent"].as_i64().unwrap_or(0) > 0)
    {
        active.insert(string(r, "revision")?);
    }
    if active.is_empty() {
        return Err("no active revision".into());
    }
    active.insert(revision);
    for rev in active {
        let short = rev
            .strip_prefix(&format!("{resource}/revisions/"))
            .unwrap_or(rev);
        if !owned_revision(service, short) {
            return Err("foreign revision".into());
        }
        let name = format!("{resource}/revisions/{short}");
        let r = api
            .request(
                Method::GET,
                format!("https://run.googleapis.com/v2/{name}"),
                None,
            )
            .await?;
        if r["name"] != name
            || r["labels"]["fastgentic-schema"] != "1"
            || !r["conditions"].as_array().is_some_and(|c| {
                c.iter()
                    .any(|v| v["type"] == "Ready" && v["state"] == "CONDITION_SUCCEEDED")
            })
        {
            return Err("revision is unready or incompatible".into());
        }
    }
    let operation = api
        .request(
            Method::PATCH,
            format!("{url}?updateMask=traffic"),
            Some(json!({"name":resource,"etag":string(&live,"etag")?,"traffic":traffic})),
        )
        .await?;
    let name = string(&operation, "name")?;
    let id = name
        .strip_prefix(&format!("{parent}/operations/"))
        .ok_or("foreign Google operation")?;
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    {
        return Err("invalid Google operation".into());
    }
    let poll = async {
        let mut op = operation.clone();
        while op["done"] != true {
            tokio::time::sleep(Duration::from_secs(2)).await;
            op = api
                .request(
                    Method::GET,
                    format!("https://run.googleapis.com/v2/{name}"),
                    None,
                )
                .await?;
        }
        if op.get("error").is_some() {
            return Err("Cloud Run rollback failed".into());
        }
        let result = api.request(Method::GET, url, None).await?;
        if !result["trafficStatuses"].as_array().is_some_and(|rows| {
            rows.iter().any(|r| {
                r["percent"] == 100
                    && r["revision"].as_str().and_then(|s| s.rsplit('/').next()) == Some(revision)
            })
        }) {
            return Err("rollback traffic not confirmed".into());
        }
        Ok(json!({"revision":revision,"traffic":100}))
    };
    tokio::time::timeout(Duration::from_secs(900), poll).await?
}
