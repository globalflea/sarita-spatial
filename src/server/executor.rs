// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Command executor dispatching against Keyspace and GeofenceEngine.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use tokio::sync::mpsc;

use super::command::{Command, OutputFormat};
use super::resp::RespValue;
use crate::core::QueryResult;
use crate::core::keyspace::Keyspace;
use crate::core::spatial_query::QueryOutput;
use crate::error::SpatialError;
use crate::geofence::{GeofenceDetect, GeofenceEngine, GeofenceEvent, GeofenceFence};
use crate::geometry::SpatialGeometry;
use crate::index::SpatialObject;

static FENCE_SUB_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Execution outcome of a command.
pub enum ExecutionResult {
    /// Immediate synchronous RESP response.
    Response(RespValue),
    /// Streaming geofence subscription initiating continuous event egress.
    FenceSubscription {
        /// Fence specification.
        fence: Box<GeofenceFence>,
        /// Unique subscription identifier.
        sub_id: String,
        /// Event channel receiver.
        receiver: mpsc::UnboundedReceiver<GeofenceEvent>,
    },
}

/// Thread-safe coordinator executing spatial database and geofence operations.
#[derive(Clone)]
pub struct CommandExecutor {
    /// Primary in-memory spatial keyspace.
    pub keyspace: Arc<Keyspace>,
    /// Real-time geofencing and webhook engine.
    pub geofence: Arc<GeofenceEngine>,
}

impl CommandExecutor {
    /// Creates a new `CommandExecutor`.
    #[must_use]
    pub fn new(keyspace: Arc<Keyspace>, geofence: Arc<GeofenceEngine>) -> Self {
        Self { keyspace, geofence }
    }

