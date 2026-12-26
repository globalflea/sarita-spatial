// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! WAL inspection, verification, and RFC 4180 CSV export service wrapping `sarita-core`.

use std::path::{Path, PathBuf};
use std::time::Instant;

use sarita_core::storage::{WALFormat, WALInspector, WALReader, WALRecord, WALSummary, iso8601};

use super::mutation::SpatialMutation;
use super::wal::T38_WAL_MAGIC;
use crate::error::{Result, SpatialError};

/// Result metadata for a single WAL file export operation.
#[derive(Clone, Debug, PartialEq)]
pub struct WALExportFileResult {
    /// Source WAL file path.
    pub wal_path: PathBuf,
    /// Destination CSV file path.
    pub csv_path: PathBuf,
    /// Number of WAL records exported.
    pub record_count: usize,
    /// Elapsed export duration in seconds.
    pub duration_seconds: f64,
}

/// Service for inspecting, verifying, and exporting `Sarita Spatial` / Tile38 WAL files into RFC 4180 CSV.
#[derive(Clone, Copy, Debug)]
pub struct SpatialWALExporter {
    /// Wire format of the WAL files (`Binary` or `Json`).
    pub format: WALFormat,
    /// Expected 4-byte binary magic header (`T38_WAL_MAGIC` by default).
    pub magic: u32,
}

impl Default for SpatialWALExporter {
    fn default() -> Self {
        Self::new(WALFormat::Binary, T38_WAL_MAGIC)
    }
}

impl SpatialWALExporter {
    /// Initializes a `SpatialWALExporter` with explicit format and magic header.
    #[must_use]
    pub const fn new(format: WALFormat, magic: u32) -> Self {
        Self { format, magic }
    }

    /// Inspects a WAL file and returns its aggregate [`WALSummary`].
    ///
    /// # Errors
    /// Returns [`SpatialError::StorageError`] if reading or parsing the WAL file fails.
    pub async fn inspect(path: impl AsRef<Path>) -> Result<WALSummary> {
        let inspector = WALInspector::new(path, WALFormat::Binary, Some(T38_WAL_MAGIC));
        inspector
            .summary()
            .await
            .map_err(|e| SpatialError::StorageError(e.to_string()))
    }

    /// Verifies the structural integrity, CRC-64 checksums, and mutation payloads of a WAL file.
    ///
    /// Returns `Ok(true)` if the file has no truncated tail and all record payloads decode cleanly.
    ///
    /// # Errors
    /// Returns [`SpatialError::StorageError`] if the WAL file cannot be read or fails CRC/magic validation, and
    /// [`SpatialError::UnsupportedStoredKind`] if a record holds a kind this version does not know.
    pub async fn verify(path: impl AsRef<Path>) -> Result<bool> {
        let reader = WALReader::new(path, WALFormat::Binary, Some(T38_WAL_MAGIC), true);
        let (records, tail) = reader
            .read_records(0)
            .await
            .map_err(|e| SpatialError::StorageError(e.to_string()))?;
        if tail.is_some() {
            return Ok(false);
        }
        for rec in &records {
            match SpatialMutation::decode_json(&rec.payload) {
                Ok(_) => {}
                Err(e @ SpatialError::UnsupportedStoredKind(_)) => return Err(e),
                Err(_) => return Ok(false),
            }
        }
        Ok(true)
    }

    /// Exports a single WAL file at `wal_path` to an RFC 4180 CSV file at `csv_path`, returning the record count.
    ///
    /// # Errors
    /// Returns [`SpatialError::StorageError`] if reading the WAL or writing the CSV fails, and
    /// [`SpatialError::UnsupportedStoredKind`] if a decoded record holds a kind this version does not know.
    pub async fn export_to_csv(
        wal_path: impl AsRef<Path>,
        csv_path: impl AsRef<Path>,
    ) -> Result<usize> {
        Self::default()
            .export_single_file(wal_path, csv_path, true, true)
            .await
    }

    /// Exports a single WAL file to `output_path`.
    ///
    /// # Errors
    /// Returns [`SpatialError::StorageError`] if reading the WAL or writing the CSV fails, and
    /// [`SpatialError::UnsupportedStoredKind`] if a decoded record holds a kind this version does not know.
    pub async fn export_single_file(
        &self,
        input_path: impl AsRef<Path>,
        output_path: impl AsRef<Path>,
        reverse_order: bool,
        decode_payload: bool,
    ) -> Result<usize> {
        let reader = WALReader::new(input_path, self.format, Some(self.magic), true);
        let (records, _) = reader
            .read_records(0)
            .await
            .map_err(|e| SpatialError::StorageError(e.to_string()))?;

        let csv = format_records(&records, reverse_order, decode_payload)?;

        tokio::fs::write(output_path, csv)
            .await
            .map_err(|e| SpatialError::StorageError(format!("Failed to write CSV: {e}")))?;
        Ok(records.len())
    }

