// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Axum application initialization and server router configuration.

use std::sync::Arc;

use axum::Router;
use axum::routing::{delete, get, post};

use crate::core::Keyspace;
use crate::geofence::GeofenceEngine;
use crate::server::executor::CommandExecutor;
use crate::server::routes::{health, metrics, rest, ws};

/// Shared application state accessible across all Axum route handlers.
#[derive(Clone)]
pub struct AppState {
    /// In-memory spatial database keyspace.
    pub keyspace: Arc<Keyspace>,
    /// Real-time geofence evaluation engine.
    pub geofence: Arc<GeofenceEngine>,
    /// Command execution engine.
    pub executor: CommandExecutor,
}

impl AppState {
    /// Creates a new `AppState`.
    #[must_use]
    pub fn new(keyspace: Arc<Keyspace>, geofence: Arc<GeofenceEngine>) -> Self {
        let executor = CommandExecutor::new(Arc::clone(&keyspace), Arc::clone(&geofence));
        Self {
            keyspace,
            geofence,
            executor,
        }
    }
}

/// Constructs a fully-configured Axum [`Router`] ready to bind to a TCP listener.
pub fn create_router(state: AppState) -> Router {
    Router::new()
        // Health & Diagnostics
        .route("/healthz", get(health::health_check))
        .route("/metrics", get(metrics::metrics_handler))
        // Keyspace & Object CRUD
        .route("/keys", get(rest::list_keys))
        .route(
            "/collections/{key}/objects/{id}",
            get(rest::get_object).delete(rest::delete_object),
        )
        .route("/collections/{key}/objects", post(rest::set_object))
        .route("/collections/{key}", delete(rest::drop_collection))
        .route("/query", post(rest::execute_query))
        // Real-Time Geofence WebSockets
        .route("/ws/geofence", get(ws::ws_geofence_handler))
        .route("/ws", get(ws::ws_geofence_handler))
        .with_state(state)
}
