use fastgentic_records::flow::Flow;
use serde_json::Value;

#[test]
fn signed_connector_flows_are_well_typed() {
    for input in [
        include_str!("../../../../examples/network/decisions.json"),
        include_str!("../../../../examples/travel/decisions.json"),
        include_str!("../../../../examples/network/calendar.json"),
        include_str!("../../../../examples/travel/disruption.json"),
    ] {
        let app: Value = serde_json::from_str(input).unwrap();
        for (name, capability) in app["capabilities"].as_object().unwrap() {
            if capability["kind"] == "fastgentic.flow@1" {
                let flow: Flow = serde_json::from_value(capability["config"].clone()).unwrap();
                assert!(flow.validate(), "{name}");
            }
        }
    }
}
