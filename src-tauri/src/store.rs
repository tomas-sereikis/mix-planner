//! Mixes on disk, one JSON file each. Writes are atomic; a deleted mix is moved aside, never erased.
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct Store {
    dir: PathBuf,
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension(format!("tmp{:?}", std::thread::current().id()).replace(['(', ')'], ""));
    fs::write(&tmp, bytes).and_then(|_| fs::rename(&tmp, path)).map_err(|e| format!("Cannot save {}: {e}", path.display()))
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

impl Store {
    pub fn new(dir: PathBuf) -> Result<Self, String> {
        for sub in ["deleted", "history"] {
            fs::create_dir_all(dir.join(sub)).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
        }
        Ok(Self { dir })
    }

    fn path(&self, id: &str) -> Result<PathBuf, String> {
        if id.is_empty() || id.len() > 64 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err("Bad mix id".into());
        }
        Ok(self.dir.join(format!("{id}.json")))
    }

    /// Newest first
    pub fn list(&self) -> Vec<Value> {
        let mut out: Vec<Value> = fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| serde_json::from_slice::<Value>(&fs::read(e.path()).ok()?).ok())
            .map(|m| json!({"id": m["id"], "name": m["name"], "saved": m["saved"], "tracks": m["clips"].as_array().map_or(0, |c| c.len())}))
            .collect();
        out.sort_by_key(|m| std::cmp::Reverse(m["saved"].as_u64()));
        out
    }

    pub fn load(&self, id: &str) -> Result<Value, String> {
        let p = self.path(id)?;
        serde_json::from_slice(&fs::read(&p).map_err(|e| format!("Cannot open the mix: {e}"))?).map_err(|e| format!("The mix file is damaged: {e}"))
    }

    pub fn save(&self, mut mix: Value) -> Result<Value, String> {
        let id = mix["id"].as_str().unwrap_or("").to_string();
        let p = self.path(&id)?;
        if !mix["clips"].is_array() {
            return Err("Not a mix".into());
        }
        mix["saved"] = now_ms().into();
        write_atomic(&p, &serde_json::to_vec_pretty(&mix).unwrap())?;
        Ok(json!({"saved": mix["saved"]}))
    }

    /// Undo steps of a mix, whatever the UI keeps there; none yet: null
    pub fn history(&self, id: &str) -> Result<Value, String> {
        let p = self.history_path(id)?;
        Ok(fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null))
    }

    pub fn save_history(&self, id: &str, history: &Value) -> Result<Value, String> {
        write_atomic(&self.history_path(id)?, history.to_string().as_bytes())?;
        Ok(json!({}))
    }

    fn history_path(&self, id: &str) -> Result<PathBuf, String> {
        let p = self.path(id)?;
        Ok(self.dir.join("history").join(p.file_name().unwrap()))
    }

    pub fn delete(&self, id: &str) -> Result<Value, String> {
        fs::rename(self.path(id)?, self.dir.join("deleted").join(format!("{id}-{}.json", now_ms()))).map_err(|e| format!("Cannot delete the mix: {e}"))?;
        Ok(json!({}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_list_load_delete() {
        let dir = std::env::temp_dir().join(format!("mp-store-{}", now_ms()));
        let s = Store::new(dir.clone()).unwrap();
        s.save(json!({"id": "a-1", "name": "One", "clips": [1, 2]})).unwrap();
        assert_eq!(s.list()[0]["tracks"], 2);
        assert_eq!(s.load("a-1").unwrap()["name"], "One");
        assert!(s.save(json!({"id": "../x", "clips": []})).is_err());
        assert!(s.save(json!({"id": "b"})).is_err());
        s.delete("a-1").unwrap();
        assert!(s.list().is_empty());
        assert_eq!(fs::read_dir(dir.join("deleted")).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
