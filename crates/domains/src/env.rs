//! Environments: an interval for each variable.

use std::collections::BTreeMap;

use crate::{Interval, Var};

/// Maps each variable to the interval of values it may take.
///
/// A variable without a binding is unconstrained ([`Interval::top`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Env {
    // Invariant: no binding is `top`, so equality is semantic.
    bindings: BTreeMap<Var, Interval>,
}

impl Env {
    /// Creates the environment where every variable is unconstrained.
    pub fn new() -> Self {
        Env::default()
    }

    /// Binds `var` to `interval`, replacing any previous binding.
    pub fn set(&mut self, var: Var, interval: Interval) {
        if interval.is_top() {
            self.bindings.remove(&var);
        } else {
            self.bindings.insert(var, interval);
        }
    }

    /// Builder-style version of [`Env::set`].
    #[must_use]
    pub fn with(mut self, var: Var, interval: Interval) -> Self {
        self.set(var, interval);
        self
    }

    /// Returns the interval of `var` ([`Interval::top`] if it is not bound).
    pub fn get(&self, var: Var) -> Interval {
        self.bindings
            .get(&var)
            .cloned()
            .unwrap_or_else(Interval::top)
    }

    /// Returns `true` if some variable is bound to the empty interval, i.e.
    /// if the environment admits no valuation at all.
    pub fn is_bottom(&self) -> bool {
        self.bindings.values().any(Interval::is_empty)
    }

    /// Iterates over the explicit bindings, in increasing variable order.
    pub fn iter(&self) -> impl Iterator<Item = (Var, &Interval)> + '_ {
        self.bindings.iter().map(|(v, i)| (*v, i))
    }
}

impl FromIterator<(Var, Interval)> for Env {
    fn from_iter<T: IntoIterator<Item = (Var, Interval)>>(iter: T) -> Self {
        let mut env = Env::new();
        for (var, interval) in iter {
            env.set(var, interval);
        }
        env
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_variable_is_top() {
        let env = Env::new();
        assert_eq!(env.get(Var::new(3)), Interval::top());
        assert!(!env.is_bottom());
    }

    #[test]
    fn set_get_and_replace() {
        let x = Var::new(0);
        let mut env = Env::new();
        env.set(x, Interval::new(1, 2));
        assert_eq!(env.get(x), Interval::new(1, 2));
        env.set(x, Interval::point(5));
        assert_eq!(env.get(x), Interval::point(5));
        assert_eq!(env.iter().count(), 1);
    }

    #[test]
    fn binding_top_is_the_same_as_no_binding() {
        let x = Var::new(0);
        let env = Env::new()
            .with(x, Interval::new(1, 2))
            .with(x, Interval::top());
        assert_eq!(env, Env::new());
    }

    #[test]
    fn bottom_when_a_binding_is_empty() {
        let env: Env = [
            (Var::new(0), Interval::new(0, 1)),
            (Var::new(1), Interval::empty()),
        ]
        .into_iter()
        .collect();
        assert!(env.is_bottom());
    }
}
