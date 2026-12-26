// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! 3D volumetric prism formed by vertically extruding a 2D Polygon between altitude bounds.

use super::{
    altitude::AltitudeInterval, geodesic3d::Geodesic3D, point::Point, polygon::Polygon, rect::Rect,
    traits::SpatialGeometry,
};
use serde::{Deserialize, Serialize};

/// 3D polygonal prism extruded vertically between a floor and ceiling altitude.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Prism3D {
    /// 2D polygonal base footprint.
    pub base: Polygon,
    /// Vertical altitude interval `[min, max]` in meters.
    pub altitude: AltitudeInterval,
}

impl Prism3D {
    /// Constructs a 3D prism from a 2D base polygon and a vertical altitude interval.
    #[must_use]
    pub fn new(base: Polygon, altitude: AltitudeInterval) -> Self {
        Self { base, altitude }
    }

    /// Constructs a 3D prism from a 2D base polygon and explicit floor and ceiling altitudes.
    #[must_use]
    pub fn from_min_max_altitude(base: Polygon, min_altitude: f64, max_altitude: f64) -> Self {
        Self::new(base, AltitudeInterval::new(min_altitude, max_altitude))
    }

    /// Floor altitude in meters ($z_{\min}$).
    #[inline]
    #[must_use]
    pub fn min_altitude(&self) -> f64 {
        self.altitude.min
    }

    /// Ceiling altitude in meters ($z_{\max}$).
    #[inline]
    #[must_use]
    pub fn max_altitude(&self) -> f64 {
        self.altitude.max
    }
}

impl SpatialGeometry for Prism3D {
    #[inline]
    fn bounding_rect(&self) -> Rect {
        let r = self.base.bounding_rect();
        Rect::new(
            Point::new_3d(r.min.x, r.min.y, self.altitude.min),
            Point::new_3d(r.max.x, r.max.y, self.altitude.max),
        )
    }

    #[inline]
    fn center(&self) -> Point {
        let base_c = self.base.center();
        Point::new_3d(base_c.x, base_c.y, self.altitude.midpoint())
    }

    fn contains_point(&self, point: &Point) -> bool {
        let alt = point.altitude_or_zero();
        if !self.altitude.contains(alt) {
            return false;
        }
        self.base.contains_point(point)
    }

    #[inline]
    fn intersects_rect(&self, rect: &Rect) -> bool {
        self.altitude.intersects(&rect.altitude_interval()) && self.base.intersects_rect(rect)
    }

    #[inline]
    fn crosses_segment(&self, p1: &Point, p2: &Point) -> bool {
        Geodesic3D::segment_intersects_prism3d(p1, p2, self)
    }

    #[inline]
    fn as_prism3d(&self) -> Option<&Prism3D> {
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
        let horizontal = self.base.distance_to_point(point);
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
            "{{\"type\":\"Feature\",\"geometry\":{},\"properties\":{{\"min_altitude\":{},\"max_altitude\":{},\"shape\":\"Prism3D\"}}}}",
            self.base.to_geo_json(),
            self.altitude.min,
            self.altitude.max
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_prism3d_containment_and_stratification() {
        let base = Polygon::new(
            vec![
                Point::new(0.0, 0.0),
                Point::new(10.0, 0.0),
                Point::new(10.0, 10.0),
                Point::new(0.0, 10.0),
                Point::new(0.0, 0.0),
            ],
            vec![],
        )
        .unwrap();

        let prism = Prism3D::new(base, AltitudeInterval::new(100.0, 300.0));
        let p_inside = Point::new_3d(5.0, 5.0, 200.0);
        let p_above = Point::new_3d(5.0, 5.0, 400.0);
        assert!(prism.contains_point(&p_inside));
        assert!(!prism.contains_point(&p_above));

        let ground_rect = Rect::from_bounds(2.0, 2.0, 8.0, 8.0);
        assert!(!prism.intersects_rect(&ground_rect));
        assert!(!prism.intersects_geometry(&ground_rect));
    }
}
