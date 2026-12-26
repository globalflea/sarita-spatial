// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Bridge between `Sarita Spatial` geographic types and `sarita_core::geometry` 2D vector types.

use super::{line_string::LineString, point::Point, polygon::Polygon, rect::Rect};
use crate::error::Result;
pub use sarita_core::geometry::{
    Arc2D, Circle2D, Line2D, Point2D, Polygon2D, Polyline2D, Rect2D, Size2D, Transform2D, Vector2D,
};

impl Point {
    /// Converts this geodetic `Point` into a planar Cartesian `Point2D`.
    #[inline]
    #[must_use]
    pub const fn point2d(&self) -> Point2D {
        Point2D::new(self.x, self.y)
    }

    /// Alias for [`Self::point2d`].
    #[inline]
    #[must_use]
    pub const fn as_point2d(&self) -> Point2D {
        self.point2d()
    }

    /// Constructs a geodetic `Point` from a planar `Point2D` and optional elevation `z`.
    #[inline]
    #[must_use]
    pub const fn from_point2d(point2d: Point2D, z: Option<f64>) -> Self {
        Self {
            x: point2d.x,
            y: point2d.y,
            z,
        }
    }
}

impl From<Point2D> for Point {
    #[inline]
    fn from(p: Point2D) -> Self {
        Self::new(p.x, p.y)
    }
}

impl From<Point> for Point2D {
    #[inline]
    fn from(p: Point) -> Self {
        p.point2d()
    }
}

impl Rect {
    /// Converts this geographic bounding box `Rect` into a planar `Rect2D`.
    #[inline]
    #[must_use]
    pub fn rect2d(&self) -> Rect2D {
        Rect2D::from_points(self.min.point2d(), self.max.point2d())
    }

    /// Alias for [`Self::rect2d`].
    #[inline]
    #[must_use]
    pub fn as_rect2d(&self) -> Rect2D {
        self.rect2d()
    }

    /// Constructs a geographic `Rect` from a planar `Rect2D` and optional elevation bounds.
    #[inline]
    #[must_use]
    pub fn from_rect2d(rect2d: Rect2D, z_min: Option<f64>, z_max: Option<f64>) -> Self {
        Self::new(
            Point {
                x: rect2d.min_x(),
                y: rect2d.min_y(),
                z: z_min,
            },
            Point {
                x: rect2d.max_x(),
                y: rect2d.max_y(),
                z: z_max,
            },
        )
    }
}

impl From<Rect2D> for Rect {
    #[inline]
    fn from(r: Rect2D) -> Self {
        Self::from_rect2d(r, None, None)
    }
}

impl From<Rect> for Rect2D {
    #[inline]
    fn from(r: Rect) -> Self {
        r.rect2d()
    }
}

impl Polygon {
    /// Converts this polygon's exterior boundary ring into a planar `Polygon2D`.
    #[must_use]
    pub fn polygon2d(&self) -> Option<Polygon2D> {
        let count = if self.exterior.len() > 1 && self.exterior.first() == self.exterior.last() {
            self.exterior.len() - 1
        } else {
            self.exterior.len()
        };
        let verts: Vec<Point2D> = self
            .exterior
            .iter()
            .take(count)
            .map(Point::point2d)
            .collect();
        Polygon2D::new(verts)
    }

    /// Alias for [`Self::polygon2d`].
    #[must_use]
    pub fn as_polygon2d(&self) -> Option<Polygon2D> {
        self.polygon2d()
    }

    /// Constructs a spatial `Polygon` from a planar `Polygon2D` and optional interior hole rings.
    ///
    /// # Errors
    /// Returns error if `poly2d` has fewer than 3 vertices or non-finite coordinates.
    pub fn from_polygon2d(poly2d: &Polygon2D, holes: Vec<Vec<Point>>) -> Result<Self> {
        let exterior: Vec<Point> = poly2d.vertices.iter().copied().map(Point::from).collect();
        Self::new(exterior, holes)
    }
}

impl LineString {
    /// Converts this `LineString` into a planar `Polyline2D`.
    #[must_use]
    pub fn polyline2d(&self) -> Polyline2D {
        Polyline2D::new(self.coordinates.iter().map(Point::point2d).collect())
    }

    /// Alias for [`Self::polyline2d`].
    #[must_use]
    pub fn as_polyline2d(&self) -> Polyline2D {
        self.polyline2d()
    }

    /// Constructs a spatial `LineString` from a planar `Polyline2D`.
    ///
    /// # Errors
    /// Returns error if `polyline` has fewer than 2 vertices.
    pub fn from_polyline2d(polyline: &Polyline2D) -> Result<Self> {
        let coords: Vec<Point> = polyline.points.iter().copied().map(Point::from).collect();
        Self::new(coords)
    }
}
