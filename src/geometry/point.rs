// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! 2D and 3D geographic point conforming to WGS84 coordinates and RFC 7946 GeoJSON.

use super::{geodesic::Geodesic, rect::Rect, traits::SpatialGeometry};
use serde::{Deserialize, Serialize};

/// Epsilon tolerance for floating-point coordinate equality (~0.11 mm on the equator).
pub const POINT_EPSILON: f64 = 1e-9;

/// A 2D or 3D geographic coordinate point conforming to WGS84.
///
/// Coordinates follow the RFC 7946 axis order:
/// - `x`: Longitude (Easting), in decimal degrees `[-180.0, +180.0]`.
/// - `y`: Latitude (Northing), in decimal degrees `[-90.0, +90.0]`.
/// - `z`: Optional altitude in meters above the reference ellipsoid.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    /// Longitude (Easting) in decimal degrees.
    pub x: f64,
    /// Latitude (Northing) in decimal degrees.
    pub y: f64,
    /// Optional altitude in meters.
    pub z: Option<f64>,
}

impl Point {
    /// Constructs a 2D coordinate point `(x = lon, y = lat)`.
    #[inline]
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y, z: None }
    }

    /// Constructs a 3D coordinate point `(x = lon, y = lat, z = alt)`.
    #[inline]
    #[must_use]
    pub const fn new_3d(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z: Some(z) }
    }

    /// Constructs a 3D coordinate point at the origin `(0.0, 0.0, 0.0)`.
    #[inline]
    #[must_use]
    pub const fn zero_3d() -> Self {
        Self::new_3d(0.0, 0.0, 0.0)
    }

    /// Convenience constructor using `(latitude, longitude)`.
    #[inline]
    #[must_use]
    pub const fn from_lat_lon(latitude: f64, longitude: f64) -> Self {
        Self::new(longitude, latitude)
    }

    /// Convenience constructor using `(latitude, longitude, altitude)`.
    #[inline]
    #[must_use]
    pub const fn from_lat_lon_alt(latitude: f64, longitude: f64, altitude: f64) -> Self {
        Self::new_3d(longitude, latitude, altitude)
    }

    /// Longitude in decimal degrees ($x$).
    #[inline]
    #[must_use]
    pub const fn longitude(&self) -> f64 {
        self.x
    }

    /// Latitude in decimal degrees ($y$).
    #[inline]
    #[must_use]
    pub const fn latitude(&self) -> f64 {
        self.y
    }

    /// Optional altitude in meters ($z$).
    #[inline]
    #[must_use]
    pub const fn altitude(&self) -> Option<f64> {
        self.z
    }

    /// Altitude in meters, defaulting to $0.0$ (sea level) if unspecified.
    #[inline]
    #[must_use]
    pub fn altitude_or_zero(&self) -> f64 {
        self.z.unwrap_or(0.0)
    }

    /// Computes the great-circle surface distance in meters using the Haversine formula.
    #[inline]
    #[must_use]
    pub fn distance(&self, other: &Self) -> f64 {
        Geodesic::haversine_distance(self, other)
    }

    /// Computes composite 3D distance combining surface geodesics with elevation delta.
    #[inline]
    #[must_use]
    pub fn distance_3d(&self, other: &Self) -> f64 {
        let horizontal = self.distance(other);
        let dz = other.altitude_or_zero() - self.altitude_or_zero();
        (horizontal * horizontal + dz * dz).sqrt()
    }
}

impl SpatialGeometry for Point {
    #[inline]
    fn bounding_rect(&self) -> Rect {
        Rect::from_point(self)
    }

    #[inline]
    fn center(&self) -> Self {
        *self
    }

    #[inline]
    fn contains_point(&self, point: &Self) -> bool {
        (self.x - point.x).abs() < POINT_EPSILON && (self.y - point.y).abs() < POINT_EPSILON
    }

    #[inline]
    fn intersects_rect(&self, rect: &Rect) -> bool {
        rect.contains_point(self)
    }

    #[inline]
    fn distance_to_point(&self, point: &Self) -> f64 {
        self.distance(point)
    }

    #[inline]
    fn as_point(&self) -> Option<&Self> {
        Some(self)
    }

    fn crosses_segment(&self, p1: &Self, p2: &Self) -> bool {
        Geodesic::distance_to_segment(self, p1, p2) < 1e-4
    }

    fn to_geo_json(&self) -> String {
        match self.z {
            Some(z) => format!(
                "{{\"type\":\"Point\",\"coordinates\":[{},{},{}]}}",
                self.x, self.y, z
            ),
            None => format!(
                "{{\"type\":\"Point\",\"coordinates\":[{},{}]}}",
                self.x, self.y
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_point_creation_and_accessors() {
        let p2d = Point::from_lat_lon(37.7749, -122.4194);
        assert_eq!(p2d.latitude(), 37.7749);
        assert_eq!(p2d.longitude(), -122.4194);
        assert_eq!(p2d.altitude(), None);
        assert_eq!(p2d.altitude_or_zero(), 0.0);

        let p3d = Point::from_lat_lon_alt(37.7749, -122.4194, 150.0);
        assert_eq!(p3d.altitude(), Some(150.0));
        assert_eq!(p3d.altitude_or_zero(), 150.0);
    }

    #[test]
    fn test_point_containment_and_geojson() {
        let p1 = Point::new(-122.4194, 37.7749);
        let p2 = Point::new(-122.4194000001, 37.7749000001);
        assert!(p1.contains_point(&p2));

        assert_eq!(
            p1.to_geo_json(),
            "{\"type\":\"Point\",\"coordinates\":[-122.4194,37.7749]}"
        );
        let p3 = Point::new_3d(-122.4194, 37.7749, 10.5);
        assert_eq!(
            p3.to_geo_json(),
            "{\"type\":\"Point\",\"coordinates\":[-122.4194,37.7749,10.5]}"
        );
    }
}
