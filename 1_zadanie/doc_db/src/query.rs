use crate::error::{DbError, DbResult};
use crate::model::{Document, Value};
use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CompareOp {
    Eq,
    Ne,
    Gt,
    Lt,
}

pub fn get_nested_value<'a>(doc: &'a Document, path: &str) -> Option<&'a Value> {
    let mut parts = path.split('.');
    let first = parts.next()?;
    let mut current = doc.get(first)?;

    for part in parts {
        match current {
            Value::Object(map) => current = map.get(part)?,
            _ => return None,
        }
    }
    Some(current)
}

pub fn matches_query(doc: &Document, query: &Document) -> DbResult<bool> {
    for (raw_key, condition_val) in query {
        if let Some((path, op)) = parse_key_operator(raw_key) {
            if !eval_condition(get_nested_value(doc, path), op, condition_val)? {
                return Ok(false);
            }
            continue;
        }

        if let Value::Object(op_map) = condition_val {
            if !op_map.is_empty() && op_map.keys().all(|k| parse_operator_token(k).is_some()) {
                let target = get_nested_value(doc, raw_key);
                for (op_token, expected) in op_map {
                    let op = parse_operator_token(op_token).unwrap();
                    if !eval_condition(target, op, expected)? {
                        return Ok(false);
                    }
                }
                continue;
            }
        }

        if !eval_condition(get_nested_value(doc, raw_key), CompareOp::Eq, condition_val)? {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn apply_partial_update(doc: &mut Document, update_dict: &Document) -> DbResult<()> {
    if update_dict.contains_key("_id") {
        return Err(DbError::InvalidQuery(
            "Изменение системного поля '_id' запрещено".into(),
        ));
    }

    for (key, new_val) in update_dict {
        doc.insert(key.clone(), new_val.clone());
    }
    Ok(())
}

fn parse_operator_token(token: &str) -> Option<CompareOp> {
    match token.trim() {
        "=" | "==" | "$eq" => Some(CompareOp::Eq),
        "!=" | "$ne" => Some(CompareOp::Ne),
        ">" | "$gt" => Some(CompareOp::Gt),
        "<" | "$lt" => Some(CompareOp::Lt),
        _ => None,
    }
}

fn parse_key_operator(raw_key: &str) -> Option<(&str, CompareOp)> {
    let trimmed = raw_key.trim();
    for suffix in ["!=", ">", "<"] {
        if let Some(prefix) = trimmed.strip_suffix(suffix) {
            let path = prefix.trim();
            if !path.is_empty() {
                return parse_operator_token(suffix).map(|op| (path, op));
            }
        }
    }
    None
}

fn eval_condition(actual: Option<&Value>, op: CompareOp, expected: &Value) -> DbResult<bool> {
    match op {
        CompareOp::Eq => Ok(actual == Some(expected)),
        CompareOp::Ne => Ok(actual != Some(expected)),
        CompareOp::Gt | CompareOp::Lt => {
            let Some(act_val) = actual else {
                return Ok(false);
            };
            let Some(ord) = compare_values(act_val, expected)? else {
                return Ok(false);
            };
            Ok(match op {
                CompareOp::Gt => ord == Ordering::Greater,
                CompareOp::Lt => ord == Ordering::Less,
                _ => unreachable!(),
            })
        }
    }
}

fn compare_values(a: &Value, b: &Value) -> DbResult<Option<Ordering>> {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Ok(Some(x.cmp(y))),
        (Value::Float(x), Value::Float(y)) => Ok(x.partial_cmp(y)),
        (Value::Int(x), Value::Float(y)) => Ok((*x as f64).partial_cmp(y)),
        (Value::Float(x), Value::Int(y)) => Ok(x.partial_cmp(&(*y as f64))),
        (Value::String(x), Value::String(y)) => Ok(Some(x.cmp(y))),
        (Value::Bool(x), Value::Bool(y)) => Ok(Some(x.cmp(y))),
        _ => Err(DbError::InvalidQuery(
            "Операторы '>' и '<' применимы только к сравнимым примитивам (числа, строки, bool)".into(),
        )),
    }
}
