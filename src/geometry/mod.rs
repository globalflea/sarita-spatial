// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! 2D and 3D spatial geometry primitives, geodesics, clipping, and indexing encoders.

pub mod altitude;
pub mod box3d;
pub mod circle;
pub mod cylinder3d;
pub mod euclidean;
pub mod feature;
pub mod geodesic;
pub mod geodesic3d;
pub mod geohash;
pub mod geojson_parser;
pub mod line_string;
pub mod multi;
pub mod point;
pub mod polygon;
pub mod predicate;
pub mod prism3d;
pub mod quadkey;
pub mod rect;
pub mod rect_clipper;
pub mod spatial_format;
pub mod sphere3d;
pub mod traits;
pub mod vector_bridge;

pub use altitude::AltitudeInterval;
pub use box3d::Box3D;
pub use circle::{Circle, Distance};
pub use cylinder3d::Cylinder3D;
pub use euclidean::{Euclidean, Euclidean3D};
pub use feature::{Feature, FeatureCollection};
pub use geodesic::Geodesic;
pub use geodesic3d::Geodesic3D;
pub use geohash::Geohash;
pub use geojson_parser::GeoJSONParser;
pub use line_string::LineString;
pub use multi::{GeometryCollection, MultiLineString, MultiPoint, MultiPolygon};
pub use point::Point;
pub use polygon::Polygon;
pub use predicate::{SpatialPredicate, SpatialPredicateEvaluator};
pub use prism3d::Prism3D;
pub use quadkey::BingQuadKey;
pub use rect::Rect;
pub use rect_clipper::RectClipper;
pub use spatial_format::{SpatialFormat, Tile38SpatialFormat};
pub use sphere3d::Sphere3D;
pub use traits::{SpatialGeometry, geometry_intersects};
pub use vector_bridge::{
    Arc2D, Circle2D, Line2D, Point2D, Polygon2D, Polyline2D, Rect2D, Size2D, Transform2D, Vector2D,
};
