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
        matches!(&flow.steps[8],Action::HumanChoice{independent:true,when:Some(flag),..} if flag=="requires_manager")
    );
    for (offer, decision, allowed) in [
        ("train-1840", "train-1840", true),
        ("flight-1930", "flight-1930", false),
        ("flight-1930", "approve_exception", true),
        ("flight-1930", "decline_exception", false),
        ("cancel", "cancel", false),
        ("unknown", "approve_exception", false),
    ] {
        let mut state = evaluate(
            &flow,
            7,
            json!({"choice":offer,"air":"flight-1930","rail":"train-1840","rail_cost":145,"air_cost":385,"rail_arrival":"21:05","air_arrival":"20:50","rail_mode":"train","air_mode":"flight","rail_departure":"18:40","air_departure":"19:30","rail_currency":"GBP","air_currency":"GBP"}),
        );
        state.insert("choice".into(), json!(decision));
        let result = evaluate(&flow, 9, json!(state));
        assert_eq!(result["authorized"], allowed);
        if allowed {
            state.insert("case_id".into(), json!("C1"));
            state.insert("flight".into(), json!("FG101"));
            let Action::Call { input, request, .. } = &flow.steps[17] else {
                panic!()
            };
            let payload: Value =
                serde_json::from_slice(&call_bytes(input, request.as_deref(), &state).unwrap())
                    .unwrap();
            assert_eq!(
                payload["params"]["arguments"],
                if offer == "train-1840" {
                    json!({"case_id":"C1","option":offer,"flight":"FG101","currency":"GBP","fare_gbp":145,"mode":"train","departure":"18:40","arrival":"21:05"})
                } else {
                    json!({"case_id":"C1","option":offer,"flight":"FG101","currency":"GBP","fare_gbp":385,"mode":"flight","departure":"19:30","arrival":"20:50"})
                }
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
    // Both booking paths converge after the conditional manager decision.
    assert!(
        matches!(travel.steps.last(),Some(Action::Branch { field, equals, no, .. }) if field=="booked" && equals==true && no.is_empty())
    );
    for confirmed in [
        json!({"selection":"flight-1930","reference":"DEMO-FG101","itinerary":"Flight","fare":385}),
        json!({"selection":"train-1840","reference":"DEMO-FG101","itinerary":"Rail","fare":145}),
    ] {
        assert_eq!(
            visit(&travel.steps, &travel, "booking_receipt", &confirmed),
            1
        );
    }
}

#[test]
fn supplier_confirmation_requires_independent_matching_readback() {
    let flow = load(
        include_str!("../../../examples/travel/reservation.json"),
        "reserve",
    );
    let Action::Call {
        target,
        input,
        request,
        ..
    } = &flow.steps[21]
    else {
        panic!()
    };
    assert_eq!(target, "receipt_reader");
    let args = serde_json::from_value(json!({"case_id":"C1"})).unwrap();
    let payload: Value =
        serde_json::from_slice(&call_bytes(input, request.as_deref(), &args).unwrap()).unwrap();
    assert_eq!(
        payload,
        json!({"method":"tools/call","params":{"name":"lookup_booking","arguments":{"case_id":"C1"}}})
    );
    let good = json!({"approved":"flight-1930","reported_option":"flight-1930","case_id":"C1","reported_case":"C1","failed":false,"reference":"DEMO-C1","booked_reference":"DEMO-C1"});
    assert_eq!(evaluate(&flow, 22, good.clone())["matches"], true);
    for (field, value) in [
        ("failed", json!(true)),
        ("reported_case", json!("C2")),
        ("reference", json!("DEMO-C2")),
        ("reported_option", json!("train-1840")),
    ] {
        let mut bad = good.clone();
        bad[field] = value;
        assert_eq!(evaluate(&flow, 22, bad)["matches"], false);
    }
    assert!(
        matches!(&flow.steps[23],Action::Branch{field,equals,yes,no} if field=="matches" && equals==true && yes.is_empty() && matches!(no.as_slice(),[Action::Reject]))
    );
}
#[test]
fn human_confirmation_never_overrides_negative_link_evidence() {
    let flow = load(
        include_str!("../../../examples/network/grounding.json"),
        "assess",
    );
    assert!(matches!(
        &flow.steps[14],
        Action::HumanChoice {
            independent: true,
            when: None,
            ..
        }
    ));
    for decision in ["escalate", "confirm_recovery"] {
        for link in ["up", "down"] {
            for scheduled in [true, false] {
                for finding in ["none", "link_down"] {
                    let disposition = evaluate(
                        &flow,
                        15,
                        json!({"decision":decision,"link":link,"scheduled":scheduled,"finding":finding}),
                    );
                    assert_eq!(
                        disposition["disposition"],
                        if decision == "confirm_recovery"
                            && link == "up"
                            && !scheduled
                            && finding == "none"
                        {
                            "recovered"
                        } else {
                            "escalated"
                        }
                    );
                }
            }
        }
    }
}

#[test]
fn passenger_wait_requires_current_disruption_and_matching_quotes() {
    let flow = load(
        include_str!("../../../examples/travel/reservation.json"),
        "reserve",
    );
    let status = json!({"case_id":"one","reported_case":"one","flight":"FG101","reported_flight":"FG101","failed":false,"disruption":"cancelled"});
    let offers = json!({"case_id":"one","reported_case":"one","flight":"FG101","offers_flight":"FG101","rail":"train-1840","air":"flight-1930","rail_cost":145,"air_cost":385,"rail_currency":"GBP","air_currency":"GBP","rail_arrival":"21:05","air_arrival":"20:50","rail_mode":"train","air_mode":"flight","rail_departure":"18:40","air_departure":"19:30","failed":false});
    for (index, valid) in [
        (1, status.clone()),
        (4, offers.clone()),
        (12, status),
        (15, offers),
    ] {
        assert!(matches!(&flow.steps[index-1],Action::Call{target,..} if target=="research"));
        let accepted = |input| {
            let result = evaluate(&flow, index, input);
            result["matches"] == true
                && (!matches!(index, 4 | 15) || result["schedule_matches"] == true)
        };
        assert!(accepted(valid.clone()));
        for field in valid.as_object().unwrap().keys() {
            let mut changed = valid.clone();
            changed[field] = match &valid[field] {
                Value::Bool(_) => json!(true),
                Value::Number(_) => json!(1),
                _ => json!("other"),
            };
            assert!(!accepted(changed), "{field}");
        }
        assert!(
            matches!(&flow.steps[index+1],Action::Branch{field,equals,yes,no} if field=="matches" && equals==true && matches!(no.as_slice(),[Action::Reject]) && if matches!(index,4|15) {
                matches!(yes.as_slice(), [Action::Branch{field,equals,yes,no}] if field=="schedule_matches" && equals==true && yes.is_empty() && matches!(no.as_slice(),[Action::Reject]))
            } else {yes.is_empty()})
        );
    }
    assert!(matches!(&flow.steps[6], Action::HumanChoice { .. }));
}

#[test]
fn recovery_rechecks_the_same_node_after_review() {
    let mut flow = load(
        include_str!("../../../examples/network/grounding.json"),
        "assess",
    );
    let Action::Branch {
        field,
        equals,
        yes,
        no,
    } = &mut flow.steps[16]
    else {
        panic!()
    };
    assert_eq!(field, "disposition");
    assert_eq!(equals, "recovered");
    assert!(no.is_empty());
    assert!(matches!(&yes[0],Action::Call{target,..} if target=="topology"));
    assert!(matches!(&yes[1],Action::Call{target,..} if target=="maintenance"));
    flow.steps = std::mem::take(yes);
    let current = json!({"node":"a","engineer":"operator","current_observed":"a","current_engineer":"operator","current_link":"up","current_failed":false,"current_remote":"a","current_scheduled":false});
    assert_eq!(
        evaluate(&flow, 2, current.clone())["disposition"],
        "recovered"
    );
    for field in current.as_object().unwrap().keys() {
        let mut changed = current.clone();
        changed[field] = if changed[field].is_boolean() {
            json!(true)
        } else {
            json!("changed")
        };
        assert_eq!(
            evaluate(&flow, 2, changed)["disposition"],
            "escalated",
            "{field}"
        );
    }
}

#[test]
fn network_reads_only_the_imported_device_projection() {
    let app: Value =
        serde_json::from_str(include_str!("../../../examples/network/grounding.json")).unwrap();
    let source: Value =
        serde_json::from_str(include_str!("../../../examples/network/records.json")).unwrap();
    let plan: fastgentic_records::catalog::Plan = serde_json::from_value(source.clone()).unwrap();
    let grant = plan.grant().unwrap();
    let caps = &app["capabilities"];
    assert_eq!(
        caps["topology"]["permissions"],
        json!(["fs:sql", "invoke:sql", grant])
    );
    assert_eq!(caps["topology"]["config"], source);
    let permissions = caps["assess"]["permissions"].as_array().unwrap();
    assert_eq!(
        permissions
            .iter()
            .filter(|v| v.as_str().unwrap().starts_with("sql:"))
            .collect::<Vec<_>>(),
        vec![&json!(grant)]
    );
    let steps = &caps["assess"]["config"]["steps"];
    for call in [&steps[0], &steps[16]["yes"][0]] {
        assert_eq!(call["target"], "topology");
        assert_eq!(call["contract"], "grounding.topology@1");
        assert_eq!(call["request"], json!({"id":{"$field":"node"}}));
    }
}

#[test]
fn portable_cases_recheck_current_records_after_choice() {
    for source in [
        include_str!("../../../examples/network/decisions.json"),
        include_str!("../../../examples/travel/decisions.json"),
    ] {
        let app: Value = serde_json::from_str(source).unwrap();
        let current = &app["capabilities"]["current_record"];
        let plan: fastgentic_records::catalog::Plan =
            serde_json::from_value(current["config"].clone()).unwrap();
        plan.contract().unwrap();
        assert_eq!(
            current["permissions"],
            json!(["fs:sql", "invoke:sql", plan.grant().unwrap()])
        );
        let name = if app["application_id"] == "network" {
            "optical"
        } else {
            "journey"
        };
        let flow = load(source, name);
        let config = &app["capabilities"][name]["config"];
        let steps = config["steps"].as_array().unwrap();
        let open = steps.iter().find(|s| s["target"] == "open_record").unwrap();
        let index = steps
            .iter()
            .position(|s| s["op"] == "human_choice")
            .unwrap()
            + 1;
        assert_eq!(steps[index]["target"], "current_record");
        assert_eq!(steps[index]["input"], json!({"id":"case_id"}));
        assert_eq!(
            steps[index + 2],
            json!({"op":"branch","field":"matched","equals":true,"yes":[],"no":[{"op":"reject"}]})
        );
        // The shared webchat resumes at most eight times per choice.
        // Air skips the seat confirmation and must reach the manager wait.
        let mut vars = if name == "journey" {
            let manager = steps
                .iter()
                .position(|step| step["subscription"] == "review_fare")
                .unwrap();
            // Delivery queues the event. The first resume consumes it.
            let first_choice = index - 1;
            assert!((first_choice..first_choice + 8).contains(&manager));
            assert_eq!(steps[manager]["when"], "requires_manager");
            assert_eq!(steps[manager]["independent"], true);
            assert_eq!(steps[manager - 1]["when"], "advance");
            assert_eq!(steps[manager + 1]["field"], "advance");
            json!({"choice":"journey_no"})
        } else {
            json!({})
        };
        let output = steps[index]["output"].as_object().unwrap();
        assert_eq!(output.len(), open["input"].as_object().unwrap().len() - 2);
        for (column, destination) in output {
            let field = open["input"][column].as_str().unwrap();
            let value = match config["fields"][field].as_str().unwrap() {
                "integer" => json!(1),
                "boolean" => json!(true),
                _ => json!(field),
            };
            vars[field] = value.clone();
            vars[destination.as_str().unwrap()] = value;
        }
        assert_eq!(evaluate(&flow, index + 1, vars.clone())["matched"], true);
        for field in output.values().map(|v| v.as_str().unwrap()) {
            let mut changed = vars.clone();
            changed[field] = match &vars[field] {
                Value::Number(_) => json!(2),
                Value::Bool(_) => json!(false),
                _ => json!("different"),
            };
            assert_eq!(
                evaluate(&flow, index + 1, changed)["matched"],
                false,
                "{field}"
            );
        }
    }
}

#[test]
fn gifted_contribution_is_pinned_to_the_approved_revision_and_balances() {
    let flow = load(
        include_str!("../../../examples/house-buying-assisted/review.json"),
        "buyer_findings",
    );
    let scenario: Value = serde_json::from_str(include_str!(
        "../../../examples/house-buying-assisted/simulation.json"
    ))
    .unwrap();
    let steps = scenario["steps"].as_array().unwrap();
    let decision = steps
        .iter()
        .find(|s| s["findings"]["capability"] == "buyer_findings")
        .unwrap();
    let input = &decision["findings"]["input"];
    assert_eq!(decision["actor"], "buyer_conveyancer");
    assert_eq!(input["publication"], steps[0]["upload"]["digest"]);
    assert_eq!(input["repayable"], false);
    assert_eq!(input["gift"], 2500000);
    assert_eq!(input["revision"], 2);
    for (key, value) in input.as_object().unwrap() {
        assert!(flow.steps.iter().any(|s|matches!(s,Action::Branch{field,equals,yes,no} if field==key && equals==value && yes.is_empty() && matches!(no.as_slice(),[Action::Reject]))),"unbound funding field {key}");
    }
    let index = flow.steps.len() - 1;
    assert_eq!(evaluate(&flow, index, input.clone())["funding"], "MATCH");
    for key in ["gift", "savings", "price", "mortgage", "fees"] {
        let mut altered = input.clone();
        altered[key] = json!(input[key].as_i64().unwrap() + 1);
        assert_eq!(evaluate(&flow, index, altered)["funding"], "BLOCKED");
    }
}
