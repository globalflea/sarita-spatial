// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Comprehensive integration tests for Collection, queries, TTL eviction, and WHERE predicates.

use std::time::{Duration, SystemTime};

use sarita_spatial::core::{
    Collection, ComparisonOp, QueryOutput, QueryTarget, SpatialEntity, SpatialModel, SpatialQuery,
    TypedCollection, WhereClause,
};
use sarita_spatial::geometry::{AltitudeInterval, Box3D, Distance, Point, Polygon, Prism3D, Rect};
use sarita_spatial::index::{FieldMap, FieldValue, GeometryKind, SpatialObject};
use serde::{Deserialize, Serialize};

#[test]
fn test_where_clause_evaluations() {
    let mut fields = FieldMap::new();
    fields.set_f64("speed", 65.5);
    fields.set_str("driver", "Alice");
    fields.set_bool("active", true);

    // Range: 50.0 <= speed <= 70.0
    let range_ok = WhereClause::Range {
        field: "speed".into(),
        min: 50.0,
        max: 70.0,
    };
    assert!(range_ok.matches(&fields));

    let range_fail = WhereClause::Range {
        field: "speed".into(),
        min: 70.0,
        max: 100.0,
    };
    assert!(!range_fail.matches(&fields));

    // InSet
    let inset_ok = WhereClause::InSet {
        field: "driver".into(),
        values: vec![
            FieldValue::String("Bob".into()),
            FieldValue::String("Alice".into()),
        ],
    };
    assert!(inset_ok.matches(&fields));

    // Compare
    let comp_gt = WhereClause::Compare {
        field: "speed".into(),
        op: ComparisonOp::GreaterThan,
        value: FieldValue::Number(60.0),
    };
    assert!(comp_gt.matches(&fields));

    let comp_bool = WhereClause::Compare {
        field: "active".into(),
        op: ComparisonOp::Equal,
        value: FieldValue::Boolean(true),
    };
    assert!(comp_bool.matches(&fields));
}

#[test]
fn test_collection_ttl_expiration_exact_cleanup() {
    let mut col = Collection::new();
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);

    // Item 1: expires in the past (now - 10s)
    let past = now - Duration::from_secs(10);
    let obj_past = SpatialObject::with_fields(
        "truck:expired",
        GeometryKind::Point(Point::new(10.0, 10.0)),
        FieldMap::new(),
        Some(past),
    );
    col.set(obj_past);

    // Item 2: expires in the future (now + 100s)
    let future = now + Duration::from_secs(100);
    let obj_future = SpatialObject::with_fields(
        "truck:active",
        GeometryKind::Point(Point::new(11.0, 11.0)),
        FieldMap::new(),
        Some(future),
    );
    col.set(obj_future);

    assert_eq!(col.count(), 2);

    // Evict expired items
    let evicted = col.evict_expired(now);
    assert_eq!(evicted.len(), 1);
    assert_eq!(evicted[0], "truck:expired");

    assert_eq!(col.count(), 1);
    assert!(col.get("truck:expired", now).is_none());
    assert!(col.get("truck:active", now).is_some());
}

#[test]
fn test_collection_spatial_query_within_and_nearby() {
    let mut col = Collection::new();
    let now = SystemTime::now();

    for i in 0..10 {
        let mut fields = FieldMap::new();
        fields.set_f64("val", i as f64);
        let pt = Point::new(i as f64, i as f64);
        col.set(SpatialObject::with_fields(
            format!("pt_{i}"),
            GeometryKind::Point(pt),
            fields,
            None,
        ));
    }

    assert_eq!(col.count(), 10);

    // 1. WITHIN query: [1.5, 1.5] to [5.5, 5.5]
    let poly = Polygon::new(
        vec![
            Point::new(1.5, 1.5),
            Point::new(5.5, 1.5),
            Point::new(5.5, 5.5),
            Point::new(1.5, 5.5),
            Point::new(1.5, 1.5),
        ],
        Vec::new(),
    )
    .expect("valid poly");

    let q_within = SpatialQuery::new(QueryTarget::Within(GeometryKind::Polygon(poly)))
        .with_output(QueryOutput::Ids);
    let res_within = col.execute(&q_within, now);
    assert_eq!(res_within.total_count, 4); // pt_2, pt_3, pt_4, pt_5

    // 2. NEARBY query centered at (0.0, 0.0) with distance
    let q_nearby = SpatialQuery::new(QueryTarget::Nearby {
        point: Point::new(0.0, 0.0),
        radius: Some(500_000.0), // 500 km
    })
    .with_distance(true)
    .with_limit(3);

    let res_nearby = col.execute(&q_nearby, now);
    assert_eq!(res_nearby.items.len(), 3);
    assert_eq!(res_nearby.items[0].object.id, "pt_0");
    assert_eq!(res_nearby.items[0].distance, Some(0.0));
    assert_eq!(res_nearby.items[1].object.id, "pt_1");
    assert!(res_nearby.items[1].distance.unwrap() > 0.0);
}

