// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Best-First Branch-and-Bound $k$-Nearest Neighbors search for 3D R-Tree.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use super::indexable::SpatialIndexable3D;
use super::rtree3d_node::{Node3D, point_distance_to_box3d};
use crate::geometry::Point;

/// Result entry for a 3D $k$-Nearest Neighbors query.
#[derive(Clone, Debug)]
pub struct NearestResult3D<T> {
    /// Reference to the matching indexed element.
    pub element: T,
    /// 3D distance in meters from the query point to the element.
    pub distance: f64,
}

enum QueueItem3D<'a, T: SpatialIndexable3D> {
    Node(&'a Node3D<T>, f64),
    Element(&'a T, f64),
}

impl<T: SpatialIndexable3D> PartialEq for QueueItem3D<'_, T> {
    fn eq(&self, other: &Self) -> bool {
        self.distance() == other.distance()
    }
}

impl<T: SpatialIndexable3D> Eq for QueueItem3D<'_, T> {}

impl<T: SpatialIndexable3D> PartialOrd for QueueItem3D<'_, T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T: SpatialIndexable3D> Ord for QueueItem3D<'_, T> {
    fn cmp(&self, other: &Self) -> Ordering {
        // Min-heap ordering (smallest distance has highest priority)
        other.distance().total_cmp(&self.distance())
    }
}

impl<T: SpatialIndexable3D> QueueItem3D<'_, T> {
    fn distance(&self) -> f64 {
        match self {
            Self::Node(_, d) | Self::Element(_, d) => *d,
        }
    }
}

/// Executes Best-First Branch-and-Bound $k$-NN traversal on a 3D R-Tree root.
pub fn nearest_3d<'a, T: SpatialIndexable3D>(
    root: &'a Node3D<T>,
    count: usize,
    point: &Point,
    k: usize,
    max_distance: Option<f64>,
) -> Vec<NearestResult3D<&'a T>> {
    if count == 0 || k == 0 {
        return Vec::new();
    }
    let root_dist = point_distance_to_box3d(point, &root.box3d);
    if let Some(max_d) = max_distance {
        if root_dist > max_d {
            return Vec::new();
        }
    }

    let mut pq = BinaryHeap::new();
    pq.push(QueueItem3D::Node(root, root_dist));
    let mut results = Vec::with_capacity(k);

    while let Some(item) = pq.pop() {
        if let Some(max_d) = max_distance {
            if item.distance() > max_d {
                continue;
            }
        }
        match item {
            QueueItem3D::Element(elem, dist) => {
                results.push(NearestResult3D {
                    element: elem,
                    distance: dist,
                });
                if results.len() >= k {
                    break;
                }
            }
            QueueItem3D::Node(node, _) => {
                if node.is_leaf {
                    for e in &node.entries {
                        let d = e.element.distance_3d_to_point(point);
                        if let Some(max_d) = max_distance {
                            if d > max_d {
                                continue;
                            }
                        }
                        pq.push(QueueItem3D::Element(&e.element, d));
                    }
                } else {
                    for c in &node.children {
                        let d = point_distance_to_box3d(point, &c.box3d);
                        if let Some(max_d) = max_distance {
                            if d > max_d {
                                continue;
                            }
                        }
                        pq.push(QueueItem3D::Node(c, d));
                    }
                }
            }
        }
    }
    results
}
