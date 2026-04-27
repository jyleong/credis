use std::{
    collections::{HashMap, VecDeque},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

// Data Types
#[derive(Debug, Clone)]
pub enum CredisValue {
    String(String),
    List(VecDeque<String>),
    HashMap(HashMap<String, String>),
}

// Entry
pub struct CredisEntry {
    value: CredisValue,
    // Optional expiry time in seconds
    expiry: Option<u64>,
}

impl CredisEntry {
    pub fn is_expired(&self) -> bool {
        if let Some(expiry_time) = self.expiry {
            let current_time = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs();
            current_time >= expiry_time
        } else {
            false
        }
    }
}

// Store
pub struct CredisStore {
    data: HashMap<String, CredisEntry>,
}

impl CredisStore {
    pub fn new() -> Self {
        CredisStore {
            data: HashMap::new(),
        }
    }

    // ── Core key operations ──────────────────────────────────────────────────

    pub fn get(&self, key: &str) -> Option<&CredisEntry> {
        if let Some(entry) = self.data.get(key) {
            if entry.is_expired() {
                None
            } else {
                Some(entry)
            }
        } else {
            None
        }
    }

    pub fn set(&mut self, key: String, value: CredisValue, expiry: Option<u64>) {
        // expiry time if present would be now time plus the given duration
        let expiry_timestamp = expiry.map(|dur| {
            let future_time = SystemTime::now() + Duration::from_secs(dur);
            future_time.duration_since(UNIX_EPOCH).unwrap().as_secs()
        });

        self.data.insert(
            key,
            CredisEntry {
                value,
                expiry: expiry_timestamp,
            },
        );
    }

    pub fn del(&mut self, keys: &[String]) -> usize {
        keys.iter()
            .filter(|k| self.data.remove(k.as_str()).is_some())
            .count() // returns how many keys were actually deleted
    }

    pub fn exists(&self, keys: &[String]) -> usize {
        keys.iter()
            .filter(|k| self.get(k).is_some()) // reuses expiry-aware get()
            .count()
    }

    pub fn keys(&self) -> Vec<String> {
        self.data
            .iter()
            .filter(|(_, entry)| !entry.is_expired())
            .map(|(k, _)| k.clone())
            .collect()
    }

    pub fn rpush(&mut self, key: String, values: Vec<String>) -> Result<usize, &'static str> {
        let credis_entry = self.data.entry(key).or_insert_with(|| CredisEntry {
            value: CredisValue::List(VecDeque::new()),
            expiry: None,
        });

        match &mut credis_entry.value {
            CredisValue::List(list) => {
                for val in values {
                    list.push_back(val);
                }
                Ok(list.len())
            }
            _ => Err("WRONGTYPE Operation against a key holding the wrong kind of value"),

        }
    }

    pub fn lpush(&mut self, key: String, values: Vec<String>) -> Result<usize, &'static str> {
        let credis_entry = self.data.entry(key).or_insert_with(|| CredisEntry {
            value: CredisValue::List(VecDeque::new()),
            expiry: None,
        });

        match &mut credis_entry.value {
            CredisValue::List(list) => {
                for val in values {
                    list.push_front(val);
                }
                Ok(list.len())
            }
            _ => Err("WRONGTYPE Operation against a key holding the wrong kind of value"),

        }
    }

    pub fn lrange(&self, key: &str, start: i64, stop: i64) -> Result<Vec<String>, &'static str> {
        // first get the key, if none, return
        match self.data.get(key) {
            None => Ok(vec![]),
            Some(entry) => match &entry.value {
                CredisValue::List(list) => {
                    let len = list.len() as i64;
                    let start_idx = if start < 0 { len + start } else { start };
                    let stop_idx = if stop < 0 { len + stop } else { stop };

                    if start_idx >= len || stop_idx < 0 || start_idx > stop_idx {
                        return Ok(vec![]); // out of range returns empty list
                    }

                    let start_idx = start_idx.max(0) as usize;
                    let stop_idx = stop_idx.min(len - 1) as usize;

                    Ok(list.iter().skip(start_idx).take(stop_idx - start_idx + 1).cloned().collect())
                }
                _ => Err("WRONGTYPE Operation against a key holding the wrong kind of value"),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_storage_is_empty() {
        let storage = CredisStore::new();
        assert!(storage.get("some_key").is_none());
    }

    #[test]
    fn test_set_and_get_string_value() {
        let mut storage = CredisStore::new();
        let key = "hello".to_string();
        let value = "world".to_string();

        storage.set(key.clone(), CredisValue::String(value.clone()), None);

        let stored_value = storage.get(&key).unwrap();
        match &stored_value.value {
            CredisValue::String(s) => assert_eq!(s, &value),
            _ => panic!("Expected string value"),
        }
        assert!(stored_value.expiry.is_none());
    }

    #[test]
    fn test_set_with_expiry() {
        let mut storage = CredisStore::new();
        let key = "expiring_key".to_string();
        let value = "expiring_value".to_string();

        storage.set(key.clone(), CredisValue::String(value.clone()), Some(60));
        let stored_value = storage.get(&key).unwrap();

        match &stored_value.value {
            CredisValue::String(s) => assert_eq!(s, &value),
            _ => panic!("Expected string value"),
        }
        assert!(stored_value.expiry.is_some());
    }

    #[test]
    fn test_set_overwrite_value() {
        let mut storage = CredisStore::new();
        let key = "test_key".to_string();
        let initial_value = "initial".to_string();
        let new_value = "overwritten".to_string();

        storage.set(key.clone(), CredisValue::String(initial_value.clone()), None);
        storage.set(key.clone(), CredisValue::String(new_value.clone()), None);

        let stored_value = storage.get(&key).unwrap();
        match &stored_value.value {
            CredisValue::String(s) => assert_eq!(s, &new_value),
            _ => panic!("Expected string value"),
        }
    }

    // ── del ──────────────────────────────────────────────────────────────────

    #[test]
    fn test_del_existing_key() {
        let mut storage = CredisStore::new();
        storage.set("k".to_string(), CredisValue::String("v".to_string()), None);

        let deleted = storage.del(&["k".to_string()]);

        assert_eq!(deleted, 1);
        assert!(storage.get("k").is_none());
    }

    #[test]
    fn test_del_nonexistent_key() {
        let mut storage = CredisStore::new();

        let deleted = storage.del(&["ghost".to_string()]);

        assert_eq!(deleted, 0);
    }

    #[test]
    fn test_del_multiple_keys_partial_match() {
        let mut storage = CredisStore::new();
        storage.set("a".to_string(), CredisValue::String("1".to_string()), None);
        storage.set("b".to_string(), CredisValue::String("2".to_string()), None);

        let deleted = storage.del(&["a".to_string(), "b".to_string(), "c".to_string()]);

        assert_eq!(deleted, 2);
        assert!(storage.get("a").is_none());
        assert!(storage.get("b").is_none());
    }

    // ── exists ───────────────────────────────────────────────────────────────

    #[test]
    fn test_exists_returns_count_of_present_keys() {
        let mut storage = CredisStore::new();
        storage.set("x".to_string(), CredisValue::String("1".to_string()), None);
        storage.set("y".to_string(), CredisValue::String("2".to_string()), None);

        let count = storage.exists(&["x".to_string(), "y".to_string(), "z".to_string()]);

        assert_eq!(count, 2);
    }

    #[test]
    fn test_exists_missing_key_returns_zero() {
        let storage = CredisStore::new();

        assert_eq!(storage.exists(&["missing".to_string()]), 0);
    }

    #[test]
    fn test_exists_expired_key_not_counted() {
        let mut storage = CredisStore::new();
        // Set with a 0-second TTL so it expires immediately
        storage.set("ex".to_string(), CredisValue::String("v".to_string()), Some(0u64));

        assert_eq!(storage.exists(&["ex".to_string()]), 0);
    }

    // ── keys ─────────────────────────────────────────────────────────────────

    #[test]
    fn test_keys_returns_all_live_keys() {
        let mut storage = CredisStore::new();
        storage.set("foo".to_string(), CredisValue::String("1".to_string()), None);
        storage.set("bar".to_string(), CredisValue::String("2".to_string()), None);

        let mut keys = storage.keys();
        keys.sort();
        assert_eq!(keys, vec!["bar", "foo"]);
    }

    #[test]
    fn test_keys_excludes_expired_keys() {
        let mut storage = CredisStore::new();
        storage.set("live".to_string(), CredisValue::String("1".to_string()), None);
        storage.set("dead".to_string(), CredisValue::String("2".to_string()), Some(0u64));

        let keys = storage.keys();
        assert!(keys.contains(&"live".to_string()));
        assert!(!keys.contains(&"dead".to_string()));
    }

    #[test]
    fn test_keys_empty_store() {
        let storage = CredisStore::new();
        assert!(storage.keys().is_empty());
    }

    // ── rpush ────────────────────────────────────────────────────────────────

    #[test]
    fn test_rpush_creates_new_list() {
        let mut storage = CredisStore::new();

        let len = storage.rpush("mylist".to_string(), vec!["a".to_string(), "b".to_string()]).unwrap();

        assert_eq!(len, 2);
    }

    #[test]
    fn test_rpush_appends_to_existing_list() {
        let mut storage = CredisStore::new();
        storage.rpush("mylist".to_string(), vec!["a".to_string()]).unwrap();

        let len = storage.rpush("mylist".to_string(), vec!["b".to_string(), "c".to_string()]).unwrap();

        assert_eq!(len, 3);
        // Verify order via lrange
        let items = storage.lrange("mylist", 0, -1).unwrap();
        assert_eq!(items, vec!["a", "b", "c"]);
    }

    #[test]
    fn test_rpush_wrong_type_returns_error() {
        let mut storage = CredisStore::new();
        storage.set("strkey".to_string(), CredisValue::String("v".to_string()), None);

        let result = storage.rpush("strkey".to_string(), vec!["x".to_string()]);

        assert!(result.is_err());
    }

    // ── lpush ────────────────────────────────────────────────────────────────

    #[test]
    fn test_lpush_creates_new_list() {
        let mut storage = CredisStore::new();

        let len = storage.lpush("mylist".to_string(), vec!["a".to_string(), "b".to_string()]).unwrap();

        assert_eq!(len, 2);
    }

    #[test]
    fn test_lpush_prepends_in_order() {
        let mut storage = CredisStore::new();
        storage.lpush("mylist".to_string(), vec!["c".to_string()]).unwrap();
        storage.lpush("mylist".to_string(), vec!["b".to_string()]).unwrap();
        storage.lpush("mylist".to_string(), vec!["a".to_string()]).unwrap();

        let items = storage.lrange("mylist", 0, -1).unwrap();
        assert_eq!(items, vec!["a", "b", "c"]);
    }

    #[test]
    fn test_lpush_wrong_type_returns_error() {
        let mut storage = CredisStore::new();
        storage.set("strkey".to_string(), CredisValue::String("v".to_string()), None);

        let result = storage.lpush("strkey".to_string(), vec!["x".to_string()]);

        assert!(result.is_err());
    }

    // ── lrange ───────────────────────────────────────────────────────────────

    #[test]
    fn test_lrange_full_range() {
        let mut storage = CredisStore::new();
        storage.rpush("l".to_string(), vec!["a".to_string(), "b".to_string(), "c".to_string()]).unwrap();

        let items = storage.lrange("l", 0, -1).unwrap();
        assert_eq!(items, vec!["a", "b", "c"]);
    }

    #[test]
    fn test_lrange_partial_range() {
        let mut storage = CredisStore::new();
        storage.rpush("l".to_string(), vec!["a".to_string(), "b".to_string(), "c".to_string()]).unwrap();

        let items = storage.lrange("l", 0, 1).unwrap();
        assert_eq!(items, vec!["a", "b"]);
    }

    #[test]
    fn test_lrange_negative_indices() {
        let mut storage = CredisStore::new();
        storage.rpush("l".to_string(), vec!["a".to_string(), "b".to_string(), "c".to_string()]).unwrap();

        let items = storage.lrange("l", -2, -1).unwrap();
        assert_eq!(items, vec!["b", "c"]);
    }

    #[test]
    fn test_lrange_out_of_bounds_returns_empty() {
        let mut storage = CredisStore::new();
        storage.rpush("l".to_string(), vec!["a".to_string()]).unwrap();

        let items = storage.lrange("l", 5, 10).unwrap();
        assert!(items.is_empty());
    }

    #[test]
    fn test_lrange_missing_key_returns_empty() {
        let storage = CredisStore::new();

        let items = storage.lrange("nosuchkey", 0, -1).unwrap();
        assert!(items.is_empty());
    }

    #[test]
    fn test_lrange_wrong_type_returns_error() {
        let mut storage = CredisStore::new();
        storage.set("strkey".to_string(), CredisValue::String("v".to_string()), None);

        let result = storage.lrange("strkey", 0, -1);
        assert!(result.is_err());
    }
}