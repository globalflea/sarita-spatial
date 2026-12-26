// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Integration tests for geofence engine coordination and subscriptions.

#![cfg(feature = "async")]

use std::time::{Duration, SystemTime};

use sarita_spatial::core::spatial_query::{QueryTarget, SpatialQuery};
use sarita_spatial::geofence::{GeofenceDetect, GeofenceEngine, GeofenceFence};
use sarita_spatial::geometry::{Point, Polygon};
use sarita_spatial::index::{GeometryKind, SpatialObject};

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

#[tokio::test]
async fn test_hook_crud() {
    let engine = GeofenceEngine::new(100);
    assert_eq!(engine.hook_count(), 0);

    let query = SpatialQuery::new(QueryTarget::Within(GeometryKind::Polygon(test_polygon())));
    let fence1 = GeofenceFence::new("yard:1", "fleet", query.clone());
    let fence2 = GeofenceFence::new("yard:2", "fleet", query.clone());
    let fence3 = GeofenceFence::new("depot:1", "fleet", query);

    engine.set_hook(fence1);
    engine.set_hook(fence2);
    engine.set_hook(fence3);
    assert_eq!(engine.hook_count(), 3);

    let fetched = engine.get_hook("yard:1");
    assert!(fetched.is_some());
    assert_eq!(fetched.unwrap().id, "yard:1");

    // Pattern listing
    let yard_hooks = engine.list_hooks("yard:*");
    assert_eq!(yard_hooks.len(), 2);
    assert_eq!(
        yard_hooks.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
        vec!["yard:1", "yard:2"]
    );

    // Deletion
    assert!(engine.del_hook("depot:1"));
    assert_eq!(engine.hook_count(), 2);
    assert!(!engine.del_hook("ghost"));

    // Clear
    engine.clear();
    assert_eq!(engine.hook_count(), 0);
}

#[tokio::test]
async fn test_hook_expiration() {
    let engine = GeofenceEngine::new(100);
    let query = SpatialQuery::new(QueryTarget::Within(GeometryKind::Polygon(test_polygon())));

    let expired_fence = GeofenceFence::new("expired_hook", "fleet", query)
        .with_expires_at(Some(SystemTime::now() - Duration::from_secs(10)));
    engine.set_hook(expired_fence);
    assert_eq!(engine.hook_count(), 1);

    let inside = SpatialObject::new("t1", GeometryKind::Point(Point::new(-111.5, 33.5)));
    let events = engine.evaluate("set", "fleet", None, Some(&inside), None, SystemTime::now());

    // Expired hook should not emit and should be purged
    assert!(events.is_empty());
    assert_eq!(engine.hook_count(), 0);
}

#[tokio::test]
async fn test_live_streaming_subscription() {
    let engine = GeofenceEngine::new(100);
    let query = SpatialQuery::new(QueryTarget::Within(GeometryKind::Polygon(test_polygon())));
    let fence = GeofenceFence::new("sub_hook", "fleet", query);

    let (sub_id, mut rx) = engine.subscribe(fence, None);
    assert_eq!(engine.subscriber_count(), 1);

    let outside = SpatialObject::new("t1", GeometryKind::Point(Point::new(-113.0, 33.5)));
    let inside = SpatialObject::new("t1", GeometryKind::Point(Point::new(-111.5, 33.5)));

    let events = engine.evaluate(
        "set",
        "fleet",
        Some(&outside),
        Some(&inside),
        None,
        SystemTime::now(),
    );
    assert_eq!(events.len(), 1);

    // Stream should receive the event
    let streamed = rx.recv().await;
    assert!(streamed.is_some());
    let ev = streamed.unwrap();
    assert_eq!(ev.detect, GeofenceDetect::Enter);
    assert_eq!(ev.id, "t1");

    // Unsubscribe
    engine.unsubscribe(&sub_id);
    assert_eq!(engine.subscriber_count(), 0);
}

