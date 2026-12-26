// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Mobile-to-mobile dynamic roaming geofencing engine (`ROAM`).

use std::time::SystemTime;

use super::detect::GeofenceDetect;
use super::event::GeofenceEvent;
use super::fence::GeofenceFence;
use crate::core::collection::Collection;
use crate::core::spatial_query::{QueryTarget, SpatialQuery};
use crate::index::SpatialObject;

/// Proximity tracking engine for dynamic 2D mobile-to-mobile geofences (`ROAM`).
pub struct RoamingTracker;

impl RoamingTracker {
    /// Evaluates roaming proximity transitions between a moving entity and candidate objects in a target collection.
    #[must_use]
    pub fn evaluate(
        fence: &GeofenceFence,
        command: &str,
        previous: Option<&SpatialObject>,
        current: Option<&SpatialObject>,
        target_collection: Option<&Collection>,
        now: SystemTime,
    ) -> Vec<GeofenceEvent> {
        let (Some(roaming), Some(col)) = (&fence.roaming, target_collection) else {
            return Vec::new();
        };

        let active_obj = match (current, previous) {
            (Some(c), _) => c,
            (None, Some(p)) => p,
            (None, None) => return Vec::new(),
        };

        // Query candidates in target collection matching roaming pattern
        let query =
            SpatialQuery::new(QueryTarget::Scan { desc: false }).with_id_pattern(&roaming.pattern);
        let query_result = col.execute(&query, now);
        let candidates: Vec<SpatialObject> = query_result
            .items
            .into_iter()
            .map(|item| item.object)
            .collect();

        let mut events = Vec::new();

        for candidate in candidates {
            let was_near =
                previous.is_some_and(|prev| prev.distance(&candidate.center()) <= roaming.meters);

            let current_dist = current.map(|curr| curr.distance(&candidate.center()));
            let is_near = current_dist.is_some_and(|d| d <= roaming.meters);

            let detect = if !was_near && is_near {
                Some(GeofenceDetect::Enter)
            } else if was_near && !is_near {
                Some(GeofenceDetect::Exit)
            } else if was_near && is_near {
                Some(GeofenceDetect::Inside)
            } else {
                None
            };

            if let Some(d) = detect {
                if fence.detects.contains(&d) {
                    events.push(GeofenceEvent::new(
                        command,
                        Some(fence.id.clone()),
                        &fence.key,
                        &active_obj.id,
                        d,
                        active_obj.clone(),
                        previous.cloned(),
                        current_dist,
                        Some(candidate),
                        now,
                        fence.meta.clone(),
                    ));
                }
            }
        }

        events
    }
}

/// 3D Volumetric proximity tracking engine for dynamic mobile-to-mobile geofences (`ROAM`).
pub struct RoamingTracker3D;

impl RoamingTracker3D {
    /// Evaluates 3D roaming proximity transitions between a moving entity and candidate objects in a target collection.
    #[must_use]
    pub fn evaluate(
        fence: &GeofenceFence,
        command: &str,
        previous: Option<&SpatialObject>,
        current: Option<&SpatialObject>,
        target_collection: Option<&Collection>,
        now: SystemTime,
    ) -> Vec<GeofenceEvent> {
        let (Some(roaming), Some(col)) = (&fence.roaming, target_collection) else {
            return Vec::new();
        };

        let active_obj = match (current, previous) {
            (Some(c), _) => c,
            (None, Some(p)) => p,
            (None, None) => return Vec::new(),
        };

        // Query candidates in target collection matching roaming pattern
        let query =
            SpatialQuery::new(QueryTarget::Scan { desc: false }).with_id_pattern(&roaming.pattern);
        let query_result = col.execute(&query, now);
        let candidates: Vec<SpatialObject> = query_result
            .items
            .into_iter()
            .map(|item| item.object)
            .collect();

        let mut events = Vec::new();

        for candidate in candidates {
            let cand_center = candidate.center();
            let was_near = previous
                .is_some_and(|prev| prev.center().distance_3d(&cand_center) <= roaming.meters);

            let current_dist = current.map(|curr| curr.center().distance_3d(&cand_center));
            let is_near = current_dist.is_some_and(|d| d <= roaming.meters);

            let detect = if !was_near && is_near {
                Some(GeofenceDetect::Enter)
            } else if was_near && !is_near {
                Some(GeofenceDetect::Exit)
            } else if was_near && is_near {
                Some(GeofenceDetect::Inside)
            } else {
                None
            };

            if let Some(d) = detect {
                if fence.detects.contains(&d) {
                    events.push(GeofenceEvent::new(
                        command,
                        Some(fence.id.clone()),
                        &fence.key,
                        &active_obj.id,
                        d,
                        active_obj.clone(),
                        previous.cloned(),
                        current_dist,
                        Some(candidate),
                        now,
                        fence.meta.clone(),
                    ));
                }
            }
        }

        events
    }
}
