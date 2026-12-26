// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Integration tests for 2D geofence transition evaluation.

use std::collections::HashSet;

use sarita_spatial::core::spatial_query::{QueryTarget, SpatialQuery};
use sarita_spatial::core::where_clause::{ComparisonOp, WhereClause};
use sarita_spatial::geofence::{GeofenceDetect, GeofenceFence, TransitionDetector};
use sarita_spatial::geometry::{Point, Polygon};
use sarita_spatial::index::{FieldMap, FieldValue, GeometryKind, SpatialObject};

fn test_polygon() -> Polygon {
    let ring = vec![
        Point::new(-112.0, 33.0),
        Point::new(-111.0, 33.0),
        Point::new(-111.0, 34.0),
        Point::new(-112.0, 34.0),
        Point::new(-112.0, 33.0),
    ];
    Polygon::new(ring, vec![]).expect("valid polygon")
}

fn make_fence(
    detects: HashSet<GeofenceDetect>,
    target: Option<QueryTarget>,
    id_pattern: Option<String>,
    where_clauses: Vec<WhereClause>,
) -> GeofenceFence {
    let actual_target =
        target.unwrap_or_else(|| QueryTarget::Within(GeometryKind::Polygon(test_polygon())));
    let mut query = SpatialQuery::new(actual_target);
    query.id_pattern = id_pattern;
    query.where_clauses = where_clauses;

    let mut fence = GeofenceFence::new("test_fence", "fleet", query);
    fence.detects = detects;
    fence
}

#[test]
fn test_polygon_enter() {
    let fence = make_fence(GeofenceDetect::all(), None, None, vec![]);
    let outside = SpatialObject::new("t1", GeometryKind::Point(Point::new(-113.0, 33.5)));
    let inside = SpatialObject::new("t1", GeometryKind::Point(Point::new(-111.5, 33.5)));

    let detected = TransitionDetector::evaluate(&fence, Some(&outside), Some(&inside));
    assert_eq!(detected, Some(GeofenceDetect::Enter));
}

#[test]
fn test_polygon_new_object_inside() {
    let fence = make_fence(GeofenceDetect::all(), None, None, vec![]);
    let inside = SpatialObject::new("t1", GeometryKind::Point(Point::new(-111.5, 33.5)));

    let detected = TransitionDetector::evaluate(&fence, None, Some(&inside));
    assert_eq!(detected, Some(GeofenceDetect::Enter));
}

#[test]
fn test_polygon_new_object_outside() {
    let fence = make_fence(GeofenceDetect::all(), None, None, vec![]);
    let outside = SpatialObject::new("t1", GeometryKind::Point(Point::new(-113.0, 33.5)));

    let detected = TransitionDetector::evaluate(&fence, None, Some(&outside));
    assert_eq!(detected, Some(GeofenceDetect::Outside));
}

#[test]
fn test_polygon_exit() {
    let fence = make_fence(GeofenceDetect::all(), None, None, vec![]);
    let inside = SpatialObject::new("t1", GeometryKind::Point(Point::new(-111.5, 33.5)));
    let outside = SpatialObject::new("t1", GeometryKind::Point(Point::new(-113.0, 33.5)));

    let detected = TransitionDetector::evaluate(&fence, Some(&inside), Some(&outside));
    assert_eq!(detected, Some(GeofenceDetect::Exit));
}

#[test]
fn test_polygon_delete_inside() {
    let fence = make_fence(GeofenceDetect::all(), None, None, vec![]);
    let inside = SpatialObject::new("t1", GeometryKind::Point(Point::new(-111.5, 33.5)));

    let detected = TransitionDetector::evaluate(&fence, Some(&inside), None);
    assert_eq!(detected, Some(GeofenceDetect::Exit));
}

#[test]
fn test_polygon_delete_outside() {
    let fence = make_fence(GeofenceDetect::all(), None, None, vec![]);
    let outside = SpatialObject::new("t1", GeometryKind::Point(Point::new(-113.0, 33.5)));

    let detected = TransitionDetector::evaluate(&fence, Some(&outside), None);
    assert_eq!(detected, Some(GeofenceDetect::Outside));
}

