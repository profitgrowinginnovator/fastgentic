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

#[derive(Debug)]
struct ApiStatus(reqwest::StatusCode);
impl std::fmt::Display for ApiStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Google control plane returned HTTP {}", self.0)
    }
}
impl std::error::Error for ApiStatus {}

/// Bind ADC headers to the Google control-plane APIs used by this operator.
fn google_endpoint(input: &str) -> Result<reqwest::Url> {
    let uri: http::Uri = input.parse()?;
    let authority = uri
        .authority()
        .ok_or("missing Google API authority")?
        .as_str();
    if uri.scheme() != Some(&http::uri::Scheme::HTTPS)
        || !matches!(
            authority,
            "artifactregistry.googleapis.com"
                | "cloudresourcemanager.googleapis.com"
                | "cloudscheduler.googleapis.com"
                | "iam.googleapis.com"
                | "iamcredentials.googleapis.com"
                | "logging.googleapis.com"
                | "run.googleapis.com"
                | "secretmanager.googleapis.com"
                | "serviceusage.googleapis.com"
        )
    {
        return Err("expected an approved HTTPS Google API endpoint".into());
    }
    let resource = uri.path_and_query().ok_or("missing Google API resource")?;
    Ok(reqwest::Url::parse(&format!(
        "https://{authority}{resource}"
    ))?)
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
        let url = google_endpoint(&url)?;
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
            return Err(ApiStatus(response.status()).into());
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

trait ControlPlane {
    async fn request(&self, method: Method, url: String, body: Option<Value>) -> Result<Value>;
}
impl ControlPlane for Api {
    async fn request(&self, method: Method, url: String, body: Option<Value>) -> Result<Value> {
        Api::request(self, method, url, body).await
    }
}
pub(super) async fn observe(options: &crate::Cloud, g: &Value, logs: bool) -> Result<Value> {
    if options.target != "gcp" {
        return Err("expected target gcp".into());
    }
    let project = segment(&options.project, g, "project")?;
    let region = segment(&options.region, g, "region")?;
    let service = segment(&options.service, g, "service")?;
    observe_service(&Api::new(project)?, project, region, service, logs).await
}
async fn observe_service(
    api: &impl ControlPlane,
    project: &str,
    region: &str,
    service: &str,
    logs: bool,
) -> Result<Value> {
    if logs {
        let filter = format!(
            r#"resource.type="cloud_run_revision" AND resource.labels.service_name="{service}" AND resource.labels.location="{region}""#
        );
        let result=api.request(Method::POST,"https://logging.googleapis.com/v2/entries:list?fields=entries(timestamp,severity,resource/labels/revision_name,httpRequest/status)".into(),
            Some(json!({"resourceNames":[format!("projects/{project}")],"filter":filter,"pageSize":100,"orderBy":"timestamp desc"}))).await?;
        return Ok(result.get("entries").cloned().unwrap_or_else(|| json!([])));
    }
    let service=api.request(Method::GET,format!("https://run.googleapis.com/v2/projects/{project}/locations/{region}/services/{service}"),None).await?;
    let mut traffic = Vec::new();
    if let Some(rows) = service["trafficStatuses"].as_array() {
        for row in rows {
            let percent = row["percent"].as_u64().unwrap_or(0);
            if percent > 0 {
                let revision = string(row, "revision")?
                    .rsplit('/')
                    .next()
                    .unwrap_or_default();
                traffic.push(json!({"revision":revision,"percent":percent}));
            }
        }
    }
    Ok(
        json!({"traffic":traffic,"endpoint":service["uri"],"revision":service["latestReadyRevision"].as_str().and_then(|n|n.rsplit('/').next()),"ready":service["terminalCondition"]["state"]=="CONDITION_SUCCEEDED"}),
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
    if dry {
        return Ok(
            json!({"project":project,"region":region,"service":service,"mutations":0,"state_schema":1,
          "command":["gcloud","run","services","update-traffic",service,"--project",project,"--region",region,"--to-revisions",format!("{revision}=100")]}),
        );
    }
    if !yes {
        return Err("inspect --dry-run and pass --yes to restore traffic".into());
    }
    restore_traffic(&Api::new(project)?, project, region, service, g, revision).await
}
async fn restore_traffic(
    api: &impl ControlPlane,
    project: &str,
    region: &str,
    service: &str,
    g: &Value,
    revision: &str,
) -> Result<Value> {
    let parent = format!("projects/{project}/locations/{region}");
    let resource = format!("{parent}/services/{service}");
    let url = format!("https://run.googleapis.com/v2/{resource}");
    let traffic = json!([{"type":"TRAFFIC_TARGET_ALLOCATION_TYPE_REVISION","revision":revision,"percent":100}]);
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
    wait_operation(api, &parent, operation).await?;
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
}

fn safe_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}

async fn wait_operation(api: &impl ControlPlane, parent: &str, op: Value) -> Result<Value> {
    let name = string(&op, "name")?.to_owned();
    if !name
        .strip_prefix(&format!("{parent}/operations/"))
        .is_some_and(safe_name)
    {
        return Err("unexpected Google operation".into());
    }
    tokio::time::timeout(Duration::from_secs(900), async {
        let mut current = op;
        while current["done"] != true {
            tokio::time::sleep(Duration::from_secs(2)).await;
            current = api
                .request(
                    Method::GET,
                    format!("https://run.googleapis.com/v2/{name}"),
                    None,
                )
                .await?;
        }
        if current.get("error").is_some() {
            return Err(
                "Cloud Run operation failed; inspect service status and private logs".into(),
            );
        }
        Ok(current["response"].clone())
    })
    .await?
}

fn max_instances(g: &Value) -> Result<u64> {
    g["max_instances"]
        .as_u64()
        .filter(|n| *n > 0 && *n <= 1000)
        .ok_or_else(|| "configure a positive max_instances limit".into())
}
fn application_registry_bucket<'a>(g: &'a Value, deployment: &Value) -> Result<Option<&'a str>> {
    match (
        deployment.get("application_registry"),
        g.get("application_registry_bucket"),
    ) {
        (None, None) => Ok(None),
        (Some(_), Some(value)) => value
            .as_str()
            .filter(|name| {
                (3..=222).contains(&name.len())
                    && name.split('.').all(|label| {
                        !label.is_empty()
                            && label.len() <= 63
                            && label
                                .as_bytes()
                                .first()
                                .is_some_and(u8::is_ascii_alphanumeric)
                            && label
                                .as_bytes()
                                .last()
                                .is_some_and(u8::is_ascii_alphanumeric)
                            && label.bytes().all(|byte| {
                                byte.is_ascii_lowercase()
                                    || byte.is_ascii_digit()
                                    || b"-_".contains(&byte)
                            })
                    })
            })
            .map(Some)
            .ok_or_else(|| "invalid application registry bucket".into()),
        _ => Err("configure the application registry path and bucket together".into()),
    }
}

