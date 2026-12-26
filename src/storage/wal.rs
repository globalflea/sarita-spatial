// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Spatial write-ahead log (WAL) engine backed by `sarita-core` storage.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use sarita_core::storage::{WALFormat, WALReader, WALRecord, WALSyncPolicy, WALWriter};

use super::mutation::SpatialMutation;
use crate::core::Keyspace;
use crate::error::Result;

/// 4-byte ASCII magic identifier for Tile38 / Sarita Spatial WAL binary frames (`"T38W"`).
pub const T38_WAL_MAGIC: u32 = 0x5433_3857;

/// High-throughput Write-Ahead Log writer for atomic spatial mutation durability.
#[derive(Clone)]
pub struct SpatialWALWriter {
    path: PathBuf,
    writer: Arc<WALWriter>,
}

impl SpatialWALWriter {
    /// Opens or creates a WAL file with the specified synchronization durability policy.
    ///
    /// # Errors
    /// Returns [`SpatialError::StorageError`] if creating directories or opening the WAL file fails.
    pub async fn open(path: impl AsRef<Path>, sync_policy: WALSyncPolicy) -> Result<Self> {
        let path_buf = path.as_ref().to_path_buf();
        let writer = Arc::new(WALWriter::new(
            &path_buf,
            WALFormat::Binary,
            sync_policy,
            T38_WAL_MAGIC,
            64 * 1024,
            0,
        ));

        writer.open().await?;
        Ok(Self {
            path: path_buf,
            writer,
        })
    }

    /// Appends a mutation to the log, returning the committed `WALRecord`.
    ///
    /// # Errors
    /// Returns [`SpatialError::StorageError`] if mutation encoding or file append fails.
    pub async fn append(&self, mutation: &SpatialMutation) -> Result<WALRecord> {
        let payload = mutation.encode_json()?;
        let record = self.writer.append(&payload).await?;
        Ok(record)
    }

    /// Flushes all pending buffered writes to storage.
    ///
    /// # Errors
    /// Returns [`SpatialError::StorageError`] if disk flush fails.
    pub async fn flush(&self) -> Result<()> {
        self.writer.flush().await?;
        Ok(())
    }

    /// Closes the writer, flushing pending frames and releasing file handles.
    ///
    /// # Errors
    /// Returns [`SpatialError::StorageError`] if flushing or closing fails.
    pub async fn close(&self) -> Result<()> {
        self.writer.close().await?;
        Ok(())
    }

    /// Returns the current monotonic sequence number of the WAL writer.
    #[must_use]
    pub fn sequence_number(&self) -> u64 {
        self.writer.current_sequence_number()
    }

    /// Returns the path to the underlying log file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Sequential Write-Ahead Log reader for point-in-time recovery and replay.
pub struct SpatialWALReader {
    reader: WALReader,
}

impl SpatialWALReader {
    /// Opens a WAL reader for crash recovery and point-in-time replay.
    pub fn new(path: impl AsRef<Path>) -> Self {
        Self {
            reader: WALReader::new(path, WALFormat::Binary, Some(T38_WAL_MAGIC), true),
        }
    }

    /// Reads and decodes all mutations from the log file sequentially.
    ///
    /// # Errors
    /// Returns [`SpatialError::StorageError`] if reading from disk or decoding records fails, and
    /// [`SpatialError::UnsupportedStoredKind`] if a record holds a kind this version does not know.
    pub async fn read_all_mutations(&self) -> Result<Vec<(u64, SpatialMutation)>> {
        let records = self.reader.read_all().await?;
        let mut mutations = Vec::with_capacity(records.len());

        for record in records {
            let mutation = SpatialMutation::decode_json(&record.payload)?;
            mutations.push((record.sequence_number, mutation));
        }

        Ok(mutations)
    }

    /// Replays all mutations from the WAL directly into a `Keyspace`.
    ///
    /// # Errors
    /// As [`Self::read_all_mutations`]; nothing is applied to the keyspace then.
    pub async fn replay(&self, keyspace: &Keyspace) -> Result<usize> {
        let mutations = self.read_all_mutations().await?;
        let count = mutations.len();

        for (_, mutation) in mutations {
            mutation.apply(keyspace);
        }

        Ok(count)
    }
}
