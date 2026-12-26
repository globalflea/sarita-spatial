// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Wire protocol servers and session dispatch for RESP and WebSocket interfaces.

pub mod app;
pub mod command;
pub mod command_parser;
pub mod executor;
pub mod query_parser;
pub mod resp;
pub mod routes;
pub mod session;
pub mod websocket;

pub use app::{AppState, create_router};
pub use command::{Command, OutputFormat};
pub use executor::{CommandExecutor, ExecutionResult};
pub use resp::{RespParser, RespValue};
pub use session::{Session, SubscriptionGuard};
pub use websocket::WebSocketHandler;
