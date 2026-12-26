// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Query results, formatted projections, and pagination cursors.

use std::time::Duration;

use super::spatial_query::QueryOutput;
use crate::geometry::{Geohash, SpatialGeometry};
use crate::index::{FieldMap, SpatialObject};

/// An individual item returned within a `QueryResult`.
#[derive(Clone, Debug, PartialEq)]
pub struct QueryResultItem {
    /// The matching spatial entity.
    pub object: SpatialObject,
    /// Distance in meters from the query center (present if `include_distance` was enabled).
    pub distance: Option<f64>,
    /// Metadata attributes (None if `no_fields` was requested).
    pub fields: Option<FieldMap>,
}

impl QueryResultItem {
    /// Initializes a `QueryResultItem`.
    pub fn new(object: SpatialObject, distance: Option<f64>, fields: Option<FieldMap>) -> Self {
        Self {
            object,
            distance,
            fields,
        }
    }

    /// Formats the query item according to the specified `QueryOutput`.
    pub fn format(&self, output: QueryOutput) -> String {
        match output {
            QueryOutput::Ids => self.object.id.clone(),
            QueryOutput::Objects => self.object.geometry.to_geo_json(),
            QueryOutput::Count => "1".to_string(),
            QueryOutput::Points => {
                let pt = self.object.geometry.center();
                format!("{} {}", pt.latitude(), pt.longitude())
            }
            QueryOutput::Bounds => {
                let r = self.object.geometry.bounding_rect();
                format!("{} {} {} {}", r.min_y(), r.min_x(), r.max_y(), r.max_x())
            }
            QueryOutput::Hashes(prec) => {
                let pt = self.object.geometry.center();
                let precision = prec.clamp(1, 12);
                Geohash::encode(pt.latitude(), pt.longitude(), precision)
            }
        }
    }
}

/// The collection of matching items, pagination cursor, and execution metadata for a spatial query.
#[derive(Clone, Debug, PartialEq)]
pub struct QueryResult {
    /// Items returned in this page.
    pub items: Vec<QueryResultItem>,
    /// Next cursor offset for pagination. `0` indicates the query reached the end of results.
    pub next_cursor: u64,
    /// Total count of matching items.
    pub total_count: usize,
    /// Execution duration of the query.
    pub elapsed: Duration,
}

impl QueryResult {
    /// Constructs a `QueryResult`.
    pub fn new(
        items: Vec<QueryResultItem>,
        next_cursor: u64,
        total_count: usize,
        elapsed: Duration,
    ) -> Self {
        Self {
            items,
            next_cursor,
            total_count,
            elapsed,
        }
    }

    /// Number of items in this page.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns true if the result page is empty.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}
