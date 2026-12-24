//! Version one pure rules. Only validated scalar CEL trees reach the resolver.
use crate::{Fields, Ty, Vars};
use cel::{
    IdedExpr,
    common::ast::{Expr, LiteralValue},
    parser::PrattParser,
};
use rust_decimal::{Decimal, RoundingStrategy};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

#[derive(Debug, PartialEq, Eq)]
pub enum RuleError {
    Version,
    Limit,
    Syntax,
    Unknown,
    Type,
    DivisionByZero,
    Overflow,
    InvalidDate,
    InvalidRate,
}
use RuleError::*;
type Result<T> = std::result::Result<T, RuleError>;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Rule {
    Cel {
        source: String,
    },
    Decide {
        rows: Vec<Row>,
        fallback: Value,
    },
    Money {
        amount: String,
        rate: String,
        currency: String,
        scale: u32,
        rounding: Rounding,
    },
    LineAmount {
        quantity: String,
        unit_price: String,
        price_currency: String,
        currency: String,
        scale: u32,
        rounding: Rounding,
    },
    Days {
        start: String,
        end: String,
    },
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    when: String,
    value: Value,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rounding {
    HalfEven,
    HalfAway,
}

fn infer(
    node: &IdedExpr,
    fields: &Fields,
    known: &BTreeSet<String>,
    depth: u8,
    remaining: &mut u8,
) -> Result<Ty> {
    use Ty::*;
    if depth > 12 || *remaining == 0 {
        return Err(Limit);
    }
    *remaining -= 1;
    match &node.expr {
        Expr::Literal(LiteralValue::Boolean(_)) => Ok(Boolean),
        Expr::Literal(LiteralValue::Int(_)) => Ok(Integer),
        Expr::Literal(LiteralValue::String(_)) => Ok(Text),
        Expr::Ident(name) if known.contains(name) => match fields.get(name) {
            Some(Integer | Boolean | Text) => Ok(fields[name]),
            _ => Err(Type),
        },
        Expr::Ident(_) => Err(Unknown),
        Expr::Call(call) if call.target.is_none() => {
            let types = call
                .args
                .iter()
                .map(|arg| infer(arg, fields, known, depth + 1, remaining))
                .collect::<Result<Vec<_>>>()?;
            match (call.func_name.as_str(), types.as_slice()) {
                ("_+_" | "_-_" | "_*_" | "_/_" | "_%_", [Integer, Integer]) => Ok(Integer),
                ("_<_" | "_<=_" | "_>_" | "_>=_", [Integer, Integer]) => Ok(Boolean),
                ("_==_" | "_!=_", [a, b]) if a == b => Ok(Boolean),
                ("_&&_" | "_||_", [Boolean, Boolean]) | ("!_", [Boolean]) => Ok(Boolean),
                ("_?_:_", [Boolean, a, b]) if a == b => Ok(*a),
                _ => Err(Type),
            }
        }
        _ => Err(Type),
    }
}
fn expression(source: &str, fields: &Fields, known: &BTreeSet<String>, ty: Ty) -> Result<IdedExpr> {
    if source.len() > 256 {
        return Err(Limit);
    }
    let tree = PrattParser::new()
        .max_recursion_depth(16)
        .max_expression_node_count(48)
        .error_recovery_limit(1)
        .parse(source)
        .map_err(|_| Syntax)?;
    if infer(&tree, fields, known, 0, &mut 48)? != ty {
        return Err(Type);
    }
    Ok(tree)
}

fn resolve(tree: &IdedExpr, ctx: &cel::Context<'_, '_>) -> Result<Value> {
    use cel::{ExecutionError as E, Value as V};
    match V::resolve(tree, ctx) {
        Ok(V::Bool(v)) => Ok(json!(v)),
        Ok(V::Int(v)) => Ok(json!(v)),
        Ok(V::String(v)) => Ok(json!(v.as_str())),
        Err(E::DivisionByZero(_) | E::RemainderByZero(_)) => Err(DivisionByZero),
        Err(E::Overflow(..)) => Err(Overflow),
        _ => Err(Type),
    }
}

fn date(text: &str) -> Result<Date> {
    let bytes = text.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes
            .iter()
            .enumerate()
            .all(|(i, b)| matches!(i, 4 | 7) || b.is_ascii_digit())
    {
        return Err(InvalidDate);
    }
    let year = text[..4].parse().map_err(|_| InvalidDate)?;
    let month = text[5..7]
        .parse::<u8>()
        .map_err(|_| InvalidDate)?
        .try_into()
        .map_err(|_| InvalidDate)?;
    let day = text[8..].parse().map_err(|_| InvalidDate)?;
    Date::from_calendar_date(year, month, day).map_err(|_| InvalidDate)
}

// At most 19 + 9 digits and scale <= 13, so multiplication cannot silently rescale.
fn factor(rate: &str, currency: &str, scale: u32) -> Result<Decimal> {
    if scale > 4
        || currency.len() != 3
        || !currency.bytes().all(|c| c.is_ascii_uppercase())
        || rate.len() > 10
        || rate.bytes().filter(u8::is_ascii_digit).count() > 9
        || !rate.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        || rate.starts_with('.')
        || rate.ends_with('.')
    {
        return Err(InvalidRate);
    }
    Decimal::from_str_exact(rate).map_err(|_| InvalidRate)
}
fn money(minor: i64, rate: Decimal, scale: u32, rounding: &Rounding) -> Result<i64> {
    rounded_minor(
        Decimal::from_i128_with_scale(minor.into(), scale),
        rate,
        scale,
        rounding,
    )
}
fn rounded_minor(amount: Decimal, rate: Decimal, scale: u32, rounding: &Rounding) -> Result<i64> {
    let strategy = match rounding {
        Rounding::HalfEven => RoundingStrategy::MidpointNearestEven,
        Rounding::HalfAway => RoundingStrategy::MidpointAwayFromZero,
    };
    let product = amount.checked_mul(rate).ok_or(Overflow)?;
    let rounded = product.round_dp_with_strategy(scale, strategy);
    let places = scale.checked_sub(rounded.scale()).ok_or(Overflow)?;
    rounded
        .mantissa()
        .checked_mul(10_i128.pow(places))
        .ok_or(Overflow)?
        .try_into()
        .map_err(|_| Overflow)
}

pub type Bindings = BTreeMap<String, Rule>;
pub struct Plan<'a>(BTreeMap<&'a str, Calculation<'a>>);
enum Calculation<'a> {
    Cel(IdedExpr),
    Decide(Vec<(IdedExpr, &'a Value)>, &'a Value),
    Money(&'a str, Decimal, u32, &'a Rounding),
    LineAmount(&'a str, &'a str, &'a str, &'a str, u32, &'a Rounding),
    Days(&'a str, &'a str),
}
pub fn prepare<'a>(
    version: u8,
    bindings: &'a Bindings,
    fields: &Fields,
    known: &BTreeSet<String>,
) -> Result<Plan<'a>> {
    if version != 1 {
        return Err(Version);
    }
    if !(1..=8).contains(&bindings.len()) {
        return Err(Limit);
    }
    let mut plan = BTreeMap::new();
    for (dest, rule) in bindings {
        let ty = *fields.get(dest).ok_or(Unknown)?;
        let require = |key: &str, expected| {
            if !known.contains(key) {
                Err(Unknown)
            } else if fields.get(key) != Some(&expected) {
                Err(Type)
            } else {
                Ok(())
            }
        };
        let calculation = match rule {
            Rule::Cel { source } => Calculation::Cel(expression(source, fields, known, ty)?),
            Rule::Decide { rows, fallback } => {
                if !(1..=8).contains(&rows.len()) {
                    return Err(Limit);
                }
                if !ty.fits(fallback) || rows.iter().any(|r| !ty.fits(&r.value)) {
                    return Err(Type);
                }
                let cases = rows
                    .iter()
                    .map(|r| Ok((expression(&r.when, fields, known, Ty::Boolean)?, &r.value)))
                    .collect::<Result<_>>()?;
                Calculation::Decide(cases, fallback)
            }
            Rule::Money {
                amount,
                rate,
                currency,
                scale,
                rounding,
            } if ty == Ty::Integer => {
                require(amount, Ty::Integer)?;
                Calculation::Money(amount, factor(rate, currency, *scale)?, *scale, rounding)
            }
            Rule::LineAmount {
                quantity,
                unit_price,
                price_currency,
                currency,
                scale,
                rounding,
            } if ty == Ty::Integer => {
                require(quantity, Ty::Integer)?;
                require(unit_price, Ty::Text)?;
                require(price_currency, Ty::Text)?;
                factor("1", currency, *scale)?;
                Calculation::LineAmount(
                    quantity,
                    unit_price,
                    price_currency,
                    currency,
                    *scale,
                    rounding,
                )
            }
            Rule::Days { start, end } if ty == Ty::Integer => {
                require(start, Ty::Text)?;
                require(end, Ty::Text)?;
                Calculation::Days(start, end)
            }
            _ => return Err(Type),
        };
        plan.insert(dest.as_str(), calculation);
    }
    Ok(Plan(plan))
}
impl Plan<'_> {
    pub fn evaluate(&self, vars: &Vars, budget: &mut usize) -> Result<Vars> {
        let mut ctx = cel::Context::empty();
        for (name, value) in vars {
            let scalar = match value {
                Value::Bool(v) => cel::Value::Bool(*v),
                Value::String(v) => cel::Value::String(v.clone().into()),
                Value::Number(n) => cel::Value::Int(n.as_i64().ok_or(Type)?),
                _ => continue,
            };
            ctx.add_variable_from_value(name.clone(), scalar);
        }
        let mut charge = || {
            *budget = budget.checked_sub(1).ok_or(Limit)?;
            Ok(())
        };
        let read_date = |key: &str| date(vars.get(key).and_then(Value::as_str).ok_or(Type)?);
        let mut results = Vars::new();
        for (dest, calc) in &self.0 {
            charge()?;
            let value = match calc {
                Calculation::Cel(tree) => resolve(tree, &ctx)?,
                Calculation::Decide(rows, fallback) => {
                    let mut selected = *fallback;
                    for (tree, value) in rows {
                        charge()?;
                        if resolve(tree, &ctx)? == true {
                            selected = value;
                            break;
                        }
                    }
                    selected.clone()
                }
                Calculation::Money(key, rate, scale, rounding) => {
                    let minor = vars.get(*key).and_then(Value::as_i64).ok_or(Type)?;
                    json!(money(minor, *rate, *scale, rounding)?)
                }
                Calculation::LineAmount(
                    quantity,
                    unit_price,
                    price_currency,
                    currency,
                    scale,
                    rounding,
                ) => {
                    if vars.get(*price_currency).and_then(Value::as_str) != Some(*currency) {
                        return Err(InvalidRate);
                    }
                    let count = vars.get(*quantity).and_then(Value::as_i64).ok_or(Type)?;
                    let price = vars.get(*unit_price).and_then(Value::as_str).ok_or(Type)?;
                    json!(rounded_minor(
                        Decimal::from(count),
                        factor(price, currency, *scale)?,
                        *scale,
                        rounding
                    )?)
                }
                Calculation::Days(start, end) => {
                    json!((read_date(end)? - read_date(start)?).whole_days())
                }
            };
            results.insert((*dest).to_owned(), value);
        }
        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{hint::black_box, time::Instant};

    fn eval(source: &str, x: i64, y: i64) -> Result<Value> {
        let fields =
            serde_json::from_value(json!({"x":"integer","y":"integer","result":"integer"}))
                .unwrap();
        let bindings =
            serde_json::from_value(json!({"result":{"kind":"cel","source":source}})).unwrap();
        let vars: Vars = serde_json::from_value(json!({"x":x,"y":y})).unwrap();
        Ok(
            prepare(1, &bindings, &fields, &vars.keys().cloned().collect())?
                .evaluate(&vars, &mut 8)?["result"]
                .clone(),
        )
    }
    #[test]
    fn typed_and_bounded() {
        assert_eq!(eval("x / y", 1, 0), Err(DivisionByZero));
        assert_eq!(eval("x % y", 1, 0), Err(DivisionByZero));
        assert_eq!(eval("x + y", i64::MAX, 1), Err(Overflow));
        assert_eq!(eval("x / y", i64::MIN, -1), Err(Overflow));
        assert_eq!(eval("x * y", i64::MAX, 2), Err(Overflow));
        assert_eq!(eval("missing + y", 0, 0), Err(Unknown));
        assert_eq!(eval("x + true", 0, 0), Err(Type));
        assert_eq!(eval("x > y", 0, 0), Err(Type));
        assert_eq!(eval("x + 1.0", 0, 0), Err(Type));
        assert_eq!(eval(&"1".repeat(257), 0, 0), Err(Limit));
        for src in [
            "now()",
            "random()",
            "x.y",
            "[1,2].map(z,z)",
            "x[0]",
            "1 + ",
            &"x+".repeat(100),
        ] {
            assert!(eval(src, 1, 2).is_err(), "{src}")
        }
        assert_eq!(eval("x > y && y != 0 ? x / y : 0", 9, 2), Ok(json!(4)));
        assert_eq!(eval("x > y && y != 0 ? x / y : 0", 9, 0), Ok(json!(0)));
    }

    #[test]
    fn exact_prices() {
        use Rounding::*;
        for scale in 0..=4 {
            for (n, even, away) in [(1, 0, 1), (3, 2, 2), (-5, -2, -3), (5, 2, 3)] {
                let half = factor("0.5", "GBP", scale).unwrap();
                assert_eq!(money(n, half, scale, &HalfEven), Ok(even));
                assert_eq!(money(n, half, scale, &HalfAway), Ok(away));
            }
        }
        let bundled = eval("x + y", 6000, 4000).unwrap().as_i64().unwrap();
        let net = eval("x >= 10000 ? x - 1000 : x", bundled, 0)
            .unwrap()
            .as_i64()
            .unwrap();
        assert_eq!(
            money(net, factor("0.20", "EUR", 2).unwrap(), 2, &HalfEven),
            Ok(1800)
        );
        assert_eq!(
            money(i64::MAX, Decimal::from(2), 2, &HalfEven),
            Err(Overflow)
        );
        for rate in ["1e-2", "0.00000000001", "-0.1", "1_0", "2.", "1.2.3"] {
            assert_eq!(factor(rate, "USD", 2), Err(InvalidRate))
        }
        assert_eq!(factor("1", "usd", 2), Err(InvalidRate));
        assert_eq!(factor("1", "USD", 5), Err(InvalidRate));
        assert_eq!(date("2023-02-29"), Err(InvalidDate));
    }
    #[test]
    fn exact_dynamic_unit_prices_round_only_after_multiplication() {
        let mut vars: Vars =
            serde_json::from_value(json!({"n":3,"price":"0.335","unit":"GBP"})).unwrap();
        let fields = serde_json::from_value(
            json!({"n":"integer","price":"text","unit":"text","total":"integer"}),
        )
        .unwrap();
        let known = vars.keys().cloned().collect();
        for (rounding, expected) in [("half_away", 101), ("half_even", 100)] {
            let bindings=serde_json::from_value(json!({"total":{"kind":"line_amount","quantity":"n","unit_price":"price","price_currency":"unit","currency":"GBP","scale":2,"rounding":rounding}})).unwrap();
            let plan = prepare(1, &bindings, &fields, &known).unwrap();
            let evaluate = |v: &Vars| plan.evaluate(v, &mut 1).map(|out| out["total"].clone());
            assert_eq!(evaluate(&vars), Ok(json!(expected)));
            for (key, value, error) in [
                ("unit", json!("USD"), InvalidRate),
                ("price", json!("1e2"), InvalidRate),
                ("n", json!(i64::MAX), Overflow),
            ] {
                let original = vars.insert(key.into(), value).unwrap();
                assert_eq!(evaluate(&vars), Err(error));
                vars.insert(key.into(), original);
            }
        }
    }
    #[test]
    fn snapshot_join_and_cost() {
        let vars: Vars = serde_json::from_value(json!({"x":7,"y":3})).unwrap();
        let fields =
            serde_json::from_value(json!({"x":"integer","y":"integer","z":"integer"})).unwrap();
        let known = vars.keys().cloned().collect();
        let bindings = serde_json::from_value(
            json!({"x":{"kind":"cel","source":"x + y"},"z":{"kind":"cel","source":"x - y"}}),
        )
        .unwrap();
        assert!(matches!(
            prepare(2, &bindings, &fields, &known),
            Err(Version)
        ));
        let plan = prepare(1, &bindings, &fields, &known).unwrap();
        assert_eq!(plan.evaluate(&vars, &mut 1), Err(Limit));
        let expected: Vars = serde_json::from_value(json!({"x":10,"z":4})).unwrap();
        assert_eq!(plan.evaluate(&vars, &mut 2), Ok(expected));
        fn sample(mut work: impl FnMut() -> Vars) -> (u128, u128) {
            let mut samples = Vec::new();
            for _ in 0..1000 {
                let start = Instant::now();
                black_box(work());
                samples.push(start.elapsed().as_nanos());
            }
            samples.sort_unstable();
            (samples[499], samples[949])
        }
        let prepared = sample(|| plan.evaluate(black_box(&vars), &mut 2).unwrap());
        let full = sample(|| {
            prepare(1, black_box(&bindings), &fields, &known)
                .unwrap()
                .evaluate(&vars, &mut 2)
                .unwrap()
        });
        let scalar = sample(|| {
            let x = black_box(&vars)["x"].as_i64().unwrap();
            let y = black_box(&vars)["y"].as_i64().unwrap();
            Vars::from([
                ("x".into(), json!(x.checked_add(y).unwrap())),
                ("z".into(), json!(x.checked_sub(y).unwrap())),
            ])
        });
        println!(
            "1000 pairs p50/p95 ns prepared {prepared:?}, prepare+evaluate {full:?}, checked scalar {scalar:?}"
        );
    }
}
