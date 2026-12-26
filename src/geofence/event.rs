// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Primary geofence event payload and strongly-typed transition representation.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::time::SystemTime;

use super::detect::GeofenceDetect;
use crate::geometry::Point;
use crate::index::SpatialObject;

/// Exhaustive, type-safe algebraic representation of geofence state transitions.
#[derive(Debug, Clone, PartialEq)]
pub enum GeofenceTransition {
    /// Object crossed from outside to inside a monitored geofence boundary.
    Entered {
        /// Current state of the object.
        object: SpatialObject,
        /// Distance in meters if applicable.
        distance: Option<f64>,
    },
    /// Object crossed from inside to outside a monitored geofence boundary.
    Exited {
        /// Final or deleted object state.
        object: SpatialObject,
        /// Previous position before exit or deletion.
        previous_position: Option<Point>,
    },
    /// Object remained inside the boundary across a position update.
    MovedInside {
        /// Current object state.
        object: SpatialObject,
        /// Position prior to update.
        previous_position: Option<Point>,
        /// Position after update.
        current_position: Point,
    },
    /// Object leaped completely across the boundary from outside to outside without an intermediate inside state.
    Crossed {
        /// Current object state.
        object: SpatialObject,
        /// Departure position.
        from: Point,
        /// Arrival position.
        to: Point,
    },
    /// Dynamic roaming proximity detected between a tracking entity and a target entity.
    Roaming {
        /// The mobile tracker entity.
        tracker: SpatialObject,
        /// The candidate target entity matched.
        target: SpatialObject,
        /// Separation distance in meters.
        distance: f64,
    },
}

/// Primary event notification payload emitted by geofences.
///
/// Guarantees consistent `previous_object` representation
/// across JSON serialization, wire formatting, and deserialization.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeofenceEvent {
    /// Mutating command that triggered the event (`set`, `del`, `drop`, `fset`).
    pub command: String,

    /// Optional webhook or subscription identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hook: Option<String>,

    /// Parent collection name.
    pub key: String,

    /// Primary object identifier.
    pub id: String,

    /// Spatial transition state (`enter`, `exit`, `inside`, `outside`, `cross`).
    pub detect: GeofenceDetect,

    /// The current state of the spatial entity.
    pub object: SpatialObject,

    /// The previous state of the entity before mutation, if applicable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous_object: Option<SpatialObject>,

    /// Geodesic distance in meters (present for nearby or roaming fences).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distance: Option<f64>,

    /// Candidate entity matched during roaming proximity detection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nearby_object: Option<SpatialObject>,

    /// Timestamp when the event was generated.
    #[serde(with = "humantime_serde_system_time")]
    pub timestamp: SystemTime,

    /// Optional custom metadata key-value tags.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub meta: HashMap<String, String>,
}

mod humantime_serde_system_time {
    use serde::{Deserialize, Deserializer, Serializer};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    pub fn serialize<S>(time: &SystemTime, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let duration = time.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO);
        let secs = duration.as_secs_f64();
        serializer.serialize_f64(secs)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<SystemTime, D::Error>
    where
        D: Deserializer<'de>,
    {
        let secs = f64::deserialize(deserializer)?;
        Ok(UNIX_EPOCH + Duration::from_secs_f64(secs.max(0.0)))
    }
}

impl GeofenceEvent {
    /// Constructs a new `GeofenceEvent`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        command: impl Into<String>,
        hook: Option<String>,
        key: impl Into<String>,
        id: impl Into<String>,
        detect: GeofenceDetect,
        object: SpatialObject,
        previous_object: Option<SpatialObject>,
        distance: Option<f64>,
        nearby_object: Option<SpatialObject>,
        timestamp: SystemTime,
        meta: HashMap<String, String>,
    ) -> Self {
        Self {
            command: command.into(),
            hook,
            key: key.into(),
            id: id.into(),
            detect,
            object,
            previous_object,
            distance,
            nearby_object,
            timestamp,
            meta,
        }
    }

    /// Serializes this geofence event to standard Tile38 JSON format.
    ///
    /// Preserves `previous_object` in the output payload.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut parts: Vec<String> = Vec::with_capacity(11);
        parts.push(format!("\"command\":\"{}\"", self.command));
        if let Some(ref h) = self.hook {
            if !h.is_empty() {
                parts.push(format!("\"hook\":\"{h}\""));
            }
        }
        parts.push(format!("\"key\":\"{}\"", self.key));
        parts.push(format!("\"id\":\"{}\"", self.id));
        parts.push(format!("\"detect\":\"{}\"", self.detect.as_str()));

        if let Some(d) = self.distance {
            parts.push(format!("\"distance\":{d}"));
        }

        if !self.meta.is_empty() {
            let mut keys: Vec<&String> = self.meta.keys().collect();
            keys.sort();
            let meta_pairs: Vec<String> = keys
                .into_iter()
                .map(|k| format!("\"{k}\":\"{}\"", self.meta[k]))
                .collect();
            parts.push(format!("\"meta\":{{{}}}", meta_pairs.join(",")));
        }

        if let Some(ref nearby) = self.nearby_object {
            parts.push(format!(
                "\"nearby\":{{\"id\":\"{}\",\"object\":{}}}",
                nearby.id,
                nearby.to_geojson()
            ));
        }

        parts.push(format!("\"object\":{}", self.object.to_geojson()));

        // Serialize previous_object when present
        if let Some(ref prev) = self.previous_object {
            parts.push(format!("\"previous_object\":{}", prev.to_geojson()));
        }

        let duration = self
            .timestamp
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        parts.push(format!("\"time\":{:.3}", duration.as_secs_f64()));

        format!("{{{}}}", parts.join(","))
    }

    /// Returns the strongly-typed transition representation of this event.
    #[must_use]
    pub fn transition(&self) -> Option<GeofenceTransition> {
        if let Some(ref nearby) = self.nearby_object {
            return Some(GeofenceTransition::Roaming {
                tracker: self.object.clone(),
                target: nearby.clone(),
                distance: self.distance.unwrap_or(0.0),
            });
        }

        match self.detect {
            GeofenceDetect::Enter => Some(GeofenceTransition::Entered {
                object: self.object.clone(),
                distance: self.distance,
            }),
            GeofenceDetect::Exit => Some(GeofenceTransition::Exited {
                object: self
                    .previous_object
                    .clone()
                    .unwrap_or_else(|| self.object.clone()),
                previous_position: self.previous_object.as_ref().map(|p| p.center()),
            }),
            GeofenceDetect::Inside => Some(GeofenceTransition::MovedInside {
                object: self.object.clone(),
                previous_position: self.previous_object.as_ref().map(|p| p.center()),
                current_position: self.object.center(),
            }),
            GeofenceDetect::Cross => Some(GeofenceTransition::Crossed {
                object: self.object.clone(),
                from: self
                    .previous_object
                    .as_ref()
                    .map_or_else(|| self.object.center(), |p| p.center()),
                to: self.object.center(),
            }),
            GeofenceDetect::Outside => None,
        }
    }
}

impl fmt::Display for GeofenceEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_json())
    }
}
