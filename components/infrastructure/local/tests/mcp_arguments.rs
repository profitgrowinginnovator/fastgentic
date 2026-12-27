#[path = "../src/mcp/arguments.rs"]
mod arguments;

use arguments::Schema;
use serde_json::json;

#[test]
fn caller_can_supply_only_the_bounded_fields() {
    let fixed = json!({"case_id":"assigned"});
    let mut spec = json!({"type":"object","additionalProperties":false,
        "properties":{"note":{"type":"string","minLength":1,"maxLength":2},
                      "day":{"type":"integer","minimum":1,"maximum":365}},
        "required":["note","day"]});
    let schema = Schema::load(&spec, &fixed).unwrap();
    let valid = json!({"day":32,"note":"é猫"});
    assert_eq!(
        schema.bind(&fixed, valid.as_object().unwrap()).unwrap(),
        json!({"day":32,"note":"é猫","case_id":"assigned"})
    );
    for invalid in [
        json!({"day":0,"note":"y"}),
        json!({"day":1.5,"note":"y"}),
        json!({"day":1,"note":"yes"}),
        json!({"day":1}),
        json!({"day":1,"case_id":"foreign"}),
    ] {
        assert!(schema.bind(&fixed, invalid.as_object().unwrap()).is_none());
    }
    assert!(Schema::load(&spec, &json!({"day":1})).is_none());
    spec["additionalProperties"] = json!(true);
    assert!(Schema::load(&spec, &fixed).is_none());
    spec["additionalProperties"] = json!(false);
    spec["properties"]["note"]["pattern"] = json!(".*");
    assert!(Schema::load(&spec, &fixed).is_none());
}

#[test]
fn existing_zero_argument_tools_keep_their_fixed_input() {
    let fixed = json!({"case_id":"assigned"});
    let schema = Schema::load(
        &json!({"type":"object","properties":{},"additionalProperties":false}),
        &fixed,
    )
    .unwrap();
    assert_eq!(
        schema.bind(&fixed, json!({}).as_object().unwrap()),
        Some(fixed.clone())
    );
    assert!(
        schema
            .bind(&fixed, json!({"case_id":"foreign"}).as_object().unwrap())
            .is_none()
    );
}

#[test]
fn string_constant_filters_unassigned_values_before_dispatch() {
    let mut spec = json!({"type":"object","additionalProperties":false,
        "properties":{"item":{"type":"string","minLength":1,"maxLength":2,"const":"é猫"}},
        "required":["item"]});
    let fixed = json!({});
    let schema = Schema::load(&spec, &fixed).unwrap();
    for (item, allowed) in [("é猫", true), ("é犬", false), ("É猫", false)] {
        let input = json!({"item":item});
        assert_eq!(
            schema.bind(&fixed, input.as_object().unwrap()).is_some(),
            allowed
        );
    }
    for invalid in [json!(null), json!(1), json!(""), json!("abc")] {
        spec["properties"]["item"]["const"] = invalid;
        assert!(Schema::load(&spec, &fixed).is_none());
    }
}
