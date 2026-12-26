// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.
//
// Derived from PNPOLY by W. Randolph Franklin (http://www.ecse.rpi.edu/~wrf/Research/Short_Notes/pnpoly.html),
// Copyright (c) 1970-2003, Wm. Randolph Franklin, the notice in the named file (LICENSES/pnpoly.txt).
// Changed: point_in_ring was rewritten in Rust; a ring of fewer than 3 points contains nothing.

//! Planar polygon consisting of an exterior ring and zero or more interior holes.

use super::{geodesic::Geodesic, point::Point, rect::Rect, traits::SpatialGeometry};
use crate::error::{Result, SpatialError};
use serde::{Deserialize, Serialize};

/// 2D planar polygon conforming to RFC 7946 GeoJSON.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Polygon {
    /// Closed exterior boundary linear ring.
    pub exterior: Vec<Point>,
    /// Closed interior hole linear rings.
    pub holes: Vec<Vec<Point>>,
    /// Precomputed minimum bounding rectangle.
    pub rect: Rect,
}

impl Polygon {
    /// Constructs a Polygon from an exterior ring and optional interior hole rings.
    ///
    /// Automatically ensures rings are closed by appending the first vertex if needed.
    ///
    /// # Errors
    /// Returns `SpatialError::InvalidGeometry` if vertices are insufficient or non-finite.
    pub fn new(mut exterior: Vec<Point>, holes: Vec<Vec<Point>>) -> Result<Self> {
        if exterior.len() < 3 {
            return Err(SpatialError::InvalidGeometry(
                "Exterior ring must contain at least 3 vertices".to_string(),
            ));
        }
        if exterior
            .iter()
            .chain(holes.iter().flatten())
            .any(|p| !p.x.is_finite() || !p.y.is_finite() || p.z.is_some_and(|z| !z.is_finite()))
        {
            return Err(SpatialError::InvalidGeometry(
                "Polygon contains non-finite coordinates".to_string(),
            ));
        }

        if exterior.first() != exterior.last() {
            if let Some(first) = exterior.first().copied() {
                exterior.push(first);
            }
        }
        if exterior.len() < 4 {
            return Err(SpatialError::InvalidGeometry(
                "Closed exterior ring must contain at least 4 coordinates".to_string(),
            ));
        }

        let mut sanitized_holes = Vec::new();
        for mut h in holes {
            if h.len() >= 3 {
                if h.first() != h.last() {
                    if let Some(first) = h.first().copied() {
                        h.push(first);
                    }
                }
                if h.len() >= 4 {
                    sanitized_holes.push(h);
                }
            }
        }

        let mut min_x = exterior[0].x;
        let mut min_y = exterior[0].y;
        let mut max_x = exterior[0].x;
        let mut max_y = exterior[0].y;

        for p in &exterior {
            min_x = min_x.min(p.x);
            min_y = min_y.min(p.y);
            max_x = max_x.max(p.x);
            max_y = max_y.max(p.y);
        }

        let rect = Rect::from_bounds(min_x, min_y, max_x, max_y);
        Ok(Self {
            exterior,
            holes: sanitized_holes,
            rect,
        })
    }

    /// Computes the signed planar area using the Shoelace formula.
    #[must_use]
    pub fn signed_area(ring: &[Point]) -> f64 {
        if ring.len() < 3 {
            return 0.0;
        }
        let mut area = 0.0;
        let n = ring.len();
        for i in 0..(n - 1) {
            area += ring[i].x * ring[i + 1].y - ring[i + 1].x * ring[i].y;
        }
        area * 0.5
    }

    /// Evaluates point-in-ring containment using Jordan ray-casting parity.
    #[must_use]
    pub fn point_in_ring(point: &Point, ring: &[Point]) -> bool {
        if ring.len() < 3 {
            return false;
        }
        let mut inside = false;
        let mut j = ring.len() - 1;
        for i in 0..ring.len() {
            let pi = &ring[i];
            let pj = &ring[j];
            if ((pi.y > point.y) != (pj.y > point.y))
                && (point.x < (pj.x - pi.x) * (point.y - pi.y) / (pj.y - pi.y) + pi.x)
            {
                inside = !inside;
            }
            j = i;
        }
        inside
    }
}