#[tokio::test]
async fn test_ref_bug_023_previous_object_in_to_json() {
    let outside = SpatialObject::new("t1", GeometryKind::Point(Point::new(-113.0, 33.5)));
    let inside = SpatialObject::new("t1", GeometryKind::Point(Point::new(-111.5, 33.5)));

    let query = SpatialQuery::new(QueryTarget::Within(GeometryKind::Polygon(test_polygon())));
    let fence = GeofenceFence::new("f1", "fleet", query);

    let engine = GeofenceEngine::new(100);
    engine.set_hook(fence);

    let events = engine.evaluate(
        "set",
        "fleet",
        Some(&outside),
        Some(&inside),
        None,
        SystemTime::now(),
    );
    assert_eq!(events.len(), 1);

    // In Swift reference, toJSON() completely omitted previous_object!
    // In Rust, to_json() must contain previous_object when present
    let json_str = events[0].to_json();
    assert!(
        json_str.contains("\"previous_object\":"),
        "JSON missing previous_object: {json_str}"
    );
}

#[tokio::test]
async fn test_ref_bug_024_replay_cross_contamination() {
    let engine = GeofenceEngine::new(100);
    let t0 = SystemTime::now() - Duration::from_secs(1);

    // Fence 1 in Area A
    let poly_a = Polygon::new(
        vec![
            Point::new(0.0, 0.0),
            Point::new(1.0, 0.0),
            Point::new(1.0, 1.0),
            Point::new(0.0, 1.0),
            Point::new(0.0, 0.0),
        ],
        vec![],
    )
    .expect("valid poly A");
    let mut fence_a = GeofenceFence::new(
        "area_a",
        "fleet",
        SpatialQuery::new(QueryTarget::Within(GeometryKind::Polygon(poly_a))),
    );
    fence_a.detects = [GeofenceDetect::Enter, GeofenceDetect::Exit]
        .into_iter()
        .collect();

    // Fence 2 in Area B
    let poly_b = Polygon::new(
        vec![
            Point::new(10.0, 10.0),
            Point::new(11.0, 10.0),
            Point::new(11.0, 11.0),
            Point::new(10.0, 11.0),
            Point::new(10.0, 10.0),
        ],
        vec![],
    )
    .expect("valid poly B");
    let mut fence_b = GeofenceFence::new(
        "area_b",
        "fleet",
        SpatialQuery::new(QueryTarget::Within(GeometryKind::Polygon(poly_b))),
    );
    fence_b.detects = [GeofenceDetect::Enter, GeofenceDetect::Exit]
        .into_iter()
        .collect();

    engine.set_hook(fence_a.clone());
    engine.set_hook(fence_b.clone());

    // Generate mutation in Area A (Enter) and then move outside Area A (Exit)
    let obj_a_in = SpatialObject::new("truck_a", GeometryKind::Point(Point::new(0.5, 0.5)));
    engine.evaluate(
        "set",
        "fleet",
        None,
        Some(&obj_a_in),
        None,
        SystemTime::now(),
    );
    let obj_a_out = SpatialObject::new("truck_a", GeometryKind::Point(Point::new(5.0, 5.0)));
    engine.evaluate(
        "set",
        "fleet",
        Some(&obj_a_in),
        Some(&obj_a_out),
        None,
        SystemTime::now(),
    );

    // Generate mutation in Area B
    let obj_b = SpatialObject::new("truck_b", GeometryKind::Point(Point::new(10.5, 10.5)));
    engine.evaluate("set", "fleet", None, Some(&obj_b), None, SystemTime::now());

    // Total history has 3 events (truck_a Enter, truck_a Exit, truck_b Enter)
    assert_eq!(engine.history_count(), 3);

    // Replay for Fence A: must return BOTH Enter AND Exit for truck_a, and NOT truck_b!
    let replay_a = engine.historical_events(t0, Some(&fence_a));
    assert_eq!(replay_a.len(), 2);
    assert_eq!(replay_a[0].id, "truck_a");
    assert_eq!(replay_a[0].detect, GeofenceDetect::Enter);
    assert_eq!(replay_a[1].id, "truck_a");
    assert_eq!(replay_a[1].detect, GeofenceDetect::Exit);

    // Subscriber reconnecting on Area A must also receive both Enter and Exit via spatial replay
    let mut sub_fence_a = fence_a.clone();
    sub_fence_a.id = "sub_reconnect_1".to_string();
    let replay_sub_a = engine.historical_events(t0, Some(&sub_fence_a));
    assert_eq!(replay_sub_a.len(), 2);
    assert_eq!(replay_sub_a[1].detect, GeofenceDetect::Exit);

    let replay_b = engine.historical_events(t0, Some(&fence_b));
    assert_eq!(replay_b.len(), 1);
    assert_eq!(replay_b[0].id, "truck_b");
}
