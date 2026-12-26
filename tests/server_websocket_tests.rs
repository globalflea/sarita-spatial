// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Integration tests for WebSocket streaming, real-time geofence dispatch, and SubscriptionGuard unsubscription.

#![cfg(feature = "server")]

use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use sarita_spatial::core::Keyspace;
use sarita_spatial::geofence::GeofenceEngine;
use sarita_spatial::server::command::{Command, OutputFormat};
use sarita_spatial::server::executor::CommandExecutor;
use sarita_spatial::server::websocket::WebSocketHandler;
use tokio::io::duplex;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{accept_async, client_async};

#[tokio::test]
async fn test_websocket_session_lifecycle_and_subscription_cleanup() {
    let keyspace = Arc::new(Keyspace::new());
    let geofence = Arc::new(GeofenceEngine::new(100));
    let executor = CommandExecutor::new(keyspace, Arc::clone(&geofence));
    let handler = WebSocketHandler::new(executor.clone());

    let (client_io, server_io) = duplex(4096);

    // Run server handshake and session handler
    let server_task = tokio::spawn(async move {
        let ws_server = accept_async(server_io).await.expect("Server WS handshake");
        handler
            .handle_session(ws_server, None)
            .await
            .expect("Session handler");
    });

    // Client handshake
    let (mut client_ws, _) = client_async("ws://localhost/ws/geofence", client_io)
        .await
        .expect("Client WS handshake");

    // 1. First message must be the welcome ACK frame
    let welcome_msg = client_ws.next().await.unwrap().unwrap();
    if let Message::Text(text) = welcome_msg {
        assert!(text.contains("connected"));
    } else {
        panic!("Expected text welcome frame");
    }

    // Verify active subscriber count is 1
    assert_eq!(geofence.subscriber_count(), 1);

    // 2. Send ping frame
    let ping_payload = serde_json::json!({"action": "ping"}).to_string();
    client_ws
        .send(Message::Text(ping_payload.into()))
        .await
        .unwrap();

    let pong_msg = client_ws.next().await.unwrap().unwrap();
    if let Message::Text(text) = pong_msg {
        assert!(text.contains("pong"));
    } else {
        panic!("Expected pong response");
    }

    // 3. Trigger spatial mutation to generate a GeofenceEvent
    let exec2 = executor.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(50)).await;
        let cmd = Command::parse(&[
            "SET".into(),
            "fleet".into(),
            "drone1".into(),
            "POINT".into(),
            "37.7749".into(),
            "-122.4194".into(),
        ])
        .unwrap();
        exec2.execute(cmd, OutputFormat::Resp).unwrap();
    });

    // 4. Client should receive the GeofenceEvent frame
    let event_msg = client_ws.next().await.unwrap().unwrap();
    if let Message::Text(text) = event_msg {
        assert!(text.contains("drone1"));
    } else {
        panic!("Expected event frame");
    }

    // 5. Client gracefully closes WebSocket
    client_ws.close(None).await.unwrap();
    drop(client_ws);

    // Server session terminates cleanly
    server_task.await.unwrap();

    // 6. Zero Resource Leaks: geofence.subscriber_count() must be strictly 0!
    assert_eq!(geofence.subscriber_count(), 0);
}

#[tokio::test]
async fn test_websocket_abrupt_disconnect_cleanup() {
    let keyspace = Arc::new(Keyspace::new());
    let geofence = Arc::new(GeofenceEngine::new(100));
    let executor = CommandExecutor::new(keyspace, Arc::clone(&geofence));
    let handler = WebSocketHandler::new(executor);

    let (client_io, server_io) = duplex(4096);

    let server_task = tokio::spawn(async move {
        let ws_server = accept_async(server_io).await.expect("Server WS handshake");
        handler
            .handle_session(ws_server, None)
            .await
            .expect("Session handler");
    });

    let (mut client_ws, _) = client_async("ws://localhost/ws/geofence", client_io)
        .await
        .expect("Client WS handshake");

    // Consume welcome frame
    let _ = client_ws.next().await.unwrap().unwrap();
    assert_eq!(geofence.subscriber_count(), 1);

    // Abruptly drop client without sending Close frame
    drop(client_ws);

    // Wait for server task to terminate
    let _ = server_task.await;

    // Subscription must be removed immediately via RAII SubscriptionGuard
    assert_eq!(geofence.subscriber_count(), 0);
}
