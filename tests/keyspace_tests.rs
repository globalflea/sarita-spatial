// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Comprehensive integration tests for Keyspace multi-tenancy and concurrency.

use std::sync::Arc;
use std::thread;
use std::time::SystemTime;

use sarita_spatial::core::{Keyspace, QueryTarget, SpatialQuery};
use sarita_spatial::geometry::Point;
use sarita_spatial::index::{GeometryKind, SpatialObject};

#[test]
fn test_keyspace_lifecycle_and_glob() {
    let ks = Keyspace::new();
    assert_eq!(ks.key_count(), 0);

    ks.set(
        "fleet:buses",
        SpatialObject::new("bus_1", GeometryKind::Point(Point::new(1.0, 1.0))),
    );
    ks.set(
        "fleet:trains",
        SpatialObject::new("train_1", GeometryKind::Point(Point::new(2.0, 2.0))),
    );
    ks.set(
        "sensors:temp",
        SpatialObject::new("temp_1", GeometryKind::Point(Point::new(3.0, 3.0))),
    );

    assert_eq!(ks.key_count(), 3);
    assert!(ks.exists("fleet:buses"));
    assert!(!ks.exists("fleet:airplanes"));

    // Glob filter
    let fleet_keys = ks.keys("fleet:*");
    assert_eq!(fleet_keys, vec!["fleet:buses", "fleet:trains"]);

    let stats = ks.stats("fleet:buses").expect("stats exist");
    assert_eq!(stats.count, 1);
    assert_eq!(stats.spatial_count, 1);

    // Drop single key
    assert!(ks.drop("sensors:temp"));
    assert_eq!(ks.key_count(), 2);

    // Flush all
    ks.flush_all();
    assert_eq!(ks.key_count(), 0);
}

#[test]
fn test_keyspace_concurrent_read_write_ref_bug_013() {
    // Keyspace uses fine-grained read-write locks allowing multiple threads
    // to query and insert across distinct and identical collections concurrently.
    let ks = Arc::new(Keyspace::new());
    let mut handles = Vec::new();

    // Spawn 10 concurrent threads, each inserting into a distinct collection
    for thread_id in 0..10 {
        let ks_clone = Arc::clone(&ks);
        handles.push(thread::spawn(move || {
            let col_name = format!("collection_{thread_id}");
            for item_id in 0..50 {
                let pt = Point::new(thread_id as f64 * 0.1, item_id as f64 * 0.1);
                ks_clone.set(
                    &col_name,
                    SpatialObject::new(format!("item_{item_id}"), GeometryKind::Point(pt)),
                );
            }
        }));
    }

    for h in handles {
        h.join().expect("thread join succeeded");
    }

    assert_eq!(ks.key_count(), 10);
    let now = SystemTime::now();

    // Spawn 10 reader threads running queries in parallel
    let mut reader_handles = Vec::new();
    for thread_id in 0..10 {
        let ks_clone = Arc::clone(&ks);
        reader_handles.push(thread::spawn(move || {
            let col_name = format!("collection_{thread_id}");
            let q = SpatialQuery::new(QueryTarget::Scan { desc: false }).with_limit(100);
            let res = ks_clone
                .execute(&col_name, &q, now)
                .expect("collection exists");
            assert_eq!(res.total_count, 50);
        }));
    }

    for h in reader_handles {
        h.join().expect("reader thread join succeeded");
    }
}

#[test]
fn test_keyspace_extended_methods_and_nested_properties() {
    let ks = Keyspace::new();
    let now = SystemTime::now();

    ks.set(
        "trucks",
        SpatialObject::new("t1", GeometryKind::Point(Point::new_3d(-122.4, 37.7, 50.0))),
    );
    ks.set(
        "trucks",
        SpatialObject::new(
            "t2",
            GeometryKind::Point(Point::new_3d(-122.5, 37.8, 100.0)),
        ),
    );

    assert_eq!(ks.count("trucks"), 2);
    assert!(ks.bounds("trucks").is_some());
    assert!(ks.bounds_3d("trucks").is_some());

    // fset / field / has_field
    assert!(ks.fset(
        "trucks",
        "t1",
        "speed",
        sarita_spatial::index::FieldValue::Number(65.0),
        now
    ));
    assert!(ks.has_field("trucks", "t1", "speed", now));
    assert_eq!(
        ks.field("trucks", "t1", "speed", now),
        Some(sarita_spatial::index::FieldValue::Number(65.0))
    );

    // nested properties
    assert!(ks.set_property(
        "trucks",
        "t1",
        "telemetry.battery.soc",
        sarita_spatial::index::FieldValue::Number(88.5),
        now
    ));
    assert_eq!(
        ks.property("trucks", "t1", "telemetry.battery.soc", now),
        Some(sarita_spatial::index::FieldValue::Number(88.5))
    );
    assert!(ks.delete_property("trucks", "t1", "telemetry.battery.soc", now));
    assert!(
        ks.property("trucks", "t1", "telemetry.battery.soc", now)
            .is_none()
    );

    // expire / ttl / persist
    assert!(ks.expire("trucks", "t1", std::time::Duration::from_secs(60), now));
    assert!(ks.ttl("trucks", "t1", now).unwrap_or(0.0) > 0.0);
    assert!(ks.persist("trucks", "t1", now));
    assert!(ks.ttl("trucks", "t1", now).is_none());

    // rename_collection & delete_objects_by_pattern
    assert!(ks.rename_collection("trucks", "fleet", true));
    assert!(!ks.exists("trucks"));
    assert_eq!(ks.count("fleet"), 2);
    assert_eq!(ks.delete_objects_by_pattern("fleet", "t1", now), 1);
    assert_eq!(ks.count("fleet"), 1);
}
