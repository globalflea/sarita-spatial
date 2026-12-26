// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Spatial query specifications and projection formats.

use super::where_clause::WhereClause;
use crate::geometry::Point;
use crate::index::GeometryKind;

/// Defines the spatial operation or traversal mode for a collection query.
#[derive(Clone, Debug, PartialEq)]
pub enum QueryTarget {
    /// Strict geometric containment: all vertices of candidate must reside inside `geometry`.
    Within(GeometryKind),
    /// Geometric intersection: candidate and `geometry` must overlap or intersect.
    Intersects(GeometryKind),
    /// Proximity search: find objects ordered by geodesic distance from `point`, up to optional `radius` in meters.
    Nearby {
        /// Center query coordinate.
        point: Point,
        /// Maximum search radius in meters.
        radius: Option<f64>,
    },
    /// Primary key order traversal: scans objects ordered alphabetically by ID.
    Scan {
        /// Traverse in descending order if true.
        desc: bool,
    },
    /// Secondary value string traversal: scans non-spatial objects ordered by value.
    Search {
        /// Traverse in descending order if true.
        desc: bool,
    },
}

/// Defines the output projection format for matching query results.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum QueryOutput {
    /// Full GeoJSON object representation (default).
    Objects,
    /// Primary string identifiers only.
    Ids,
    /// Number of matching objects only (count query).
    Count,
    /// Center point coordinates `(latitude, longitude, [elevation])`.
    Points,
    /// Minimum bounding box `(minLat, minLon, maxLat, maxLon)`.
    Bounds,
    /// Geohash string representations at the specified character precision (1 to 12).
    Hashes(usize),
}

/// Encapsulates a complete spatial query specification for execution against a `Collection`.
#[derive(Clone, Debug, PartialEq)]
pub struct SpatialQuery {
    /// The spatial operation or scan target.
    pub target: QueryTarget,
    /// Desired output projection format.
    pub output: QueryOutput,
    /// Pagination start offset cursor.
    pub cursor: u64,
    /// Maximum number of items to return in a single page.
    pub limit: usize,
    /// Optional glob wildcard pattern filter for primary object IDs.
    pub id_pattern: Option<String>,
    /// Optional list of secondary metadata `WHERE` filtering clauses.
    pub where_clauses: Vec<WhereClause>,
    /// If `true`, strips field metadata from output representations (`NOFIELDS`).
    pub no_fields: bool,
    /// If `true`, computes and includes distance in meters from query center (`DISTANCE`).
    pub include_distance: bool,
}

impl SpatialQuery {
    /// Initializes a `SpatialQuery` specification with default options.
    pub fn new(target: QueryTarget) -> Self {
        Self {
            target,
            output: QueryOutput::Objects,
            cursor: 0,
            limit: 100,
            id_pattern: None,
            where_clauses: Vec::new(),
            no_fields: false,
            include_distance: false,
        }
    }

    /// Sets the output projection format.
    #[must_use]
    pub fn with_output(mut self, output: QueryOutput) -> Self {
        self.output = output;
        self
    }

    /// Sets the pagination limit.
    #[must_use]
    pub fn with_limit(mut self, limit: usize) -> Self {
        self.limit = limit.max(1);
        self
    }

    /// Sets the pagination start cursor.
    #[must_use]
    pub fn with_cursor(mut self, cursor: u64) -> Self {
        self.cursor = cursor;
        self
    }

    /// Sets an ID glob wildcard filter.
    #[must_use]
    pub fn with_id_pattern(mut self, pattern: impl Into<String>) -> Self {
        self.id_pattern = Some(pattern.into());
        self
    }

    /// Adds a `WHERE` filtering clause.
    #[must_use]
    pub fn with_where(mut self, clause: WhereClause) -> Self {
        self.where_clauses.push(clause);
        self
    }

    /// Enables distance computation in results.
    #[must_use]
    pub fn with_distance(mut self, include_distance: bool) -> Self {
        self.include_distance = include_distance;
        self
    }
}
