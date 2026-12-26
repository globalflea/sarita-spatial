// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! 2D Axis-Aligned Bounding Box (AABB) in Cartesian/geographic coordinate space.

use super::{
    altitude::AltitudeInterval, geodesic::Geodesic, point::Point, traits::SpatialGeometry,
};
use serde::{Deserialize, Serialize};

/// A 2D Axis-Aligned Minimum Bounding Box (AABB) in Cartesian/geodetic coordinate space.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    /// South-West / lower-left coordinate.
    pub min: Point,
    /// North-East / upper-right coordinate.
    pub max: Point,
}

impl Rect {
    /// Initializes a bounding box from two corner points, preserving antimeridian crossings.
    #[inline]
    #[must_use]
    pub fn new(p1: Point, p2: Point) -> Self {
        let z_min = match (p1.z, p2.z) {
            (Some(z1), Some(z2)) => Some(z1.min(z2)),
            (Some(z), None) | (None, Some(z)) => Some(z),
            (None, None) => None,
        };
        let z_max = match (p1.z, p2.z) {
            (Some(z1), Some(z2)) => Some(z1.max(z2)),
            (Some(z), None) | (None, Some(z)) => Some(z),
            (None, None) => None,
        };
        let is_antimeridian = p1.x > p2.x && p1.x > 0.0 && p2.x < 0.0;
        let actual_min_x = if is_antimeridian {
            p1.x
        } else {
            p1.x.min(p2.x)
        };
        let actual_max_x = if is_antimeridian {
            p2.x
        } else {
            p1.x.max(p2.x)
        };

        Self {
            min: Point {
                x: actual_min_x,
                y: p1.y.min(p2.y),
                z: z_min,
            },
            max: Point {
                x: actual_max_x,
                y: p1.y.max(p2.y),
                z: z_max,
            },
        }
    }

    /// Initializes a bounding box from explicit scalar boundary coordinates.
    #[inline]
    #[must_use]
    pub fn from_bounds(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Self {
        Self::new(Point::new(min_x, min_y), Point::new(max_x, max_y))
    }

    /// Constructs a degenerate zero-area bounding box anchored at a single point.
    #[inline]
    #[must_use]
    pub const fn from_point(point: &Point) -> Self {
        Self {
            min: *point,
            max: *point,
        }
    }

    /// Global bounding box spanning the entire geographic world: `[-180, -90]` to `[+180, +90]`.
    #[inline]
    #[must_use]
    pub const fn world() -> Self {
        Self {
            min: Point::new(-180.0, -90.0),
            max: Point::new(180.0, 90.0),
        }
    }

    /// Constructs a degenerate empty bounding box at the origin: `(0, 0)` to `(0, 0)`.
    #[inline]
    #[must_use]
    pub fn empty() -> Self {
        Self::from_bounds(0.0, 0.0, 0.0, 0.0)
    }

    /// Minimum longitude boundary.
    #[inline]
    #[must_use]
    pub const fn min_x(&self) -> f64 {
        self.min.x
    }

    /// Minimum latitude boundary.
    #[inline]
    #[must_use]
    pub const fn min_y(&self) -> f64 {
        self.min.y
    }

    /// Maximum longitude boundary.
    #[inline]
    #[must_use]
    pub const fn max_x(&self) -> f64 {
        self.max.x
    }

    /// Maximum latitude boundary.
    #[inline]
    #[must_use]
    pub const fn max_y(&self) -> f64 {
        self.max.y
    }

    /// Vertical altitude interval (`[0.0, 0.0]` for planar 2D rectangles without `z`).
    #[inline]
    #[must_use]
    pub fn altitude_interval(&self) -> AltitudeInterval {
        AltitudeInterval::new(self.min.z.unwrap_or(0.0), self.max.z.unwrap_or(0.0))
    }

    /// Indicates whether this bounding box wraps across the 180th meridian (antimeridian).
    #[inline]
    #[must_use]
    pub fn is_antimeridian_crossing(&self) -> bool {
        self.min.x > self.max.x
    }

    /// Angular width in degrees (`max_x - min_x`, or wrapped across antimeridian).
    #[inline]
    #[must_use]
    pub fn width(&self) -> f64 {
        if self.is_antimeridian_crossing() {
            (180.0 - self.min.x) + (self.max.x + 180.0)
        } else {
            self.max.x - self.min.x
        }
    }

    /// Angular height in degrees (`max_y - min_y`).
    #[inline]
    #[must_use]
    pub fn height(&self) -> f64 {
        self.max.y - self.min.y
    }

    /// Planar coordinate area (`width * height`).
    #[inline]
    #[must_use]
    pub fn area(&self) -> f64 {
        self.width() * self.height()
    }

    /// Perimeter length in degrees (`2 * (width + height)`).
    #[inline]
    #[must_use]
    pub fn perimeter(&self) -> f64 {
        2.0 * (self.width() + self.height())
    }

    /// Evaluates whether another bounding box is completely enclosed within this box.
    #[inline]
    #[must_use]
    pub fn contains_rect(&self, other: &Self) -> bool {
        if other.min.y < self.min.y || other.max.y > self.max.y {
            return false;
        }
        match (
            self.is_antimeridian_crossing(),
            other.is_antimeridian_crossing(),
        ) {
            (false, false) | (true, true) => other.min.x >= self.min.x && other.max.x <= self.max.x,
            (false, true) => self.min.x <= -180.0 && self.max.x >= 180.0,
            (true, false) => {
                (other.min.x >= self.min.x && other.max.x <= 180.0)
                    || (other.min.x >= -180.0 && other.max.x <= self.max.x)
            }
        }
    }

    /// Evaluates whether this bounding box overlaps or touches another bounding box.
    #[inline]
    #[must_use]
    pub fn intersects_rect(&self, other: &Self) -> bool {
        if other.max.y < self.min.y || other.min.y > self.max.y {
            return false;
        }
        match (
            self.is_antimeridian_crossing(),
            other.is_antimeridian_crossing(),
        ) {
            (false, false) => !(other.max.x < self.min.x || other.min.x > self.max.x),
            (true, true) => true,
            (true, false) | (false, true) => other.max.x >= self.min.x || other.min.x <= self.max.x,
        }
    }

    /// Computes the minimal bounding box enclosing both `self` and a query point.
    #[inline]
    #[must_use]
    pub fn union_point(&self, point: &Point) -> Self {
        Self::from_bounds(
            self.min.x.min(point.x),
            self.min.y.min(point.y),
            self.max.x.max(point.x),
            self.max.y.max(point.y),
        )
    }

    /// Computes the minimal bounding box enclosing both `self` and another bounding box.
    #[inline]
    #[must_use]
    pub fn union_rect(&self, other: &Self) -> Self {
        Self::from_bounds(
            self.min.x.min(other.min.x),
            self.min.y.min(other.min.y),
            self.max.x.max(other.max.x),
            self.max.y.max(other.max.y),
        )
    }

    /// Computes the minimal bounding box enclosing both this and `other`.
    #[inline]
    #[must_use]
    pub fn union(&self, other: &Self) -> Self {
        self.union_rect(other)
    }

    /// Computes the intersection rectangle between two bounding boxes, if one exists.
    #[inline]
    #[must_use]
    pub fn intersection(&self, other: &Self) -> Option<Self> {
        if !self.intersects_rect(other) {
            return None;
        }
        Some(Self::from_bounds(
            self.min.x.max(other.min.x),
            self.min.y.max(other.min.y),
            self.max.x.min(other.max.x),
            self.max.y.min(other.max.y),
        ))
    }

    /// Returns the four corner vertices: `[SW, SE, NE, NW]`.
    #[must_use]
    pub fn corners(&self) -> [Point; 4] {
        [
            Point::new(self.min.x, self.min.y),
            Point::new(self.max.x, self.min.y),
            Point::new(self.max.x, self.max.y),
            Point::new(self.min.x, self.max.y),
        ]
    }
}

impl SpatialGeometry for Rect {
    #[inline]
    fn bounding_rect(&self) -> Self {
        *self
    }

