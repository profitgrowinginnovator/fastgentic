//! Authenticated synthetic client for signed, installed loopback demonstrations.
//! A session can participate only as itself. Never accept instructions, action
//! references, output, acknowledgements or a next step from a client.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
};

#[track_caller]
fn check(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        #[cfg(debug_assertions)]
        eprintln!(
            "Rejected rehearsal check at line {}",
            std::panic::Location::caller().line()
        );
        Err("unverified synthetic instruction".into())
    }
}
fn array(value: &Value) -> Result<&[Value]> {
    value
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| "missing instruction list".into())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestData {
    op: String,
    #[serde(default)]
    revision: Option<u64>,
    #[serde(default)]
    choice: Option<usize>,
}

#[derive(Default)]
struct Progress {
    phase: &'static str,
    interactive: bool,
    index: usize,
    revision: u64,
    history: Vec<String>,
    hold: Option<(String, String)>,
    busy: bool,
}
impl Progress {
    fn view(&self, actor: &str) -> Value {
        let hold = self.hold.as_ref().map(|(owner, msg)| {
            if actor == owner {
                msg.as_str()
            } else {
                "New instructions or amended evidence are required before continuing."
            }
        });
        json!({"phase":self.phase,"index":self.index,"interactive":self.interactive,"revision":self.revision,"busy":self.busy,"history":self.history,"hold":hold})
    }
    fn finish(&mut self, steps: &[Value], choice: &Value) -> Result<()> {
        let step = &steps[self.index];
        if let Some(text) = choice.get("hold") {
            self.hold = Some((
                string(step, "actor")?.into(),
                text.as_str().ok_or("invalid hold")?.into(),
            ));
            self.phase = "held";
            return Ok(());
        }
        let receipt = choice
            .get("receipt")
            .unwrap_or(&step["title"])
            .as_str()
            .ok_or("missing receipt")?;
        self.history.insert(0, receipt.into());
        self.index = if let Some(next) = choice.get("next") {
            steps
                .iter()
                .position(|s| &s["id"] == next)
                .filter(|n| *n > self.index)
                .ok_or("invalid transition")?
        } else {
            self.index + 1
        };
        if self.index == steps.len() {
            self.phase = "complete"
        }
        Ok(())
    }
}
pub(super) struct Board {
    started: PathBuf,
    plan: Value,
    interactive: Vec<Value>,
    members: BTreeSet<String>,
    sessions: RefCell<BTreeMap<String, Arc<Session>>>,
    state: RefCell<Progress>,
    changes: tokio::sync::watch::Sender<u64>,
}
impl Board {
    pub(super) fn prepare(profile: &Value, source: &Path) -> Result<Option<Self>> {
        let Some(plan) = profile.get("rehearsal") else {
            return Ok(None);
        };
        let steps = array(&plan["steps"])?;
        let ui = &plan["interactive"];
        let order = array(&ui["order"])?;
        check((1..=64).contains(&steps.len()) && (1..=64).contains(&order.len()))?;
        let mut members = BTreeSet::new();
        let mut ids = BTreeMap::new();
        for step in steps.iter().chain(array(&ui["prompts"])?) {
            let actor = id(string(step, "actor")?)?;
            members.insert(actor.to_owned());
            check(ids.insert(string(step, "id")?, step).is_none())?;
            check(
                ["task", "route", "upload", "findings"]
                    .iter()
                    .filter(|k| step.get(**k).is_some())
                    .count()
                    == 1,
            )?;
        }
        check(
            members.contains(string(plan, "controller")?)
                && ui["agents"].get(string(plan, "controller")?).is_some(),
        )?;
        let mut seen = BTreeSet::new();
        let mut interactive = Vec::new();
        for (n, key) in order.iter().enumerate() {
            let name = key.as_str().ok_or("invalid step")?;
            check(seen.insert(name))?;
            let step = *ids.get(name).ok_or("unknown step")?;
            let actor = string(step, "actor")?;
            let human = ui["people"].get(actor).is_some();
            check(
                human != ui["agents"].get(actor).is_some()
                    && human == step.get("decision").is_some(),
            )?;
            if human {
                let choices = array(&step["decision"]["choices"])?;
                check(!choices.is_empty())?;
                for choice in choices {
                    check(choice["action"].is_string() || choice["hold"].is_string())?;
                    if let Some(next) = choice.get("next") {
                        check(order[n + 1..].contains(next))?
                    }
                }
            }
            interactive.push(step.clone());
        }
        let started = source.join("rehearsal.started");
        let used = started.try_exists()?;
        Ok(Some(Self {
            started,
            plan: plan.clone(),
            interactive,
            members,
            sessions: Default::default(),
            state: RefCell::new(Progress {
                phase: if used { "stopped" } else { "ready" },
                ..Default::default()
            }),
            changes: tokio::sync::watch::channel(0).0,
        }))
    }
    fn steps(&self, state: &Progress) -> &[Value] {
        if state.interactive {
            &self.interactive
        } else {
            self.plan["steps"].as_array().expect("validated steps")
        }
    }
    fn notify(&self) {
        let mut s = self.state.borrow_mut();
        s.revision += 1;
        self.changes.send_replace(s.revision);
    }
    fn session(&self, actor: &str) -> Option<Arc<Session>> {
        self.sessions
            .borrow()
            .get(actor)
            .filter(|s| s.active())
            .cloned()
    }
    pub(super) async fn request(
        &self,
        server: &Rc<Server>,
        session: Arc<Session>,
        data: Value,
    ) -> Result<Response<Body>> {
        let Ok(req) = serde_json::from_value::<RequestData>(data) else {
            return Ok(reply(400, json!({})));
        };
        let actor = &session.actor;
        if !self.members.contains(actor) || !session.active() {
            return Ok(reply(403, json!({})));
        }
        let mut watch = self.changes.subscribe();
        if req.op == "join" {
            self.sessions
                .borrow_mut()
                .insert(actor.clone(), session.clone());
            self.drive(server);
            if req.revision == Some(self.state.borrow().revision) {
                let _ = tokio::time::timeout(Duration::from_secs(1), watch.changed()).await;
            }
        } else {
            let controller = self.plan["controller"] == actor.as_str();
            let mut selected = None;
            {
                let mut state = self.state.borrow_mut();
                if req.revision != Some(state.revision) {
                    return Ok(reply(409, json!({})));
                }
                match (state.phase, req.op.as_str()) {
                    ("ready", "start" | "interactive") if controller => {
                        // Persist consumption before any dispatch. A crashed client may
                        // rejoin the running gateway, never replay an unknown effect.
                        fs::OpenOptions::new()
                            .write(true)
                            .create_new(true)
                            .open(&self.started)?
                            .sync_all()?;
                        state.interactive = req.op == "interactive";
                        state.phase = "starting";
                    }
                    ("active", "pause") if controller => state.phase = "pausing",
                    ("paused", "resume") if controller => state.phase = "resuming",
                    ("active", "choose") if state.interactive && !state.busy => {
                        let step = &self.interactive[state.index];
                        let Some(choice) =
                            req.choice.and_then(|n| step["decision"]["choices"].get(n))
                        else {
                            return Ok(reply(400, json!({})));
                        };
                        if step["actor"] != actor.as_str() {
                            return Ok(reply(403, json!({})));
                        }
                        selected = Some(choice.clone());
                    }
                    _ => return Ok(reply(403, json!({}))),
                }
            }
            self.sessions
                .borrow_mut()
                .insert(actor.clone(), session.clone());
            self.notify();
            self.schedule(server, selected);
        }
        if !session.active() {
            return Ok(reply(401, json!({})));
        }
        Ok(reply(200, self.state.borrow().view(actor)))
    }
    fn drive(&self, server: &Rc<Server>) {
        self.schedule(server, None)
    }
    fn schedule(&self, server: &Rc<Server>, choice: Option<Value>) {
        let (actor, phase, step) = {
            let mut state = self.state.borrow_mut();
            if state.busy {
                return;
            }
            let controller = self.plan["controller"]
                .as_str()
                .expect("validated controller");
            let (actor, step) = match state.phase {
                "starting" if self.members.iter().all(|m| self.session(m).is_some()) => {
                    (controller, None)
                }
                "pausing" | "resuming" => (controller, None),
                "active" => {
                    let step = &self.steps(&state)[state.index];
                    if state.interactive && step.get("decision").is_some() && choice.is_none() {
                        return;
                    }
                    (
                        step["actor"].as_str().expect("validated actor"),
                        Some(step.clone()),
                    )
                }
                _ => return,
            };
            if self.session(actor).is_none() {
                return;
            }
            state.busy = true;
            (actor.to_owned(), state.phase, step)
        };
        self.notify();
        let server = server.clone();
        tokio::task::spawn_local(async move {
            let board = server.rehearsal.as_ref().expect("installed rehearsal");
            let client = Participant {
                server: &server,
                board,
                actor: &actor,
            };
            let result = async {
                match phase {
                    "starting" => client.control(Some("Start automation")).await,
                    "pausing" => client.control(Some("Pause automation")).await,
                    "resuming" => client.control(Some("Resume automation")).await,
                    _ => {
                        client
                            .perform(step.as_ref().ok_or("missing step")?, choice.as_ref())
                            .await
                    }
                }
            }
            .await;
            {
                let mut s = board.state.borrow_mut();
                s.busy = false;
                if result.is_err() {
                    eprintln!(
                        "Synthetic client stopped during {phase} at instruction {}",
                        s.index
                    );
                    s.phase = "stopped"
                } else if phase == "active" {
                    let steps = board.steps(&s);
                    if s.finish(steps, choice.as_ref().unwrap_or(&Value::Null))
                        .is_err()
                    {
                        s.phase = "stopped"
                    }
                } else {
                    s.phase = if phase == "pausing" {
                        "paused"
                    } else {
                        "active"
                    }
                }
            }
            board.notify();
            board.drive(&server);
        });
    }
}
struct Participant<'a> {
    server: &'a Rc<Server>,
    board: &'a Board,
    actor: &'a str,
}

