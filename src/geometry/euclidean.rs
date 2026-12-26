// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! 2D and 3D planar/volumetric Euclidean geometry and geofence transition engine.

use super::{
    box3d::Box3D,
    geodesic3d::Geodesic3D,
    point::Point,
    vector_bridge::{Circle2D, Line2D, Point2D, Rect2D, Vector2D},
};

/// 2D planar Euclidean geometry and transition mathematics engine.
pub struct Euclidean;

impl Euclidean {
    /// Computes 2D Euclidean distance between two points.
    #[inline]
    #[must_use]
    pub fn distance(p1: &Point, p2: &Point) -> f64 {
        p1.point2d().distance_to(p2.point2d())
    }

    /// Computes 2D Euclidean distance between coordinates `(x1, y1)` and `(x2, y2)`.
    #[inline]
    #[must_use]
    pub fn distance_coords(x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
        Point2D::new(x1, y1).distance_to(Point2D::new(x2, y2))
    }

    /// Computes shortest 2D Euclidean distance from `point` to segment `[a, b]`.
    #[inline]
    #[must_use]
    pub fn distance_to_segment(point: &Point, a: &Point, b: &Point) -> f64 {
        Line2D::new(a.point2d(), b.point2d()).distance_to_point(point.point2d())
    }

    /// Computes planar heading angle in degrees `[0, 360)` from `a` to `b`.
    #[inline]
    #[must_use]
    pub fn angle_degrees(a: &Point, b: &Point) -> f64 {
        let deg = (b.point2d() - a.point2d()).angle() * 180.0 / std::f64::consts::PI;
        if deg < 0.0 { deg + 360.0 } else { deg }
    }

    /// Computes destination point displaced from `start` by `distance` along `angle_degrees`.
    #[must_use]
    pub fn point_at(start: &Point, distance: f64, angle_degrees: f64) -> Point {
        let rad = angle_degrees * std::f64::consts::PI / 180.0;
        let offset = Vector2D::new(distance * rad.cos(), distance * rad.sin());
        let target = start.point2d() + offset;
        Point::from_point2d(target, start.z)
    }

    /// Evaluates whether `query` lies within or on a circle of `radius` around `center`.
    #[inline]
    #[must_use]
    pub fn circle_contains(center: &Point, radius: f64, query: &Point) -> bool {
        Circle2D::new(center.point2d(), radius).contains_point(query.point2d())
    }

    /// Evaluates whether `query` lies inside an axis-aligned 2D box `[min_x, min_y] x [max_x, max_y]`.
    #[inline]
    #[must_use]
    pub fn box_contains(min_x: f64, min_y: f64, max_x: f64, max_y: f64, query: &Point) -> bool {
        Rect2D::from_points(Point2D::new(min_x, min_y), Point2D::new(max_x, max_y))
            .contains_point(query.point2d())
    }

    /// Tests whether segment `[a, b]` intersects a 2D circle.
    #[must_use]
    pub fn segment_intersects_circle(a: &Point, b: &Point, center: &Point, radius: f64) -> bool {
        let circle = Circle2D::new(center.point2d(), radius);
        let line = Line2D::new(a.point2d(), b.point2d());
        circle.contains_point(line.start)
            || circle.contains_point(line.end)
            || line.distance_to_point(circle.center) <= radius
    }

    /// Tests whether segment `[a, b]` intersects an axis-aligned 2D box.
    #[must_use]
    pub fn segment_intersects_box(
        a: &Point,
        b: &Point,
        min_x: f64,
        min_y: f64,
        max_x: f64,
        max_y: f64,
    ) -> bool {
        let rect = Rect2D::from_points(Point2D::new(min_x, min_y), Point2D::new(max_x, max_y));
        let line = Line2D::new(a.point2d(), b.point2d());
        rect.contains_point(line.start)
            || rect.contains_point(line.end)
            || !line.intersections_with_rect(rect).is_empty()
    }

    /// Computes geofence transition state (`"enter"`, `"exit"`, `"inside"`, `"outside"`, `"cross"`) for a 2D circle.
    #[must_use]
    pub fn circle_detect_transition(
        prev: &Point,
        curr: &Point,
        center: &Point,
        radius: f64,
    ) -> &'static str {
        let prev_in = Self::circle_contains(center, radius, prev);
        let curr_in = Self::circle_contains(center, radius, curr);
        match (prev_in, curr_in) {
            (false, true) => "enter",
            (true, false) => "exit",
            (true, true) => "inside",
            (false, false) => {
                if Self::segment_intersects_circle(prev, curr, center, radius) {
                    "cross"
                } else {
                    "outside"
                }
            }
        }
    }

    /// Computes geofence transition state (`"enter"`, `"exit"`, `"inside"`, `"outside"`, `"cross"`) for a 2D box.
    #[must_use]
    pub fn box_detect_transition(
        prev: &Point,
        curr: &Point,
        min_x: f64,
        min_y: f64,
        max_x: f64,
        max_y: f64,
    ) -> &'static str {
        let prev_in = Self::box_contains(min_x, min_y, max_x, max_y, prev);
        let curr_in = Self::box_contains(min_x, min_y, max_x, max_y, curr);
        match (prev_in, curr_in) {
            (false, true) => "enter",
            (true, false) => "exit",
            (true, true) => "inside",
            (false, false) => {
                if Self::segment_intersects_box(prev, curr, min_x, min_y, max_x, max_y) {
                    "cross"
                } else {
                    "outside"
                }
            }
        }
    }
}