    /// Executes a parsed `Command` returning an `ExecutionResult`.
    ///
    /// # Errors
    /// Returns `SpatialError` if query execution or serialization fails.
    #[allow(clippy::too_many_lines)]
    pub fn execute(
        &self,
        cmd: Command,
        fmt: OutputFormat,
    ) -> Result<ExecutionResult, SpatialError> {
        match cmd {
            Command::Ping => Ok(ExecutionResult::Response(match fmt {
                OutputFormat::Resp => RespValue::pong(),
                OutputFormat::Json => {
                    RespValue::BulkString(Some(b"{\"ok\":true,\"ping\":\"pong\"}".to_vec()))
                }
            })),
            Command::Echo(msg) => Ok(ExecutionResult::Response(RespValue::BulkString(Some(
                msg.into_bytes(),
            )))),
            Command::Output(_) => Ok(ExecutionResult::Response(RespValue::ok())),
            Command::FlushDb => {
                self.keyspace.flush_all();
                self.geofence.clear();
                Ok(ExecutionResult::Response(RespValue::ok()))
            }
            Command::Set {
                key,
                id,
                geometry,
                fields,
                ttl_secs,
            } => {
                let now = SystemTime::now();
                let expires_at = ttl_secs.map(|s| now + Duration::from_secs(s));
                let prev = self.keyspace.get(&key, &id, now);
                let new_obj = SpatialObject {
                    id: id.clone(),
                    geometry,
                    fields,
                    expires_at,
                };
                self.keyspace.set(&key, new_obj.clone());
                let target_col = self
                    .geofence
                    .roaming_target_key(&key)
                    .and_then(|tk| self.keyspace.collection_snapshot(&tk));
                self.geofence.evaluate(
                    "set",
                    &key,
                    prev.as_ref(),
                    Some(&new_obj),
                    target_col.as_ref(),
                    now,
                );
                Ok(ExecutionResult::Response(RespValue::ok()))
            }
            Command::Get {
                key,
                id,
                with_fields,
            } => {
                let obj = self.keyspace.get(&key, &id, SystemTime::now());
                let resp = match obj {
                    None => RespValue::null(),
                    Some(o) => {
                        let json = if with_fields {
                            o.to_geojson()
                        } else {
                            serde_json::to_string(&o.geometry).unwrap_or_default()
                        };
                        RespValue::BulkString(Some(json.into_bytes()))
                    }
                };
                Ok(ExecutionResult::Response(resp))
            }
            Command::Del { key, id } => {
                let prev = self.keyspace.delete(&key, &id);
                if let Some(ref obj) = prev {
                    self.geofence
                        .evaluate("del", &key, Some(obj), None, None, SystemTime::now());
                }
                let count = i64::from(prev.is_some());
                Ok(ExecutionResult::Response(RespValue::Integer(count)))
            }
            Command::Drop { key } => {
                let dropped = Keyspace::drop(&self.keyspace, &key);
                if dropped {
                    self.geofence
                        .evaluate("drop", &key, None, None, None, SystemTime::now());
                    Ok(ExecutionResult::Response(RespValue::ok()))
                } else {
                    Ok(ExecutionResult::Response(RespValue::Error(
                        "ERR collection not found".to_string(),
                    )))
                }
            }
            Command::Keys { pattern } => {
                let cols = self.keyspace.keys(&pattern);
                let items = cols
                    .into_iter()
                    .map(|c| RespValue::BulkString(Some(c.into_bytes())))
                    .collect();
                Ok(ExecutionResult::Response(RespValue::Array(Some(items))))
            }
            Command::FSet {
                key,
                id,
                field,
                value,
            } => {
                let now = SystemTime::now();
                let ok = if let Some(prev_obj) = self.keyspace.get(&key, &id, now) {
                    let mut obj = prev_obj.clone();
                    obj.fields.set(field, value);
                    self.keyspace.set(&key, obj.clone());
                    let target_col = self
                        .geofence
                        .roaming_target_key(&key)
                        .and_then(|tk| self.keyspace.collection_snapshot(&tk));
                    self.geofence.evaluate(
                        "fset",
                        &key,
                        Some(&prev_obj),
                        Some(&obj),
                        target_col.as_ref(),
                        now,
                    );
                    true
                } else {
                    false
                };
                Ok(ExecutionResult::Response(RespValue::Integer(i64::from(ok))))
            }
            Command::FGet { key, id, field } => {
                let val = self
                    .keyspace
                    .get(&key, &id, SystemTime::now())
                    .and_then(|o| o.fields.get(&field).cloned());
                let resp = match val {
                    Some(v) => {
                        let s = match v {
                            crate::index::FieldValue::Number(n) => n.to_string(),
                            crate::index::FieldValue::String(s) => s,
                            crate::index::FieldValue::Boolean(b) => b.to_string(),
                            crate::index::FieldValue::Json(j) => j.to_string(),
                            crate::index::FieldValue::Null => "null".to_string(),
                            crate::index::FieldValue::Array(_)
                            | crate::index::FieldValue::Object(_) => {
                                serde_json::to_string(&v).unwrap_or_default()
                            }
                        };
                        RespValue::BulkString(Some(s.into_bytes()))
                    }
                    None => RespValue::null(),
                };
                Ok(ExecutionResult::Response(resp))
            }
            Command::Expire { key, id, ttl_secs } => {
                let now = SystemTime::now();
                let ok = self
                    .keyspace
                    .expire(&key, &id, Duration::from_secs(ttl_secs), now);
                Ok(ExecutionResult::Response(RespValue::Integer(i64::from(ok))))
            }
            Command::Ttl { key, id } => {
                let resp = match self.keyspace.get(&key, &id, SystemTime::now()) {
                    None => RespValue::Integer(-2),
                    Some(o) => match o.expires_at {
                        None => RespValue::Integer(-1),
                        Some(t) => {
                            let now = SystemTime::now();
                            let secs = t.duration_since(now).map_or(0, |d| d.as_secs());
                            RespValue::Integer(secs as i64)
                        }
                    },
                };
                Ok(ExecutionResult::Response(resp))
            }
            Command::Query {
                key,
                query,
                is_fence,
                roaming,
            } => {
                if is_fence {
                    let sub_id = format!(
                        "fence_{}",
                        FENCE_SUB_COUNTER.fetch_add(1, Ordering::Relaxed)
                    );
                    let mut fence =
                        GeofenceFence::new(sub_id, key, query).with_detects(GeofenceDetect::all());
                    if let Some(r) = roaming {
                        fence = fence.with_roaming(r);
                    }
                    let (sub_id, receiver) = self.geofence.subscribe(fence.clone(), None);
                    Ok(ExecutionResult::FenceSubscription {
                        fence: Box::new(fence),
                        sub_id,
                        receiver,
                    })
                } else {
                    let res = self
                        .keyspace
                        .execute(&key, &query, SystemTime::now())
                        .unwrap_or_else(|| QueryResult {
                            items: Vec::new(),
                            total_count: 0,
                            next_cursor: 0,
                            elapsed: Duration::ZERO,
                        });
                    Ok(ExecutionResult::Response(Self::format_query_result(
                        res,
                        &query.output,
                    )))
                }
            }
            Command::SetHook {
                id,
                key,
                query,
                detects,
                endpoints,
            } => {
                let mut fence = GeofenceFence::new(id, key, query).with_detects(detects);
                fence.endpoints = endpoints;
                self.geofence.set_hook(fence);
                Ok(ExecutionResult::Response(RespValue::ok()))
            }
            Command::DelHook { id } => {
                let ok = self.geofence.del_hook(&id);
                if ok {
                    Ok(ExecutionResult::Response(RespValue::ok()))
                } else {
                    Ok(ExecutionResult::Response(RespValue::Error(
                        "ERR hook not found".to_string(),
                    )))
                }
            }
            Command::Hooks { pattern } => {
                let list = self.geofence.list_hooks(&pattern);
                let items: Vec<RespValue> = list
                    .into_iter()
                    .map(|f| RespValue::BulkString(Some(f.id.into_bytes())))
                    .collect();
                Ok(ExecutionResult::Response(RespValue::Array(Some(items))))
            }
        }
    }

    fn format_query_result(res: QueryResult, output: &QueryOutput) -> RespValue {
        if *output == QueryOutput::Count {
            return RespValue::Integer(res.total_count as i64);
        }
        let items = res
            .items
            .into_iter()
            .map(|it| {
                let primary = match output {
                    QueryOutput::Ids => it.object.id.clone(),
                    QueryOutput::Points => {
                        let pt = it.object.center();
                        format!("{},{}", pt.y, pt.x)
                    }
                    QueryOutput::Bounds => {
                        let r = it.object.geometry.bounding_rect();
                        format!("{},{},{},{}", r.min.y, r.min.x, r.max.y, r.max.x)
                    }
                    QueryOutput::Hashes(_) => it.format(*output),
                    QueryOutput::Objects | QueryOutput::Count => it.object.to_geojson(),
                };
                let has_extra_fields = *output != QueryOutput::Objects
                    && it.fields.as_ref().is_some_and(|f| !f.is_empty());
                if it.distance.is_none() && !has_extra_fields {
                    RespValue::BulkString(Some(primary.into_bytes()))
                } else {
                    let mut entry = vec![RespValue::BulkString(Some(primary.into_bytes()))];
                    if let Some(d) = it.distance {
                        entry.push(RespValue::BulkString(Some(d.to_string().into_bytes())));
                    }
                    if has_extra_fields {
                        if let Some(ref f) = it.fields {
                            entry.push(RespValue::BulkString(Some(f.to_string().into_bytes())));
                        }
                    }
                    RespValue::Array(Some(entry))
                }
            })
            .collect();
        RespValue::Array(Some(items))
    }
}
