use fastgentic_records::{
    Vars,
    flow::{Action, Flow, call_bytes},
    rules,
};
use serde_json::{Value, json};

fn load(source: &str, name: &str) -> Flow {
    let app: Value = serde_json::from_str(source).unwrap();
    let flow: Flow = serde_json::from_value(app["capabilities"][name]["config"].clone()).unwrap();
    assert!(flow.validate());
    flow
}
fn evaluate(flow: &Flow, index: usize, input: Value) -> Vars {
    let Action::Rules { version, bindings } = &flow.steps[index] else {
        panic!()
    };
    let vars: Vars = serde_json::from_value(input).unwrap();
    rules::prepare(
        *version,
        bindings,
        &flow.fields,
        &vars.keys().cloned().collect(),
    )
    .unwrap()
    .evaluate(&vars, &mut 4096)
    .unwrap()
}
#[test]
fn passenger_and_independent_fare_approval() {
    let flow = load(
        include_str!("../../../examples/travel/reservation.json"),
        "reserve",
    );
    assert!(
        matches!(&flow.steps[2],Action::HumanChoice{independent:true,when:Some(flag),..} if flag=="requires_manager")
    );
    for (offer, decision, allowed) in [
        ("train-1840", "train-1840", true),
        ("flight-1930", "flight-1930", false),
        ("flight-1930", "approve_exception", true),
        ("flight-1930", "decline_exception", false),
        ("cancel", "cancel", false),
        ("unknown", "approve_exception", false),
    ] {
        let mut state = evaluate(&flow, 1, json!({"choice":offer}));
        state.insert("choice".into(), json!(decision));
        let result = evaluate(&flow, 3, json!(state));
        assert_eq!(result["authorized"], allowed);
        if allowed {
            state.insert("case_id".into(), json!("C1"));
            let Action::Call { input, request, .. } = &flow.steps[5] else {
                panic!()
            };
            let payload: Value =
                serde_json::from_slice(&call_bytes(input, request.as_deref(), &state).unwrap())
                    .unwrap();
            assert_eq!(
                payload["params"]["arguments"],
                json!({"case_id":"C1","option":offer})
            );
        }
    }
}
#[test]
fn incident_evidence_is_bound_to_node_and_observation() {
    let flow = load(
        include_str!("../../../examples/network/grounding.json"),
        "assess",
    );
    for (remote, failed, valid) in [("a", false, true), ("b", false, false), ("a", true, false)] {
        assert_eq!(
            evaluate(
                &flow,
                4,
                json!({"node":"a","remote":remote,"failed":failed})
            )["valid"],
            valid
        );
    }
    for link in ["up", "down"] {
        for scheduled in [true, false] {
            let note = evaluate(&flow, 10, json!({"link":link,"scheduled":scheduled}));
            assert_eq!(
                note["note"],
                format!(
                    "Observed link {link} {} maintenance",
                    if scheduled { "during" } else { "outside" }
                )
            );
        }
        assert_eq!(
            evaluate(
                &flow,
                12,
                json!({"finding":"link_down","link":link,"model":"fixture"})
            )["valid"],
            link == "down"
        );
    }
    assert_eq!(
        evaluate(
            &flow,
            8,
            json!({"playbook":"ops","passage":"","version":1,"embedding":"fixture"})
        )["valid"],
        false
    );
}

#[test]
fn published_decisions_require_durable_acknowledgement() {
    fn check(steps: &[Action], app: &Value) -> usize {
        let mut writes = 0;
        for (index, step) in steps.iter().enumerate() {
            match step {
                Action::Call { target, output, .. }
                    if app["capabilities"][target]["config"]["operation"]["op"]
                        == "transaction" =>
                {
                    let field_name = output.get("committed").expect("missing durable receipt");
                    assert!(
                        matches!(steps.get(index+1),Some(Action::Branch{field,equals,yes,no}) if field==field_name && equals==true && yes.is_empty() && matches!(no.as_slice(),[Action::Reject])),
                        "unchecked transaction {target}"
                    );
                    writes += 1;
                }
                Action::Branch { yes, no, .. } => writes += check(yes, app) + check(no, app),
                Action::ForEach { body, .. } => writes += check(body, app),
                _ => (),
            }
        }
        writes
    }
    for (definition, name, count) in [
        (
            include_str!("../../../examples/network/decisions.json"),
            "optical",
            6,
        ),
        (
            include_str!("../../../examples/travel/decisions.json"),
            "journey",
            8,
        ),
    ] {
        let flow = load(definition, name);
        assert_eq!(
            check(&flow.steps, &serde_json::from_str(definition).unwrap()),
            count
        );
    }
}
