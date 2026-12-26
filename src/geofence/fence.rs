// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Geofence boundary configuration and registration models.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::time::SystemTime;

use super::detect::GeofenceDetect;
use crate::core::spatial_query::SpatialQuery;

/// Configuration parameters for mobile-to-mobile roaming geofences (`ROAM`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoamingConfig {
    /// Target collection containing mobile objects to track proximity against.
    pub target_key: String,

    /// Wildcard glob pattern filtering target objects (e.g. `user:*`).
    pub pattern: String,

    /// Maximum proximity threshold distance in meters.
    pub meters: f64,
}

impl RoamingConfig {
    /// Initializes a `RoamingConfig`.
    pub fn new(target_key: impl Into<String>, pattern: impl Into<String>, meters: f64) -> Self {
        Self {
            target_key: target_key.into(),
            pattern: pattern.into(),
            meters,
        }
    }
}

/// Defines an active geofence registration, static webhook, or client subscription.
#[derive(Debug, Clone, PartialEq)]
pub struct GeofenceFence {
    /// Unique identifier (hook name or subscription token).
    pub id: String,

    /// Target collection monitored by this geofence.
    pub key: String,

    /// The spatial query boundaries, radius, and secondary `WHERE` filters.
    pub query: SpatialQuery,

    /// Permitted state transitions that trigger notifications.
    pub detects: HashSet<GeofenceDetect>,

    /// Optional moving fence proximity configuration.
    pub roaming: Option<RoamingConfig>,

    /// Target egress endpoints (HTTP URLs, Redis channel names, etc.).
    pub endpoints: Vec<String>,

    /// Custom metadata key-value tags.
    pub meta: HashMap<String, String>,

    /// Optional expiration deadline for this fence registration.
    pub expires_at: Option<SystemTime>,
}

impl GeofenceFence {
    /// Initializes a `GeofenceFence`.
    pub fn new(id: impl Into<String>, key: impl Into<String>, query: SpatialQuery) -> Self {
        Self {
            id: id.into(),
            key: key.into(),
            query,
            detects: GeofenceDetect::all(),
            roaming: None,
            endpoints: Vec::new(),
            meta: HashMap::new(),
            expires_at: None,
        }
    }

    /// Sets permitted detection transitions.
    #[must_use]
    pub fn with_detects(mut self, detects: HashSet<GeofenceDetect>) -> Self {
        self.detects = if detects.is_empty() {
            GeofenceDetect::all()
        } else {
            detects
        };
        self
    }

    /// Sets roaming configuration.
    #[must_use]
    pub fn with_roaming(mut self, roaming: RoamingConfig) -> Self {
        self.roaming = Some(roaming);
        self
    }

    /// Sets target endpoints.
    #[must_use]
    pub fn with_endpoints(mut self, endpoints: Vec<String>) -> Self {
        self.endpoints = endpoints;
        self
    }

    /// Sets metadata tags.
    #[must_use]
    pub fn with_meta(mut self, meta: HashMap<String, String>) -> Self {
        self.meta = meta;
        self
    }

    /// Sets expiration timestamp.
    #[must_use]
    pub fn with_expires_at(mut self, expires_at: Option<SystemTime>) -> Self {
        self.expires_at = expires_at;
        self
    }

    /// Returns `true` if this fence registration has expired relative to `now`.
    #[must_use]
    pub fn is_expired(&self, now: SystemTime) -> bool {
        self.expires_at.is_some_and(|exp| exp <= now)
    }
}

impl fmt::Display for GeofenceFence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "GeofenceFence(id: \"{}\", key: \"{}\", detects: {:?})",
            self.id, self.key, self.detects
        )
    }
}
