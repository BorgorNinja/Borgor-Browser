use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use serde_json::Value;

#[derive(Debug, Default)]
pub struct IndexedDbStore {
    root_dir: Option<PathBuf>,
    dbs: HashMap<String, Value>,
}

impl IndexedDbStore {
    pub fn new(root_dir: Option<PathBuf>) -> Self {
        Self {
            root_dir,
            dbs: HashMap::new(),
        }
    }

    pub fn set_data_dir(&mut self, dir: Option<PathBuf>) {
        self.root_dir = dir;
    }

    fn file_path(&self, origin: &str, db_name: &str) -> Option<PathBuf> {
        let dir = self.root_dir.as_ref()?.join("indexeddb");
        let _ = fs::create_dir_all(&dir);
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        origin.hash(&mut h);
        db_name.hash(&mut h);
        Some(dir.join(format!("{:016x}.json", h.finish())))
    }

    fn load_db(&mut self, origin: &str, db_name: &str) -> &mut Value {
        let key = format!("{origin}\0{db_name}");
        if !self.dbs.contains_key(&key) {
            let loaded = self
                .file_path(origin, db_name)
                .and_then(|p| fs::read_to_string(p).ok())
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                .unwrap_or_else(|| serde_json::json!({ "version": 0, "stores": {} }));
            self.dbs.insert(key.clone(), loaded);
        }
        self.dbs.get_mut(&key).unwrap()
    }

    fn flush_db(&self, origin: &str, db_name: &str) {
        let key = format!("{origin}\0{db_name}");
        if let Some(val) = self.dbs.get(&key)
            && let Some(path) = self.file_path(origin, db_name)
            && let Ok(text) = serde_json::to_string_pretty(val)
        {
            let tmp = path.with_extension("json.tmp");
            if fs::write(&tmp, text).is_ok() {
                let _ = fs::rename(&tmp, &path);
            }
        }
    }

    pub fn execute_op(&mut self, origin: &str, payload_json: &str) -> String {
        let Ok(req) = serde_json::from_str::<Value>(payload_json) else {
            return r#"{"ok":false,"error":"invalid json"}"#.to_string();
        };
        let op = req.get("op").and_then(|x| x.as_str()).unwrap_or("");
        let db_name = req.get("db").and_then(|x| x.as_str()).unwrap_or("default");
        let store_name = req.get("store").and_then(|x| x.as_str()).unwrap_or("");
        let key = req.get("key").and_then(|x| x.as_str()).unwrap_or("");

        match op {
            "open" => {
                let req_ver = req.get("version").and_then(|x| x.as_u64()).unwrap_or(1).max(1);
                let db = self.load_db(origin, db_name);
                let old_ver = db.get("version").and_then(|x| x.as_u64()).unwrap_or(0);
                let upgrade_needed = req_ver > old_ver || old_ver == 0;
                if upgrade_needed
                    && let Some(obj) = db.as_object_mut()
                {
                    obj.insert("version".to_string(), Value::Number(req_ver.into()));
                }
                let stores: Vec<String> = db
                    .get("stores")
                    .and_then(|s| s.as_object())
                    .map(|m| m.keys().cloned().collect())
                    .unwrap_or_default();
                self.flush_db(origin, db_name);
                serde_json::json!({
                    "ok": true,
                    "upgradeNeeded": upgrade_needed,
                    "oldVersion": old_ver,
                    "version": req_ver,
                    "stores": stores,
                })
                .to_string()
            }
            "createStore" => {
                let db = self.load_db(origin, db_name);
                if let Some(stores) = db.get_mut("stores").and_then(|s| s.as_object_mut())
                    && !stores.contains_key(store_name)
                {
                    stores.insert(store_name.to_string(), serde_json::json!({}));
                }
                self.flush_db(origin, db_name);
                r#"{"ok":true}"#.to_string()
            }
            "put" => {
                let val = req.get("value").cloned().unwrap_or(Value::Null);
                let db = self.load_db(origin, db_name);
                let stores = db
                    .as_object_mut()
                    .and_then(|o| o.get_mut("stores"))
                    .and_then(|s| s.as_object_mut());
                if let Some(stores) = stores {
                    let entry = stores
                        .entry(store_name.to_string())
                        .or_insert_with(|| serde_json::json!({}));
                    if let Some(map) = entry.as_object_mut() {
                        map.insert(key.to_string(), val);
                    }
                }
                self.flush_db(origin, db_name);
                r#"{"ok":true}"#.to_string()
            }
            "get" => {
                let db = self.load_db(origin, db_name);
                let found = db
                    .get("stores")
                    .and_then(|s| s.get(store_name))
                    .and_then(|st| st.get(key))
                    .cloned();
                match found {
                    Some(v) => serde_json::json!({ "ok": true, "value": v }).to_string(),
                    None => r#"{"ok":true}"#.to_string(),
                }
            }
            "getAll" => {
                let db = self.load_db(origin, db_name);
                let list: Vec<Value> = db
                    .get("stores")
                    .and_then(|s| s.get(store_name))
                    .and_then(|st| st.as_object())
                    .map(|m| m.values().cloned().collect())
                    .unwrap_or_default();
                serde_json::json!({ "ok": true, "values": list }).to_string()
            }
            "getAllKeys" => {
                let db = self.load_db(origin, db_name);
                let list: Vec<Value> = db
                    .get("stores")
                    .and_then(|s| s.get(store_name))
                    .and_then(|st| st.as_object())
                    .map(|m| m.keys().cloned().map(Value::String).collect())
                    .unwrap_or_default();
                serde_json::json!({ "ok": true, "values": list }).to_string()
            }
            "count" => {
                let db = self.load_db(origin, db_name);
                let cnt = db
                    .get("stores")
                    .and_then(|s| s.get(store_name))
                    .and_then(|st| st.as_object())
                    .map(|m| m.len())
                    .unwrap_or(0);
                serde_json::json!({ "ok": true, "value": cnt }).to_string()
            }
            "delete" => {
                let db = self.load_db(origin, db_name);
                if let Some(st) = db
                    .get_mut("stores")
                    .and_then(|s| s.get_mut(store_name))
                    .and_then(|st| st.as_object_mut())
                {
                    st.remove(key);
                }
                self.flush_db(origin, db_name);
                r#"{"ok":true}"#.to_string()
            }
            "clear" => {
                let db = self.load_db(origin, db_name);
                if let Some(st) = db
                    .get_mut("stores")
                    .and_then(|s| s.get_mut(store_name))
                    .and_then(|st| st.as_object_mut())
                {
                    st.clear();
                }
                self.flush_db(origin, db_name);
                r#"{"ok":true}"#.to_string()
            }
            _ => r#"{"ok":false,"error":"unknown op"}"#.to_string(),
        }
    }
}
