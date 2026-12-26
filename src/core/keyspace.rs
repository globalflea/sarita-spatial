// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Concurrent multi-tenant database keyspace with fine-grained per-collection locking.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use parking_lot::RwLock;

use super::collection::Collection;
use super::glob::Glob;
use super::query_result::QueryResult;
use super::spatial_query::SpatialQuery;
use crate::geometry::{Box3D, Rect};
use crate::index::{FieldValue, SpatialObject};

/// Metadata statistics for a spatial key / collection.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyStats {
    /// The collection key name.
    pub key: String,
    /// Total number of stored objects.
    pub count: usize,
    /// Number of objects in the 2D spatial index.
    pub spatial_count: usize,
    /// 2D bounding rectangle.
    pub bounds: Rect,
    /// 3D volumetric bounding box.
    pub bounds_3d: Option<Box3D>,
}

/// Concurrent keyspace coordinating collections with fine-grained per-collection locking.
#[derive(Clone, Default)]
pub struct Keyspace {
    collections: Arc<RwLock<HashMap<String, Arc<RwLock<Collection>>>>>,
}

impl Keyspace {
    /// Initializes a new empty keyspace.
    #[must_use]
    pub fn new() -> Self {
        Self {
            collections: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Checks whether a collection exists in the keyspace.
    #[must_use]
    pub fn exists(&self, key: &str) -> bool {
        self.collections.read().contains_key(key)
    }

    /// Drops an entire collection from the keyspace.
    pub fn drop(&self, key: &str) -> bool {
        self.collections.write().remove(key).is_some()
    }

    /// Drops all collections, clearing the database.
    pub fn flush_all(&self) {
        self.collections.write().clear();
    }

    /// Returns the number of collections currently in the keyspace.
    #[must_use]
    pub fn key_count(&self) -> usize {
        self.collections.read().len()
    }

    /// Returns all collection keys matching an optional glob wildcard pattern.
    #[must_use]
    pub fn keys(&self, pattern: &str) -> Vec<String> {
        let glob = Glob::new(pattern);
        let mut matched: Vec<String> = self
            .collections
            .read()
            .keys()
            .filter(|k| glob.matches(k))
            .cloned()
            .collect();
        matched.sort();
        matched
    }

    /// Returns statistics for the specified collection.
    #[must_use]
    pub fn stats(&self, key: &str) -> Option<KeyStats> {
        let col_arc = self.collections.read().get(key)?.clone();
        let col = col_arc.read();
        Some(KeyStats {
            key: key.to_string(),
            count: col.count(),
            spatial_count: col.spatial_count(),
            bounds: col.bounds(),
            bounds_3d: col.bounds_3d(),
        })
    }

    /// Total number of objects in the specified collection, or `0` if not found.
    #[must_use]
    pub fn count(&self, key: &str) -> usize {
        self.collections
            .read()
            .get(key)
            .map_or(0, |c| c.read().count())
    }

    /// Overall 2D bounding rectangle for the specified collection.
    #[must_use]
    pub fn bounds(&self, key: &str) -> Option<Rect> {
        let col_arc = self.collections.read().get(key)?.clone();
        let col = col_arc.read();
        if col.spatial_count() == 0 {
            None
        } else {
            Some(col.bounds())
        }
    }

    /// Overall 3D volumetric bounding box for the specified collection.
    #[must_use]
    pub fn bounds_3d(&self, key: &str) -> Option<Box3D> {
        let col_arc = self.collections.read().get(key)?.clone();
        col_arc.read().bounds_3d()
    }

    /// Inserts or replaces a spatial object within a collection using a fast read-lock path for existing collections.
    pub fn set(&self, key: &str, object: SpatialObject) -> Option<SpatialObject> {
        let col_arc = if let Some(existing) = self.collections.read().get(key).cloned() {
            existing
        } else {
            self.collections
                .write()
                .entry(key.to_string())
                .or_insert_with(|| Arc::new(RwLock::new(Collection::new())))
                .clone()
        };
        col_arc.write().set(object)
    }

    /// Retrieves an object by its primary ID.
    #[must_use]
    pub fn get(&self, key: &str, id: &str, now: SystemTime) -> Option<SpatialObject> {
        let col_arc = self.collections.read().get(key)?.clone();
        col_arc.read().get(id, now).cloned()
    }

    /// Deletes an object by its primary ID.
    pub fn delete(&self, key: &str, id: &str) -> Option<SpatialObject> {
        let col_arc = self.collections.read().get(key)?.clone();
        col_arc.write().delete(id)
    }

    /// Returns the remaining Time-To-Live in seconds for an object, or `None` if not found or persistent.
    #[must_use]
    pub fn ttl(&self, key: &str, id: &str, now: SystemTime) -> Option<f64> {
        let obj = self.get(key, id, now)?;
        let exp = obj.expires_at?;
        Some(exp.duration_since(now).map_or(0.0, |d| d.as_secs_f64()))
    }

    /// Sets a TTL expiration duration on an existing object.
    pub fn expire(&self, key: &str, id: &str, ttl: Duration, now: SystemTime) -> bool {
        let Some(mut obj) = self.get(key, id, now) else {
            return false;
        };
        obj.expires_at = Some(now + ttl);
        self.set(key, obj);
        true
    }

    /// Removes any TTL expiration deadline from an object, persisting it indefinitely.
    pub fn persist(&self, key: &str, id: &str, now: SystemTime) -> bool {
        let Some(mut obj) = self.get(key, id, now) else {
            return false;
        };
        if obj.expires_at.is_none() {
            return false;
        }
        obj.expires_at = None;
        self.set(key, obj);
        true
    }

    /// Sets or updates a secondary field attribute on an existing object.
    pub fn fset(
        &self,
        key: &str,
        id: &str,
        field: impl Into<String>,
        value: FieldValue,
        now: SystemTime,
    ) -> bool {
        let Some(mut obj) = self.get(key, id, now) else {
            return false;
        };
        obj.fields.set(field, value);
        self.set(key, obj);
        true
    }

    /// Evicts expired objects across all collections in the keyspace.
    pub fn evict_expired(&self, now: SystemTime) -> usize {
        let col_arcs: Vec<Arc<RwLock<Collection>>> =
            self.collections.read().values().cloned().collect();
        col_arcs
            .into_iter()
            .map(|col_arc| col_arc.write().evict_expired(now).len())
            .sum()
    }

    /// Executes a `SpatialQuery` against the specified collection.
    #[must_use]
    pub fn execute(&self, key: &str, query: &SpatialQuery, now: SystemTime) -> Option<QueryResult> {
        let col_arc = self.collections.read().get(key)?.clone();
        Some(col_arc.read().execute(query, now))
    }

    /// Obtains an isolated point-in-time snapshot clone of a collection.
    #[must_use]
    pub fn collection_snapshot(&self, key: &str) -> Option<Collection> {
        let col_arc = self.collections.read().get(key)?.clone();
        Some(col_arc.read().clone())
    }

    /// Returns all unexpired spatial objects in the specified collection.
    #[must_use]
    pub fn all_objects(&self, key: &str, now: SystemTime) -> Option<Vec<SpatialObject>> {
        let col_arc = self.collections.read().get(key)?.clone();
        Some(col_arc.read().all_objects(now))
    }

    /// Atomically renames a collection from `old_key` to `new_key`.
    pub fn rename_collection(&self, old_key: &str, new_key: &str, only_if_absent: bool) -> bool {
        let mut guard = self.collections.write();
        if only_if_absent && guard.contains_key(new_key) {
            return false;
        }
        let Some(col) = guard.remove(old_key) else {
            return false;
        };
        guard.insert(new_key.to_string(), col);
        true
    }

    /// Deletes all objects within a collection whose IDs match a glob `pattern`.
    pub fn delete_objects_by_pattern(&self, key: &str, pattern: &str, now: SystemTime) -> usize {
        let Some(col_arc) = self.collections.read().get(key).cloned() else {
            return 0;
        };
        let glob = Glob::new(pattern);
        let mut col = col_arc.write();
        let ids: Vec<String> = col
            .all_objects(now)
            .into_iter()
            .filter(|o| glob.matches(&o.id))
            .map(|o| o.id)
            .collect();
        ids.into_iter()
            .filter(|id| col.delete(id).is_some())
            .count()
    }

    /// Retrieves a single secondary field attribute from an object.
    #[must_use]
    pub fn field(&self, key: &str, id: &str, name: &str, now: SystemTime) -> Option<FieldValue> {
        self.get(key, id, now)?.fields.get(name).cloned()
    }

    /// Checks whether an object possesses a specific secondary field attribute.
    #[must_use]
    pub fn has_field(&self, key: &str, id: &str, name: &str, now: SystemTime) -> bool {
        self.field(key, id, name, now).is_some()
    }

    /// Resolves a nested property at the given dot-separated `path`.
    #[must_use]
    pub fn property(&self, key: &str, id: &str, path: &str, now: SystemTime) -> Option<FieldValue> {
        self.get(key, id, now)?.fields.resolve(path).cloned()
    }

    /// Sets or updates a nested property at the given dot-separated `path`.
    pub fn set_property(
        &self,
        key: &str,
        id: &str,
        path: &str,
        value: FieldValue,
        now: SystemTime,
    ) -> bool {
        let Some(mut obj) = self.get(key, id, now) else {
            return false;
        };
        obj.fields.set_property(path, value);
        self.set(key, obj);
        true
    }

    /// Deletes a nested property at the given dot-separated `path`.
    pub fn delete_property(&self, key: &str, id: &str, path: &str, now: SystemTime) -> bool {
        let Some(mut obj) = self.get(key, id, now) else {
            return false;
        };
        if !obj.fields.remove_property(path) {
            return false;
        }
        self.set(key, obj);
        true
    }
}
