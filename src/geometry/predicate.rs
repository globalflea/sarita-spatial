// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Spatial relationship predicates (`Within`, `Intersects`) and evaluator.

use super::traits::{SpatialGeometry, geometry_intersects};
use serde::{Deserialize, Serialize};

/// Supported spatial relationship predicates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpatialPredicate {
    /// Subject geometry is completely enclosed within target geometry.
    Within,
    /// Subject geometry shares any common space with target geometry.
    Intersects,
}

/// Evaluator for spatial relationship predicates between arbitrary geometries.
pub struct SpatialPredicateEvaluator;

impl SpatialPredicateEvaluator {
    /// Evaluates `predicate` between `subject` and `target`.
    #[must_use]
    pub fn evaluate(
        subject: &dyn SpatialGeometry,
        predicate: SpatialPredicate,
        target: &dyn SpatialGeometry,
    ) -> bool {
        match predicate {
            SpatialPredicate::Intersects => geometry_intersects(subject, target),
            SpatialPredicate::Within => Self::is_within(subject, target),
        }
    }

    /// Evaluates whether `subject` lies wholly within `target`.
    #[must_use]
    pub fn is_within(subject: &dyn SpatialGeometry, target: &dyn SpatialGeometry) -> bool {
        let s_rect = subject.bounding_rect();
        let t_rect = target.bounding_rect();
        if !t_rect.intersects_rect(&s_rect) {
            return false;
        }

        if let (Some(s_alt), Some(t_alt)) =
            (subject.altitude_interval(), target.altitude_interval())
        {
            if s_alt.min < t_alt.min || s_alt.max > t_alt.max {
                return false;
            }
        }

        if let Some(pt) = subject.as_point() {
            return target.contains_point(pt);
        }

        if let Some(r) = subject.as_rect() {
            if let Some(tr) = target.as_rect() {
                return tr.contains_rect(r);
            }
            return r.corners().iter().all(|c| target.contains_point(c));
        }

        if let Some(bx) = subject.as_box3d() {
            if let Some(tbx) = target.as_box3d() {
                return tbx.contains_box(bx);
            }
            if let Some(prism) = target.as_prism3d() {
                return prism.altitude.contains_interval(&bx.altitude())
                    && prism.base.contains_point(&bx.center());
            }
            if let Some(cyl) = target.as_cylinder3d() {
                return cyl.altitude.contains_interval(&bx.altitude())
                    && cyl.contains_point(&bx.center());
            }
            if let Some(sphere) = target.as_sphere3d() {
                return sphere.contains_point(&bx.center());
            }
            return bx.corners().iter().all(|c| target.contains_point(c));
        }

        if let Some(poly) = subject.as_polygon() {
            return poly.exterior.iter().all(|p| target.contains_point(p));
        }

        if let Some(line) = subject.as_line_string() {
            return line.coordinates.iter().all(|p| target.contains_point(p));
        }

        target.contains_point(&subject.center())
    }
}
