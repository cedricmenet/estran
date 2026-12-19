//! Variable identifiers.

use std::fmt;

/// An opaque variable identifier.
///
/// The crate attaches no meaning to the index; callers typically number a
/// function's parameters `0, 1, 2, ...`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Var(u32);

impl Var {
    /// Creates the variable with the given index.
    pub const fn new(index: u32) -> Self {
        Var(index)
    }

    /// Returns the index of this variable.
    pub const fn index(self) -> u32 {
        self.0
    }
}

impl fmt::Display for Var {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "x{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_and_index() {
        let v = Var::new(7);
        assert_eq!(v.index(), 7);
        assert_eq!(v.to_string(), "x7");
        assert!(Var::new(1) < Var::new(2));
    }
}
