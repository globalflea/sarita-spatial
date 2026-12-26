// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Spatial state transition identifiers emitted by geofencing evaluation.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt;
use std::str::FromStr;

use crate::error::{Result, SpatialError};

/// Spatial state transitions emitted by geofences when objects move, mutate, or are removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GeofenceDetect {
    /// Object was outside (or non-existent) and has moved inside the fence boundary.
    Enter,
    /// Object was inside and has moved outside (or was deleted).
    Exit,
    /// Object was inside and remains inside the fence boundary across position update.
    Inside,
    /// Object was outside and remains outside the fence boundary without crossing.
    Outside,
    /// Object moved from outside to outside, but its linear movement path crossed the fence.
    Cross,
}

impl GeofenceDetect {
    /// Returns a set containing all five possible detection transitions.
    #[must_use]
    pub fn all() -> HashSet<Self> {
        let mut set = HashSet::with_capacity(5);
        set.insert(Self::Enter);
        set.insert(Self::Exit);
        set.insert(Self::Inside);
        set.insert(Self::Outside);
        set.insert(Self::Cross);
        set
    }

    /// Returns the string representation matching Tile38 keywords.
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Enter => "enter",
            Self::Exit => "exit",
            Self::Inside => "inside",
            Self::Outside => "outside",
            Self::Cross => "cross",
        }
    }

    /// Parses a comma-separated or whitespace-separated list of detect names into a `HashSet<GeofenceDetect>`.
    ///
    /// # Example
    /// ```rust
    /// use sarita_spatial::geofence::GeofenceDetect;
    ///
    /// let set = GeofenceDetect::parse("enter,exit");
    /// assert!(set.contains(&GeofenceDetect::Enter));
    /// assert!(set.contains(&GeofenceDetect::Exit));
    /// ```
    #[must_use]
    pub fn parse(string: &str) -> HashSet<Self> {
        let mut result = HashSet::new();
        let normalized = string.replace(',', " ");
        for token in normalized.split_whitespace() {
            if let Ok(detect) = token.trim().to_ascii_lowercase().parse::<Self>() {
                result.insert(detect);
            }
        }
        result
    }
}

impl fmt::Display for GeofenceDetect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl FromStr for GeofenceDetect {
    type Err = SpatialError;

    fn from_str(s: &str) -> Result<Self> {
        match s.to_ascii_lowercase().as_str() {
            "enter" => Ok(Self::Enter),
            "exit" => Ok(Self::Exit),
            "inside" => Ok(Self::Inside),
            "outside" => Ok(Self::Outside),
            "cross" => Ok(Self::Cross),
            other => Err(SpatialError::GeofenceError(format!(
                "unrecognized geofence detect keyword: '{other}'"
            ))),
        }
    }
}
