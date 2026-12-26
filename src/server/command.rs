// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Strongly-typed Tile38/RESP command definitions.

use std::collections::HashSet;

use super::command_parser::parse_tokens;
use crate::core::spatial_query::SpatialQuery;
use crate::error::SpatialError;
use crate::geofence::{GeofenceDetect, RoamingConfig};
use crate::index::{FieldMap, GeometryKind};

/// Wire response formatting mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputFormat {
    /// Native Redis/Tile38 RESP wire protocol.
    #[default]
    Resp,
    /// JSON output mode (standard for HTTP or Tile38 `OUTPUT json`).
    Json,
}

/// Parsed client commands.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// `PING`
    Ping,
    /// `ECHO <msg>`
    Echo(String),
    /// `OUTPUT (json|resp)`
    Output(OutputFormat),
    /// `FLUSHDB`
    FlushDb,
    /// `SET <key> <id> [EX <ttl>] [FIELD <k> <v> ...] <geom>`
    Set {
        /// Target collection key.
        key: String,
        /// Spatial object identifier.
        id: String,
        /// Geometry payload.
        geometry: GeometryKind,
        /// Optional secondary field attributes.
        fields: FieldMap,
        /// Optional TTL expiration in seconds.
        ttl_secs: Option<u64>,
    },
    /// `GET <key> <id> [WITHFIELDS]`
    Get {
        /// Collection key.
        key: String,
        /// Object ID.
        id: String,
        /// Whether to return secondary fields.
        with_fields: bool,
    },
    /// `DEL <key> <id>`
    Del {
        /// Collection key.
        key: String,
        /// Object ID.
        id: String,
    },
    /// `DROP <key>`
    Drop {
        /// Collection key to remove.
        key: String,
    },
    /// `KEYS [pattern]`
    Keys {
        /// Glob pattern.
        pattern: String,
    },
    /// `FSET <key> <id> <field> <value>`
    FSet {
        /// Collection key.
        key: String,
        /// Object ID.
        id: String,
        /// Field name.
        field: String,
        /// Field value.
        value: crate::index::FieldValue,
    },
    /// `FGET <key> <id> <field>`
    FGet {
        /// Collection key.
        key: String,
        /// Object ID.
        id: String,
        /// Field name.
        field: String,
    },
    /// `EXPIRE <key> <id> <seconds>`
    Expire {
        /// Collection key.
        key: String,
        /// Object ID.
        id: String,
        /// TTL in seconds.
        ttl_secs: u64,
    },
    /// `TTL <key> <id>`
    Ttl {
        /// Collection key.
        key: String,
        /// Object ID.
        id: String,
    },
    /// Spatial query command (`SCAN`, `SEARCH`, `NEARBY`, `WITHIN`, `INTERSECTS`).
    Query {
        /// Collection key.
        key: String,
        /// Spatial query parameters.
        query: SpatialQuery,
        /// Whether live streaming geofence mode (`FENCE`) is enabled.
        is_fence: bool,
        /// Optional mobile roaming tracking configuration.
        roaming: Option<RoamingConfig>,
    },
    /// `SETHOOK <id> <endpoint> <query>`
    SetHook {
        /// Hook identifier.
        id: String,
        /// Target collection key.
        key: String,
        /// Spatial query definition.
        query: SpatialQuery,
        /// Detect transition event types.
        detects: HashSet<GeofenceDetect>,
        /// Webhook endpoints.
        endpoints: Vec<String>,
    },
    /// `DELHOOK <id>`
    DelHook {
        /// Hook identifier.
        id: String,
    },
    /// `HOOKS [pattern]`
    Hooks {
        /// Hook ID glob filter pattern.
        pattern: String,
    },
}

impl Command {
    /// Parses a sequence of command arguments into a typed `Command`.
    ///
    /// # Errors
    /// Returns `SpatialError::ProtocolError` if the arguments do not form a valid command.
    pub fn parse(args: &[String]) -> Result<Self, SpatialError> {
        parse_tokens(args)
    }
}
