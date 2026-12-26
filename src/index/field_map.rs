// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Secondary metadata attribute map for spatial objects matching Tile38's `FIELD` arguments.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

/// Dynamic field value representation supporting nulls, booleans, numbers, strings, arrays, objects, and JSON.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FieldValue {
    /// Null attribute.
    Null,
    /// Boolean flag attribute.
    Boolean(bool),
    /// 64-bit floating-point numeric attribute.
    Number(f64),
    /// String attribute.
    String(String),
    /// Array of nested field values.
    Array(Vec<FieldValue>),
    /// Nested object map of field values.
    Object(BTreeMap<String, FieldValue>),
    /// Arbitrary structured JSON value.
    Json(serde_json::Value),
}

impl FieldValue {
    /// Returns `true` if this value is `Null`.
    pub const fn is_null(&self) -> bool {
        matches!(self, Self::Null | Self::Json(serde_json::Value::Null))
    }

    /// Returns the value as a 64-bit float if it is numeric.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            Self::String(s) => s.parse::<f64>().ok(),
            Self::Json(v) => v.as_f64(),
            _ => None,
        }
    }

    /// Returns the value as a string slice if it is a string.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            Self::Json(v) => v.as_str(),
            _ => None,
        }
    }

    /// Returns the value as a boolean if it is a boolean flag.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Boolean(b) => Some(*b),
            Self::Json(v) => v.as_bool(),
            _ => None,
        }
    }

    /// Returns the value as a slice of `FieldValue` if it is an `Array`.
    pub fn as_array(&self) -> Option<&[FieldValue]> {
        match self {
            Self::Array(arr) => Some(arr.as_slice()),
            _ => None,
        }
    }

    /// Returns the value as an object map if it is an `Object`.
    pub fn as_object(&self) -> Option<&BTreeMap<String, FieldValue>> {
        match self {
            Self::Object(map) => Some(map),
            _ => None,
        }
    }
}

/// Secondary key-value metadata attributes attached to an indexed spatial object.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FieldMap {
    storage: BTreeMap<String, FieldValue>,
}

impl FieldMap {
    /// Creates a new empty `FieldMap`.
    pub fn new() -> Self {
        Self {
            storage: BTreeMap::new(),
        }
    }

    /// Returns the number of attributes in this map.
    pub fn len(&self) -> usize {
        self.storage.len()
    }

    /// Returns true if the map contains zero attributes.
    pub fn is_empty(&self) -> bool {
        self.storage.is_empty()
    }

    /// Retrieves an attribute value by key (or dot-separated path if not a literal top-level key).
    pub fn get(&self, key: &str) -> Option<&FieldValue> {
        self.storage.get(key).or_else(|| {
            if key.contains('.') {
                self.resolve(key)
            } else {
                None
            }
        })
    }

    /// Retrieves an attribute as a 64-bit float.
    pub fn get_f64(&self, key: &str) -> Option<f64> {
        self.get(key).and_then(FieldValue::as_f64)
    }

    /// Retrieves an attribute as a string slice.
    pub fn get_str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(FieldValue::as_str)
    }

    /// Retrieves an attribute as a boolean.
    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(FieldValue::as_bool)
    }

    /// Sets a numeric attribute.
    pub fn set_f64(&mut self, key: impl Into<String>, val: f64) {
        self.storage.insert(key.into(), FieldValue::Number(val));
    }

    /// Sets a string attribute.
    pub fn set_str(&mut self, key: impl Into<String>, val: impl Into<String>) {
        self.storage
            .insert(key.into(), FieldValue::String(val.into()));
    }

    /// Sets a boolean attribute.
    pub fn set_bool(&mut self, key: impl Into<String>, val: bool) {
        self.storage.insert(key.into(), FieldValue::Boolean(val));
    }

    /// Sets an arbitrary `FieldValue`.
    pub fn set(&mut self, key: impl Into<String>, val: FieldValue) {
        self.storage.insert(key.into(), val);
    }

    /// Removes an attribute from the map.
    pub fn remove(&mut self, key: &str) -> Option<FieldValue> {
        self.storage.remove(key)
    }

    /// Resolves a nested dot-separated path (e.g. `"telemetry.battery.level"`).
    pub fn resolve(&self, path: &str) -> Option<&FieldValue> {
        let mut parts = path.split('.');
        let first = parts.next()?;
        if first.is_empty() {
            return None;
        }
        let mut current = self.storage.get(first)?;
        for part in parts {
            match current {
                FieldValue::Object(map) => {
                    current = map.get(part)?;
                }
                FieldValue::Array(arr) => {
                    let idx = part.parse::<usize>().ok()?;
                    current = arr.get(idx)?;
                }
                _ => return None,
            }
        }
        Some(current)
    }

    /// Mutates a nested dot-separated path, creating intermediate `Object` maps as necessary.
    pub fn set_property(&mut self, path: &str, value: FieldValue) {
        let parts: Vec<&str> = path.split('.').collect();
        let Some(&first) = parts.first() else {
            return;
        };
        if first.is_empty() {
            return;
        }
        if parts.len() == 1 {
            self.storage.insert(first.to_string(), value);
            return;
        }
        let mut root = self
            .storage
            .remove(first)
            .unwrap_or_else(|| FieldValue::Object(BTreeMap::new()));
        set_nested(&mut root, &parts[1..], value);
        self.storage.insert(first.to_string(), root);
    }

    /// Deletes a nested property at the given dot-separated path, returning `true` if removed.
    pub fn remove_property(&mut self, path: &str) -> bool {
        let parts: Vec<&str> = path.split('.').collect();
        let Some(&first) = parts.first() else {
            return false;
        };
        if first.is_empty() {
            return false;
        }
        if parts.len() == 1 {
            return self.storage.remove(first).is_some();
        }
        let Some(root) = self.storage.get_mut(first) else {
            return false;
        };
        remove_nested(root, &parts[1..])
    }

    /// Returns an iterator over key-value pairs sorted alphabetically by key.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &FieldValue)> {
        self.storage.iter()
    }

    /// Returns a vector of all field keys in sorted order.
    pub fn keys(&self) -> Vec<&str> {
        self.storage.keys().map(String::as_str).collect()
    }
}

fn set_nested(target: &mut FieldValue, keys: &[&str], value: FieldValue) {
    let Some(&first) = keys.first() else {
        return;
    };
    if !matches!(target, FieldValue::Object(_)) {
        *target = FieldValue::Object(BTreeMap::new());
    }
    let FieldValue::Object(dict) = target else {
        return;
    };
    if keys.len() == 1 {
        dict.insert(first.to_string(), value);
        return;
    }
    let child = dict
        .entry(first.to_string())
        .or_insert_with(|| FieldValue::Object(BTreeMap::new()));
    set_nested(child, &keys[1..], value);
}

fn remove_nested(target: &mut FieldValue, keys: &[&str]) -> bool {
    let Some(&first) = keys.first() else {
        return false;
    };
    let FieldValue::Object(dict) = target else {
        return false;
    };
    if keys.len() == 1 {
        return dict.remove(first).is_some();
    }
    let Some(child) = dict.get_mut(first) else {
        return false;
    };
    remove_nested(child, &keys[1..])
}

impl fmt::Display for FieldMap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let json = serde_json::to_string(&self.storage).unwrap_or_else(|_| "{}".to_string());
        f.write_str(&json)
    }
}
