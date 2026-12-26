// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Comprehensive integration tests for 3D R-Tree spatial indexing.

use sarita_spatial::geometry::{Box3D, Point, Sphere3D};
use sarita_spatial::index::{RTree3D, SpatialIndexable3D};

#[derive(Clone, Debug)]
struct TestItem3D {
    id: String,
    box3d: Box3D,
}

impl SpatialIndexable3D for TestItem3D {
    fn id(&self) -> &str {
        &self.id
    }
    fn box3d(&self) -> Box3D {
        self.box3d
    }
}

#[test]
fn test_rtree3d_insert_and_split() {
    let mut tree = RTree3D::new(4, Some(2));
    assert!(tree.is_empty());
    assert_eq!(tree.count(), 0);

    for i in 0..20 {
        let f = (i as f64) * 10.0;
        tree.insert(TestItem3D {
            id: format!("drone_{i}"),
            box3d: Box3D::new(
                Point::new_3d(f, f, f * 10.0),
                Point::new_3d(f + 2.0, f + 2.0, f * 10.0 + 50.0),
            ),
        });
    }

    assert_eq!(tree.count(), 20);
    assert!(!tree.is_empty());

    let b = tree.bounds().expect("Bounds should exist");
    assert!((b.min_x() - 0.0).abs() < 1e-6);
    assert!((b.max_x() - 192.0).abs() < 1e-6);

    // Search overlapping 3D box
    let q_box = Box3D::new(
        Point::new_3d(15.0, 15.0, 100.0),
        Point::new_3d(35.0, 35.0, 400.0),
    );
    let matches = tree.search_box(&q_box);
    assert!(!matches.is_empty());
    for m in &matches {
        assert!(m.box3d.intersects_box(&q_box));
    }
}

#[test]
fn test_rtree3d_remove_and_underflow() {
    let mut tree = RTree3D::new(4, Some(2));
    for i in 0..15 {
        let f = i as f64;
        tree.insert(TestItem3D {
            id: format!("sat_{i}"),
            box3d: Box3D::new(
                Point::new_3d(f, f, 1000.0 + f),
                Point::new_3d(f + 0.5, f + 0.5, 1000.0 + f + 0.5),
            ),
        });
    }

    assert_eq!(tree.count(), 15);

    let target_box = Box3D::new(
        Point::new_3d(5.0, 5.0, 1005.0),
        Point::new_3d(5.5, 5.5, 1005.5),
    );
    let removed = tree.remove("sat_5", &target_box);
    assert!(removed.is_some());
    assert_eq!(removed.unwrap().id, "sat_5");
    assert_eq!(tree.count(), 14);

    let results = tree.search_box(&target_box);
    assert!(results.iter().all(|s| s.id != "sat_5"));
}

#[test]
fn test_rtree3d_search_sphere() {
    let mut tree = RTree3D::new(4, Some(2));
    tree.insert(TestItem3D {
        id: "target_airspace".into(),
        box3d: Box3D::new(
            Point::new_3d(0.0, 0.0, 500.0),
            Point::new_3d(0.1, 0.1, 600.0),
        ),
    });
    tree.insert(TestItem3D {
        id: "distant_airspace".into(),
        box3d: Box3D::new(
            Point::new_3d(50.0, 50.0, 500.0),
            Point::new_3d(50.1, 50.1, 600.0),
        ),
    });

    let sphere = Sphere3D::new(Point::new_3d(0.05, 0.05, 550.0), 10_000.0);
    let hits = tree.search_sphere(&sphere);

    let ids: Vec<&str> = hits.iter().map(|item| item.id.as_str()).collect();
    assert!(ids.contains(&"target_airspace"));
    assert!(!ids.contains(&"distant_airspace"));
}

