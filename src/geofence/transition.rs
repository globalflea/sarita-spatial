// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! 2D spatial state transition evaluator for geofence boundaries.

use super::detect::GeofenceDetect;
use super::fence::GeofenceFence;
use crate::core::glob::Glob;
use crate::core::spatial_query::QueryTarget;
use crate::geometry::{Geodesic, Point, SpatialGeometry};
use crate::index::SpatialObject;

/// High-performance 2D spatial state transition evaluator.
///
/// Evaluates object movements across mutations (`set`, `del`, `fset`)
/// against geofence boundaries to determine:
/// - `enter`: transitioning from outside to inside
/// - `exit`: transitioning from inside to outside (or deleted)
/// - `inside`: remaining inside across update
/// - `outside`: remaining outside without crossing
/// - `cross`: path cuts across boundary while both endpoints are outside
pub struct TransitionDetector;

impl TransitionDetector {
    /// Evaluates the state transition between previous and current object states against a geofence.
    ///
    /// Spatial containment checking is boundary-accurate.
    #[must_use]
    pub fn evaluate(
        fence: &GeofenceFence,
        previous: Option<&SpatialObject>,
        current: Option<&SpatialObject>,
    ) -> Option<GeofenceDetect> {
        let active_obj = current.or(previous)?;

        // 1. Check ID glob pattern
        if let Some(ref pattern) = fence.query.id_pattern {
            let glob = Glob::new(pattern);
            if !glob.matches(&active_obj.id) {
                return None;
            }
        }

        // 2. Evaluate spatial match for previous state
        let was_in = previous.is_some_and(|prev| {
            Self::matches_where(fence, prev) && Self::matches_spatial(&fence.query.target, prev)
        });

        // 3. Evaluate spatial match for current state
        let is_in = current.is_some_and(|curr| {
            Self::matches_where(fence, curr) && Self::matches_spatial(&fence.query.target, curr)
        });

        // 4. Compute state transition
        let detected = if !was_in && is_in {
            GeofenceDetect::Enter
        } else if was_in && !is_in {
            GeofenceDetect::Exit
        } else if was_in && is_in {
            GeofenceDetect::Inside
        } else {
            // Both outside: check for crossing
            if let (Some(prev), Some(curr)) = (previous, current) {
                if Self::matches_where(fence, curr)
                    && Self::check_crossing(&fence.query.target, &prev.center(), &curr.center())
                {
                    GeofenceDetect::Cross
                } else {
                    GeofenceDetect::Outside
                }
            } else {
                GeofenceDetect::Outside
            }
        };

        // 5. Filter against permitted detects
        if fence.detects.contains(&detected) {
            Some(detected)
        } else {
            None
        }
    }

    /// Evaluates secondary `WHERE` clause filters on object fields.
    #[must_use]
    pub fn matches_where(fence: &GeofenceFence, object: &SpatialObject) -> bool {
        for clause in &fence.query.where_clauses {
            if !clause.matches(&object.fields) {
                return false;
            }
        }
        true
    }

    /// Evaluates 2D spatial matching against the query target.
    ///
    /// Tests true geometric boundary containment rather than
    /// reducing complex geometries solely to their centroid point.
    #[must_use]
    pub fn matches_spatial(target: &QueryTarget, object: &SpatialObject) -> bool {
        match target {
            QueryTarget::Within(geom) => object.is_within(geom),
            QueryTarget::Intersects(geom) => object.intersects(geom),
            QueryTarget::Nearby { point, radius } => {
                let d = object.distance(point);
                if let Some(r) = *radius { d <= r } else { true }
            }
            QueryTarget::Scan { .. } | QueryTarget::Search { .. } => true,
        }
    }

    /// Tests whether linear trajectory between `p1` and `p2` intersects or cuts across the geofence.
    #[must_use]
    pub fn check_crossing(target: &QueryTarget, p1: &Point, p2: &Point) -> bool {
        match target {
            QueryTarget::Within(geom) | QueryTarget::Intersects(geom) => {
                geom.crosses_segment(p1, p2)
            }
            QueryTarget::Nearby { point, radius } => {
                if let Some(r) = *radius {
                    let dist = Geodesic::distance_to_segment(point, p1, p2);
                    dist <= r
                } else {
                    false
                }
            }
            QueryTarget::Scan { .. } | QueryTarget::Search { .. } => false,
        }
    }

    /// Evaluates the direct state transition of a point against a single `SpatialGeometry`.
    #[must_use]
    pub fn detect_geometry(
        prev: Option<&Point>,
        curr: &Point,
        geom: &dyn SpatialGeometry,
    ) -> GeofenceDetect {
        let was_in = prev.is_some_and(|p| geom.contains_point(p));
        let is_in = geom.contains_point(curr);
        if !was_in && is_in {
            GeofenceDetect::Enter
        } else if was_in && !is_in {
            GeofenceDetect::Exit
        } else if was_in && is_in {
            GeofenceDetect::Inside
        } else if let Some(p1) = prev {
            if geom.crosses_segment(p1, curr) {
                GeofenceDetect::Cross
            } else {
                GeofenceDetect::Outside
            }
        } else {
            GeofenceDetect::Outside
        }
    }
}
