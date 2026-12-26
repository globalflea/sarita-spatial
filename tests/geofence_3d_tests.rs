// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Integration tests for 3D volumetric geofence transition evaluation.

use sarita_spatial::core::spatial_query::{QueryTarget, SpatialQuery};
use sarita_spatial::geofence::{GeofenceDetect, GeofenceFence, TransitionDetector3D};
use sarita_spatial::geometry::{
    AltitudeInterval, Box3D, Cylinder3D, Point, Polygon, Prism3D, Sphere3D,
};
use sarita_spatial::index::{GeometryKind, SpatialObject};

#[test]
fn test_box3d_transitions() {
    let box3d = Box3D::new(
        Point::new_3d(-112.0, 33.0, 0.0),
        Point::new_3d(-111.0, 34.0, 1000.0),
    );
    let query = SpatialQuery::new(QueryTarget::Within(GeometryKind::Box3D(box3d)));
    let fence = GeofenceFence::new("b1", "drones", query);

    let outside = SpatialObject::new(
        "uav1",
        GeometryKind::Point(Point::new_3d(-111.5, 33.5, 1500.0)),
    );
    let inside = SpatialObject::new(
        "uav1",
        GeometryKind::Point(Point::new_3d(-111.5, 33.5, 500.0)),
    );

    // Descending from above ceiling enters box
    assert_eq!(
        TransitionDetector3D::evaluate(&fence, Some(&outside), Some(&inside)),
        Some(GeofenceDetect::Enter)
    );

    // Climbing above ceiling exits box
    assert_eq!(
        TransitionDetector3D::evaluate(&fence, Some(&inside), Some(&outside)),
        Some(GeofenceDetect::Exit)
    );
}

#[test]
fn test_sphere3d_transitions() {
    let center = Point::new_3d(0.0, 0.0, 100.0);
    let sphere = Sphere3D::new(center, 50.0);
    let query = SpatialQuery::new(QueryTarget::Within(GeometryKind::Sphere3D(sphere)));
    let fence = GeofenceFence::new("s1", "airspace", query);

    let inside = SpatialObject::new("u1", GeometryKind::Point(Point::new_3d(0.0, 0.0, 110.0)));
    let outside = SpatialObject::new("u1", GeometryKind::Point(Point::new_3d(0.0, 0.0, 200.0)));

    assert_eq!(
        TransitionDetector3D::evaluate(&fence, Some(&outside), Some(&inside)),
        Some(GeofenceDetect::Enter)
    );
}

#[test]
fn test_ref_bug_003_prism3d_overflight() {
    // 300m tall building prism
    let base = Polygon::new(
        vec![
            Point::new(-0.01, -0.01),
            Point::new(0.01, -0.01),
            Point::new(0.01, 0.01),
            Point::new(-0.01, 0.01),
            Point::new(-0.01, -0.01),
        ],
        vec![],
    )
    .expect("valid base");
    let prism = Prism3D::new(base, AltitudeInterval::new(0.0, 300.0));
    let query = SpatialQuery::new(QueryTarget::Within(GeometryKind::Prism3D(prism)));
    let fence = GeofenceFence::new("p1", "flights", query);

    // High-altitude flight from (-1.0, 0.0, 10,000m) to (1.0, 0.0, 10,000m)
    let p_start = SpatialObject::new(
        "jet",
        GeometryKind::Point(Point::new_3d(-1.0, 0.0, 10_000.0)),
    );
    let p_end = SpatialObject::new(
        "jet",
        GeometryKind::Point(Point::new_3d(1.0, 0.0, 10_000.0)),
    );

    // In Swift reference, this falsely reported .cross!
    // In Rust, it must correctly report Outside
    assert_eq!(
        TransitionDetector3D::evaluate(&fence, Some(&p_start), Some(&p_end)),
        Some(GeofenceDetect::Outside)
    );

    // True penetration: flight from (-1.0, 0.0, 150m) to (1.0, 0.0, 150m) pierces building at 150m
    let pierce_start = SpatialObject::new(
        "drone",
        GeometryKind::Point(Point::new_3d(-1.0, 0.0, 150.0)),
    );
    let pierce_end =
        SpatialObject::new("drone", GeometryKind::Point(Point::new_3d(1.0, 0.0, 150.0)));
    assert_eq!(
        TransitionDetector3D::evaluate(&fence, Some(&pierce_start), Some(&pierce_end)),
        Some(GeofenceDetect::Cross)
    );
}

#[test]
fn test_ref_bug_022_cylinder3d_overflight() {
    // 100m tall cylinder with 500m radius
    let cyl = Cylinder3D::new(
        Point::new(0.0, 0.0),
        500.0,
        AltitudeInterval::new(0.0, 100.0),
    );
    let query = SpatialQuery::new(QueryTarget::Within(GeometryKind::Cylinder3D(cyl)));
    let fence = GeofenceFence::new("c1", "flights", query);

    // Flight passing directly over the cylinder at 5,000m altitude
    let over_start = SpatialObject::new(
        "plane",
        GeometryKind::Point(Point::new_3d(0.0, -0.5, 5_000.0)),
    );
    let over_end = SpatialObject::new(
        "plane",
        GeometryKind::Point(Point::new_3d(0.0, 0.5, 5_000.0)),
    );

    // In Swift reference, this falsely detected .cross!
    // In Rust, it must be Outside
    assert_eq!(
        TransitionDetector3D::evaluate(&fence, Some(&over_start), Some(&over_end)),
        Some(GeofenceDetect::Outside)
    );

    // True penetration: flight entering through the top cap at 50m to 150m
    let pierce_start = SpatialObject::new(
        "drone",
        GeometryKind::Point(Point::new_3d(0.0, -0.05, 200.0)),
    );
    let pierce_end = SpatialObject::new(
        "drone",
        GeometryKind::Point(Point::new_3d(0.0, 0.05, -50.0)),
    );
    assert_eq!(
        TransitionDetector3D::evaluate(&fence, Some(&pierce_start), Some(&pierce_end)),
        Some(GeofenceDetect::Cross)
    );
}
