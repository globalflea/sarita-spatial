// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Comprehensive integration tests for 2D R-Tree spatial indexing.

use sarita_spatial::geometry::{Point, Polygon, Rect};
use sarita_spatial::index::{
    FieldMap, FieldValue, GeometryKind, RTree2D, SpatialIndexable2D, SpatialObject,
};

#[derive(Clone, Debug)]
struct TestItem2D {
    id: String,
    rect: Rect,
}

impl SpatialIndexable2D for TestItem2D {
    fn id(&self) -> &str {
        &self.id
    }
    fn rect(&self) -> Rect {
        self.rect
    }
}

#[test]
fn test_field_map_operations() {
    let mut fm = FieldMap::new();
    fm.set("str", FieldValue::String("hello".into()));
    fm.set_f64("num", 42.0);
    fm.set_f64("float", 123.456);
    fm.set_bool("bool", true);

    assert_eq!(fm.get_str("str"), Some("hello"));
    assert_eq!(fm.get_f64("num"), Some(42.0));
    assert_eq!(fm.get_f64("float"), Some(123.456));
    assert_eq!(fm.get_bool("bool"), Some(true));
    assert_eq!(fm.get_str("missing"), None);

    // Nested dot-path set_property, resolve, remove_property, Null, and JSON Display
    fm.set("null_val", FieldValue::Null);
    assert!(fm.get("null_val").unwrap().is_null());
    fm.set_property("telemetry.battery.level", FieldValue::Number(88.5));
    assert_eq!(
        fm.resolve("telemetry.battery.level"),
        Some(&FieldValue::Number(88.5))
    );
    assert!(fm.remove_property("telemetry.battery.level"));
    assert_eq!(fm.resolve("telemetry.battery.level"), None);

    let json_str = fm.to_string();
    let parsed: serde_json::Value =
        serde_json::from_str(&json_str).expect("Display must output valid JSON");
    assert_eq!(parsed["str"], "hello");
}

#[test]
fn test_spatial_object_2d() {
    let pt = Point::new(10.0, 20.0);
    let mut fields = FieldMap::new();
    fields.set_str("tag", "sensor_1");
    let obj = SpatialObject::with_fields("obj1", GeometryKind::Point(pt), fields, None);

    assert_eq!(obj.id(), "obj1");
    assert_eq!(obj.rect(), Rect::from_point(&pt));
}

#[test]
fn test_rtree2d_insert_and_split() {
    // Create R-Tree with small capacity to force internal and leaf splits
    let mut tree = RTree2D::new(4, Some(2));
    assert!(tree.is_empty());
    assert_eq!(tree.count(), 0);

    for i in 0..20 {
        let x = (i as f64) * 2.0;
        let y = (i as f64) * 2.0;
        tree.insert(TestItem2D {
            id: format!("item_{i}"),
            rect: Rect::from_bounds(x, y, x + 1.0, y + 1.0),
        });
    }

    assert_eq!(tree.count(), 20);
    assert!(!tree.is_empty());

    let b = tree.bounds();
    assert!((b.min_x() - 0.0).abs() < 1e-6);
    assert!((b.max_x() - 39.0).abs() < 1e-6);

    // Search overlapping rect
    let q = Rect::from_bounds(3.0, 3.0, 9.0, 9.0);
    let matches = tree.search_rect(&q);
    // Should match items whose rects overlap [3, 9] (e.g. item_1:[2,3], item_2:[4,5], item_3:[6,7], item_4:[8,9])
    assert!(!matches.is_empty());
    for m in &matches {
        assert!(m.rect.intersects_rect(&q));
    }
}

#[test]
fn test_rtree2d_remove_and_rebalance() {
    let mut tree = RTree2D::new(4, Some(2));
    for i in 0..15 {
        let f = i as f64;
        tree.insert(TestItem2D {
            id: format!("item_{i}"),
            rect: Rect::from_bounds(f, f, f + 0.5, f + 0.5),
        });
    }

    assert_eq!(tree.count(), 15);

    // Remove item_5
    let r5 = Rect::from_bounds(5.0, 5.0, 5.5, 5.5);
    let removed = tree.remove("item_5", &r5);
    assert!(removed.is_some());
    assert_eq!(removed.unwrap().id, "item_5");
    assert_eq!(tree.count(), 14);

    // Verify item_5 is no longer found
    let found = tree.search_rect(&r5);
    assert!(found.iter().all(|item| item.id != "item_5"));

    // Removing non-existent item returns None
    let fake_rect = Rect::from_bounds(100.0, 100.0, 101.0, 101.0);
    assert!(tree.remove("nonexistent", &fake_rect).is_none());
}

