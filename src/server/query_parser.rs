// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Parser helpers for spatial query options, bounding boxes, and geometry payloads.

use std::collections::HashSet;

use super::command::Command;
use crate::core::spatial_query::{QueryOutput, QueryTarget, SpatialQuery};
use crate::core::where_clause::{ComparisonOp, WhereClause};
use crate::error::SpatialError;
use crate::geofence::{GeofenceDetect, RoamingConfig};
use crate::geometry::{BingQuadKey, GeoJSONParser, Geohash, Point, Polygon, Rect};
use crate::index::{FieldValue, GeometryKind};

/// Parses `SCAN` (`is_search = false`) or `SEARCH` (`is_search = true`) commands.
///
/// # Errors
/// Returns `SpatialError::ProtocolError` if key is missing or options are invalid.
pub fn parse_scan_query(args: &[String], is_search: bool) -> Result<Command, SpatialError> {
    if args.is_empty() {
        return Err(SpatialError::ProtocolError(
            "SCAN/SEARCH requires key".to_string(),
        ));
    }
    let target = if is_search {
        QueryTarget::Search { desc: false }
    } else {
        QueryTarget::Scan { desc: false }
    };
    let (query, is_fence) = parse_query_options(&args[1..], Some(target), false)?;
    Ok(Command::Query {
        key: args[0].clone(),
        query,
        is_fence,
        roaming: None,
    })
}

/// Parses `NEARBY` query command.
///
/// # Errors
/// Returns `SpatialError::ProtocolError` if coordinates, radius, or options are invalid.
pub fn parse_nearby_query(args: &[String]) -> Result<Command, SpatialError> {
    if args.is_empty() {
        return Err(SpatialError::ProtocolError(
            "NEARBY requires key".to_string(),
        ));
    }
    let key = args[0].clone();
    let (mut roam_config, mut center_pt, mut radius, mut rem_args, mut idx) =
        (None, Point::new(0.0, 0.0), 1000.0, Vec::new(), 1);

    while idx < args.len() {
        let tok = args[idx].to_uppercase();
        if tok == "POINT" && idx + 2 < args.len() {
            let lat: f64 = args[idx + 1]
                .parse()
                .map_err(|_| SpatialError::ProtocolError("Invalid lat".into()))?;
            let lon: f64 = args[idx + 2]
                .parse()
                .map_err(|_| SpatialError::ProtocolError("Invalid lon".into()))?;
            idx += 3;
            if idx < args.len() && !args[idx].starts_with(|c: char| c.is_alphabetic()) {
                radius = args[idx].parse().unwrap_or(1000.0);
                idx += 1;
            }
            center_pt = Point::new(lon, lat);
        } else if tok == "ROAM" && idx + 3 < args.len() {
            let meters = args[idx + 3].parse().unwrap_or(1000.0);
            roam_config = Some(RoamingConfig::new(
                args[idx + 1].clone(),
                args[idx + 2].clone(),
                meters,
            ));
            idx += 4;
        } else {
            rem_args.push(args[idx].clone());
            idx += 1;
        }
    }

    let target = QueryTarget::Nearby {
        point: center_pt,
        radius: Some(radius),
    };
    let (query, is_fence) = parse_query_options(&rem_args, Some(target), false)?;
    Ok(Command::Query {
        key,
        query,
        is_fence,
        roaming: roam_config,
    })
}

/// Parses `WITHIN` or `INTERSECTS` query commands, supporting options before or after the geometry clause.
///
/// # Errors
/// Returns `SpatialError::ProtocolError` if geometry prefix or options are invalid.
pub fn parse_spatial_geom_query(args: &[String], is_within: bool) -> Result<Command, SpatialError> {
    if args.is_empty() {
        return Err(SpatialError::ProtocolError(
            "Spatial query requires key".to_string(),
        ));
    }
    let (query, is_fence) = parse_query_options(&args[1..], None, is_within)?;
    Ok(Command::Query {
        key: args[0].clone(),
        query,
        is_fence,
        roaming: None,
    })
}

