// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Spatial mutation command representations for WAL logging and replication.

use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::core::Keyspace;
use crate::error::{Result, SpatialError};
use crate::index::{FieldValue, SpatialObject};

/// Record type identifiers for binary/structured WAL frames.
pub mod record_type {
    /// SET object mutation.
    pub const SET: u16 = 1;
    /// DEL object mutation.
    pub const DEL: u16 = 2;
    /// DROP collection mutation.
    pub const DROP: u16 = 3;
    /// FLUSH database mutation.
    pub const FLUSH: u16 = 4;
    /// SETFIELD object attribute mutation.
    pub const SET_FIELD: u16 = 5;
    /// EXPIRE object TTL deadline mutation.
    pub const EXPIRE: u16 = 6;
    /// PERSIST object TTL removal mutation.
    pub const PERSIST: u16 = 7;
}

/// Atomic mutation operations logged to the write-ahead log and replicated to peers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum SpatialMutation {
    /// Inserts or replaces a spatial object within a collection.
    Set {
        /// Collection key name.
        key: String,
        /// Spatial entity to store.
        object: SpatialObject,
    },
    /// Deletes a spatial object from a collection by ID.
    Del {
        /// Collection key name.
        key: String,
        /// Primary object identifier.
        id: String,
    },
    /// Drops an entire collection and all its objects.
    Drop {
        /// Collection key name.
        key: String,
    },
    /// Clears all collections across the entire database.
    Flush,
    /// Sets a secondary field attribute on an object.
    SetField {
        /// Collection key name.
        key: String,
        /// Primary object identifier.
        id: String,
        /// Field attribute name.
        field: String,
        /// Attribute value.
        value: FieldValue,
    },
    /// Sets an explicit expiration deadline (epoch milliseconds) on an object.
    Expire {
        /// Collection key name.
        key: String,
        /// Primary object identifier.
        id: String,
        /// Expiration deadline in epoch milliseconds.
        expires_at_ms: u64,
    },
    /// Removes any expiration deadline from an object, persisting it indefinitely.
    Persist {
        /// Collection key name.
        key: String,
        /// Primary object identifier.
        id: String,
    },
}

impl SpatialMutation {
    /// Returns the binary record type identifier.
    #[must_use]
    pub const fn record_type(&self) -> u16 {
        match self {
            Self::Set { .. } => record_type::SET,
            Self::Del { .. } => record_type::DEL,
            Self::Drop { .. } => record_type::DROP,
            Self::Flush => record_type::FLUSH,
            Self::SetField { .. } => record_type::SET_FIELD,
            Self::Expire { .. } => record_type::EXPIRE,
            Self::Persist { .. } => record_type::PERSIST,
        }
    }

    /// Serializes this mutation into a JSON byte vector.
    ///
    /// # Errors
    /// Returns [`SpatialError::StorageError`] if JSON serialization fails.
    pub fn encode_json(&self) -> Result<Vec<u8>> {
        serde_json::to_vec(self).map_err(|e| SpatialError::StorageError(e.to_string()))
    }

    /// Deserializes a mutation from a JSON byte slice.
    ///
    /// # Errors
    /// Returns [`SpatialError::UnsupportedStoredKind`] if the data holds a kind this version does not know, and
    /// [`SpatialError::StorageError`] if JSON deserialization fails for another reason.
    pub fn decode_json(bytes: &[u8]) -> Result<Self> {
        serde_json::from_slice(bytes).map_err(|e| decode_error(&e))
    }

    /// Applies this mutation directly to the target `Keyspace`.
    pub fn apply(&self, keyspace: &Keyspace) {
        let now = SystemTime::now();
        match self {
            Self::Set { key, object } => {
                keyspace.set(key, object.clone());
            }
            Self::Del { key, id } => {
                keyspace.delete(key, id);
            }
            Self::Drop { key } => {
                keyspace.drop(key);
            }
            Self::Flush => {
                keyspace.flush_all();
            }
            Self::SetField {
                key,
                id,
                field,
                value,
            } => {
                keyspace.fset(key, id, field.clone(), value.clone(), now);
            }
            Self::Expire {
                key,
                id,
                expires_at_ms,
            } => {
                let deadline = UNIX_EPOCH + Duration::from_millis(*expires_at_ms);
                if deadline <= now {
                    keyspace.delete(key, id);
                } else if let Some(mut obj) = keyspace.get(key, id, now) {
                    obj.expires_at = Some(deadline);
                    keyspace.set(key, obj);
                }
            }
            Self::Persist { key, id } => {
                keyspace.persist(key, id, now);
            }
        }
    }
}

/// Tells an unknown kind from other damage. Serde gives no error code for it, only the text
/// "unknown variant `NAME`, expected …".
fn decode_error(error: &serde_json::Error) -> SpatialError {
    let text = error.to_string();
    let kind = text
        .strip_prefix("unknown variant `")
        .and_then(|rest| rest.split_once('`'));
    match kind {
        Some((name, _)) => SpatialError::UnsupportedStoredKind(name.to_string()),
        None => SpatialError::StorageError(text),
    }
}
