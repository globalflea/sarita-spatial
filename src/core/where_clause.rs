// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Secondary metadata attribute filtering predicates (`WHERE`, `WHEREIN`, `WHEREVAL`).

use serde::{Deserialize, Serialize};
use std::fmt;

use crate::index::{FieldMap, FieldValue};

/// Comparison operators supported in secondary `WHERE` evaluations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ComparisonOp {
    /// Equal (`==`).
    Equal,
    /// Not equal (`!=`).
    NotEqual,
    /// Less than (`<`).
    LessThan,
    /// Less than or equal (`<=`).
    LessThanOrEqual,
    /// Greater than (`>`).
    GreaterThan,
    /// Greater than or equal (`>=`).
    GreaterThanOrEqual,
}

impl fmt::Display for ComparisonOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Equal => write!(f, "=="),
            Self::NotEqual => write!(f, "!="),
            Self::LessThan => write!(f, "<"),
            Self::LessThanOrEqual => write!(f, "<="),
            Self::GreaterThan => write!(f, ">"),
            Self::GreaterThanOrEqual => write!(f, ">="),
        }
    }
}

/// Strongly-typed filtering predicate for secondary `WHERE` clauses.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum WhereClause {
    /// Range interval predicate: `min <= fields[field] <= max`.
    Range {
        /// Target field name.
        field: String,
        /// Minimum inclusive value.
        min: f64,
        /// Maximum inclusive value.
        max: f64,
    },
    /// Set containment predicate: `fields[field] in values`.
    InSet {
        /// Target field name.
        field: String,
        /// Candidate allowed values.
        values: Vec<FieldValue>,
    },
    /// Value comparison predicate: `fields[field] op value`.
    Compare {
        /// Target field name.
        field: String,
        /// Comparison operator.
        op: ComparisonOp,
        /// Target comparison value.
        value: FieldValue,
    },
}

impl WhereClause {
    /// Returns the target field name evaluated by this predicate.
    pub fn field(&self) -> &str {
        match self {
            Self::Range { field, .. } | Self::InSet { field, .. } | Self::Compare { field, .. } => {
                field
            }
        }
    }

    /// Evaluates whether the attributes in `fields` satisfy this predicate.
    pub fn matches(&self, fields: &FieldMap) -> bool {
        match self {
            Self::Range { field, min, max } => {
                if let Some(val) = fields.get_f64(field) {
                    val >= *min && val <= *max
                } else {
                    false
                }
            }
            Self::InSet { field, values } => {
                if let Some(actual) = fields.get(field) {
                    values.contains(actual)
                } else {
                    false
                }
            }
            Self::Compare { field, op, value } => {
                if let Some(actual) = fields.get(field) {
                    evaluate_comparison(actual, *op, value)
                } else {
                    false
                }
            }
        }
    }
}

fn evaluate_comparison(actual: &FieldValue, op: ComparisonOp, target: &FieldValue) -> bool {
    match (actual, target) {
        (FieldValue::Number(a), FieldValue::Number(b)) => match op {
            ComparisonOp::Equal => (a - b).abs() < f64::EPSILON,
            ComparisonOp::NotEqual => (a - b).abs() >= f64::EPSILON,
            ComparisonOp::LessThan => a < b,
            ComparisonOp::LessThanOrEqual => a <= b,
            ComparisonOp::GreaterThan => a > b,
            ComparisonOp::GreaterThanOrEqual => a >= b,
        },
        (FieldValue::String(a), FieldValue::String(b)) => match op {
            ComparisonOp::Equal => a == b,
            ComparisonOp::NotEqual => a != b,
            ComparisonOp::LessThan => a < b,
            ComparisonOp::LessThanOrEqual => a <= b,
            ComparisonOp::GreaterThan => a > b,
            ComparisonOp::GreaterThanOrEqual => a >= b,
        },
        (FieldValue::Boolean(a), FieldValue::Boolean(b)) => match op {
            ComparisonOp::Equal => a == b,
            ComparisonOp::NotEqual => a != b,
            ComparisonOp::LessThan => !a && *b,
            ComparisonOp::LessThanOrEqual => a == b || (!a && *b),
            ComparisonOp::GreaterThan => *a && !b,
            ComparisonOp::GreaterThanOrEqual => a == b || (*a && !b),
        },
        _ => matches!(op, ComparisonOp::NotEqual),
    }
}
