// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Atomic spatial entity binding an ID, geometry, secondary fields, and TTL expiration.

use serde::{Deserialize, Serialize};
use std::time::SystemTime;

use super::field_map::FieldMap;
use super::indexable::{SpatialIndexable2D, SpatialIndexable3D};
use crate::geometry::{
    AltitudeInterval, Box3D, Circle, Cylinder3D, Feature, FeatureCollection, GeometryCollection,
    LineString, MultiLineString, MultiPoint, MultiPolygon, Point, Polygon, Prism3D, Rect,
    SpatialGeometry, SpatialPredicateEvaluator, Sphere3D,
};

/// Enumeration of all supported 2D and 3D spatial geometry primitives.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum GeometryKind {
    /// 2D/3D WGS84 point.
    Point(Point),
    /// 2D bounding rectangle.
    Rect(Rect),
    /// 2D polyline series.
    LineString(LineString),
    /// 2D polygon with optional interior linear holes.
    Polygon(Polygon),
    /// 2D geodesic circle.
    Circle(Circle),
    /// Multi-point collection.
    MultiPoint(MultiPoint),
    /// Multi-line string collection.
    MultiLineString(MultiLineString),
    /// Multi-polygon collection.
    MultiPolygon(MultiPolygon),
    /// Heterogeneous geometry collection.
    GeometryCollection(GeometryCollection),
    /// GeoJSON Feature.
    Feature(Box<Feature>),
    /// GeoJSON FeatureCollection.
    FeatureCollection(FeatureCollection),
    /// 3D spherical volume.
    Sphere3D(Sphere3D),
    /// 3D vertical cylinder.
    Cylinder3D(Cylinder3D),
    /// 3D axis-aligned bounding box.
    Box3D(Box3D),
    /// 3D extruded prism polygon.
    Prism3D(Prism3D),
}

macro_rules! delegate_geom {
    ($self:expr, $method:ident $(, $arg:expr)*) => {
        match $self {
            Self::Point(g) => SpatialGeometry::$method(g, $($arg),*),
            Self::Rect(g) => SpatialGeometry::$method(g, $($arg),*),
            Self::LineString(g) => SpatialGeometry::$method(g, $($arg),*),
            Self::Polygon(g) => SpatialGeometry::$method(g, $($arg),*),
            Self::Circle(g) => SpatialGeometry::$method(g, $($arg),*),
            Self::MultiPoint(g) => SpatialGeometry::$method(g, $($arg),*),
            Self::MultiLineString(g) => SpatialGeometry::$method(g, $($arg),*),
            Self::MultiPolygon(g) => SpatialGeometry::$method(g, $($arg),*),
            Self::GeometryCollection(g) => SpatialGeometry::$method(g, $($arg),*),
            Self::Feature(g) => SpatialGeometry::$method(&**g, $($arg),*),
            Self::FeatureCollection(g) => SpatialGeometry::$method(g, $($arg),*),
            Self::Sphere3D(g) => SpatialGeometry::$method(g, $($arg),*),
            Self::Cylinder3D(g) => SpatialGeometry::$method(g, $($arg),*),
            Self::Box3D(g) => SpatialGeometry::$method(g, $($arg),*),
            Self::Prism3D(g) => SpatialGeometry::$method(g, $($arg),*),
        }
    };
}