#[test]
fn test_rtree2d_search_within_boundary_check_ref_bug_019() {
    // `search_within` must test full boundary containment, not only
    // whether the geometry contains the centre of an entry's rectangle.
    // Construct a polygon: [0, 0] to [10, 10]
    let poly = Polygon::new(
        vec![
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(10.0, 10.0),
            Point::new(0.0, 10.0),
            Point::new(0.0, 0.0),
        ],
        Vec::new(),
    )
    .expect("valid exterior ring");

    let mut tree = RTree2D::new(4, Some(2));

    // Item A: completely inside polygon: [2, 2] to [4, 4]
    tree.insert(TestItem2D {
        id: "inside".into(),
        rect: Rect::from_bounds(2.0, 2.0, 4.0, 4.0),
    });

    // Item B: center is at (9.0, 5.0) which is inside polygon, BUT its bounds extend to [8, 2] to [12, 8]
    // which crosses the polygon border at x = 10.0!
    tree.insert(TestItem2D {
        id: "crossing".into(),
        rect: Rect::from_bounds(8.0, 2.0, 12.0, 8.0),
    });

    let within_results = tree.search_within(&poly);
    let ids: Vec<&str> = within_results.iter().map(|item| item.id.as_str()).collect();

    // Must contain "inside", but must NOT contain "crossing"
    assert!(
        ids.contains(&"inside"),
        "Fully enclosed item must be returned"
    );
    assert!(
        !ids.contains(&"crossing"),
        "Item crossing boundary must NOT be returned in search_within (REF-BUG-019 fix)"
    );

    // But search_intersects MUST find both
    let intersect_results = tree.search_intersects(&poly);
    let i_ids: Vec<&str> = intersect_results
        .iter()
        .map(|item| item.id.as_str())
        .collect();
    assert!(i_ids.contains(&"inside"));
    assert!(i_ids.contains(&"crossing"));
}

#[test]
fn test_rtree2d_knn_antimeridian_ref_bug_020() {
    // The distance to a rectangle must not just clamp the longitude:
    // the distance across the -180/+180 boundary can be much shorter.
    let mut tree = RTree2D::new(4, Some(2));

    // Item 1: at lon +179.9, lat 0.0
    tree.insert(TestItem2D {
        id: "east_border".into(),
        rect: Rect::from_bounds(179.8, -0.1, 180.0, 0.1),
    });

    // Item 2: at lon 0.0, lat 0.0 (far away)
    tree.insert(TestItem2D {
        id: "prime_meridian".into(),
        rect: Rect::from_bounds(-0.1, -0.1, 0.1, 0.1),
    });

    // Query point: at lon -179.9, lat 0.0
    // Angular separation to east_border across antimeridian is 0.2 degrees (~22 km).
    // Angular separation to prime meridian is ~179.9 degrees (~20,000 km).
    let query_pt = Point::new(-179.9, 0.0);
    let nearest = tree.nearest(&query_pt, 2, None);

    assert_eq!(nearest.len(), 2);
    assert_eq!(nearest[0].element.id, "east_border");
    // Distance should be ~22.2 km, NOT ~40,000 km
    assert!(
        nearest[0].distance < 50_000.0,
        "Antimeridian distance must be ~33km, got {} (REF-BUG-020 fix)",
        nearest[0].distance
    );
}

#[test]
fn test_rtree2d_vs_bruteforce_equivalence() {
    use sarita_spatial::geometry::SpatialGeometry;

    let mut tree = RTree2D::new(4, Some(2));
    let mut items = Vec::new();
    for i in 0..40 {
        let lon = -120.0 + (i as f64) * 0.5;
        let lat = 30.0 + ((i * 7) % 20) as f64 * 0.5;
        let obj = SpatialObject::new(format!("p_{i}"), GeometryKind::Point(Point::new(lon, lat)));
        tree.insert(obj.clone());
        items.push(obj);
    }

    let query_rect = Rect::from_bounds(-115.0, 32.0, -108.0, 38.0);
    let mut tree_ids: Vec<String> = tree
        .search_rect(&query_rect)
        .into_iter()
        .map(|o| o.id.clone())
        .collect();
    let mut brute_ids: Vec<String> = items
        .iter()
        .filter(|o| o.rect().intersects_rect(&query_rect))
        .map(|o| o.id.clone())
        .collect();
    tree_ids.sort();
    brute_ids.sort();
    assert_eq!(tree_ids, brute_ids);

    let q_pt = Point::new(-112.0, 35.0);
    let knn = tree.nearest(&q_pt, 5, None);
    let mut brute_dists: Vec<(String, f64)> = items
        .iter()
        .map(|o| (o.id.clone(), o.geometry.distance_to_point(&q_pt)))
        .collect();
    brute_dists.sort_by(|a, b| a.1.total_cmp(&b.1));
    for i in 0..5 {
        assert!((knn[i].distance - brute_dists[i].1).abs() < 1e-6);
    }
}
