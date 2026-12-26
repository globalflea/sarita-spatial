// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! RFC 7946 compliant GeoJSON parser with 3D volumetric shape reconstruction.

use super::{
    altitude::AltitudeInterval,
    box3d::Box3D,
    circle::Circle,
    cylinder3d::Cylinder3D,
    feature::{Feature, FeatureCollection},
    line_string::LineString,
    multi::{GeometryCollection, MultiLineString, MultiPoint, MultiPolygon},
    point::Point,
    polygon::Polygon,
    prism3d::Prism3D,
    sphere3d::Sphere3D,
    traits::SpatialGeometry,
};
use crate::error::{Result, SpatialError};
use crate::index::GeometryKind;
use serde_json::Value;
use std::collections::BTreeMap;

/// RFC 7946 GeoJSON parser converting JSON strings, bytes, or `serde_json::Value` into [`GeometryKind`].
pub struct GeoJSONParser;

impl GeoJSONParser {
    /// Parses a UTF-8 GeoJSON string into a [`GeometryKind`].
    ///
    /// # Errors
    /// Returns [`SpatialError::InvalidGeoJson`] if JSON syntax or GeoJSON structure is invalid.
    pub fn parse(json_str: &str) -> Result<GeometryKind> {
        let val: Value = serde_json::from_str(json_str)
            .map_err(|e| SpatialError::InvalidGeoJson(format!("Malformed JSON: {e}")))?;
        Self::parse_value(&val)
    }

    /// Parses raw UTF-8 GeoJSON bytes into a [`GeometryKind`].
    ///
    /// # Errors
    /// Returns [`SpatialError::InvalidGeoJson`] if JSON syntax or GeoJSON structure is invalid.
    pub fn parse_bytes(bytes: &[u8]) -> Result<GeometryKind> {
        let val: Value = serde_json::from_slice(bytes)
            .map_err(|e| SpatialError::InvalidGeoJson(format!("Malformed JSON bytes: {e}")))?;
        Self::parse_value(&val)
    }

