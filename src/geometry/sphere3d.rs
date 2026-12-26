// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! 3D radial sphere in geographic coordinates and metric radius.

use super::{
    altitude::AltitudeInterval, box3d::Box3D, geodesic3d::Geodesic3D, point::Point, rect::Rect,
    traits::SpatialGeometry,
};
use serde::{Deserialize, Serialize};

/// 3D spherical bubble defined by center coordinates and radius in meters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Sphere3D {
    /// 3D center point (lon, lat, alt).
    pub center: Point,
    /// Radial radius in meters.
    pub radius_meters: f64,
}

impl Sphere3D {
    /// Constructs a 3D sphere from a center point and non-negative radius in meters.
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

    /// Vertical altitude interval spanned by the sphere.
    #[inline]
    #[must_use]
    pub fn altitude(&self) -> AltitudeInterval {
        let cz = self.center.altitude_or_zero();
        AltitudeInterval::new(cz - self.radius_meters, cz + self.radius_meters)
    }

    /// 2D minimum bounding rectangle enclosing the horizontal circular projection (with altitude bounds).
    #[must_use]
    pub fn rect(&self) -> Rect {
        let lat_delta = self.radius_meters / 111_139.0;
        let cos_lat = (self.center.y * std::f64::consts::PI / 180.0).cos();
        let lon_delta = if cos_lat.abs() > 1e-6 {
            self.radius_meters / (111_139.0 * cos_lat.abs())
        } else {
            180.0
        };
        let cz = self.center.altitude_or_zero();
        Rect::new(
            Point::new_3d(
                (-180.0_f64).max(self.center.x - lon_delta),
                (-90.0_f64).max(self.center.y - lat_delta),
                cz - self.radius_meters,
            ),
            Point::new_3d(
                (180.0_f64).min(self.center.x + lon_delta),
                (90.0_f64).min(self.center.y + lat_delta),
                cz + self.radius_meters,
            ),
        )
    }

    /// 3D minimum bounding box enclosing the sphere.
    #[must_use]
    pub fn bounding_box(&self) -> Box3D {
        Box3D::from_rect_altitude(&self.rect(), &self.altitude())
    }

    /// Evaluates whether the sphere intersects a 3D bounding box.
    #[must_use]
    pub fn intersects_box(&self, box3d: &Box3D) -> bool {
        box3d.distance_to_point(&self.center) <= self.radius_meters
    }
}

impl SpatialGeometry for Sphere3D {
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
        self.center.distance_3d(point) <= self.radius_meters
    }

    #[inline]
    fn intersects_rect(&self, rect: &Rect) -> bool {
        let rect_alt = rect.altitude_interval();
        let cz = self.center.altitude_or_zero();
        let clamped_z = rect_alt.min.max(cz.min(rect_alt.max));
        let dz = (cz - clamped_z).abs();
        if dz > self.radius_meters {
            return false;
        }
        let r_eff = (self.radius_meters * self.radius_meters - dz * dz)
            .max(0.0)
            .sqrt();
        rect.distance_to_point(&self.center) <= r_eff
    }

    #[inline]
    fn crosses_segment(&self, p1: &Point, p2: &Point) -> bool {
        Geodesic3D::segment_intersects_sphere3d(p1, p2, self)
    }

    #[inline]
    fn as_sphere3d(&self) -> Option<&Sphere3D> {
        Some(self)
    }

    #[inline]
    fn altitude_interval(&self) -> Option<AltitudeInterval> {
        Some(self.altitude())
    }

    #[inline]
    fn distance_to_point(&self, point: &Point) -> f64 {
        (self.center.distance_3d(point) - self.radius_meters).max(0.0)
    }

    fn to_geo_json(&self) -> String {
        format!(
            "{{\"type\":\"Feature\",\"geometry\":{},\"properties\":{{\"radius_meters\":{},\"shape\":\"Sphere3D\"}}}}",
            self.center.to_geo_json(),
            self.radius_meters
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sphere3d_containment_and_stratification() {
        let s = Sphere3D::new(Point::new_3d(0.0, 51.55, 1000.0), 100.0);
        let p_inside = Point::new_3d(0.0, 51.55, 1020.0);
        let p_outside = Point::new_3d(0.0, 51.55, 1150.0);
        assert!(s.contains_point(&p_inside));
        assert!(!s.contains_point(&p_outside));

        let ground_rect = Rect::from_bounds(-0.1, 51.5, 0.1, 51.6);
        assert!(!s.intersects_rect(&ground_rect));
        assert!(!s.intersects_geometry(&ground_rect));

        let ground_sphere = Sphere3D::new(Point::new_3d(0.0, 51.55, 50.0), 100.0);
        assert!(ground_sphere.intersects_rect(&ground_rect));
        assert!(ground_sphere.intersects_geometry(&ground_rect));
    }
}
