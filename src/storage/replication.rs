// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Live spatial replication engine coordinating leader broadcast and follower ingestion.

use tokio::sync::mpsc;

use sarita_core::replication::{ReplicationBroadcaster, ReplicationFollowerEngine};
use sarita_core::storage::WALRecord;

use super::mutation::SpatialMutation;
use crate::core::Keyspace;
use crate::error::Result;

/// Leader replication broadcaster distributing committed WAL mutations to follower nodes.
pub struct SpatialReplicationBroadcaster {
    broadcaster: ReplicationBroadcaster<WALRecord>,
}

impl SpatialReplicationBroadcaster {
    /// Initializes a broadcaster with the specified in-memory catch-up ring buffer capacity.
    #[must_use]
    pub fn new(ring_buffer_capacity: usize) -> Self {
        Self {
            broadcaster: ReplicationBroadcaster::new(ring_buffer_capacity),
        }
    }

    /// Broadcasts a committed `WALRecord` to all active followers.
    pub fn broadcast(&self, record: WALRecord) {
        self.broadcaster.broadcast(record);
    }

    /// Registers a follower node, returning its streaming receiver and whether a full snapshot is needed.
    pub fn register_follower(
        &self,
        follower_id: &str,
        last_applied_sequence: u64,
    ) -> (mpsc::Receiver<WALRecord>, bool) {
        self.broadcaster
            .subscribe(follower_id, last_applied_sequence)
    }

    /// Unregisters a follower node upon disconnect.
    pub fn unregister_follower(&self, follower_id: &str) {
        self.broadcaster.unsubscribe(follower_id);
    }

    /// Total count of connected follower nodes.
    #[must_use]
    pub fn follower_count(&self) -> usize {
        self.broadcaster.connected_followers_count()
    }

    /// Highest assigned sequence number broadcasted.
    #[must_use]
    pub fn last_sequence_number(&self) -> u64 {
        self.broadcaster.last_sequence_number()
    }
}

/// Follower node engine applying incoming replication stream records to local `Keyspace`.
pub struct SpatialFollowerEngine {
    engine: ReplicationFollowerEngine,
}

impl SpatialFollowerEngine {
    /// Initializes a follower engine with its current local sequence number.
    #[must_use]
    pub fn new(initial_sequence: u64) -> Self {
        Self {
            engine: ReplicationFollowerEngine::new(initial_sequence),
        }
    }

    /// Applies an incoming replicated record to the local `Keyspace`.
    ///
    /// Deduplicates stale or already applied sequence numbers and verifies monotonicity.
    ///
    /// # Errors
    /// Returns [`SpatialError::StorageError`] if payload deserialization fails, and
    /// [`SpatialError::UnsupportedStoredKind`] if the record holds a kind this version does not know.
    pub fn apply_record(&self, record: &WALRecord, keyspace: &Keyspace) -> Result<bool> {
        if !self.engine.should_apply(record.sequence_number) {
            return Ok(false);
        }

        let mutation = SpatialMutation::decode_json(&record.payload)?;
        mutation.apply(keyspace);
        self.engine.record_applied(record.sequence_number);
        Ok(true)
    }

    /// Highest applied sequence number on this follower node.
    #[must_use]
    pub fn last_applied_sequence(&self) -> u64 {
        self.engine.last_applied_sequence_number()
    }

    /// Total count of replicated mutations applied locally.
    #[must_use]
    pub fn total_replicated_records(&self) -> u64 {
        self.engine.total_replicated_records()
    }
}
