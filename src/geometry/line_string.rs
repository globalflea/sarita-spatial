// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Polyline representation conforming to RFC 7946 LineString.

use super::{geodesic::Geodesic, point::Point, rect::Rect, traits::SpatialGeometry};
use crate::error::{Result, SpatialError};
use serde::{Deserialize, Serialize};

/// Connected sequence of two or more coordinates forming a continuous polyline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LineString {
    /// Ordered polyline vertices.
    pub coordinates: Vec<Point>,
    /// Precomputed minimum bounding rectangle.
    pub rect: Rect,
}

impl LineString {
    /// Constructs a `LineString` from a sequence of points (requiring at least 2 finite coordinates).
    ///
    /// # Errors
    /// Returns `SpatialError::InvalidGeometry` if fewer than 2 coordinates or non-finite values are provided.
    pub fn new(coordinates: Vec<Point>) -> Result<Self> {
        if coordinates.len() < 2 {
            return Err(SpatialError::InvalidGeometry(
                "LineString must contain at least 2 coordinates".to_string(),
            ));
        }
        if coordinates
            .iter()
            .any(|p| !p.x.is_finite() || !p.y.is_finite() || p.z.is_some_and(|z| !z.is_finite()))
        {
            return Err(SpatialError::InvalidGeometry(
                "LineString contains non-finite coordinates".to_string(),
            ));
        }

        let mut min_x = coordinates[0].x;
        let mut min_y = coordinates[0].y;
        let mut max_x = coordinates[0].x;
        let mut max_y = coordinates[0].y;

        for p in &coordinates[1..] {
            min_x = min_x.min(p.x);
            min_y = min_y.min(p.y);
            max_x = max_x.max(p.x);
            max_y = max_y.max(p.y);
        }

        let rect = Rect::from_bounds(min_x, min_y, max_x, max_y);
        Ok(Self { coordinates, rect })
    }

    /// Slice of polyline vertices.
    #[inline]
    #[must_use]
    pub fn points(&self) -> &[Point] {
        &self.coordinates
    }

    /// Number of vertices in the line string.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.coordinates.len()
    }

    /// Whether the line string has no vertices.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.coordinates.is_empty()
    }

    /// Accumulates great-circle surface length in meters across all consecutive segments.
    #[must_use]
    pub fn length_meters(&self) -> f64 {
        let mut total = 0.0;
        for i in 0..(self.coordinates.len() - 1) {
            total += Geodesic::haversine_distance(&self.coordinates[i], &self.coordinates[i + 1]);
        }
        total
    }
}

impl SpatialGeometry for LineString {
    #[inline]
    fn bounding_rect(&self) -> Rect {
        self.rect
    }

    #[inline]
    fn center(&self) -> Point {
        self.rect.center()
    }

    #[inline]
    fn contains_point(&self, point: &Point) -> bool {
        self.rect.contains_point(point) && self.distance_to_point(point) < 1.0
    }

    fn intersects_rect(&self, rect: &Rect) -> bool {
        if !self.rect.intersects_rect(rect) {
            return false;
        }
        for p in &self.coordinates {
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
        for i in 0..(self.coordinates.len() - 1) {
            let p1 = &self.coordinates[i];
            let p2 = &self.coordinates[i + 1];
            for (r1, r2) in rect_segments {
                if Geodesic::segments_intersect(p1, p2, r1, r2) {
                    return true;
                }
            }
        }
        false
    }

    fn crosses_segment(&self, p1: &Point, p2: &Point) -> bool {
        self.coordinates
            .windows(2)
            .any(|w| Geodesic::segments_intersect(&w[0], &w[1], p1, p2))
    }

    #[inline]
    fn as_line_string(&self) -> Option<&Self> {
        Some(self)
    }

    fn distance_to_point(&self, point: &Point) -> f64 {
        let mut min_d = f64::MAX;
        for i in 0..(self.coordinates.len() - 1) {
            let d = Geodesic::distance_to_segment(
                point,
                &self.coordinates[i],
                &self.coordinates[i + 1],
            );
            if d < min_d {
                min_d = d;
            }
        }
        min_d
    }

    fn to_geo_json(&self) -> String {
        let coords: Vec<String> = self
            .coordinates
            .iter()
            .map(|p| match p.z {
                Some(z) => format!("[{},{},{}]", p.x, p.y, z),
                None => format!("[{},{}]", p.x, p.y),
            })
            .collect();
        format!(
            "{{\"type\":\"LineString\",\"coordinates\":[{}]}}",
            coords.join(",")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_linestring_length_and_intersections() {
        let pts = vec![
            Point::new(0.0, 0.0),
            Point::new(0.0, 1.0),
            Point::new(1.0, 1.0),
        ];
        let ls = LineString::new(pts).unwrap();
        assert!(ls.length_meters() > 200_000.0);
        let query_box = Rect::from_bounds(0.5, 0.5, 2.0, 2.0);
        assert!(ls.intersects_rect(&query_box));
        assert!(LineString::new(vec![Point::new(f64::NAN, 0.0), Point::new(1.0, 1.0)]).is_err());
    }
}
