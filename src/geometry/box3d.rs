// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! 3D Axis-Aligned Minimum Bounding Box (AABB) in Cartesian/geographic coordinates.

use super::{
    altitude::AltitudeInterval, geodesic::Geodesic, geodesic3d::Geodesic3D, point::Point,
    rect::Rect, traits::SpatialGeometry,
};
use serde::{Deserialize, Serialize};

/// 3D Axis-Aligned Volumetric Bounding Box (AABB) in WGS84 and meters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Box3D {
    /// Lower-left-bottom boundary point.
    pub min: Point,
    /// Upper-right-top boundary point.
    pub max: Point,
}

impl Box3D {
    /// Constructs a 3D bounding box from two 3D corner points, automatically ordering bounds.
    #[must_use]
    pub fn new(p1: Point, p2: Point) -> Self {
        let z1 = p1.altitude_or_zero();
        let z2 = p2.altitude_or_zero();
        Self {
            min: Point::new_3d(p1.x.min(p2.x), p1.y.min(p2.y), z1.min(z2)),
            max: Point::new_3d(p1.x.max(p2.x), p1.y.max(p2.y), z1.max(z2)),
        }
    }

    /// Constructs a 3D bounding box from explicit scalar coordinates.
    #[must_use]
    pub fn from_coords(
        min_x: f64,
        min_y: f64,
        min_z: f64,
        max_x: f64,
        max_y: f64,
        max_z: f64,
    ) -> Self {
        Self::new(
            Point::new_3d(min_x, min_y, min_z),
            Point::new_3d(max_x, max_y, max_z),
        )
    }

    /// Constructs a degenerate zero-volume 3D bounding box anchored at a single point.
    #[must_use]
    pub fn from_point(point: &Point) -> Self {
        let z = point.altitude_or_zero();
        Self::from_coords(point.x, point.y, z, point.x, point.y, z)
    }

    /// Constructs a 3D bounding box from a 2D bounding rectangle and a vertical altitude interval.
    #[must_use]
    pub fn from_rect_altitude(rect: &Rect, altitude: &AltitudeInterval) -> Self {
        Self {
            min: Point::new_3d(rect.min.x, rect.min.y, altitude.min),
            max: Point::new_3d(rect.max.x, rect.max.y, altitude.max),
        }
    }

    /// Minimum longitude boundary.
    #[inline]
    #[must_use]
    pub fn min_x(&self) -> f64 {
        self.min.x
    }

    /// Minimum latitude boundary.
    #[inline]
    #[must_use]
    pub fn min_y(&self) -> f64 {
        self.min.y
    }

    /// Minimum altitude in meters.
    #[inline]
    #[must_use]
    pub fn min_z(&self) -> f64 {
        self.min.altitude_or_zero()
    }

    /// Maximum longitude boundary.
    #[inline]
    #[must_use]
    pub fn max_x(&self) -> f64 {
        self.max.x
    }

    /// Maximum latitude boundary.
    #[inline]
    #[must_use]
    pub fn max_y(&self) -> f64 {
        self.max.y
    }

    /// Maximum altitude in meters.
    #[inline]
    #[must_use]
    pub fn max_z(&self) -> f64 {
        self.max.altitude_or_zero()
    }

    /// Longitudinal angular width in degrees.
    #[inline]
    #[must_use]
    pub fn width(&self) -> f64 {
        self.max_x() - self.min_x()
    }

    /// Latitudinal angular height in degrees.
    #[inline]
    #[must_use]
    pub fn height(&self) -> f64 {
        self.max_y() - self.min_y()
    }

    /// Vertical depth in meters.
    #[inline]
    #[must_use]
    pub fn depth(&self) -> f64 {
        self.max_z() - self.min_z()
    }

    /// Volumetric measure (`width * height * depth`).
    #[inline]
    #[must_use]
    pub fn volume(&self) -> f64 {
        self.width() * self.height() * self.depth()
    }

    /// Total surface area (`2 * (WH + HD + WD)`).
    #[inline]
    #[must_use]
    pub fn surface_area(&self) -> f64 {
        let (w, h, d) = (self.width(), self.height(), self.depth());
        2.0 * (w * h + h * d + w * d)
    }

    /// 2D planar footprint bounding box.
    #[inline]
    #[must_use]
    pub fn rect(&self) -> Rect {
        Rect::from_bounds(self.min_x(), self.min_y(), self.max_x(), self.max_y())
    }

    /// Vertical altitude interval.
    #[inline]
    #[must_use]
    pub fn altitude(&self) -> AltitudeInterval {
        AltitudeInterval::new(self.min_z(), self.max_z())
    }

    /// Evaluates whether another 3D bounding box lies wholly inside `self`.
    #[inline]
    #[must_use]
    pub fn contains_box(&self, other: &Self) -> bool {
        other.min_x() >= self.min_x()
            && other.max_x() <= self.max_x()
            && other.min_y() >= self.min_y()
            && other.max_y() <= self.max_y()
            && other.min_z() >= self.min_z()
            && other.max_z() <= self.max_z()
    }

