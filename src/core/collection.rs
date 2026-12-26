// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! In-memory spatial collection indexing 2D/3D entities with B-Tree and R-Tree.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Instant, SystemTime};

use super::glob::Glob;
use super::query_result::{QueryResult, QueryResultItem};
use super::spatial_query::{QueryOutput, QueryTarget, SpatialQuery};
use crate::geometry::{Box3D, Rect, SpatialGeometry};
use crate::index::{RTree2D, RTree3D, SpatialIndexable2D, SpatialIndexable3D, SpatialObject};

/// In-memory collection storing and indexing spatial objects.
#[derive(Clone, Debug)]
pub struct Collection {
    /// Primary key index: ID -> SpatialObject.
    id_index: BTreeMap<String, SpatialObject>,
    /// 2D bounding box spatial acceleration tree.
    spatial_index: RTree2D<SpatialObject>,
    /// 3D volumetric bounding box spatial acceleration tree.
    spatial_index_3d: RTree3D<SpatialObject>,
    /// Secondary ordered value index.
    value_index: BTreeMap<String, String>,
    /// Exact sorted expiration index: `(expires_at, id)` preventing ghost leaks.
    expiration_set: BTreeSet<(SystemTime, String)>,
}

impl Default for Collection {
    fn default() -> Self {
        Self::new()
    }
}

impl Collection {
    /// Initializes an empty `Collection`.
    pub fn new() -> Self {
        Self {
            id_index: BTreeMap::new(),
            spatial_index: RTree2D::new(16, None),
            spatial_index_3d: RTree3D::new(16, None),
            value_index: BTreeMap::new(),
            expiration_set: BTreeSet::new(),
        }
    }

    /// Total number of objects currently stored in the collection.
    pub fn count(&self) -> usize {
        self.id_index.len()
    }

    /// Indicates whether the collection contains zero objects.
    pub fn is_empty(&self) -> bool {
        self.id_index.is_empty()
    }

    /// Number of geospatially indexed objects in the 2D R-Tree.
    pub fn spatial_count(&self) -> usize {
        self.spatial_index.count()
    }

    /// Overall bounding rectangle enclosing all spatial objects in the collection.
    pub fn bounds(&self) -> Rect {
        self.spatial_index.bounds()
    }

    /// Overall 3D bounding box enclosing all volumetric objects in the collection.
    pub fn bounds_3d(&self) -> Option<Box3D> {
        self.spatial_index_3d.bounds()
    }

    /// Clears all objects and indices from the collection.
    pub fn clear(&mut self) {
        self.id_index.clear();
        self.spatial_index.clear();
        self.spatial_index_3d.clear();
        self.value_index.clear();
        self.expiration_set.clear();
    }

    /// Inserts or replaces an object in the collection.
    pub fn set(&mut self, object: SpatialObject) -> Option<SpatialObject> {
        let prev = self.id_index.remove(&object.id);
        if let Some(ref p) = prev {
            self.spatial_index.remove(&p.id, &p.rect());
            self.spatial_index_3d.remove(&p.id, &p.box3d());
            self.value_index.remove(&value_key(p));
            if let Some(exp) = p.expires_at {
                self.expiration_set.remove(&(exp, p.id.clone()));
            }
        }

        self.spatial_index.insert(object.clone());
        self.spatial_index_3d.insert(object.clone());
        self.value_index
            .insert(value_key(&object), object.id.clone());
        if let Some(exp) = object.expires_at {
            self.expiration_set.insert((exp, object.id.clone()));
        }

        let id = object.id.clone();
        self.id_index.insert(id, object);
        prev
    }

    /// Retrieves an object by its primary ID.
    pub fn get(&self, id: &str, now: SystemTime) -> Option<&SpatialObject> {
        let obj = self.id_index.get(id)?;
        if obj.expires_at.is_some_and(|exp| exp <= now) {
            return None;
        }
        Some(obj)
    }

    /// Deletes an object by its primary ID.
    pub fn delete(&mut self, id: &str) -> Option<SpatialObject> {
        let prev = self.id_index.remove(id)?;
        self.spatial_index.remove(&prev.id, &prev.rect());
        self.spatial_index_3d.remove(&prev.id, &prev.box3d());
        self.value_index.remove(&value_key(&prev));
        if let Some(exp) = prev.expires_at {
            self.expiration_set.remove(&(exp, prev.id.clone()));
        }
        Some(prev)
    }

    /// Returns all unexpired objects currently stored in the collection.
    #[must_use]
    pub fn all_objects(&self, now: SystemTime) -> Vec<SpatialObject> {
        self.id_index
            .values()
            .filter(|o| !o.is_expired(now))
            .cloned()
            .collect()
    }

