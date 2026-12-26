// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! TCP client connection session handling and live geofence event streaming.

use std::sync::Arc;

use bytes::BytesMut;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use super::command::{Command, OutputFormat};
use super::executor::{CommandExecutor, ExecutionResult};
use super::resp::{RespParser, RespValue};
use crate::error::SpatialError;
use crate::geofence::GeofenceEngine;

/// RAII guard ensuring automatic and leak-free geofence unsubscription on connection drop.
///
/// Guarantees that unexpected disconnections,
/// I/O errors, and socket terminations immediately deregister the subscriber.
pub struct SubscriptionGuard {
    sub_id: String,
    geofence: Arc<GeofenceEngine>,
}

impl SubscriptionGuard {
    /// Creates a new subscription drop guard.
    #[must_use]
    pub fn new(sub_id: String, geofence: Arc<GeofenceEngine>) -> Self {
        Self { sub_id, geofence }
    }

    /// Returns the active subscription identifier.
    #[must_use]
    pub fn sub_id(&self) -> &str {
        &self.sub_id
    }
}

impl Drop for SubscriptionGuard {
    fn drop(&mut self) {
        self.geofence.unsubscribe(&self.sub_id);
    }
}

/// Manages an individual client connection session over a duplex byte stream.
pub struct Session {
    executor: CommandExecutor,
    output_format: OutputFormat,
}

impl Session {
    /// Creates a new client session.
    #[must_use]
    pub fn new(executor: CommandExecutor) -> Self {
        Self {
            executor,
            output_format: OutputFormat::Resp,
        }
    }

    /// Runs the request-response and event streaming loop on a generic duplex stream.
    ///
    /// # Errors
    /// Returns `SpatialError` if underlying I/O fails or protocol parsing errors occur.
    pub async fn run<S>(&mut self, mut stream: S) -> Result<(), SpatialError>
    where
        S: AsyncRead + AsyncWrite + Unpin,
    {
        let mut in_buffer = BytesMut::with_capacity(4096);
        let mut read_buf = [0u8; 2048];

        loop {
            // Check if there are complete commands ready in the buffer
            while let Some(args) = RespParser::parse(&mut in_buffer)? {
                let cmd = match Command::parse(&args) {
                    Ok(c) => c,
                    Err(e) => {
                        let err_resp = RespValue::Error(e.to_string());
                        let bytes = err_resp.to_bytes();
                        stream.write_all(&bytes).await?;
                        continue;
                    }
                };

                if let Command::Output(fmt) = cmd {
                    self.output_format = fmt;
                    let bytes = RespValue::ok().to_bytes();
                    stream.write_all(&bytes).await?;
                    continue;
                }

                let result = self.executor.execute(cmd, self.output_format)?;
                match result {
                    ExecutionResult::Response(resp) => {
                        let bytes = resp.to_bytes();
                        stream.write_all(&bytes).await?;
                    }
                    ExecutionResult::FenceSubscription {
                        sub_id,
                        mut receiver,
                        ..
                    } => {
                        // Enter live streaming mode
                        let _guard = SubscriptionGuard::new(
                            sub_id.clone(),
                            Arc::clone(&self.executor.geofence),
                        );
                        let ack = RespValue::ok().to_bytes();
                        stream.write_all(&ack).await?;

                        loop {
                            tokio::select! {
                                maybe_event = receiver.recv() => {
                                    let Some(event) = maybe_event else { break; };
                                    let json_str = event.to_json();
                                    let frame = match self.output_format {
                                        OutputFormat::Resp => {
                                            RespValue::BulkString(Some(json_str.into_bytes())).to_bytes()
                                        }
                                        OutputFormat::Json => {
                                            let mut b = json_str.into_bytes();
                                            b.extend_from_slice(b"\r\n");
                                            b
                                        }
                                    };
                                    if stream.write_all(&frame).await.is_err() {
                                        break; // Broken socket - exit loop, dropping _guard
                                    }
                                }
                                read_res = stream.read(&mut read_buf) => {
                                    match read_res {
                                        Ok(0) | Err(_) => break, // Socket closed or EOF - exit loop, dropping _guard
                                        Ok(_) => {}
                                    }
                                }
                            }
                        }
                        return Ok(());
                    }
                }
            }

            // Read more data from socket
            let bytes_read = stream.read(&mut read_buf).await?;
            if bytes_read == 0 {
                // Client closed socket connection
                break;
            }
            in_buffer.extend_from_slice(&read_buf[..bytes_read]);
        }

        Ok(())
    }
}
