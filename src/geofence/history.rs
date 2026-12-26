// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Circular replay history buffer retaining recent geofence events.

use std::time::SystemTime;

use sarita_core::collections::RingBuffer;

use super::detect::GeofenceDetect;
use super::event::GeofenceEvent;
use super::fence::GeofenceFence;
use super::transition::TransitionDetector;
use super::transition_3d::TransitionDetector3D;
use crate::core::glob::Glob;
use crate::index::SpatialObject;

/// High-performance circular ring buffer storing historical `GeofenceEvent` instances
/// for missed event replay upon subscriber reconnection or stream catch-up.
///
/// Backed by [`sarita_core::collections::RingBuffer`]. History
/// replay filtering accurately evaluates hook identity and
/// pre-exit / crossing spatial transitions without dropping `Exit` or `Cross` events.
#[derive(Debug, Clone)]
pub struct GeofenceEventHistory {
    buffer: RingBuffer<GeofenceEvent>,
}

impl GeofenceEventHistory {
    /// Initializes a new fixed-capacity circular event buffer.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            buffer: RingBuffer::new(capacity.max(1)),
        }
    }

    /// Number of recorded events currently retained in the replay history buffer.
    #[must_use]
    pub const fn count(&self) -> usize {
        self.buffer.len()
    }

    /// Maximum capacity of the ring buffer.
    #[must_use]
    pub const fn capacity(&self) -> usize {
        self.buffer.capacity()
    }

    /// Returns `true` if the history buffer is empty.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// Appends a new `GeofenceEvent` to the history buffer, evicting the oldest entry if full.
    pub fn append(&mut self, event: GeofenceEvent) {
        self.buffer.push(event);
    }

    /// Clears all historical events from the buffer.
    pub fn clear(&mut self) {
        self.buffer.clear();
    }

    /// Retrieves all events occurring strictly after `since`, optionally filtered by `fence`.
    ///
    /// 1. Matches events emitted directly by the same hook (`event.hook == Some(f.id)`) immediately,
    ///    preserving `Exit`, `Cross`, and `Outside` events.
    /// 2. Rejects events from other named hooks when querying a specific hook.
    /// 3. Evaluates subscriber spatial replay against `previous_object` for `Exit` and trajectory
    ///    segments for `Cross`.
    #[must_use]
    pub fn events(&self, since: SystemTime, fence: Option<&GeofenceFence>) -> Vec<GeofenceEvent> {
        let mut matched = Vec::new();

        for event in &self.buffer {
            if event.timestamp <= since {
                continue;
            }

            if let Some(f) = fence {
                // 1. Key glob matching
                if f.key != "*" && f.key != event.key && !Glob::new(&f.key).matches(&event.key) {
                    continue;
                }

                // 2. Detect enum matching
                if !f.detects.contains(&event.detect) {
                    continue;
                }

                // 3. ID pattern matching
                if let Some(ref pattern) = f.query.id_pattern {
                    if !Glob::new(pattern).matches(&event.id) {
                        continue;
                    }
                }

                // 4. Direct hook identity match (includes Exit/Cross/Outside for that hook immediately)
                if !f.id.is_empty() && event.hook.as_deref() == Some(f.id.as_str()) {
                    matched.push(event.clone());
                    continue;
                }

                // 5. Prevent cross-hook contamination while allowing subscriber fences to match spatially
                if let Some(ref hook_id) = event.hook {
                    if !hook_id.is_empty()
                        && !f.id.is_empty()
                        && hook_id != &f.id
                        && !is_subscriber_id(&f.id)
                    {
                        continue;
                    }
                }

                // 6. Spatial criteria verification
                if !matches_event_spatial(f, event) {
                    continue;
                }
            }

            matched.push(event.clone());
        }

        matched
    }
}

fn is_subscriber_id(id: &str) -> bool {
    id.starts_with("sub_") || id.starts_with("ws_") || id.starts_with("fence_")
}

fn matches_event_spatial(fence: &GeofenceFence, event: &GeofenceEvent) -> bool {
    let is_3d = TransitionDetector3D::is_3d_target(&fence.query.target)
        || event.object.is_3d()
        || event
            .previous_object
            .as_ref()
            .is_some_and(SpatialObject::is_3d);

    match event.detect {
        GeofenceDetect::Exit => {
            let ref_obj = event.previous_object.as_ref().unwrap_or(&event.object);
            if is_3d {
                TransitionDetector3D::matches_spatial_3d(&fence.query.target, ref_obj)
            } else {
                TransitionDetector::matches_spatial(&fence.query.target, ref_obj)
            }
        }
        GeofenceDetect::Cross => {
            if let Some(ref prev) = event.previous_object {
                if is_3d {
                    TransitionDetector3D::check_crossing_3d(
                        &fence.query.target,
                        &prev.center(),
                        &event.object.center(),
                    )
                } else {
                    TransitionDetector::check_crossing(
                        &fence.query.target,
                        &prev.center(),
                        &event.object.center(),
                    )
                }
            } else {
                false
            }
        }
        GeofenceDetect::Outside => true,
        GeofenceDetect::Enter | GeofenceDetect::Inside => {
            if is_3d {
                TransitionDetector3D::matches_spatial_3d(&fence.query.target, &event.object)
            } else {
                TransitionDetector::matches_spatial(&fence.query.target, &event.object)
            }
        }
    }
}

impl Default for GeofenceEventHistory {
    fn default() -> Self {
        Self::new(10_000)
    }
}
