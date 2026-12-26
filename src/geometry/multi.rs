// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! RFC 7946 Multi-Geometries (`MultiPoint`, `MultiLineString`, `MultiPolygon`, `GeometryCollection`).

use super::{
    line_string::LineString, point::Point, polygon::Polygon, rect::Rect, traits::SpatialGeometry,
};
use crate::error::{Result, SpatialError};
use crate::index::GeometryKind;
use serde::{Deserialize, Serialize};

/// Collection of geographic points conforming to RFC 7946 `MultiPoint`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MultiPoint {
    /// Member points.
    pub points: Vec<Point>,
    /// Enclosing bounding box.
    pub rect: Rect,
}

impl MultiPoint {
    /// Constructs a `MultiPoint` from a vector of points.
    ///
    /// # Errors
    /// Returns `SpatialError::GeometryEmpty` if `points` is empty.
    pub fn new(points: Vec<Point>) -> Result<Self> {
        if points.is_empty() {
            return Err(SpatialError::GeometryEmpty);
        }
        let mut r = Rect::from_point(&points[0]);
        for p in &points[1..] {
            r = r.union_point(p);
        }
        Ok(Self { points, rect: r })
    }
}

impl SpatialGeometry for MultiPoint {
    #[inline]
    fn bounding_rect(&self) -> Rect {
        self.rect
    }

    #[inline]
    fn center(&self) -> Point {
        self.rect.center()
    }

    fn contains_point(&self, point: &Point) -> bool {
        self.points.iter().any(|p| p.contains_point(point))
    }

    fn intersects_rect(&self, rect: &Rect) -> bool {
        self.rect.intersects_rect(rect) && self.points.iter().any(|p| rect.contains_point(p))
    }

    fn crosses_segment(&self, p1: &Point, p2: &Point) -> bool {
        self.points.iter().any(|p| p.crosses_segment(p1, p2))
    }

    fn distance_to_point(&self, point: &Point) -> f64 {
        self.points
            .iter()
            .map(|p| p.distance_to_point(point))
            .fold(f64::INFINITY, f64::min)
    }

    fn to_geo_json(&self) -> String {
        let coords: Vec<String> = self
            .points
            .iter()
            .map(|p| match p.z {
                Some(z) => format!("[{},{},{}]", p.x, p.y, z),
                None => format!("[{},{}]", p.x, p.y),
            })
            .collect();
        format!(
            "{{\"type\":\"MultiPoint\",\"coordinates\":[{}]}}",
            coords.join(",")
        )
    }
}

/// Collection of `LineString` instances conforming to RFC 7946 `MultiLineString`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MultiLineString {
    /// Member line strings.
    pub lines: Vec<LineString>,
    /// Enclosing bounding box.
    pub rect: Rect,
}

impl MultiLineString {
    /// Constructs a `MultiLineString` from a vector of line strings.
    ///
    /// # Errors
    /// Returns `SpatialError::GeometryEmpty` if `lines` is empty.
    pub fn new(lines: Vec<LineString>) -> Result<Self> {
        if lines.is_empty() {
            return Err(SpatialError::GeometryEmpty);
        }
        let mut r = lines[0].rect;
        for l in &lines[1..] {
            r = r.union_rect(&l.rect);
        }
        Ok(Self { lines, rect: r })
    }
}

impl SpatialGeometry for MultiLineString {
    #[inline]
    fn bounding_rect(&self) -> Rect {
        self.rect
    }

    #[inline]
    fn center(&self) -> Point {
        self.rect.center()
    }

    fn contains_point(&self, point: &Point) -> bool {
        self.lines.iter().any(|l| l.contains_point(point))
    }

    fn intersects_rect(&self, rect: &Rect) -> bool {
        self.rect.intersects_rect(rect) && self.lines.iter().any(|l| l.intersects_rect(rect))
    }

    fn crosses_segment(&self, p1: &Point, p2: &Point) -> bool {
        self.lines.iter().any(|l| l.crosses_segment(p1, p2))
    }

    fn distance_to_point(&self, point: &Point) -> f64 {
        self.lines
            .iter()
            .map(|l| l.distance_to_point(point))
            .fold(f64::INFINITY, f64::min)
    }

