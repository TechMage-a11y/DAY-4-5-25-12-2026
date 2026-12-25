use crate::error::{DbError, DbResult};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    Array(Vec<Value>),
    Object(HashMap<String, Value>),
}

impl Value {
    pub fn as_index_key(&self) -> Option<String> {
        match self {
            Value::Null => Some("null".to_string()),
            Value::Bool(b) => Some(format!("bool:{}", b)),
            Value::Int(i) => Some(format!("int:{}", i)),
            Value::Float(f) => Some(format!("float:{}", f.to_bits())),
            Value::String(s) => Some(format!("str:{}", s)),
            Value::Array(_) | Value::Object(_) => None,
        }
    }
}

pub type Document = HashMap<String, Value>;

#[derive(Debug, Clone)]
pub struct Collection {
    pub name: String,
    pub documents: HashMap<String, Document>,
    id_counter: u64,
}

impl Collection {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            documents: HashMap::new(),
            id_counter: 0,
        }
    }

    pub fn from_documents(name: impl Into<String>, docs: HashMap<String, Document>) -> Self {
        let counter = docs.len() as u64;
        Self {
            name: name.into(),
            documents: docs,
            id_counter: counter,
        }
    }

    pub fn generate_id(&mut self) -> String {
        loop {
            self.id_counter += 1;
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let candidate = format!("doc_{}_{}", nanos, self.id_counter);
            if !self.documents.contains_key(&candidate) {
                return candidate;
            }
        }
    }

    pub fn prepare_document(&mut self, mut doc: Document) -> DbResult<(String, Document)> {
        let id = match doc.get("_id") {
            Some(Value::String(s)) if !s.trim().is_empty() => s.clone(),
            Some(_) => return Err(DbError::InvalidIdType),
            None => {
                let generated = self.generate_id();
                doc.insert("_id".to_string(), Value::String(generated.clone()));
                generated
            }
        };

        if self.documents.contains_key(&id) {
            return Err(DbError::DuplicateId(id));
        }

        Ok((id, doc))
    }
}
