// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Integration tests for RESP protocol, command execution, and TCP session streaming.

#![cfg(feature = "server")]

use std::sync::Arc;
use std::time::Duration;

use bytes::BytesMut;
use sarita_spatial::core::Keyspace;
use sarita_spatial::geofence::GeofenceEngine;
use sarita_spatial::server::command::{Command, OutputFormat};
use sarita_spatial::server::executor::CommandExecutor;
use sarita_spatial::server::resp::{RespParser, RespValue};
use sarita_spatial::server::session::Session;
use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex};

#[test]
fn test_resp_parser_inline_and_bulk() {
    // 1. Inline command
    let mut buf = BytesMut::from("SET fleet truck1 POINT 33.4 -112.0\r\n");
    let parsed = RespParser::parse(&mut buf).unwrap().unwrap();
    assert_eq!(
        parsed,
        vec!["SET", "fleet", "truck1", "POINT", "33.4", "-112.0"]
    );
    assert!(buf.is_empty());

    // 2. RESP Array (bulk strings)
    let raw = "*3\r\n$3\r\nGET\r\n$5\r\nfleet\r\n$6\r\ntruck1\r\n";
    let mut buf = BytesMut::from(raw);
    let parsed = RespParser::parse(&mut buf).unwrap().unwrap();
    assert_eq!(parsed, vec!["GET", "fleet", "truck1"]);
    assert!(buf.is_empty());

    // 3. Incomplete frame
    let mut buf = BytesMut::from("*3\r\n$3\r\nGET\r\n");
    let parsed = RespParser::parse(&mut buf).unwrap();
    assert!(parsed.is_none());
}

#[test]
fn test_resp_value_encoding() {
    let simple = RespValue::SimpleString("OK".into());
    assert_eq!(simple.to_bytes(), b"+OK\r\n");

    let err = RespValue::Error("ERR unknown".into());
    assert_eq!(err.to_bytes(), b"-ERR unknown\r\n");

    let integer = RespValue::Integer(42);
    assert_eq!(integer.to_bytes(), b":42\r\n");

    let bulk = RespValue::BulkString(Some(b"hello".to_vec()));
    assert_eq!(bulk.to_bytes(), b"$5\r\nhello\r\n");

    let null_bulk = RespValue::BulkString(None);
    assert_eq!(null_bulk.to_bytes(), b"$-1\r\n");
}

#[tokio::test]
async fn test_executor_crud_and_fields() {
    let keyspace = Arc::new(Keyspace::new());
    let geofence = Arc::new(GeofenceEngine::new(100));
    let executor = CommandExecutor::new(keyspace, geofence);

    // PING
    let res = executor.execute(Command::Ping, OutputFormat::Resp).unwrap();
    if let sarita_spatial::server::executor::ExecutionResult::Response(r) = res {
        assert_eq!(r.to_bytes(), b"+PONG\r\n");
    } else {
        panic!("Expected response");
    }

    // SET
    let cmd = Command::parse(&[
        "SET".into(),
        "fleet".into(),
        "truck1".into(),
        "FIELD".into(),
        "speed".into(),
        "65.5".into(),
        "POINT".into(),
        "33.4".into(),
        "-112.0".into(),
    ])
    .unwrap();
    executor.execute(cmd, OutputFormat::Resp).unwrap();

    // GET
    let cmd = Command::parse(&[
        "GET".into(),
        "fleet".into(),
        "truck1".into(),
        "POINT".into(),
    ])
    .unwrap();
    let res = executor.execute(cmd, OutputFormat::Resp).unwrap();
    if let sarita_spatial::server::executor::ExecutionResult::Response(r) = res {
        let text = String::from_utf8(r.to_bytes()).unwrap();
        assert!(text.contains("33.4"));
    }

    // FGET
    let cmd = Command::parse(&[
        "FGET".into(),
        "fleet".into(),
        "truck1".into(),
        "speed".into(),
    ])
    .unwrap();
    let res = executor.execute(cmd, OutputFormat::Resp).unwrap();
    if let sarita_spatial::server::executor::ExecutionResult::Response(r) = res {
        assert_eq!(r.to_bytes(), b"$4\r\n65.5\r\n");
    }

    // DEL
    let cmd = Command::parse(&["DEL".into(), "fleet".into(), "truck1".into()]).unwrap();
    let res = executor.execute(cmd, OutputFormat::Resp).unwrap();
    if let sarita_spatial::server::executor::ExecutionResult::Response(r) = res {
        assert_eq!(r.to_bytes(), b":1\r\n");
    }
}

