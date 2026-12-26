// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Strongly-typed spatial collection wrapper with compile-time type safety and Serde attribute mapping.

use std::collections::BTreeMap;
use std::time::SystemTime;

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::collection::Collection;
use crate::geometry::{Distance, Point};
use crate::index::{FieldMap, FieldValue, GeometryKind, SpatialObject};

/// Domain entity with an intrinsic spatial coordinate and primary identifier.
pub trait SpatialEntity: Clone + Send + Sync + Serialize + DeserializeOwned {
    /// Unique primary string identifier.
    fn id(&self) -> &str;

    /// Primary spatial coordinate location.
    fn location(&self) -> Point;

    /// Optional expiration timestamp for TTL management.
    fn expires_at(&self) -> Option<SystemTime> {
        None
    }
}

/// Strongly-typed spatial collection wrapper offering compile-time type safety and predicate filtering.
#[derive(Clone, Debug)]
pub struct TypedCollection<T: SpatialEntity> {
    raw_collection: Collection,
    entity_map: BTreeMap<String, T>,
}

impl<T: SpatialEntity> Default for TypedCollection<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: SpatialEntity> TypedCollection<T> {
    /// Initializes a new empty `TypedCollection`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            raw_collection: Collection::new(),
            entity_map: BTreeMap::new(),
        }
    }

    /// Number of active entities in the collection.
    #[must_use]
    pub fn count(&self) -> usize {
        self.entity_map.len()
    }

    /// Whether the collection contains zero entities.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entity_map.is_empty()
    }

    /// Returns a read-only reference to the underlying indexed [`Collection`].
    #[must_use]
    pub const fn raw_collection(&self) -> &Collection {
        &self.raw_collection
    }

    /// Inserts or replaces a strongly-typed spatial entity, returning the previous entity if one existed.
    pub fn insert(&mut self, entity: T) -> Option<T> {
        let id = entity.id().to_string();
        let fields = extract_fields(&entity);
        let spatial_obj = SpatialObject::with_fields(
            id.clone(),
            GeometryKind::Point(entity.location()),
            fields,
            entity.expires_at(),
        );
        self.raw_collection.set(spatial_obj);
        self.entity_map.insert(id, entity)
    }

    /// Alias for [`Self::insert`] matching Swift `set(_:)`.
    pub fn set(&mut self, entity: T) -> Option<T> {
        self.insert(entity)
    }

    /// Retrieves an entity by its primary key.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&T> {
        self.entity_map.get(id)
    }

    /// Removes an entity by primary key, returning the removed entity if found.
    pub fn remove(&mut self, id: &str) -> Option<T> {
        let removed = self.entity_map.remove(id)?;
        self.raw_collection.delete(id);
        Some(removed)
    }

    /// Alias for [`Self::remove`] matching Swift `delete(id:)`.
    pub fn delete(&mut self, id: &str) -> Option<T> {
        self.remove(id)
    }

    /// Clears all entities from the collection.
    pub fn clear(&mut self) {
        self.entity_map.clear();
        self.raw_collection.clear();
    }

    /// Finds all entities strictly within the given spatial geometry (e.g. `Rect`, `Circle`, `Polygon`).
    #[must_use]
    pub fn within(&self, geometry: impl Into<GeometryKind>) -> Vec<T> {
        let result = self
            .raw_collection
            .within(geometry)
            .limit(usize::MAX)
            .execute();
        result
            .items
            .into_iter()
            .filter_map(|item| self.entity_map.get(&item.object.id).cloned())
            .collect()
    }

    /// Finds the nearest entities to `point` up to `limit`, optionally bounded by `radius`.
    #[must_use]
    pub fn nearby(
        &self,
        point: Point,
        limit: usize,
        radius: Option<Distance>,
    ) -> Vec<(T, Distance)> {
        let result = self
            .raw_collection
            .nearby(point, radius.map(|d| d.meters))
            .limit(limit)
            .execute();

        result
            .items
            .into_iter()
            .filter_map(|item| {
                let entity = self.entity_map.get(&item.object.id)?.clone();
                let dist = Distance::meters(item.distance.unwrap_or(0.0));
                Some((entity, dist))
            })
            .collect()
    }

    /// Filters entities matching a custom typed predicate closure.
    #[must_use]
    pub fn filter<P>(&self, predicate: P) -> Vec<T>
    where
        P: Fn(&T) -> bool,
    {
        self.entity_map
            .values()
            .filter(|e| predicate(e))
            .cloned()
            .collect()
    }
}

fn extract_fields<T: Serialize>(entity: &T) -> FieldMap {
    let mut fields = FieldMap::new();
    if let Ok(serde_json::Value::Object(map)) = serde_json::to_value(entity) {
        for (k, v) in map {
            if let Ok(fv) = serde_json::from_value::<FieldValue>(v) {
                fields.set(k, fv);
            }
        }
    }
    fields
}
