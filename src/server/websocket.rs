// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Bidirectional WebSocket session handler for real-time geofence event streaming.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value as JsonValue, json};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;

use super::command::{Command, OutputFormat};
use super::executor::CommandExecutor;
use super::routes::ws::{MAX_FRAME_BYTES, validate_payload_bounds};
use super::session::SubscriptionGuard;
use crate::core::spatial_query::{QueryTarget, SpatialQuery};
use crate::error::SpatialError;
use crate::geofence::{GeofenceDetect, GeofenceFence};
use crate::geometry::{Point, Rect};
use crate::index::{FieldMap, GeometryKind};

static WS_SESSION_COUNTER: AtomicU64 = AtomicU64::new(1);

/// WebSocket connection handler providing real-time geofence subscriptions.
pub struct WebSocketHandler {
    executor: CommandExecutor,
}

impl WebSocketHandler {
    /// Creates a new `WebSocketHandler`.
    #[must_use]
    pub fn new(executor: CommandExecutor) -> Self {
        Self { executor }
    }

    /// Handles a connected WebSocket session with concurrent event egress and command ingress.
    ///
    /// Employs `SubscriptionGuard`, guaranteeing
    /// that abrupt disconnects and I/O errors immediately unsubscribe with zero leaks.
    ///
    /// # Errors
    /// Returns `SpatialError` if underlying WebSocket protocol or I/O encounters an error.
    pub async fn handle_session<S>(
        &self,
        mut ws_stream: WebSocketStream<S>,
        hook_filter: Option<String>,
    ) -> Result<(), SpatialError>
    where
        S: AsyncRead + AsyncWrite + Unpin,
    {
        let fence = if let Some(ref h) = hook_filter {
            if let Some(existing) = self.executor.geofence.get_hook(h) {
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

        let (sub_id, mut receiver) = self.executor.geofence.subscribe(fence, None);
        let _guard = SubscriptionGuard::new(sub_id.clone(), Arc::clone(&self.executor.geofence));

        // Initial connection ACK frame
        let welcome = json!({
            "type": "connected",
            "subId": sub_id,
            "hook": hook_filter
        });
        if ws_stream
            .send(Message::Text(welcome.to_string().into()))
            .await
            .is_err()
        {
            return Ok(()); // Client disconnected before welcome
        }

        loop {
            tokio::select! {
                // Outbound Geofence Event Egress
                Some(event) = receiver.recv() => {
                    let text = event.to_json();
                    if ws_stream.send(Message::Text(text.into())).await.is_err() {
                        break; // Connection broken, exit and drop _guard
                    }
                }

                // Inbound Client Commands
                msg = ws_stream.next() => {
                    let Some(msg_result) = msg else {
                        break; // Stream ended (client closed)
                    };
                    let Ok(message) = msg_result else {
                        break; // WebSocket error
                    };

                    match message {
                        Message::Text(text) => {
                            if let Err(_e) = self.handle_inbound_frame(&text, &mut ws_stream).await {
                                break;
                            }
                        }
                        Message::Ping(payload) => {
                            let _ = ws_stream.send(Message::Pong(payload)).await;
                        }
                        Message::Close(_) => {
                            break;
                        }
                        _ => {}
                    }
                }
            }
        }

        Ok(())
    }

    async fn handle_inbound_frame<S>(
        &self,
        text: &str,
        ws_stream: &mut WebSocketStream<S>,
    ) -> Result<(), SpatialError>
    where
        S: AsyncRead + AsyncWrite + Unpin,
    {
        if text.len() > MAX_FRAME_BYTES {
            let err = json!({
                "type": "error",
                "message": format!("Frame exceeds maximum allowed size ({MAX_FRAME_BYTES} bytes)")
            });
            let _ = ws_stream.send(Message::Text(err.to_string().into())).await;
            return Ok(());
        }

        let Ok(json_val) = serde_json::from_str::<JsonValue>(text) else {
            let err = json!({"type": "error", "message": "Invalid JSON frame"});
            let _ = ws_stream.send(Message::Text(err.to_string().into())).await;
            return Ok(());
        };

        if let Err(err_msg) = validate_payload_bounds(&json_val) {
            let err = json!({"type": "error", "message": err_msg});
            let _ = ws_stream.send(Message::Text(err.to_string().into())).await;
            return Ok(());
        }

        let action = json_val["action"].as_str().unwrap_or("ping");
        match action {
            "ping" => {
                let now = SystemTime::now()
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis());
                let pong = json!({"type": "pong", "timestamp": now});
                let _ = ws_stream.send(Message::Text(pong.to_string().into())).await;
            }
            "set" => {
                let Some(key) = json_val["key"].as_str() else {
                    let err = json!({"type": "error", "message": "Missing key"});
                    let _ = ws_stream.send(Message::Text(err.to_string().into())).await;
                    return Ok(());
                };
                let Some(id) = json_val["id"].as_str() else {
                    let err = json!({"type": "error", "message": "Missing id"});
                    let _ = ws_stream.send(Message::Text(err.to_string().into())).await;
                    return Ok(());
                };

                let geom = if let (Some(lat), Some(lon)) =
                    (json_val["lat"].as_f64(), json_val["lon"].as_f64())
                {
                    let alt = json_val["z"].as_f64().or_else(|| json_val["alt"].as_f64());
                    let mut pt = Point::new(lon, lat);
                    pt.z = alt;
                    GeometryKind::Point(pt)
                } else if let Some(bounds) = json_val["bounds"].as_array() {
                    if bounds.len() >= 4 {
                        let min_x = bounds[0].as_f64().unwrap_or(0.0);
                        let min_y = bounds[1].as_f64().unwrap_or(0.0);
                        let max_x = bounds[2].as_f64().unwrap_or(0.0);
                        let max_y = bounds[3].as_f64().unwrap_or(0.0);
                        GeometryKind::Rect(Rect::new(
                            Point::new(min_x, min_y),
                            Point::new(max_x, max_y),
                        ))
                    } else {
                        let err =
                            json!({"type": "error", "message": "Bounds requires 4 coordinates"});
                        let _ = ws_stream.send(Message::Text(err.to_string().into())).await;
                        return Ok(());
                    }
                } else {
                    let err = json!({"type": "error", "message": "Missing lat/lon or bounds"});
                    let _ = ws_stream.send(Message::Text(err.to_string().into())).await;
                    return Ok(());
                };

                let cmd = Command::Set {
                    key: key.to_string(),
                    id: id.to_string(),
                    geometry: geom,
                    fields: FieldMap::new(),
                    ttl_secs: None,
                };
                let _ = self.executor.execute(cmd, OutputFormat::Json)?;
                let ack = json!({
                    "type": "ack",
                    "status": "set",
                    "key": key,
                    "id": id
                });
                let _ = ws_stream.send(Message::Text(ack.to_string().into())).await;
            }
            other => {
                let err = json!({"type": "error", "message": format!("Unknown action '{other}'")});
                let _ = ws_stream.send(Message::Text(err.to_string().into())).await;
            }
        }
        Ok(())
    }
}
