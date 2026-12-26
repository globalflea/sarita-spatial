// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Integration tests for GeoJSONParser, SpatialFormat, MultiGeometries, VectorGeometryBridge, and Euclidean.

use std::collections::BTreeMap;

use sarita_spatial::geometry::{
    Distance, Euclidean, Euclidean3D, Feature, FeatureCollection, GeoJSONParser,
    GeometryCollection, LineString, MultiLineString, MultiPoint, MultiPolygon, Point, Point2D,
    Polygon, Rect, Rect2D, SpatialFormat, SpatialGeometry,
};
use sarita_spatial::index::GeometryKind;

#[test]
fn test_geojson_parser_all_rfc7946_types_and_3d_extensions() {
    let pt = GeoJSONParser::parse(r#"{"type":"Point","coordinates":[-122.4,37.78,50.0]}"#).unwrap();
    assert_eq!(pt, GeometryKind::Point(Point::new_3d(-122.4, 37.78, 50.0)));
    assert!(pt.to_geo_json().contains("50"));

    let mp = GeoJSONParser::parse(r#"{"type":"MultiPoint","coordinates":[[0,0],[1,1]]}"#).unwrap();
    assert!(matches!(mp, GeometryKind::MultiPoint(_)));
    assert!(mp.contains_point(&Point::new(1.0, 1.0)));

    let mls = GeoJSONParser::parse(
        r#"{"type":"MultiLineString","coordinates":[[[0,0],[1,1]],[[2,2],[3,3]]]}"#,
    )
    .unwrap();
    assert!(matches!(mls, GeometryKind::MultiLineString(_)));

    let mpoly = GeoJSONParser::parse(
        r#"{"type":"MultiPolygon","coordinates":[[[[0,0],[2,0],[2,2],[0,2],[0,0]]]]}"#,
    )
    .unwrap();
    assert!(mpoly.contains_point(&Point::new(1.0, 1.0)));

    let gc = GeoJSONParser::parse(
        r#"{"type":"GeometryCollection","geometries":[{"type":"Point","coordinates":[5,5]}]}"#,
    )
    .unwrap();
    assert!(gc.contains_point(&Point::new(5.0, 5.0)));

    // Reconstruct Sphere3D, Cylinder3D, Box3D, Prism3D, Circle from Feature properties
    let sphere_json = r#"{"type":"Feature","geometry":{"type":"Point","coordinates":[10,20,300]},"properties":{"shape":"Sphere3D","radius_meters":250.0}}"#;
    let parsed_sphere = GeoJSONParser::parse(sphere_json).unwrap();
    assert!(matches!(parsed_sphere, GeometryKind::Sphere3D(_)));

    let cyl_json = r#"{"type":"Feature","geometry":{"type":"Point","coordinates":[10,20]},"properties":{"shape":"Cylinder3D","radius_meters":150.0,"min_z":100.0,"max_z":400.0}}"#;
    let parsed_cyl = GeoJSONParser::parse(cyl_json).unwrap();
    assert!(matches!(parsed_cyl, GeometryKind::Cylinder3D(_)));

    let box_json = r#"{"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[0,0],[1,0],[1,1],[0,1],[0,0]]]},"properties":{"shape":"Box3D","min_z":10.0,"max_z":90.0}}"#;
    let parsed_box = GeoJSONParser::parse(box_json).unwrap();
    assert!(matches!(parsed_box, GeometryKind::Box3D(_)));

    let prism_json = r#"{"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[0,0],[1,0],[1,1],[0,1],[0,0]]]},"properties":{"shape":"Prism3D","min_z":0.0,"max_z":120.0}}"#;
    let parsed_prism = GeoJSONParser::parse(prism_json).unwrap();
    assert!(matches!(parsed_prism, GeometryKind::Prism3D(_)));

    let circle_json = r#"{"type":"Feature","geometry":{"type":"Point","coordinates":[10,20]},"properties":{"radius_meters":500.0}}"#;
    let parsed_circle = GeoJSONParser::parse(circle_json).unwrap();
    assert!(matches!(parsed_circle, GeometryKind::Circle(_)));

    let fc_json = r#"{"type":"FeatureCollection","features":[{"type":"Feature","id":"a","geometry":{"type":"Point","coordinates":[1,2]},"properties":{}}]}"#;
    let parsed_fc = GeoJSONParser::parse(fc_json).unwrap();
    assert!(matches!(parsed_fc, GeometryKind::FeatureCollection(_)));
}

#[test]
fn test_spatial_format_parse_all_variants() {
    let args: Vec<String> = vec!["POINT", "37.7749", "-122.4194", "100.0"]
        .into_iter()
        .map(String::from)
        .collect();
    let (g, used) = SpatialFormat::parse(&args, 0).unwrap();
    assert_eq!(used, 4);
    assert_eq!(
        g,
        GeometryKind::Point(Point::new_3d(-122.4194, 37.7749, 100.0))
    );

    let bounds_args: Vec<String> = vec!["BOUNDS", "30.0", "-120.0", "40.0", "-110.0"]
        .into_iter()
        .map(String::from)
        .collect();
    let (gb, used_b) = SpatialFormat::parse(&bounds_args, 0).unwrap();
    assert_eq!(used_b, 5);
    assert_eq!(
        gb,
        GeometryKind::Rect(Rect::from_bounds(-120.0, 30.0, -110.0, 40.0))
    );

    let hash_args: Vec<String> = vec!["HASH", "9q8yy"]
        .into_iter()
        .map(String::from)
        .collect();
    let (gh, used_h) = SpatialFormat::parse(&hash_args, 0).unwrap();
    assert_eq!(used_h, 2);
    assert!(matches!(gh, GeometryKind::Rect(_)));

    let qk_args: Vec<String> = vec!["QUADKEY", "0230102"]
        .into_iter()
        .map(String::from)
        .collect();
    let (gq, used_q) = SpatialFormat::parse(&qk_args, 0).unwrap();
    assert_eq!(used_q, 2);
    assert!(matches!(gq, GeometryKind::Rect(_)));

    let tile_args: Vec<String> = vec!["TILE", "10", "20", "5"]
        .into_iter()
        .map(String::from)
        .collect();
    let (gt, used_t) = SpatialFormat::parse(&tile_args, 0).unwrap();
    assert_eq!(used_t, 4);
    assert!(matches!(gt, GeometryKind::Rect(_)));

    let circle_args: Vec<String> = vec!["CIRCLE", "37.7749", "-122.4194", "500"]
        .into_iter()
        .map(String::from)
        .collect();
    let (gc, used_c) = SpatialFormat::parse(&circle_args, 0).unwrap();
    assert_eq!(used_c, 4);
    assert!(matches!(gc, GeometryKind::Circle(_)));
}

#[test]
fn test_vector_geometry_bridge_and_euclidean() {
    let pt = Point::new(12.5, -34.0);
    let p2d: Point2D = pt.into();
    let back_pt: Point = p2d.into();
    assert_eq!(pt, back_pt);

    let r = Rect::from_bounds(0.0, 0.0, 10.0, 20.0);
    let r2d: Rect2D = r.into();
    let back_r: Rect = r2d.into();
    assert_eq!(r, back_r);

    let line = LineString::new(vec![Point::new(0.0, 0.0), Point::new(3.0, 4.0)]).unwrap();
    let poly2d_line = line.polyline2d();
    let back_line = LineString::from_polyline2d(&poly2d_line).unwrap();
    assert_eq!(line, back_line);

    let poly = Polygon::new(
        vec![
            Point::new(0.0, 0.0),
            Point::new(4.0, 0.0),
            Point::new(4.0, 3.0),
            Point::new(0.0, 3.0),
            Point::new(0.0, 0.0),
        ],
        vec![],
    )
    .unwrap();
    let p2d_poly = poly.polygon2d().expect("valid Polygon2D");
    let back_poly = Polygon::from_polygon2d(&p2d_poly, vec![]).unwrap();
    assert_eq!(poly.exterior.len(), back_poly.exterior.len());

    // Euclidean & Euclidean3D
    assert!(
        (Euclidean::distance(&Point::new(0.0, 0.0), &Point::new(3.0, 4.0)) - 5.0).abs() < 1e-12
    );
    assert_eq!(
        Euclidean::circle_detect_transition(
            &Point::new(-5.0, 0.0),
            &Point::new(5.0, 0.0),
            &Point::new(0.0, 0.0),
            1.0
        ),
        "cross"
    );
    assert!(
        (Euclidean3D::distance(
            &Point::new_3d(0.0, 0.0, 0.0),
            &Point::new_3d(3.0, 4.0, 12.0)
        ) - 13.0)
            .abs()
            < 1e-12
    );

    // Distance conversions
    let d = Distance::kilometers(1.5);
    assert!((d.in_meters() - 1500.0).abs() < 1e-9);

    // Multi geometries & FeatureCollection
    let mp = MultiPoint::new(vec![Point::new(0.0, 0.0), Point::new(1.0, 1.0)]).unwrap();
    let mls = MultiLineString::new(vec![line]).unwrap();
    let mpoly = MultiPolygon::new(vec![poly]).unwrap();
    let gc = GeometryCollection::new(vec![
        GeometryKind::MultiPoint(mp),
        GeometryKind::MultiLineString(mls),
        GeometryKind::MultiPolygon(mpoly),
    ]);
    assert_eq!(gc.geometries.len(), 3);
    let feat = Feature::new(
        Some(GeometryKind::Point(pt)),
        BTreeMap::new(),
        Some("id1".into()),
    );
    let fc = FeatureCollection::new(vec![feat]);
    assert_eq!(fc.features.len(), 1);
}