/// Parses standard Tile38 query option flags and optional spatial geometry targets.
///
/// # Errors
/// Returns `SpatialError::ProtocolError` if option or geometry arguments cannot be parsed.
pub fn parse_query_options(
    args: &[String],
    mut target: Option<QueryTarget>,
    is_within: bool,
) -> Result<(SpatialQuery, bool), SpatialError> {
    let (mut cursor, mut limit, mut pattern) = (0, 100, None);
    let (mut no_fields, mut include_distance, mut is_fence) = (false, false, false);
    let (mut output, mut where_clauses, mut i) = (QueryOutput::Objects, Vec::new(), 0);

    while i < args.len() {
        match args[i].to_uppercase().as_str() {
            "CURSOR" if i + 1 < args.len() => {
                cursor = args[i + 1].parse().unwrap_or(0);
                i += 2;
            }
            "LIMIT" if i + 1 < args.len() => {
                limit = args[i + 1].parse().unwrap_or(100);
                i += 2;
            }
            "MATCH" if i + 1 < args.len() => {
                pattern = Some(args[i + 1].clone());
                i += 2;
            }
            "ASC" => {
                if let Some(ref mut t) = target {
                    set_target_order(t, false);
                }
                i += 1;
            }
            "DESC" => {
                if let Some(ref mut t) = target {
                    set_target_order(t, true);
                }
                i += 1;
            }
            "COUNT" => {
                output = QueryOutput::Count;
                i += 1;
            }
            "IDS" => {
                output = QueryOutput::Ids;
                i += 1;
            }
            "OBJECTS" => {
                output = QueryOutput::Objects;
                i += 1;
            }
            "POINTS" => {
                output = QueryOutput::Points;
                i += 1;
            }
            "BOUNDS" => {
                if target.is_none()
                    && i + 4 < args.len()
                    && parse_bounds(&args[i + 1..i + 5]).is_ok()
                {
                    target = Some(make_geom_target(
                        GeometryKind::Rect(parse_bounds(&args[i + 1..i + 5])?),
                        is_within,
                    ));
                    i += 5;
                } else {
                    output = QueryOutput::Bounds;
                    i += 1;
                }
            }
            "OBJECT" | "HASH" | "QUADKEY" if target.is_none() && i + 1 < args.len() => {
                target = Some(make_geom_target(
                    parse_geometry_tokens(&args[i..i + 2])?,
                    is_within,
                ));
                i += 2;
            }
            "TILE" if target.is_none() && i + 3 < args.len() => {
                target = Some(make_geom_target(
                    parse_geometry_tokens(&args[i..i + 4])?,
                    is_within,
                ));
                i += 4;
            }
            "CIRCLE" if target.is_none() && i + 3 < args.len() => {
                let lat: f64 = args[i + 1]
                    .parse()
                    .map_err(|_| SpatialError::ProtocolError("Bad lat".into()))?;
                let lon: f64 = args[i + 2]
                    .parse()
                    .map_err(|_| SpatialError::ProtocolError("Bad lon".into()))?;
                let radius: f64 = args[i + 3]
                    .parse()
                    .map_err(|_| SpatialError::ProtocolError("Bad radius".into()))?;
                target = Some(make_geom_target(
                    GeometryKind::Polygon(circle_polygon(lat, lon, radius)?),
                    is_within,
                ));
                i += 4;
            }
            "HASHES" if i + 1 < args.len() => {
                output =
                    QueryOutput::Hashes(args[i + 1].parse::<usize>().unwrap_or(6).clamp(1, 12));
                i += 2;
            }
            // Refused by name: the last arm would skip it without a word when it follows the geometry.
            "S2CELL" => {
                return Err(SpatialError::ProtocolError(
                    "S2CELL is not supported".to_string(),
                ));
            }
            "NOFIELDS" => {
                no_fields = true;
                i += 1;
            }
            "DISTANCE" => {
                include_distance = true;
                i += 1;
            }
            "FENCE" => {
                is_fence = true;
                i += 1;
            }
            "WHERE" if i + 3 < args.len() => {
                let field = args[i + 1].clone();
                if let Some(op) = parse_comparison_op(&args[i + 2]) {
                    where_clauses.push(WhereClause::Compare {
                        field,
                        op,
                        value: parse_field_value(&args[i + 3]),
                    });
                } else {
                    let min: f64 = args[i + 2].parse().unwrap_or(f64::NEG_INFINITY);
                    let max: f64 = args[i + 3].parse().unwrap_or(f64::INFINITY);
                    where_clauses.push(WhereClause::Range { field, min, max });
                }
                i += 4;
            }
            "WHEREIN" if i + 2 < args.len() => {
                let count: usize = args[i + 2].parse().map_err(|_| {
                    SpatialError::ProtocolError("WHEREIN requires valid count".into())
                })?;
                if i + 3 + count > args.len() {
                    return Err(SpatialError::ProtocolError(
                        "WHEREIN count exceeds arguments".into(),
                    ));
                }
                let values = args[i + 3..i + 3 + count]
                    .iter()
                    .map(|v| parse_field_value(v))
                    .collect();
                where_clauses.push(WhereClause::InSet {
                    field: args[i + 1].clone(),
                    values,
                });
                i += 3 + count;
            }
            other if target.is_none() => {
                return Err(SpatialError::ProtocolError(format!(
                    "Unsupported geometry '{other}'"
                )));
            }
            _ => {
                i += 1;
            }
        }
    }

    let resolved =
        target.ok_or_else(|| SpatialError::ProtocolError("Missing geometry".to_string()))?;
    Ok((
        SpatialQuery {
            target: resolved,
            output,
            cursor,
            limit,
            id_pattern: pattern,
            where_clauses,
            no_fields,
            include_distance,
        },
        is_fence,
    ))
}