#[tokio::test]
async fn test_session_run_duplex_and_subscription_guard() {
    let keyspace = Arc::new(Keyspace::new());
    let geofence = Arc::new(GeofenceEngine::new(100));
    let executor = CommandExecutor::new(keyspace, Arc::clone(&geofence));

    let (client_io, server_io) = duplex(4096);
    let mut session = Session::new(executor.clone());

    // Spawn server session loop
    let server_task = tokio::spawn(async move {
        session.run(server_io).await.unwrap();
    });

    let (mut client_reader, mut client_writer) = tokio::io::split(client_io);

    // Send PING
    client_writer.write_all(b"PING\r\n").await.unwrap();
    let mut buf = [0u8; 128];
    let n = client_reader.read(&mut buf).await.unwrap();
    assert_eq!(&buf[..n], b"+PONG\r\n");

    // Subscribe to live geofence stream
    client_writer
        .write_all(b"NEARBY fleet POINT 33.4 -112.0 5000 FENCE\r\n")
        .await
        .unwrap();
    let n = client_reader.read(&mut buf).await.unwrap();
    assert_eq!(&buf[..n], b"+OK\r\n");

    // Trigger an object event in another task
    let exec2 = executor.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(50)).await;
        let cmd = Command::parse(&[
            "SET".into(),
            "fleet".into(),
            "car1".into(),
            "POINT".into(),
            "33.4001".into(),
            "-112.0001".into(),
        ])
        .unwrap();
        exec2.execute(cmd, OutputFormat::Resp).unwrap();
    });

    // Read the event streamed to client
    let mut event_buf = [0u8; 1024];
    let n = client_reader.read(&mut event_buf).await.unwrap();
    let event_str = String::from_utf8_lossy(&event_buf[..n]);
    assert!(event_str.contains("car1"));

    // Verify subscriber count is 1 before disconnect
    assert_eq!(geofence.subscriber_count(), 1);

    // Drop client to disconnect
    drop(client_reader);
    drop(client_writer);

    // Wait for server session to finish cleanly
    let _ = server_task.await;

    // Verify zero subscriber leaks
    // GeofenceEngine subscribers must be strictly 0
    assert_eq!(geofence.subscriber_count(), 0);
}

