// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! 3D Geodesic & Volumetric Spatial Mathematics Engine.

use super::{
    box3d::Box3D, cylinder3d::Cylinder3D, geodesic::Geodesic, point::Point, prism3d::Prism3D,
    sphere3d::Sphere3D, traits::SpatialGeometry,
};

/// 3D Geodesic distance and volumetric penetration routines.
pub struct Geodesic3D;

impl Geodesic3D {
    /// Computes composite 3D distance between two points.
    #[inline]
    #[must_use]
    pub fn distance(p1: &Point, p2: &Point) -> f64 {
        p1.distance_3d(p2)
    }

    /// Computes minimum 3D distance in meters from a query point to a 3D line segment `[a, b]`.
    #[must_use]
    pub fn distance_to_segment(point: &Point, a: &Point, b: &Point) -> f64 {
        let mid_lat_rad = Geodesic::to_radians((a.y + b.y) * 0.5);
        let meters_per_deg_lon = 111_139.0 * mid_lat_rad.cos().abs().max(1e-6);
        let meters_per_deg_lat = 111_139.0;

        let dx_m = (b.x - a.x) * meters_per_deg_lon;
        let dy_m = (b.y - a.y) * meters_per_deg_lat;
        let dz_m = b.altitude_or_zero() - a.altitude_or_zero();

        let l2 = dx_m * dx_m + dy_m * dy_m + dz_m * dz_m;
        if l2 < 1e-12 {
            return Self::distance(point, a);
        }

        let px_m = (point.x - a.x) * meters_per_deg_lon;
        let py_m = (point.y - a.y) * meters_per_deg_lat;
        let pz_m = point.altitude_or_zero() - a.altitude_or_zero();

        let t = ((px_m * dx_m + py_m * dy_m + pz_m * dz_m) / l2).clamp(0.0, 1.0);
        let proj = Point::new_3d(
            a.x + t * (b.x - a.x),
            a.y + t * (b.y - a.y),
            a.altitude_or_zero() + t * dz_m,
        );
        Self::distance(point, &proj)
    }

    /// Tests whether 3D line segment `[p1, p2]` penetrates or touches a `Sphere3D`.
    #[must_use]
    pub fn segment_intersects_sphere3d(p1: &Point, p2: &Point, sphere: &Sphere3D) -> bool {
        Self::distance_to_segment(&sphere.center, p1, p2) <= sphere.radius_meters
    }

    /// Tests whether 3D line segment `[p1, p2]` penetrates or touches a `Cylinder3D`.
    #[must_use]
    pub fn segment_intersects_cylinder3d(p1: &Point, p2: &Point, cyl: &Cylinder3D) -> bool {
        if cyl.contains_point(p1) || cyl.contains_point(p2) {
            return true;
        }
        let z1 = p1.altitude_or_zero();
        let z2 = p2.altitude_or_zero();
        if z1.max(z2) < cyl.altitude.min || z1.min(z2) > cyl.altitude.max {
            return false;
        }
        let dz = z2 - z1;
        let (t0, t1) = if dz.abs() < 1e-14 {
            (0.0, 1.0)
        } else {
            let ta = (cyl.altitude.min - z1) / dz;
            let tb = (cyl.altitude.max - z1) / dz;
            (ta.min(tb).clamp(0.0, 1.0), ta.max(tb).clamp(0.0, 1.0))
        };
        let c1 = Point::new(p1.x + t0 * (p2.x - p1.x), p1.y + t0 * (p2.y - p1.y));
        let c2 = Point::new(p1.x + t1 * (p2.x - p1.x), p1.y + t1 * (p2.y - p1.y));
        Geodesic::distance_to_segment(&cyl.center, &c1, &c2) <= cyl.radius_meters
    }

    /// Tests whether 3D line segment `[p1, p2]` penetrates or touches a `Box3D` using Kay-Kajiya slab clipping.
    #[must_use]
    pub fn segment_intersects_box3d(p1: &Point, p2: &Point, box3d: &Box3D) -> bool {
        if box3d.contains_point(p1) || box3d.contains_point(p2) {
            return true;
        }
        let z1 = p1.altitude_or_zero();
        let z2 = p2.altitude_or_zero();
        let mut t_min = 0.0_f64;
        let mut t_max = 1.0_f64;

        for (v1, v2, b_min, b_max) in [
            (p1.x, p2.x, box3d.min_x(), box3d.max_x()),
            (p1.y, p2.y, box3d.min_y(), box3d.max_y()),
            (z1, z2, box3d.min_z(), box3d.max_z()),
        ] {
            let d = v2 - v1;
            if d.abs() < 1e-14 {
                if v1 < b_min || v1 > b_max {
                    return false;
                }
            } else {
                let mut t1 = (b_min - v1) / d;
                let mut t2 = (b_max - v1) / d;
                if t1 > t2 {
                    std::mem::swap(&mut t1, &mut t2);
                }
                t_min = t_min.max(t1);
                t_max = t_max.min(t2);
                if t_min > t_max {
                    return false;
                }
            }
        }
        t_min <= t_max && t_max >= 0.0 && t_min <= 1.0
    }

    /// Computes pierce intersection point between a 3D line segment and altitude plane $z = \text{altitude}$.
    #[must_use]
    pub fn segment_pierce_altitude_plane(p1: &Point, p2: &Point, altitude: f64) -> Option<Point> {
        let z1 = p1.altitude_or_zero();
        let z2 = p2.altitude_or_zero();
        if (z1 < altitude && z2 < altitude) || (z1 > altitude && z2 > altitude) {
            return None;
        }
        let dz = z2 - z1;
        if dz.abs() < 1e-14 {
            return None;
        }
        let t = (altitude - z1) / dz;
        if !(0.0..=1.0).contains(&t) {
            return None;
        }
        Some(Point::new_3d(
            p1.x + t * (p2.x - p1.x),
            p1.y + t * (p2.y - p1.y),
            altitude,
        ))
    }

    /// Tests whether 3D line segment penetrates a `Prism3D` (checking both exterior and holes).
    #[must_use]
    pub fn segment_intersects_prism3d(p1: &Point, p2: &Point, prism: &Prism3D) -> bool {
        if prism.contains_point(p1) || prism.contains_point(p2) {
            return true;
        }
        let z1 = p1.altitude_or_zero();
        let z2 = p2.altitude_or_zero();
        if z1.max(z2) < prism.min_altitude() || z1.min(z2) > prism.max_altitude() {
            return false;
        }
        if let Some(pierce) = Self::segment_pierce_altitude_plane(p1, p2, prism.max_altitude()) {
            if prism.base.contains_point(&pierce) {
                return true;
            }
        }
        if let Some(pierce) = Self::segment_pierce_altitude_plane(p1, p2, prism.min_altitude()) {
            if prism.base.contains_point(&pierce) {
                return true;
            }
        }

        let dx = p2.x - p1.x;
        let dy = p2.y - p1.y;
        for ring in std::iter::once(&prism.base.exterior).chain(prism.base.holes.iter()) {
            for w in ring.windows(2) {
                if let Some(inter_2d) = Geodesic::intersection_point(p1, p2, &w[0], &w[1]) {
                    let t = if dx.abs() > dy.abs() {
                        (inter_2d.x - p1.x) / dx
                    } else if dy.abs() > 1e-14 {
                        (inter_2d.y - p1.y) / dy
                    } else {
                        0.0
                    };
                    let pierce_z = z1 + t * (z2 - z1);
                    if pierce_z >= prism.min_altitude() && pierce_z <= prism.max_altitude() {
                        return true;
                    }
                }
            }
        }
        false
    }
}
