// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Central coordination engine for persistent hooks, real-time subscriptions, and event dispatch.

use std::collections::HashMap;
use std::sync::Arc;
#[cfg(feature = "async")]
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use parking_lot::RwLock;
#[cfg(feature = "async")]
use tokio::sync::mpsc;

use super::evaluator::evaluate_fence;
use super::event::GeofenceEvent;
use super::fence::GeofenceFence;
use super::history::GeofenceEventHistory;
use crate::core::collection::Collection;
use crate::core::glob::Glob;
use crate::index::SpatialObject;

struct EngineState {
    hooks: HashMap<String, GeofenceFence>,
    #[cfg(feature = "async")]
    subscribers: HashMap<String, (GeofenceFence, mpsc::UnboundedSender<GeofenceEvent>)>,
    event_history: GeofenceEventHistory,
}

/// Thread-safe coordinator managing all registered geofences, static hooks, and real-time streaming subscriptions.
#[derive(Clone)]
pub struct GeofenceEngine {
    state: Arc<RwLock<EngineState>>,
    #[cfg(feature = "async")]
    next_subscriber_id: Arc<AtomicU64>,
}

impl Default for GeofenceEngine {
    fn default() -> Self {
        Self::new(10_000)
    }
}

impl GeofenceEngine {
    /// Initializes a new `GeofenceEngine`.
    #[must_use]
    pub fn new(history_capacity: usize) -> Self {
        Self {
            state: Arc::new(RwLock::new(EngineState {
                hooks: HashMap::new(),
                #[cfg(feature = "async")]
                subscribers: HashMap::new(),
                event_history: GeofenceEventHistory::new(history_capacity),
            })),
            #[cfg(feature = "async")]
            next_subscriber_id: Arc::new(AtomicU64::new(1)),
        }
    }

    /// Registers or updates a persistent webhook or geofence channel.
    pub fn set_hook(&self, fence: GeofenceFence) {
        self.state.write().hooks.insert(fence.id.clone(), fence);
    }

    /// Removes a webhook by name.
    pub fn del_hook(&self, id: &str) -> bool {
        self.state.write().hooks.remove(id).is_some()
    }

    /// Retrieves a hook by name.
    #[must_use]
    pub fn get_hook(&self, id: &str) -> Option<GeofenceFence> {
        self.state.read().hooks.get(id).cloned()
    }

    /// Lists registered hooks matching an optional glob wildcard pattern.
    #[must_use]
    pub fn list_hooks(&self, pattern: &str) -> Vec<GeofenceFence> {
        let glob = Glob::new(pattern);
        let mut result: Vec<GeofenceFence> = self
            .state
            .read()
            .hooks
            .values()
            .filter(|f| glob.matches(&f.id))
            .cloned()
            .collect();
        result.sort_by(|a, b| a.id.cmp(&b.id));
        result
    }

    /// Number of active hooks.
    #[must_use]
    pub fn hook_count(&self) -> usize {
        self.state.read().hooks.len()
    }

    /// Number of active live streaming subscribers.
    #[cfg(feature = "async")]
    #[must_use]
    pub fn subscriber_count(&self) -> usize {
        self.state.read().subscribers.len()
    }

    /// Clears all hooks and finishes all active client subscriptions.
    pub fn clear(&self) {
        let mut state = self.state.write();
        state.hooks.clear();
        #[cfg(feature = "async")]
        state.subscribers.clear();
        state.event_history.clear();
    }

    /// Number of recorded events currently retained in the replay history buffer.
    #[must_use]
    pub fn history_count(&self) -> usize {
        self.state.read().event_history.count()
    }

    /// Queries the event replay buffer for historical events occurring after `since`.
    #[must_use]
    pub fn historical_events(
        &self,
        since: SystemTime,
        fence: Option<&GeofenceFence>,
    ) -> Vec<GeofenceEvent> {
        self.state.read().event_history.events(since, fence)
    }

