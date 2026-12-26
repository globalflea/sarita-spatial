// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Token parsing and dispatch logic for commands.

use super::command::{Command, OutputFormat};
use super::query_parser::{
    parse_geometry_tokens, parse_nearby_query, parse_scan_query, parse_sethook,
    parse_spatial_geom_query,
};
use crate::error::SpatialError;
use crate::index::FieldMap;

/// Parses argument tokens into a `Command`.
///
/// # Errors
/// Returns `SpatialError::ProtocolError` if command syntax or arguments are invalid.
pub fn parse_tokens(args: &[String]) -> Result<Command, SpatialError> {
    if args.is_empty() {
        return Err(SpatialError::ProtocolError("Empty command".to_string()));
    }

    let cmd_name = args[0].to_uppercase();
    match cmd_name.as_str() {
        "PING" => Ok(Command::Ping),
        "ECHO" => Ok(Command::Echo(args.get(1).cloned().unwrap_or_default())),
        "OUTPUT" => {
            let fmt = match args.get(1).map(|s| s.to_lowercase()).as_deref() {
                Some("json") => OutputFormat::Json,
                _ => OutputFormat::Resp,
            };
            Ok(Command::Output(fmt))
        }
        "FLUSHDB" => Ok(Command::FlushDb),
        "SET" => parse_set(&args[1..]),
        "GET" => parse_get(&args[1..]),
        "DEL" => parse_del(&args[1..]),
        "DROP" => {
            let key = args
                .get(1)
                .ok_or_else(|| SpatialError::ProtocolError("DROP requires key".to_string()))?;
            Ok(Command::Drop { key: key.clone() })
        }
        "KEYS" => {
            let pattern = args.get(1).cloned().unwrap_or_else(|| "*".to_string());
            Ok(Command::Keys { pattern })
        }
        "FSET" => parse_fset(&args[1..]),
        "FGET" => parse_fget(&args[1..]),
        "EXPIRE" => parse_expire(&args[1..]),
        "TTL" => parse_ttl(&args[1..]),
        "SCAN" => parse_scan_query(&args[1..], false),
        "SEARCH" => parse_scan_query(&args[1..], true),
        "NEARBY" => parse_nearby_query(&args[1..]),
        "WITHIN" => parse_spatial_geom_query(&args[1..], true),
        "INTERSECTS" => parse_spatial_geom_query(&args[1..], false),
        "SETHOOK" => parse_sethook(&args[1..]),
        "DELHOOK" => {
            let id = args
                .get(1)
                .ok_or_else(|| SpatialError::ProtocolError("DELHOOK requires id".to_string()))?;
            Ok(Command::DelHook { id: id.clone() })
        }
        "HOOKS" => {
            let pattern = args.get(1).cloned().unwrap_or_else(|| "*".to_string());
            Ok(Command::Hooks { pattern })
        }
        other => Err(SpatialError::ProtocolError(format!(
            "Unknown command '{other}'"
        ))),
    }
}

fn parse_set(args: &[String]) -> Result<Command, SpatialError> {
    if args.len() < 3 {
        return Err(SpatialError::ProtocolError(
            "SET requires key, id, and geometry".to_string(),
        ));
    }
    let key = args[0].clone();
    let id = args[1].clone();
    let mut idx = 2;
    let mut ttl_secs = None;
    let mut fields = FieldMap::new();

    while idx < args.len() {
        let token = args[idx].to_uppercase();
        if token == "EX" && idx + 1 < args.len() {
            ttl_secs = args[idx + 1].parse::<u64>().ok();
            idx += 2;
        } else if token == "FIELD" && idx + 2 < args.len() {
            let f_name = &args[idx + 1];
            let f_val = if let Ok(n) = args[idx + 2].parse::<f64>() {
                crate::index::FieldValue::Number(n)
            } else if let Ok(b) = args[idx + 2].parse::<bool>() {
                crate::index::FieldValue::Boolean(b)
            } else {
                crate::index::FieldValue::String(args[idx + 2].clone())
            };
            fields.set(f_name.clone(), f_val);
            idx += 3;
        } else {
            break;
        }
    }

    let geom = parse_geometry_tokens(&args[idx..])?;
    Ok(Command::Set {
        key,
        id,
        geometry: geom,
        fields,
        ttl_secs,
    })
}

fn parse_get(args: &[String]) -> Result<Command, SpatialError> {
    if args.len() < 2 {
        return Err(SpatialError::ProtocolError(
            "GET requires key and id".to_string(),
        ));
    }
    let with_fields = args
        .iter()
        .skip(2)
        .any(|a| a.eq_ignore_ascii_case("WITHFIELDS"));
    Ok(Command::Get {
        key: args[0].clone(),
        id: args[1].clone(),
        with_fields,
    })
}

fn parse_del(args: &[String]) -> Result<Command, SpatialError> {
    if args.len() < 2 {
        return Err(SpatialError::ProtocolError(
            "DEL requires key and id".to_string(),
        ));
    }
    Ok(Command::Del {
        key: args[0].clone(),
        id: args[1].clone(),
    })
}

fn parse_fset(args: &[String]) -> Result<Command, SpatialError> {
    if args.len() < 4 {
        return Err(SpatialError::ProtocolError(
            "FSET requires key, id, field, and value".to_string(),
        ));
    }
    let value = if let Ok(n) = args[3].parse::<f64>() {
        crate::index::FieldValue::Number(n)
    } else if let Ok(b) = args[3].parse::<bool>() {
        crate::index::FieldValue::Boolean(b)
    } else {
        crate::index::FieldValue::String(args[3].clone())
    };
    Ok(Command::FSet {
        key: args[0].clone(),
        id: args[1].clone(),
        field: args[2].clone(),
        value,
    })
}

fn parse_fget(args: &[String]) -> Result<Command, SpatialError> {
    if args.len() < 3 {
        return Err(SpatialError::ProtocolError(
            "FGET requires key, id, and field".to_string(),
        ));
    }
    Ok(Command::FGet {
        key: args[0].clone(),
        id: args[1].clone(),
        field: args[2].clone(),
    })
}

fn parse_expire(args: &[String]) -> Result<Command, SpatialError> {
    if args.len() < 3 {
        return Err(SpatialError::ProtocolError(
            "EXPIRE requires key, id, and seconds".to_string(),
        ));
    }
    let ttl_secs = args[2]
        .parse::<u64>()
        .map_err(|_| SpatialError::ProtocolError("Invalid TTL integer".to_string()))?;
    Ok(Command::Expire {
        key: args[0].clone(),
        id: args[1].clone(),
        ttl_secs,
    })
}

fn parse_ttl(args: &[String]) -> Result<Command, SpatialError> {
    if args.len() < 2 {
        return Err(SpatialError::ProtocolError(
            "TTL requires key and id".to_string(),
        ));
    }
    Ok(Command::Ttl {
        key: args[0].clone(),
        id: args[1].clone(),
    })
}
