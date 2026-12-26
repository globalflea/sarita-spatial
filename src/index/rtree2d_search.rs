// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Geometric query execution (bounding box, strict within, intersection) for 2D R-Tree.

use super::indexable::SpatialIndexable2D;
use super::rtree2d_node::Node2D;
use crate::geometry::{Rect, SpatialGeometry};

/// Searches for all elements whose bounding boxes overlap `rect`.
pub fn search_rect_2d<'a, T: SpatialIndexable2D>(
    root: &'a Node2D<T>,
    count: usize,
    rect: &Rect,
) -> Vec<&'a T> {
    let mut results = Vec::new();
    if count > 0 && root.rect.intersects_rect(rect) {
        search_rect_helper(root, rect, &mut results);
    }
    results
}

fn search_rect_helper<'a, T: SpatialIndexable2D>(
    node: &'a Node2D<T>,
    rect: &Rect,
    out: &mut Vec<&'a T>,
) {
    if node.is_leaf {
        for e in &node.entries {
            if e.rect.intersects_rect(rect) {
                out.push(&e.element);
            }
        }
    } else {
        for c in &node.children {
            if c.rect.intersects_rect(rect) {
                search_rect_helper(c, rect, out);
            }
        }
    }
}

/// Searches for all elements whose geometry strictly falls within `geometry`.
pub fn search_within_2d<'a, T: SpatialIndexable2D, G: SpatialGeometry>(
    root: &'a Node2D<T>,
    count: usize,
    geometry: &G,
) -> Vec<&'a T> {
    let mut results = Vec::new();
    let q_rect = geometry.bounding_rect();
    if count > 0 && root.rect.intersects_rect(&q_rect) {
        search_within_helper(root, geometry, &q_rect, &mut results);
    }
    results
}

fn search_within_helper<'a, T: SpatialIndexable2D, G: SpatialGeometry>(
    node: &'a Node2D<T>,
    geometry: &G,
    q_rect: &Rect,
    out: &mut Vec<&'a T>,
) {
    if node.is_leaf {
        for e in &node.entries {
            if (q_rect.contains_rect(&e.rect) || geometry.intersects_rect(&e.rect))
                && e.element.is_within_geometry(geometry)
            {
                out.push(&e.element);
            }
        }
    } else {
        for c in &node.children {
            if c.rect.intersects_rect(q_rect) {
                search_within_helper(c, geometry, q_rect, out);
            }
        }
    }
}

/// Searches for all elements intersecting `geometry`.
pub fn search_intersects_2d<'a, T: SpatialIndexable2D, G: SpatialGeometry>(
    root: &'a Node2D<T>,
    count: usize,
    geometry: &G,
) -> Vec<&'a T> {
    let mut results = Vec::new();
    let q_rect = geometry.bounding_rect();
    if count > 0 && root.rect.intersects_rect(&q_rect) {
        search_intersects_helper(root, geometry, &q_rect, &mut results);
    }
    results
}

fn search_intersects_helper<'a, T: SpatialIndexable2D, G: SpatialGeometry>(
    node: &'a Node2D<T>,
    geometry: &G,
    q_rect: &Rect,
    out: &mut Vec<&'a T>,
) {
    if node.is_leaf {
        for e in &node.entries {
            if e.rect.intersects_rect(q_rect) && e.element.intersects_geometry(geometry) {
                out.push(&e.element);
            }
        }
    } else {
        for c in &node.children {
            if c.rect.intersects_rect(q_rect) {
                search_intersects_helper(c, geometry, q_rect, out);
            }
        }
    }
}
