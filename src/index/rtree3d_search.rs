// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Geometric query execution (box, strict within, sphere, intersection) for 3D R-Tree.

use super::indexable::SpatialIndexable3D;
use super::rtree3d_node::Node3D;
use crate::geometry::{Box3D, SpatialGeometry, Sphere3D};

/// Searches for all elements whose bounding boxes overlap `box3d`.
pub fn search_box_3d<'a, T: SpatialIndexable3D>(
    root: &'a Node3D<T>,
    count: usize,
    box3d: &Box3D,
) -> Vec<&'a T> {
    let mut results = Vec::new();
    if count > 0 && root.box3d.intersects_box(box3d) {
        search_box_helper(root, box3d, &mut results);
    }
    results
}

fn search_box_helper<'a, T: SpatialIndexable3D>(
    node: &'a Node3D<T>,
    box3d: &Box3D,
    out: &mut Vec<&'a T>,
) {
    if node.is_leaf {
        for e in &node.entries {
            if e.box3d.intersects_box(box3d) {
                out.push(&e.element);
            }
        }
    } else {
        for c in &node.children {
            if c.box3d.intersects_box(box3d) {
                search_box_helper(c, box3d, out);
            }
        }
    }
}

/// Searches for all elements whose bounding boxes are completely enclosed within `box3d`.
pub fn search_within_box_3d<'a, T: SpatialIndexable3D>(
    root: &'a Node3D<T>,
    count: usize,
    box3d: &Box3D,
) -> Vec<&'a T> {
    let mut results = Vec::new();
    if count > 0 && root.box3d.intersects_box(box3d) {
        search_within_box_helper(root, box3d, &mut results);
    }
    results
}

fn search_within_box_helper<'a, T: SpatialIndexable3D>(
    node: &'a Node3D<T>,
    box3d: &Box3D,
    out: &mut Vec<&'a T>,
) {
    if node.is_leaf {
        for e in &node.entries {
            if box3d.contains_box(&e.box3d) {
                out.push(&e.element);
            }
        }
    } else {
        for c in &node.children {
            if c.box3d.intersects_box(box3d) {
                search_within_box_helper(c, box3d, out);
            }
        }
    }
}

/// Searches for all elements whose bounding boxes intersect `sphere`.
pub fn search_sphere_3d<'a, T: SpatialIndexable3D>(
    root: &'a Node3D<T>,
    count: usize,
    sphere: &Sphere3D,
) -> Vec<&'a T> {
    let mut results = Vec::new();
    let s_box = sphere.bounding_box();
    if count > 0 && root.box3d.intersects_box(&s_box) {
        search_sphere_helper(root, sphere, &s_box, &mut results);
    }
    results
}

fn search_sphere_helper<'a, T: SpatialIndexable3D>(
    node: &'a Node3D<T>,
    sphere: &Sphere3D,
    s_box: &Box3D,
    out: &mut Vec<&'a T>,
) {
    if node.is_leaf {
        for e in &node.entries {
            if e.box3d.intersects_box(s_box) && sphere.intersects_box(&e.box3d) {
                out.push(&e.element);
            }
        }
    } else {
        for c in &node.children {
            if c.box3d.intersects_box(s_box) {
                search_sphere_helper(c, sphere, s_box, out);
            }
        }
    }
}

/// Searches for all elements intersecting an arbitrary `SpatialGeometry`.
pub fn search_intersects_3d<'a, T: SpatialIndexable3D, G: SpatialGeometry>(
    root: &'a Node3D<T>,
    count: usize,
    geometry: &G,
) -> Vec<&'a T> {
    if let Some(target_box) = geometry.as_box3d() {
        return search_box_3d(root, count, target_box);
    }
    let mut results = Vec::new();
    if count > 0 && root.box3d.intersects_geometry(geometry) {
        search_intersects_geom_helper(root, geometry, &mut results);
    }
    results
}

fn search_intersects_geom_helper<'a, T: SpatialIndexable3D, G: SpatialGeometry>(
    node: &'a Node3D<T>,
    geometry: &G,
    out: &mut Vec<&'a T>,
) {
    if node.is_leaf {
        for e in &node.entries {
            if e.box3d.intersects_geometry(geometry) && e.element.intersects_geometry(geometry) {
                out.push(&e.element);
            }
        }
    } else {
        for c in &node.children {
            if c.box3d.intersects_geometry(geometry) {
                search_intersects_geom_helper(c, geometry, out);
            }
        }
    }
}

/// Searches for all elements strictly contained within an arbitrary `SpatialGeometry`.
pub fn search_within_3d<'a, T: SpatialIndexable3D, G: SpatialGeometry>(
    root: &'a Node3D<T>,
    count: usize,
    geometry: &G,
) -> Vec<&'a T> {
    if let Some(target_box) = geometry.as_box3d() {
        return search_within_box_3d(root, count, target_box);
    }
    let mut results = Vec::new();
    if count > 0 && root.box3d.intersects_geometry(geometry) {
        search_within_geom_helper(root, geometry, &mut results);
    }
    results
}

fn search_within_geom_helper<'a, T: SpatialIndexable3D, G: SpatialGeometry>(
    node: &'a Node3D<T>,
    geometry: &G,
    out: &mut Vec<&'a T>,
) {
    if node.is_leaf {
        for e in &node.entries {
            if e.element.is_within_geometry(geometry) {
                out.push(&e.element);
            }
        }
    } else {
        for c in &node.children {
            if c.box3d.intersects_geometry(geometry) {
                search_within_geom_helper(c, geometry, out);
            }
        }
    }
}
