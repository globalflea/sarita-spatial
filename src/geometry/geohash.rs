// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! High-performance Geohash encoder, decoder, and neighbor calculator.

use super::rect::Rect;
use crate::error::{Result, SpatialError};

const BASE32_CHARS: &[u8] = b"0123456789bcdefghjkmnpqrstuvwxyz";

/// The world reaches from `-HALF_TURN` to `HALF_TURN` in longitude and from `-QUARTER_TURN` to `QUARTER_TURN` in
/// latitude, in whole degrees.
const HALF_TURN: u8 = 180;
const QUARTER_TURN: u8 = 90;

/// Bits kept for each coordinate: far below what an `f64` in degrees can tell apart.
const AXIS_BITS: u32 = 60;

/// Characters that hold the bits of both coordinates, five bits each.
const MAX_CHARS: usize = 2 * AXIS_BITS as usize / 5;

/// The number of the cell that holds `degrees` when `-reach ..= reach` is cut into 2^60 equal cells.
///
/// Halving a range again and again and noting 1 for the upper half and 0 for the lower half, as the definition of the
/// code says, writes down this number in binary, first bit first. It is computed in whole numbers, without rounding:
/// scaling by 2^60 is exact, and the fraction cut off cannot change a quotient by a whole number.
fn cell_index(degrees: f64, reach: u8) -> u64 {
    let edge = f64::from(reach);
    let inside = degrees.max(-edge).min(edge); // `max` turns NaN into the lower edge
    let scaled = (inside * (1_u64 << AXIS_BITS) as f64).floor() as i128;
    let from_lower_edge = scaled + (i128::from(reach) << AXIS_BITS);
    let index = (from_lower_edge / (2 * i128::from(reach))) as u64;
    index.min((1 << AXIS_BITS) - 1)
}

/// The edges, in degrees, of the cell that the first `known_bits` bits of a [`cell_index`] describe; the other bits of
/// `index` are zero. Exact as long as the cell number times the width of the range fits in 53 bits.
fn cell_edges(index: u64, known_bits: u32, reach: u8) -> (f64, f64) {
    let edge = f64::from(reach);
    let first = index >> (AXIS_BITS - known_bits);
    let to_degrees = |cell: u64| cell as f64 * (2.0 * edge) / (1_u64 << known_bits) as f64 - edge;
    (to_degrees(first), to_degrees(first + 1))
}

/// One number with the bits of both in turn, that of `leading` first.
fn interleave(leading: u64, following: u64) -> u128 {
    let bit = |axis: u64, position: u32| u128::from((axis >> position) & 1);
    (0..AXIS_BITS).fold(0, |code, position| {
        code | (bit(leading, position) << (2 * position + 1))
            | (bit(following, position) << (2 * position))
    })
}

/// Bits 0, 2, 4, … of an [`interleave`]d code: the number that follows, or the one that leads after a shift by one.
fn every_other_bit(code: u128) -> u64 {
    (0..AXIS_BITS).fold(0, |axis, position| {
        axis | (((code >> (2 * position)) & 1) as u64) << position
    })
}

/// Geohash encoder and decoder.
pub struct Geohash;

