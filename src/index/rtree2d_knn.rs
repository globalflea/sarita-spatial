// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Best-First Branch-and-Bound $k$-Nearest Neighbors search for 2D R-Tree.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use super::indexable::SpatialIndexable2D;
use super::rtree2d_node::{Node2D, point_distance_to_rect_2d};
use crate::geometry::Point;

/// Result entry for a $k$-Nearest Neighbors query.
#[derive(Clone, Debug)]
pub struct NearestResult<T> {
    /// Reference to the matching indexed element.
    pub element: T,
    /// Distance in meters from the query point to the element.
    pub distance: f64,
}

enum QueueItem<'a, T: SpatialIndexable2D> {
    Node(&'a Node2D<T>, f64),
    Element(&'a T, f64),
}

impl<T: SpatialIndexable2D> PartialEq for QueueItem<'_, T> {
    fn eq(&self, other: &Self) -> bool {
        self.distance() == other.distance()
    }
}

impl<T: SpatialIndexable2D> Eq for QueueItem<'_, T> {}

impl<T: SpatialIndexable2D> PartialOrd for QueueItem<'_, T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T: SpatialIndexable2D> Ord for QueueItem<'_, T> {
    fn cmp(&self, other: &Self) -> Ordering {
        // Min-heap ordering (smallest distance has highest priority)
        other.distance().total_cmp(&self.distance())
    }
}

impl<T: SpatialIndexable2D> QueueItem<'_, T> {
    fn distance(&self) -> f64 {
        match self {
            Self::Node(_, d) | Self::Element(_, d) => *d,
        }
    }
}

/// Executes Best-First Branch-and-Bound $k$-NN traversal on a 2D R-Tree root.
pub fn nearest_2d<'a, T: SpatialIndexable2D>(
    root: &'a Node2D<T>,
    count: usize,
    point: &Point,
    k: usize,
    max_distance: Option<f64>,
) -> Vec<NearestResult<&'a T>> {
    if count == 0 || k == 0 {
        return Vec::new();
    }
    let root_dist = point_distance_to_rect_2d(point, &root.rect);
    if let Some(max_d) = max_distance {
        if root_dist > max_d {
            return Vec::new();
        }
    }

    let mut pq = BinaryHeap::new();
    pq.push(QueueItem::Node(root, root_dist));
    let mut results = Vec::with_capacity(k);

    while let Some(item) = pq.pop() {
        if let Some(max_d) = max_distance {
            if item.distance() > max_d {
                continue;
            }
        }
        match item {
            QueueItem::Element(elem, dist) => {
                results.push(NearestResult {
                    element: elem,
                    distance: dist,
                });
                if results.len() >= k {
                    break;
                }
            }
            QueueItem::Node(node, _) => {
                if node.is_leaf {
                    for e in &node.entries {
                        let d = e.element.distance_to_point(point);
                        if let Some(max_d) = max_distance {
                            if d > max_d {
                                continue;
                            }
                        }
                        pq.push(QueueItem::Element(&e.element, d));
                    }
                } else {
                    for c in &node.children {
                        let d = point_distance_to_rect_2d(point, &c.rect);
                        if let Some(max_d) = max_distance {
                            if d > max_d {
                                continue;
                            }
                        }
                        pq.push(QueueItem::Node(c, d));
                    }
                }
            }
        }
    }
    results
}