    /// Parses a `serde_json::Value` representing a GeoJSON object into a [`GeometryKind`].
    ///
    /// # Errors
    /// Returns [`SpatialError::InvalidGeoJson`] if the object is not valid RFC 7946 GeoJSON.
    #[allow(clippy::too_many_lines)]
    pub fn parse_value(val: &Value) -> Result<GeometryKind> {
        let obj = val
            .as_object()
            .ok_or_else(|| SpatialError::InvalidGeoJson("Root must be a JSON object".into()))?;
        let g_type = obj
            .get("type")
            .and_then(Value::as_str)
            .ok_or_else(|| SpatialError::InvalidGeoJson("Missing 'type' property".into()))?;

        match g_type {
            "Point" => {
                let coords = obj
                    .get("coordinates")
                    .and_then(Value::as_array)
                    .ok_or_else(|| {
                        SpatialError::InvalidGeoJson("Point missing coordinates array".into())
                    })?;
                Ok(GeometryKind::Point(Self::parse_point_coords(coords)?))
            }
            "LineString" => {
                let coords = obj
                    .get("coordinates")
                    .and_then(Value::as_array)
                    .ok_or_else(|| {
                        SpatialError::InvalidGeoJson("LineString missing coordinates array".into())
                    })?;
                let pts = Self::parse_point_list(coords)?;
                let ls = LineString::new(pts)
                    .map_err(|e| SpatialError::InvalidGeoJson(e.to_string()))?;
                Ok(GeometryKind::LineString(ls))
            }
            "Polygon" => {
                let rings = obj
                    .get("coordinates")
                    .and_then(Value::as_array)
                    .ok_or_else(|| {
                        SpatialError::InvalidGeoJson("Polygon missing coordinates array".into())
                    })?;
                Ok(GeometryKind::Polygon(Self::parse_polygon_rings(rings)?))
            }
            "MultiPoint" => {
                let coords = obj
                    .get("coordinates")
                    .and_then(Value::as_array)
                    .ok_or_else(|| {
                        SpatialError::InvalidGeoJson("MultiPoint missing coordinates array".into())
                    })?;
                let pts = Self::parse_point_list(coords)?;
                let mp = MultiPoint::new(pts)
                    .map_err(|e| SpatialError::InvalidGeoJson(e.to_string()))?;
                Ok(GeometryKind::MultiPoint(mp))
            }
            "MultiLineString" => {
                let lines = obj
                    .get("coordinates")
                    .and_then(Value::as_array)
                    .ok_or_else(|| {
                        SpatialError::InvalidGeoJson(
                            "MultiLineString missing coordinates array".into(),
                        )
                    })?;
                let mut parsed_lines = Vec::with_capacity(lines.len());
                for l_val in lines {
                    let arr = l_val.as_array().ok_or_else(|| {
                        SpatialError::InvalidGeoJson("MultiLineString line must be array".into())
                    })?;
                    let pts = Self::parse_point_list(arr)?;
                    if let Ok(ls) = LineString::new(pts) {
                        parsed_lines.push(ls);
                    }
                }
                let mls = MultiLineString::new(parsed_lines)
                    .map_err(|e| SpatialError::InvalidGeoJson(e.to_string()))?;
                Ok(GeometryKind::MultiLineString(mls))
            }
            "MultiPolygon" => {
                let polys = obj
                    .get("coordinates")
                    .and_then(Value::as_array)
                    .ok_or_else(|| {
                        SpatialError::InvalidGeoJson(
                            "MultiPolygon missing coordinates array".into(),
                        )
                    })?;
                let mut parsed_polys = Vec::with_capacity(polys.len());
                for p_val in polys {
                    let rings = p_val.as_array().ok_or_else(|| {
                        SpatialError::InvalidGeoJson("MultiPolygon item must be array".into())
                    })?;
                    if let Ok(poly) = Self::parse_polygon_rings(rings) {
                        parsed_polys.push(poly);
                    }
                }
                let mp = MultiPolygon::new(parsed_polys)
                    .map_err(|e| SpatialError::InvalidGeoJson(e.to_string()))?;
                Ok(GeometryKind::MultiPolygon(mp))
            }
            "GeometryCollection" => {
                let geoms = obj
                    .get("geometries")
                    .and_then(Value::as_array)
                    .ok_or_else(|| {
                        SpatialError::InvalidGeoJson("GeometryCollection missing geometries".into())
                    })?;
                let mut parsed = Vec::with_capacity(geoms.len());
                for g in geoms {
                    parsed.push(Self::parse_value(g)?);
                }
                Ok(GeometryKind::GeometryCollection(GeometryCollection::new(
                    parsed,
                )))
            }
            "Feature" => Self::parse_feature_object(obj),
            "FeatureCollection" => {
                let feats = obj
                    .get("features")
                    .and_then(Value::as_array)
                    .ok_or_else(|| {
                        SpatialError::InvalidGeoJson(
                            "FeatureCollection missing features array".into(),
                        )
                    })?;
                let mut parsed = Vec::with_capacity(feats.len());
                for f_val in feats {
                    match Self::parse_value(f_val)? {
                        GeometryKind::Feature(f) => parsed.push(*f),
                        other => parsed.push(Feature::new(Some(other), BTreeMap::new(), None)),
                    }
                }
                Ok(GeometryKind::FeatureCollection(FeatureCollection::new(
                    parsed,
                )))
            }
            other => Err(SpatialError::InvalidGeoJson(format!(
                "Unsupported GeoJSON type: '{other}'"
            ))),
        }
    }

