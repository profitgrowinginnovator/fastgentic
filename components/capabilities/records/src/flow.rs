use crate::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flow {
    pub fields: Fields,
    pub inputs: BTreeSet<String>,
    pub steps: Vec<Action>,
    pub outputs: BTreeMap<String, String>,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Set {
        into: String,
        value: Value,
    },
    Add {
        into: String,
        left: String,
        right: String,
    },
    Branch {
        field: String,
        equals: Value,
        yes: Vec<Action>,
        no: Vec<Action>,
    },
    ForEach {
        items: String,
        item: String,
        limit: usize,
        body: Vec<Action>,
    },
    Call {
        target: String,
        contract: String,
        input: BTreeMap<String, String>,
        output: BTreeMap<String, String>,
        #[serde(default)]
        child: Option<ChildPolicy>,
    },
    HumanChoice {
        when: Option<String>,
        assignee: String,
        #[serde(default)]
        independent: bool,
        subscription: String,
        choices: BTreeSet<String>,
        into: String,
        #[serde(default)]
        note_into: Option<String>,
        timeout_ms: u64,
    },
    Reject,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChildPolicy {
    pub scopes: BTreeSet<String>,
    pub timeout_ms: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub step: usize,
    pub vars: Vars,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting_until: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child: Option<String>,
}
fn output_selector(value: &str) -> bool {
    identifier(value)
        || (value.starts_with('/')
            && value.len() <= 256
            && value.split('/').count() <= 9
            && value
                .split('~')
                .skip(1)
                .all(|token| token.starts_with(['0', '1']))
            && !value.chars().any(char::is_control))
}

impl Flow {
    pub fn validate(&self) -> bool {
        let mut known = self.inputs.clone();
        valid_fields(&self.fields)
            && known.iter().all(|k| self.fields.contains_key(k))
            && !self.steps.is_empty()
            && self.block(&self.steps, &mut known, 0)
            && !self.outputs.is_empty()
            && self
                .outputs
                .iter()
                .all(|(k, v)| identifier(k) && known.contains(v))
    }
    fn block(&self, actions: &[Action], known: &mut BTreeSet<String>, depth: usize) -> bool {
        if depth > 8 || actions.len() > 32 {
            return false;
        }
        for action in actions {
            let ok = match action {
                Action::Set { into, value } => {
                    self.fields.get(into).is_some_and(|ty| ty.fits(value)) && {
                        known.insert(into.clone());
                        true
                    }
                }
                Action::Add { into, left, right } => {
                    [into, left, right]
                        .iter()
                        .all(|k| self.fields.get(*k) == Some(&Ty::Integer))
                        && known.contains(left)
                        && known.contains(right)
                        && {
                            known.insert(into.clone());
                            true
                        }
                }
                Action::Branch {
                    field,
                    equals,
                    yes,
                    no,
                } => {
                    let mut a = known.clone();
                    let mut b = known.clone();
                    if !known.contains(field)
                        || !self.fields.get(field).is_some_and(|t| t.fits(equals))
                        || !self.block(yes, &mut a, depth + 1)
                        || !self.block(no, &mut b, depth + 1)
                    {
                        return false;
                    }
                    *known = a.intersection(&b).cloned().collect();
                    true
                }
                Action::ForEach {
                    items,
                    item,
                    limit,
                    body,
                } => {
                    let mut inside = known.clone();
                    inside.insert(item.clone());
                    known.contains(items)
                        && self.fields.get(items) == Some(&Ty::Integers)
                        && self.fields.get(item) == Some(&Ty::Integer)
                        && (1..=128).contains(limit)
                        && self.block(body, &mut inside, depth + 1)
                }
                Action::Call {
                    target,
                    contract,
                    input,
                    output,
                    child,
                } => {
                    identifier(target)
                        && child.as_ref().is_none_or(|policy| {
                            depth == 0
                                && (1..=86_400_000).contains(&policy.timeout_ms)
                                && policy.scopes.len() <= 64
                                && policy
                                    .scopes
                                    .iter()
                                    .all(|s| !s.is_empty() && s.len() <= 256)
                        })
                        && !contract.is_empty()
                        && contract.len() <= 128
                        && input
                            .iter()
                            .all(|(k, v)| identifier(k) && known.contains(v))
                        && output
                            .iter()
                            .all(|(k, v)| output_selector(k) && self.fields.contains_key(v))
                        && {
                            known.extend(output.values().cloned());
                            true
                        }
                }
                Action::HumanChoice {
                    when,
                    assignee,
                    subscription,
                    choices,
                    into,
                    note_into,
                    timeout_ms,
                    independent,
                } => {
                    depth == 0
                        && when.as_ref().is_none_or(|field| {
                            known.contains(field)
                                && self.fields.get(field) == Some(&Ty::Boolean)
                                && known.contains(into)
                        })
                        && (identifier(assignee) || (assignee == "$actor" && !independent))
                        && identifier(subscription)
                        && !matches!(subscription.as_str(), "effects" | "retry")
                        && (1..=86_400_000).contains(timeout_ms)
                        && (1..=32).contains(&choices.len())
                        && choices
                            .iter()
                            .all(|choice| !choice.is_empty() && choice.len() <= 128)
                        && self.fields.get(into) == Some(&Ty::Text)
                        && note_into.as_ref().is_none_or(|note| {
                            note != into
                                && self.fields.get(note) == Some(&Ty::Text)
                                && (when.is_none() || known.contains(note))
                        })
                        && {
                            known.extend(note_into.iter().cloned());
                            known.insert(into.clone());
                            true
                        }
                }
                Action::Reject => true,
            };
            if !ok {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::Flow;
    use serde_json::{Value, json};

    #[test]
    fn durable_calls_require_a_bounded_top_level_wait_and_valid_output_selectors() {
        let call = json!({
            "op":"call","target":"retrieve","contract":"knowledge.retrieve@1",
            "input":{"query":"query"},
            "output":{"/citations/0/text":"evidence"},
            "child":{"scopes":["document:public"],"timeout_ms":1000}
        });
        let mut config = json!({
            "fields":{"query":"text","evidence":"text"},
            "inputs":["query"],
            "steps":[call],
            "outputs":{"evidence":"evidence"}
        });
        let validate = |value: &Value| {
            serde_json::from_value::<Flow>(value.clone())
                .unwrap()
                .validate()
        };
        assert!(validate(&config));
        config["steps"][0]["output"] = json!({"/citations/~2/text":"evidence"});
        assert!(!validate(&config));
        config["steps"][0]["output"] = json!({"evidence":"evidence"});
        assert!(validate(&config));
        config["steps"][0]["child"]["timeout_ms"] = json!(0);
        assert!(!validate(&config));
        config["steps"] = json!([{
            "op":"branch","field":"query","equals":"q","yes":[call],"no":[call]
        }]);
        assert!(!validate(&config));
    }

    #[test]
    fn execution_actor_can_only_be_assigned_to_non_independent_work() {
        let mut definition = json!({
            "fields":{"decision":"text"},
            "inputs":[],
            "steps":[{
                "op":"human_choice","assignee":"$actor","subscription":"review",
                "choices":["record_review"],"into":"decision","timeout_ms":1000
            }],
            "outputs":{"decision":"decision"}
        });
        let valid = |input: &Value| {
            serde_json::from_value::<Flow>(input.clone())
                .unwrap()
                .validate()
        };
        assert!(valid(&definition));
        definition["steps"][0]["independent"] = json!(true);
        assert!(!valid(&definition));
        definition["steps"][0]["assignee"] = json!("second_reviewer");
        assert!(valid(&definition));
    }

    #[test]
    fn conditional_human_task_requires_a_typed_condition_and_a_default_answer() {
        let definition: Value = serde_json::from_str(include_str!(
            "../../../../examples/travel/approval/application.json"
        ))
        .unwrap();
        let config = &definition["capabilities"]["itinerary"]["config"];
        let flow: Flow = serde_json::from_value(config.clone()).unwrap();
        assert!(flow.validate());
        let mut invalid = config.clone();
        let steps = invalid["steps"].as_array_mut().unwrap();
        steps.retain(|s| !(s["op"] == "set" && s["into"] == "decision"));
        assert!(!serde_json::from_value::<Flow>(invalid).unwrap().validate());
        let mut invalid = config.clone();
        invalid["fields"]["needs_manager"] = json!("text");
        assert!(!serde_json::from_value::<Flow>(invalid).unwrap().validate());
    }
}