fn make_geom_target(geom: GeometryKind, is_within: bool) -> QueryTarget {
    if is_within {
        QueryTarget::Within(geom)
    } else {
        QueryTarget::Intersects(geom)
    }
}

fn set_target_order(target: &mut QueryTarget, desc: bool) {
    if let QueryTarget::Scan { desc: d } | QueryTarget::Search { desc: d } = target {
        *d = desc;
    }
}

fn parse_comparison_op(token: &str) -> Option<ComparisonOp> {
    match token {
        "==" | "=" => Some(ComparisonOp::Equal),
        "!=" => Some(ComparisonOp::NotEqual),
        "<" => Some(ComparisonOp::LessThan),
        "<=" => Some(ComparisonOp::LessThanOrEqual),
        ">" => Some(ComparisonOp::GreaterThan),
        ">=" => Some(ComparisonOp::GreaterThanOrEqual),
        _ => None,
    }
}

fn parse_field_value(raw: &str) -> FieldValue {
    if let Ok(n) = raw.parse::<f64>() {
        FieldValue::Number(n)
    } else if let Ok(b) = raw.parse::<bool>() {
        FieldValue::Boolean(b)
    } else {
        FieldValue::String(raw.to_string())
    }
}

/// Parses `SETHOOK` command.
///
/// # Errors
/// Returns `SpatialError::ProtocolError` if arguments or inner query syntax are invalid.
pub fn parse_sethook(args: &[String]) -> Result<Command, SpatialError> {
    if args.len() < 4 {
        return Err(SpatialError::ProtocolError(
            "SETHOOK requires id, endpoint, command, and key".into(),
        ));
    }
    let (id, endpoint, sub_cmd) = (args[0].clone(), args[1].clone(), args[2].to_uppercase());
    let (mut detects, mut clean_args, mut i) = (HashSet::new(), Vec::new(), 3);
    while i < args.len() {
        if args[i].eq_ignore_ascii_case("DETECT") && i + 1 < args.len() {
            detects = GeofenceDetect::parse(&args[i + 1]);
            i += 2;
        } else {
            clean_args.push(args[i].clone());
            i += 1;
        }
    }
    if detects.is_empty() {
        detects = GeofenceDetect::all();
    }

    let parsed_cmd = match sub_cmd.as_str() {
        "NEARBY" => parse_nearby_query(&clean_args)?,
        "WITHIN" => parse_spatial_geom_query(&clean_args, true)?,
        "INTERSECTS" => parse_spatial_geom_query(&clean_args, false)?,
        "SEARCH" => parse_scan_query(&clean_args, true)?,
        _ => parse_scan_query(&clean_args, false)?,
    };

    if let Command::Query { key, query, .. } = parsed_cmd {
        Ok(Command::SetHook {
            id,
            key,
            query,
            detects,
            endpoints: vec![endpoint],
        })
    } else {
        Err(SpatialError::ProtocolError(
            "Invalid hook query".to_string(),
        ))
    }
}

