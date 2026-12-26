// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! High-performance 3D R-Tree spatial index for volumetric geographic entities.

use super::indexable::SpatialIndexable3D;
use super::rtree3d_knn::{NearestResult3D, nearest_3d};
use super::rtree3d_node::{
    Entry3D, Node3D, choose_subtree_3d, split_internal_node_3d, split_leaf_node_3d,
};
use super::rtree3d_search::{
    search_box_3d, search_intersects_3d, search_sphere_3d, search_within_3d, search_within_box_3d,
};
use crate::geometry::{Box3D, Point, SpatialGeometry, Sphere3D};

/// High-performance 3D Volumetric R-Tree spatial index.
#[derive(Clone, Debug)]
pub struct RTree3D<T: SpatialIndexable3D> {
    max_entries: usize,
    min_entries: usize,
    root: Node3D<T>,
    count: usize,
}

impl<T: SpatialIndexable3D> Default for RTree3D<T> {
    fn default() -> Self {
        Self::new(16, None)
    }
}

impl<T: SpatialIndexable3D> RTree3D<T> {
    /// Initializes an empty `RTree3D` with configurable capacity.
    pub fn new(max_entries: usize, min_entries: Option<usize>) -> Self {
        let max_e = max_entries.max(4);
        let min_e = min_entries
            .unwrap_or((max_e / 3).max(2))
            .clamp(2, max_e / 2);
        Self {
            max_entries: max_e,
            min_entries: min_e,
            root: Node3D::new(true),
            count: 0,
        }
    }

    /// Returns the number of indexed elements.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Returns true if the index contains zero elements.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Bounding box enclosing all indexed elements.
    pub fn bounds(&self) -> Option<Box3D> {
        if self.count == 0 {
            None
        } else {
            Some(self.root.box3d)
        }
    }

    /// Clears all elements from the index.
    pub fn clear(&mut self) {
        self.root = Node3D::new(true);
        self.count = 0;
    }

    /// Inserts a new volumetric element into the 3D index.
    pub fn insert(&mut self, element: T) {
        let entry = Entry3D {
            box3d: element.box3d(),
            element,
        };
        if let Some(split) =
            insert_entry_recursive_3d(entry, &mut self.root, self.max_entries, self.min_entries)
        {
            let mut new_root = Node3D::new(false);
            let old_root = std::mem::replace(&mut self.root, Node3D::new(true));
            new_root.children.push(old_root);
            new_root.children.push(split);
            new_root.recalculate_box();
            self.root = new_root;
        } else {
            self.root.recalculate_box();
        }
        self.count += 1;
    }

    /// Removes an element by ID and bounding box.
    pub fn remove(&mut self, id: &str, box3d: &Box3D) -> Option<T> {
        if self.count == 0 || !self.root.box3d.intersects_box(box3d) {
            return None;
        }
        let mut orphaned = Vec::new();
        let removed =
            remove_entry_recursive_3d(id, box3d, &mut self.root, self.min_entries, &mut orphaned);
        if removed.is_some() {
            self.count -= 1;
            for entry in orphaned {
                self.insert(entry.element);
                self.count -= 1;
            }
            if !self.root.is_leaf && self.root.children.len() == 1 {
                if let Some(child) = self.root.children.pop() {
                    self.root = child;
                }
            } else {
                self.root.recalculate_box();
            }
        }
        removed
    }

    /// Searches for all elements whose bounding boxes overlap `box3d`.
    pub fn search_box(&self, box3d: &Box3D) -> Vec<&T> {
        search_box_3d(&self.root, self.count, box3d)
    }

    /// Searches for all elements whose bounding boxes are completely enclosed within `box3d`.
    pub fn search_within_box(&self, box3d: &Box3D) -> Vec<&T> {
        search_within_box_3d(&self.root, self.count, box3d)
    }

    /// Searches for all elements whose bounding boxes intersect `sphere`.
    pub fn search_sphere(&self, sphere: &Sphere3D) -> Vec<&T> {
        search_sphere_3d(&self.root, self.count, sphere)
    }

    /// Searches for all elements intersecting an arbitrary `SpatialGeometry`.
    pub fn search_intersects<G: SpatialGeometry>(&self, geometry: &G) -> Vec<&T> {
        search_intersects_3d(&self.root, self.count, geometry)
    }

    /// Searches for all elements strictly contained within an arbitrary `SpatialGeometry`.
    pub fn search_within<G: SpatialGeometry>(&self, geometry: &G) -> Vec<&T> {
        search_within_3d(&self.root, self.count, geometry)
    }

    /// Computes the $k$-nearest neighbors using Best-First Branch-and-Bound search with uniform 3D metric.
    pub fn nearest(
        &self,
        point: &Point,
        k: usize,
        max_distance: Option<f64>,
    ) -> Vec<NearestResult3D<&T>> {
        nearest_3d(&self.root, self.count, point, k, max_distance)
    }
}

fn insert_entry_recursive_3d<T: SpatialIndexable3D>(
    entry: Entry3D<T>,
    node: &mut Node3D<T>,
    max_entries: usize,
    min_entries: usize,
) -> Option<Node3D<T>> {
    if node.is_leaf {
        node.expand_box(&entry.box3d);
        node.entries.push(entry);
        if node.entries.len() > max_entries {
            Some(split_leaf_node_3d(node, min_entries))
        } else {
            None
        }
    } else {
        let best_idx = choose_subtree_3d(node, &entry.box3d);
        node.expand_box(&entry.box3d);
        if let Some(split_child) = insert_entry_recursive_3d(
            entry,
            &mut node.children[best_idx],
            max_entries,
            min_entries,
        ) {
            node.children.push(split_child);
            node.recalculate_box();
            if node.children.len() > max_entries {
                Some(split_internal_node_3d(node, min_entries))
            } else {
                None
            }
        } else {
            None
        }
    }
}

fn remove_entry_recursive_3d<T: SpatialIndexable3D>(
    id: &str,
    box3d: &Box3D,
    node: &mut Node3D<T>,
    min_entries: usize,
    orphaned: &mut Vec<Entry3D<T>>,
) -> Option<T> {
    if !node.box3d.intersects_box(box3d) {
        return None;
    }
    if node.is_leaf {
        if let Some(idx) = node.entries.iter().position(|e| e.element.id() == id) {
            let removed = node.entries.swap_remove(idx);
            node.recalculate_box();
            return Some(removed.element);
        }
        return None;
    }

    let mut removed = None;
    let mut idx = 0;
    while idx < node.children.len() {
        if node.children[idx].box3d.intersects_box(box3d) {
            removed = remove_entry_recursive_3d(
                id,
                box3d,
                &mut node.children[idx],
                min_entries,
                orphaned,
            );
            if removed.is_some() {
                let cur_len = if node.children[idx].is_leaf {
                    node.children[idx].entries.len()
                } else {
                    node.children[idx].children.len()
                };
                if cur_len < min_entries {
                    let underflowed = node.children.swap_remove(idx);
                    collect_entries_3d(underflowed, orphaned);
                } else {
                    node.children[idx].recalculate_box();
                }
                break;
            }
        }
        idx += 1;
    }
    if removed.is_some() {
        node.recalculate_box();
    }
    removed
}

fn collect_entries_3d<T: SpatialIndexable3D>(node: Node3D<T>, out: &mut Vec<Entry3D<T>>) {
    if node.is_leaf {
        out.extend(node.entries);
    } else {
        for child in node.children {
            collect_entries_3d(child, out);
        }
    }
}
