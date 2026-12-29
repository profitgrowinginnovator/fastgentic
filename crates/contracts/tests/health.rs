use fastgentic_contracts::{
    execution::{Request, Response},
    health::HealthStatus,
};
use serde_json::{Value, json};

fn decode(value: Value) -> serde_json::Result<Response> {
    serde_json::from_value(json!({"type":"health","value":value}))
}

#[test]
fn normalize_both_prior_shapes_and_keep_opaque_versions() {
    for (value, provider, version) in [
        (json!({"sqlite":"3.42.0","schema":1}), "sqlite", "3.42.0"),
        (
            json!({"provider":"future.store/α","version":"build A","schema":1}),
            "future.store/α",
            "build A",
        ),
    ] {
        let response = decode(value).unwrap();
        assert!(response.answers(&Request::Health, "tenant"));
        assert!(!response.answers(&Request::Ready { now: 0, limit: 1 }, "tenant"));
        let Response::Health(report) = response else {
            panic!()
        };
        assert!(report.ready && report.compatible());
        assert_eq!(
            (report.provider.as_str(), report.version.as_str()),
            (provider, version)
        );
        assert_eq!(report.health, HealthStatus::Healthy);
        assert_eq!(serde_json::to_value(report).unwrap()["contract_version"], 1);
    }
}

#[test]
fn versioned_health_readiness_and_strict_shape() {
    let value = json!({"contract_version":1,"provider":"future","version":"3","schema":1,"health":"degraded","ready":false});
    let Response::Health(report) = decode(value.clone()).unwrap() else {
        panic!()
    };
    assert!(report.compatible() && !report.ready);
    assert_eq!(report.health, HealthStatus::Degraded);
    for changes in [
        json!({"contract_version":2}),
        json!({"schema":2}),
        json!({"schema":-1}),
        json!({"provider":" "}),
        json!({"version":null}),
        json!({"health":"unknown"}),
        json!({"ready":"true"}),
        json!({"sqlite":"other"}),
        json!({"health":"unhealthy","ready":true}),
    ] {
        let mut bad = value.clone();
        bad.as_object_mut()
            .unwrap()
            .extend(changes.as_object().unwrap().clone());
        assert!(decode(bad).is_err());
    }
    for key in ["contract_version", "version", "health", "ready"] {
        let mut partial = value.clone();
        partial.as_object_mut().unwrap().remove(key);
        assert!(decode(partial).is_err());
    }
}

#[test]
fn waiting_candidates_must_be_distinct_bounded_ids() {
    let request = Request::Waiting {
        route: "review".into(),
        subscription: "decision".into(),
    };
    let accepts = |ids| Response::Ids(ids).answers(&request, "tenant");
    assert!(accepts(vec![]));
    assert!(accepts((0..24).map(|i| format!("case-{i}")).collect()));
    assert!(!accepts((0..25).map(|i| format!("case-{i}")).collect()));
    assert!(!accepts(vec!["a".into(), "a".into()]));
    for bad in ["", "../a", "a b", &"x".repeat(161)] {
        assert!(!accepts(vec![bad.into()]));
    }
}