#[test]
fn test_collection_pagination_and_projections() {
    let mut col = Collection::new();
    let now = SystemTime::now();

    for i in 0..10 {
        col.set(SpatialObject::new(
            format!("node_{i:02}"),
            GeometryKind::Point(Point::new(10.0 + i as f64 * 0.1, 20.0 + i as f64 * 0.1)),
        ));
    }

    // Page 1: limit 4, cursor 0
    let q1 = SpatialQuery::new(QueryTarget::Scan { desc: false })
        .with_limit(4)
        .with_cursor(0);
    let r1 = col.execute(&q1, now);
    assert_eq!(r1.items.len(), 4);
    assert_eq!(r1.items[0].object.id, "node_00");
    assert_eq!(r1.next_cursor, 4);

    // Page 2: limit 4, cursor 4
    let q2 = SpatialQuery::new(QueryTarget::Scan { desc: false })
        .with_limit(4)
        .with_cursor(r1.next_cursor);
    let r2 = col.execute(&q2, now);
    assert_eq!(r2.items.len(), 4);
    assert_eq!(r2.items[0].object.id, "node_04");
    assert_eq!(r2.next_cursor, 8);

    // Test projections
    let item = &r1.items[0];
    assert_eq!(item.format(QueryOutput::Ids), "node_00");
    assert!(item.format(QueryOutput::Points).contains("20 10"));
    assert_eq!(item.format(QueryOutput::Hashes(6)).len(), 6);
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct TestVehicle {
    id: String,
    lon: f64,
    lat: f64,
    speed: f64,
    active: bool,
}

impl SpatialEntity for TestVehicle {
    fn id(&self) -> &str {
        &self.id
    }
    fn location(&self) -> Point {
        Point::new(self.lon, self.lat)
    }
}

#[test]
fn test_query_builder_typed_collection_and_3d_queries() {
    assert_eq!(SpatialModel::Wgs84.as_str(), "wgs84");
    assert_eq!(
        SpatialModel::Cartesian.description(),
        "3D Cartesian (Euclidean)"
    );
    assert_eq!(SpatialModel::ALL.len(), 2);

    // 1. Fluent QueryBuilder & inclusive evict_expired(now)
    let mut col = Collection::new();
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(2_000_000);
    col.set(SpatialObject::with_fields(
        "exact_now",
        GeometryKind::Point(Point::new(0.0, 0.0)),
        FieldMap::new(),
        Some(now),
    ));
    assert_eq!(col.evict_expired(now), vec!["exact_now".to_string()]);

    let mut f1 = FieldMap::new();
    f1.set_f64("speed", 75.0);
    f1.set_str("role", "leader");
    col.set(SpatialObject::with_fields(
        "drone:1",
        GeometryKind::Point(Point::new_3d(1.0, 1.0, 100.0)),
        f1,
        None,
    ));
    col.set(SpatialObject::new(
        "drone:2",
        GeometryKind::Point(Point::new_3d(1.0, 1.0, 500.0)),
    ));

    // 3D WITHIN Box3D [0..2, 0..2, 50..200] should match drone:1 but NOT drone:2 at 500m
    let box3d = Box3D::from_rect_altitude(
        &Rect::from_bounds(0.0, 0.0, 2.0, 2.0),
        &AltitudeInterval::new(50.0, 200.0),
    );
    let res_3d = col
        .within(box3d)
        .matching("drone:*")
        .where_gt("speed", 60.0)
        .where_eq("role", "leader")
        .execute_at(now);
    assert_eq!(res_3d.total_count, 1);
    assert_eq!(res_3d.items[0].object.id, "drone:1");

    // 3D INTERSECTS Prism3D
    let poly = Polygon::new(
        vec![
            Point::new(0.0, 0.0),
            Point::new(2.0, 0.0),
            Point::new(2.0, 2.0),
            Point::new(0.0, 2.0),
            Point::new(0.0, 0.0),
        ],
        vec![],
    )
    .expect("poly");
    let prism = Prism3D::new(poly, AltitudeInterval::new(400.0, 600.0));
    let res_inter = col.intersects(prism).execute_at(now);
    assert_eq!(res_inter.total_count, 1);
    assert_eq!(res_inter.items[0].object.id, "drone:2");
    assert!(res_inter.items[0].fields.is_none()); // empty fields omitted

    // 2. TypedCollection<TestVehicle>
    let mut typed = TypedCollection::<TestVehicle>::new();
    typed.insert(TestVehicle {
        id: "v1".into(),
        lon: 1.0,
        lat: 1.0,
        speed: 80.0,
        active: true,
    });
    typed.insert(TestVehicle {
        id: "v2".into(),
        lon: 10.0,
        lat: 10.0,
        speed: 30.0,
        active: false,
    });
    assert_eq!(typed.count(), 2);
    assert_eq!(typed.get("v1").map(|v| v.speed), Some(80.0));

    let in_rect = typed.within(Rect::from_bounds(0.0, 0.0, 5.0, 5.0));
    assert_eq!(in_rect.len(), 1);
    assert_eq!(in_rect[0].id, "v1");

    let near = typed.nearby(Point::new(1.0, 1.0), 1, Some(Distance::kilometers(10.0)));
    assert_eq!(near.len(), 1);
    assert_eq!(near[0].0.id, "v1");

    let fast = typed.filter(|v| v.speed > 50.0 && v.active);
    assert_eq!(fast.len(), 1);
    assert!(typed.remove("v2").is_some());
    assert_eq!(typed.count(), 1);
}

#[test]
fn test_removed_spatial_model_is_refused_when_read() {
    let error = serde_json::from_str::<SpatialModel>("\"s2\"")
        .unwrap_err()
        .to_string();
    assert!(
        error.starts_with("unknown variant `s2`, expected `wgs84` or `cartesian`"),
        "{error}"
    );
}