/// 3D volumetric Euclidean geometry and transition mathematics engine.
pub struct Euclidean3D;

impl Euclidean3D {
    /// Computes 3D Euclidean distance between two points.
    #[inline]
    #[must_use]
    pub fn distance(p1: &Point, p2: &Point) -> f64 {
        let dx = p2.x - p1.x;
        let dy = p2.y - p1.y;
        let dz = p2.altitude_or_zero() - p1.altitude_or_zero();
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    /// Computes 3D Euclidean distance between scalar coordinates.
    #[inline]
    #[must_use]
    pub fn distance_coords(x1: f64, y1: f64, z1: f64, x2: f64, y2: f64, z2: f64) -> f64 {
        let (dx, dy, dz) = (x2 - x1, y2 - y1, z2 - z1);
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    /// Computes shortest 3D Euclidean distance from `point` to segment `[a, b]`.
    #[must_use]
    pub fn distance_to_segment(point: &Point, a: &Point, b: &Point) -> f64 {
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let dz = b.altitude_or_zero() - a.altitude_or_zero();
        let l2 = dx * dx + dy * dy + dz * dz;
        if l2 <= 1e-18 {
            return Self::distance(point, a);
        }
        let px = point.x - a.x;
        let py = point.y - a.y;
        let pz = point.altitude_or_zero() - a.altitude_or_zero();
        let t = ((px * dx + py * dy + pz * dz) / l2).clamp(0.0, 1.0);
        let proj = Point::new_3d(a.x + t * dx, a.y + t * dy, a.altitude_or_zero() + t * dz);
        Self::distance(point, &proj)
    }

    /// Evaluates whether `query` lies within or on a 3D Euclidean sphere.
    #[inline]
    #[must_use]
    pub fn sphere_contains(center: &Point, radius: f64, query: &Point) -> bool {
        let dx = query.x - center.x;
        let dy = query.y - center.y;
        let dz = query.altitude_or_zero() - center.altitude_or_zero();
        (dx * dx + dy * dy + dz * dz) <= radius * radius
    }

    /// Evaluates whether `query` lies inside an axis-aligned 3D Euclidean box.
    #[inline]
    #[must_use]
    pub fn box3d_contains(
        min_x: f64,
        min_y: f64,
        min_z: f64,
        max_x: f64,
        max_y: f64,
        max_z: f64,
        query: &Point,
    ) -> bool {
        let z = query.altitude_or_zero();
        query.x >= min_x
            && query.x <= max_x
            && query.y >= min_y
            && query.y <= max_y
            && z >= min_z
            && z <= max_z
    }

    /// Tests whether 3D segment `[a, b]` penetrates or touches a 3D Euclidean sphere.
    #[must_use]
    pub fn segment_intersects_sphere(a: &Point, b: &Point, center: &Point, radius: f64) -> bool {
        Self::sphere_contains(center, radius, a)
            || Self::sphere_contains(center, radius, b)
            || Self::distance_to_segment(center, a, b) <= radius
    }

    /// Computes geofence transition state for a 3D Euclidean sphere.
    #[must_use]
    pub fn sphere_detect_transition(
        prev: &Point,
        curr: &Point,
        center: &Point,
        radius: f64,
    ) -> &'static str {
        let prev_in = Self::sphere_contains(center, radius, prev);
        let curr_in = Self::sphere_contains(center, radius, curr);
        match (prev_in, curr_in) {
            (false, true) => "enter",
            (true, false) => "exit",
            (true, true) => "inside",
            (false, false) => {
                if Self::segment_intersects_sphere(prev, curr, center, radius) {
                    "cross"
                } else {
                    "outside"
                }
            }
        }
    }

    /// Computes geofence transition state for a 3D Euclidean box.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn box3d_detect_transition(
        prev: &Point,
        curr: &Point,
        min_x: f64,
        min_y: f64,
        min_z: f64,
        max_x: f64,
        max_y: f64,
        max_z: f64,
    ) -> &'static str {
        let prev_in = Self::box3d_contains(min_x, min_y, min_z, max_x, max_y, max_z, prev);
        let curr_in = Self::box3d_contains(min_x, min_y, min_z, max_x, max_y, max_z, curr);
        match (prev_in, curr_in) {
            (false, true) => "enter",
            (true, false) => "exit",
            (true, true) => "inside",
            (false, false) => {
                let b = Box3D::from_coords(min_x, min_y, min_z, max_x, max_y, max_z);
                if Geodesic3D::segment_intersects_box3d(prev, curr, &b) {
                    "cross"
                } else {
                    "outside"
                }
            }
        }
    }
}
