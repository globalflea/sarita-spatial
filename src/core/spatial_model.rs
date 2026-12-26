// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Spatial coordinate and indexing paradigm definitions.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Defines the underlying spatial coordinate and indexing model for a spatial collection or query.
///
/// `Sarita Spatial` supports two distinct spatial paradigms, allowing callers to switch
/// seamlessly between them based on physical and operational requirements:
///
/// 1. **`Wgs84`**: Longitude and latitude on a sphere of the WGS84 mean earth radius. Uses 2D R-Tree indexing,
///    GeoJSON RFC 7946 coordinates `[longitude, latitude]`, and Haversine great-circle distances.
/// 2. **`Cartesian`**: 3D Euclidean metric space $(x, y, z)$. Uses 3D R-Tree indexing
///    and Pythagorean metric distances for indoor, robotics, and CAD spaces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpatialModel {
    /// Longitude and latitude with spherical (Haversine) distances (2D R-Tree, GeoJSON RFC 7946).
    #[default]
    Wgs84,

    /// 3D Euclidean metric modeling (3D R-Tree, `Box3D` / `Sphere3D` / `Cylinder3D`).
    Cartesian,
}

impl SpatialModel {
    /// All supported spatial indexing models.
    pub const ALL: [Self; 2] = [Self::Wgs84, Self::Cartesian];

    /// Canonical lowercase identifier string (`"wgs84"`, `"cartesian"`).
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Wgs84 => "wgs84",
            Self::Cartesian => "cartesian",
        }
    }

    /// Human-readable description of the spatial model.
    #[must_use]
    pub const fn description(&self) -> &'static str {
        match self {
            Self::Wgs84 => "WGS84 Geodesic",
            Self::Cartesian => "3D Cartesian (Euclidean)",
        }
    }
}

impl fmt::Display for SpatialModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.description())
    }
}
