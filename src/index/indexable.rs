// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Traits for elements indexed within 2D and 3D spatial acceleration trees.

use crate::geometry::{Box3D, Point, Rect, SpatialGeometry, SpatialPredicateEvaluator};

/// Trait defining the contract for elements indexed within a 2D `RTree2D`.
pub trait SpatialIndexable2D: Send + Sync {
    /// Returns the unique identifier of the element.
    fn id(&self) -> &str;

    /// Returns the 2D minimum bounding rectangle (AABB).
    fn rect(&self) -> Rect;

    /// Computes exact 2D distance from this element to `point` (defaults to bounding box distance).
    fn distance_to_point(&self, point: &Point) -> f64 {
        self.rect().distance_to_point(point)
    }

    /// Tests whether this element intersects `geometry` (defaults to bounding box intersection).
    fn intersects_geometry(&self, geometry: &dyn SpatialGeometry) -> bool {
        geometry.intersects_rect(&self.rect())
    }

    /// Tests whether this element is strictly contained within `geometry` (defaults to bounding box containment).
    fn is_within_geometry(&self, geometry: &dyn SpatialGeometry) -> bool {
        SpatialPredicateEvaluator::is_within(&self.rect(), geometry)
    }
}

/// Trait defining the contract for volumetric elements indexed within an `RTree3D`.
pub trait SpatialIndexable3D: Send + Sync {
    /// Returns the unique identifier of the element.
    fn id(&self) -> &str;

    /// Returns the 3D minimum bounding box (AABB).
    fn box3d(&self) -> Box3D;

    /// Computes exact 3D distance from this element to `point` (defaults to 3D bounding box distance).
    fn distance_3d_to_point(&self, point: &Point) -> f64 {
        self.box3d().distance_to_point(point)
    }

    /// Tests whether this element intersects `geometry` (defaults to 3D bounding box intersection).
    fn intersects_geometry(&self, geometry: &dyn SpatialGeometry) -> bool {
        self.box3d().intersects_geometry(geometry)
    }

    /// Tests whether this element is strictly contained within `geometry` (defaults to 3D bounding box containment).
    fn is_within_geometry(&self, geometry: &dyn SpatialGeometry) -> bool {
        let b = self.box3d();
        if let Some(prism) = geometry.as_prism3d() {
            prism.altitude.contains_interval(&b.altitude())
                && prism.base.contains_point(&b.center())
        } else if let Some(cyl) = geometry.as_cylinder3d() {
            cyl.altitude.contains_interval(&b.altitude()) && cyl.contains_point(&b.center())
        } else if let Some(sphere) = geometry.as_sphere3d() {
            sphere.contains_point(&b.center())
        } else if let Some(target_box) = geometry.as_box3d() {
            target_box.contains_box(&b)
        } else {
            geometry.contains_point(&b.center())
        }
    }
}
