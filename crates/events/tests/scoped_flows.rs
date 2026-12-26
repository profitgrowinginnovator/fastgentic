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

#[test]
fn each_final_receipt_rejects_a_single_substituted_field() {
    fn visit(steps: &[Action], flow: &Flow, route: &str, original: &Value) -> usize {
        let mut count = 0;
        for (i, step) in steps.iter().enumerate() {
            match step {
                Action::Branch { yes, no, .. } => {
                    count += visit(yes, flow, route, original) + visit(no, flow, route, original)
                }
                Action::Call { target, output, .. } if target == route => {
                    let Action::Rules { version, bindings } = &steps[i + 1] else {
                        panic!("missing readback rule")
                    };
                    assert!(
                        matches!(&steps[i+2], Action::Branch{field,equals,yes,no} if field=="matched" && equals==true && yes.is_empty() && matches!(no.as_slice(),[Action::Reject]))
                    );
                    let mut vars: Vars = serde_json::from_value(original.clone()).unwrap();
                    assert_eq!(output.len(), vars.len());
                    for (column, destination) in output {
                        let source = match column.as_str() {
                            "option" => "selection",
                            "summary" => "result",
                            name => name,
                        };
                        vars.insert(destination.clone(), vars[source].clone());
                    }
                    let rule = rules::prepare(
                        *version,
                        bindings,
                        &flow.fields,
                        &vars.keys().cloned().collect(),
                    )
                    .unwrap();
                    assert_eq!(rule.evaluate(&vars, &mut 4096).unwrap()["matched"], true);
                    for field in output.values() {
                        let mut modified = vars.clone();
                        modified.insert(
                            field.clone(),
                            if vars[field].is_number() {
                                json!(0)
                            } else {
                                json!("substitution")
                            },
                        );
                        assert_eq!(
                            rule.evaluate(&modified, &mut 4096).unwrap()["matched"],
                            false,
                            "{field}"
                        );
                    }
                    count += 1;
                }
                _ => (),
            }
        }
        count
    }
    let network = load(
        include_str!("../../../examples/network/decisions.json"),
        "optical",
    );
    assert_eq!(
        visit(
            &network.steps,
            &network,
            "resolution_receipt",
            &json!({"link":"edge-b","status":"recovered","impact":184,"priority":"P1","signal":"Optical link down","result":"Recovered"})
        ),
        3
    );
    let travel = load(
        include_str!("../../../examples/travel/decisions.json"),
        "journey",
    );
    assert_eq!(
        visit(
            &travel.steps,
            &travel,
            "booking_receipt",
            &json!({"selection":"flight-1930","reference":"DEMO-FG101","itinerary":"Flight","fare":385})
        ),
        2
    );
}
