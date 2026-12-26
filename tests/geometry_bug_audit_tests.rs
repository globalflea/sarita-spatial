// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Regression tests for geometry fixes.

use std::collections::BTreeMap;

use sarita_spatial::error::SpatialError;
use sarita_spatial::geometry::{
    AltitudeInterval, BingQuadKey, Box3D, Circle, Cylinder3D, Feature, Geohash, LineString, Point,
    Polygon, Prism3D, Rect, RectClipper, SpatialGeometry, SpatialPredicate,
    SpatialPredicateEvaluator, Sphere3D,
};

#[test]
fn test_ref_bug_020_and_035_rect_antimeridian_and_nan_distance() {
    // Antimeridian crossing rect: 170E to 170W (-170)
    let am_rect = Rect::from_bounds(170.0, -10.0, -170.0, 10.0);
    assert!(am_rect.is_antimeridian_crossing());
    assert!((am_rect.width() - 20.0).abs() < 1e-9);
    assert!((am_rect.center().x.abs() - 180.0).abs() < 1e-9);

    assert!(am_rect.contains_point(&Point::new(175.0, 0.0)));
    assert!(am_rect.contains_point(&Point::new(-175.0, 0.0)));
    assert!(!am_rect.contains_point(&Point::new(0.0, 0.0)));

    let sub_east = Rect::from_bounds(172.0, -5.0, 178.0, 5.0);
    let sub_west = Rect::from_bounds(-178.0, -5.0, -172.0, 5.0);
    let prime_rect = Rect::from_bounds(-5.0, -5.0, 5.0, 5.0);

    assert!(am_rect.contains_rect(&sub_east));
    assert!(am_rect.contains_rect(&sub_west));
    assert!(am_rect.intersects_rect(&sub_east));
    assert!(am_rect.intersects_rect(&sub_west));
    assert!(!am_rect.intersects_rect(&prime_rect));

    // Distance to point must never panic on antimeridian or NaN coordinates
    assert_eq!(am_rect.distance_to_point(&Point::new(175.0, 0.0)), 0.0);
    let d_near = am_rect.distance_to_point(&Point::new(169.0, 0.0));
    assert!(d_near > 0.0 && d_near < 150_000.0);
    let d_nan = am_rect.distance_to_point(&Point::new(f64::NAN, 0.0));
    assert!(d_nan.is_infinite());
}

#[test]
fn test_ref_bug_004_3d_vertical_stratification_against_ground_rect() {
    let ground_rect = Rect::from_bounds(-122.5, 37.7, -122.3, 37.8);

    // Sphere3D at z = 1000m, r = 100m (altitude [900, 1100])
    let high_sphere = Sphere3D::new(Point::new_3d(-122.4, 37.75, 1000.0), 100.0);
    assert!(
        !high_sphere.intersects_rect(&ground_rect),
        "High altitude Sphere3D must NOT intersect ground Rect (REF-BUG-004)"
    );
    assert!(!high_sphere.intersects_geometry(&ground_rect));

    // Cylinder3D at [500, 800]m
    let high_cyl = Cylinder3D::new(
        Point::new(-122.4, 37.75),
        100.0,
        AltitudeInterval::new(500.0, 800.0),
    );
    assert_eq!(high_cyl.center.z, Some(650.0));
    assert!(!high_cyl.intersects_rect(&ground_rect));
    assert!(!high_cyl.intersects_geometry(&ground_rect));

    // Prism3D at [500, 800]m
    let base = Polygon::new(
        vec![
            Point::new(-122.45, 37.72),
            Point::new(-122.35, 37.72),
            Point::new(-122.35, 37.78),
            Point::new(-122.45, 37.78),
            Point::new(-122.45, 37.72),
        ],
        vec![],
    )
    .unwrap();
    let high_prism = Prism3D::new(base, AltitudeInterval::new(500.0, 800.0));
    assert!(!high_prism.intersects_rect(&ground_rect));
    assert!(!high_prism.intersects_geometry(&ground_rect));

    // Box3D at [500, 800]m
    let high_box = Box3D::from_coords(-122.45, 37.72, 500.0, -122.35, 37.78, 800.0);
    assert!(!high_box.intersects_rect(&ground_rect));
    assert!(!high_box.intersects_geometry(&ground_rect));

    // Ground-overlapping 3D sphere at z = 50m, r = 100m (altitude [-50, 150]) MUST intersect ground rect
    let low_sphere = Sphere3D::new(Point::new_3d(-122.4, 37.75, 50.0), 100.0);
    assert!(low_sphere.intersects_rect(&ground_rect));
}