impl SpatialGeometry for GeometryKind {
    fn bounding_rect(&self) -> Rect {
        delegate_geom!(self, bounding_rect)
    }
    fn center(&self) -> Point {
        delegate_geom!(self, center)
    }
    fn contains_point(&self, point: &Point) -> bool {
        delegate_geom!(self, contains_point, point)
    }
    fn intersects_rect(&self, rect: &Rect) -> bool {
        delegate_geom!(self, intersects_rect, rect)
    }
    fn crosses_segment(&self, p1: &Point, p2: &Point) -> bool {
        delegate_geom!(self, crosses_segment, p1, p2)
    }
    fn intersects_geometry(&self, other: &dyn SpatialGeometry) -> bool {
        delegate_geom!(self, intersects_geometry, other)
    }
    fn distance_to_point(&self, point: &Point) -> f64 {
        delegate_geom!(self, distance_to_point, point)
    }
    fn to_geo_json(&self) -> String {
        delegate_geom!(self, to_geo_json)
    }
    fn as_point(&self) -> Option<&Point> {
        delegate_geom!(self, as_point)
    }
    fn as_rect(&self) -> Option<&Rect> {
        delegate_geom!(self, as_rect)
    }
    fn as_line_string(&self) -> Option<&LineString> {
        delegate_geom!(self, as_line_string)
    }
    fn as_polygon(&self) -> Option<&Polygon> {
        delegate_geom!(self, as_polygon)
    }
    fn as_box3d(&self) -> Option<&Box3D> {
        delegate_geom!(self, as_box3d)
    }
    fn as_prism3d(&self) -> Option<&Prism3D> {
        delegate_geom!(self, as_prism3d)
    }
    fn as_sphere3d(&self) -> Option<&Sphere3D> {
        delegate_geom!(self, as_sphere3d)
    }
    fn as_cylinder3d(&self) -> Option<&Cylinder3D> {
        delegate_geom!(self, as_cylinder3d)
    }
    fn altitude_interval(&self) -> Option<AltitudeInterval> {
        delegate_geom!(self, altitude_interval)
    }
}

impl GeometryKind {
    /// Returns the inner `Point` reference if this is a point.
    pub const fn as_point(&self) -> Option<&Point> {
        match self {
            Self::Point(p) => Some(p),
            _ => None,
        }
    }
    /// Returns the inner `Box3D` reference if this is a 3D box.
    pub const fn as_box3d(&self) -> Option<&Box3D> {
        match self {
            Self::Box3D(b) => Some(b),
            _ => None,
        }
    }
    /// Returns the inner `Prism3D` reference if this is a 3D prism.
    pub const fn as_prism3d(&self) -> Option<&Prism3D> {
        match self {
            Self::Prism3D(pr) => Some(pr),
            _ => None,
        }
    }
    /// Returns the inner `Sphere3D` reference if this is a 3D sphere.
    pub const fn as_sphere3d(&self) -> Option<&Sphere3D> {
        match self {
            Self::Sphere3D(s) => Some(s),
            _ => None,
        }
    }
    /// Returns the inner `Cylinder3D` reference if this is a 3D cylinder.
    pub const fn as_cylinder3d(&self) -> Option<&Cylinder3D> {
        match self {
            Self::Cylinder3D(c) => Some(c),
            _ => None,
        }
    }
    /// Returns `true` if this geometry represents a 3D primitive or point with altitude.
    pub fn is_3d(&self) -> bool {
        matches!(
            self,
            Self::Box3D(_) | Self::Prism3D(_) | Self::Sphere3D(_) | Self::Cylinder3D(_)
        ) || matches!(self, Self::Point(p) if p.z.is_some())
    }
}

/// The atomic spatial entity indexed within collections.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpatialObject {
    /// Unique primary identifier of the object.
    pub id: String,
    /// The underlying geometric primitive.
    pub geometry: GeometryKind,
    /// Secondary key-value metadata attributes.
    pub fields: FieldMap,
    /// Optional expiration timestamp for TTL auto-eviction.
    pub expires_at: Option<SystemTime>,
}

impl SpatialObject {
    /// Creates a new `SpatialObject`.
    pub fn new(id: impl Into<String>, geometry: GeometryKind) -> Self {
        Self {
            id: id.into(),
            geometry,
            fields: FieldMap::new(),
            expires_at: None,
        }
    }

    /// Creates a `SpatialObject` with secondary fields and optional expiration.
    pub fn with_fields(
        id: impl Into<String>,
        geometry: GeometryKind,
        fields: FieldMap,
        expires_at: Option<SystemTime>,
    ) -> Self {
        Self {
            id: id.into(),
            geometry,
            fields,
            expires_at,
        }
    }

    /// Checks if the object has expired according to the reference time.
    pub fn is_expired(&self, now: SystemTime) -> bool {
        match self.expires_at {
            Some(t) => now >= t,
            None => false,
        }
    }

    /// Centroid coordinate of the underlying geometry.
    pub fn center(&self) -> Point {
        self.geometry.center()
    }

