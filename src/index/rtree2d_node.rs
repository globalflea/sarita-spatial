// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Node representation and quadratic split algorithms for 2D R-Tree.

use super::indexable::SpatialIndexable2D;
use crate::geometry::{Point, Rect, traits::SpatialGeometry};

/// Internal leaf entry holding a 2D bounding box and payload element.
#[derive(Clone, Debug)]
pub struct Entry2D<T: SpatialIndexable2D> {
    /// 2D bounding rectangle.
    pub rect: Rect,
    /// Indexed payload element.
    pub element: T,
}

/// Internal R-Tree node holding either child nodes or leaf entries.
#[derive(Clone, Debug)]
pub struct Node2D<T: SpatialIndexable2D> {
    /// Whether this is a leaf node.
    pub is_leaf: bool,
    /// Minimum bounding rectangle enclosing all children or entries.
    pub rect: Rect,
    /// Child subtrees (if internal node).
    pub children: Vec<Node2D<T>>,
    /// Leaf entries (if leaf node).
    pub entries: Vec<Entry2D<T>>,
}

impl<T: SpatialIndexable2D> Node2D<T> {
    /// Creates a new empty node.
    pub fn new(is_leaf: bool) -> Self {
        Self {
            is_leaf,
            rect: Rect::from_bounds(0.0, 0.0, 0.0, 0.0),
            children: Vec::new(),
            entries: Vec::new(),
        }
    }

    /// Recomputes the node's bounding rectangle from its children or entries.
    pub fn recalculate_rect(&mut self) {
        if self.is_leaf {
            if let Some(first) = self.entries.first() {
                let mut r = first.rect;
                for e in &self.entries[1..] {
                    r = r.union(&e.rect);
                }
                self.rect = r;
            } else {
                self.rect = Rect::from_bounds(0.0, 0.0, 0.0, 0.0);
            }
        } else if let Some(first) = self.children.first() {
            let mut r = first.rect;
            for c in &self.children[1..] {
                r = r.union(&c.rect);
            }
            self.rect = r;
        } else {
            self.rect = Rect::from_bounds(0.0, 0.0, 0.0, 0.0);
        }
    }

    /// Expands the node's bounding rectangle to include `other`.
    pub fn expand_rect(&mut self, other: &Rect) {
        if (self.is_leaf && self.entries.is_empty()) || (!self.is_leaf && self.children.is_empty())
        {
            self.rect = *other;
        } else {
            self.rect = self.rect.union(other);
        }
    }
}

/// Selects the child node whose bounding box requires least area enlargement.
pub fn choose_subtree_2d<T: SpatialIndexable2D>(node: &Node2D<T>, rect: &Rect) -> usize {
    let mut best_index = 0;
    let mut min_enlargement = f64::MAX;
    let mut min_area = f64::MAX;

    for (idx, child) in node.children.iter().enumerate() {
        let child_rect = child.rect;
        let current_area = child_rect.area();
        let enlarged_area = child_rect.union(rect).area();
        let enlargement = enlarged_area - current_area;

        if enlargement < min_enlargement {
            min_enlargement = enlargement;
            min_area = current_area;
            best_index = idx;
        } else if (enlargement - min_enlargement).abs() < 1e-9 && current_area < min_area {
            min_area = current_area;
            best_index = idx;
        }
    }
    best_index
}

/// Splits an overfilled leaf node into two nodes using the quadratic split algorithm.
pub fn split_leaf_node_2d<T: SpatialIndexable2D>(
    node: &mut Node2D<T>,
    min_entries: usize,
) -> Node2D<T> {
    let entries = std::mem::take(&mut node.entries);
    let rects: Vec<Rect> = entries.iter().map(|e| e.rect).collect();
    let (seed1, seed2) = pick_seeds_2d(&rects);

    let mut sibling = Node2D::new(true);
    let mut remaining = Vec::with_capacity(entries.len());

    for (idx, entry) in entries.into_iter().enumerate() {
        if idx == seed1 {
            node.entries.push(entry);
        } else if idx == seed2 {
            sibling.entries.push(entry);
        } else {
            remaining.push(entry);
        }
    }

    node.recalculate_rect();
    sibling.recalculate_rect();

    while !remaining.is_empty() {
        if node.entries.len() + remaining.len() == min_entries {
            node.entries.extend(remaining);
            node.recalculate_rect();
            break;
        }
        if sibling.entries.len() + remaining.len() == min_entries {
            sibling.entries.extend(remaining);
            sibling.recalculate_rect();
            break;
        }

        let next_idx = pick_next_entry_2d(&remaining, &node.rect, &sibling.rect);
        let entry = remaining.swap_remove(next_idx);

        let d1 = node.rect.union(&entry.rect).area() - node.rect.area();
        let d2 = sibling.rect.union(&entry.rect).area() - sibling.rect.area();

        if d1 < d2 || (d1 == d2 && node.rect.area() < sibling.rect.area()) {
            node.expand_rect(&entry.rect);
            node.entries.push(entry);
        } else {
            sibling.expand_rect(&entry.rect);
            sibling.entries.push(entry);
        }
    }

    node.recalculate_rect();
    sibling.recalculate_rect();
    sibling
}