#[test]
fn test_polygon_inside() {
    let fence = make_fence(GeofenceDetect::all(), None, None, vec![]);
    let pos1 = SpatialObject::new("t1", GeometryKind::Point(Point::new(-111.8, 33.2)));
    let pos2 = SpatialObject::new("t1", GeometryKind::Point(Point::new(-111.2, 33.8)));

    let detected = TransitionDetector::evaluate(&fence, Some(&pos1), Some(&pos2));
    assert_eq!(detected, Some(GeofenceDetect::Inside));
}

#[test]
fn test_polygon_outside() {
    let fence = make_fence(GeofenceDetect::all(), None, None, vec![]);
    let pos1 = SpatialObject::new("t1", GeometryKind::Point(Point::new(-115.0, 30.0)));
    let pos2 = SpatialObject::new("t1", GeometryKind::Point(Point::new(-115.0, 31.0)));

    let detected = TransitionDetector::evaluate(&fence, Some(&pos1), Some(&pos2));
    assert_eq!(detected, Some(GeofenceDetect::Outside));
}

#[test]
fn test_polygon_crossing() {
    let fence = make_fence(GeofenceDetect::all(), None, None, vec![]);
    let west = SpatialObject::new("t1", GeometryKind::Point(Point::new(-113.0, 33.5)));
    let east = SpatialObject::new("t1", GeometryKind::Point(Point::new(-110.0, 33.5)));

    let detected = TransitionDetector::evaluate(&fence, Some(&west), Some(&east));
    assert_eq!(detected, Some(GeofenceDetect::Cross));
}

#[test]
fn test_radius_fence_transitions() {
    let center = Point::new(-112.0, 33.0);
    let radius_meters = 10_000.0;
    let target = QueryTarget::Nearby {
        point: center,
        radius: Some(radius_meters),
    };
    let fence = make_fence(GeofenceDetect::all(), Some(target), None, vec![]);

    let inside_obj = SpatialObject::new("c1", GeometryKind::Point(Point::new(-112.01, 33.01)));
    let outside_obj = SpatialObject::new("c1", GeometryKind::Point(Point::new(-112.5, 33.5)));

    assert_eq!(
        TransitionDetector::evaluate(&fence, Some(&outside_obj), Some(&inside_obj)),
        Some(GeofenceDetect::Enter)
    );
    assert_eq!(
        TransitionDetector::evaluate(&fence, Some(&inside_obj), Some(&outside_obj)),
        Some(GeofenceDetect::Exit)
    );
}

#[test]
fn test_where_clause_filter_transitions() {
    let clause = WhereClause::Compare {
        field: "speed".to_string(),
        op: ComparisonOp::GreaterThan,
        value: FieldValue::Number(50.0),
    };
    let fence = make_fence(GeofenceDetect::all(), None, None, vec![clause]);

    let mut fields_slow = FieldMap::new();
    fields_slow.set("speed", FieldValue::Number(30.0));
    let mut fields_fast = FieldMap::new();
    fields_fast.set("speed", FieldValue::Number(70.0));

    let inside_slow = SpatialObject::with_fields(
        "t1",
        GeometryKind::Point(Point::new(-111.5, 33.5)),
        fields_slow,
        None,
    );
    let inside_fast = SpatialObject::with_fields(
        "t1",
        GeometryKind::Point(Point::new(-111.5, 33.5)),
        fields_fast,
        None,
    );

    // Fast object inside enters
    assert_eq!(
        TransitionDetector::evaluate(&fence, None, Some(&inside_fast)),
        Some(GeofenceDetect::Enter)
    );

    // Slow object inside is treated as outside because where clause fails
    assert_eq!(
        TransitionDetector::evaluate(&fence, None, Some(&inside_slow)),
        Some(GeofenceDetect::Outside)
    );

    // Transitioning from fast to slow inside polygon acts as Exit from qualified set
    assert_eq!(
        TransitionDetector::evaluate(&fence, Some(&inside_fast), Some(&inside_slow)),
        Some(GeofenceDetect::Exit)
    );
}
