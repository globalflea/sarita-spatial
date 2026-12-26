// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.
//
// Derived from Tile38, internal/bing/bing.go and internal/bing/ext.go (https://github.com/tidwall/tile38),
// Copyright (c) 2016 Josh Baker, MIT (LICENSES/tile38.txt).
// Changed: translated from Go to Rust; invalid levels and keys give errors.
//
// Derived from the C# sample of the article "Bing Maps Tile System" (https://github.com/MicrosoftDocs/bingmaps-docs),
// Copyright (c) 2006-2009 Microsoft Corporation, MIT (LICENSES/bing-maps-docs.txt).
// Changed: translated from C# to Go by Tile38, and from Go to Rust here.

//! Bing Maps Tile System (QuadKey) encoder, decoder, and bounding box calculator.

use super::rect::Rect;
use crate::error::{Result, SpatialError};
use std::f64::consts::PI;

/// Maximum supported zoom level in Bing tile system.
pub const MAX_LEVEL_OF_DETAIL: usize = 38;

/// Minimum supported Mercator latitude (approx $-85.05112878^\circ$).
pub const MIN_LATITUDE: f64 = -85.05112878;
/// Maximum supported Mercator latitude (approx $+85.05112878^\circ$).
pub const MAX_LATITUDE: f64 = 85.05112878;
/// Minimum longitude ($-180.0^\circ$).
pub const MIN_LONGITUDE: f64 = -180.0;
/// Maximum longitude ($+180.0^\circ$).
pub const MAX_LONGITUDE: f64 = 180.0;

/// Bing Maps QuadKey encoder, decoder, and pixel/tile projection.
pub struct BingQuadKey;

impl BingQuadKey {
    /// Computes global map width/height in pixels at specified zoom level.
    ///
    /// # Errors
    /// Returns `SpatialError::InvalidQuadKey` if `level > 38`.
    pub fn map_size(level: usize) -> Result<u64> {
        if level > MAX_LEVEL_OF_DETAIL {
            return Err(SpatialError::InvalidQuadKey(format!(
                "Level of detail {level} exceeds maximum supported {MAX_LEVEL_OF_DETAIL}"
            )));
        }
        Ok(256_u64 << level)
    }

    /// Computes global map width/height in pixels clamping `level` to `0..=38`.
    #[inline]
    #[must_use]
    pub fn map_size_clamped(level: isize) -> u64 {
        let lod = level.clamp(0, MAX_LEVEL_OF_DETAIL as isize) as usize;
        256_u64 << lod
    }

    /// Converts spherical lat/long coordinates to global pixel XY at specified zoom level.
    ///
    /// # Errors
    /// Returns error if zoom level is out of bounds.
    pub fn lat_long_to_pixel_xy(latitude: f64, longitude: f64, level: usize) -> Result<(u64, u64)> {
        let lat = latitude.clamp(MIN_LATITUDE, MAX_LATITUDE);
        let lon = longitude.clamp(MIN_LONGITUDE, MAX_LONGITUDE);

        let x = (lon + 180.0) / 360.0;
        let sin_lat = (lat * PI / 180.0).sin();
        let y = 0.5 - ((1.0 + sin_lat) / (1.0 - sin_lat)).ln() / (4.0 * PI);

        let size = Self::map_size(level)? as f64;
        let px = (x * size + 0.5).clamp(0.0, size - 1.0) as u64;
        let py = (y * size + 0.5).clamp(0.0, size - 1.0) as u64;
        Ok((px, py))
    }

    /// Converts global pixel XY coordinates back to `(latitude, longitude)` in degrees.
    #[must_use]
    pub fn pixel_xy_to_lat_long(pixel_x: u64, pixel_y: u64, level: usize) -> (f64, f64) {
        let lod = level.min(MAX_LEVEL_OF_DETAIL);
        let size = (256_u64 << lod) as f64;
        let x = ((pixel_x as f64).clamp(0.0, size - 1.0) / size) - 0.5;
        let y = 0.5 - ((pixel_y as f64).clamp(0.0, size - 1.0) / size);

        let lat = 90.0 - 360.0 * (-y * 2.0 * PI).exp().atan() / PI;
        let lon = 360.0 * x;
        (lat, lon)
    }

    /// Converts global pixel XY to integer tile XY (256 pixels per tile).
    #[inline]
    #[must_use]
    pub fn pixel_xy_to_tile_xy(pixel_x: u64, pixel_y: u64) -> (u64, u64) {
        (pixel_x >> 8, pixel_y >> 8)
    }

