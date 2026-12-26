// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! RFC 7946 `Feature` and `FeatureCollection` domain types.

use super::{point::Point, rect::Rect, traits::SpatialGeometry};
use crate::index::GeometryKind;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// RFC 7946 GeoJSON `Feature` wrapping an optional geometry, identifier, and property map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Feature {
    /// Optional feature identifier.
    pub id: Option<String>,
    /// Optional spatial geometry (`None` represents a null-geometry Feature).
    pub geometry: Option<GeometryKind>,
    /// Arbitrary JSON properties dictionary.
    pub properties: BTreeMap<String, serde_json::Value>,
}

impl Feature {
    /// Constructs a `Feature` with optional geometry, properties, and id.
    #[must_use]
    pub fn new(
        geometry: Option<GeometryKind>,
        properties: BTreeMap<String, serde_json::Value>,
        id: Option<String>,
    ) -> Self {
        Self {
            id,
            geometry,
            properties,
        }
    }
}

impl SpatialGeometry for Feature {
    #[inline]
    fn bounding_rect(&self) -> Rect {
        match &self.geometry {
            Some(g) => g.bounding_rect(),
            None => Rect::empty(),
        }
    }

    #[inline]
    fn center(&self) -> Point {
        match &self.geometry {
            Some(g) => g.center(),
            None => Point::new(0.0, 0.0),
        }
    }

    #[inline]
    fn contains_point(&self, point: &Point) -> bool {
        match &self.geometry {
            Some(g) => g.contains_point(point),
            None => false,
        }
    }

    #[inline]
    fn intersects_rect(&self, rect: &Rect) -> bool {
        match &self.geometry {
            Some(g) => g.intersects_rect(rect),
            None => false,
        }
    }

    #[inline]
    fn crosses_segment(&self, p1: &Point, p2: &Point) -> bool {
        match &self.geometry {
            Some(g) => g.crosses_segment(p1, p2),
            None => false,
        }
    }

    #[inline]
    fn intersects_geometry(&self, other: &dyn SpatialGeometry) -> bool {
        match &self.geometry {
            Some(g) => g.intersects_geometry(other),
            None => false,
        }
    }

    #[inline]
    fn distance_to_point(&self, point: &Point) -> f64 {
        match &self.geometry {
            Some(g) => g.distance_to_point(point),
            None => f64::INFINITY,
        }
    }

    fn to_geo_json(&self) -> String {
        let geom_str = match &self.geometry {
            Some(g) => g.to_geo_json(),
            None => "null".to_string(),
        };
        let props_str =
            serde_json::to_string(&self.properties).unwrap_or_else(|_| "{}".to_string());
        match &self.id {
            Some(id) => {
                let id_json = serde_json::to_string(id).unwrap_or_else(|_| "\"\"".to_string());
                format!(
                    "{{\"type\":\"Feature\",\"id\":{id_json},\"geometry\":{geom_str},\"properties\":{props_str}}}"
                )
            }
            None => format!(
                "{{\"type\":\"Feature\",\"geometry\":{geom_str},\"properties\":{props_str}}}"
            ),
        }
    }
}

/// RFC 7946 GeoJSON `FeatureCollection`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FeatureCollection {
    /// Ordered list of features.
    pub features: Vec<Feature>,
}

impl FeatureCollection {
    /// Constructs a `FeatureCollection` from a vector of features.
    #[must_use]
    pub fn new(features: Vec<Feature>) -> Self {
        Self { features }
    }
}

impl SpatialGeometry for FeatureCollection {
    fn bounding_rect(&self) -> Rect {
        let mut iter = self.features.iter().filter_map(|f| f.geometry.as_ref());
        if let Some(first) = iter.next() {
            let mut r = first.bounding_rect();
            for g in iter {
                r = r.union_rect(&g.bounding_rect());
            }
            r
        } else {
            Rect::empty()
        }
    }

    fn center(&self) -> Point {
        self.bounding_rect().center()
    }

    fn contains_point(&self, point: &Point) -> bool {
        self.features.iter().any(|f| f.contains_point(point))
    }

    fn intersects_rect(&self, rect: &Rect) -> bool {
        self.features.iter().any(|f| f.intersects_rect(rect))
    }

    fn crosses_segment(&self, p1: &Point, p2: &Point) -> bool {
        self.features.iter().any(|f| f.crosses_segment(p1, p2))
    }

    fn intersects_geometry(&self, other: &dyn SpatialGeometry) -> bool {
        self.features.iter().any(|f| f.intersects_geometry(other))
    }

    fn distance_to_point(&self, point: &Point) -> f64 {
        self.features
            .iter()
            .map(|f| f.distance_to_point(point))
            .fold(f64::INFINITY, f64::min)
    }

    fn to_geo_json(&self) -> String {
        let feats: Vec<String> = self
            .features
            .iter()
            .map(SpatialGeometry::to_geo_json)
            .collect();
        format!(
            "{{\"type\":\"FeatureCollection\",\"features\":[{}]}}",
            feats.join(",")
        )
    }
}