/// Splits an overfilled internal node into two nodes using the quadratic split algorithm.
pub fn split_internal_node_2d<T: SpatialIndexable2D>(
    node: &mut Node2D<T>,
    min_entries: usize,
) -> Node2D<T> {
    let children = std::mem::take(&mut node.children);
    let rects: Vec<Rect> = children.iter().map(|c| c.rect).collect();
    let (seed1, seed2) = pick_seeds_2d(&rects);

    let mut sibling = Node2D::new(false);
    let mut remaining = Vec::with_capacity(children.len());

    for (idx, child) in children.into_iter().enumerate() {
        if idx == seed1 {
            node.children.push(child);
        } else if idx == seed2 {
            sibling.children.push(child);
        } else {
            remaining.push(child);
        }
    }

    node.recalculate_rect();
    sibling.recalculate_rect();

    while !remaining.is_empty() {
        if node.children.len() + remaining.len() == min_entries {
            node.children.extend(remaining);
            break;
        }
        if sibling.children.len() + remaining.len() == min_entries {
            sibling.children.extend(remaining);
            break;
        }

        let next_idx = pick_next_node_2d(&remaining, &node.rect, &sibling.rect);
        let child = remaining.swap_remove(next_idx);

        let d1 = node.rect.union(&child.rect).area() - node.rect.area();
        let d2 = sibling.rect.union(&child.rect).area() - sibling.rect.area();

        if d1 < d2 || (d1 == d2 && node.rect.area() < sibling.rect.area()) {
            node.expand_rect(&child.rect);
            node.children.push(child);
        } else {
            sibling.expand_rect(&child.rect);
            sibling.children.push(child);
        }
    }

    node.recalculate_rect();
    sibling.recalculate_rect();
    sibling
}

fn pick_seeds_2d(rects: &[Rect]) -> (usize, usize) {
    let mut max_waste = f64::MIN;
    let mut seed1 = 0;
    let mut seed2 = 1.min(rects.len() - 1);

    for (i, r1) in rects.iter().enumerate() {
        for (j, r2) in rects.iter().enumerate().skip(i + 1) {
            let waste = r1.union(r2).area() - r1.area() - r2.area();
            if waste > max_waste {
                max_waste = waste;
                seed1 = i;
                seed2 = j;
            }
        }
    }
    (seed1, seed2)
}

fn pick_next_entry_2d<T: SpatialIndexable2D>(
    entries: &[Entry2D<T>],
    r1: &Rect,
    r2: &Rect,
) -> usize {
    let mut max_diff = -1.0;
    let mut best_idx = 0;

    for (idx, entry) in entries.iter().enumerate() {
        let d1 = r1.union(&entry.rect).area() - r1.area();
        let d2 = r2.union(&entry.rect).area() - r2.area();
        let diff = (d1 - d2).abs();
        if diff > max_diff {
            max_diff = diff;
            best_idx = idx;
        }
    }
    best_idx
}

fn pick_next_node_2d<T: SpatialIndexable2D>(nodes: &[Node2D<T>], r1: &Rect, r2: &Rect) -> usize {
    let mut max_diff = -1.0;
    let mut best_idx = 0;

    for (idx, node) in nodes.iter().enumerate() {
        let d1 = r1.union(&node.rect).area() - r1.area();
        let d2 = r2.union(&node.rect).area() - r2.area();
        let diff = (d1 - d2).abs();
        if diff > max_diff {
            max_diff = diff;
            best_idx = idx;
        }
    }
    best_idx
}

/// Geodesic distance from a query point to a 2D bounding rectangle, handling antimeridian wrap.
#[inline]
pub fn point_distance_to_rect_2d(point: &Point, rect: &Rect) -> f64 {
    rect.distance_to_point(point)
}
