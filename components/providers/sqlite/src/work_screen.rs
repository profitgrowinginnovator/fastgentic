//! Emit catalogue data and opaque references. Rebuild the allowed actions
//! against the current transaction on every submission.
use super::*;
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Submit {
    reference: String,
    text: Option<String>,
}
#[derive(Serialize, Clone)]
pub(super) struct Page {
    pub queues: Vec<String>,
    pub history: bool,
    pub task: Option<String>,
    pub page: u32,
}
#[derive(Default)]
struct View {
    elements: BTreeMap<String, Value>,
    actions: Vec<Value>,
    commands: BTreeMap<String, Value>,
}
impl View {
    fn node(&mut self, kind: &str, props: Value, children: Vec<String>) -> String {
        let id = format!("n{}", self.elements.len());
        let mut node = json!({"type":kind,"props":props});
        if !children.is_empty() {
            node["children"] = json!(children)
        }
        self.elements.insert(id.clone(), node);
        id
    }
    fn leaf(&mut self, kind: &str, props: Value) -> String {
        self.node(kind, props, vec![])
    }
    fn button(
        &mut self,
        label: &str,
        cmd: Value,
        secondary: bool,
        input: Option<&str>,
    ) -> Result<String> {
        let reference = digest(&cmd)?;
        let id = format!("a{}", self.actions.len());
        let mut offer = json!({"id":id,"reference":reference,"label":label});
        let mut props = json!({"actionId":id,"emphasis":if secondary{"secondary"}else{"primary"}});
        if let Some(field) = input {
            offer["text_input"] = json!({"name":"value","label":field,"max_length":256});
            props["disclosure"] = json!(format!("{label}…"));
        }
        self.actions.push(offer);
        self.commands.insert(reference, cmd);
        let key = self.leaf("ActionButton", props);
        self.elements.get_mut(&key).ok_or(E::Internal)?["on"] = json!({"press":{"action":id}});
        Ok(key)
    }
}
fn title(s: &str) -> String {
    let mut t = s.replace('_', " ");
    if let Some(first) = t.get_mut(..1) {
        first.make_ascii_uppercase()
    }
    t
}
fn authorized(item: &Item, db: &Connection, c: &Context, view: &Page, now: i64) -> Result<bool> {
    Ok(view.queues.contains(&item.policy.queue)
        && item.allowed(db, &c.tenant, &c.actor, false, now)?)
}
fn work_title(item: &Item) -> String {
    item.policy
        .display
        .as_ref()
        .map(|v| v.title.clone())
        .unwrap_or_else(|| title(&item.policy.queue))
}
fn owner<'a>(item: &'a Item, c: &Context) -> &'a str {
    match item.owner.as_deref() {
        Some(id) if id == c.actor => "You",
        Some(id) => id,
        None => "Unclaimed",
    }
}
fn status(v: &mut View, item: &Item, now: i64) -> String {
    let (label, tone) = if let Some(done) = &item.outcome {
        (title(done), "neutral")
    } else if item.escalated {
        (
            format!("Overdue by {} min · Escalated", (now - item.due) / 60000),
            "danger",
        )
    } else {
        (
            format!("Due in {} min", (item.due - now + 59999) / 60000),
            "warning",
        )
    };
    v.leaf("StatusBadge", json!({"label":label,"tone":tone}))
}
fn make_action(item: &Item, action: Value) -> Result<Value> {
    Ok(
        json!({"work":"act","task":item.task,"revision":item.revision,"binding":item.binding()?,"action":action}),
    )
}
fn details(db: &Connection, v: &mut View, item: &Item, c: &Context, now: i64) -> Result<String> {
    let p = &item.policy;
    let badge = status(v, item, now);
    let mut rows = vec![];
    for (k, value) in &item.proposal.facts {
        rows.push(json!({"label":p.display.as_ref().and_then(|d|d.labels.get(k)).cloned().unwrap_or_else(||title(k)),"value":value.as_str().map(str::to_owned).unwrap_or_else(||value.to_string())}))
    }
    let facts = v.leaf("RecordDetail", json!({"title":"Proposal","rows":rows}));
    let ids=v.leaf("RecordDetail",json!({"title":"Bound evidence","rows":[{"label":"Document SHA-256","value":item.proposal.document},{"label":"Effect SHA-256","value":item.proposal.effect}]}));
    let (name, preview) = evidence(db, &c.tenant, &item.proposal, item.outcome.is_none())?;
    let document = v.leaf("Answer", json!({"text":preview}));
    let verification = v.node(
        "Accordion",
        json!({"title":"Verify document and effect"}),
        vec![ids],
    );
    let evidence = v.node(
        "Accordion",
        json!({"title":name}),
        vec![document, verification],
    );
    let mut contents = vec![badge];
    if let Some(display) = &p.display {
        contents.push(v.leaf("Answer", json!({"text":display.guidance})))
    }
    contents.extend([facts, evidence]);
    let summary=v.node("Card",json!({"title":item.proposal.subject,"description":format!("{} · Revision {}",work_title(item),item.revision)}),contents);
    let policy=v.leaf("RecordDetail",json!({"title":"Approval policy","rows":[{"label":"Reviewer","value":owner(item,c)},{"label":"Skill","value":title(&p.skill)},{"label":"Recorded","value":format!("{} of {}",item.votes.len(),p.quorum)}]}));
    let mut controls = vec![policy];
    if item.outcome.is_none() && item.owner.as_ref() == Some(&c.actor) {
        for approve in [true, false] {
            for (name, choice) in &p.decisions {
                if choice.approve != approve {
                    continue;
                }
                let simple = choice.form.len() == 1
                    && choice.form.values().next() == Some(&fastgentic_records::Ty::Text);
                let label = if simple {
                    choice.form.keys().next().map(|key| title(key))
                } else {
                    None
                };
                let cmd = make_action(item, json!({"op":"decide","choice":name,"form":{}}))?;
                let button = v.button(&title(name), cmd, !approve, label.as_deref())?;
                if !simple && !choice.form.is_empty() {
                    let fields:Vec<_>=choice.form.iter().enumerate().map(|(i,(field,ty))|{
                        let id=format!("f{i}");
                        let label=title(field);
                        match ty{
                            fastgentic_records::Ty::Boolean=>json!({"id":id,"label":label,"type":"choice","options":[{"value":"true","label":"Yes"},{"value":"false","label":"No"}]}),
                            t=>json!({"id":id,"type":"text","label":match t{fastgentic_records::Ty::Integer=>format!("{label} (whole number)"),fastgentic_records::Ty::Integers=>format!("{label} (comma-separated numbers)"),_=>label},"maxLength":192})
                        }
                    }).collect();
                    let offer = v.actions.last_mut().ok_or(E::Internal)?;
                    offer["form"] = json!({"component":"DynamicForm@1","action":offer["id"],"title":title(name),"submitLabel":title(name),"fields":fields});
                    v.elements.get_mut(&button).ok_or(E::Internal)?["props"]["disclosure"] =
                        json!(format!("{}…", title(name)));
                }
                controls.push(button);
            }
        }
        if grant(c, &format!("workforce:delegate:{}", p.queue)).is_ok() {
            controls.push(v.button(
                "Reassign",
                make_action(item, json!({"op":"reassign","to":""}))?,
                true,
                Some("Eligible reviewer ID"),
            )?);
        }
    }
    let review = v.node("Card", json!({"title":"Review"}), controls);
    Ok(v.node("Grid", json!({"columns":2}), vec![summary, review]))
}
fn build(db: &Connection, c: &Context, page: &Page, now: i64) -> Result<(View, String)> {
    let mut v = View::default();
    let mut nodes = vec![];
    if let Some(task) = &page.task {
        let mut item = load(db, &c.tenant, task)?.ok_or(E::Denied)?;
        item.tick(db, &c.tenant, now)?;
        if !authorized(&item, db, c, page, now)? {
            return Err(E::Denied);
        }
        nodes.push(v.button("Back to inbox", json!({"history":false}), true, None)?);
        nodes.push(details(db, &mut v, &item, c, now)?);
    } else {
        let mut stmt = db
            .prepare(include_str!("../workforce/eligible.sql"))
            .map_err(db_error)?;
        let offset = page.page * 8;
        let mut cursor = stmt
            .query(params![
                c.tenant,
                c.actor,
                page.history,
                encode(&page.queues)?,
                now,
                "",
                true,
                8,
                offset
            ])
            .map_err(db_error)?;
        let mut items = vec![];
        let mut counts = [0u32; 3];
        while let Some(row) = cursor.next().map_err(db_error)? {
            for (i, n) in counts.iter_mut().enumerate() {
                *n = row
                    .get::<_, Option<u32>>(i + 2)
                    .map_err(db_error)?
                    .unwrap_or_default()
            }
            let item: Item = serde_json::from_str(&row.get::<_, String>(1).map_err(db_error)?)
                .map_err(|_| E::Internal)?;
            items.push(item)
        }
        drop(cursor);
        for item in &mut items {
            item.tick(db, &c.tenant, now)?;
        }
        nodes.push(v.leaf(
            "Heading",
            json!({"text":if page.history{"Work history"}else{"Work inbox"}}),
        ));
        if !page.history {
            let metrics = [
                ("Open", counts[0]),
                ("Mine", counts[1]),
                ("Overdue", counts[2]),
            ]
            .into_iter()
            .map(|(label, count)| v.leaf("KPI", json!({"label":label,"value":count.to_string()})))
            .collect();
            nodes.push(v.node("Grid", json!({"columns":3}), metrics));
        }
        let mut cards = vec![];

        for item in &items {
            let badge = status(&mut v, item, now);
            let assignment=v.leaf("RecordDetail",json!({"title":"Assignment","rows":[{"label":"Reviewer","value":owner(item,c)},{"label":"Skill","value":title(&item.policy.skill)},{"label":"Evidence","value":format!("Revision {}",item.revision)}]}));
            let claim = item.owner.is_none()
                && !page.history
                && item.allowed(db, &c.tenant, &c.actor, true, now)?;
            let action = if claim {
                make_action(item, json!({"op":"claim"}))?
            } else {
                json!({"open":item.task})
            };
            let open = v.button(
                if claim {
                    "Open & claim"
                } else if page.history {
                    "View decision"
                } else {
                    "Review request"
                },
                action,
                !claim && item.owner.as_ref() != Some(&c.actor),
                None,
            )?;
            cards.push(v.node(
                "Card",
                json!({"title":item.proposal.subject,"description":work_title(item)}),
                vec![badge, assignment, open],
            ))
        }
        if cards.is_empty() {
            nodes.push(v.leaf("Answer", json!({"text":"No items to show."})))
        } else {
            nodes.push(v.node("Grid", json!({"columns":2}), cards))
        }
        // Rebuilding an offer after a concurrent insert must not silently
        // apply the old offset to a different set of eligible tasks.
        let navigate = |index: u32| {
            let visible: Vec<_> = items
                .iter()
                .map(|item| (&item.task, item.revision))
                .collect();
            json!({"page":index,"from":page.page,"source_history":page.history,"queues":page.queues,"visible":visible,"total":counts[0]})
        };
        if page.page > 0 {
            nodes.push(v.button("Previous page", navigate(page.page - 1), true, None)?)
        }
        if counts[0] > offset + 8 {
            nodes.push(v.button("Next page", navigate(page.page + 1), true, None)?)
        }
        nodes.push(v.button(
            if page.history {
                "Back to inbox"
            } else {
                "Work history"
            },
            json!({"history":!page.history}),
            true,
            None,
        )?)
    }
    let root = v.node("Stack", json!({"gap":"regular"}), nodes);
    Ok((v, root))
}
pub(super) fn render(
    db: &Connection,
    c: &Context,
    mut page: Page,
    submit: Option<Submit>,
    now: i64,
) -> Result<Value> {
    // Resolve names on every request, including submissions. The selector
    // is never a grant. Eligibility, clearance and current item checks still
    // run inside the signed provider transaction.
    let discover = page.queues == ["@authorized"];

    if discover {
        page.queues = c
            .scopes
            .iter()
            .filter_map(|s| s.strip_prefix("workforce:review:"))
            .filter(|q| identifier(q))
            .map(str::to_owned)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        if page.queues.is_empty() {
            if page.task.is_some() || page.page != 0 || page.history {
                return Err(E::Denied);
            }
            let reference = match submit {
                Some(Submit {
                    reference,
                    text: None,
                }) => Some(reference),
                None => None,
                _ => return Err(E::InvalidInput),
            };
            return activation::screen(db, c, reference, now);
        }
    }
    if page.queues.is_empty() || page.queues.len() > 8 || page.page > 1_000_000 {
        return Err(E::InvalidInput);
    }
    for queue in &page.queues {
        if !identifier(queue) {
            return Err(E::InvalidInput);
        }
        grant(c, &format!("workforce:review:{queue}"))?;
    }
    let (mut view, mut root) = build(db, c, &page, now)?;
    if let Some(submit) = submit {
        let mut cmd = view.commands.remove(&submit.reference).ok_or(E::Conflict)?;
        if let Some(task) = cmd["open"].as_str() {
            page.task = Some(task.into())
        } else if let Some(history) = cmd["history"].as_bool() {
            page.history = history;
            page.task = None;
            page.page = 0
        } else if let Some(index) = cmd["page"].as_u64() {
            page.page = index as u32
        } else {
            let task = cmd["task"].as_str().ok_or(E::InvalidInput)?.to_owned();
            if let Some(text) = submit.text {
                if text.trim().is_empty() || text.len() > 12288 {
                    return Err(E::InvalidInput);
                }
                if cmd["action"]["op"] == "reassign" {
                    cmd["action"]["to"] = json!(text)
                } else {
                    let item = load(db, &c.tenant, &task)?.ok_or(E::Denied)?;
                    let name = cmd["action"]["choice"].as_str().ok_or(E::InvalidInput)?;
                    let fields = &item.policy.decisions.get(name).ok_or(E::InvalidInput)?.form;
                    cmd["action"]["form"] = decode_form(fields, &text)?;
                }
            }
            run(
                db,
                c,
                serde_json::from_value(cmd).map_err(|_| E::InvalidInput)?,
                now,
            )?;
            page.task = Some(task)
        }
        (view, root) = build(db, c, &page, now)?;
    }

    if discover {
        page.queues = vec!["@authorized".into()];
    }
    Ok(
        json!({"spec":{"catalogue":"fastgentic.presentation@1","root":root,"elements":view.elements},"actions":view.actions,"page":page}),
    )
}

