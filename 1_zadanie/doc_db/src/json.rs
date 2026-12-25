use crate::error::{DbError, DbResult};
use crate::model::{Collection, Document};
use std::collections::HashMap;

pub fn serialize_collections(collections: &HashMap<String, Collection>) -> String {
    let raw: HashMap<&String, Vec<&Document>> = collections
        .iter()
        .map(|(name, col)| (name, col.documents.values().collect()))
        .collect();
    serde_json::to_string_pretty(&raw).unwrap_or_else(|_| "{}".to_string())
}

pub fn deserialize_collections(input: &str) -> DbResult<HashMap<String, Collection>> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Ok(HashMap::new());
    }

    let raw: HashMap<String, Vec<Document>> = serde_json::from_str(trimmed)
        .map_err(|e| DbError::ParseError(format!("Ошибка JSON: {}", e)))?;

    let mut collections = HashMap::new();
    for (col_name, docs) in raw {
        let mut col = Collection::new(&col_name);
        for doc in docs {
            let (id, prepared) = col.prepare_document(doc)?;
            col.documents.insert(id, prepared);
        }
        collections.insert(col_name, col);
    }
    Ok(collections)
}