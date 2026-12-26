// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Telemetry and runtime metrics endpoint for Prometheus and monitoring dashboards.

use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};

use crate::server::app::AppState;

/// `GET /metrics`
///
/// Returns real-time metrics including collection counts, geofence subscriptions, and hooks.
pub async fn metrics_handler(State(state): State<AppState>) -> Json<Value> {
    let collections = state.keyspace.key_count();
    let subscribers = state.geofence.subscriber_count();
    let hooks = state.geofence.hook_count();
    let history_events = state.geofence.history_count();

    Json(json!({
        "collections": collections,
        "active_subscribers": subscribers,
        "active_hooks": hooks,
        "recorded_events": history_events
    }))
}