#[test]
fn test_ref_bug_009_feature_null_geometry() {
    let empty_feat = Feature::new(None, BTreeMap::new(), Some("f1".into()));
    assert_eq!(empty_feat.bounding_rect(), Rect::empty());
    assert!(
        empty_feat
            .distance_to_point(&Point::new(0.0, 0.0))
            .is_infinite()
    );
    assert!(!empty_feat.contains_point(&Point::new(0.0, 0.0)));
}

#[test]
fn test_ref_bug_010_quadkey_tile_bounds_and_encode() {
    let qk = BingQuadKey::encode(37.7749, -122.4194, 12);
    assert_eq!(qk.len(), 12);

    let bounds = BingQuadKey::quadkey_to_bounds(&qk).expect("valid quadkey bounds");
    assert!(bounds.contains_point(&Point::new(-122.4194, 37.7749)));

    // Excessively high LOD clamps safely without shift overflow
    let clamped_size = BingQuadKey::map_size_clamped(45);
    assert!(clamped_size > 0);

    assert!(matches!(
        BingQuadKey::quadkey_to_tile_xy("0129"),
        Err(SpatialError::InvalidQuadKey(_))
    ));
}

#[test]
fn test_ref_bug_011_geohash_empty_and_polar_neighbors() {
    assert!(matches!(
        Geohash::decode(""),
        Err(SpatialError::InvalidGeohash(_))
    ));
    assert!(matches!(
        Geohash::bounds(""),
        Err(SpatialError::InvalidGeohash(_))
    ));
    assert!(matches!(
        Geohash::neighbors(""),
        Err(SpatialError::InvalidGeohash(_))
    ));

    // Polar geohash near North Pole (lat 89.99) must reflect valid neighbors
    let polar_hash = Geohash::encode(89.99, 0.0, 6);
    let neighbors = Geohash::neighbors(&polar_hash).expect("polar neighbors should succeed");
    assert_eq!(neighbors.len(), 8);
    for n in neighbors {
        assert_eq!(n.len(), 6);
        let (lat, lon, _, _) = Geohash::decode(&n).expect("valid neighbor hash");
        assert!((-90.0..=90.0).contains(&lat));
        assert!((-180.0..=180.0).contains(&lon));
    }
}

#[test]
fn test_ref_bug_012_and_019_true_geometry_predicates_and_clipping() {
    let poly = Polygon::new(
        vec![
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(10.0, 10.0),
            Point::new(0.0, 10.0),
            Point::new(0.0, 0.0),
        ],
        vec![],
    )
    .unwrap();

    let inside_line = LineString::new(vec![Point::new(2.0, 2.0), Point::new(8.0, 8.0)]).unwrap();
    let crossing_line = LineString::new(vec![Point::new(5.0, 5.0), Point::new(15.0, 5.0)]).unwrap();

    assert!(SpatialPredicateEvaluator::evaluate(
        &inside_line,
        SpatialPredicate::Within,
        &poly
    ));
    assert!(!SpatialPredicateEvaluator::evaluate(
        &crossing_line,
        SpatialPredicate::Within,
        &poly
    ));
    assert!(SpatialPredicateEvaluator::evaluate(
        &crossing_line,
        SpatialPredicate::Intersects,
        &poly
    ));

    // RectClipper::clip_line_string
    let clip_box = Rect::from_bounds(0.0, 0.0, 10.0, 10.0);
    let clipped = RectClipper::clip_line_string(&crossing_line, &clip_box);
    assert_eq!(clipped.len(), 1);
    assert!((clipped[0].coordinates[1].x - 10.0).abs() < 1e-6);

    // Circle geometry
    let circle = Circle::new(Point::new(0.0, 0.0), 1000.0);
    assert!(circle.contains_point(&Point::new(0.0, 0.0)));
    assert!(circle.to_geo_json().contains("\"radius_meters\":1000"));
}