    #[inline]
    fn center(&self) -> Point {
        let z_mid = match (self.min.z, self.max.z) {
            (Some(z1), Some(z2)) => Some((z1 + z2) * 0.5),
            (Some(z), None) | (None, Some(z)) => Some(z),
            (None, None) => None,
        };
        let mid_x = if self.is_antimeridian_crossing() {
            let mut m = (self.min.x + self.max.x + 360.0) * 0.5;
            if m > 180.0 {
                m -= 360.0;
            }
            m
        } else {
            (self.min.x + self.max.x) * 0.5
        };
        Point {
            x: mid_x,
            y: (self.min.y + self.max.y) * 0.5,
            z: z_mid,
        }
    }

    #[inline]
    fn contains_point(&self, point: &Point) -> bool {
        let x_contained = if self.is_antimeridian_crossing() {
            point.x >= self.min.x || point.x <= self.max.x
        } else {
            point.x >= self.min.x && point.x <= self.max.x
        };
        x_contained && point.y >= self.min.y && point.y <= self.max.y
    }

    #[inline]
    fn intersects_rect(&self, other: &Self) -> bool {
        Self::intersects_rect(self, other)
    }

    #[inline]
    fn as_rect(&self) -> Option<&Self> {
        Some(self)
    }

    fn distance_to_point(&self, point: &Point) -> f64 {
        if !self.min.x.is_finite()
            || !self.max.x.is_finite()
            || !self.min.y.is_finite()
            || !self.max.y.is_finite()
            || !point.x.is_finite()
            || !point.y.is_finite()
        {
            return f64::INFINITY;
        }
        if self.contains_point(point) {
            return 0.0;
        }
        let clamped_x = if self.min.x > self.max.x {
            if point.x >= self.min.x || point.x <= self.max.x {
                point.x
            } else {
                let mut dist_to_min = (point.x - self.min.x).abs();
                if dist_to_min > 180.0 {
                    dist_to_min = 360.0 - dist_to_min;
                }
                let mut dist_to_max = (point.x - self.max.x).abs();
                if dist_to_max > 180.0 {
                    dist_to_max = 360.0 - dist_to_max;
                }
                if dist_to_min < dist_to_max {
                    self.min.x
                } else {
                    self.max.x
                }
            }
        } else {
            self.min.x.max(point.x.min(self.max.x))
        };
        let clamped_y = self.min.y.max(point.y.min(self.max.y));
        Geodesic::haversine_distance(point, &Point::new(clamped_x, clamped_y))
    }

    fn to_geo_json(&self) -> String {
        format!(
            "{{\"type\":\"Polygon\",\"coordinates\":[[[{},{}],[{},{}],[{},{}],[{},{}],[{},{}]]]}}",
            self.min.x,
            self.min.y,
            self.max.x,
            self.min.y,
            self.max.x,
            self.max.y,
            self.min.x,
            self.max.y,
            self.min.x,
            self.min.y
        )
    }
}