    /// Computes 2D distance to query point.
    pub fn distance(&self, target: &Point) -> f64 {
        self.geometry.distance_to_point(target)
    }

    /// Serializes object geometry to GeoJSON string, wrapping in a Feature if secondary fields exist.
    pub fn to_geojson(&self) -> String {
        if self.fields.is_empty() {
            return self.geometry.to_geo_json();
        }
        let geom_json = self.geometry.to_geo_json();
        let props_json = self.fields.to_string();
        let id_json =
            serde_json::to_string(&self.id).unwrap_or_else(|_| format!("\"{}\"", self.id));
        format!(
            "{{\"type\":\"Feature\",\"id\":{id_json},\"geometry\":{geom_json},\"properties\":{props_json}}}"
        )
    }

    /// Returns `true` if this object represents a 3D volumetric entity.
    pub fn is_3d(&self) -> bool {
        self.geometry.is_3d()
    }

    /// Tests if this object is strictly contained within `geom`.
    pub fn is_within(&self, geom: &dyn SpatialGeometry) -> bool {
        SpatialPredicateEvaluator::is_within(&self.geometry, geom)
    }

    /// Tests if this object intersects `geom`.
    pub fn intersects(&self, geom: &dyn SpatialGeometry) -> bool {
        self.geometry.intersects_geometry(geom)
    }

    /// Computes composite 3D distance taking altitude into account without double-counting `dz`.
    pub fn distance_3d(&self, target: &Point) -> f64 {
        match &self.geometry {
            GeometryKind::Point(p) => p.distance_3d(target),
            GeometryKind::Box3D(b) => b.distance_to_point(target),
            GeometryKind::Sphere3D(s) => s.distance_to_point(target),
            GeometryKind::Prism3D(pr) => pr.distance_to_point(target),
            GeometryKind::Cylinder3D(c) => c.distance_to_point(target),
            _ => {
                let d2d = self.geometry.distance_to_point(target);
                let Some(pz) = target.z else { return d2d };
                let r = self.geometry.bounding_rect();
                let z_min = r.min.z.unwrap_or(0.0);
                let z_max = r.max.z.unwrap_or(z_min);
                let clamped_z = pz.clamp(z_min.min(z_max), z_min.max(z_max));
                let dz = pz - clamped_z;
                (d2d * d2d + dz * dz).sqrt()
            }
        }
    }
}

impl SpatialIndexable2D for SpatialObject {
    fn id(&self) -> &str {
        &self.id
    }
    fn rect(&self) -> Rect {
        self.geometry.bounding_rect()
    }
    fn distance_to_point(&self, point: &Point) -> f64 {
        self.geometry.distance_to_point(point)
    }
    fn intersects_geometry(&self, geometry: &dyn SpatialGeometry) -> bool {
        self.intersects(geometry)
    }
    fn is_within_geometry(&self, geometry: &dyn SpatialGeometry) -> bool {
        self.is_within(geometry)
    }
}

impl SpatialIndexable3D for SpatialObject {
    fn id(&self) -> &str {
        &self.id
    }
    fn box3d(&self) -> Box3D {
        match &self.geometry {
            GeometryKind::Box3D(b) => *b,
            GeometryKind::Prism3D(pr) => {
                Box3D::from_rect_altitude(&pr.bounding_rect(), &pr.altitude)
            }
            GeometryKind::Cylinder3D(c) => {
                Box3D::from_rect_altitude(&c.bounding_rect(), &c.altitude)
            }
            GeometryKind::Sphere3D(s) => {
                Box3D::from_rect_altitude(&s.bounding_rect(), &s.altitude())
            }
            GeometryKind::Point(p) => Box3D::from_point(p),
            _ => {
                let r = self.geometry.bounding_rect();
                let z_min = r.min.z.unwrap_or(0.0);
                let z_max = r.max.z.unwrap_or(z_min);
                Box3D::from_rect_altitude(&r, &AltitudeInterval::new(z_min, z_max))
            }
        }
    }
    fn distance_3d_to_point(&self, point: &Point) -> f64 {
        self.distance_3d(point)
    }
    fn intersects_geometry(&self, geometry: &dyn SpatialGeometry) -> bool {
        self.intersects(geometry)
    }
}