    /// Evaluates 3D volumetric overlap with another 3D bounding box.
    #[inline]
    #[must_use]
    pub fn intersects_box(&self, other: &Self) -> bool {
        !(other.max_x() < self.min_x()
            || other.min_x() > self.max_x()
            || other.max_y() < self.min_y()
            || other.min_y() > self.max_y()
            || other.max_z() < self.min_z()
            || other.min_z() > self.max_z())
    }

    /// Computes the minimal 3D bounding box enclosing both `self` and `point`.
    #[must_use]
    pub fn union_point(&self, point: &Point) -> Self {
        let z = point.altitude_or_zero();
        Self::from_coords(
            self.min_x().min(point.x),
            self.min_y().min(point.y),
            self.min_z().min(z),
            self.max_x().max(point.x),
            self.max_y().max(point.y),
            self.max_z().max(z),
        )
    }

    /// Computes the minimal bounding box enclosing both this and `other`.
    #[must_use]
    pub fn union(&self, other: &Self) -> Self {
        Self::from_coords(
            self.min_x().min(other.min_x()),
            self.min_y().min(other.min_y()),
            self.min_z().min(other.min_z()),
            self.max_x().max(other.max_x()),
            self.max_y().max(other.max_y()),
            self.max_z().max(other.max_z()),
        )
    }

    /// Computes the overlapping intersection 3D box between two 3D boxes, if any exists.
    #[must_use]
    pub fn intersection(&self, other: &Self) -> Option<Self> {
        if !self.intersects_box(other) {
            return None;
        }
        Some(Self::from_coords(
            self.min_x().max(other.min_x()),
            self.min_y().max(other.min_y()),
            self.min_z().max(other.min_z()),
            self.max_x().min(other.max_x()),
            self.max_y().min(other.max_y()),
            self.max_z().min(other.max_z()),
        ))
    }

    /// Returns the 8 corner vertices of the 3D bounding box.
    #[must_use]
    pub fn corners(&self) -> [Point; 8] {
        let (x0, y0, z0) = (self.min_x(), self.min_y(), self.min_z());
        let (x1, y1, z1) = (self.max_x(), self.max_y(), self.max_z());
        [
            Point::new_3d(x0, y0, z0),
            Point::new_3d(x1, y0, z0),
            Point::new_3d(x1, y1, z0),
            Point::new_3d(x0, y1, z0),
            Point::new_3d(x0, y0, z1),
            Point::new_3d(x1, y0, z1),
            Point::new_3d(x1, y1, z1),
            Point::new_3d(x0, y1, z1),
        ]
    }
}

impl SpatialGeometry for Box3D {
    #[inline]
    fn bounding_rect(&self) -> Rect {
        Rect::new(self.min, self.max)
    }

    #[inline]
    fn center(&self) -> Point {
        Point::new_3d(
            (self.min_x() + self.max_x()) * 0.5,
            (self.min_y() + self.max_y()) * 0.5,
            (self.min_z() + self.max_z()) * 0.5,
        )
    }

    fn contains_point(&self, point: &Point) -> bool {
        let alt = point.altitude_or_zero();
        point.x >= self.min_x()
            && point.x <= self.max_x()
            && point.y >= self.min_y()
            && point.y <= self.max_y()
            && alt >= self.min_z()
            && alt <= self.max_z()
    }

    #[inline]
    fn intersects_rect(&self, rect: &Rect) -> bool {
        self.altitude().intersects(&rect.altitude_interval()) && self.rect().intersects_rect(rect)
    }

    #[inline]
    fn crosses_segment(&self, p1: &Point, p2: &Point) -> bool {
        Geodesic3D::segment_intersects_box3d(p1, p2, self)
    }

    #[inline]
    fn as_box3d(&self) -> Option<&Box3D> {
        Some(self)
    }

    #[inline]
    fn altitude_interval(&self) -> Option<AltitudeInterval> {
        Some(self.altitude())
    }

    fn distance_to_point(&self, point: &Point) -> f64 {
        if self.contains_point(point) {
            return 0.0;
        }
        let clamped_x = self.min_x().max(point.x.min(self.max_x()));
        let clamped_y = self.min_y().max(point.y.min(self.max_y()));
        let pz = point.altitude_or_zero();
        let clamped_z = self.min_z().max(pz.min(self.max_z()));

        let horizontal = Geodesic::haversine_distance(point, &Point::new(clamped_x, clamped_y));
        let dz = pz - clamped_z;
        (horizontal * horizontal + dz * dz).sqrt()
    }

    fn to_geo_json(&self) -> String {
        let (x0, y0, z0, x1, y1, z1) = (
            self.min_x(),
            self.min_y(),
            self.min_z(),
            self.max_x(),
            self.max_y(),
            self.max_z(),
        );
        format!(
            "{{\"type\":\"Feature\",\"geometry\":{{\"type\":\"Polygon\",\"coordinates\":[[[{x0},{y0},{z0}],[{x1},{y0},{z0}],[{x1},{y1},{z0}],[{x0},{y1},{z0}],[{x0},{y0},{z0}]]]}},\"properties\":{{\"min_altitude\":{z0},\"max_altitude\":{z1},\"shape\":\"Box3D\"}}}}"
        )
    }
}
