// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Node representation and volumetric quadratic split algorithms for 3D R-Tree.

use super::indexable::SpatialIndexable3D;
use crate::geometry::{Box3D, Point, traits::SpatialGeometry};

/// Internal leaf entry holding a 3D bounding box and payload element.
#[derive(Clone, Debug)]
pub struct Entry3D<T: SpatialIndexable3D> {
    /// 3D bounding box.
    pub box3d: Box3D,
    /// Indexed payload element.
    pub element: T,
}

/// Internal 3D R-Tree node holding either child nodes or leaf entries.
#[derive(Clone, Debug)]
pub struct Node3D<T: SpatialIndexable3D> {
    /// Whether this is a leaf node.
    pub is_leaf: bool,
    /// Minimum 3D bounding box enclosing all children or entries.
    pub box3d: Box3D,
    /// Child subtrees (if internal node).
    pub children: Vec<Node3D<T>>,
    /// Leaf entries (if leaf node).
    pub entries: Vec<Entry3D<T>>,
}

impl<T: SpatialIndexable3D> Node3D<T> {
    /// Creates a new empty 3D node.
    pub fn new(is_leaf: bool) -> Self {
        Self {
            is_leaf,
            box3d: Box3D::new(Point::zero_3d(), Point::zero_3d()),
            children: Vec::new(),
            entries: Vec::new(),
        }
    }

    /// Recomputes the node's bounding box from its children or entries.
    pub fn recalculate_box(&mut self) {
        if self.is_leaf {
            if let Some(first) = self.entries.first() {
                self.box3d = self.entries[1..]
                    .iter()
                    .fold(first.box3d, |acc, e| acc.union(&e.box3d));
            } else {
                self.box3d = Box3D::new(Point::zero_3d(), Point::zero_3d());
            }
        } else if let Some(first) = self.children.first() {
            self.box3d = self.children[1..]
                .iter()
                .fold(first.box3d, |acc, c| acc.union(&c.box3d));
        } else {
            self.box3d = Box3D::new(Point::zero_3d(), Point::zero_3d());
        }
    }

    /// Expands the node's bounding box to include `other`.
    pub fn expand_box(&mut self, other: &Box3D) {
        if (self.is_leaf && self.entries.is_empty()) || (!self.is_leaf && self.children.is_empty())
        {
            self.box3d = *other;
        } else {
            self.box3d = self.box3d.union(other);
        }
    }
}

/// Selects the child node whose bounding box requires least volumetric expansion, breaking ties by surface area.
pub fn choose_subtree_3d<T: SpatialIndexable3D>(node: &Node3D<T>, box3d: &Box3D) -> usize {
    let mut best_index = 0;
    let mut min_vol_enlargement = f64::MAX;
    let mut min_area_enlargement = f64::MAX;
    let mut min_vol = f64::MAX;

    for (idx, child) in node.children.iter().enumerate() {
        let child_box = child.box3d;
        let current_vol = child_box.volume();
        let enlarged_box = child_box.union(box3d);
        let vol_enlargement = enlarged_box.volume() - current_vol;
        let area_enlargement = enlarged_box.surface_area() - child_box.surface_area();

        if vol_enlargement < min_vol_enlargement - 1e-9 {
            min_vol_enlargement = vol_enlargement;
            min_area_enlargement = area_enlargement;
            min_vol = current_vol;
            best_index = idx;
        } else if (vol_enlargement - min_vol_enlargement).abs() <= 1e-9 {
            if area_enlargement < min_area_enlargement - 1e-9 {
                min_area_enlargement = area_enlargement;
                min_vol = current_vol;
                best_index = idx;
            } else if (area_enlargement - min_area_enlargement).abs() <= 1e-9
                && current_vol < min_vol
            {
                min_vol = current_vol;
                best_index = idx;
            }
        }
    }
    best_index
}

fn prefer_first_box(b1: &Box3D, b2: &Box3D, target: &Box3D, len1: usize, len2: usize) -> bool {
    let u1 = b1.union(target);
    let u2 = b2.union(target);
    let d1 = u1.volume() - b1.volume();
    let d2 = u2.volume() - b2.volume();
    if (d1 - d2).abs() > 1e-9 {
        return d1 < d2;
    }
    let a1 = u1.surface_area() - b1.surface_area();
    let a2 = u2.surface_area() - b2.surface_area();
    if (a1 - a2).abs() > 1e-9 {
        return a1 < a2;
    }
    if (b1.volume() - b2.volume()).abs() > 1e-9 {
        return b1.volume() < b2.volume();
    }
    len1 <= len2
}

