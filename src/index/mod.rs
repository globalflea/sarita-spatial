// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! 2D and 3D spatial index acceleration structures and object models.

pub mod field_map;
pub mod indexable;
pub mod rtree2d;
pub mod rtree2d_knn;
pub mod rtree2d_node;
pub mod rtree2d_search;
pub mod rtree3d;
pub mod rtree3d_knn;
pub mod rtree3d_node;
pub mod rtree3d_search;
pub mod spatial_object;

pub use field_map::{FieldMap, FieldValue};
pub use indexable::{SpatialIndexable2D, SpatialIndexable3D};
pub use rtree2d::RTree2D;
pub use rtree2d_knn::NearestResult;
pub use rtree3d::RTree3D;
pub use rtree3d_knn::NearestResult3D;
pub use spatial_object::{GeometryKind, SpatialObject};