/// Parses exact geometry tokens (`POINT`, `BOUNDS`, `OBJECT`, `HASH`, `QUADKEY`, `TILE`).
///
/// # Errors
/// Returns `SpatialError::ProtocolError` if coordinates or format are invalid.
pub fn parse_geometry_tokens(args: &[String]) -> Result<GeometryKind, SpatialError> {
    if args.is_empty() {
        return Err(SpatialError::ProtocolError(
            "Missing geometry payload".to_string(),
        ));
    }
    match args[0].to_uppercase().as_str() {
        "POINT" if args.len() >= 3 => {
            let lat: f64 = args[1]
                .parse()
                .map_err(|_| SpatialError::ProtocolError("Invalid lat".into()))?;
            let lon: f64 = args[2]
                .parse()
                .map_err(|_| SpatialError::ProtocolError("Invalid lon".into()))?;
            let mut pt = Point::new(lon, lat);
            pt.z = if args.len() >= 4 {
                args[3].parse().ok()
            } else {
                None
            };
            Ok(GeometryKind::Point(pt))
        }
        "BOUNDS" if args.len() >= 5 => Ok(GeometryKind::Rect(parse_bounds(&args[1..5])?)),
        "OBJECT" if args.len() >= 2 => GeoJSONParser::parse(&args[1]).map_err(|e| {
            SpatialError::ProtocolError(format!("Failed to parse GeoJSON OBJECT: {e}"))
        }),
        "HASH" if args.len() >= 2 => Geohash::bounds(&args[1])
            .map(GeometryKind::Rect)
            .map_err(|e| SpatialError::ProtocolError(format!("Invalid geohash: {e}"))),
        "QUADKEY" if args.len() >= 2 => BingQuadKey::quadkey_to_bounds(&args[1])
            .map(GeometryKind::Rect)
            .map_err(|e| SpatialError::ProtocolError(format!("Invalid quadkey: {e}"))),
        "TILE" if args.len() >= 4 => {
            let x: u64 = args[1]
                .parse()
                .map_err(|_| SpatialError::ProtocolError("Bad tile x".into()))?;
            let y: u64 = args[2]
                .parse()
                .map_err(|_| SpatialError::ProtocolError("Bad tile y".into()))?;
            let z: usize = args[3]
                .parse()
                .map_err(|_| SpatialError::ProtocolError("Bad tile z".into()))?;
            Ok(GeometryKind::Rect(BingQuadKey::tile_xy_to_bounds(x, y, z)))
        }
        other => Err(SpatialError::ProtocolError(format!(
            "Unsupported geometry '{other}'"
        ))),
    }
}

fn parse_bounds(args: &[String]) -> Result<Rect, SpatialError> {
    let min_lat: f64 = args[0]
        .parse()
        .map_err(|_| SpatialError::ProtocolError("Bad minlat".into()))?;
    let min_lon: f64 = args[1]
        .parse()
        .map_err(|_| SpatialError::ProtocolError("Bad minlon".into()))?;
    let max_lat: f64 = args[2]
        .parse()
        .map_err(|_| SpatialError::ProtocolError("Bad maxlat".into()))?;
    let max_lon: f64 = args[3]
        .parse()
        .map_err(|_| SpatialError::ProtocolError("Bad maxlon".into()))?;
    Ok(Rect::new(
        Point::new(min_lon, min_lat),
        Point::new(max_lon, max_lat),
    ))
}

fn circle_polygon(lat: f64, lon: f64, radius: f64) -> Result<Polygon, SpatialError> {
    let mut ring = Vec::with_capacity(33);
    for i in 0..32 {
        let angle = (i as f64) * 2.0 * std::f64::consts::PI / 32.0;
        let d_lat = (radius * angle.cos()) / 111_319.5;
        let d_lon = (radius * angle.sin()) / (111_319.5 * lat.to_radians().cos().max(1e-6));
        ring.push(Point::new(lon + d_lon, lat + d_lat));
    }
    ring.push(ring[0]);
    Polygon::new(ring, Vec::new())
}