/// Splits an overfilled leaf node into two nodes using the 3D quadratic split algorithm.
pub fn split_leaf_node_3d<T: SpatialIndexable3D>(
    node: &mut Node3D<T>,
    min_entries: usize,
) -> Node3D<T> {
    let entries = std::mem::take(&mut node.entries);
    let boxes: Vec<Box3D> = entries.iter().map(|e| e.box3d).collect();
    let (seed1, seed2) = pick_seeds_3d(&boxes);

    let mut sibling = Node3D::new(true);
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

    node.recalculate_box();
    sibling.recalculate_box();

    while !remaining.is_empty() {
        if node.entries.len() + remaining.len() == min_entries {
            node.entries.extend(remaining);
            break;
        }
        if sibling.entries.len() + remaining.len() == min_entries {
            sibling.entries.extend(remaining);
            break;
        }
        let next_idx = pick_next_entry_3d(&remaining, &node.box3d, &sibling.box3d);
        let entry = remaining.swap_remove(next_idx);
        if prefer_first_box(
            &node.box3d,
            &sibling.box3d,
            &entry.box3d,
            node.entries.len(),
            sibling.entries.len(),
        ) {
            node.expand_box(&entry.box3d);
            node.entries.push(entry);
        } else {
            sibling.expand_box(&entry.box3d);
            sibling.entries.push(entry);
        }
    }

    node.recalculate_box();
    sibling.recalculate_box();
    sibling
}

/// Splits an overfilled internal node into two nodes using the 3D quadratic split algorithm.
pub fn split_internal_node_3d<T: SpatialIndexable3D>(
    node: &mut Node3D<T>,
    min_entries: usize,
) -> Node3D<T> {
    let children = std::mem::take(&mut node.children);
    let boxes: Vec<Box3D> = children.iter().map(|c| c.box3d).collect();
    let (seed1, seed2) = pick_seeds_3d(&boxes);

    let mut sibling = Node3D::new(false);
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

    node.recalculate_box();
    sibling.recalculate_box();

    while !remaining.is_empty() {
        if node.children.len() + remaining.len() == min_entries {
            node.children.extend(remaining);
            break;
        }
        if sibling.children.len() + remaining.len() == min_entries {
            sibling.children.extend(remaining);
            break;
        }
        let next_idx = pick_next_node_3d(&remaining, &node.box3d, &sibling.box3d);
        let child = remaining.swap_remove(next_idx);
        if prefer_first_box(
            &node.box3d,
            &sibling.box3d,
            &child.box3d,
            node.children.len(),
            sibling.children.len(),
        ) {
            node.expand_box(&child.box3d);
            node.children.push(child);
        } else {
            sibling.expand_box(&child.box3d);
            sibling.children.push(child);
        }
    }

    node.recalculate_box();
    sibling.recalculate_box();
    sibling
}

fn pick_seeds_3d(boxes: &[Box3D]) -> (usize, usize) {
    let mut max_waste = f64::MIN;
    let mut max_area_waste = f64::MIN;
    let mut seed1 = 0;
    let mut seed2 = 1.min(boxes.len().saturating_sub(1));

    for (i, b1) in boxes.iter().enumerate() {
        for (j, b2) in boxes.iter().enumerate().skip(i + 1) {
            let u = b1.union(b2);
            let waste = u.volume() - b1.volume() - b2.volume();
            let area_waste = u.surface_area() - b1.surface_area() - b2.surface_area();
            if waste > max_waste + 1e-9 {
                max_waste = waste;
                max_area_waste = area_waste;
                seed1 = i;
                seed2 = j;
            } else if (waste - max_waste).abs() <= 1e-9 && area_waste > max_area_waste {
                max_area_waste = area_waste;
                seed1 = i;
                seed2 = j;
            }
        }
    }
    (seed1, seed2)
}

fn enlargement_diff(b1: &Box3D, b2: &Box3D, target: &Box3D) -> f64 {
    let u1 = b1.union(target);
    let u2 = b2.union(target);
    let diff = ((u1.volume() - b1.volume()) - (u2.volume() - b2.volume())).abs();
    if diff < 1e-9 {
        ((u1.surface_area() - b1.surface_area()) - (u2.surface_area() - b2.surface_area())).abs()
    } else {
        diff
    }
}

fn pick_next_entry_3d<T: SpatialIndexable3D>(
    entries: &[Entry3D<T>],
    b1: &Box3D,
    b2: &Box3D,
) -> usize {
    let mut max_diff = -1.0;
    let mut best_idx = 0;
    for (idx, entry) in entries.iter().enumerate() {
        let diff = enlargement_diff(b1, b2, &entry.box3d);
        if diff > max_diff {
            max_diff = diff;
            best_idx = idx;
        }
    }
    best_idx
}

fn pick_next_node_3d<T: SpatialIndexable3D>(nodes: &[Node3D<T>], b1: &Box3D, b2: &Box3D) -> usize {
    let mut max_diff = -1.0;
    let mut best_idx = 0;
    for (idx, node) in nodes.iter().enumerate() {
        let diff = enlargement_diff(b1, b2, &node.box3d);
        if diff > max_diff {
            max_diff = diff;
            best_idx = idx;
        }
    }
    best_idx
}

/// Uniform composite 3D distance from a query point to a 3D bounding box.
#[inline]
pub fn point_distance_to_box3d(point: &Point, box3d: &Box3D) -> f64 {
    box3d.distance_to_point(point)
}