impl Geohash {
    #[inline]
    fn char_to_bits(c: u8) -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'b'..=b'h' => Some(c - b'b' + 10),
            b'j'..=b'k' => Some(c - b'j' + 17),
            b'm'..=b'n' => Some(c - b'm' + 19),
            b'p'..=b'z' => Some(c - b'p' + 21),
            _ => None,
        }
    }

    /// Encodes latitude and longitude into a lowercase base32 Geohash string.
    ///
    /// Coordinates outside the world are moved to its edge; `NaN` counts as the lower edge. A cell contains its lower
    /// edges, and the last cell its upper edge too. Characters beyond the 24th are `0`.
    ///
    /// Written on 2026-12-26 from the definition of G. Niemeyer's code: see [`cell_index`] and [`interleave`].
    #[must_use]
    pub fn encode(latitude: f64, longitude: f64, precision: usize) -> String {
        let code = interleave(
            cell_index(longitude, HALF_TURN),
            cell_index(latitude, QUARTER_TURN),
        );
        (0..precision)
            .map(|place| {
                let digit = if place < MAX_CHARS {
                    (code >> (5 * (MAX_CHARS - 1 - place))) & 31
                } else {
                    0
                };
                char::from(BASE32_CHARS[digit as usize])
            })
            .collect()
    }

    /// Computes the bounding rectangle represented by the given Geohash string.
    ///
    /// Upper and lower case are accepted. Characters beyond the 24th are checked but no longer narrow the cell.
    ///
    /// Written on 2026-12-26 as the inverse of [`Self::encode`].
    ///
    /// # Errors
    /// Returns `SpatialError::InvalidGeohash` if the string is empty or contains invalid characters.
    pub fn bounds(hash: &str) -> Result<Rect> {
        if hash.is_empty() {
            return Err(SpatialError::InvalidGeohash("Empty geohash".into()));
        }
        let mut code = 0_u128;
        for (place, byte) in hash.bytes().enumerate() {
            let symbol = byte.to_ascii_lowercase();
            let digit = Self::char_to_bits(symbol).ok_or_else(|| {
                SpatialError::InvalidGeohash(format!(
                    "Invalid Geohash character: '{}'",
                    char::from(symbol)
                ))
            })?;
            if place < MAX_CHARS {
                code |= u128::from(digit) << (5 * (MAX_CHARS - 1 - place));
            }
        }
        // Longitude has the first bit, so it has one more when the number of bits is odd.
        let known_bits = 5 * hash.len().min(MAX_CHARS) as u32;
        let (west, east) = cell_edges(
            every_other_bit(code >> 1),
            known_bits.div_ceil(2),
            HALF_TURN,
        );
        let (south, north) = cell_edges(every_other_bit(code), known_bits / 2, QUARTER_TURN);
        Ok(Rect::from_bounds(west, south, east, north))
    }

    /// Decodes a Geohash into center `(lat, lon)` and `(lat_error, lon_error)`.
    ///
    /// The centre of [`Self::bounds`] and half of its height and width. Written on 2026-12-26.
    ///
    /// # Errors
    /// Returns `SpatialError::InvalidGeohash` if hash is empty or invalid.
    pub fn decode(hash: &str) -> Result<(f64, f64, f64, f64)> {
        let cell = Self::bounds(hash)?;
        let middle_and_reach = |low: f64, high: f64| (0.5 * (low + high), 0.5 * (high - low));
        let (latitude, latitude_error) = middle_and_reach(cell.min_y(), cell.max_y());
        let (longitude, longitude_error) = middle_and_reach(cell.min_x(), cell.max_x());
        Ok((latitude, longitude, latitude_error, longitude_error))
    }

    /// Computes the 8 surrounding neighbor Geohashes: `[N, NE, E, SE, S, SW, W, NW]`.
    ///
    /// Reflects latitude across the poles and shifts longitude by $180^\circ$.
    ///
    /// # Errors
    /// Returns `SpatialError::InvalidGeohash` if hash is empty or invalid.
    pub fn neighbors(hash: &str) -> Result<[String; 8]> {
        let b = Self::bounds(hash)?;
        let lat = (b.min_y() + b.max_y()) * 0.5;
        let lon = (b.min_x() + b.max_x()) * 0.5;
        let lat_height = b.max_y() - b.min_y();
        let lon_width = b.max_x() - b.min_x();
        let precision = hash.len();

        let norm_lon = |l: f64| -> f64 { ((l + 180.0).rem_euclid(360.0)) - 180.0 };

        let offsets = [
            (lat_height, 0.0),         // N
            (lat_height, lon_width),   // NE
            (0.0, lon_width),          // E
            (-lat_height, lon_width),  // SE
            (-lat_height, 0.0),        // S
            (-lat_height, -lon_width), // SW
            (0.0, -lon_width),         // W
            (lat_height, -lon_width),  // NW
        ];

        let mut res: [String; 8] = Default::default();
        for (i, (d_lat, d_lon)) in offsets.iter().enumerate() {
            let mut n_lat = lat + d_lat;
            let mut n_lon = lon + d_lon;
            if n_lat > 90.0 {
                n_lat = 180.0 - n_lat;
                n_lon += 180.0;
            } else if n_lat < -90.0 {
                n_lat = -180.0 - n_lat;
                n_lon += 180.0;
            }
            res[i] = Self::encode(n_lat.clamp(-90.0, 90.0), norm_lon(n_lon), precision);
        }
        Ok(res)
    }
}
