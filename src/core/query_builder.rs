// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Fluent query builder DSL for `Collection` spatial and attribute queries.

use std::time::SystemTime;

use super::collection::Collection;
use super::query_result::QueryResult;
use super::spatial_query::{QueryOutput, QueryTarget, SpatialQuery};
use super::where_clause::{ComparisonOp, WhereClause};
use crate::geometry::{
    Box3D, Circle, Cylinder3D, LineString, Point, Polygon, Prism3D, Rect, Sphere3D,
};
use crate::index::{FieldValue, GeometryKind};

impl From<Point> for GeometryKind {
    fn from(g: Point) -> Self {
        Self::Point(g)
    }
}
impl From<Rect> for GeometryKind {
    fn from(g: Rect) -> Self {
        Self::Rect(g)
    }
}
impl From<Polygon> for GeometryKind {
    fn from(g: Polygon) -> Self {
        Self::Polygon(g)
    }
}
impl From<LineString> for GeometryKind {
    fn from(g: LineString) -> Self {
        Self::LineString(g)
    }
}
impl From<Circle> for GeometryKind {
    fn from(g: Circle) -> Self {
        Self::Circle(g)
    }
}
impl From<Sphere3D> for GeometryKind {
    fn from(g: Sphere3D) -> Self {
        Self::Sphere3D(g)
    }
}
impl From<Cylinder3D> for GeometryKind {
    fn from(g: Cylinder3D) -> Self {
        Self::Cylinder3D(g)
    }
}
impl From<Box3D> for GeometryKind {
    fn from(g: Box3D) -> Self {
        Self::Box3D(g)
    }
}
impl From<Prism3D> for GeometryKind {
    fn from(g: Prism3D) -> Self {
        Self::Prism3D(g)
    }
}

impl From<f64> for FieldValue {
    fn from(v: f64) -> Self {
        Self::Number(v)
    }
}
impl From<bool> for FieldValue {
    fn from(v: bool) -> Self {
        Self::Boolean(v)
    }
}
impl From<&str> for FieldValue {
    fn from(v: &str) -> Self {
        Self::String(v.to_string())
    }
}
impl From<String> for FieldValue {
    fn from(v: String) -> Self {
        Self::String(v)
    }
}

/// Fluent query builder providing a declarative, chainable DSL for querying a [`Collection`].
#[derive(Clone, Debug)]
pub struct SpatialQueryBuilder<'a> {
    collection: &'a Collection,
    target: QueryTarget,
    id_pattern: Option<String>,
    where_clauses: Vec<WhereClause>,
    cursor: u64,
    limit: usize,
    output: QueryOutput,
    no_fields: bool,
    include_distance: bool,
}

impl<'a> SpatialQueryBuilder<'a> {
    /// Initializes a new `SpatialQueryBuilder` bound to `collection` and `target`.
    #[must_use]
    pub fn new(collection: &'a Collection, target: QueryTarget) -> Self {
        Self {
            collection,
            target,
            id_pattern: None,
            where_clauses: Vec::new(),
            cursor: 0,
            limit: 100,
            output: QueryOutput::Objects,
            no_fields: false,
            include_distance: false,
        }
    }

    /// Filters matching primary keys using a glob pattern (e.g. `"fleet:*"`).
    #[must_use]
    pub fn matching(mut self, pattern: impl Into<String>) -> Self {
        self.id_pattern = Some(pattern.into());
        self
    }

    /// Adds a [`WhereClause`] attribute filter.
    #[must_use]
    pub fn where_clause(mut self, clause: WhereClause) -> Self {
        self.where_clauses.push(clause);
        self
    }

    /// Adds an equality comparison filter (`field == value`).
    #[must_use]
    pub fn where_eq(self, field: impl Into<String>, value: impl Into<FieldValue>) -> Self {
        self.where_clause(WhereClause::Compare {
            field: field.into(),
            op: ComparisonOp::Equal,
            value: value.into(),
        })
    }

    /// Adds a strict greater-than numeric filter (`field > value`).
    #[must_use]
    pub fn where_gt(self, field: impl Into<String>, value: f64) -> Self {
        self.where_clause(WhereClause::Compare {
            field: field.into(),
            op: ComparisonOp::GreaterThan,
            value: FieldValue::Number(value),
        })
    }

