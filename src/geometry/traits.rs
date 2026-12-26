// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Spatial geometry traits defining 2D and 3D geometric capabilities.

use super::{altitude::AltitudeInterval, geodesic::Geodesic, point::Point, rect::Rect};

/// Core contract implemented by all 2D and 3D spatial geometries.
pub trait SpatialGeometry: std::fmt::Debug + Send + Sync {
    /// Minimum 2D bounding rectangle enclosing the geometry.
    fn bounding_rect(&self) -> Rect;

    /// Centroid or center coordinate of the geometry.
    fn center(&self) -> Point;

    /// Evaluates whether a 2D/3D query point is enclosed within this geometry.
    fn contains_point(&self, point: &Point) -> bool;

    /// Evaluates whether this geometry intersects a bounding rectangle.
    fn intersects_rect(&self, rect: &Rect) -> bool;

    /// Computes shortest geodesic surface (or 3D) distance in meters to a query point.
    fn distance_to_point(&self, point: &Point) -> f64;

    /// Serializes the geometry to an RFC 7946 GeoJSON string.
    fn to_geo_json(&self) -> String;

    /// Evaluates whether the line segment `p1 -> p2` crosses or intersects this geometry.
    fn crosses_segment(&self, p1: &Point, p2: &Point) -> bool {
        if self.contains_point(p1) || self.contains_point(p2) {
            return true;
        }
        super::rect_clipper::RectClipper::clip_segment(*p1, *p2, &self.bounding_rect()).is_some()
    }

    /// Evaluates true geometric intersection against any other `SpatialGeometry`.
    fn intersects_geometry(&self, other: &dyn SpatialGeometry) -> bool
    where
        Self: Sized,
    {
        geometry_intersects(self, other)
    }

    /// Returns 2D/3D point reference if this is a `Point`.
    fn as_point(&self) -> Option<&Point> {
        None
    }

    /// Returns 2D bounding rectangle reference if this is a `Rect`.
    fn as_rect(&self) -> Option<&Rect> {
        None
    }

    /// Returns polyline reference if this is a `LineString`.
    fn as_line_string(&self) -> Option<&super::line_string::LineString> {
        None
    }

    /// Returns polygon reference if this is a `Polygon`.
    fn as_polygon(&self) -> Option<&super::polygon::Polygon> {
        None
    }

    /// Returns 3D box reference if this is a `Box3D`.
    fn as_box3d(&self) -> Option<&super::box3d::Box3D> {
        None
    }

    /// Returns 3D prism reference if this is a `Prism3D`.
    fn as_prism3d(&self) -> Option<&super::prism3d::Prism3D> {
        None
    }

    /// Returns 3D sphere reference if this is a `Sphere3D`.
    fn as_sphere3d(&self) -> Option<&super::sphere3d::Sphere3D> {
        None
    }

    /// Returns 3D cylinder reference if this is a `Cylinder3D`.
    fn as_cylinder3d(&self) -> Option<&super::cylinder3d::Cylinder3D> {
        None
    }

    /// Optional vertical altitude interval spanned by 3D volumetric geometries.
    fn altitude_interval(&self) -> Option<AltitudeInterval> {
        None
    }
}

