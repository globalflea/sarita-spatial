// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Integration tests for spatial WAL durability, snapshot compaction, and replication.

#![cfg(feature = "async")]

use std::path::Path;
use std::time::SystemTime;

use serde_json::{Value, json};
use tempfile::tempdir;

use sarita_core::storage::{WALRecord, WALWriter};
use sarita_spatial::SpatialError;
use sarita_spatial::core::Keyspace;
use sarita_spatial::geometry::{Point, Polygon};
use sarita_spatial::index::{FieldValue, GeometryKind, SpatialObject};
use sarita_spatial::storage::{
    SpatialCompactor, SpatialFollowerEngine, SpatialMutation, SpatialReplicationBroadcaster,
    SpatialWALExporter, SpatialWALReader, SpatialWALWriter, T38_WAL_MAGIC, WALFormat,
    WALSyncPolicy,
};

#[tokio::test]
async fn test_spatial_wal_append_and_replay() {
    let dir = tempdir().expect("tempdir");
    let wal_path = dir.path().join("test_spatial.wal");

    let writer = SpatialWALWriter::open(&wal_path, WALSyncPolicy::Always)
        .await
        .expect("open wal");

    let p1 = SpatialObject::new(
        "truck_1",
        GeometryKind::Point(Point::new(-122.4194, 37.7749)),
    );
    let p2 = SpatialObject::new(
        "truck_2",
        GeometryKind::Point(Point::new(-122.4167, 37.7833)),
    );

    let poly = SpatialObject::new(
        "zone_1",
        GeometryKind::Polygon(
            Polygon::new(
                vec![
                    Point::new(-122.0, 37.0),
                    Point::new(-122.0, 38.0),
                    Point::new(-121.0, 38.0),
                    Point::new(-121.0, 37.0),
                    Point::new(-122.0, 37.0),
                ],
                Vec::new(),
            )
            .expect("polygon"),
        ),
    );

    writer
        .append(&SpatialMutation::Set {
            key: "fleet".into(),
            object: p1,
        })
        .await
        .expect("append set p1");

    writer
        .append(&SpatialMutation::Set {
            key: "fleet".into(),
            object: p2,
        })
        .await
        .expect("append set p2");

    writer
        .append(&SpatialMutation::Set {
            key: "zones".into(),
            object: poly,
        })
        .await
        .expect("append set poly");

    writer
        .append(&SpatialMutation::SetField {
            key: "fleet".into(),
            id: "truck_1".into(),
            field: "speed".into(),
            value: FieldValue::Number(65.5),
        })
        .await
        .expect("append setfield");

    writer
        .append(&SpatialMutation::Del {
            key: "fleet".into(),
            id: "truck_2".into(),
        })
        .await
        .expect("append del");

    writer.flush().await.expect("flush");
    writer.close().await.expect("close");

    // Replay into a fresh keyspace
    let replay_keyspace = Keyspace::new();
    let reader = SpatialWALReader::new(&wal_path);
    let count = reader.replay(&replay_keyspace).await.expect("replay");
    assert_eq!(count, 5);

    let now = SystemTime::now();
    let t1 = replay_keyspace
        .get("fleet", "truck_1", now)
        .expect("truck_1 exists");
    assert_eq!(t1.fields.get_f64("speed"), Some(65.5));

    assert!(replay_keyspace.get("fleet", "truck_2", now).is_none());
    assert!(replay_keyspace.get("zones", "zone_1", now).is_some());
}

#[tokio::test]
async fn test_spatial_wal_compactor() {
    let dir = tempdir().expect("tempdir");
    let wal_path = dir.path().join("pre_compact.wal");
    let compacted_path = dir.path().join("post_compact.wal");

    let writer = SpatialWALWriter::open(&wal_path, WALSyncPolicy::Always)
        .await
        .expect("open");

    // Multiple updates to truck_1, one create and delete of truck_2
    for speed in 10..=20 {
        let p = SpatialObject::new(
            "truck_1",
            GeometryKind::Point(Point::new(-122.0, 37.0 + speed as f64 * 0.01)),
        );
        writer
            .append(&SpatialMutation::Set {
                key: "fleet".into(),
                object: p,
            })
            .await
            .expect("append");
    }

    let p2 = SpatialObject::new("truck_2", GeometryKind::Point(Point::new(-122.5, 37.5)));
    writer
        .append(&SpatialMutation::Set {
            key: "fleet".into(),
            object: p2,
        })
        .await
        .expect("append");

    writer
        .append(&SpatialMutation::Del {
            key: "fleet".into(),
            id: "truck_2".into(),
        })
        .await
        .expect("append del");

    writer.flush().await.expect("flush");
    writer.close().await.expect("close");

    // Compact the WAL
    let compacted_count =
        SpatialCompactor::compact_wal_file(&wal_path, &compacted_path, WALSyncPolicy::Always)
            .await
            .expect("compact");

    // Only truck_1 is live!
    assert_eq!(compacted_count, 1);

    // Verify replaying compacted WAL produces the exact latest position
    let keyspace = Keyspace::new();
    let reader = SpatialWALReader::new(&compacted_path);
    let replayed = reader.replay(&keyspace).await.expect("replay");
    assert_eq!(replayed, 1);

    let now = SystemTime::now();
    let obj = keyspace.get("fleet", "truck_1", now).expect("truck_1");
    if let GeometryKind::Point(pt) = &obj.geometry {
        assert!((pt.latitude() - 37.20).abs() < 1e-6);
    } else {
        panic!("expected point");
    }
}

