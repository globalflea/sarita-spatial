// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Single-fence transition and roaming evaluation logic.

use std::time::SystemTime;

use super::event::GeofenceEvent;
use super::fence::GeofenceFence;
use super::roaming::{RoamingTracker, RoamingTracker3D};
use super::transition::TransitionDetector;
use super::transition_3d::TransitionDetector3D;
use crate::core::collection::Collection;
use crate::core::spatial_query::QueryTarget;
use crate::index::SpatialObject;

/// Evaluates a single `GeofenceFence` against a mutation event.
#[must_use]
pub fn evaluate_fence(
    fence: &GeofenceFence,
    command: &str,
    previous: Option<&SpatialObject>,
    current: Option<&SpatialObject>,
    target_collection: Option<&Collection>,
    now: SystemTime,
) -> Vec<GeofenceEvent> {
    let is_3d = is_3d_fence_or_objects(fence, previous, current);

    // Roaming fence proximity evaluation
    if fence.roaming.is_some() {
        return if is_3d {
            RoamingTracker3D::evaluate(fence, command, previous, current, target_collection, now)
        } else {
            RoamingTracker::evaluate(fence, command, previous, current, target_collection, now)
        };
    }

    // Static boundary or radius transition evaluation
    let detect = if is_3d {
        TransitionDetector3D::evaluate(fence, previous, current)
    } else {
        TransitionDetector::evaluate(fence, previous, current)
    };

    let Some(d) = detect else {
        return Vec::new();
    };

    let active = match (current, previous) {
        (Some(c), _) => c,
        (None, Some(p)) => p,
        (None, None) => return Vec::new(),
    };

    let mut dist = None;
    if let QueryTarget::Nearby { point, .. } = &fence.query.target {
        dist = if point.z.is_some() {
            Some(active.distance_3d(point))
        } else {
            Some(active.distance(point))
        };
    }

    vec![GeofenceEvent::new(
        command,
        Some(fence.id.clone()),
        &fence.key,
        &active.id,
        d,
        active.clone(),
        previous.cloned(),
        dist,
        None,
        now,
        fence.meta.clone(),
    )]
}

/// Tests if fence target geometry or mutated objects involve 3D coordinates.
#[must_use]
pub fn is_3d_fence_or_objects(
    fence: &GeofenceFence,
    previous: Option<&SpatialObject>,
    current: Option<&SpatialObject>,
) -> bool {
    match &fence.query.target {
        QueryTarget::Within(geom) | QueryTarget::Intersects(geom) => {
            if geom.as_box3d().is_some()
                || geom.as_prism3d().is_some()
                || geom.as_sphere3d().is_some()
                || geom.as_cylinder3d().is_some()
            {
                return true;
            }
        }
        QueryTarget::Nearby { point, .. } => {
            if point.z.is_some() {
                return true;
            }
        }
        QueryTarget::Scan { .. } | QueryTarget::Search { .. } => {}
    }
    if previous.is_some_and(SpatialObject::is_3d) {
        return true;
    }
    if current.is_some_and(SpatialObject::is_3d) {
        return true;
    }
    false
}