    fn parse_feature_object(obj: &serde_json::Map<String, Value>) -> Result<GeometryKind> {
        let geom = match obj.get("geometry") {
            Some(Value::Null) | None => None,
            Some(g_val) => Some(Self::parse_value(g_val)?),
        };
        let id = match obj.get("id") {
            Some(Value::String(s)) => Some(s.clone()),
            Some(Value::Number(n)) => Some(n.to_string()),
            _ => None,
        };
        let mut properties = BTreeMap::new();
        if let Some(Value::Object(prop_map)) = obj.get("properties") {
            for (k, v) in prop_map {
                properties.insert(k.clone(), v.clone());
            }
        }

        let shape = properties.get("shape").and_then(Value::as_str);
        let min_alt = properties
            .get("min_altitude")
            .or_else(|| properties.get("min_z"))
            .and_then(Value::as_f64);
        let max_alt = properties
            .get("max_altitude")
            .or_else(|| properties.get("max_z"))
            .and_then(Value::as_f64);
        let radius = properties.get("radius_meters").and_then(Value::as_f64);

        if let Some(ref g) = geom {
            if shape == Some("Sphere3D") {
                if let (GeometryKind::Point(pt), Some(r)) = (g, radius) {
                    return Ok(GeometryKind::Sphere3D(Sphere3D::new(*pt, r)));
                }
            } else if shape == Some("Cylinder3D")
                || (shape.is_none()
                    && radius.is_some()
                    && matches!(g, GeometryKind::Point(_))
                    && min_alt.is_some()
                    && max_alt.is_some())
            {
                if let (GeometryKind::Point(pt), Some(r), Some(min_a), Some(max_a)) =
                    (g, radius, min_alt, max_alt)
                {
                    return Ok(GeometryKind::Cylinder3D(Cylinder3D::new(
                        *pt,
                        r,
                        AltitudeInterval::new(min_a, max_a),
                    )));
                }
            } else if shape == Some("Circle")
                || (shape.is_none() && radius.is_some() && matches!(g, GeometryKind::Point(_)))
            {
                if let (GeometryKind::Point(pt), Some(r)) = (g, radius) {
                    return Ok(GeometryKind::Circle(Circle::new(*pt, r)));
                }
            } else if shape == Some("Box3D") {
                if let (Some(min_a), Some(max_a)) = (min_alt, max_alt) {
                    return Ok(GeometryKind::Box3D(Box3D::from_rect_altitude(
                        &g.bounding_rect(),
                        &AltitudeInterval::new(min_a, max_a),
                    )));
                }
            } else if shape == Some("Prism3D")
                || (shape.is_none() && min_alt.is_some() && max_alt.is_some())
            {
                if let (GeometryKind::Polygon(poly), Some(min_a), Some(max_a)) =
                    (g, min_alt, max_alt)
                {
                    return Ok(GeometryKind::Prism3D(Prism3D::new(
                        poly.clone(),
                        AltitudeInterval::new(min_a, max_a),
                    )));
                }
            }
        }

        Ok(GeometryKind::Feature(Box::new(Feature::new(
            geom, properties, id,
        ))))
    }

    fn parse_point_coords(arr: &[Value]) -> Result<Point> {
        if arr.len() < 2 {
            return Err(SpatialError::InvalidGeoJson(
                "Point requires at least [lon, lat]".into(),
            ));
        }
        let x = arr[0].as_f64().ok_or_else(|| {
            SpatialError::InvalidGeoJson("Point longitude must be numeric".into())
        })?;
        let y = arr[1]
            .as_f64()
            .ok_or_else(|| SpatialError::InvalidGeoJson("Point latitude must be numeric".into()))?;
        if !x.is_finite() || !y.is_finite() {
            return Err(SpatialError::InvalidGeoJson(
                "Point coordinates must be finite".into(),
            ));
        }
        let z = if arr.len() >= 3 {
            Some(arr[2].as_f64().ok_or_else(|| {
                SpatialError::InvalidGeoJson("Point altitude must be numeric".into())
            })?)
        } else {
            None
        };
        Ok(Point { x, y, z })
    }

    fn parse_point_list(arr: &[Value]) -> Result<Vec<Point>> {
        let mut pts = Vec::with_capacity(arr.len());
        for v in arr {
            let c = v.as_array().ok_or_else(|| {
                SpatialError::InvalidGeoJson("Coordinate tuple must be an array".into())
            })?;
            pts.push(Self::parse_point_coords(c)?);
        }
        Ok(pts)
    }

    fn parse_polygon_rings(rings: &[Value]) -> Result<Polygon> {
        let first = rings.first().and_then(Value::as_array).ok_or_else(|| {
            SpatialError::InvalidGeoJson("Polygon must have at least one linear ring".into())
        })?;
        let exterior = Self::parse_point_list(first)?;
        let mut holes = Vec::with_capacity(rings.len().saturating_sub(1));
        for r_val in &rings[1..] {
            let r_arr = r_val
                .as_array()
                .ok_or_else(|| SpatialError::InvalidGeoJson("Polygon hole must be array".into()))?;
            holes.push(Self::parse_point_list(r_arr)?);
        }
        Polygon::new(exterior, holes).map_err(|e| SpatialError::InvalidGeoJson(e.to_string()))
    }
}