    /// Adds a strict less-than numeric filter (`field < value`).
    #[must_use]
    pub fn where_lt(self, field: impl Into<String>, value: f64) -> Self {
        self.where_clause(WhereClause::Compare {
            field: field.into(),
            op: ComparisonOp::LessThan,
            value: FieldValue::Number(value),
        })
    }

    /// Adds an inclusive numeric range filter (`min <= field <= max`).
    #[must_use]
    pub fn where_between(self, field: impl Into<String>, min: f64, max: f64) -> Self {
        self.where_clause(WhereClause::Range {
            field: field.into(),
            min,
            max,
        })
    }

    /// Adds a set membership filter (`field in values`).
    #[must_use]
    pub fn where_in(self, field: impl Into<String>, values: Vec<FieldValue>) -> Self {
        self.where_clause(WhereClause::InSet {
            field: field.into(),
            values,
        })
    }

    /// Sets pagination cursor offset.
    #[must_use]
    pub fn cursor(mut self, cursor: u64) -> Self {
        self.cursor = cursor;
        self
    }

    /// Sets maximum item limit per page.
    #[must_use]
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = limit.max(1);
        self
    }

    /// Sets output projection format (e.g. `QueryOutput::Objects`, `QueryOutput::Ids`, `QueryOutput::Count`).
    #[must_use]
    pub fn output(mut self, output: QueryOutput) -> Self {
        self.output = output;
        self
    }

    /// Strips secondary field metadata from results when `true`.
    #[must_use]
    pub fn no_fields(mut self, no_fields: bool) -> Self {
        self.no_fields = no_fields;
        self
    }

    /// Enables geodesic or 3D Euclidean distance calculation.
    #[must_use]
    pub fn with_distance(mut self, include: bool) -> Self {
        self.include_distance = include;
        self
    }

    /// Compiles this builder into a standalone [`SpatialQuery`].
    #[must_use]
    pub fn build(&self) -> SpatialQuery {
        SpatialQuery {
            target: self.target.clone(),
            output: self.output,
            cursor: self.cursor,
            limit: self.limit,
            id_pattern: self.id_pattern.clone(),
            where_clauses: self.where_clauses.clone(),
            no_fields: self.no_fields,
            include_distance: self.include_distance,
        }
    }

    /// Compiles and executes the query against the bound collection at `SystemTime::now()`.
    #[must_use]
    pub fn execute(&self) -> QueryResult {
        self.execute_at(SystemTime::now())
    }

    /// Compiles and executes the query against the bound collection at an explicit timestamp `now`.
    #[must_use]
    pub fn execute_at(&self, now: SystemTime) -> QueryResult {
        let query = self.build();
        self.collection.execute(&query, now)
    }
}

impl Collection {
    /// Begins a fluent query searching for entities strictly within `geometry`.
    #[must_use]
    pub fn within(&self, geometry: impl Into<GeometryKind>) -> SpatialQueryBuilder<'_> {
        SpatialQueryBuilder::new(self, QueryTarget::Within(geometry.into()))
    }

    /// Begins a fluent query searching for entities intersecting `geometry`.
    #[must_use]
    pub fn intersects(&self, geometry: impl Into<GeometryKind>) -> SpatialQueryBuilder<'_> {
        SpatialQueryBuilder::new(self, QueryTarget::Intersects(geometry.into()))
    }

    /// Begins a fluent proximity query finding entities ordered by distance to `point`.
    #[must_use]
    pub fn nearby(&self, point: Point, radius: Option<f64>) -> SpatialQueryBuilder<'_> {
        SpatialQueryBuilder::new(self, QueryTarget::Nearby { point, radius }).with_distance(true)
    }

    /// Begins a fluent sequential primary key scan query.
    #[must_use]
    pub fn scan(&self, descending: bool) -> SpatialQueryBuilder<'_> {
        SpatialQueryBuilder::new(self, QueryTarget::Scan { desc: descending })
    }

    /// Begins a fluent scan query filtered by primary key glob `pattern`.
    #[must_use]
    pub fn matching(&self, pattern: impl Into<String>) -> SpatialQueryBuilder<'_> {
        SpatialQueryBuilder::new(self, QueryTarget::Scan { desc: false }).matching(pattern)
    }
}
