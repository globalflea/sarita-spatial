// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Comprehensive integration tests for Axum HTTP/REST endpoints and WebSocket security defense.

#![cfg(feature = "server")]

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use sarita_spatial::core::Keyspace;
use sarita_spatial::geofence::GeofenceEngine;
use sarita_spatial::server::app::{AppState, create_router};
use sarita_spatial::server::routes::ws::{process_inbound_frame, validate_payload_bounds};
use serde_json::{Value, json};
use tower::ServiceExt;

#[tokio::test]
async fn test_axum_rest_crud_and_query_endpoints() {
    let keyspace = Arc::new(Keyspace::new());
    let geofence = Arc::new(GeofenceEngine::new(100));
    let state = AppState::new(keyspace, geofence);
    let app = create_router(state.clone());

    // 1. GET /healthz
    let req = Request::builder()
        .uri("/healthz")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body_bytes = res.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&body_bytes).unwrap();
    assert_eq!(body["status"], "ok");

    // 2. GET /metrics
    let req = Request::builder()
        .uri("/metrics")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body_bytes = res.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&body_bytes).unwrap();
    assert_eq!(body["collections"], 0);

    // 3. POST /collections/fleet/objects
    let set_payload = json!({
        "id": "truck1",
        "lat": 33.4,
        "lon": -112.0,
        "fields": { "speed": 55.0 }
    });
    let req = Request::builder()
        .method("POST")
        .uri("/collections/fleet/objects")
        .header("content-type", "application/json")
        .body(Body::from(set_payload.to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 4. GET /collections/fleet/objects/truck1
    let req = Request::builder()
        .uri("/collections/fleet/objects/truck1")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body_bytes = res.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&body_bytes).unwrap();
    assert_eq!(body["id"], "truck1");

    // 5. GET /keys
    let req = Request::builder().uri("/keys").body(Body::empty()).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let body_bytes = res.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&body_bytes).unwrap();
    let keys = body["keys"].as_array().unwrap();
    assert_eq!(keys.len(), 1);
    assert_eq!(keys[0], "fleet");

    // 6. POST /query
    let query_payload = json!({
        "command": "NEARBY fleet POINT 33.4 -112.0 5000"
    });
    let req = Request::builder()
        .method("POST")
        .uri("/query")
        .header("content-type", "application/json")
        .body(Body::from(query_payload.to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body_bytes = res.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&body_bytes).unwrap();
    assert!(body["ok"].as_bool().unwrap());
    let items = body["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);

    // 7. DELETE /collections/fleet/objects/truck1
    let req = Request::builder()
        .method("DELETE")
        .uri("/collections/fleet/objects/truck1")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 8. DELETE /collections/fleet
    let req = Request::builder()
        .method("DELETE")
        .uri("/collections/fleet")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    assert_eq!(state.keyspace.key_count(), 0);
}

#[tokio::test]
async fn test_axum_ws_frame_processing_and_ref_bug_027_bounds() {
    let keyspace = Arc::new(Keyspace::new());
    let geofence = Arc::new(GeofenceEngine::new(100));
    let state = AppState::new(keyspace, Arc::clone(&geofence));

    // 1. Inbound ping frame
    let ping_json = json!({"action": "ping"}).to_string();
    let pong_resp = process_inbound_frame(&ping_json, &state);
    let pong_val: Value = serde_json::from_str(&pong_resp).unwrap();
    assert_eq!(pong_val["type"], "pong");

    // 2. Inbound set frame
    let set_json = json!({
        "action": "set",
        "key": "fleet",
        "id": "drone01",
        "lat": 37.7749,
        "lon": -122.4194
    })
    .to_string();
    let set_resp = process_inbound_frame(&set_json, &state);
    let set_val: Value = serde_json::from_str(&set_resp).unwrap();
    assert_eq!(set_val["type"], "ack");
    assert_eq!(set_val["status"], "set");
    assert_eq!(set_val["id"], "drone01");

    // Verify object was indexed
    assert!(state.keyspace.exists("fleet"));

    // 3. Excessive object keys (> 256 keys)
    let mut large_map = serde_json::Map::new();
    large_map.insert("action".into(), json!("ping"));
    for i in 0..300 {
        large_map.insert(format!("prop_{i}"), json!("test"));
    }
    let res = validate_payload_bounds(&Value::Object(large_map));
    assert!(res.is_err());
    assert!(
        res.unwrap_err()
            .contains("Payload exceeds maximum allowed keys")
    );

    // 4. Excessive string length (> 32,768 bytes)
    let huge_str = "A".repeat(40_000);
    let mut str_map = serde_json::Map::new();
    str_map.insert("data".into(), json!(huge_str));
    let res = validate_payload_bounds(&Value::Object(str_map));
    assert!(res.is_err());
    assert!(res.unwrap_err().contains("exceeds max length"));
}

#[tokio::test]
async fn test_s2cell_refusal_reaches_the_http_client() {
    let state = AppState::new(Arc::new(Keyspace::new()), Arc::new(GeofenceEngine::new(10)));
    let command = "WITHIN fleet BOUNDS 0 0 10 10 S2CELL 10";
    let request = Request::post("/query")
        .header("content-type", "application/json")
        .body(Body::from(json!({ "command": command }).to_string()))
        .unwrap();
    let response = create_router(state).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body: Value =
        serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(
        body,
        json!({ "ok": false, "error": "Protocol error: S2CELL is not supported" })
    );
}