    /// Returns the target collection key if any active hook or subscriber on `key` uses `ROAM`.
    #[must_use]
    pub fn roaming_target_key(&self, key: &str) -> Option<String> {
        let state = self.state.read();
        for fence in state.hooks.values() {
            if let Some(ref roam) = fence.roaming {
                if fence.key == "*" || fence.key == key || Glob::new(&fence.key).matches(key) {
                    return Some(roam.target_key.clone());
                }
            }
        }
        #[cfg(feature = "async")]
        for (fence, _) in state.subscribers.values() {
            if let Some(ref roam) = fence.roaming {
                if fence.key == "*" || fence.key == key || Glob::new(&fence.key).matches(key) {
                    return Some(roam.target_key.clone());
                }
            }
        }
        None
    }

    /// Subscribes to real-time geofence events matching `fence`.
    #[cfg(feature = "async")]
    pub fn subscribe(
        &self,
        fence: GeofenceFence,
        since: Option<SystemTime>,
    ) -> (String, mpsc::UnboundedReceiver<GeofenceEvent>) {
        let sub_id = format!(
            "sub_{}",
            self.next_subscriber_id.fetch_add(1, Ordering::Relaxed)
        );
        let (tx, rx) = mpsc::unbounded_channel();

        let mut state = self.state.write();

        // Replay historical missed events if requested
        if let Some(s) = since {
            let missed = state.event_history.events(s, Some(&fence));
            for event in missed {
                let _ = tx.send(event);
            }
        }

        state.subscribers.insert(sub_id.clone(), (fence, tx));
        (sub_id, rx)
    }

    /// Unsubscribes an active live client stream.
    #[cfg(feature = "async")]
    pub fn unsubscribe(&self, id: &str) {
        self.state.write().subscribers.remove(id);
    }

    /// Evaluates all active hooks and subscriptions against an object mutation event.
    pub fn evaluate(
        &self,
        command: &str,
        key: &str,
        previous: Option<&SpatialObject>,
        current: Option<&SpatialObject>,
        target_collection: Option<&Collection>,
        now: SystemTime,
    ) -> Vec<GeofenceEvent> {
        let mut all_events = Vec::new();

        // Step 1: Collect hooks to evaluate and purge expired hooks
        let active_hooks = {
            let mut state = self.state.write();
            let mut to_evaluate = Vec::new();
            state.hooks.retain(|_, fence| {
                if fence.is_expired(now) {
                    false
                } else {
                    if fence.key == "*" || fence.key == key || Glob::new(&fence.key).matches(key) {
                        to_evaluate.push(fence.clone());
                    }
                    true
                }
            });
            to_evaluate
        };

        for fence in active_hooks {
            let events = evaluate_fence(&fence, command, previous, current, target_collection, now);
            all_events.extend(events);
        }

        // Step 2: Evaluate live streaming subscribers and drop disconnected ones
        #[cfg(feature = "async")]
        let mut dead_subscribers = Vec::new();
        #[cfg(feature = "async")]
        {
            let state = self.state.read();
            for (sub_id, (fence, tx)) in &state.subscribers {
                if fence.is_expired(now) {
                    continue;
                }
                if fence.key != "*" && fence.key != key && !Glob::new(&fence.key).matches(key) {
                    continue;
                }

                let events =
                    evaluate_fence(fence, command, previous, current, target_collection, now);
                for event in events {
                    if tx.send(event.clone()).is_err() {
                        dead_subscribers.push(sub_id.clone());
                        break;
                    }
                    if !is_duplicate_event(&all_events, &event) {
                        all_events.push(event);
                    }
                }
            }
        }

        // Prune disconnected subscribers
        #[cfg(feature = "async")]
        if !dead_subscribers.is_empty() {
            let mut state = self.state.write();
            for sub_id in dead_subscribers {
                state.subscribers.remove(&sub_id);
            }
        }

        // Step 3: Record unique generated events in replay history buffer
        {
            let mut state = self.state.write();
            for event in &all_events {
                state.event_history.append(event.clone());
            }
        }

        all_events
    }
}

#[cfg(feature = "async")]
fn is_duplicate_event(existing: &[GeofenceEvent], candidate: &GeofenceEvent) -> bool {
    existing.iter().any(|e| {
        e.command == candidate.command
            && e.key == candidate.key
            && e.id == candidate.id
            && e.detect == candidate.detect
            && e.hook == candidate.hook
            && e.nearby_object.as_ref().map(|o| &o.id)
                == candidate.nearby_object.as_ref().map(|o| &o.id)
    })
}
