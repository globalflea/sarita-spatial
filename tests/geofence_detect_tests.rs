// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Integration tests for geofence detect event types and parsing.

use sarita_spatial::geofence::GeofenceDetect;
use std::collections::HashSet;

#[test]
fn test_raw_values_and_descriptions() {
    assert_eq!(GeofenceDetect::Enter.as_str(), "enter");
    assert_eq!(GeofenceDetect::Exit.as_str(), "exit");
    assert_eq!(GeofenceDetect::Inside.as_str(), "inside");
    assert_eq!(GeofenceDetect::Outside.as_str(), "outside");
    assert_eq!(GeofenceDetect::Cross.as_str(), "cross");

    assert_eq!(format!("{}", GeofenceDetect::Enter), "enter");
    assert_eq!(format!("{}", GeofenceDetect::Exit), "exit");
    assert_eq!(format!("{}", GeofenceDetect::Inside), "inside");
    assert_eq!(format!("{}", GeofenceDetect::Outside), "outside");
    assert_eq!(format!("{}", GeofenceDetect::Cross), "cross");
}

#[test]
fn test_all_cases() {
    let all = GeofenceDetect::all();
    assert_eq!(all.len(), 5);
    assert!(all.contains(&GeofenceDetect::Enter));
    assert!(all.contains(&GeofenceDetect::Exit));
    assert!(all.contains(&GeofenceDetect::Inside));
    assert!(all.contains(&GeofenceDetect::Outside));
    assert!(all.contains(&GeofenceDetect::Cross));
}

#[test]
fn test_parse() {
    let s1 = GeofenceDetect::parse("enter,exit");
    assert_eq!(s1.len(), 2);
    assert!(s1.contains(&GeofenceDetect::Enter));
    assert!(s1.contains(&GeofenceDetect::Exit));

    let s2 = GeofenceDetect::parse("enter  inside cross");
    assert_eq!(s2.len(), 3);
    assert!(s2.contains(&GeofenceDetect::Enter));
    assert!(s2.contains(&GeofenceDetect::Inside));
    assert!(s2.contains(&GeofenceDetect::Cross));

    let s3 = GeofenceDetect::parse("ENTER, Exit, Outside, invalid_token");
    assert_eq!(s3.len(), 3);
    assert!(s3.contains(&GeofenceDetect::Enter));
    assert!(s3.contains(&GeofenceDetect::Exit));
    assert!(s3.contains(&GeofenceDetect::Outside));

    let s4 = GeofenceDetect::parse("");
    assert!(s4.is_empty());
}

#[test]
fn test_codable_json() {
    let list = [
        GeofenceDetect::Enter,
        GeofenceDetect::Exit,
        GeofenceDetect::Inside,
        GeofenceDetect::Outside,
        GeofenceDetect::Cross,
    ];

    for d in list {
        let json = serde_json::to_string(&d).expect("serialization failed");
        let decoded: GeofenceDetect = serde_json::from_str(&json).expect("deserialization failed");
        assert_eq!(decoded, d);
    }
}

#[test]
fn test_hashable_and_equatable() {
    let mut set: HashSet<GeofenceDetect> = HashSet::new();
    set.insert(GeofenceDetect::Enter);
    set.insert(GeofenceDetect::Enter);
    set.insert(GeofenceDetect::Exit);
    assert_eq!(set.len(), 2);
    assert!(set.contains(&GeofenceDetect::Enter));
    assert!(set.contains(&GeofenceDetect::Exit));
    assert!(!set.contains(&GeofenceDetect::Cross));
}