    /// Evicts all objects whose expiration deadline has passed (`exp <= now`).
    pub fn evict_expired(&mut self, now: SystemTime) -> Vec<String> {
        let expired: Vec<(SystemTime, String)> = self
            .expiration_set
            .iter()
            .take_while(|(exp, _)| *exp <= now)
            .cloned()
            .collect();

        let mut evicted = Vec::with_capacity(expired.len());
        for (exp, id) in expired {
            self.expiration_set.remove(&(exp, id.clone()));
            if let Some(obj) = self.id_index.remove(&id) {
                self.spatial_index.remove(&obj.id, &obj.rect());
                self.spatial_index_3d.remove(&obj.id, &obj.box3d());
                self.value_index.remove(&value_key(&obj));
                evicted.push(id);
            }
        }
        evicted
    }

    /// Executes a `SpatialQuery` against this collection.
    pub fn execute(&self, query: &SpatialQuery, now: SystemTime) -> QueryResult {
        let start = Instant::now();
        let candidates = self.gather_candidates(query);
        let filtered = Self::filter_candidates(candidates, query, now);
        let total_count = filtered.len();

        if query.output == QueryOutput::Count {
            return QueryResult::new(Vec::new(), 0, total_count, start.elapsed());
        }

        let offset = query.cursor as usize;
        let mut paged = Vec::new();
        let mut next_cursor = 0;

        if offset < filtered.len() {
            let end = (offset + query.limit).min(filtered.len());
            paged.extend_from_slice(&filtered[offset..end]);
            if end < filtered.len() {
                next_cursor = end as u64;
            }
        }

        let items: Vec<QueryResultItem> = paged
            .into_iter()
            .map(|(obj, d)| {
                QueryResultItem::new(
                    obj.clone(),
                    d,
                    if query.no_fields || obj.fields.is_empty() {
                        None
                    } else {
                        Some(obj.fields.clone())
                    },
                )
            })
            .collect();

        QueryResult::new(items, next_cursor, total_count, start.elapsed())
    }

    fn gather_candidates<'a>(
        &'a self,
        query: &SpatialQuery,
    ) -> Vec<(&'a SpatialObject, Option<f64>)> {
        let mut candidates = Vec::new();
        match &query.target {
            QueryTarget::Within(geom) => {
                let iter = if geom.is_3d() {
                    self.spatial_index_3d.search_within(geom)
                } else {
                    self.spatial_index.search_within(geom)
                };
                for obj in iter {
                    candidates.push((obj, None));
                }
            }
            QueryTarget::Intersects(geom) => {
                let iter = if geom.is_3d() {
                    self.spatial_index_3d.search_intersects(geom)
                } else {
                    self.spatial_index.search_intersects(geom)
                };
                for obj in iter {
                    candidates.push((obj, None));
                }
            }
            QueryTarget::Nearby { point, radius } => {
                let fetch_count = (query.limit + query.cursor as usize).max(100);
                if point.z.is_some() {
                    for r in self.spatial_index_3d.nearest(point, fetch_count, *radius) {
                        candidates.push((r.element, Some(r.distance)));
                    }
                } else {
                    for r in self.spatial_index.nearest(point, fetch_count, *radius) {
                        candidates.push((r.element, Some(r.distance)));
                    }
                }
            }
            QueryTarget::Scan { desc } => {
                let iter: Box<dyn Iterator<Item = &SpatialObject>> = if *desc {
                    Box::new(self.id_index.values().rev())
                } else {
                    Box::new(self.id_index.values())
                };
                for obj in iter {
                    candidates.push((obj, None));
                }
            }
            QueryTarget::Search { desc } => {
                let ids: Box<dyn Iterator<Item = &String>> = if *desc {
                    Box::new(self.value_index.values().rev())
                } else {
                    Box::new(self.value_index.values())
                };
                for id in ids {
                    if let Some(obj) = self.id_index.get(id) {
                        candidates.push((obj, None));
                    }
                }
            }
        }
        candidates
    }

    fn filter_candidates<'a>(
        candidates: Vec<(&'a SpatialObject, Option<f64>)>,
        query: &SpatialQuery,
        now: SystemTime,
    ) -> Vec<(&'a SpatialObject, Option<f64>)> {
        let glob = query.id_pattern.as_ref().map(|p| Glob::new(p.as_str()));
        let mut filtered = Vec::new();

        for (obj, dist) in candidates {
            if obj.expires_at.is_some_and(|exp| exp <= now) {
                continue;
            }
            if glob.as_ref().is_some_and(|g| !g.matches(&obj.id)) {
                continue;
            }
            if !query.where_clauses.iter().all(|c| c.matches(&obj.fields)) {
                continue;
            }

            let final_dist = if query.include_distance && dist.is_none() {
                if let QueryTarget::Nearby { point, .. } = &query.target {
                    Some(if point.z.is_some() {
                        obj.distance_3d(point)
                    } else {
                        obj.geometry.distance_to_point(point)
                    })
                } else {
                    None
                }
            } else {
                dist
            };

            filtered.push((obj, final_dist));
        }
        filtered
    }
}

fn value_key(object: &SpatialObject) -> String {
    format!("{}:{}", object.geometry.to_geo_json(), object.id)
}
