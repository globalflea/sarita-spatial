// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! 3D circular cylinder formed by vertically extruding a circular buffer.

use super::{
    altitude::AltitudeInterval, geodesic::Geodesic, geodesic3d::Geodesic3D, point::Point,
    rect::Rect, traits::SpatialGeometry,
};
use serde::{Deserialize, Serialize};

/// 3D circular cylinder defined by 2D center, radius, and vertical altitude interval.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Cylinder3D {
    /// Planar/3D center coordinate point (lon, lat, midpoint alt).
    pub center: Point,
    /// Radial radius in meters.
    pub radius_meters: f64,
    /// Vertical altitude interval `[min, max]` in meters.
    pub altitude: AltitudeInterval,
}

impl Cylinder3D {
    /// Constructs a 3D cylinder from a center point, radius, and altitude interval.
    #[must_use]
    pub fn new(center: Point, radius_meters: f64, altitude: AltitudeInterval) -> Self {
        let safe_radius = if radius_meters.is_nan() || radius_meters < 0.0 {
            0.0
        } else {
            radius_meters
        };
        let center_3d = if center.z.is_some() {
            center
        } else {
            Point::new_3d(center.x, center.y, altitude.midpoint())
        };
        Self {
            center: center_3d,
            radius_meters: safe_radius,
            altitude,
        }
    }

    /// Convenience constructor with explicit floor and ceiling altitudes in meters.
    #[must_use]
    pub fn from_min_max_altitude(
        center: Point,
        radius_meters: f64,
        min_altitude: f64,
        max_altitude: f64,
    ) -> Self {
        Self::new(
            center,
            radius_meters,
            AltitudeInterval::new(min_altitude, max_altitude),
        )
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

        Rect::new(
            Point::new_3d(
                (-180.0_f64).max(self.center.x - lon_delta),
                (-90.0_f64).max(self.center.y - lat_delta),
                self.altitude.min,
            ),
            Point::new_3d(
                (180.0_f64).min(self.center.x + lon_delta),
                (90.0_f64).min(self.center.y + lat_delta),
                self.altitude.max,
            ),
        )
    }
}

impl SpatialGeometry for Cylinder3D {
    #[inline]
    fn bounding_rect(&self) -> Rect {
        self.rect()
    }

    #[inline]
    fn center(&self) -> Point {
        Point::new_3d(self.center.x, self.center.y, self.altitude.midpoint())
    }

    fn contains_point(&self, point: &Point) -> bool {
        let alt = point.altitude_or_zero();
        if !self.altitude.contains(alt) {
            return false;
        }
        Geodesic::haversine_distance(&self.center, point) <= self.radius_meters
    }

    #[inline]
    fn intersects_rect(&self, rect: &Rect) -> bool {
        self.altitude.intersects(&rect.altitude_interval())
            && rect.distance_to_point(&self.center) <= self.radius_meters
    }

    #[inline]
    fn crosses_segment(&self, p1: &Point, p2: &Point) -> bool {
        Geodesic3D::segment_intersects_cylinder3d(p1, p2, self)
    }

    #[inline]
    fn as_cylinder3d(&self) -> Option<&Cylinder3D> {
        Some(self)
    }

    #[inline]
    fn altitude_interval(&self) -> Option<AltitudeInterval> {
        Some(self.altitude)
    }

    fn distance_to_point(&self, point: &Point) -> f64 {
        if self.contains_point(point) {
            return 0.0;
        }
        let horizontal =
            (Geodesic::haversine_distance(&self.center, point) - self.radius_meters).max(0.0);
        let alt = point.altitude_or_zero();
        let vertical = if alt < self.altitude.min {
            self.altitude.min - alt
        } else if alt > self.altitude.max {
            alt - self.altitude.max
        } else {
            0.0
        };

        (horizontal * horizontal + vertical * vertical).sqrt()
    }

    fn to_geo_json(&self) -> String {
        format!(
            "{{\"type\":\"Feature\",\"geometry\":{},\"properties\":{{\"radius_meters\":{},\"min_altitude\":{},\"max_altitude\":{},\"shape\":\"Cylinder3D\"}}}}",
            self.center.to_geo_json(),
            self.radius_meters,
            self.altitude.min,
            self.altitude.max
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cylinder3d_containment_and_stratification() {
        let cyl = Cylinder3D::new(
            Point::new(0.0, 51.55),
            100.0,
            AltitudeInterval::new(500.0, 1000.0),
        );
        assert_eq!(cyl.center.z, Some(750.0));
        let p_in = Point::new_3d(0.0, 51.55, 750.0);
        let p_too_low = Point::new_3d(0.0, 51.55, 200.0);
        assert!(cyl.contains_point(&p_in));
        assert!(!cyl.contains_point(&p_too_low));

        let ground_rect = Rect::from_bounds(-0.1, 51.5, 0.1, 51.6);
        assert!(!cyl.intersects_rect(&ground_rect));
        assert!(!cyl.intersects_geometry(&ground_rect));

        let ground_cyl =
            Cylinder3D::from_min_max_altitude(Point::new(0.0, 51.55), 100.0, -50.0, 100.0);
        assert!(ground_cyl.intersects_rect(&ground_rect));
        assert!(ground_cyl.intersects_geometry(&ground_rect));
    }
}
