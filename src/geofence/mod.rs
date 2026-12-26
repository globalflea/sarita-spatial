// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Real-time spatial event streaming, geofencing, and proximity detection.

pub mod detect;
pub mod engine;
pub mod evaluator;
pub mod event;
pub mod fence;
pub mod history;
pub mod roaming;
pub mod transition;
pub mod transition_3d;

pub use detect::GeofenceDetect;
pub use engine::GeofenceEngine;
pub use evaluator::{evaluate_fence, is_3d_fence_or_objects};
pub use event::{GeofenceEvent, GeofenceTransition};
pub use fence::{GeofenceFence, RoamingConfig};
pub use history::GeofenceEventHistory;
pub use roaming::{RoamingTracker, RoamingTracker3D};
pub use transition::TransitionDetector;
pub use transition_3d::{TransitionDetector3D, segment_intersects_cylinder3d};
