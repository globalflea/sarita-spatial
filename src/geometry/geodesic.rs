// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.
//
// Derived from latlon-spherical.js of the geodesy library by Chris Veness (https://github.com/chrisveness/geodesy),
// Copyright (c) 2014 Chris Veness, MIT (LICENSES/geodesy.txt).
// Changed: rewritten in Rust; rounding errors are clamped, longitudes are wrapped in another way, and the cross-track distance has no sign.

//! Spherical geodesic algorithms (Haversine, great-circle) on a sphere of the WGS84 mean earth radius.

use super::point::Point;
use std::f64::consts::PI;

/// WGS84 mean earth radius in meters (IUGG standard: 6,371,008.8 meters).
pub const EARTH_RADIUS_METERS: f64 = 6_371_008.8;

/// Spherical geodesic routines on the WGS84 mean earth radius.
pub struct Geodesic;

impl Geodesic {
    /// Converts degrees to radians.
    #[inline]
    #[must_use]
    pub fn to_radians(deg: f64) -> f64 {
        deg * PI / 180.0
    }

    /// Converts radians to degrees.
    #[inline]
    #[must_use]
    pub fn to_degrees(rad: f64) -> f64 {
        rad * 180.0 / PI
    }

    /// Computes great-circle surface distance in meters using the Haversine formula.
    #[must_use]
    pub fn haversine_distance(p1: &Point, p2: &Point) -> f64 {
        let lat1 = Self::to_radians(p1.y);
        let lat2 = Self::to_radians(p2.y);
        let delta_lat = Self::to_radians(p2.y - p1.y);
        let delta_lon = Self::to_radians(p2.x - p1.x);

        let a = (delta_lat * 0.5).sin().powi(2)
            + lat1.cos() * lat2.cos() * (delta_lon * 0.5).sin().powi(2);
        let c = 2.0 * a.sqrt().atan2((1.0 - a).max(0.0).sqrt());
        EARTH_RADIUS_METERS * c
    }

    /// Computes initial bearing (forward azimuth) from point 1 to point 2 in degrees `[0, 360)`.
    #[must_use]
    pub fn initial_bearing(p1: &Point, p2: &Point) -> f64 {
        let lat1 = Self::to_radians(p1.y);
        let lat2 = Self::to_radians(p2.y);
        let delta_lon = Self::to_radians(p2.x - p1.x);

        let y = delta_lon.sin() * lat2.cos();
        let x = lat1.cos() * lat2.sin() - lat1.sin() * lat2.cos() * delta_lon.cos();
        let deg = Self::to_degrees(y.atan2(x));
        (deg + 360.0).rem_euclid(360.0)
    }

    /// Projects destination point along a given great-circle bearing and distance.
    #[must_use]
    pub fn destination_point(origin: &Point, distance_meters: f64, bearing_degrees: f64) -> Point {
        let delta = distance_meters / EARTH_RADIUS_METERS;
        let theta = Self::to_radians(bearing_degrees);
        let phi1 = Self::to_radians(origin.y);
        let lambda1 = Self::to_radians(origin.x);

        let sin_phi2 = phi1.sin() * delta.cos() + phi1.cos() * delta.sin() * theta.cos();
        let phi2 = sin_phi2.clamp(-1.0, 1.0).asin();
        let y = theta.sin() * delta.sin() * phi1.cos();
        let x = delta.cos() - phi1.sin() * sin_phi2;
        let lambda2 = lambda1 + y.atan2(x);

        let lon_deg = Self::to_degrees(lambda2);
        let normalized_lon = ((lon_deg + 180.0).rem_euclid(360.0)) - 180.0;
        Point::new(normalized_lon, Self::to_degrees(phi2))
    }

    /// Computes perpendicular cross-track error in meters relative to a great-circle path.
    #[must_use]
    pub fn cross_track_distance(point: &Point, start: &Point, end: &Point) -> f64 {
        let delta13 = Self::haversine_distance(start, point) / EARTH_RADIUS_METERS;
        let theta13 = Self::to_radians(Self::initial_bearing(start, point));
        let theta12 = Self::to_radians(Self::initial_bearing(start, end));
        let sin_alpha = delta13.sin() * (theta13 - theta12).sin();
        let clamped = sin_alpha.clamp(-1.0, 1.0);
        (clamped.asin() * EARTH_RADIUS_METERS).abs()
    }

