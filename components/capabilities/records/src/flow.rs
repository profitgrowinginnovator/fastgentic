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
    },
    Reject,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub step: usize,
    pub vars: Vars,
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
                } => {
                    identifier(target)
                        && !contract.is_empty()
                        && contract.len() <= 128
                        && input
                            .iter()
                            .all(|(k, v)| identifier(k) && known.contains(v))
                        && output
                            .iter()
                            .all(|(k, v)| identifier(k) && self.fields.contains_key(v))
                        && {
                            known.extend(output.values().cloned());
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