#[test]
fn test_rtree3d_knn_uniform_3d_metric_ref_bug_021() {
    // The k-NN leaf distance must be the 3D one:
    // a 2D distance would drop altitude in priority queue calculations.
    let mut tree = RTree3D::new(4, Some(2));

    // Target A: 2D distance is ~0m, but 10,000 meters up in altitude
    tree.insert(TestItem3D {
        id: "high_altitude".into(),
        box3d: Box3D::new(
            Point::new_3d(0.0, 0.0, 10_000.0),
            Point::new_3d(0.001, 0.001, 10_001.0),
        ),
    });

    // Target B: 2D distance is ~100m, but right at altitude 0m
    tree.insert(TestItem3D {
        id: "low_altitude_nearby".into(),
        box3d: Box3D::new(
            Point::new_3d(0.001, 0.0, 0.0),
            Point::new_3d(0.002, 0.001, 1.0),
        ),
    });

    // Query from ground level: (0.0, 0.0, 0.0)
    // 3D Distance to low_altitude_nearby is ~111 meters.
    // 3D Distance to high_altitude is ~10,000 meters.
    // If altitude was dropped (the bug in Swift reference), high_altitude would have
    // 2D distance ~0 and would wrongly be ranked FIRST.
    let query_pt = Point::new_3d(0.0, 0.0, 0.0);
    let nearest = tree.nearest(&query_pt, 2, None);

    assert_eq!(nearest.len(), 2);
    assert_eq!(
        nearest[0].element.id, "low_altitude_nearby",
        "Uniform 3D metric must rank genuine 3D closest first (REF-BUG-021 fix)"
    );
    assert!(nearest[0].distance < 200.0);

    assert_eq!(nearest[1].element.id, "high_altitude");
    assert!(nearest[1].distance >= 10_000.0);
}

#[test]
fn test_spatial_object_3d_box_and_distance_no_double_dz_ref_bug_021() {
    use sarita_spatial::geometry::{AltitudeInterval, Cylinder3D, SpatialGeometry};
    use sarita_spatial::index::{GeometryKind, SpatialObject};

    let cyl = Cylinder3D::new(
        Point::new(0.0, 0.0),
        100.0,
        AltitudeInterval::new(500.0, 700.0),
    );
    let obj = SpatialObject::new("cyl_1", GeometryKind::Cylinder3D(cyl));
    let b = obj.box3d();
    assert!((b.min_z() - 500.0).abs() < 1e-9);
    assert!((b.max_z() - 700.0).abs() < 1e-9);

    let box_geom = Box3D::from_coords(0.0, 0.0, 100.0, 1.0, 1.0, 200.0);
    let box_obj = SpatialObject::new("box_1", GeometryKind::Box3D(box_geom));
    let target = Point::new_3d(0.5, 0.5, 300.0);
    // Distance is strictly vertical 100m (must NOT double count dz to sqrt(100^2 + 100^2) = 141.42m)
    assert!((box_obj.distance_3d(&target) - box_geom.distance_to_point(&target)).abs() < 1e-9);
    assert!((box_obj.distance_3d(&target) - 100.0).abs() < 1e-6);
}

#[test]
fn test_rtree3d_vs_bruteforce_and_search_methods() {
    use sarita_spatial::geometry::{AltitudeInterval, Cylinder3D};
    use sarita_spatial::index::{GeometryKind, SpatialObject};

    let mut tree = RTree3D::new(4, Some(2));
    let mut items = Vec::new();
    for i in 0..30 {
        let lon = -122.0 + (i as f64) * 0.01;
        let lat = 37.0 + ((i * 3) % 10) as f64 * 0.01;
        let z = (i as f64) * 50.0;
        let obj = SpatialObject::new(
            format!("uav_{i}"),
            GeometryKind::Point(Point::new_3d(lon, lat, z)),
        );
        tree.insert(obj.clone());
        items.push(obj);
    }

    let q_box = Box3D::from_coords(-121.95, 37.02, 200.0, -121.80, 37.08, 900.0);
    let mut tree_within: Vec<String> = tree
        .search_within_box(&q_box)
        .into_iter()
        .map(|o| o.id.clone())
        .collect();
    let mut brute_within: Vec<String> = items
        .iter()
        .filter(|o| q_box.contains_box(&o.box3d()))
        .map(|o| o.id.clone())
        .collect();
    tree_within.sort();
    brute_within.sort();
    assert_eq!(tree_within, brute_within);

    let cyl = Cylinder3D::new(
        Point::new(-121.90, 37.05),
        5000.0,
        AltitudeInterval::new(100.0, 800.0),
    );
    let hits = tree.search_intersects(&cyl);
    let within_cyl = tree.search_within(&cyl);
    assert!(!hits.is_empty());
    assert!(within_cyl.len() <= hits.len());
}
