use crate::error::{DbError, DbResult};
use crate::index::FieldIndex;
use crate::model::{Collection, Document};
use crate::query::{apply_partial_update, matches_query};
use crate::storage::FileStorage;
use std::collections::HashMap;
use std::path::Path;

pub struct Database {
    pub name: String,
    storage: FileStorage,
    collections: HashMap<String, Collection>,
    active_index: Option<FieldIndex>,
}

impl Database {
    pub fn connect(name: impl Into<String>, path: impl AsRef<Path>) -> DbResult<Self> {
        let storage = FileStorage::new(path);
        let collections = storage.load_or_create()?;
        Ok(Self {
            name: name.into(),
            storage,
            collections,
            active_index: None,
        })
    }

    pub fn save(&self) -> DbResult<()> {
        self.storage.save_atomic(&self.collections)
    }

    pub fn create_collection(&mut self, name: impl Into<String>) -> DbResult<()> {
        let col_name = name.into();
        if self.collections.contains_key(&col_name) {
            return Err(DbError::CollectionAlreadyExists(col_name));
        }
        self.collections
            .insert(col_name.clone(), Collection::new(col_name));
        Ok(())
    }

    pub fn drop_collection(&mut self, name: &str) -> DbResult<()> {
        if self.collections.remove(name).is_none() {
            return Err(DbError::CollectionNotFound(name.to_string()));
        }
        if let Some(idx) = &self.active_index {
            if idx.collection_name == name {
                self.active_index = None;
            }
        }
        Ok(())
    }

    pub fn list_collections(&self) -> Vec<String> {
        let mut names: Vec<String> = self.collections.keys().cloned().collect();
        names.sort();
        names
    }

    pub fn create_index(&mut self, collection_name: &str, field_path: impl Into<String>) -> DbResult<()> {
        let col = self.get_collection(collection_name)?;
        self.active_index = Some(FieldIndex::build(col, field_path));
        Ok(())
    }

    pub fn insert_one(&mut self, collection_name: &str, document: Document) -> DbResult<String> {
        let (id, prepared) = {
            let col = self.get_collection_mut(collection_name)?;
            col.prepare_document(document)?
        };

        if let Some(idx) = &mut self.active_index {
            if idx.collection_name == collection_name {
                idx.insert_doc(&id, &prepared);
            }
        }

        let col = self.get_collection_mut(collection_name)?;
        col.documents.insert(id.clone(), prepared);
        Ok(id)
    }

    pub fn insert_many(
        &mut self,
        collection_name: &str,
        documents_list: Vec<Document>,
    ) -> DbResult<Vec<String>> {
        let mut prepared_batch = Vec::with_capacity(documents_list.len());
        let mut seen_ids = std::collections::HashSet::new();

        {
            let col = self.get_collection_mut(collection_name)?;
            for doc in documents_list {
                let (id, prepared) = col.prepare_document(doc)?;
                if !seen_ids.insert(id.clone()) {
                    return Err(DbError::DuplicateId(id));
                }
                prepared_batch.push((id, prepared));
            }
        }

        let mut inserted_ids = Vec::with_capacity(prepared_batch.len());
        for (id, prepared) in prepared_batch {
            if let Some(idx) = &mut self.active_index {
                if idx.collection_name == collection_name {
                    idx.insert_doc(&id, &prepared);
                }
            }
            let col = self.get_collection_mut(collection_name)?;
            col.documents.insert(id.clone(), prepared);
            inserted_ids.push(id);
        }

        Ok(inserted_ids)
    }

    pub fn find(&self, collection_name: &str, query_dict: &Document) -> DbResult<Vec<Document>> {
        let col = self.get_collection(collection_name)?;

        if let Some(idx) = &self.active_index {
            if idx.collection_name == collection_name {
                if let Some(target_val) = query_dict.get(&idx.field_path) {
                    if target_val.as_index_key().is_some() {
                        let candidate_ids = idx.lookup(target_val);
                        let mut results = Vec::new();
                        for id in candidate_ids {
                            if let Some(doc) = col.documents.get(&id) {
                                if matches_query(doc, query_dict)? {
                                    results.push(doc.clone());
                                }
                            }
                        }
                        return Ok(results);
                    }
                }
            }
        }

        let mut results = Vec::new();
        for doc in col.documents.values() {
            if matches_query(doc, query_dict)? {
                results.push(doc.clone());
            }
        }
        Ok(results)
    }

    pub fn update(
        &mut self,
        collection_name: &str,
        query_dict: &Document,
        update_dict: &Document,
    ) -> DbResult<usize> {
        let matching_ids: Vec<String> = self.find_matching_ids(collection_name, query_dict)?;

        let mut updated_count = 0;
        for id in matching_ids {
            let (old_doc, new_doc) = {
                let col = self.get_collection_mut(collection_name)?;
                let doc = col.documents.get_mut(&id).unwrap();
                let old_snapshot = doc.clone();
                apply_partial_update(doc, update_dict)?;
                (old_snapshot, doc.clone())
            };

            if let Some(idx) = &mut self.active_index {
                if idx.collection_name == collection_name {
                    idx.remove_doc(&id, &old_doc);
                    idx.insert_doc(&id, &new_doc);
                }
            }
            updated_count += 1;
        }

        Ok(updated_count)
    }

    pub fn delete(&mut self, collection_name: &str, query_dict: &Document) -> DbResult<usize> {
        let matching_ids: Vec<String> = self.find_matching_ids(collection_name, query_dict)?;

        let deleted_count = matching_ids.len();
        for id in matching_ids {
            let removed_doc = {
                let col = self.get_collection_mut(collection_name)?;
                col.documents.remove(&id)
            };

            if let (Some(doc), Some(idx)) = (removed_doc, &mut self.active_index) {
                if idx.collection_name == collection_name {
                    idx.remove_doc(&id, &doc);
                }
            }
        }

        Ok(deleted_count)
    }

    fn find_matching_ids(&self, collection_name: &str, query_dict: &Document) -> DbResult<Vec<String>> {
        let col = self.get_collection(collection_name)?;
        let mut ids = Vec::new();
        for (id, doc) in &col.documents {
            if matches_query(doc, query_dict)? {
                ids.push(id.clone());
            }
        }
        Ok(ids)
    }

    fn get_collection(&self, name: &str) -> DbResult<&Collection> {
        self.collections
            .get(name)
            .ok_or_else(|| DbError::CollectionNotFound(name.to_string()))
    }

    fn get_collection_mut(&mut self, name: &str) -> DbResult<&mut Collection> {
        self.collections
            .get_mut(name)
            .ok_or_else(|| DbError::CollectionNotFound(name.to_string()))
    }
}