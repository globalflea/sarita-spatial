// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! REST API endpoints for keyspace operations, object management, and spatial queries.

use std::time::SystemTime;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::core::Keyspace;
use crate::geometry::{Point, SpatialGeometry};
use crate::index::{FieldMap, GeometryKind, SpatialObject};
use crate::server::app::AppState;
use crate::server::command::{Command, OutputFormat};
use crate::server::executor::ExecutionResult;
use crate::server::resp::RespParser;

/// Request payload for creating or updating a spatial object.
#[derive(Debug, Deserialize)]
pub struct SetObjectRequest {
    /// Object identifier.
    pub id: String,
    /// Latitude (if point).
    pub lat: Option<f64>,
    /// Longitude (if point).
    pub lon: Option<f64>,
    /// Altitude / elevation (if 3D point).
    pub z: Option<f64>,
    /// Secondary metadata fields.
    pub fields: Option<FieldMap>,
}

/// Request payload for executing a spatial query via command line or argument tokens.
#[derive(Debug, Deserialize)]
pub struct QueryApiRequest {
    /// Command line string (e.g. `NEARBY fleet POINT 33.4 -112.0 5000`).
    pub command: Option<String>,
    /// Or token array (e.g. `["NEARBY", "fleet", "POINT", "33.4", "-112.0", "5000"]`).
    pub args: Option<Vec<String>>,
}

/// `GET /keys`
///
/// Returns all collection names matching an optional wildcard.
pub async fn list_keys(State(state): State<AppState>) -> Json<Value> {
    let keys = state.keyspace.keys("*");
    Json(json!({ "ok": true, "keys": keys }))
}

/// `GET /collections/{key}/objects/{id}`
///
/// Retrieves an object by collection key and ID.
pub async fn get_object(
    State(state): State<AppState>,
    Path((key, id)): Path<(String, String)>,
) -> Response {
    match state.keyspace.get(&key, &id, SystemTime::now()) {
        Some(obj) => Json(json!({
            "ok": true,
            "id": obj.id,
            "geometry": obj.geometry.to_geo_json(),
            "fields": obj.fields
        }))
        .into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Object not found" })),
        )
            .into_response(),
    }
}

/// `POST /collections/{key}/objects`
///
/// Inserts or updates a spatial object.
pub async fn set_object(
    State(state): State<AppState>,
    Path(key): Path<String>,
    Json(payload): Json<SetObjectRequest>,
) -> Response {
    let (Some(lat), Some(lon)) = (payload.lat, payload.lon) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "lat and lon are required" })),
        )
            .into_response();
    };

    let mut pt = Point::new(lon, lat);
    pt.z = payload.z;
    let mut obj = SpatialObject::new(payload.id.clone(), GeometryKind::Point(pt));
    if let Some(f) = payload.fields {
        obj.fields = f;
    }

    let prev = state.keyspace.set(&key, obj.clone());
    let target_col = state
        .geofence
        .roaming_target_key(&key)
        .and_then(|tk| state.keyspace.collection_snapshot(&tk));
    state.geofence.evaluate(
        "set",
        &key,
        prev.as_ref(),
        Some(&obj),
        target_col.as_ref(),
        SystemTime::now(),
    );

    (
        StatusCode::OK,
        Json(json!({ "ok": true, "id": payload.id })),
    )
        .into_response()
}

/// `DELETE /collections/{key}/objects/{id}`
///
/// Deletes a spatial object by key and ID.
pub async fn delete_object(
    State(state): State<AppState>,
    Path((key, id)): Path<(String, String)>,
) -> Response {
    let prev = state.keyspace.delete(&key, &id);
    if let Some(ref obj) = prev {
        state
            .geofence
            .evaluate("del", &key, Some(obj), None, None, SystemTime::now());
        Json(json!({ "ok": true, "deleted": 1 })).into_response()
    } else {
        (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Object not found" })),
        )
            .into_response()
    }
}

/// `DELETE /collections/{key}`
///
/// Drops an entire collection.
pub async fn drop_collection(State(state): State<AppState>, Path(key): Path<String>) -> Response {
    let dropped = Keyspace::drop(&state.keyspace, &key);
    if dropped {
        state
            .geofence
            .evaluate("drop", &key, None, None, None, SystemTime::now());
        Json(json!({ "ok": true })).into_response()
    } else {
        (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Collection not found" })),
        )
            .into_response()
    }
}

/// `POST /query`
///
/// Executes a spatial query command and returns structured results.
pub async fn execute_query(
    State(state): State<AppState>,
    Json(payload): Json<QueryApiRequest>,
) -> Response {
    let tokens = if let Some(ref cmd_str) = payload.command {
        RespParser::tokenize_line(cmd_str)
    } else if let Some(args) = payload.args {
        args
    } else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "command string or args array required" })),
        )
            .into_response();
    };

    let cmd = match Command::parse(&tokens) {
        Ok(c) => c,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "error": e.to_string() })),
            )
                .into_response();
        }
    };

    match cmd {
        Command::Query {
            key,
            query,
            is_fence,
            ..
        } => {
            if is_fence {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({
                        "ok": false,
                        "error": "FENCE live streaming requires WebSocket endpoint /ws/geofence"
                    })),
                )
                    .into_response();
            }
            let res = state.keyspace.execute(&key, &query, SystemTime::now());
            let (count, cursor, items) = match res {
                Some(result) => {
                    let its: Vec<Value> = result
                        .items
                        .iter()
                        .map(|item| {
                            let obj_val = serde_json::from_str::<Value>(&item.object.to_geojson())
                                .unwrap_or_else(|_| Value::String(item.object.to_geojson()));
                            json!({
                                "id": item.object.id,
                                "object": obj_val,
                                "distance": item.distance,
                                "fields": item.fields,
                            })
                        })
                        .collect();
                    (result.total_count, result.next_cursor, its)
                }
                None => (0, 0, Vec::new()),
            };
            Json(json!({
                "ok": true,
                "count": count,
                "cursor": cursor,
                "items": items
            }))
            .into_response()
        }
        other => match state.executor.execute(other, OutputFormat::Json) {
            Ok(ExecutionResult::Response(resp)) => {
                let bytes = resp.to_bytes();
                let json_val = serde_json::from_slice::<Value>(&bytes).unwrap_or_else(
                    |_| json!({ "ok": true, "raw": String::from_utf8_lossy(&bytes) }),
                );
                Json(json_val).into_response()
            }
            Ok(ExecutionResult::FenceSubscription { .. }) => (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "ok": false,
                    "error": "FENCE live streaming requires WebSocket endpoint /ws/geofence"
                })),
            )
                .into_response(),
            Err(e) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "ok": false, "error": e.to_string() })),
            )
                .into_response(),
        },
    }
}
