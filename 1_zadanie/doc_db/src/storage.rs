use crate::error::DbResult;
use crate::json::{deserialize_collections, serialize_collections};
use crate::model::Collection;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct FileStorage {
    path: PathBuf,
}

impl FileStorage {
    pub fn new(path: impl AsRef<Path>) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load_or_create(&self) -> DbResult<HashMap<String, Collection>> {
        if !self.path.exists() {
            if let Some(parent) = self.path.parent() {
                if !parent.as_os_str().is_empty() {
                    fs::create_dir_all(parent)?;
                }
            }
            let empty = HashMap::new();
            self.save_atomic(&empty)?;
            return Ok(empty);
        }

        let content = fs::read_to_string(&self.path)?;
        if content.trim().is_empty() {
            return Ok(HashMap::new());
        }

        deserialize_collections(&content)
    }

    pub fn save_atomic(&self, collections: &HashMap<String, Collection>) -> DbResult<()> {
        let serialized = serialize_collections(collections);
        let tmp_path = self.temp_path();

        {
            let mut tmp_file = File::create(&tmp_path)?;
            tmp_file.write_all(serialized.as_bytes())?;
            tmp_file.sync_all()?;
        }

        fs::rename(&tmp_path, &self.path)?;
        Ok(())
    }

    fn temp_path(&self) -> PathBuf {
        let mut os_str = self.path.as_os_str().to_os_string();
        os_str.push(".tmp");
        PathBuf::from(os_str)
    }
}