impl SpatialGeometry for Polygon {
    #[inline]
    fn bounding_rect(&self) -> Rect {
        self.rect
    }

    fn center(&self) -> Point {
        let mut sum_x = 0.0;
        let mut sum_y = 0.0;
        let count = self.exterior.len().saturating_sub(1).max(1);
        for p in self.exterior.iter().take(count) {
            sum_x += p.x;
            sum_y += p.y;
        }
        Point::new(sum_x / count as f64, sum_y / count as f64)
    }

    fn contains_point(&self, point: &Point) -> bool {
        if !self.rect.contains_point(point) {
            return false;
        }
        if !Self::point_in_ring(point, &self.exterior) {
            return false;
        }
        for hole in &self.holes {
            if Self::point_in_ring(point, hole) {
                return false;
            }
        }
        true
    }

    fn intersects_rect(&self, rect: &Rect) -> bool {
        if !self.rect.intersects_rect(rect) {
            return false;
        }
        for p in &rect.corners() {
            if self.contains_point(p) {
                return true;
            }
        }
        for p in &self.exterior {
            if rect.contains_point(p) {
                return true;
            }
        }
        let corners = rect.corners();
        let rect_segments = [
            (&corners[0], &corners[1]),
            (&corners[1], &corners[2]),
            (&corners[2], &corners[3]),
            (&corners[3], &corners[0]),
        ];
        for ring in std::iter::once(&self.exterior).chain(self.holes.iter()) {
            for w in ring.windows(2) {
                for (r1, r2) in rect_segments {
                    if Geodesic::segments_intersect(&w[0], &w[1], r1, r2) {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn crosses_segment(&self, p1: &Point, p2: &Point) -> bool {
        if self.contains_point(p1) || self.contains_point(p2) {
            return true;
        }
        std::iter::once(&self.exterior)
            .chain(self.holes.iter())
            .any(|ring| {
                ring.windows(2)
                    .any(|w| Geodesic::segments_intersect(&w[0], &w[1], p1, p2))
            })
    }

    #[inline]
    fn as_polygon(&self) -> Option<&Self> {
        Some(self)
    }

    fn distance_to_point(&self, point: &Point) -> f64 {
        if self.contains_point(point) {
            return 0.0;
        }
        let mut min_d = f64::MAX;
        for ring in std::iter::once(&self.exterior).chain(self.holes.iter()) {
            for w in ring.windows(2) {
                let d = Geodesic::distance_to_segment(point, &w[0], &w[1]);
                if d < min_d {
                    min_d = d;
                }
            }
        }
        min_d
    }

    fn to_geo_json(&self) -> String {
        let fmt_ring = |ring: &[Point]| -> String {
            let pts: Vec<String> = ring
                .iter()
                .map(|p| match p.z {
                    Some(z) => format!("[{},{},{}]", p.x, p.y, z),
                    None => format!("[{},{}]", p.x, p.y),
                })
                .collect();
            format!("[{}]", pts.join(","))
        };
        let mut rings = vec![fmt_ring(&self.exterior)];
        for h in &self.holes {
            rings.push(fmt_ring(h));
        }
        format!(
            "{{\"type\":\"Polygon\",\"coordinates\":[{}]}}",
            rings.join(",")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_polygon_with_hole() {
        let exterior = vec![
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(10.0, 10.0),
            Point::new(0.0, 10.0),
            Point::new(0.0, 0.0),
        ];
        let hole = vec![
            Point::new(2.0, 2.0),
            Point::new(8.0, 2.0),
            Point::new(8.0, 8.0),
            Point::new(2.0, 8.0),
            Point::new(2.0, 2.0),
        ];
        let poly = Polygon::new(exterior, vec![hole]).unwrap();
        assert!(poly.contains_point(&Point::new(1.0, 1.0)));
        assert!(!poly.contains_point(&Point::new(5.0, 5.0)));
        assert!(!Polygon::point_in_ring(&Point::new(0.0, 0.0), &[]));
    }
}
