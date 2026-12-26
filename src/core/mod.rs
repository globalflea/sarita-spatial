// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Database core engine, collection indexing, concurrent keyspace, and query evaluation.

pub mod collection;
pub mod glob;
pub mod keyspace;
pub mod query_builder;
pub mod query_result;
pub mod spatial_model;
pub mod spatial_query;
pub mod typed_collection;
pub mod where_clause;

pub use collection::Collection;
pub use glob::Glob;
pub use keyspace::{KeyStats, Keyspace};
pub use query_builder::SpatialQueryBuilder;
pub use query_result::{QueryResult, QueryResultItem};
pub use spatial_model::SpatialModel;
pub use spatial_query::{QueryOutput, QueryTarget, SpatialQuery};
pub use typed_collection::{SpatialEntity, TypedCollection};
pub use where_clause::{ComparisonOp, WhereClause};