#[test]
fn test_server_geojson_object_hash_quadkey_wherein_and_roam() {
    let keyspace = Arc::new(Keyspace::new());
    let geofence = Arc::new(GeofenceEngine::new(100));
    let executor = CommandExecutor::new(Arc::clone(&keyspace), Arc::clone(&geofence));

    // 1. SET with RFC 7946 GeoJSON OBJECT
    let cmd_obj = Command::parse(&[
        "SET".into(),
        "fleet".into(),
        "uav1".into(),
        "FIELD".into(),
        "status".into(),
        "active".into(),
        "FIELD".into(),
        "speed".into(),
        "88.0".into(),
        "OBJECT".into(),
        r#"{"type":"Point","coordinates":[-122.4194,37.7749,120.0]}"#.into(),
    ])
    .expect("parse SET OBJECT");
    executor
        .execute(cmd_obj, OutputFormat::Resp)
        .expect("exec SET OBJECT");

    // 2. SET with HASH and QUADKEY
    let cmd_hash = Command::parse(&[
        "SET".into(),
        "zones".into(),
        "z_hash".into(),
        "HASH".into(),
        "9q8yy".into(),
    ])
    .expect("parse SET HASH");
    executor
        .execute(cmd_hash, OutputFormat::Resp)
        .expect("exec SET HASH");

    let cmd_qk = Command::parse(&[
        "SET".into(),
        "zones".into(),
        "z_qk".into(),
        "QUADKEY".into(),
        "0230102".into(),
    ])
    .expect("parse SET QUADKEY");
    executor
        .execute(cmd_qk, OutputFormat::Resp)
        .expect("exec SET QUADKEY");

    // 3. WITHIN with HASH, WHEREIN, operator WHERE, and HASHES output
    let q_cmd = Command::parse(&[
        "WITHIN".into(),
        "fleet".into(),
        "WHEREIN".into(),
        "status".into(),
        "2".into(),
        "active".into(),
        "charging".into(),
        "WHERE".into(),
        "speed".into(),
        ">".into(),
        "50.0".into(),
        "HASHES".into(),
        "7".into(),
        "HASH".into(),
        "9q8".into(),
    ])
    .expect("parse WITHIN HASH");
    if let sarita_spatial::server::executor::ExecutionResult::Response(RespValue::Array(Some(
        items,
    ))) = executor
        .execute(q_cmd, OutputFormat::Resp)
        .expect("exec WITHIN")
    {
        assert_eq!(items.len(), 1);
        if let RespValue::Array(Some(inner)) = &items[0] {
            if let RespValue::BulkString(Some(b)) = &inner[0] {
                assert_eq!(b.len(), 7);
            }
        }
    } else {
        panic!("Expected array response");
    }

    // 4. ROAM subscription & FSET geofence evaluation
    let cmd_target = Command::parse(&[
        "SET".into(),
        "targets".into(),
        "base1".into(),
        "POINT".into(),
        "37.7750".into(),
        "-122.4195".into(),
    ])
    .expect("parse target");
    executor
        .execute(cmd_target, OutputFormat::Resp)
        .expect("exec target");

    let cmd_roam = Command::parse(&[
        "NEARBY".into(),
        "fleet".into(),
        "FENCE".into(),
        "ROAM".into(),
        "targets".into(),
        "*".into(),
        "500".into(),
    ])
    .expect("parse ROAM");
    let sarita_spatial::server::executor::ExecutionResult::FenceSubscription {
        receiver: mut roam_rx,
        ..
    } = executor
        .execute(cmd_roam, OutputFormat::Resp)
        .expect("exec ROAM")
    else {
        panic!("Expected FenceSubscription");
    };

    // Moving uav1 near base1 triggers ROAM event because executor looks up `targets` collection!
    let cmd_move = Command::parse(&[
        "SET".into(),
        "fleet".into(),
        "uav2".into(),
        "POINT".into(),
        "37.7750".into(),
        "-122.4195".into(),
    ])
    .expect("parse move");
    executor
        .execute(cmd_move, OutputFormat::Resp)
        .expect("exec move");
    let ev = roam_rx.try_recv().expect("ROAM event fired");
    assert_eq!(ev.id, "uav2");
    assert!(ev.nearby_object.is_some());
}

#[test]
fn test_s2cell_output_is_refused_in_every_query_command_and_position() {
    let lines = [
        "WITHIN fleet S2CELL 10 BOUNDS 0 0 10 10",
        "WITHIN fleet BOUNDS 0 0 10 10 S2CELL 10",
        "WITHIN fleet BOUNDS 0 0 10 10 S2CELL",
        "within fleet bounds 0 0 10 10 s2cell 10",
        "INTERSECTS fleet HASH 9q8 LIMIT 5 S2CELL 10",
        "NEARBY fleet POINT 1 2 500 S2CELL 10",
        "NEARBY fleet S2CELL 10 POINT 1 2 500 FENCE",
        "SCAN fleet S2CELL 10",
        "SEARCH fleet S2CELL 10",
        "SETHOOK h http://localhost/ WITHIN fleet BOUNDS 0 0 10 10 S2CELL 10",
    ];
    for line in lines {
        let args: Vec<String> = line.split(' ').map(String::from).collect();
        let error = Command::parse(&args).expect_err(line);
        assert_eq!(
            error.to_string(),
            "Protocol error: S2CELL is not supported",
            "{line}"
        );
    }
}

#[tokio::test]
async fn test_s2cell_refusal_reaches_the_resp_client() {
    let executor =
        CommandExecutor::new(Arc::new(Keyspace::new()), Arc::new(GeofenceEngine::new(10)));
    let mut session = Session::new(executor);
    let (mut client, server) = duplex(4096);
    let task = tokio::spawn(async move { session.run(server).await });
    client
        .write_all(b"WITHIN fleet BOUNDS 0 0 10 10 S2CELL 10\r\nPING\r\n")
        .await
        .unwrap();
    client.shutdown().await.unwrap();
    let mut answer = String::new();
    client.read_to_string(&mut answer).await.unwrap();
    assert_eq!(
        answer,
        "-ERR Protocol error: S2CELL is not supported\r\n+PONG\r\n"
    );
    task.await.unwrap().unwrap();
}
