// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Glob wildcard pattern matcher supporting `*`, `?`, character classes `[...]`, and escaping.

pub use sarita_core::algorithms::Glob;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_glob_matching() {
        assert!(Glob::new("*").matches("anything"));
        assert!(Glob::new("fleet:*").matches("fleet:truck_1"));
        assert!(!Glob::new("fleet:*").matches("sensor:1"));
        assert!(Glob::new("truck_?").matches("truck_1"));
        assert!(!Glob::new("truck_?").matches("truck_10"));
        assert!(Glob::new("item_[0-9]").matches("item_5"));
        assert!(!Glob::new("item_[0-9]").matches("item_x"));
    }
}
