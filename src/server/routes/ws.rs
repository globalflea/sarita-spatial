// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Axum WebSocket streaming endpoint for real-time geofence subscriptions and commands.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::response::Response;
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::core::spatial_query::{QueryTarget, SpatialQuery};
use crate::geofence::{GeofenceDetect, GeofenceFence};
use crate::geometry::Point;
use crate::index::{GeometryKind, SpatialObject};
use crate::server::app::AppState;
use crate::server::session::SubscriptionGuard;

static WS_SESSION_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Maximum raw inbound WebSocket frame byte size to prevent resource exhaustion.
pub const MAX_FRAME_BYTES: usize = 65_536;

/// Maximum allowable payload keys or array elements per inbound frame.
pub const MAX_PAYLOAD_KEYS: usize = 256;

/// Maximum allowable string length per inbound field value.
pub const MAX_STRING_LENGTH: usize = 32_768;

/// Query parameters for WebSocket connection.
#[derive(Debug, Deserialize)]
pub struct WsParams {
    /// Optional hook filter ID.
    pub hook: Option<String>,
}

/// `GET /ws/geofence` and `GET /ws`
///
/// Upgrades HTTP connection to a real-time geofencing WebSocket stream.
pub async fn ws_geofence_handler(
    ws: WebSocketUpgrade,
    Query(params): Query<WsParams>,
    State(state): State<AppState>,
) -> Response {
    ws.on_upgrade(move |socket| handle_websocket_session(socket, state, params.hook))
}

async fn handle_websocket_session(socket: WebSocket, state: AppState, hook_filter: Option<String>) {
    let (mut sender, mut receiver) = socket.split();

    let fence = if let Some(ref h) = hook_filter {
        if let Some(existing) = state.geofence.get_hook(h) {
            existing
        } else {
            GeofenceFence::new(
                h.clone(),
                "*",
                SpatialQuery::new(QueryTarget::Scan { desc: false }),
            )
            .with_detects(GeofenceDetect::all())
        }
    } else {
        let session_id = format!("ws_{}", WS_SESSION_COUNTER.fetch_add(1, Ordering::Relaxed));
        GeofenceFence::new(
            session_id,
            "*",
            SpatialQuery::new(QueryTarget::Scan { desc: false }),
        )
        .with_detects(GeofenceDetect::all())
    };

    let (sub_id, mut rx) = state.geofence.subscribe(fence, None);
    let _guard = SubscriptionGuard::new(sub_id.clone(), Arc::clone(&state.geofence));

    // Send initial connection ACK frame
    let welcome = json!({
        "type": "connected",
        "subId": sub_id,
        "hook": hook_filter
    })
    .to_string();

    if sender.send(Message::Text(welcome.into())).await.is_err() {
        return; // Client disconnected immediately
    }

    loop {
        tokio::select! {
            // Outbound Geofence Event Egress
            Some(event) = rx.recv() => {
                let text = event.to_json();
                if sender.send(Message::Text(text.into())).await.is_err() {
                    break; // Connection closed - exit loop, dropping _guard
                }
            }

            // Inbound Client Commands
            inbound = receiver.next() => {
                let Some(msg_res) = inbound else {
                    break; // Client closed connection
                };
                let Ok(msg) = msg_res else {
                    break; // Transport error
                };

                match msg {
                    Message::Text(text) => {
                        let resp = process_inbound_frame(&text, &state);
                        if sender.send(Message::Text(resp.into())).await.is_err() {
                            break;
                        }
                    }
                    Message::Ping(payload) => {
                        if sender.send(Message::Pong(payload)).await.is_err() {
                            break;
                        }
                    }
                    Message::Close(_) => {
                        break;
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Processes an inbound frame and validates security bounds.
#[must_use]
pub fn process_inbound_frame(text: &str, state: &AppState) -> String {
    if text.len() > MAX_FRAME_BYTES {
        return json!({
            "type": "error",
            "message": format!("Frame exceeds maximum allowed size ({MAX_FRAME_BYTES} bytes)")
        })
        .to_string();
    }

    let Ok(json_val) = serde_json::from_str::<Value>(text) else {
        return json!({"type": "error", "message": "Invalid JSON frame"}).to_string();
    };

    if let Err(err_msg) = validate_payload_bounds(&json_val) {
        return json!({"type": "error", "message": err_msg}).to_string();
    }

    let action = json_val["action"].as_str().unwrap_or("ping");
    match action {
        "ping" => {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_millis());
            json!({"type": "pong", "timestamp": now}).to_string()
        }
        "set" => {
            let (Some(key), Some(id)) = (json_val["key"].as_str(), json_val["id"].as_str()) else {
                return json!({"type": "error", "message": "Missing key or id"}).to_string();
            };

            let lat = json_val["lat"].as_f64();
            let lon = json_val["lon"].as_f64();
            let z = json_val["z"].as_f64().or_else(|| json_val["alt"].as_f64());

            let geom = match (lat, lon) {
                (Some(la), Some(lo)) => {
                    let mut p = Point::new(lo, la);
                    p.z = z;
                    GeometryKind::Point(p)
                }
                _ => return json!({"type": "error", "message": "Missing valid lat and lon coordinates"}).to_string(),
            };

            let obj = SpatialObject::new(id.to_string(), geom);
            let prev = state.keyspace.set(key, obj.clone());
            let target_col = state
                .geofence
                .roaming_target_key(key)
                .and_then(|tk| state.keyspace.collection_snapshot(&tk));
            state.geofence.evaluate(
                "set",
                key,
                prev.as_ref(),
                Some(&obj),
                target_col.as_ref(),
                SystemTime::now(),
            );

            json!({"type": "ack", "status": "set", "key": key, "id": id}).to_string()
        }
        other => {
            json!({"type": "error", "message": format!("Unknown action: {other}")}).to_string()
        }
    }
}

/// Enforces recursive bounds on object key count, array length, and string length.
///
/// # Errors
/// Returns an error message if the payload exceeds allowable key count, array length, or string length bounds.
pub fn validate_payload_bounds(payload: &Value) -> Result<(), String> {
    validate_value_bounds(None, payload, 0)
}

fn validate_value_bounds(
    key_ctx: Option<&str>,
    payload: &Value,
    depth: usize,
) -> Result<(), String> {
    if depth > 16 {
        return Err("Payload exceeds maximum nesting depth (16)".to_string());
    }
    match payload {
        Value::Object(obj) => {
            if obj.len() > MAX_PAYLOAD_KEYS {
                return Err(format!(
                    "Payload exceeds maximum allowed keys ({MAX_PAYLOAD_KEYS})"
                ));
            }
            for (k, v) in obj {
                if k.len() > MAX_STRING_LENGTH {
                    return Err(format!(
                        "Object key exceeds max length ({MAX_STRING_LENGTH})"
                    ));
                }
                validate_value_bounds(Some(k.as_str()), v, depth + 1)?;
            }
        }
        Value::Array(arr) => {
            if arr.len() > MAX_PAYLOAD_KEYS {
                return Err(format!(
                    "Array exceeds maximum allowed elements ({MAX_PAYLOAD_KEYS})"
                ));
            }
            for v in arr {
                validate_value_bounds(key_ctx, v, depth + 1)?;
            }
        }
        Value::String(s) if s.len() > MAX_STRING_LENGTH => {
            let k = key_ctx.unwrap_or("value");
            return Err(format!(
                "String value for key '{k}' exceeds max length ({MAX_STRING_LENGTH})"
            ));
        }
        _ => {}
    }
    Ok(())
}
