// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.
//
// Derived from Tile38, internal/clip/clip.go (https://github.com/tidwall/tile38),
// Copyright (c) 2016 Josh Baker, MIT (LICENSES/tile38.txt).
// Changed: translated from Go to Rust; segments are clipped in a loop, not by recursion.

//! Geometric clipping algorithms against rectangular bounding boxes.

use super::{line_string::LineString, point::Point, polygon::Polygon, rect::Rect};

const CODE_LEFT: u8 = 1;
const CODE_RIGHT: u8 = 2;
const CODE_BOTTOM: u8 = 4;
const CODE_TOP: u8 = 8;

/// Fast geometric clipping algorithms against rectangular bounding boxes.
pub struct RectClipper;

impl RectClipper {
    #[inline]
    fn get_code(p: &Point, rect: &Rect) -> u8 {
        let mut code = 0;
        if p.x < rect.min_x() {
            code |= CODE_LEFT;
        } else if p.x > rect.max_x() {
            code |= CODE_RIGHT;
        }
        if p.y < rect.min_y() {
            code |= CODE_BOTTOM;
        } else if p.y > rect.max_y() {
            code |= CODE_TOP;
        }
        code
    }

    /// Robust edge intersection guarding against division by zero.
    fn intersect_edge(rect: &Rect, edge: u8, start: &Point, end: &Point) -> Point {
        if (edge & CODE_TOP) != 0 {
            let dy = end.y - start.y;
            let t = if dy.abs() < 1e-14 {
                0.0
            } else {
                ((rect.max_y() - start.y) / dy).clamp(0.0, 1.0)
            };
            Point::new(start.x + (end.x - start.x) * t, rect.max_y())
        } else if (edge & CODE_BOTTOM) != 0 {
            let dy = end.y - start.y;
            let t = if dy.abs() < 1e-14 {
                0.0
            } else {
                ((rect.min_y() - start.y) / dy).clamp(0.0, 1.0)
            };
            Point::new(start.x + (end.x - start.x) * t, rect.min_y())
        } else if (edge & CODE_RIGHT) != 0 {
            let dx = end.x - start.x;
            let t = if dx.abs() < 1e-14 {
                0.0
            } else {
                ((rect.max_x() - start.x) / dx).clamp(0.0, 1.0)
            };
            Point::new(rect.max_x(), start.y + (end.y - start.y) * t)
        } else {
            let dx = end.x - start.x;
            let t = if dx.abs() < 1e-14 {
                0.0
            } else {
                ((rect.min_x() - start.x) / dx).clamp(0.0, 1.0)
            };
            Point::new(rect.min_x(), start.y + (end.y - start.y) * t)
        }
    }

    /// Clips a 2D line segment `[start, end]` against `rect` using Cohen-Sutherland.
    #[must_use]
    pub fn clip_segment(start: Point, end: Point, rect: &Rect) -> Option<(Point, Point)> {
        let mut p1 = start;
        let mut p2 = end;
        let mut code1 = Self::get_code(&p1, rect);
        let mut code2 = Self::get_code(&p2, rect);

        loop {
            if (code1 | code2) == 0 {
                return Some((p1, p2));
            }
            if (code1 & code2) != 0 {
                return None;
            }

            let out_code = if code1 != 0 { code1 } else { code2 };
            let next_pt = Self::intersect_edge(rect, out_code, &p1, &p2);

            if out_code == code1 {
                p1 = next_pt;
                code1 = Self::get_code(&p1, rect);
            } else {
                p2 = next_pt;
                code2 = Self::get_code(&p2, rect);
            }
        }
    }

    /// Clips a closed polygon ring against a rectangle using Sutherland-Hodgman.
    ///
    /// Rejects degenerate collinear output rings.
    #[must_use]
    pub fn clip_ring(ring: &[Point], rect: &Rect) -> Vec<Point> {
        if ring.len() < 4 {
            return Vec::new();
        }

        let mut current = ring.to_vec();
        let edges = [CODE_LEFT, CODE_RIGHT, CODE_BOTTOM, CODE_TOP];

        for edge in edges {
            if current.len() < 2 {
                return Vec::new();
            }
            let mut output = Vec::new();
            let mut prev = current[current.len() - 2];
            let mut prev_inside = (Self::get_code(&prev, rect) & edge) == 0;

            for p in &current {
                let inside = (Self::get_code(p, rect) & edge) == 0;
                if prev_inside && inside {
                    output.push(*p);
                } else if prev_inside && !inside {
                    output.push(Self::intersect_edge(rect, edge, &prev, p));
                } else if !prev_inside && inside {
                    output.push(Self::intersect_edge(rect, edge, &prev, p));
                    output.push(*p);
                }
                prev = *p;
                prev_inside = inside;
            }

            if !output.is_empty() && output.first() != output.last() {
                if let Some(first) = output.first().copied() {
                    output.push(first);
                }
            }
            current = output;
        }

        if current.len() >= 4 && Polygon::signed_area(&current).abs() >= 1e-12 {
            current
        } else {
            Vec::new()
        }
    }

    /// Clips a `Polygon` against a rectangular bounding box.
    #[must_use]
    pub fn clip_polygon(polygon: &Polygon, rect: &Rect) -> Option<Polygon> {
        if !polygon.rect.intersects_rect(rect) {
            return None;
        }
        let ext = Self::clip_ring(&polygon.exterior, rect);
        if ext.is_empty() {
            return None;
        }
        let mut clipped_holes = Vec::new();
        for h in &polygon.holes {
            let ch = Self::clip_ring(h, rect);
            if ch.len() >= 4 {
                clipped_holes.push(ch);
            }
        }
        Polygon::new(ext, clipped_holes).ok()
    }

    /// Clips a `LineString` against a rectangular bounding box, returning contiguous sub-paths.
    #[must_use]
    pub fn clip_line_string(line: &LineString, rect: &Rect) -> Vec<LineString> {
        if !line.rect.intersects_rect(rect) {
            return Vec::new();
        }
        let mut result = Vec::new();
        let mut current_coords: Vec<Point> = Vec::new();

        for w in line.coordinates.windows(2) {
            if let Some((c1, c2)) = Self::clip_segment(w[0], w[1], rect) {
                if current_coords.is_empty() {
                    current_coords.push(c1);
                    current_coords.push(c2);
                } else if current_coords.last() == Some(&c1) {
                    current_coords.push(c2);
                } else {
                    if let Ok(ls) = LineString::new(current_coords) {
                        result.push(ls);
                    }
                    current_coords = vec![c1, c2];
                }
            } else if !current_coords.is_empty() {
                if let Ok(ls) = LineString::new(current_coords) {
                    result.push(ls);
                }
                current_coords = Vec::new();
            }
        }

        if let Ok(ls) = LineString::new(current_coords) {
            result.push(ls);
        }
        result
    }
}