    fn to_geo_json(&self) -> String {
        let lines_str: Vec<String> = self
            .lines
            .iter()
            .map(|l| {
                let pts: Vec<String> = l
                    .coordinates
                    .iter()
                    .map(|p| match p.z {
                        Some(z) => format!("[{},{},{}]", p.x, p.y, z),
                        None => format!("[{},{}]", p.x, p.y),
                    })
                    .collect();
                format!("[{}]", pts.join(","))
            })
            .collect();
        format!(
            "{{\"type\":\"MultiLineString\",\"coordinates\":[{}]}}",
            lines_str.join(",")
        )
    }
}

/// Collection of `Polygon` instances conforming to RFC 7946 `MultiPolygon`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MultiPolygon {
    /// Member polygons.
    pub polygons: Vec<Polygon>,
    /// Enclosing bounding box.
    pub rect: Rect,
}

impl MultiPolygon {
    /// Constructs a `MultiPolygon` from a vector of polygons.
    ///
    /// # Errors
    /// Returns `SpatialError::GeometryEmpty` if `polygons` is empty.
    pub fn new(polygons: Vec<Polygon>) -> Result<Self> {
        if polygons.is_empty() {
            return Err(SpatialError::GeometryEmpty);
        }
        let mut r = polygons[0].rect;
        for p in &polygons[1..] {
            r = r.union_rect(&p.rect);
        }
        Ok(Self { polygons, rect: r })
    }
}

impl SpatialGeometry for MultiPolygon {
    #[inline]
    fn bounding_rect(&self) -> Rect {
        self.rect
    }

    #[inline]
    fn center(&self) -> Point {
        self.rect.center()
    }

    fn contains_point(&self, point: &Point) -> bool {
        self.polygons.iter().any(|p| p.contains_point(point))
    }

    fn intersects_rect(&self, rect: &Rect) -> bool {
        self.rect.intersects_rect(rect) && self.polygons.iter().any(|p| p.intersects_rect(rect))
    }

    fn crosses_segment(&self, p1: &Point, p2: &Point) -> bool {
        self.polygons.iter().any(|p| p.crosses_segment(p1, p2))
    }

    fn distance_to_point(&self, point: &Point) -> f64 {
        self.polygons
            .iter()
            .map(|p| p.distance_to_point(point))
            .fold(f64::INFINITY, f64::min)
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
        let polys: Vec<String> = self
            .polygons
            .iter()
            .map(|poly| {
                let mut rings = vec![fmt_ring(&poly.exterior)];
                for h in &poly.holes {
                    rings.push(fmt_ring(h));
                }
                format!("[{}]", rings.join(","))
            })
            .collect();
        format!(
            "{{\"type\":\"MultiPolygon\",\"coordinates\":[{}]}}",
            polys.join(",")
        )
    }
}

/// Heterogeneous collection of geometries conforming to RFC 7946 `GeometryCollection`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeometryCollection {
    /// Member geometries.
    pub geometries: Vec<GeometryKind>,
    /// Enclosing bounding box (`Rect::empty()` if empty).
    pub rect: Rect,
}

impl GeometryCollection {
    /// Constructs a `GeometryCollection`.
    #[must_use]
    pub fn new(geometries: Vec<GeometryKind>) -> Self {
        let rect = if let Some(first) = geometries.first() {
            let mut r = first.bounding_rect();
            for g in &geometries[1..] {
                r = r.union_rect(&g.bounding_rect());
            }
            r
        } else {
            Rect::empty()
        };
        Self { geometries, rect }
    }
}

impl SpatialGeometry for GeometryCollection {
    #[inline]
    fn bounding_rect(&self) -> Rect {
        self.rect
    }

    #[inline]
    fn center(&self) -> Point {
        self.rect.center()
    }

    fn contains_point(&self, point: &Point) -> bool {
        self.geometries.iter().any(|g| g.contains_point(point))
    }

    fn intersects_rect(&self, rect: &Rect) -> bool {
        !self.geometries.is_empty()
            && self.rect.intersects_rect(rect)
            && self.geometries.iter().any(|g| g.intersects_rect(rect))
    }

    fn crosses_segment(&self, p1: &Point, p2: &Point) -> bool {
        self.geometries.iter().any(|g| g.crosses_segment(p1, p2))
    }

    fn distance_to_point(&self, point: &Point) -> f64 {
        self.geometries
            .iter()
            .map(|g| g.distance_to_point(point))
            .fold(f64::INFINITY, f64::min)
    }

    fn to_geo_json(&self) -> String {
        let items: Vec<String> = self
            .geometries
            .iter()
            .map(SpatialGeometry::to_geo_json)
            .collect();
        format!(
            "{{\"type\":\"GeometryCollection\",\"geometries\":[{}]}}",
            items.join(",")
        )
    }
}
