// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Integration tests for mobile-to-mobile roaming proximity tracking.

use std::time::SystemTime;

use sarita_spatial::core::collection::Collection;
use sarita_spatial::core::spatial_query::{QueryTarget, SpatialQuery};
use sarita_spatial::geofence::{
    GeofenceDetect, GeofenceFence, RoamingConfig, RoamingTracker, RoamingTracker3D,
};
use sarita_spatial::geometry::Point;
use sarita_spatial::index::{GeometryKind, SpatialObject};

#[test]
fn test_roaming_2d_enter_exit() {
    let mut target_col = Collection::new();
    let yard = SpatialObject::new("w1", GeometryKind::Point(Point::new(0.0, 0.0)));
    target_col.set(yard);

    let roaming = RoamingConfig::new("yards", "w*", 1000.0);
    let query = SpatialQuery::new(QueryTarget::Scan { desc: false });
    let fence = GeofenceFence::new("roam1", "trucks", query).with_roaming(roaming);

    let now = SystemTime::now();

    // Truck far away (5000m)
    let truck_far = SpatialObject::new("t1", GeometryKind::Point(Point::new(0.05, 0.0)));
    // Truck close (500m)
    let truck_near = SpatialObject::new("t1", GeometryKind::Point(Point::new(0.003, 0.0)));

    // Approach yard: enter event
    let events = RoamingTracker::evaluate(
        &fence,
        "set",
        Some(&truck_far),
        Some(&truck_near),
        Some(&target_col),
        now,
    );
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].detect, GeofenceDetect::Enter);
    assert_eq!(events[0].id, "t1");
    assert!(events[0].nearby_object.is_some());
    assert_eq!(events[0].nearby_object.as_ref().unwrap().id, "w1");

    // Move away: exit event
    let exit_events = RoamingTracker::evaluate(
        &fence,
        "set",
        Some(&truck_near),
        Some(&truck_far),
        Some(&target_col),
        now,
    );
    assert_eq!(exit_events.len(), 1);
    assert_eq!(exit_events[0].detect, GeofenceDetect::Exit);
}

#[test]
fn test_roaming_3d_vertical_separation() {
    let mut target_col = Collection::new();
    // Target drone hovering at (0, 0, 50m)
    let drone_target = SpatialObject::new(
        "drone_target",
        GeometryKind::Point(Point::new_3d(0.0, 0.0, 50.0)),
    );
    target_col.set(drone_target);

    // Roaming proximity threshold: 30 meters 3D separation
    let roaming = RoamingConfig::new("targets", "*", 30.0);
    let query = SpatialQuery::new(QueryTarget::Scan { desc: false });
    let fence = GeofenceFence::new("tcas1", "patrol", query).with_roaming(roaming);

    let now = SystemTime::now();

    // Patrol drone hovering directly above at 150m (horizontal 0m, vertical separation 100m > 30m)
    let patrol_high = SpatialObject::new("p1", GeometryKind::Point(Point::new_3d(0.0, 0.0, 150.0)));
    // Patrol drone descending to 65m (horizontal 0m, vertical separation 15m <= 30m)
    let patrol_close = SpatialObject::new("p1", GeometryKind::Point(Point::new_3d(0.0, 0.0, 65.0)));

    let events = RoamingTracker3D::evaluate(
        &fence,
        "set",
        Some(&patrol_high),
        Some(&patrol_close),
        Some(&target_col),
        now,
    );
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].detect, GeofenceDetect::Enter);
    assert!(events[0].distance.is_some());
    let dist = events[0].distance.unwrap();
    assert!((dist - 15.0).abs() < 1e-3);
}