fn placement(g: &Value, max: u64, template: &mut Value) -> Result<Vec<String>> {
    let mut flags = vec!["--min".into(), "0".into(), "--max".into(), max.to_string()];
    if g.get("network").is_some() || g.get("subnet").is_some() || g.get("vpc_egress").is_some() {
        let network = string(g, "network")?;
        let subnet = string(g, "subnet")?;
        if !safe_name(network) || !safe_name(subnet) {
            return Err("invalid VPC network or subnet".into());
        }
        let egress = g
            .get("vpc_egress")
            .map(|v| v.as_str().ok_or("invalid VPC egress"))
            .transpose()?
            .unwrap_or("private-ranges-only");
        let policy = match egress {
            "all-traffic" => "ALL_TRAFFIC",
            "private-ranges-only" => "PRIVATE_RANGES_ONLY",
            _ => return Err("invalid VPC egress".into()),
        };
        template["vpcAccess"] =
            json!({"egress":policy,"networkInterfaces":[{"network":network,"subnetwork":subnet}]});
        flags.extend(
            [
                "--network",
                network,
                "--subnet",
                subnet,
                "--vpc-egress",
                egress,
            ]
            .map(str::to_owned),
        );
    }
    Ok(flags)
}
async fn verify_published_image(
    api: &impl ControlPlane,
    repository: &str,
    image: &str,
) -> Result<()> {
    let reference = image.rsplit('/').next().ok_or("missing image reference")?;
    let result = api
        .request(
            Method::GET,
            format!(
                "https://artifactregistry.googleapis.com/v1/{repository}/dockerImages/{reference}"
            ),
            None,
        )
        .await?;
    if result["uri"] != image {
        return Err("registry digest differs from the build".into());
    }
    Ok(())
}
async fn publish_image(api: &Api, dir: &Path, registry: &str, tag: &str) -> Result<String> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let tmp = tempfile::tempdir()?;
    let CacheableResource::New { data: headers, .. } = tokio::time::timeout(
        Duration::from_secs(30),
        api.credentials.headers(http::Extensions::new()),
    )
    .await?
    .map_err(|_| "registry authentication failed")?
    else {
        return Err("missing registry token".into());
    };
    let token = headers
        .get(http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .ok_or("missing registry bearer token")?;
    write(
        tmp.path().join("config.json"),
        &json!({"auths":{registry:{"auth":STANDARD.encode(format!("oauth2accesstoken:{token}"))}}}),
    )?;
    let metadata = tmp.path().join("metadata.json");
    let mut cmd = Command::new("docker");
    cmd.env("DOCKER_CONFIG", tmp.path())
        .args([
            "buildx",
            "build",
            "--platform",
            "linux/amd64",
            "--push",
            "--provenance=false",
            "--metadata-file",
        ])
        .arg(&metadata)
        .args(["--tag", tag])
        .arg(dir)
        .stdin(Stdio::null())
        .kill_on_drop(true);
    // Do not forward subprocess diagnostics containing registry credentials.
    if !tokio::time::timeout(
        Duration::from_secs(900),
        cmd.stdout(Stdio::null()).stderr(Stdio::null()).status(),
    )
    .await??
    .success()
    {
        return Err("Docker buildx failed; verify the daemon, plugin and Artifact Registry writer permission".into());
    }
    image_reference(&read(metadata)?, tag)
}

