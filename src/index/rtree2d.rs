// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! High-performance 2D R-Tree spatial index with quadratic split and Best-First k-NN.

use super::indexable::SpatialIndexable2D;
use super::rtree2d_knn::{NearestResult, nearest_2d};
use super::rtree2d_node::{
    Entry2D, Node2D, choose_subtree_2d, split_internal_node_2d, split_leaf_node_2d,
};
use super::rtree2d_search::{search_intersects_2d, search_rect_2d, search_within_2d};
use crate::geometry::{Point, Rect, SpatialGeometry};

/// High-performance 2D R-Tree spatial index.
#[derive(Clone, Debug)]
pub struct RTree2D<T: SpatialIndexable2D> {
    max_entries: usize,
    min_entries: usize,
    root: Node2D<T>,
    count: usize,
}

impl<T: SpatialIndexable2D> Default for RTree2D<T> {
    fn default() -> Self {
        Self::new(16, None)
    }
}

impl<T: SpatialIndexable2D> RTree2D<T> {
    /// Initializes an empty `RTree2D` with configurable capacity.
    pub fn new(max_entries: usize, min_entries: Option<usize>) -> Self {
        let max_e = max_entries.max(4);
        let min_e = min_entries
            .unwrap_or((max_e / 3).max(2))
            .clamp(2, max_e / 2);
        Self {
            max_entries: max_e,
            min_entries: min_e,
            root: Node2D::new(true),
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

    /// Bounding rectangle enclosing all indexed elements.
    pub fn bounds(&self) -> Rect {
        if self.count == 0 {
            Rect::empty()
        } else {
            self.root.rect
        }
    }

    /// Clears all elements from the index.
    pub fn clear(&mut self) {
        self.root = Node2D::new(true);
        self.count = 0;
    }

    /// Inserts a new element into the index.
    pub fn insert(&mut self, element: T) {
        let entry = Entry2D {
            rect: element.rect(),
            element,
        };
        if let Some(split) =
            insert_entry_recursive(entry, &mut self.root, self.max_entries, self.min_entries)
        {
            let mut new_root = Node2D::new(false);
            let old_root = std::mem::replace(&mut self.root, Node2D::new(true));
            new_root.children.push(old_root);
            new_root.children.push(split);
            new_root.recalculate_rect();
            self.root = new_root;
        } else {
            self.root.recalculate_rect();
        }
        self.count += 1;
    }

    /// Removes an element by ID and bounding box.
    pub fn remove(&mut self, id: &str, rect: &Rect) -> Option<T> {
        if self.count == 0 || !self.root.rect.intersects_rect(rect) {
            return None;
        }
        let mut orphaned = Vec::new();
        let removed =
            remove_entry_recursive(id, rect, &mut self.root, self.min_entries, &mut orphaned);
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
                self.root.recalculate_rect();
            }
        }
        removed
    }

    /// Searches for all elements whose bounding boxes overlap `rect`.
    pub fn search_rect(&self, rect: &Rect) -> Vec<&T> {
        search_rect_2d(&self.root, self.count, rect)
    }

    /// Searches for all elements whose geometry strictly falls within `geometry`.
    pub fn search_within<G: SpatialGeometry>(&self, geometry: &G) -> Vec<&T> {
        search_within_2d(&self.root, self.count, geometry)
    }

    /// Searches for all elements intersecting `geometry`.
    pub fn search_intersects<G: SpatialGeometry>(&self, geometry: &G) -> Vec<&T> {
        search_intersects_2d(&self.root, self.count, geometry)
    }

    /// Computes the $k$-nearest neighbors using Best-First Branch-and-Bound search.
    pub fn nearest(
        &self,
        point: &Point,
        k: usize,
        max_distance: Option<f64>,
    ) -> Vec<NearestResult<&T>> {
        nearest_2d(&self.root, self.count, point, k, max_distance)
    }
}

fn insert_entry_recursive<T: SpatialIndexable2D>(
    entry: Entry2D<T>,
    node: &mut Node2D<T>,
    max_entries: usize,
    min_entries: usize,
) -> Option<Node2D<T>> {
    if node.is_leaf {
        node.expand_rect(&entry.rect);
        node.entries.push(entry);
        if node.entries.len() > max_entries {
            Some(split_leaf_node_2d(node, min_entries))
        } else {
            None
        }
    } else {
        let best_idx = choose_subtree_2d(node, &entry.rect);
        node.expand_rect(&entry.rect);
        if let Some(split_child) = insert_entry_recursive(
            entry,
            &mut node.children[best_idx],
            max_entries,
            min_entries,
        ) {
            node.children.push(split_child);
            node.recalculate_rect();
            if node.children.len() > max_entries {
                Some(split_internal_node_2d(node, min_entries))
            } else {
                None
            }
        } else {
            None
        }
    }
}

fn remove_entry_recursive<T: SpatialIndexable2D>(
    id: &str,
    rect: &Rect,
    node: &mut Node2D<T>,
    min_entries: usize,
    orphaned: &mut Vec<Entry2D<T>>,
) -> Option<T> {
    if !node.rect.intersects_rect(rect) {
        return None;
    }
    if node.is_leaf {
        if let Some(idx) = node.entries.iter().position(|e| e.element.id() == id) {
            let removed = node.entries.swap_remove(idx);
            node.recalculate_rect();
            return Some(removed.element);
        }
        return None;
    }

    let mut removed = None;
    let mut idx = 0;
    while idx < node.children.len() {
        if node.children[idx].rect.intersects_rect(rect) {
            removed =
                remove_entry_recursive(id, rect, &mut node.children[idx], min_entries, orphaned);
            if removed.is_some() {
                let cur_len = if node.children[idx].is_leaf {
                    node.children[idx].entries.len()
                } else {
                    node.children[idx].children.len()
                };
                if cur_len < min_entries {
                    let underflowed = node.children.swap_remove(idx);
                    collect_entries_2d(underflowed, orphaned);
                } else {
                    node.children[idx].recalculate_rect();
                }
                break;
            }
        }
        idx += 1;
    }
    if removed.is_some() {
        node.recalculate_rect();
    }
    removed
}

fn collect_entries_2d<T: SpatialIndexable2D>(node: Node2D<T>, out: &mut Vec<Entry2D<T>>) {
    if node.is_leaf {
        out.extend(node.entries);
    } else {
        for child in node.children {
            collect_entries_2d(child, out);
        }
    }
}
