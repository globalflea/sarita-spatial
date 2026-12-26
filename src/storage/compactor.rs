// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Snapshot compactor consolidating active keyspace state into minimal WAL files.

use std::path::Path;
use std::time::SystemTime;

use sarita_core::storage::WALSyncPolicy;

use super::mutation::SpatialMutation;
use super::wal::{SpatialWALReader, SpatialWALWriter};
use crate::core::Keyspace;
use crate::error::{Result, SpatialError};

/// Background compactor consolidating mutations into minimal point-in-time snapshots.
pub struct SpatialCompactor;

impl SpatialCompactor {
    /// Compacts the current live state of a `Keyspace` into a minimal snapshot WAL file.
    ///
    /// Writes unexpired objects to a temporary file (`.wal.tmp`) and atomically
    /// renames it to `dest_wal_path`, preventing partial writes on crash.
    ///
    /// # Errors
    /// Returns [`SpatialError::StorageError`] if opening, appending, flushing, or renaming the WAL file fails.
    pub async fn compact_keyspace(
        keyspace: &Keyspace,
        dest_wal_path: impl AsRef<Path>,
        sync_policy: WALSyncPolicy,
    ) -> Result<usize> {
        let dest = dest_wal_path.as_ref();
        let tmp_path = dest.with_extension("wal.tmp");

        let writer = SpatialWALWriter::open(&tmp_path, sync_policy).await?;
        let now = SystemTime::now();
        let mut total_compacted = 0;

        let all_keys = keyspace.keys("*");
        for key in all_keys {
            if let Some(objects) = keyspace.all_objects(&key, now) {
                for object in objects {
                    let mutation = SpatialMutation::Set {
                        key: key.clone(),
                        object,
                    };
                    writer.append(&mutation).await?;
                    total_compacted += 1;
                }
            }
        }

        writer.flush().await?;
        writer.close().await?;

        tokio::fs::rename(&tmp_path, dest).await.map_err(|e| {
            SpatialError::StorageError(format!("Failed to rename compacted WAL: {e}"))
        })?;

        Ok(total_compacted)
    }

    /// Reads an existing WAL file, collapses mutations in an ephemeral keyspace, and writes a compacted WAL.
    ///
    /// # Errors
    /// Returns [`SpatialError::StorageError`] if reading from the source WAL or writing the compacted WAL fails.
    pub async fn compact_wal_file(
        source_wal_path: impl AsRef<Path>,
        dest_wal_path: impl AsRef<Path>,
        sync_policy: WALSyncPolicy,
    ) -> Result<usize> {
        let ephemeral_keyspace = Keyspace::new();
        let reader = SpatialWALReader::new(source_wal_path);
        reader.replay(&ephemeral_keyspace).await?;

        Self::compact_keyspace(&ephemeral_keyspace, dest_wal_path, sync_policy).await
    }
}
