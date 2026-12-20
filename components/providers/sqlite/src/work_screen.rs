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
        rows.push(json!({"label":title(k),"value":value.as_str().map(str::to_owned).unwrap_or_else(||value.to_string())}))
    }
    let facts = v.leaf("RecordDetail", json!({"title":"Proposal","rows":rows}));
    let ids=v.leaf("RecordDetail",json!({"title":"Bound evidence","rows":[{"label":"Document SHA-256","value":item.proposal.document},{"label":"Effect SHA-256","value":item.proposal.effect}]}));
    let (name, preview) = evidence(db, &c.tenant, &item.proposal, item.outcome.is_none())?;
    let document = v.leaf("Answer", json!({"text":preview}));
    let evidence = v.node("Accordion", json!({"title":name}), vec![document, ids]);
    let summary=v.node("Card",json!({"title":item.proposal.subject,"description":format!("{} · Revision {}",title(&p.queue),item.revision)}),vec![badge,facts,evidence]);
    let policy=v.leaf("RecordDetail",json!({"title":"Approval policy","rows":[{"label":"Reviewer","value":item.owner.as_deref().unwrap_or("Unassigned")},{"label":"Skill","value":title(&p.skill)},{"label":"Recorded","value":format!("{} of {}",item.votes.len(),p.quorum)}]}));
    let mut controls = vec![policy];
    if item.outcome.is_none() && item.owner.as_ref() == Some(&c.actor) {
        for approve in [true, false] {
            for (name, choice) in &p.decisions {
                if choice.approve != approve {
                    continue;
                }
                let field = match choice.form.len() {
                    0 => None,
                    1 if choice.form.values().next() == Some(&fastgentic_records::Ty::Text) => {
                        choice.form.keys().next().cloned()
                    }
                    _ => {
                        controls.push(v.leaf(
                            "Answer",
                            json!({"text":format!("{} requires a structured form.",title(name))}),
                        ));
                        continue;
                    }
                };
                let cmd = make_action(item, json!({"op":"decide","choice":name,"form":{}}))?;
                controls.push(v.button(&title(name), cmd, !approve, field.as_deref())?);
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
        let mut stmt=db.prepare("SELECT state FROM work_item WHERE tenant=? AND terminal=? AND queue IN (SELECT value FROM json_each(?)) ORDER BY due,task LIMIT 501").map_err(db_error)?;
        let mut cursor = stmt
            .query(params![c.tenant, page.history, encode(&page.queues)?])
            .map_err(db_error)?;
        let mut items = vec![];
        let mut scanned = 0;
        while let Some(row) = cursor.next().map_err(db_error)? {
            scanned += 1;
            if scanned > 500 {
                return Err(E::Exhausted);
            }
            let mut item: Item = serde_json::from_str(&row.get::<_, String>(0).map_err(db_error)?)
                .map_err(|_| E::Internal)?;
            item.tick(db, &c.tenant, now)?;
            if page.history == item.outcome.is_some()
                && authorized(&item, db, c, page, now)?
                && (page.history || !item.votes.contains(&c.actor))
            {
                items.push(item)
            }
        }
        nodes.push(v.leaf(
            "Heading",
            json!({"text":if page.history{"Work history"}else{"Work inbox"}}),
        ));
        if !page.history {
            let metrics = [
                ("Open", items.len()),
                (
                    "Mine",
                    items
                        .iter()
                        .filter(|i| i.owner.as_ref() == Some(&c.actor))
                        .count(),
                ),
                ("Overdue", items.iter().filter(|i| i.escalated).count()),
            ]
            .into_iter()
            .map(|(label, count)| v.leaf("KPI", json!({"label":label,"value":count.to_string()})))
            .collect();
            nodes.push(v.node("Grid", json!({"columns":3}), metrics));
        }
        let mut cards = vec![];
        let offset = page.page as usize * 8;
        for item in items.iter().skip(offset).take(8) {
            let badge = status(&mut v, item, now);
            let assignment=v.leaf("RecordDetail",json!({"title":"Assignment","rows":[{"label":"Reviewer","value":item.owner.as_deref().unwrap_or("Unclaimed")},{"label":"Skill","value":title(&item.policy.skill)},{"label":"Evidence","value":format!("Revision {}",item.revision)}]}));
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
                json!({"title":item.proposal.subject,"description":title(&item.policy.queue)}),
                vec![badge, assignment, open],
            ))
        }
        if cards.is_empty() {
            nodes.push(v.leaf("Answer", json!({"text":"No items to show."})))
        } else {
            nodes.push(v.node("Grid", json!({"columns":2}), cards))
        }
        if page.page > 0 {
            nodes.push(v.button("Previous page", json!({"page":page.page-1}), true, None)?)
        }
        if items.len() > offset + 8 {
            nodes.push(v.button("Next page", json!({"page":page.page+1}), true, None)?)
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
    if page.queues.is_empty() || page.queues.len() > 8 || page.page > 62 {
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
                if text.trim().is_empty() || text.len() > 256 {
                    return Err(E::InvalidInput);
                }
                if cmd["action"]["op"] == "reassign" {
                    cmd["action"]["to"] = json!(text)
                } else {
                    let item = load(db, &c.tenant, &task)?.ok_or(E::Denied)?;
                    let name = cmd["action"]["choice"].as_str().ok_or(E::InvalidInput)?;
                    let field = item
                        .policy
                        .decisions
                        .get(name)
                        .and_then(|d| d.form.keys().next())
                        .ok_or(E::InvalidInput)?;
                    cmd["action"]["form"][field] = json!(text);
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
    Ok(
        json!({"spec":{"catalogue":"fastgentic.presentation@1","root":root,"elements":view.elements},"actions":view.actions,"page":page}),
    )
}