    /// Computes minimum surface distance in meters from a query point to line segment `[a, b]`.
    ///
    /// Scales longitude by $\cos(\text{latitude})$ to eliminate high-latitude projection distortion.
    #[must_use]
    pub fn distance_to_segment(point: &Point, a: &Point, b: &Point) -> f64 {
        let mid_lat_rad = Self::to_radians((a.y + b.y) * 0.5);
        let lon_scale = mid_lat_rad.cos().abs().max(1e-6);

        let dx = (b.x - a.x) * lon_scale;
        let dy = b.y - a.y;
        let l2 = dx * dx + dy * dy;

        if l2 < 1e-18 {
            return Self::haversine_distance(point, a);
        }

        let px = (point.x - a.x) * lon_scale;
        let py = point.y - a.y;
        let t = ((px * dx + py * dy) / l2).clamp(0.0, 1.0);

        let proj = Point::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y));
        Self::haversine_distance(point, &proj)
    }

    /// Evaluates whether 2D line segment `[p1, p2]` intersects line segment `[p3, p4]`.
    #[must_use]
    pub fn segments_intersect(p1: &Point, p2: &Point, p3: &Point, p4: &Point) -> bool {
        let ccw = |a: &Point, b: &Point, c: &Point| -> f64 {
            (c.y - a.y) * (b.x - a.x) - (b.y - a.y) * (c.x - a.x)
        };

        let d1 = ccw(p1, p2, p3);
        let d2 = ccw(p1, p2, p4);
        let d3 = ccw(p3, p4, p1);
        let d4 = ccw(p3, p4, p2);

        if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
            && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
        {
            return true;
        }

        let on_segment = |p: &Point, a: &Point, b: &Point| -> bool {
            p.x >= a.x.min(b.x) - 1e-12
                && p.x <= a.x.max(b.x) + 1e-12
                && p.y >= a.y.min(b.y) - 1e-12
                && p.y <= a.y.max(b.y) + 1e-12
        };

        (d1.abs() < 1e-12 && on_segment(p3, p1, p2))
            || (d2.abs() < 1e-12 && on_segment(p4, p1, p2))
            || (d3.abs() < 1e-12 && on_segment(p1, p3, p4))
            || (d4.abs() < 1e-12 && on_segment(p2, p3, p4))
    }

    /// The point where the segment from `p1` to `p2` crosses the segment from `p3` to `p4`, if there is exactly one.
    ///
    /// A point of the first segment is `p1 + s·d1`, one of the second `p3 + t·d2`. Taking the cross product of
    /// `p1 + s·d1 = p3 + t·d2` with `d2` and with `d1` leaves `s = (w × d2) / (d1 × d2)` and `t = (w × d1) / (d1 × d2)`,
    /// where `w = p3 − p1`. The segments cross when both shares lie in 0 to 1. Parallel segments give `None`, also
    /// when they overlap.
    #[must_use]
    pub fn intersection_point(p1: &Point, p2: &Point, p3: &Point, p4: &Point) -> Option<Point> {
        let cross = |ax: f64, ay: f64, bx: f64, by: f64| ax * by - ay * bx;
        let (d1x, d1y) = (p2.x - p1.x, p2.y - p1.y);
        let (d2x, d2y) = (p4.x - p3.x, p4.y - p3.y);
        let (wx, wy) = (p3.x - p1.x, p3.y - p1.y);
        let turn = cross(d1x, d1y, d2x, d2y);
        if turn.abs() < 1e-14 {
            return None;
        }
        let along_first = cross(wx, wy, d2x, d2y) / turn;
        let along_second = cross(wx, wy, d1x, d1y) / turn;
        let within = |share: f64| (0.0..=1.0).contains(&share);
        (within(along_first) && within(along_second))
            .then(|| Point::new(p1.x + along_first * d1x, p1.y + along_first * d1y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_haversine_known_distances() {
        let p1 = Point::new(0.0, 0.0);
        let p2 = Point::new(0.0, 1.0); // ~111.19 km
        let d = Geodesic::haversine_distance(&p1, &p2);
        assert!((d - 111_195.0).abs() < 200.0);

        let p_same = Point::new(10.0, 20.0);
        assert_eq!(Geodesic::haversine_distance(&p_same, &p_same), 0.0);
    }

    #[test]
    fn test_segments_intersect() {
        let p1 = Point::new(0.0, 0.0);
        let p2 = Point::new(10.0, 10.0);
        let p3 = Point::new(0.0, 10.0);
        let p4 = Point::new(10.0, 0.0);

        assert!(Geodesic::segments_intersect(&p1, &p2, &p3, &p4));
        let inter = Geodesic::intersection_point(&p1, &p2, &p3, &p4).unwrap();
        assert!((inter.x - 5.0).abs() < 1e-9);
        assert!((inter.y - 5.0).abs() < 1e-9);
    }

    #[test]
    fn intersection_point_of_known_segments() {
        let p = |x: f64, y: f64| Point::new(x, y);
        // y = x and x + y = 2 meet in (1, 1)
        let hit =
            Geodesic::intersection_point(&p(0.0, 0.0), &p(2.0, 2.0), &p(0.0, 2.0), &p(2.0, 0.0))
                .unwrap();
        assert!((hit.x - 1.0).abs() < 1e-15 && (hit.y - 1.0).abs() < 1e-15);
        // meeting at an end point counts
        let end =
            Geodesic::intersection_point(&p(0.0, 0.0), &p(1.0, 0.0), &p(1.0, 0.0), &p(1.0, 5.0))
                .unwrap();
        assert!((end.x - 1.0).abs() < 1e-15 && end.y.abs() < 1e-15);
        // the lines cross, the segments do not
        assert!(
            Geodesic::intersection_point(&p(0.0, 0.0), &p(1.0, 1.0), &p(3.0, 0.0), &p(0.0, 3.0))
                .is_none()
        );
        // parallel and overlapping
        assert!(
            Geodesic::intersection_point(&p(0.0, 0.0), &p(1.0, 0.0), &p(0.0, 1.0), &p(1.0, 1.0))
                .is_none()
        );
        assert!(
            Geodesic::intersection_point(&p(0.0, 0.0), &p(2.0, 0.0), &p(1.0, 0.0), &p(3.0, 0.0))
                .is_none()
        );
        // the same point whichever segment is named first
        let (a, b, c, d) = (p(-1.0, 0.5), p(4.0, 2.5), p(0.0, 3.0), p(3.0, -1.0));
        let one = Geodesic::intersection_point(&a, &b, &c, &d).unwrap();
        let other = Geodesic::intersection_point(&c, &d, &a, &b).unwrap();
        assert!((one.x - other.x).abs() < 1e-12 && (one.y - other.y).abs() < 1e-12);
    }
}
