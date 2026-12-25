use crate::model::{Collection, Document};
use crate::query::get_nested_value;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct FieldIndex {
    pub collection_name: String,
    pub field_path: String,
    entries: HashMap<String, HashSet<String>>,
}

impl FieldIndex {
    pub fn build(collection: &Collection, field_path: impl Into<String>) -> Self {
        let field_path = field_path.into();
        let mut index = Self {
            collection_name: collection.name.clone(),
            field_path,
            entries: HashMap::new(),
        };
        for (id, doc) in &collection.documents {
            index.insert_doc(id, doc);
        }
        index
    }

    pub fn lookup(&self, value: &crate::model::Value) -> Vec<String> {
        let Some(key) = value.as_index_key() else {
            return Vec::new();
        };
        self.entries
            .get(&key)
            .map(|ids| ids.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn insert_doc(&mut self, doc_id: &str, doc: &Document) {
        if let Some(val) = get_nested_value(doc, &self.field_path) {
            if let Some(key) = val.as_index_key() {
                self.entries
                    .entry(key)
                    .or_default()
                    .insert(doc_id.to_string());
            }
        }
    }

    pub fn remove_doc(&mut self, doc_id: &str, doc: &Document) {
        if let Some(val) = get_nested_value(doc, &self.field_path) {
            if let Some(key) = val.as_index_key() {
                if let Some(set) = self.entries.get_mut(&key) {
                    set.remove(doc_id);
                    if set.is_empty() {
                        self.entries.remove(&key);
                    }
                }
            }
        }
    }
}