/// Evaluates true 2D/3D geometric intersection between two dynamic `SpatialGeometry` trait objects.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn geometry_intersects(a: &dyn SpatialGeometry, b: &dyn SpatialGeometry) -> bool {
    if let Some(pt) = b.as_point() {
        return a.contains_point(pt);
    }
    if let Some(pt) = a.as_point() {
        return b.contains_point(pt);
    }

    if let Some(s1) = a.as_sphere3d() {
        if let Some(s2) = b.as_sphere3d() {
            return s1.center.distance_3d(&s2.center) <= s1.radius_meters + s2.radius_meters;
        }
        if let Some(bx) = b.as_box3d() {
            return bx.distance_to_point(&s1.center) <= s1.radius_meters;
        }
        if let Some(cyl) = b.as_cylinder3d() {
            return cyl.distance_to_point(&s1.center) <= s1.radius_meters;
        }
        if let Some(pr) = b.as_prism3d() {
            return pr.distance_to_point(&s1.center) <= s1.radius_meters;
        }
        if let Some(r) = b.as_rect() {
            return s1.intersects_rect(r);
        }
        let sz = s1.center.altitude_or_zero();
        if sz.abs() > s1.radius_meters {
            return false;
        }
        let r_eff = (s1.radius_meters * s1.radius_meters - sz * sz)
            .max(0.0)
            .sqrt();
        return b.distance_to_point(&s1.center) <= r_eff;
    }
    if b.as_sphere3d().is_some() {
        return geometry_intersects(b, a);
    }

    if let Some(c1) = a.as_cylinder3d() {
        if let Some(c2) = b.as_cylinder3d() {
            return c1.altitude.intersects(&c2.altitude)
                && Geodesic::haversine_distance(&c1.center, &c2.center)
                    <= c1.radius_meters + c2.radius_meters;
        }
        if let Some(bx) = b.as_box3d() {
            return c1.altitude.intersects(&bx.altitude())
                && bx.rect().distance_to_point(&c1.center) <= c1.radius_meters;
        }
        if let Some(pr) = b.as_prism3d() {
            return c1.altitude.intersects(&pr.altitude)
                && pr.base.distance_to_point(&c1.center) <= c1.radius_meters;
        }
        if let Some(r) = b.as_rect() {
            return c1.intersects_rect(r);
        }
        if !c1.altitude.contains(0.0) {
            return false;
        }
        return b.distance_to_point(&c1.center) <= c1.radius_meters;
    }
    if b.as_cylinder3d().is_some() {
        return geometry_intersects(b, a);
    }

    if let Some(bx1) = a.as_box3d() {
        if let Some(bx2) = b.as_box3d() {
            return bx1.intersects_box(bx2);
        }
        if let Some(pr) = b.as_prism3d() {
            return bx1.altitude().intersects(&pr.altitude) && pr.base.intersects_rect(&bx1.rect());
        }
        if let Some(r) = b.as_rect() {
            return bx1.intersects_rect(r);
        }
        if !bx1.altitude().contains(0.0) {
            return false;
        }
        return b.intersects_rect(&bx1.rect());
    }
    if b.as_box3d().is_some() {
        return geometry_intersects(b, a);
    }

    if let Some(pr1) = a.as_prism3d() {
        if let Some(pr2) = b.as_prism3d() {
            return pr1.altitude.intersects(&pr2.altitude)
                && geometry_intersects(&pr1.base, &pr2.base);
        }
        if let Some(r) = b.as_rect() {
            return pr1.intersects_rect(r);
        }
        if !pr1.altitude.contains(0.0) {
            return false;
        }
        return geometry_intersects(&pr1.base, b);
    }
    if b.as_prism3d().is_some() {
        return geometry_intersects(b, a);
    }

    if let Some(r) = b.as_rect() {
        return a.intersects_rect(r);
    }
    if let Some(r) = a.as_rect() {
        return b.intersects_rect(r);
    }

    if !a.bounding_rect().intersects_rect(&b.bounding_rect()) {
        return false;
    }

    if let Some(l1) = a.as_line_string() {
        return l1.coordinates.iter().any(|p| b.contains_point(p))
            || l1
                .coordinates
                .windows(2)
                .any(|w| b.crosses_segment(&w[0], &w[1]));
    }
    if let Some(l2) = b.as_line_string() {
        return l2.coordinates.iter().any(|p| a.contains_point(p))
            || l2
                .coordinates
                .windows(2)
                .any(|w| a.crosses_segment(&w[0], &w[1]));
    }

    if let Some(p1) = a.as_polygon() {
        if p1.exterior.iter().any(|p| b.contains_point(p)) {
            return true;
        }
        if let Some(p2) = b.as_polygon() {
            if p2.exterior.iter().any(|p| p1.contains_point(p)) {
                return true;
            }
        } else if p1.contains_point(&b.bounding_rect().center()) {
            return true;
        }
        if p1
            .exterior
            .windows(2)
            .any(|w| b.crosses_segment(&w[0], &w[1]))
        {
            return true;
        }
        return p1
            .holes
            .iter()
            .any(|h| h.windows(2).any(|w| b.crosses_segment(&w[0], &w[1])));
    }
    if b.as_polygon().is_some() {
        return geometry_intersects(b, a);
    }

    a.intersects_rect(&b.bounding_rect()) && b.intersects_rect(&a.bounding_rect())
}