fn image_reference(digest: &Value, tag: &str) -> Result<String> {
    let hash = string(digest, "containerimage.digest")?;
    if !hash
        .strip_prefix("sha256:")
        .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err("missing published image digest".into());
    }
    Ok(format!(
        "{}@{hash}",
        tag.rsplit_once(':').ok_or("invalid image tag")?.0
    ))
}

pub(super) async fn deploy(
    lib: &Path,
    options: &crate::Cloud,
    g: &Value,
    app: &Path,
    dry: bool,
    yes: bool,
) -> Result<Value> {
    use base64::{Engine, engine::general_purpose::URL_SAFE};
    if options.target != "gcp" {
        return Err("expected target gcp".into());
    }
    let project = segment(&options.project, g, "project")?;
    let region = segment(&options.region, g, "region")?;
    let service = segment(&options.service, g, "service")?;
    let repository = string(g, "repository")?;
    let account = string(g, "service_account")?;
    if !safe_name(repository)
        || !account
            .strip_suffix(&format!("@{project}.iam.gserviceaccount.com"))
            .is_some_and(safe_name)
        || g["state_schema"] != 1
    {
        return Err("invalid repository, service account or durable schema".into());
    }
    let scheduler = string(g, "scheduler_job")?;
    let target = string(g, "scheduler_target")?;
    if !safe_name(scheduler) || !target.starts_with("https://") {
        return Err("invalid scheduler binding".into());
    }
    let first = g
        .get("first_release")
        .map(|v| v.as_bool().ok_or("invalid first_release"))
        .transpose()?
        .unwrap_or(false);
    let max = max_instances(g)?;
    let smoke = &g["smoke"];
    let alias = string(smoke, "capability")?;
    if g["public"].get(alias).is_none()
        || !alias
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err("unregistered smoke capability".into());
    }
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path().join("context");
    let stamp = image::package(lib, g, app, &dir).await?;
    let release = string(&stamp, "release")?;
    let registry = format!("{region}-docker.pkg.dev");
    let tag = format!("{registry}/{project}/{repository}/{service}:{release}");
    let secrets = g["secrets"].as_object().ok_or("missing secret bindings")?;
    let mut mounts = Vec::new();
    let mut volumes = Vec::new();
    for (i, (path, reference)) in secrets.iter().enumerate() {
        let (secret, version) = reference
            .as_str()
            .and_then(|s| s.split_once(':'))
            .ok_or("missing secret version")?;
        if !safe_name(secret)
            || !version
                .parse::<u64>()
                .is_ok_and(|v| v > 0 && v.to_string() == version)
        {
            return Err("use explicit positive secret versions".into());
        }
        let name = format!("binding-{i}");
        volumes.push(json!({"name":name,"secret":{"secret":secret,"items":[{"version":version,"path":"value"}]}}));
        mounts.push(json!({"name":name,"mountPath":format!("/run/fastgentic-volumes/{}",fastgentic_kernel::artifact::digest(path.as_bytes()))}));
    }
    let registry_bucket = application_registry_bucket(g, &read(dir.join("deployment.json"))?)?;
    if let Some(bucket) = registry_bucket {
        volumes.push(json!({
            "name":"application-registry",
            "gcs":{"bucket":bucket,"readOnly":true,"mountOptions":["implicit-dirs","metadata-cache-ttl-secs=0"]}
        }));
        mounts.push(
            json!({"name":"application-registry","mountPath":"/run/fastgentic-applications"}),
        );
    }
    let concurrency = g["gateway"]["max_concurrency"].as_u64().unwrap_or(1);
    let mut template = json!({"serviceAccount":account,"labels":{"fastgentic-schema":"1"},"maxInstanceRequestConcurrency":concurrency,
        "volumes":volumes,"containers":[{"image":tag,"volumeMounts":mounts,"resources":{"limits":{"cpu":"1","memory":"2Gi"}}}]});
    if registry_bucket.is_some() {
        template["executionEnvironment"] = json!("EXECUTION_ENVIRONMENT_GEN2");
    }
    let flags = placement(g, max, &mut template)?;
    let mut plan = json!({"project":project,"region":region,"service":service,"application_sha256":digest(app)?,"release":release,"image":tag,"schema":1,"scheduler_job":scheduler,"ingress":"internal","service_account":account,"secret_files":secrets.keys().collect::<Vec<_>>(),"secret_versions":secrets,"scheduler_target":target,"network":g["network"],"subnet":g["subnet"],"initial_traffic":if first{100}else{0},"placement_flags":flags});
    if let Some(bucket) = registry_bucket {
        plan["application_registry_bucket"] = json!(bucket);
    }
    if dry {
        return Ok(plan);
    }
    if !yes {
        return Err("inspect --dry-run and pass --yes to deploy".into());
    }
    let gateway_credential = if g["smoke_job"].is_string() {
        None
    } else {
        let path = std::env::var_os("FASTGENTIC_GATEWAY_BEARER_FILE")
            .ok_or("configure the gateway bearer secret file")?;
        let mut credential = String::new();
        {
            use std::io::Read;
            std::fs::File::open(path)?
                .take(8193)
                .read_to_string(&mut credential)?;
        }
        if !(16..=8192).contains(&credential.len())
            || !credential.bytes().all(|byte| byte.is_ascii_graphic())
        {
            return Err("invalid gateway bearer secret file".into());
        }
        Some(credential)
    };
    let api = Api::new(project)?;
    let parent = format!("projects/{project}/locations/{region}");
    let resource = format!("{parent}/services/{service}");
    let url = format!("https://run.googleapis.com/v2/{resource}");
    let get = |url: String| api.request(Method::GET, url, None);
    for name in ["run", "artifactregistry", "cloudscheduler", "secretmanager"] {
        let svc=get(format!("https://serviceusage.googleapis.com/v1/projects/{project}/services/{name}.googleapis.com")).await?;
        if svc["state"] != "ENABLED" {
            return Err("required service API is disabled".into());
        }
    }
    get(format!(
        "https://artifactregistry.googleapis.com/v1/{parent}/repositories/{repository}"
    ))
    .await?;
    get(format!(
        "https://iam.googleapis.com/v1/projects/{project}/serviceAccounts/{account}"
    ))
    .await?;
    let job = get(format!(
        "https://cloudscheduler.googleapis.com/v1/{parent}/jobs/{scheduler}"
    ))
    .await?;
    if job["state"] != "ENABLED"
        || job["httpTarget"]["uri"] != target
        || !job["httpTarget"]["oidcToken"]["serviceAccountEmail"].is_string()
    {
        return Err("external authenticated scheduler unavailable".into());
    }
    for value in secrets.values() {
        let (s, v) = value
            .as_str()
            .and_then(|s| s.split_once(':'))
            .ok_or("invalid secret binding")?;
        let info = get(format!(
            "https://secretmanager.googleapis.com/v1/projects/{project}/secrets/{s}/versions/{v}"
        ))
        .await?;
        if info["state"] != "ENABLED" {
            return Err("secret version is disabled".into());
        }
    }
    let policy = api
        .request(
            Method::POST,
            format!(
                "https://cloudresourcemanager.googleapis.com/v1/projects/{project}:getIamPolicy"
            ),
            Some(json!({})),
        )
        .await?;
    let private = |p: &Value| {
        p["bindings"].as_array().is_some_and(|rows| {
            rows.iter().all(|r| {
                r["members"].as_array().is_some_and(|ms| {
                    ms.iter()
                        .all(|m| m != "allUsers" && m != "allAuthenticatedUsers")
                })
            })
        })
    };
    if !private(&policy) {
        return Err("public or ambiguous project IAM policy".into());
    }
    let live = if first {
        // A direct create is atomic even if the name becomes occupied after preflight.
        match get(url.clone()).await {
            Ok(_) => return Err("initial release requires an unused service name".into()),
            Err(e)
                if e.downcast_ref::<ApiStatus>()
                    .is_some_and(|status| status.0 == reqwest::StatusCode::NOT_FOUND) => {}
            Err(e) => return Err(e),
        }
        None
    } else {
        let live = get(url.clone()).await?;
        if live["invokerIamDisabled"] == true
            || live["ingress"] != "INGRESS_TRAFFIC_INTERNAL_ONLY"
            || !private(&get(format!("{url}:getIamPolicy")).await?)
        {
            return Err("service requires private ingress and authenticated IAM".into());
        }
        Some(live)
    };
    let image = publish_image(&api, &dir, &registry, &tag).await?;
    verify_published_image(&api, &format!("{parent}/repositories/{repository}"), &image).await?;
    template["containers"][0]["image"] = json!(image);
    let mut body = json!({"ingress":"INGRESS_TRAFFIC_INTERNAL_ONLY","invokerIamDisabled":false,"labels":{"fastgentic-schema":"1"},"template":template,"scaling":{"minInstanceCount":0,"maxInstanceCount":max}});
    let op = if let Some(live) = live {
        let mut targets = Vec::new();
        for t in live["trafficStatuses"]
            .as_array()
            .ok_or("missing traffic")?
        {
            if t["tag"] == "candidate" && t["percent"].as_i64().unwrap_or(0) == 0 {
                continue;
            }
            let rev = string(t, "revision")?
                .rsplit('/')
                .next()
                .ok_or("missing revision")?;
            if !owned_revision(service, rev) {
                return Err("foreign traffic revision".into());
            }
            let mut target = json!({"type":"TRAFFIC_TARGET_ALLOCATION_TYPE_REVISION","revision":rev,"percent":t["percent"].as_i64().unwrap_or(0)});
            if t["tag"].is_string() && t["tag"] != "candidate" {
                target["tag"] = t["tag"].clone();
            }
            targets.push(target);
        }
        if targets
            .iter()
            .map(|t| t["percent"].as_i64().unwrap_or(0))
            .sum::<i64>()
            != 100
        {
            return Err("ambiguous existing traffic".into());
        }
        targets.push(
            json!({"type":"TRAFFIC_TARGET_ALLOCATION_TYPE_LATEST","percent":0,"tag":"candidate"}),
        );
        body["traffic"] = json!(targets);
        body["etag"] = json!(string(&live, "etag")?);
        body["name"] = json!(resource);
        if let Some(labels) = live["labels"].as_object() {
            for (k, v) in labels {
                if k != "fastgentic-schema" {
                    body["labels"][k] = v.clone();
                }
            }
        }
        api.request(
            Method::PATCH,
            format!("{url}?updateMask=template,traffic,scaling,labels,ingress,invokerIamDisabled"),
            Some(body),
        )
        .await?
    } else {
        api.request(
            Method::POST,
            format!("https://run.googleapis.com/v2/{parent}/services?serviceId={service}"),
            Some(body),
        )
        .await?
    };
    wait_operation(&api, &parent, op).await?;
    let live = get(url).await?;
    let ready = string(&live, "latestReadyRevision")?
        .rsplit('/')
        .next()
        .ok_or("missing ready revision")?;
    let aud = string(&live, "uri")?;
    let dest = if first {
        aud
    } else {
        let row = live["trafficStatuses"]
            .as_array()
            .and_then(|rows| {
                rows.iter().find(|r| {
                    r["tag"] == "candidate"
                        && r["revision"].as_str().and_then(|n| n.rsplit('/').next()) == Some(ready)
                })
            })
            .ok_or("candidate revision unavailable")?;
        string(row, "uri")?
    };
    let endpoint = |s: &str| {
        reqwest::Url::parse(s).is_ok_and(|u| {
            u.host_str()
                .is_some_and(|h| h.ends_with(".run.app") && s == format!("https://{h}"))
        })
    };
    if !endpoint(aud) || !endpoint(dest) {
        return Err("unexpected Cloud Run endpoint".into());
    }
    if let Some(job) = g["smoke_job"].as_str() {
        if !safe_name(job) {
            return Err("invalid smoke job".into());
        }
        let path = format!("https://run.googleapis.com/v2/{parent}/jobs/{job}");
        let info = get(path.clone()).await?;
        if info["template"]["template"]["serviceAccount"] != string(g, "smoke_invoker")? {
            return Err("private smoke job uses a different caller".into());
        }
        let command = URL_SAFE.encode(serde_json::to_vec(
            &json!({"url":dest,"audience":aud,"smoke":smoke}),
        )?);
        let op=api.request(Method::POST,format!("{path}:run"),Some(json!({"overrides":{"containerOverrides":[{"env":[{"name":"FASTGENTIC_SMOKE","value":command}]}]}}))).await?;
        let result = wait_operation(&api, &parent, op).await?;
        if !result["conditions"].as_array().is_some_and(|rows| {
            rows.iter()
                .any(|r| r["type"] == "Completed" && r["state"] == "CONDITION_SUCCEEDED")
        }) {
            return Err("private smoke execution incomplete".into());
        }
    } else {
        let caller = string(g, "smoke_invoker")?;
        if !caller
            .strip_suffix(&format!("@{project}.iam.gserviceaccount.com"))
            .is_some_and(safe_name)
        {
            return Err("configure a bound smoke_invoker service account".into());
        }
        let id=api.request(Method::POST,format!("https://iamcredentials.googleapis.com/v1/projects/-/serviceAccounts/{caller}:generateIdToken"),Some(json!({"audience":aud,"includeEmail":true}))).await?;
        let fingerprint =
            fastgentic_kernel::artifact::digest(&serde_json::to_vec(&(ready, &smoke["input"]))?);
        let mut request = api
            .http
            .post(format!("{dest}/invoke/{alias}"))
            .timeout(Duration::from_secs(200))
            .header(
                "X-Serverless-Authorization",
                format!("Bearer {}", string(&id, "token")?),
            )
            .bearer_auth(gateway_credential.ok_or("missing direct smoke credential")?)
            .header("idempotency-key", format!("cloud-smoke-{fingerprint}"))
            .json(&smoke["input"]);
        if let Ok(identity) = std::env::var("FASTGENTIC_GATEWAY_IDENTITY") {
            request = request.header("Fastgentic-Identity", identity);
        }
        let mut response = request.send().await?.error_for_status()?;
        let mut data = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if data.len() + chunk.len() > 65536 {
                return Err("oversized smoke response".into());
            }
            data.extend_from_slice(&chunk);
        }
        let receipt: Value = serde_json::from_slice(&data)?;
        if receipt["status"] != "completed"
            || serde_json::from_str::<Value>(string(&receipt, "output_json")?)? != smoke["expected"]
        {
            return Err("candidate smoke result differs".into());
        }
    }
    Ok(json!({"revision":ready,"candidate":dest,"image":image,"promoted":first}))
}