#[tokio::test]
async fn test_spatial_replication_broadcaster_and_follower() {
    let broadcaster = SpatialReplicationBroadcaster::new(64);
    let follower_engine = SpatialFollowerEngine::new(0);

    let (mut rx, needs_snapshot) = broadcaster.register_follower("follower_node_1", 0);
    assert!(!needs_snapshot);
    assert_eq!(broadcaster.follower_count(), 1);

    let leader_keyspace = Keyspace::new();
    let follower_keyspace = Keyspace::new();

    let mutation = SpatialMutation::Set {
        key: "drones".into(),
        object: SpatialObject::new("drone_a", GeometryKind::Point(Point::new(-118.25, 34.05))),
    };

    // Apply locally on leader
    mutation.apply(&leader_keyspace);

    // Build framed record and broadcast
    let record = sarita_core::storage::WALRecord {
        sequence_number: 1,
        timestamp_millis: 1_000_000,
        payload: mutation.encode_json().expect("encode"),
        offset: 0,
        byte_size: 100,
        crc64: 0,
        magic: sarita_spatial::storage::T38_WAL_MAGIC,
    };

    broadcaster.broadcast(record.clone());

    // Follower receives and applies
    let received_record = rx.recv().await.expect("receive record");
    assert_eq!(received_record.sequence_number, 1);

    let applied = follower_engine
        .apply_record(&received_record, &follower_keyspace)
        .expect("apply");
    assert!(applied);
    assert_eq!(follower_engine.last_applied_sequence(), 1);
    assert_eq!(follower_engine.total_replicated_records(), 1);

    // Verify keyspace parity
    let now = SystemTime::now();
    assert!(follower_keyspace.get("drones", "drone_a", now).is_some());

    // Duplicate record must be safely rejected
    let duplicate_applied = follower_engine
        .apply_record(&received_record, &follower_keyspace)
        .expect("duplicate apply");
    assert!(!duplicate_applied);
    assert_eq!(follower_engine.total_replicated_records(), 1);

    broadcaster.unregister_follower("follower_node_1");
    assert_eq!(broadcaster.follower_count(), 0);
}

#[tokio::test]
async fn test_spatial_wal_exporter_inspect_verify_and_csv() {
    let dir = tempdir().expect("tempdir");
    let wal_path = dir.path().join("export_test.wal");
    let csv_path = dir.path().join("export_test.csv");

    let writer = SpatialWALWriter::open(&wal_path, WALSyncPolicy::Always)
        .await
        .expect("open wal");

    let p1 = SpatialObject::new("drone_1", GeometryKind::Point(Point::new(-122.4, 37.7)));
    writer
        .append(&SpatialMutation::Set {
            key: "drones".into(),
            object: p1,
        })
        .await
        .expect("append set");
    writer
        .append(&SpatialMutation::Expire {
            key: "drones".into(),
            id: "drone_1".into(),
            expires_at_ms: 4_000_000_000_000,
        })
        .await
        .expect("append expire");
    writer
        .append(&SpatialMutation::Persist {
            key: "drones".into(),
            id: "drone_1".into(),
        })
        .await
        .expect("append persist");

    writer.flush().await.expect("flush");
    writer.close().await.expect("close");

    // 1. Inspect summary
    let summary = SpatialWALExporter::inspect(&wal_path)
        .await
        .expect("inspect");
    assert_eq!(summary.total_records, 3);
    assert!(!summary.is_truncated());

    // 2. Verify integrity
    assert!(SpatialWALExporter::verify(&wal_path).await.expect("verify"));

    // 3. Export to CSV
    let exported = SpatialWALExporter::export_to_csv(&wal_path, &csv_path)
        .await
        .expect("export_to_csv");
    assert_eq!(exported, 3);
    let csv_text = std::fs::read_to_string(&csv_path).expect("read csv");
    assert!(csv_text.starts_with("sequence_number,timestamp_iso8601,offset,byte_size,payload_size,crc64_hex,magic_hex,payload"));
    assert!(csv_text.contains("drone_1"));
}

