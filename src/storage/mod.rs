// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Durability, Write-Ahead Log (WAL), snapshot compaction, CSV export, and cluster replication.

pub mod compactor;
pub mod exporter;
pub mod mutation;
pub mod replication;
pub mod wal;

pub use compactor::SpatialCompactor;
pub use exporter::{SpatialWALExporter, WALExportFileResult};
pub use mutation::{SpatialMutation, record_type};
pub use replication::{SpatialFollowerEngine, SpatialReplicationBroadcaster};
pub use sarita_core::storage::{
    WALFormat, WALInspector, WALRecord, WALSummary, WALSyncPolicy, iso8601,
};
pub use wal::{SpatialWALReader, SpatialWALWriter, T38_WAL_MAGIC};
