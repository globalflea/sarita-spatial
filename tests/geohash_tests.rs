// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Geohash against published hashes, against the definition (repeated halving, in exact fractions), and by its
//! properties.

use sarita_spatial::geometry::Geohash;

const ALPHABET: &[u8; 32] = b"0123456789bcdefghjkmnpqrstuvwxyz";

/// Whether `value` degrees is at or above `numerator / 2^shift - reach`, without rounding.
fn at_or_above(value: f64, numerator: i128, shift: u32, reach: i128) -> bool {
    // Both sides times 2^60. The floor of the left side decides, because the right side is a whole number.
    (value * 2_f64.powi(60)).floor() as i128 >= (numerator << (60 - shift)) - (reach << 60)
}

/// The definition: halve the range, longitude first, note 1 for the upper half; five bits make a character.
fn by_definition(latitude: f64, longitude: f64, precision: usize) -> String {
    // The cell of each axis, as (coordinate, reach, number of the cell, halvings done).
    let mut axes = [(longitude, 180_i128, 0_i128, 0_u32), (latitude, 90, 0, 0)];
    let mut hash = String::new();
    for character in 0..precision {
        let mut digit = 0;
        for bit in 0..5 {
            let (value, reach, cell, halvings) = &mut axes[(5 * character + bit) % 2];
            let middle = (2 * *cell + 1) * 2 * *reach;
            *halvings += 1;
            let upper = at_or_above(*value, middle, *halvings, *reach);
            *cell = 2 * *cell + i128::from(upper);
            digit = 2 * digit + usize::from(upper);
        }
        hash.push(char::from(ALPHABET[digit]));
    }
    hash
}

/// Points spread over the world by a multiplicative sequence, and points on and next to cell edges.
fn points() -> Vec<(f64, f64)> {
    let mut points: Vec<(f64, f64)> = (1..500)
        .map(|i| {
            let part = |step: f64| (f64::from(i) * step).fract();
            (
                part(0.754_877_666) * 180.0 - 90.0,
                part(0.569_840_291) * 360.0 - 180.0,
            )
        })
        .collect();
    for halvings in 1..22 {
        let (height, width) = (180.0 / 2_f64.powi(halvings), 360.0 / 2_f64.powi(halvings));
        for cells in [
            1.0,
            2_f64.powi(halvings) - 1.0,
            (2_f64.powi(halvings) / 3.0).ceil(),
        ] {
            let (lat, lon) = (cells * height - 90.0, cells * width - 180.0);
            points.extend([
                (lat, lon),
                (lat.next_down(), lon.next_down()),
                (lat.next_up(), lon.next_up()),
            ]);
        }
    }
    points.extend([
        (0.0, 0.0),
        (-1e-300, -1e-300),
        (-0.0, 1e-300),
        (-90.0, -180.0),
    ]);
    points
}

/// The example of the geohash.org announcement (a point in Jutland), Leon in Spain, and the two Sicilian cities of the
/// Redis documentation for `GEOHASH`.
#[test]
fn published_hashes() {
    for (latitude, longitude, hash) in [
        (57.64911, 10.40744, "u4pruydqqvj"),
        (42.605, -5.603, "ezs42"),
        (38.115_556, 13.361_389, "sqc8b49rny"),
        (37.502_669, 15.087_269, "sqdtr74hyu"),
    ] {
        for precision in 0..=hash.len() {
            assert_eq!(
                Geohash::encode(latitude, longitude, precision),
                hash[..precision]
            );
        }
        let (lat, lon, lat_error, lon_error) = Geohash::decode(hash).expect("valid");
        assert!((lat - latitude).abs() <= lat_error && (lon - longitude).abs() <= lon_error);
        assert_eq!(
            Geohash::decode(&hash.to_ascii_uppercase()).ok(),
            Geohash::decode(hash).ok()
        );
    }
}

#[test]
fn encode_follows_the_definition_at_every_precision() {
    for (latitude, longitude) in points() {
        for precision in 0..=18 {
            assert_eq!(
                Geohash::encode(latitude, longitude, precision),
                by_definition(latitude, longitude, precision),
                "({latitude:?}, {longitude:?})"
            );
        }
    }
}

/// The cell of a hash contains the point, has the size that its bits give (longitude has the odd bit), and its centre
/// and its lower corner lead back to the same hash.
#[test]
fn cells_contain_their_points_and_round_trip() {
    for (latitude, longitude) in points() {
        for precision in 1..=18 {
            let hash = Geohash::encode(latitude, longitude, precision);
            let cell = Geohash::bounds(&hash).expect("valid");
            assert!(
                cell.min_y() <= latitude && latitude < cell.max_y(),
                "{hash}"
            );
            assert!(
                cell.min_x() <= longitude && longitude < cell.max_x(),
                "{hash}"
            );
            let bits = 5 * precision as i32;
            assert_eq!(
                cell.max_x() - cell.min_x(),
                360.0 / 2_f64.powi((bits + 1) / 2)
            );
            assert_eq!(cell.max_y() - cell.min_y(), 180.0 / 2_f64.powi(bits / 2));
            assert_eq!(Geohash::encode(cell.min_y(), cell.min_x(), precision), hash);
            let (lat, lon, lat_error, lon_error) = Geohash::decode(&hash).expect("valid");
            assert_eq!(Geohash::encode(lat, lon, precision), hash);
            assert_eq!(
                (lat - lat_error, lon - lon_error),
                (cell.min_y(), cell.min_x())
            );
            assert_eq!(
                (lat + lat_error, lon + lon_error),
                (cell.max_y(), cell.max_x())
            );
        }
    }
}

