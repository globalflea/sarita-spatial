// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Health check endpoint for container probes and load balancers.

use axum::Json;
use serde_json::{Value, json};

/// `GET /healthz`
///
/// Returns liveness and readiness probe status.
pub async fn health_check() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "sarita-spatial",
        "version": env!("CARGO_PKG_VERSION")
    }))
}
