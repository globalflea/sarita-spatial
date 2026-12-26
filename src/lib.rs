// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! # Sarita Spatial
//!
//! Enterprise-grade, high-performance in-memory spatial database, 2D/3D volumetric index,
//! and real-time geofence engine written in 100% pure Rust 2024.
//!
//! ## Core Architecture
//! - [`geometry`]: WGS84 geodesics, 2D/3D spatial primitives, polygon clipping, and encoders.
//! - [`error`]: Strongly typed domain errors and results.

#![deny(unsafe_code)]
#![warn(missing_docs)]
#![allow(clippy::return_self_not_must_use)]

pub mod core;
pub mod error;
pub mod geofence;
pub mod geometry;
pub mod index;
#[cfg(feature = "server")]
pub mod server;
#[cfg(feature = "async")]
pub mod storage;

pub use error::{Result, SpatialError};
