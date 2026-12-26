// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! 1D vertical altitude/elevation interval in meters.

use serde::{Deserialize, Serialize};

/// Vertical altitude interval `[min, max]` in meters above the WGS84 ellipsoid.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AltitudeInterval {
    /// Floor altitude in meters.
    pub min: f64,
    /// Ceiling altitude in meters.
    pub max: f64,
}

impl AltitudeInterval {
    /// Constructs a vertical interval, automatically ensuring `min <= max`.
    #[inline]
    #[must_use]
    pub fn new(min: f64, max: f64) -> Self {
        if min <= max {
            Self { min, max }
        } else {
            Self { min: max, max: min }
        }
    }

    /// Constructs a degenerate zero-span interval at a fixed elevation.
    #[inline]
    #[must_use]
    pub const fn from_altitude(alt: f64) -> Self {
        Self { min: alt, max: alt }
    }

    /// Vertical span or height in meters (`max - min`).
    #[inline]
    #[must_use]
    pub fn span(&self) -> f64 {
        self.max - self.min
    }

    /// Midpoint altitude in meters.
    #[inline]
    #[must_use]
    pub fn midpoint(&self) -> f64 {
        (self.min + self.max) * 0.5
    }

    /// Evaluates whether an altitude in meters falls within this interval.
    #[inline]
    #[must_use]
    pub fn contains(&self, alt: f64) -> bool {
        alt >= self.min && alt <= self.max
    }

    /// Evaluates whether another interval is completely enclosed within this interval.
    #[inline]
    #[must_use]
    pub fn contains_interval(&self, other: &Self) -> bool {
        other.min >= self.min && other.max <= self.max
    }

    /// Evaluates whether this interval overlaps another altitude interval.
    #[inline]
    #[must_use]
    pub fn intersects(&self, other: &Self) -> bool {
        !(other.max < self.min || other.min > self.max)
    }

    /// Computes the intersection interval between two altitude intervals, if disjoint returns `None`.
    #[inline]
    #[must_use]
    pub fn intersection(&self, other: &Self) -> Option<Self> {
        if !self.intersects(other) {
            return None;
        }
        Some(Self::new(self.min.max(other.min), self.max.min(other.max)))
    }

    /// Expands this interval to enclose an altitude in meters.
    #[inline]
    #[must_use]
    pub fn union_altitude(&self, alt: f64) -> Self {
        Self::new(self.min.min(alt), self.max.max(alt))
    }

    /// Expands this interval to enclose another interval.
    #[inline]
    #[must_use]
    pub fn union_interval(&self, other: &Self) -> Self {
        Self::new(self.min.min(other.min), self.max.max(other.max))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_altitude_interval_operations() {
        let i1 = AltitudeInterval::new(100.0, 200.0);
        let i2 = AltitudeInterval::new(150.0, 250.0);
        let i3 = AltitudeInterval::new(300.0, 400.0);

        assert!(i1.contains(150.0));
        assert!(!i1.contains(250.0));

        assert!(i1.intersects(&i2));
        assert!(!i1.intersects(&i3));

        let inter = i1.intersection(&i2).unwrap();
        assert_eq!(inter.min, 150.0);
        assert_eq!(inter.max, 200.0);
    }
}