    /// Converts integer tile XY to upper-left global pixel XY.
    #[inline]
    #[must_use]
    pub fn tile_xy_to_pixel_xy(tile_x: u64, tile_y: u64) -> (u64, u64) {
        (tile_x << 8, tile_y << 8)
    }

    /// Interleaves bits of tile XY coordinates into a base-4 QuadKey string.
    ///
    /// # Errors
    /// Returns `SpatialError::InvalidQuadKey` if zoom level is invalid.
    pub fn tile_xy_to_quadkey(tile_x: u64, tile_y: u64, level: usize) -> Result<String> {
        if level > MAX_LEVEL_OF_DETAIL {
            return Err(SpatialError::InvalidQuadKey(format!(
                "Level of detail {level} exceeds maximum {MAX_LEVEL_OF_DETAIL}"
            )));
        }

        let mut chars = String::with_capacity(level);
        for i in (1..=level).rev() {
            let mask = 1_u64 << (i - 1);
            let mut digit = b'0';
            if (tile_x & mask) != 0 {
                digit += 1;
            }
            if (tile_y & mask) != 0 {
                digit += 2;
            }
            chars.push(digit as char);
        }
        Ok(chars)
    }

    /// Converts a QuadKey string into tile XY and zoom level.
    ///
    /// # Errors
    /// Returns `SpatialError::InvalidQuadKey` if key is invalid.
    pub fn quadkey_to_tile_xy(quadkey: &str) -> Result<(u64, u64, usize)> {
        let level = quadkey.len();
        if level > MAX_LEVEL_OF_DETAIL {
            return Err(SpatialError::InvalidQuadKey(format!(
                "QuadKey length {level} exceeds maximum {MAX_LEVEL_OF_DETAIL}"
            )));
        }

        let mut tile_x = 0_u64;
        let mut tile_y = 0_u64;

        for (i, c) in quadkey.chars().enumerate() {
            let mask = 1_u64 << (level - 1 - i);
            match c {
                '0' => {}
                '1' => tile_x |= mask,
                '2' => tile_y |= mask,
                '3' => {
                    tile_x |= mask;
                    tile_y |= mask;
                }
                _ => {
                    return Err(SpatialError::InvalidQuadKey(format!(
                        "Invalid QuadKey character '{c}'"
                    )));
                }
            }
        }
        Ok((tile_x, tile_y, level))
    }

    /// Computes the geographic bounding box `Rect` for a tile at `level`.
    #[must_use]
    pub fn tile_xy_to_bounds(tile_x: u64, tile_y: u64, level: usize) -> Rect {
        let lod = level.min(MAX_LEVEL_OF_DETAIL);
        let size = 1_u64 << lod;
        let (p1x, p1y) = Self::tile_xy_to_pixel_xy(tile_x, tile_y);
        let (mut max_lat, mut min_lon) = Self::pixel_xy_to_lat_long(p1x, p1y, lod);

        let (p2x, p2y) = Self::tile_xy_to_pixel_xy(tile_x + 1, tile_y + 1);
        let (mut min_lat, mut max_lon) = Self::pixel_xy_to_lat_long(p2x, p2y, lod);

        if size == 0 || tile_x % size == 0 {
            min_lon = MIN_LONGITUDE;
        }
        if size == 0 || tile_x % size == size - 1 {
            max_lon = MAX_LONGITUDE;
        }
        if tile_y == 0 {
            max_lat = MAX_LATITUDE;
        }
        if tile_y >= size.saturating_sub(1) {
            min_lat = MIN_LATITUDE;
        }

        Rect::from_bounds(min_lon, min_lat, max_lon, max_lat)
    }

    /// Converts a QuadKey string directly into its geographic bounding box `Rect`.
    ///
    /// # Errors
    /// Returns `SpatialError::InvalidQuadKey` if `quadkey` is invalid.
    pub fn quadkey_to_bounds(quadkey: &str) -> Result<Rect> {
        let (tx, ty, lod) = Self::quadkey_to_tile_xy(quadkey)?;
        Ok(Self::tile_xy_to_bounds(tx, ty, lod))
    }

    /// Encodes `(latitude, longitude)` into a QuadKey string at `level` (clamped to `1..=38`).
    #[must_use]
    pub fn encode(latitude: f64, longitude: f64, level: usize) -> String {
        let lod = level.clamp(1, MAX_LEVEL_OF_DETAIL);
        let (px, py) = Self::lat_long_to_pixel_xy(latitude, longitude, lod).unwrap_or((0, 0));
        let (tx, ty) = Self::pixel_xy_to_tile_xy(px, py);
        Self::tile_xy_to_quadkey(tx, ty, lod).unwrap_or_default()
    }
}