/// Geometry kinds that older versions could store.
const REMOVED_KINDS: [&str; 3] = ["S2Cap", "S2Cell", "S2LatLngRect"];

fn point_mutation(id: &str) -> SpatialMutation {
    SpatialMutation::Set {
        key: "fleet".into(),
        object: SpatialObject::new(id, GeometryKind::Point(Point::new(1.0, 2.0))),
    }
}

/// A stored SET whose geometry is of `kind`.
fn stored_set(kind: &str) -> Vec<u8> {
    let mut value: Value =
        serde_json::from_slice(&point_mutation("old").encode_json().unwrap()).unwrap();
    value["Set"]["object"]["geometry"] = json!({ kind: { "any": 1 } });
    serde_json::to_vec(&value).unwrap()
}

fn assert_names_kind(error: &SpatialError, kind: &str) {
    assert!(
        matches!(error, SpatialError::UnsupportedStoredKind(k) if k == kind),
        "{error}"
    );
    assert_eq!(
        error.to_string(),
        format!("Stored data holds the kind '{kind}', which is not supported")
    );
}

async fn write_log(path: &Path, payloads: &[Vec<u8>]) {
    let writer = WALWriter::new(
        path,
        WALFormat::Binary,
        WALSyncPolicy::Always,
        T38_WAL_MAGIC,
        64 * 1024,
        0,
    );
    writer.open().await.unwrap();
    for payload in payloads {
        writer.append(payload).await.unwrap();
    }
    writer.flush().await.unwrap();
    writer.close().await.unwrap();
}

#[test]
fn test_stored_removed_geometry_kinds_are_refused_by_name() {
    for kind in REMOVED_KINDS {
        assert_names_kind(
            &SpatialMutation::decode_json(&stored_set(kind)).unwrap_err(),
            kind,
        );

        // Inside a collection too.
        let mut value: Value = serde_json::from_slice(&stored_set(kind)).unwrap();
        let inner = value["Set"]["object"]["geometry"].take();
        value["Set"]["object"]["geometry"] =
            json!({ "GeometryCollection": { "geometries": [inner] } });
        assert_names_kind(
            &SpatialMutation::decode_json(value.to_string().as_bytes()).unwrap_err(),
            kind,
        );
    }
    // Other damage stays an ordinary storage error.
    assert!(matches!(
        SpatialMutation::decode_json(b"{\"Set\":").unwrap_err(),
        SpatialError::StorageError(_)
    ));
}

#[tokio::test]
async fn test_log_with_removed_kind_is_refused_by_every_reader() {
    for kind in REMOVED_KINDS {
        let dir = tempdir().unwrap();
        let (log, out) = (dir.path().join("old.wal"), dir.path().join("out"));
        write_log(
            &log,
            &[
                point_mutation("new").encode_json().unwrap(),
                stored_set(kind),
            ],
        )
        .await;

        let keyspace = Keyspace::new();
        assert_names_kind(
            &SpatialWALReader::new(&log)
                .replay(&keyspace)
                .await
                .unwrap_err(),
            kind,
        );
        assert!(
            keyspace.keys("*").is_empty(),
            "nothing of the log is applied"
        );

        let compacted = SpatialCompactor::compact_wal_file(&log, &out, WALSyncPolicy::Always).await;
        assert_names_kind(&compacted.unwrap_err(), kind);
        assert_names_kind(&SpatialWALExporter::verify(&log).await.unwrap_err(), kind);
        assert_names_kind(
            &SpatialWALExporter::export_to_csv(&log, &out)
                .await
                .unwrap_err(),
            kind,
        );
        let exporter = SpatialWALExporter::default();
        assert_names_kind(
            &exporter
                .export_unified(dir.path(), &out, false, true)
                .await
                .unwrap_err(),
            kind,
        );
        assert!(!out.exists(), "no partial output");

        // Without decoding, the export still gives the stored text, so the data is not lost.
        assert_eq!(
            exporter
                .export_single_file(&log, &out, false, false)
                .await
                .unwrap(),
            2
        );
        assert!(std::fs::read_to_string(&out).unwrap().contains(kind));
    }
}

#[test]
fn test_follower_refuses_a_replicated_removed_kind() {
    let (follower, keyspace) = (SpatialFollowerEngine::new(0), Keyspace::new());
    let record = WALRecord {
        sequence_number: 1,
        timestamp_millis: 0,
        payload: stored_set("S2Cap"),
        offset: 0,
        byte_size: 0,
        crc64: 0,
        magic: T38_WAL_MAGIC,
    };
    assert_names_kind(
        &follower.apply_record(&record, &keyspace).unwrap_err(),
        "S2Cap",
    );
    assert_eq!(follower.last_applied_sequence(), 0);
    assert!(keyspace.keys("*").is_empty());
}
