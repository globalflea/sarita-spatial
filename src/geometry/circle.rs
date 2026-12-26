// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! 2D geodetic Circle and Distance primitives.

use super::{geodesic::Geodesic, point::Point, rect::Rect, traits::SpatialGeometry};
use serde::{Deserialize, Serialize};

/// Strongly-typed metric distance value with unit conversions.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct Distance {
    /// Distance in meters.
    pub meters: f64,
}

impl Distance {
    /// Mean WGS84 Earth radius in meters.
    pub const EARTH_RADIUS_METERS: f64 = 6_371_008.8;

    /// Constructs a `Distance` in meters.
    #[inline]
    #[must_use]
    pub const fn meters(m: f64) -> Self {
        Self { meters: m }
    }

    /// Constructs a `Distance` from kilometers.
    #[inline]
    #[must_use]
    pub fn kilometers(km: f64) -> Self {
        Self {
            meters: km * 1000.0,
        }
    }

    /// Constructs a `Distance` from statute miles.
    #[inline]
    #[must_use]
    pub fn miles(mi: f64) -> Self {
        Self {
            meters: mi * 1609.344,
        }
    }

    /// Constructs a `Distance` from nautical miles.
    #[inline]
    #[must_use]
    pub fn nautical_miles(nm: f64) -> Self {
        Self {
            meters: nm * 1852.0,
        }
    }

    /// Constructs a `Distance` from feet.
    #[inline]
    #[must_use]
    pub fn feet(ft: f64) -> Self {
        Self {
            meters: ft * 0.3048,
        }
    }

    /// Constructs a `Distance` from spherical radians on WGS84.
    #[inline]
    #[must_use]
    pub fn radians(rad: f64) -> Self {
        Self {
            meters: rad * Self::EARTH_RADIUS_METERS,
        }
    }

    /// Value in meters.
    #[inline]
    #[must_use]
    pub const fn in_meters(self) -> f64 {
        self.meters
    }

    /// Value in kilometers.
    #[inline]
    #[must_use]
    pub fn in_kilometers(self) -> f64 {
        self.meters / 1000.0
    }

    /// Value in statute miles.
    #[inline]
    #[must_use]
    pub fn in_miles(self) -> f64 {
        self.meters / 1609.344
    }

    /// Value in spherical radians on WGS84.
    #[inline]
    #[must_use]
    pub fn in_radians(self) -> f64 {
        self.meters / Self::EARTH_RADIUS_METERS
    }
}

/// A 2D geodetic circular buffer defined by a center coordinate and metric radius.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Circle {
    /// Center coordinate `(lon, lat)`.
    pub center: Point,
    /// Radius in meters.
    pub radius_meters: f64,
}

impl Circle {
    /// Constructs a `Circle` with center point and non-negative radius in meters.
    #[must_use]
    pub fn new(center: Point, radius_meters: f64) -> Self {
        let safe_radius = if radius_meters.is_nan() || radius_meters < 0.0 {
            0.0
        } else {
            radius_meters
        };
        Self {
            center,
            radius_meters: safe_radius,
        }
    }

    /// Constructs a `Circle` with center point and strongly-typed `Distance`.
    #[must_use]
    pub fn with_distance(center: Point, radius: Distance) -> Self {
        Self::new(center, radius.meters)
    }

    /// Minimum 2D bounding rectangle enclosing the circle.
    #[must_use]
    pub fn rect(&self) -> Rect {
        let lat_delta = self.radius_meters / 111_139.0;
        let cos_lat = (self.center.y * std::f64::consts::PI / 180.0).cos();
        let lon_delta = if cos_lat.abs() > 1e-6 {
            self.radius_meters / (111_139.0 * cos_lat.abs())
        } else {
            180.0
        };
        Rect::from_bounds(
            (-180.0_f64).max(self.center.x - lon_delta),
            (-90.0_f64).max(self.center.y - lat_delta),
            (180.0_f64).min(self.center.x + lon_delta),
            (90.0_f64).min(self.center.y + lat_delta),
        )
    }
}

impl SpatialGeometry for Circle {
    #[inline]
    fn bounding_rect(&self) -> Rect {
        self.rect()
    }

    #[inline]
    fn center(&self) -> Point {
        self.center
    }

    #[inline]
    fn contains_point(&self, point: &Point) -> bool {
        Geodesic::haversine_distance(&self.center, point) <= self.radius_meters
    }

    #[inline]
    fn intersects_rect(&self, rect: &Rect) -> bool {
        rect.distance_to_point(&self.center) <= self.radius_meters
    }

    #[inline]
    fn crosses_segment(&self, p1: &Point, p2: &Point) -> bool {
        Geodesic::distance_to_segment(&self.center, p1, p2) <= self.radius_meters
    }

    #[inline]
    fn distance_to_point(&self, point: &Point) -> f64 {
        (Geodesic::haversine_distance(&self.center, point) - self.radius_meters).max(0.0)
    }

    fn to_geo_json(&self) -> String {
        format!(
            "{{\"type\":\"Feature\",\"geometry\":{},\"properties\":{{\"radius_meters\":{},\"shape\":\"Circle\"}}}}",
            self.center.to_geo_json(),
            self.radius_meters
        )
    }
}