fn decode_form(fields: &fastgentic_records::Fields, text: &str) -> Result<Value> {
    use fastgentic_records::Ty;
    if fields.len() == 1 && fields.values().next() == Some(&Ty::Text) {
        if text.len() > 256 {
            return Err(E::InvalidInput);
        }
        let field = fields.keys().next().ok_or(E::InvalidInput)?;
        return Ok(json!({(field):text}));
    }
    let raw: BTreeMap<String, String> = serde_json::from_str(text).map_err(|_| E::InvalidInput)?;
    if raw.len() != fields.len() {
        return Err(E::InvalidInput);
    }
    let mut form = json!({});
    for (i, (key, ty)) in fields.iter().enumerate() {
        let v = raw.get(&format!("f{i}")).ok_or(E::InvalidInput)?;
        if v.chars().count() > 192 {
            return Err(E::InvalidInput);
        }
        form[key] = match ty {
            Ty::Boolean => json!(v.parse::<bool>().map_err(|_| E::InvalidInput)?),
            Ty::Integer => json!(v.parse::<i64>().map_err(|_| E::InvalidInput)?),
            Ty::Integers => json!(
                v.split(',')
                    .map(|s| s.trim().parse::<i64>())
                    .collect::<std::result::Result<Vec<_>, _>>()
                    .map_err(|_| E::InvalidInput)?
            ),
            Ty::Text => json!(v),
        };
    }
    Ok(form)
}