pub(super) async fn preflight(project: &str) -> Result<Value> {
    let option = Some(project.to_string());
    let cfg = Value::Null;
    let project = segment(&option, &cfg, "project")?;
    let api = Api::new(project)?;
    let mut missing = std::collections::BTreeSet::new();
    for service in [
        "compute",
        "run",
        "artifactregistry",
        "cloudscheduler",
        "secretmanager",
        "sqladmin",
        "servicenetworking",
        "iam",
    ] {
        let name = format!("{service}.googleapis.com");
        let status = api
            .request(
                Method::GET,
                format!(
                    "https://serviceusage.googleapis.com/v1/projects/{project}/services/{name}"
                ),
                None,
            )
            .await?;
        if status["state"] != "ENABLED" {
            missing.insert(name);
        }
    }
    let mut risks = Vec::new();
    if missing.contains("compute.googleapis.com") {
        for (constraint, message) in [
            (
                "compute.skipDefaultNetworkCreation",
                "Compute activation can create a project-wide default VPC, regional subnets and inbound firewall rules",
            ),
            (
                "iam.automaticIamGrantsForDefaultServiceAccounts",
                "Compute activation can grant a default service account a project-wide Editor role",
            ),
        ] {
            let policy=api.request(Method::POST,format!("https://cloudresourcemanager.googleapis.com/v1/projects/{project}:getEffectiveOrgPolicy"),
                Some(json!({"constraint":format!("constraints/{constraint}")}))).await?;
            if policy["booleanPolicy"]["enforced"] != true {
                risks.push(message);
            }
        }
    }
    Ok(json!({"project":project,"missing":missing,"activation_risks":risks}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    #[test]
    fn credentialed_requests_require_an_approved_https_authority() {
        let valid = "https://run.googleapis.com/v2/projects/example?fields=name";
        assert_eq!(google_endpoint(valid).unwrap().as_str(), valid);
        for url in [
            "http://run.googleapis.com/v2/projects/example",
            "https://example.invalid/v2/projects/example",
            "https://run.googleapis.com:444/v2/projects/example",
            "https://example.invalid@run.googleapis.com/v2/projects/example",
        ] {
            assert!(google_endpoint(url).is_err());
        }
    }

    struct ControlledService {
        patched: Cell<bool>,
        schema: &'static str,
        acknowledged: bool,
        disable_iam: bool,
    }
    const RESOURCE: &str = "projects/fixture/locations/europe-west2/services/example";
    impl ControlPlane for ControlledService {
        async fn request(&self, method: Method, url: String, body: Option<Value>) -> Result<Value> {
            let active = if self.patched.get() && self.acknowledged {
                "example-00001"
            } else {
                "example-00002"
            };
            if method == Method::PATCH {
                assert_eq!(
                    url,
                    format!("https://run.googleapis.com/v2/{RESOURCE}?updateMask=traffic")
                );
                let req = body.unwrap();
                assert_eq!(req["etag"], "etag-test");
                assert_eq!(req["traffic"][0]["percent"], 100);
                assert_eq!(req["traffic"][0]["revision"], "example-00001");
                self.patched.set(true);
                return Ok(
                    json!({"name":"projects/fixture/locations/europe-west2/operations/rollback","done":true,"response":{}}),
                );
            }
            assert_eq!(method, Method::GET);
            if url.ends_with(RESOURCE) {
                return Ok(
                    json!({"uri":"https://example.run.app","latestReadyRevision":format!("{RESOURCE}/revisions/example-00002"),
                "terminalCondition":{"state":"CONDITION_SUCCEEDED"},"etag":"etag-test","ingress":"INGRESS_TRAFFIC_INTERNAL_ONLY","invokerIamDisabled":self.disable_iam,
                "trafficStatuses":[{"revision":active,"percent":100}]}),
                );
            }
            if url.ends_with("/jobs/tick") {
                return Ok(
                    json!({"state":"ENABLED","httpTarget":{"uri":"https://dispatch.run.app/tick","oidcToken":{"serviceAccountEmail":"caller@fixture.invalid"}}}),
                );
            }
            let revision = url.rsplit('/').next().unwrap();
            if owned_revision("example", revision) {
                return Ok(
                    json!({"name":format!("{RESOURCE}/revisions/{revision}"),"labels":{"fastgentic-schema":self.schema},"conditions":[{"type":"Ready","state":"CONDITION_SUCCEEDED"}]}),
                );
            }
            Err("unexpected control-plane request".into())
        }
    }
    #[test]
    fn vpc_placement_requires_an_explicit_valid_binding() {
        for invalid in [json!(false), json!(0), json!(1001)] {
            assert!(max_instances(&json!({"max_instances":invalid})).is_err());
        }
        assert_eq!(max_instances(&json!({"max_instances":1})).unwrap(), 1);
        let mut template = json!({});
        let cfg = json!({"network":"fixture","subnet":"run","vpc_egress":"all-traffic"});
        assert_eq!(
            placement(&cfg, 1, &mut template).unwrap(),
            [
                "--min",
                "0",
                "--max",
                "1",
                "--network",
                "fixture",
                "--subnet",
                "run",
                "--vpc-egress",
                "all-traffic"
            ]
        );
        assert_eq!(template["vpcAccess"]["egress"], "ALL_TRAFFIC");
        for invalid in [
            json!({"network":"n"}),
            json!({"vpc_egress":"all-traffic"}),
            json!({"network":"n","subnet":"s","vpc_egress":false}),
        ] {
            assert!(placement(&invalid, 1, &mut template).is_err());
        }
    }
    #[tokio::test]
    async fn mismatched_scheduler_or_disabled_invoker_iam_prevents_traffic_changes() {
        for (disabled, target) in [
            (true, "https://dispatch.run.app/tick"),
            (false, "https://other.run.app/tick"),
        ] {
            let api = ControlledService {
                patched: Cell::new(false),
                schema: "1",
                acknowledged: true,
                disable_iam: disabled,
            };
            let profile = json!({"scheduler_job":"tick","scheduler_target":target});
            assert!(
                restore_traffic(
                    &api,
                    "fixture",
                    "europe-west2",
                    "example",
                    &profile,
                    "example-00001"
                )
                .await
                .is_err()
            );
            assert!(!api.patched.get());
        }
    }
    #[tokio::test]
    async fn registry_must_confirm_the_exact_pushed_image() {
        struct Registry<'a>(&'a str, String);
        impl ControlPlane for Registry<'_> {
            async fn request(
                &self,
                method: Method,
                url: String,
                body: Option<Value>,
            ) -> Result<Value> {
                assert_eq!(method, Method::GET);
                assert_eq!(url, self.1);
                assert!(body.is_none());
                Ok(json!({"uri":self.0}))
            }
        }
        assert!(image_reference(&json!({}), "repo/demo:release").is_err());
        assert!(
            image_reference(
                &json!({"containerimage.digest":"sha256:short"}),
                "repo/demo:release"
            )
            .is_err()
        );
        let repo = "projects/fixture/locations/europe-west2/repositories/demo";
        let reference = format!("example@sha256:{}", "a".repeat(64));
        let image = format!("europe-west2-docker.pkg.dev/fixture/demo/{reference}");
        let url =
            format!("https://artifactregistry.googleapis.com/v1/{repo}/dockerImages/{reference}");
        for (actual, valid) in [(image.as_str(), true), ("unrelated", false)] {
            assert_eq!(
                verify_published_image(&Registry(actual, url.clone()), repo, &image)
                    .await
                    .is_ok(),
                valid
            );
        }
    }
    #[test]
    fn application_registry_mount_requires_both_path_and_valid_bucket() {
        let deployment = json!({"application_registry":"test/applications"});
        let configured = json!({"application_registry_bucket":"fastgentic-test.registry"});
        assert_eq!(
            application_registry_bucket(&configured, &deployment).unwrap(),
            Some("fastgentic-test.registry")
        );
        assert!(application_registry_bucket(&configured, &json!({})).is_err());
        assert!(application_registry_bucket(&json!({}), &deployment).is_err());
        for invalid in ["gs://test-bucket", "../bucket", "bucket..registry"] {
            assert!(
                application_registry_bucket(
                    &json!({"application_registry_bucket":invalid}),
                    &deployment,
                )
                .is_err()
            );
        }
        assert_eq!(
            application_registry_bucket(&json!({}), &json!({})).unwrap(),
            None
        );
    }

    #[tokio::test]
    async fn rollback_checks_all_schemas_then_confirms_actual_traffic() {
        let profile =
            json!({"scheduler_job":"tick","scheduler_target":"https://dispatch.run.app/tick"});
        for (schema, ack, ok, mutated) in [
            ("1", true, true, true),
            ("2", true, false, false),
            ("1", false, false, true),
        ] {
            let api = ControlledService {
                patched: Cell::new(false),
                schema,
                acknowledged: ack,
                disable_iam: false,
            };
            let before = observe_service(&api, "fixture", "europe-west2", "example", false)
                .await
                .unwrap();
            assert_eq!(before["revision"], "example-00002");
            assert_eq!(before["ready"], true);
            let result = restore_traffic(
                &api,
                "fixture",
                "europe-west2",
                "example",
                &profile,
                "example-00001",
            )
            .await;
            assert_eq!(result.is_ok(), ok);
            assert_eq!(api.patched.get(), mutated);
            if ok {
                let after = observe_service(&api, "fixture", "europe-west2", "example", false)
                    .await
                    .unwrap();
                assert_eq!(after["revision"], "example-00002");
                assert_eq!(
                    after["traffic"],
                    json!([{"revision":"example-00001","percent":100}])
                );
            }
        }
    }
}
