// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! 3D volumetric state transition evaluator for geofence boundaries.

use super::detect::GeofenceDetect;
use super::fence::GeofenceFence;
use super::transition::TransitionDetector;
use crate::core::glob::Glob;
use crate::core::spatial_query::QueryTarget;
use crate::geometry::{Cylinder3D, Geodesic, Geodesic3D, Point, SpatialGeometry};
use crate::index::SpatialObject;

/// High-performance 3D volumetric state transition evaluator.
///
/// Evaluates moving spatial entities across mutations against 3D volumetric geofences
/// (`Box3D`, `Prism3D`, `Sphere3D`, `Cylinder3D`) to detect:
/// - `enter`: Transitioning from outside the volume to inside
/// - `exit`: Transitioning from inside the volume to outside
/// - `inside`: Remaining inside the 3D volume across updates
/// - `outside`: Remaining outside without intersecting the volume
/// - `cross`: Piercing trajectory cutting through the 3D volume
pub struct TransitionDetector3D;

impl TransitionDetector3D {
    /// Evaluates the 3D state transition between previous and current object states against a geofence.
    ///
    /// Executes true 3D volumetric ray piercing.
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
            TransitionDetector::matches_where(fence, prev)
                && Self::matches_spatial_3d(&fence.query.target, prev)
        });

        // 3. Evaluate spatial match for current state
        let is_in = current.is_some_and(|curr| {
            TransitionDetector::matches_where(fence, curr)
                && Self::matches_spatial_3d(&fence.query.target, curr)
        });

        // 4. Compute 3D state transition
        let detected = if !was_in && is_in {
            GeofenceDetect::Enter
        } else if was_in && !is_in {
            GeofenceDetect::Exit
        } else if was_in && is_in {
            GeofenceDetect::Inside
        } else {
            // Both outside: check for 3D crossing penetration
            if let (Some(prev), Some(curr)) = (previous, current) {
                if TransitionDetector::matches_where(fence, curr)
                    && Self::check_crossing_3d(&fence.query.target, &prev.center(), &curr.center())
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

    /// Evaluates 3D spatial containment or proximity matching.
    #[must_use]
    pub fn matches_spatial_3d(target: &QueryTarget, object: &SpatialObject) -> bool {
        match target {
            QueryTarget::Within(geom) => geom.contains_point(&object.center()),
            QueryTarget::Intersects(geom) => object.intersects(geom),
            QueryTarget::Nearby { point, radius } => {
                let d = object.center().distance_3d(point);
                if let Some(r) = *radius { d <= r } else { true }
            }
            QueryTarget::Scan { .. } | QueryTarget::Search { .. } => true,
        }
    }

    /// Tests whether 3D linear trajectory cuts through or intersects a 3D volumetric geofence.
    ///
    /// Flights over a `Prism3D` or a `Cylinder3D` do not count as crossings.
    #[must_use]
    pub fn check_crossing_3d(target: &QueryTarget, p1: &Point, p2: &Point) -> bool {
        match target {
            QueryTarget::Within(geom) | QueryTarget::Intersects(geom) => {
                if let Some(box3d) = geom.as_box3d() {
                    return Geodesic3D::segment_intersects_box3d(p1, p2, box3d);
                }
                if let Some(prism3d) = geom.as_prism3d() {
                    return Geodesic3D::segment_intersects_prism3d(p1, p2, prism3d);
                }
                if let Some(sphere3d) = geom.as_sphere3d() {
                    return Geodesic3D::distance_to_segment(&sphere3d.center, p1, p2)
                        <= sphere3d.radius_meters;
                }
                if let Some(cyl3d) = geom.as_cylinder3d() {
                    return segment_intersects_cylinder3d(p1, p2, cyl3d);
                }

                // Planar fallback for 2D geometries: only crosses if trajectory intersects ground level (0.0m)
                let z1 = p1.altitude_or_zero();
                let z2 = p2.altitude_or_zero();
                let seg_min_z = z1.min(z2);
                let seg_max_z = z1.max(z2);
                if !(seg_min_z <= 0.0 && seg_max_z >= 0.0) {
                    return false;
                }
                let p1_2d = Point::new(p1.x, p1.y);
                let p2_2d = Point::new(p2.x, p2.y);
                geom.crosses_segment(&p1_2d, &p2_2d)
            }
            QueryTarget::Nearby { point, radius } => {
                if let Some(r) = *radius {
                    Geodesic3D::distance_to_segment(point, p1, p2) <= r
                } else {
                    false
                }
            }
            QueryTarget::Scan { .. } | QueryTarget::Search { .. } => false,
        }
    }

    /// Returns `true` if `target` uses a 3D volumetric primitive or 3D point.
    #[must_use]
    pub fn is_3d_target(target: &QueryTarget) -> bool {
        match target {
            QueryTarget::Within(geom) | QueryTarget::Intersects(geom) => geom.is_3d(),
            QueryTarget::Nearby { point, .. } => point.z.is_some(),
            QueryTarget::Scan { .. } | QueryTarget::Search { .. } => false,
        }
    }
}

/// Tests whether 3D segment `[p1, p2]` penetrates or touches a `Cylinder3D`.
///
/// Accurately checks 3D parametric intersection with the cylinder mantle
/// and top/bottom end-caps, preventing false crossings for high-altitude overflights.
#[must_use]
pub fn segment_intersects_cylinder3d(p1: &Point, p2: &Point, cyl: &Cylinder3D) -> bool {
    // 1. If either endpoint is inside the cylinder, it intersects
    if cyl.contains_point(p1) || cyl.contains_point(p2) {
        return true;
    }

    let z1 = p1.altitude_or_zero();
    let z2 = p2.altitude_or_zero();
    let dz = z2 - z1;

    // 2. Check circular end-caps at min and max altitude
    for cap_z in [cyl.altitude.min, cyl.altitude.max] {
        if dz.abs() > 1e-9 {
            let t = (cap_z - z1) / dz;
            if (0.0..=1.0).contains(&t) {
                let inter_pt = Point::new(p1.x + t * (p2.x - p1.x), p1.y + t * (p2.y - p1.y));
                if Geodesic::haversine_distance(&cyl.center, &inter_pt) <= cyl.radius_meters {
                    return true;
                }
            }
        }
    }

    // 3. Check curved mantle: find 2D point of closest approach
    let mid_lat_rad = Geodesic::to_radians((p1.y + p2.y) * 0.5);
    let meters_per_deg_lon = 111_139.0 * mid_lat_rad.cos().abs().max(1e-6);
    let meters_per_deg_lat = 111_139.0;

    let dx_m = (p2.x - p1.x) * meters_per_deg_lon;
    let dy_m = (p2.y - p1.y) * meters_per_deg_lat;
    let l2 = dx_m * dx_m + dy_m * dy_m;

    if l2 > 1e-12 {
        let cx_m = (cyl.center.x - p1.x) * meters_per_deg_lon;
        let cy_m = (cyl.center.y - p1.y) * meters_per_deg_lat;
        let t_close = ((cx_m * dx_m + cy_m * dy_m) / l2).clamp(0.0, 1.0);

        let pt_close = Point::new(
            p1.x + t_close * (p2.x - p1.x),
            p1.y + t_close * (p2.y - p1.y),
        );
        let dist_2d = Geodesic::haversine_distance(&cyl.center, &pt_close);
        if dist_2d <= cyl.radius_meters {
            let z_at_close = z1 + t_close * dz;
            if cyl.altitude.contains(z_at_close) {
                return true;
            }
        }
    }

    false
}