#[test]
fn edges_of_the_world_and_beyond() {
    for (latitude, longitude, hash) in [
        (90.0, 180.0, "zzzzz"),
        (-90.0, -180.0, "00000"),
        (90.0, -180.0, "bpbpb"),
        (-90.0, 180.0, "pbpbp"),
        (0.0, 0.0, "s0000"),
        (91.0, 540.0, "zzzzz"),
        (f64::NEG_INFINITY, f64::INFINITY, "pbpbp"),
        (f64::NAN, f64::NAN, "00000"),
        (f64::NAN, 0.0, "h0000"),
    ] {
        assert_eq!(
            Geohash::encode(latitude, longitude, 5),
            hash,
            "({latitude}, {longitude})"
        );
    }
    let whole = |hash| Geohash::bounds(hash).expect("valid");
    assert_eq!((whole("z").max_x(), whole("z").max_y()), (180.0, 90.0));
    assert_eq!((whole("0").min_x(), whole("0").min_y()), (-180.0, -90.0));
}

/// More characters than an `f64` can fill: each length continues the shorter one, and decoding gives the point.
#[test]
fn very_long_hashes() {
    for (latitude, longitude) in points() {
        let long = Geohash::encode(latitude, longitude, 40);
        assert_eq!(long.len(), 40);
        for precision in [12, 19, 24, 25, 30] {
            assert_eq!(
                Geohash::encode(latitude, longitude, precision),
                long[..precision]
            );
            let (lat, lon, ..) = Geohash::decode(&long[..precision]).expect("valid");
            let (height, width) = (180.0 / 2_f64.powi(29), 360.0 / 2_f64.powi(29));
            assert!((lat - latitude).abs() < height && (lon - longitude).abs() < width);
        }
    }
    assert!(Geohash::bounds("ezs42ezs42ezs42ezs42ezs42ezs42a").is_err()); // the last character is checked too
}

#[test]
fn invalid_hashes_name_the_character() {
    for (hash, message) in [
        ("", "Invalid Geohash: Empty geohash"),
        ("ezs4a", "Invalid Geohash: Invalid Geohash character: 'a'"),
        ("eIs4o", "Invalid Geohash: Invalid Geohash character: 'i'"),
        ("ez s4", "Invalid Geohash: Invalid Geohash character: ' '"),
    ] {
        assert_eq!(
            Geohash::bounds(hash).expect_err("invalid").to_string(),
            message
        );
        assert_eq!(
            Geohash::decode(hash).expect_err("invalid").to_string(),
            message
        );
    }
    assert!(Geohash::bounds("é").is_err());
}

/// `[N, NE, E, SE, S, SW, W, NW]` for whole cells: across the 180° line, and at a pole the cell on the other side.
#[test]
fn neighbours_across_the_date_line_and_the_poles() {
    let centre = |hash: &str| {
        let (lat, lon, ..) = Geohash::decode(hash).expect("valid");
        (lat, lon)
    };
    for (latitude, longitude, precision) in [
        (10.0, 179.99, 5),
        (10.0, -179.99, 5),
        (-33.0, 179.999, 6),
        (51.5, -0.1, 7),
    ] {
        let hash = Geohash::encode(latitude, longitude, precision);
        let cell = Geohash::bounds(&hash).expect("valid");
        let (height, width) = (cell.max_y() - cell.min_y(), cell.max_x() - cell.min_x());
        let (lat, lon) = centre(&hash);
        let steps = [
            (1., 0.),
            (1., 1.),
            (0., 1.),
            (-1., 1.),
            (-1., 0.),
            (-1., -1.),
            (0., -1.),
            (1., -1.),
        ];
        for (neighbour, (north, east)) in
            Geohash::neighbors(&hash).expect("valid").iter().zip(steps)
        {
            let (n_lat, n_lon) = centre(neighbour);
            assert_eq!(n_lat, lat + north * height);
            assert_eq!(
                (n_lon - lon - east * width).rem_euclid(360.0),
                0.0,
                "{hash} {neighbour}"
            );
        }
    }
    for (latitude, side) in [(89.999, 0), (-89.999, 4)] {
        let hash = Geohash::encode(latitude, 10.0, 6);
        let (lat, lon) = centre(&hash);
        let (over_lat, over_lon) = centre(&Geohash::neighbors(&hash).expect("valid")[side]);
        assert_eq!((over_lat, over_lon), (lat, lon - 180.0));
    }
}
