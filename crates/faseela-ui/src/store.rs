//! A tiny typed key/value store for application data and settings.
//!
//! A [`Store`] is the application's shared blackboard: string, boolean,
//! and integer values under string keys, with a plain-text encoding for
//! persistence. The application persists [`Store::encode`] output wherever
//! it keeps its own data (for example `eframe` storage) and restores it
//! with [`Store::decode`]. Extensions read and write the same store, so it
//! is also how the application and its extensions share data.
//!
//! ```
//! use faseela_ui::store::Store;
//!
//! let mut store = Store::new();
//! store.set("theme", "dark");
//! store.set_bool("compact", true);
//! store.set_i64("open-note", 3);
//! assert_eq!(store.get("theme"), Some("dark"));
//! assert_eq!(store.get_bool("compact"), Some(true));
//! assert_eq!(store.get_i64("open-note"), Some(3));
//!
//! let saved = store.encode();
//! let restored = Store::decode(&saved);
//! assert_eq!(restored, store);
//! ```
//!
//! There is deliberately no file I/O, no backend, and no change
//! notification in this type: persistence is one string the application
//! owns, and change detection is a string comparison away
//! (`store.encode()` before and after a frame).

use std::collections::HashMap;

/// Typed key/value storage with a plain-text encoding.
///
/// Keys and values are strings; booleans and integers are stored as their
/// plain text forms (`"true"`, `"42"`), so the encoded form stays readable.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Store {
    values: HashMap<String, String>,
}

impl Store {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Store a string value under `key`, replacing any previous value.
    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.values.insert(key.into(), value.into());
    }

    /// Store a boolean value under `key`.
    pub fn set_bool(&mut self, key: impl Into<String>, value: bool) {
        self.set(key, value.to_string());
    }

    /// Store an integer value under `key`.
    pub fn set_i64(&mut self, key: impl Into<String>, value: i64) {
        self.set(key, value.to_string());
    }

    /// The string value under `key`, or `None` when absent.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    /// The boolean value under `key`, or `None` when absent or not `true`
    /// / `false`.
    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.get(key)?.parse().ok()
    }

    /// The integer value under `key`, or `None` when absent or not an
    /// integer.
    pub fn get_i64(&self, key: &str) -> Option<i64> {
        self.get(key)?.parse().ok()
    }

    /// Whether `key` has a value.
    pub fn contains(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }

    /// Remove the value under `key`. Returns whether one was present.
    pub fn remove(&mut self, key: &str) -> bool {
        self.values.remove(key).is_some()
    }

    /// The number of stored values.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Whether the store holds no values.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Drop all stored values.
    pub fn clear(&mut self) {
        self.values.clear();
    }

    /// Encode the whole store as sorted `key=value` lines, with `\`,
    /// `=`, and newlines escaped. The output is deterministic: the same
    /// values always encode to the same string.
    pub fn encode(&self) -> String {
        let mut keys: Vec<&String> = self.values.keys().collect();
        keys.sort();
        keys.iter()
            .map(|key| format!("{}={}", escape(key), escape(&self.values[*key]),))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Decode a store produced by [`Store::encode`]. Lines without `=` and
    /// lines with an empty key are skipped, so older or hand-edited data
    /// still loads.
    pub fn decode(encoded: &str) -> Self {
        let mut store = Self::new();
        for line in encoded.lines() {
            let Some((key, value)) = split_encoded_line(line) else {
                continue;
            };
            if key.is_empty() {
                continue;
            }
            store.values.insert(unescape(key), unescape(value));
        }
        store
    }
}

fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '=' => out.push_str("\\="),
            '\n' => out.push_str("\\n"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('=') => out.push('='),
            Some('n') => out.push('\n'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Split one encoded line at the first unescaped `=`.
fn split_encoded_line(line: &str) -> Option<(&str, &str)> {
    let mut escaped = false;
    for (index, ch) in line.char_indices() {
        match ch {
            '\\' if !escaped => escaped = true,
            '=' if !escaped => return Some((&line[..index], &line[index + 1..])),
            _ => escaped = false,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_typed_round_trip() {
        let mut store = Store::new();
        assert!(store.is_empty());
        store.set("theme", "dark");
        store.set_bool("compact", true);
        store.set_bool("muted", false);
        store.set_i64("open-note", 3);
        store.set_i64("negative", -12);
        assert_eq!(store.len(), 5);
        assert_eq!(store.get("theme"), Some("dark"));
        assert_eq!(store.get_bool("compact"), Some(true));
        assert_eq!(store.get_bool("muted"), Some(false));
        assert_eq!(store.get_i64("open-note"), Some(3));
        assert_eq!(store.get_i64("negative"), Some(-12));
        assert_eq!(store.get("missing"), None);
        assert_eq!(store.get_bool("theme"), None);
        assert_eq!(store.get_i64("theme"), None);
        assert!(store.contains("theme"));
        assert!(!store.contains("missing"));
        assert!(store.remove("theme"));
        assert!(!store.remove("theme"));
        assert!(!store.contains("theme"));
    }

    #[test]
    fn store_encode_is_deterministic_and_round_trips() {
        let mut a = Store::new();
        a.set("b-key", "value with = equals\nand newline \\ backslash");
        a.set("a-key", "first");
        a.set_i64("n", 42);
        let encoded = a.encode();
        // Sorted by key, so the same values always encode the same way.
        assert!(encoded.starts_with("a-key=first\n"));
        assert_eq!(Store::decode(&encoded), a);

        let mut b = Store::new();
        b.set_i64("n", 42);
        b.set("a-key", "first");
        b.set("b-key", "value with = equals\nand newline \\ backslash");
        assert_eq!(b.encode(), encoded);
    }

    #[test]
    fn store_decode_skips_malformed_lines() {
        let store = Store::decode("no-equals-here\n=empty-key\nkey=value\n\nkey2=a\\=b");
        assert_eq!(store.len(), 2);
        assert_eq!(store.get("key"), Some("value"));
        assert_eq!(store.get("key2"), Some("a=b"));
        assert!(Store::decode("").is_empty());
    }

    #[test]
    fn store_clear_empties() {
        let mut store = Store::new();
        store.set("a", "1");
        store.clear();
        assert!(store.is_empty());
        assert_eq!(store.encode(), "");
    }
}