impl Participant<'_> {
    async fn bytes(&self, path: &str, data: Value, key: Option<String>) -> Result<Bytes> {
        let auth = self
            .board
            .session(self.actor)
            .ok_or("expired participant")?;
        check(
            auth.actor == self.actor
                && serde_json::to_vec(&data)?.len()
                    <= if path == "/artifact-upload" {
                        UPLOAD_BODY_MAX
                    } else {
                        8192
                    },
        )?;
        let response = self
            .server
            .dispatch_authenticated(Some(auth), self.actor.into(), path.into(), data, key)
            .await?;
        if !response.status().is_success() {
            eprintln!("Rehearsal dispatch returned {}", response.status().as_u16());
            return Err("rehearsal dispatch rejected".into());
        }
        Ok(Limited::new(response.into_body(), 2 << 20)
            .collect()
            .await
            .map_err(|_| "invalid participant response")?
            .to_bytes())
    }
    async fn post(&self, path: &str, data: Value) -> Result<Value> {
        Ok(serde_json::from_slice(
            &self.bytes(path, data, None).await?,
        )?)
    }
    async fn control(&self, label: Option<&str>) -> Result<()> {
        let mut data =
            json!({"work":"screen","queues":["@authorized"],"history":false,"page":0,"task":null});
        let screen = self.post("/workforce/review", data.clone()).await?;
        let card = &screen["spec"]["elements"];
        check(card["card"]["props"]["title"] == self.board.plan["subject"])?;
        if let Some(label) = label {
            let actions = array(&screen["actions"])?;
            check(actions.len() == 1 && actions[0]["label"] == label)?;
            data["submit"] = json!({"reference":string(&actions[0],"reference")?});
            self.post("/workforce/review", data).await?;
            Ok(())
        } else {
            check(card["status"]["props"]["label"] == "Automation enabled")
        }
    }
    async fn settle(&self, mut value: Value) -> Result<Value> {
        for _ in 0..16 {
            if value["status"] != "runnable" {
                break;
            }
            let next = self
                .post(
                    "/resume",
                    json!({"execution":value["execution"],"revision":value["revision"]}),
                )
                .await?;
            check(next["execution"] == value["execution"])?;
            value = next;
        }
        Ok(value)
    }
    async fn invoke(&self, route: &Value, input: &Value, key: Option<String>) -> Result<Value> {
        let path = format!(
            "/invoke/{}.{}",
            id(string(route, "application")?)?,
            id(string(route, "capability")?)?
        );
        let mut nonce = [0u8; 16];
        getrandom::fill(&mut nonce)?;
        let bytes = self
            .bytes(
                &path,
                input.clone(),
                Some(key.unwrap_or_else(|| hex::encode(nonce))),
            )
            .await?;
        self.settle(serde_json::from_slice(&bytes)?).await
    }
    async fn read(&self, route: &Value, input: &Value) -> Result<Value> {
        let result = self.invoke(route, input, None).await?;
        check(result["status"] == "completed")?;
        Ok(serde_json::from_str(string(&result, "output_json")?)?)
    }
    async fn upload(&self, name: &str, request: &str, digest: &str, assigned: bool) -> Result<()> {
        let file = string(&self.board.plan["files"], name)?;
        let bytes = STANDARD.decode(file)?;
        check(
            (1..=256 * 1024).contains(&bytes.len())
                && hex::encode(Sha256::digest(&bytes)) == digest,
        )?;
        let mut data =
            json!({"case_id":self.board.plan["caseId"],"request_id":request,"content":file});
        if assigned {
            data["assigned_revision"] = json!(true)
        }
        let receipt = self.post("/artifact-upload", data).await?;
        check(
            receipt[if assigned { "digest" } else { "pmd_sha256" }] == digest
                && receipt["byte_count"] == bytes.len(),
        )
    }
    async fn findings(&self, f: &Value, key: &str) -> Result<()> {
        for _ in 0..120 {
            let values = self.read(f, f.get("input").unwrap_or(&json!({}))).await?;
            match compare_findings(&f["expected"], &values)? {
                Findings::Complete => return Ok(()),
                Findings::Pending => tokio::time::sleep(Duration::from_secs(2)).await,
                Findings::Conflict(field) => {
                    let review = &f["reviews"][field];
                    check(
                        review["application"] == f["application"]
                            && review["input"][key] == self.board.plan["caseId"],
                    )?;
                    self.control(None).await?;
                    let pin = Sha256::digest(serde_json::to_vec(&json!([
                        self.actor,
                        review["application"],
                        review["capability"],
                        review["input"]
                    ]))?);
                    let result = self
                        .invoke(
                            review,
                            &review["input"],
                            Some(format!("review-{}", hex::encode(pin))),
                        )
                        .await?;
                    check(result["status"] == "waiting")?;
                    return Err("assigned review pending".into());
                }
            }
        }
        Err("findings unavailable".into())
    }
    async fn task(&self, step: &Value, binding: &Value, key: &str, case: &Value) -> Result<Value> {
        let source = binding.get("source").unwrap_or(&self.board.plan["detail"]);
        let task = string(step, "task")?;
        let mut fields = self.read(source, &json!({(key):case})).await?;
        // Delivery may still be awaiting the independent receiver. Only
        // re-read the offered task, never repeat signing or dispatch.
        let deadline = tokio::time::Instant::now() + Duration::from_secs(150);
        for _ in 0..50 {
            if tokio::time::Instant::now() >= deadline {
                break;
            }
            if fields[task].as_str().is_some_and(|s| !s.is_empty()) {
                break;
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
            fields = self.read(source, &json!({(key):case})).await?;
        }
        if fields[task].as_str().is_none_or(str::is_empty) {
            eprintln!("Assigned task did not become available");
            return Err("missing assigned task".into());
        }
        check(step.get("summary").is_none_or(|v| v == &fields["summary"]))?;
        let input: Value = serde_json::from_str(string(&fields, task)?)?;
        if let Some(s) = step.get("subject") {
            check(
                &s["resource"] == case
                    && input == json!({(key):case,"task":s["task"],"subject":input["subject"]})
                    && serde_json::from_str::<Value>(string(&input, "subject")?)? == *s,
            )?;
            for part in ["original", "reviewed"] {
                if part == "reviewed"
                    && let Some(file) = step.get("file")
                {
                    self.control(None).await?;
                    self.upload(
                        file.as_str().ok_or("invalid file")?,
                        string(s, "task")?,
                        string(s, part)?,
                        true,
                    )
                    .await?;
                }
                let content = self
                    .bytes(
                        "/artifact",
                        json!({"case_id":case,"request_id":s["task"],"revision_part":part}),
                        None,
                    )
                    .await?;
                check(hex::encode(Sha256::digest(content)) == string(s, part)?)?;
            }
        } else if let Some(expected) = step.get("expected") {
            check(expected == &input)?
        } else {
            let digest = string(&input, "evidence")?;
            check(
                step["revision"].as_u64().is_some_and(|n| n > 0)
                    && digest.len() == 64
                    && digest
                        .bytes()
                        .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
                    && input == json!({(key):case,"revision":step["revision"],"evidence":digest}),
            )?;
        }
        Ok(input)
    }
    async fn perform(&self, step: &Value, choice: Option<&Value>) -> Result<()> {
        check(step["actor"] == self.actor)?;
        self.control(None).await?;
        if choice.is_some_and(|v| v["action"].is_null()) {
            return Ok(());
        }
        let plan = &self.board.plan;
        let key = string(&plan["detail"], "input")?;
        let case = &plan["caseId"];
        if let Some(f) = step.get("findings") {
            return self.findings(f, key).await;
        }
        if let Some(u) = step.get("upload") {
            return self
                .upload(
                    string(u, "file")?,
                    string(u, "request")?,
                    string(u, "digest")?,
                    false,
                )
                .await;
        }
        let (route, input) = if let Some(task) = step.get("task") {
            let route = array(&plan["detail"]["tasks"])?
                .iter()
                .find(|r| &r["inputOutput"] == task)
                .ok_or("missing task")?;
            (route, self.task(step, route, key, case).await?)
        } else {
            (&step["route"], step["input"].clone())
        };
        check(&input[key] == case && case.is_string())?;
        self.control(None).await?;
        let result = self.invoke(route, &input, None).await?;
        check(result["status"] == "waiting")?;
        let execution = string(&result, "execution")?;
        let view = self
            .post("/presentation", json!({"execution":execution}))
            .await?;
        let label = if let Some(c) = choice {
            string(c, "action")?
        } else {
            string(step, "label")?
        };
        let reference = offer(&view, &result, label)?;
        self.control(None).await?;
        let done = self
            .post(
                "/presentation-action",
                json!({"execution":execution,"reference":reference}),
            )
            .await?;
        check(done["execution"] == execution && self.settle(done).await?["status"] == "completed")
    }
}
fn offer<'a>(view: &'a Value, result: &Value, label: &str) -> Result<&'a str> {
    check(
        view["execution"] == result["execution"]
            && view["revision"] == result["revision"]
            && result["revision"].is_u64(),
    )?;
    let mut matches = array(&view["actions"])?
        .iter()
        .filter(|a| a["label"] == label);
    let action = matches.next().ok_or("missing action")?;
    check(
        matches.next().is_none()
            && matches!(action["text_input"], Value::Null | Value::Bool(false)),
    )?;
    string(action, "reference")
}
#[derive(Debug, PartialEq)]
enum Findings<'a> {
    Complete,
    Pending,
    Conflict(&'a str),
}
fn compare_findings<'a>(expected: &'a Value, actual: &Value) -> Result<Findings<'a>> {
    let fields = expected.as_object().ok_or("invalid expectation")?;
    check(!fields.is_empty() && actual.as_object().is_some_and(|v| v.len() == fields.len()))?;
    let mut status = Findings::Complete;
    for (key, value) in fields {
        let want = value.as_str().ok_or("missing expectation")?;
        check(!want.trim().is_empty())?;
        let received = string(actual, key)?;
        if received.is_empty() {
            if status == Findings::Complete {
                status = Findings::Pending
            }
        } else if received != want
            && received.strip_suffix('\n') != Some(want)
            && !matches!(status, Findings::Conflict(_))
        {
            status = Findings::Conflict(key)
        }
    }
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn supply() -> Value {
        json!({"rehearsal":{
            "caseId":"order01","subject":"Stock check","controller":"operator",
            "detail":{"input":"order"},
            "steps":[
                {"id":"approve","title":"Approved","actor":"customer","task":"confirm","decision":{"choices":[{"action":"Confirm"},{"action":null,"hold":"Missing authority"}]}},
                {"id":"reserve","title":"Reserved","actor":"operator","task":"reservation"}
            ],
            "interactive":{"agents":{"operator":"Warehouse"},"people":{"customer":"Customer"},"prompts":[],"order":["approve","reserve"]}
        }})
    }

    #[test]
    fn unrelated_order_requires_explicit_choice_and_forward_progress() {
        let dir = tempfile::tempdir().unwrap();
        let profile = supply();
        let b = Board::prepare(&profile, dir.path()).unwrap().unwrap();
        let mut s = Progress {
            interactive: true,
            phase: "active",
            ..Default::default()
        };
        let steps = b.steps(&s);
        s.finish(steps, &steps[0]["decision"]["choices"][0])
            .unwrap();
        assert_eq!(s.index, 1);
        assert!(s.finish(steps, &json!({"next":"approve"})).is_err());
        let mut held = Progress::default();
        held.finish(steps, &steps[0]["decision"]["choices"][1])
            .unwrap();
        assert_eq!(held.phase, "held");
        assert_eq!(held.index, 0);
        assert_ne!(held.view("operator")["hold"], held.view("customer")["hold"]);
        for (pointer, v) in [
            ("/steps/0/actor", json!("outsider")),
            ("/steps/0/decision", Value::Null),
            (
                "/steps/0/decision/choices/0",
                json!({"action":"Confirm","next":"approve"}),
            ),
            ("/interactive/order", json!(["approve", "approve"])),
            ("/steps/0/decision/choices/0", json!({"action":null})),
        ] {
            let mut altered = profile.clone();
            *altered["rehearsal"].pointer_mut(pointer).unwrap() = v;
            assert!(Board::prepare(&altered, dir.path()).is_err());
            assert_ne!(
                migration_pin(&altered).unwrap(),
                migration_pin(&profile).unwrap()
            );
        }
    }
    #[test]
    fn restart_and_forged_progress_cannot_repeat_a_synthetic_action() {
        let dir = tempfile::tempdir().unwrap();
        let profile = supply();
        let b = Board::prepare(&profile, dir.path()).unwrap().unwrap();
        fs::write(&b.started, []).unwrap();
        let restored = Board::prepare(&profile, dir.path()).unwrap().unwrap();
        assert_eq!(restored.state.borrow().phase, "stopped");
        for k in [
            "actor",
            "receipt",
            "next",
            "input",
            "reference",
            "index",
            "done",
        ] {
            assert!(
                serde_json::from_value::<RequestData>(
                    json!({"op":"choose","revision":1,"choice":0,(k):1})
                )
                .is_err()
            )
        }
    }
    #[test]
    fn require_exact_live_action() {
        let result = json!({"execution":"e","revision":2});
        let view =
            json!({"execution":"e","revision":2,"actions":[{"label":"Reserve","reference":"pin"}]});
        assert_eq!(offer(&view, &result, "Reserve").unwrap(), "pin");
        for (k, v) in [
            ("revision", json!(1)),
            ("execution", json!("other")),
            ("actions", json!([])),
            ("actions", json!([view["actions"][0], view["actions"][0]])),
            (
                "actions",
                json!([{"label":"Reserve","reference":"pin","text_input":true}]),
            ),
        ] {
            let mut changed = view.clone();
            changed[k] = v;
            assert!(offer(&changed, &result, "Reserve").is_err());
        }
    }
    #[test]
    fn incomplete_or_conflicting_evidence_never_confirms() {
        let expected = json!({"stock":"YES","terms":"OK"});
        assert_eq!(
            compare_findings(&expected, &json!({"stock":"YES\n","terms":"OK"})).unwrap(),
            Findings::Complete
        );
        assert_eq!(
            compare_findings(&expected, &json!({"stock":"","terms":"OK"})).unwrap(),
            Findings::Pending
        );
        assert_eq!(
            compare_findings(&expected, &json!({"stock":"","terms":"NO"})).unwrap(),
            Findings::Conflict("terms")
        );
        for input in [
            json!({}),
            json!({"stock":1,"terms":"OK"}),
            json!({"stock":"YES","terms":"OK","extra":"NO"}),
        ] {
            assert!(compare_findings(&expected, &input).is_err());
        }
    }
}
