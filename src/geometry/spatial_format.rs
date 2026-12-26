// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Tile38 spatial target command format parser (`POINT`, `BOUNDS`, `HASH`, `QUADKEY`, `OBJECT`, `TILE`, `CIRCLE`).

use super::{
    circle::Circle, geohash::Geohash, geojson_parser::GeoJSONParser, point::Point,
    quadkey::BingQuadKey, rect::Rect,
};
use crate::error::{Result, SpatialError};
use crate::index::GeometryKind;

/// Parses command arguments matching Tile38 spatial target specifications.
pub struct SpatialFormat;

/// Alias for [`SpatialFormat`].
pub type Tile38SpatialFormat = SpatialFormat;

impl SpatialFormat {
    /// Parses spatial arguments starting at `start_index` from a command argument token slice.
    ///
    /// Returns `(parsed_geometry, tokens_consumed)`.
    ///
    /// # Errors
    /// Returns [`SpatialError`] if arguments are missing, malformed, or out of range.
    #[allow(clippy::too_many_lines)]
    pub fn parse(args: &[String], start_index: usize) -> Result<(GeometryKind, usize)> {
        if start_index >= args.len() {
            return Err(SpatialError::InvalidCommandFormat(
                "Missing spatial command argument".into(),
            ));
        }

        match args[start_index].to_ascii_lowercase().as_str() {
            "point" => {
                if start_index + 2 >= args.len() {
                    return Err(SpatialError::InvalidCommandFormat(
                        "POINT requires at least: POINT <lat> <lon>".into(),
                    ));
                }
                let lat: f64 = args[start_index + 1].parse().map_err(|_| {
                    SpatialError::InvalidCommandFormat(format!(
                        "Invalid latitude '{}'",
                        args[start_index + 1]
                    ))
                })?;
                let lon: f64 = args[start_index + 2].parse().map_err(|_| {
                    SpatialError::InvalidCommandFormat(format!(
                        "Invalid longitude '{}'",
                        args[start_index + 2]
                    ))
                })?;
                let mut consumed = 3;
                let mut z = None;
                if start_index + 3 < args.len() {
                    if let Ok(alt) = args[start_index + 3].parse::<f64>() {
                        z = Some(alt);
                        consumed += 1;
                    }
                }
                Ok((GeometryKind::Point(Point { x: lon, y: lat, z }), consumed))
            }
            "bounds" => {
                if start_index + 4 >= args.len() {
                    return Err(SpatialError::InvalidCommandFormat(
                        "BOUNDS requires: BOUNDS <minlat> <minlon> <maxlat> <maxlon>".into(),
                    ));
                }
                let min_lat: f64 = args[start_index + 1].parse().map_err(|_| {
                    SpatialError::InvalidCommandFormat("Invalid BOUNDS minlat".into())
                })?;
                let min_lon: f64 = args[start_index + 2].parse().map_err(|_| {
                    SpatialError::InvalidCommandFormat("Invalid BOUNDS minlon".into())
                })?;
                let max_lat: f64 = args[start_index + 3].parse().map_err(|_| {
                    SpatialError::InvalidCommandFormat("Invalid BOUNDS maxlat".into())
                })?;
                let max_lon: f64 = args[start_index + 4].parse().map_err(|_| {
                    SpatialError::InvalidCommandFormat("Invalid BOUNDS maxlon".into())
                })?;
                Ok((
                    GeometryKind::Rect(Rect::from_bounds(min_lon, min_lat, max_lon, max_lat)),
                    5,
                ))
            }
            "hash" => {
                if start_index + 1 >= args.len() {
                    return Err(SpatialError::InvalidCommandFormat(
                        "HASH requires: HASH <geohash>".into(),
                    ));
                }
                let rect = Geohash::bounds(&args[start_index + 1])?;
                Ok((GeometryKind::Rect(rect), 2))
            }
            "quadkey" => {
                if start_index + 1 >= args.len() {
                    return Err(SpatialError::InvalidCommandFormat(
                        "QUADKEY requires: QUADKEY <quadkey>".into(),
                    ));
                }
                let rect = BingQuadKey::quadkey_to_bounds(&args[start_index + 1])?;
                Ok((GeometryKind::Rect(rect), 2))
            }
            "object" => {
                if start_index + 1 >= args.len() {
                    return Err(SpatialError::InvalidCommandFormat(
                        "OBJECT requires: OBJECT <geojson-string>".into(),
                    ));
                }
                let geom = GeoJSONParser::parse(&args[start_index + 1])?;
                Ok((geom, 2))
            }
            "tile" => {
                if start_index + 3 >= args.len() {
                    return Err(SpatialError::InvalidCommandFormat(
                        "TILE requires: TILE <x> <y> <z>".into(),
                    ));
                }
                let x: u64 = args[start_index + 1]
                    .parse()
                    .map_err(|_| SpatialError::InvalidCommandFormat("Invalid TILE x".into()))?;
                let y: u64 = args[start_index + 2]
                    .parse()
                    .map_err(|_| SpatialError::InvalidCommandFormat("Invalid TILE y".into()))?;
                let z: usize = args[start_index + 3]
                    .parse()
                    .map_err(|_| SpatialError::InvalidCommandFormat("Invalid TILE z".into()))?;
                let rect = BingQuadKey::tile_xy_to_bounds(x, y, z);
                Ok((GeometryKind::Rect(rect), 4))
            }
            "circle" => {
                if start_index + 3 >= args.len() {
                    return Err(SpatialError::InvalidCommandFormat(
                        "CIRCLE requires: CIRCLE <lat> <lon> <meters>".into(),
                    ));
                }
                let lat: f64 = args[start_index + 1]
                    .parse()
                    .map_err(|_| SpatialError::InvalidCommandFormat("Invalid CIRCLE lat".into()))?;
                let lon: f64 = args[start_index + 2]
                    .parse()
                    .map_err(|_| SpatialError::InvalidCommandFormat("Invalid CIRCLE lon".into()))?;
                let meters: f64 = args[start_index + 3].parse().map_err(|_| {
                    SpatialError::InvalidCommandFormat("Invalid CIRCLE radius".into())
                })?;
                Ok((
                    GeometryKind::Circle(Circle::new(Point::new(lon, lat), meters)),
                    4,
                ))
            }
            other => Err(SpatialError::InvalidCommandFormat(format!(
                "Unknown spatial type '{other}'"
            ))),
        }
    }
}