    /// Exports each `.wal` file in `directory_path` into an adjacent `.csv` file.
    ///
    /// # Errors
    /// Returns [`SpatialError::StorageError`] if directory discovery or file export fails, and
    /// [`SpatialError::UnsupportedStoredKind`] if a decoded record holds a kind this version does not know.
    pub async fn export_directory(
        &self,
        directory_path: impl AsRef<Path>,
        reverse_order: bool,
        decode_payload: bool,
    ) -> Result<Vec<WALExportFileResult>> {
        let wal_files = self.discover_wal_files(directory_path)?;
        let mut results = Vec::with_capacity(wal_files.len());

        for wal_path in wal_files {
            let csv_path = wal_path.with_extension("csv");
            let start = Instant::now();
            let count = self
                .export_single_file(&wal_path, &csv_path, reverse_order, decode_payload)
                .await?;
            results.push(WALExportFileResult {
                wal_path,
                csv_path,
                record_count: count,
                duration_seconds: start.elapsed().as_secs_f64(),
            });
        }
        Ok(results)
    }

    /// Exports all `.wal` files in `directory_path` merged into a single CSV file at `output_path`.
    ///
    /// # Errors
    /// Returns [`SpatialError::StorageError`] if reading WAL files or writing the unified CSV fails, and
    /// [`SpatialError::UnsupportedStoredKind`] if a decoded record holds a kind this version does not know.
    pub async fn export_unified(
        &self,
        directory_path: impl AsRef<Path>,
        output_path: impl AsRef<Path>,
        reverse_order: bool,
        decode_payload: bool,
    ) -> Result<usize> {
        let wal_files = self.discover_wal_files(directory_path)?;
        let mut all_records = Vec::new();

        for file in wal_files {
            let reader = WALReader::new(&file, self.format, Some(self.magic), true);
            let (records, _) = reader
                .read_records(0)
                .await
                .map_err(|e| SpatialError::StorageError(e.to_string()))?;
            all_records.extend(records);
        }

        let csv = format_records(&all_records, reverse_order, decode_payload)?;

        tokio::fs::write(output_path, csv)
            .await
            .map_err(|e| SpatialError::StorageError(format!("Failed to write unified CSV: {e}")))?;
        Ok(all_records.len())
    }

    /// Discovers all `.wal` files in a directory (or returns a single file if `path` is a file), sorted by name.
    ///
    /// # Errors
    /// Returns [`SpatialError::StorageError`] if `path` does not exist or cannot be read.
    pub fn discover_wal_files(&self, path: impl AsRef<Path>) -> Result<Vec<PathBuf>> {
        let p = path.as_ref();
        if !p.exists() {
            return Err(SpatialError::StorageError(format!(
                "WAL path not found: {}",
                p.display()
            )));
        }
        if p.is_file() {
            return Ok(vec![p.to_path_buf()]);
        }

        let entries = std::fs::read_dir(p)
            .map_err(|e| SpatialError::StorageError(format!("Failed to read directory: {e}")))?;
        let mut files: Vec<PathBuf> = entries
            .filter_map(std::result::Result::ok)
            .map(|e| e.path())
            .filter(|fp| fp.extension().and_then(|s| s.to_str()) == Some("wal"))
            .collect();
        files.sort();
        Ok(files)
    }

    /// Formats epoch milliseconds as UTC ISO 8601 string via `sarita_core::storage::iso8601`.
    #[must_use]
    pub fn format_iso8601(epoch_millis: i64, fractional: bool) -> String {
        iso8601(epoch_millis, fractional)
    }
}

/// The CSV text. A payload that cannot be decoded is written as it is, except one of a kind this version does not know:
/// that is an error. With `decode_payload` off every payload is written as it is.
fn format_records(
    records: &[WALRecord],
    reverse_order: bool,
    decode_payload: bool,
) -> Result<String> {
    let mut unsupported = None;
    let csv = WALInspector::format_csv(records, reverse_order, |data| {
        if !decode_payload {
            return None;
        }
        match SpatialMutation::decode_json(data) {
            Ok(mutation) => serde_json::to_string(&mutation).ok(),
            Err(e @ SpatialError::UnsupportedStoredKind(_)) => {
                unsupported.get_or_insert(e);
                None
            }
            Err(_) => None,
        }
    });
    unsupported.map_or(Ok(csv), Err)
}
