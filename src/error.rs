// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Domain-specific error hierarchies for `Sarita Spatial`.

use thiserror::Error;

/// Core error enumeration encompassing all spatial, index, storage, and protocol failures.
#[derive(Debug, Error)]
pub enum SpatialError {
    /// Coordinate value out of valid geographic range (e.g. lat not in `[-90, 90]` or lon not in `[-180, 180]`).
    #[error("Invalid geographic coordinate: lat={lat}, lon={lon} ({reason})")]
    InvalidCoordinate {
        /// Latitude value.
        lat: f64,
        /// Longitude value.
        lon: f64,
        /// Detailed explanation.
        reason: &'static str,
    },

    /// Geometric structure invalid or degenerate (e.g. unclosed linear ring or fewer than 3 vertices).
    #[error("Invalid spatial geometry: {0}")]
    InvalidGeometry(String),

    /// GeoJSON payload is malformed or uses an unsupported geometry type.
    #[error("Invalid GeoJSON: {0}")]
    InvalidGeoJson(String),

    /// Bing Maps QuadKey string or tile coordinate is invalid.
    #[error("Invalid QuadKey: {0}")]
    InvalidQuadKey(String),

    /// Geohash string contains invalid base32 characters or is empty.
    #[error("Invalid Geohash: {0}")]
    InvalidGeohash(String),

    /// Spatial command or format argument list is malformed.
    #[error("Invalid command format: {0}")]
    InvalidCommandFormat(String),

    /// Geometry contains no coordinates or child elements.
    #[error("Geometry is empty")]
    GeometryEmpty,

    /// Degenerate polygon with collinear vertices or zero surface area.
    #[error("Degenerate polygon: ring has zero surface area or self-intersecting boundary")]
    DegeneratePolygon,

    /// Spatial index traversal, insertion, or underflow error.
    #[error("Spatial index error: {0}")]
    IndexError(String),

    /// Collection was not found in the keyspace.
    #[error("Collection '{0}' not found in keyspace")]
    CollectionNotFound(String),

    /// Geofence subscription or transition evaluation failure.
    #[error("Geofence error: {0}")]
    GeofenceError(String),

    /// Durability, WAL encoding, or crash recovery error.
    #[error("Storage WAL error: {0}")]
    StorageError(String),

    /// Stored or replicated data holds a kind of geometry, field or mutation that this version does not know.
    #[error("Stored data holds the kind '{0}', which is not supported")]
    UnsupportedStoredKind(String),

    /// RESP or command protocol parsing error.
    #[error("Protocol error: {0}")]
    ProtocolError(String),

    /// Underlying standard I/O error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Convenience type alias for `Result<T, SpatialError>`.
pub type Result<T> = std::result::Result<T, SpatialError>;

impl From<sarita_core::storage::WALError> for SpatialError {
    fn from(err: sarita_core::storage::WALError) -> Self {
        Self::StorageError(err.to_string())
    }
}
