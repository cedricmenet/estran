//! Normalised linear expressions.

use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::fmt;
use std::ops::{Add, Neg, Sub};

use num_bigint::BigInt;
use num_traits::{One, Signed, Zero};

use crate::{Env, Interval, Var};

/// A linear expression `c0 + c1*x1 + ... + cn*xn` with integer coefficients.
///
/// Expressions are kept normalised: each variable appears at most once and
/// never with a zero coefficient. Two expressions denoting the same function
/// are therefore equal with `==`, and `x - x` is the constant `0`.
///
/// Addition, subtraction and negation are provided through the `+` and `-`
/// operators, on values and on references.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct LinExpr {
    constant: BigInt,
    // Invariant: no zero coefficient.
    terms: BTreeMap<Var, BigInt>,
}

impl LinExpr {
    /// The constant `0`.
    pub fn zero() -> Self {
        LinExpr::default()
    }

    /// The constant `value`.
    pub fn constant(value: impl Into<BigInt>) -> Self {
        LinExpr {
            constant: value.into(),
            terms: BTreeMap::new(),
        }
    }

    /// The expression `var`.
    pub fn var(var: Var) -> Self {
        LinExpr::term(1, var)
    }

    /// The expression `coeff * var`.
    pub fn term(coeff: impl Into<BigInt>, var: Var) -> Self {
        let coeff = coeff.into();
        let mut terms = BTreeMap::new();
        if !coeff.is_zero() {
            terms.insert(var, coeff);
        }
        LinExpr {
            constant: BigInt::zero(),
            terms,
        }
    }

    /// The constant term `c0`.
    pub fn constant_term(&self) -> &BigInt {
        &self.constant
    }

    /// The coefficient of `var` (zero if the variable does not occur).
    pub fn coeff(&self, var: Var) -> BigInt {
        self.terms.get(&var).cloned().unwrap_or_default()
    }

    /// Iterates over the non-zero terms `(variable, coefficient)`, in
    /// increasing variable order.
    pub fn terms(&self) -> impl Iterator<Item = (Var, &BigInt)> + '_ {
        self.terms.iter().map(|(v, c)| (*v, c))
    }

    /// Iterates over the variables that occur in the expression, in
    /// increasing order.
    pub fn vars(&self) -> impl Iterator<Item = Var> + '_ {
        self.terms.keys().copied()
    }

    /// Returns `true` if no variable occurs in the expression.
    pub fn is_constant(&self) -> bool {
        self.terms.is_empty()
    }

    /// Returns the value of the expression if it is constant.
    pub fn as_constant(&self) -> Option<&BigInt> {
        self.is_constant().then_some(&self.constant)
    }

    /// `k * self`.
    #[must_use]
    pub fn scale(&self, k: &BigInt) -> LinExpr {
        let mut result = LinExpr::zero();
        result.add_scaled(self, k);
        result
    }

    /// Replaces every occurrence of `var` by `replacement`.
    ///
    /// The replacement may itself mention `var` (e.g. `x := x + 10`): the
    /// substitution is applied once, not repeatedly.
    ///
    /// # Warning
    ///
    /// Chaining calls is **sequential**, not simultaneous: a later call also
    /// rewrites the variables introduced by an earlier one. Translating the
    /// callee expression `x0 - 2*x1` for the call `f(x1, x0)` with
    /// `substitute(x0, x1)` then `substitute(x1, x0)` yields `-x0` instead
    /// of `x1 - 2*x0`. To replace several variables at once, as when
    /// instantiating a contract at a call site, use
    /// [`LinExpr::substitute_all`].
    #[must_use]
    pub fn substitute(&self, var: Var, replacement: &LinExpr) -> LinExpr {
        let mut result = self.clone();
        if let Some(coeff) = result.terms.remove(&var) {
            result.add_scaled(replacement, &coeff);
        }
        result
    }

    /// Simultaneously replaces every variable that has an entry in
    /// `replacements` by the corresponding expression.
    ///
    /// All replacements refer to the variables of the *original* expression:
    /// they are applied in one pass and never rewritten by one another, so a
    /// swap such as `{x0 := x1, x1 := x0}` behaves as expected. Variables
    /// without an entry are kept.
    #[must_use]
    pub fn substitute_all(&self, replacements: &BTreeMap<Var, LinExpr>) -> LinExpr {
        let mut result = LinExpr::constant(self.constant.clone());
        for (var, coeff) in &self.terms {
            match replacements.get(var) {
                Some(replacement) => result.add_scaled(replacement, coeff),
                None => result.add_scaled(&LinExpr::var(*var), coeff),
            }
        }
        result
    }

    /// Evaluates the expression in interval arithmetic.
    ///
    /// The result contains the value of the expression for every valuation
    /// of `env`. It is empty iff a variable of the expression is bound to the
    /// empty interval. Since each variable occurs once in the normalised
    /// form, the result is in fact the tightest such interval.
    pub fn eval(&self, env: &Env) -> Interval {
        self.terms
            .iter()
            .fold(Interval::point(self.constant.clone()), |acc, (var, c)| {
                acc.add(&env.get(*var).scale(c))
            })
    }

    /// Evaluates the expression on concrete values.
    ///
    /// Returns `None` if a variable of the expression has no value in
    /// `valuation`.
    pub fn eval_point(&self, valuation: &BTreeMap<Var, BigInt>) -> Option<BigInt> {
        let mut value = self.constant.clone();
        for (var, c) in &self.terms {
            value += c * valuation.get(var)?;
        }
        Some(value)
    }

    /// `self += k * other`, preserving normalisation.
    fn add_scaled(&mut self, other: &LinExpr, k: &BigInt) {
        if k.is_zero() {
            return;
        }
        self.constant += &other.constant * k;
        for (var, c) in &other.terms {
            let entry = self.terms.entry(*var).or_default();
            *entry += c * k;
            if entry.is_zero() {
                self.terms.remove(var);
            }
        }
    }
}

impl From<Var> for LinExpr {
    fn from(var: Var) -> Self {
        LinExpr::var(var)
    }
}

impl From<BigInt> for LinExpr {
    fn from(value: BigInt) -> Self {
        LinExpr::constant(value)
    }
}

macro_rules! binop {
    ($trait:ident, $method:ident, $sign:expr) => {
        binop!(@impl $trait, $method, $sign, LinExpr, LinExpr);
        binop!(@impl $trait, $method, $sign, LinExpr, &LinExpr);
        binop!(@impl $trait, $method, $sign, &LinExpr, LinExpr);
        binop!(@impl $trait, $method, $sign, &LinExpr, &LinExpr);
    };
    (@impl $trait:ident, $method:ident, $sign:expr, $lhs:ty, $rhs:ty) => {
        impl $trait<$rhs> for $lhs {
            type Output = LinExpr;
            fn $method(self, rhs: $rhs) -> LinExpr {
                let mut result = self.to_owned();
                result.add_scaled(rhs.borrow(), &BigInt::from($sign));
                result
            }
        }
    };
}

binop!(Add, add, 1);
binop!(Sub, sub, -1);

impl Neg for LinExpr {
    type Output = LinExpr;
    fn neg(self) -> LinExpr {
        self.scale(&BigInt::from(-1))
    }
}

impl Neg for &LinExpr {
    type Output = LinExpr;
    fn neg(self) -> LinExpr {
        self.scale(&BigInt::from(-1))
    }
}

impl fmt::Display for LinExpr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for (var, c) in &self.terms {
            match (first, c.is_negative()) {
                (true, false) => {}
                (true, true) => f.write_str("-")?,
                (false, false) => f.write_str(" + ")?,
                (false, true) => f.write_str(" - ")?,
            }
            let abs = c.magnitude();
            if !abs.is_one() {
                write!(f, "{abs}*")?;
            }
            write!(f, "{var}")?;
            first = false;
        }
        if first {
            write!(f, "{}", self.constant)
        } else if self.constant.is_negative() {
            write!(f, " - {}", self.constant.magnitude())
        } else if self.constant.is_positive() {
            write!(f, " + {}", self.constant)
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn big(v: i64) -> BigInt {
        BigInt::from(v)
    }

    fn x(i: u32) -> LinExpr {
        LinExpr::var(Var::new(i))
    }

    fn c(v: i64) -> LinExpr {
        LinExpr::constant(v)
    }

    #[test]
    fn constructors() {
        assert_eq!(LinExpr::zero(), c(0));
        assert!(c(5).is_constant());
        assert_eq!(c(5).as_constant(), Some(&big(5)));
        assert!(!x(0).is_constant());
        assert_eq!(x(0).as_constant(), None);
        assert_eq!(x(0).coeff(Var::new(0)), big(1));
        assert_eq!(x(0).coeff(Var::new(1)), big(0));
        assert_eq!(LinExpr::term(0, Var::new(0)), c(0));
        assert_eq!(LinExpr::term(3, Var::new(2)).coeff(Var::new(2)), big(3));
        assert_eq!(LinExpr::from(Var::new(1)), x(1));
        assert_eq!(LinExpr::from(big(4)), c(4));
    }

    #[test]
    fn add_sub_neg_scale() {
        let e = x(0) + x(1).scale(&big(2)) - c(10);
        assert_eq!(e.constant_term(), &big(-10));
        assert_eq!(e.coeff(Var::new(0)), big(1));
        assert_eq!(e.coeff(Var::new(1)), big(2));
        assert_eq!((-&e).coeff(Var::new(1)), big(-2));
        assert_eq!((-&e).constant_term(), &big(10));
        assert_eq!(e.scale(&big(3)).coeff(Var::new(1)), big(6));
        assert_eq!(e.scale(&big(3)).constant_term(), &big(-30));
        assert_eq!(&e + &e, e.scale(&big(2)));
        assert_eq!(&e + &e - &e, e);
    }

    #[test]
    fn normalisation_removes_zero_coefficients() {
        assert_eq!(x(0) - x(0), c(0));
        assert!((x(0) - x(0)).is_constant());
        assert_eq!(x(0) + x(1) - x(0), x(1));
        assert_eq!(
            (x(0) + x(1) - x(0)).vars().collect::<Vec<_>>(),
            [Var::new(1)]
        );
        assert_eq!((x(0) + c(3)).scale(&big(0)), c(0));
        assert_eq!(x(0).scale(&big(2)) - x(0) - x(0), c(0));
        // Syntactically different, semantically equal.
        assert_eq!(x(1) + x(0) + c(1), c(1) + x(0) + x(1));
    }

    #[test]
    fn vars_and_terms_are_sorted() {
        let e = x(3) + x(1).scale(&big(-2)) + x(2);
        assert_eq!(
            e.vars().collect::<Vec<_>>(),
            [Var::new(1), Var::new(2), Var::new(3)]
        );
        let terms: Vec<_> = e.terms().map(|(v, c)| (v.index(), c.clone())).collect();
        assert_eq!(terms, [(1, big(-2)), (2, big(1)), (3, big(1))]);
        assert_eq!(c(1).vars().count(), 0);
    }

    #[test]
    fn substitute() {
        let (v0, v1) = (Var::new(0), Var::new(1));
        let e = x(0).scale(&big(2)) + x(1) + c(1);
        // x0 := x1 - 3  =>  2*x1 - 6 + x1 + 1
        assert_eq!(e.substitute(v0, &(x(1) - c(3))), x(1).scale(&big(3)) - c(5));
        // Absent variable: unchanged.
        assert_eq!(e.substitute(Var::new(9), &c(100)), e);
        // By a constant.
        assert_eq!(e.substitute(v1, &c(4)), x(0).scale(&big(2)) + c(5));
        // Terms may cancel.
        assert_eq!((x(0) - x(1)).substitute(v0, &x(1)), c(0));
        // Self-referential replacement is applied once.
        assert_eq!(x(0).substitute(v0, &(x(0) + c(10))), x(0) + c(10));
    }

    #[test]
    fn substitute_all_is_simultaneous() {
        let (v0, v1) = (Var::new(0), Var::new(1));
        let e = x(0) - x(1).scale(&big(2));
        let swap = BTreeMap::from([(v0, x(1)), (v1, x(0))]);
        assert_eq!(e.substitute_all(&swap), x(1) - x(0).scale(&big(2)));
        // The sequential trap documented on `substitute`.
        assert_eq!(e.substitute(v0, &x(1)).substitute(v1, &x(0)), -x(0));
        // Swapping twice is the identity.
        assert_eq!(e.substitute_all(&swap).substitute_all(&swap), e);
    }

    #[test]
    fn substitute_all_edge_cases() {
        let (v0, v1) = (Var::new(0), Var::new(1));
        let e = x(0).scale(&big(2)) + x(1) + x(2).scale(&big(-3)) + c(1);
        // Empty map and identity map change nothing.
        assert_eq!(e.substitute_all(&BTreeMap::new()), e);
        let identity = BTreeMap::from([(v0, x(0)), (v1, x(1)), (Var::new(2), x(2))]);
        assert_eq!(e.substitute_all(&identity), e);
        // Variables without an entry are kept; unused entries are ignored.
        let partial = BTreeMap::from([(v1, x(0) + c(4)), (Var::new(9), c(100))]);
        assert_eq!(
            e.substitute_all(&partial),
            x(0).scale(&big(3)) + x(2).scale(&big(-3)) + c(5)
        );
        // Terms may cancel; a single entry agrees with `substitute`.
        let cancel = BTreeMap::from([(v0, x(1)), (v1, x(1).scale(&big(-2)))]);
        assert_eq!(e.substitute_all(&cancel), x(2).scale(&big(-3)) + c(1));
        let single = BTreeMap::from([(v0, x(0) + x(1))]);
        assert_eq!(e.substitute_all(&single), e.substitute(v0, &(x(0) + x(1))));
        assert_eq!(c(7).substitute_all(&cancel), c(7));
    }

    #[test]
    fn eval() {
        let env = Env::new()
            .with(Var::new(0), Interval::new(0, 10))
            .with(Var::new(1), Interval::new(-1, 1));
        assert_eq!(c(7).eval(&env), Interval::point(7));
        assert_eq!(x(0).eval(&env), Interval::new(0, 10));
        assert_eq!((x(0) + x(1)).eval(&env), Interval::new(-1, 11));
        assert_eq!(
            (x(0) - x(1).scale(&big(3)) + c(1)).eval(&env),
            Interval::new(-2, 14)
        );
        // Unbound variable is top.
        assert_eq!(x(5).eval(&env), Interval::top());
        assert_eq!((x(0) + x(5)).eval(&env), Interval::top());
    }

    #[test]
    fn eval_of_x_minus_x_is_zero_even_when_unbounded() {
        let env = Env::new();
        assert_eq!((x(0) - x(0)).eval(&env), Interval::point(0));
        assert_eq!((x(0) + x(1) - x(0) - x(1)).eval(&env), Interval::point(0));
    }

    #[test]
    fn eval_with_half_lines_and_empty() {
        let env = Env::new()
            .with(Var::new(0), Interval::at_least(0))
            .with(Var::new(1), Interval::empty());
        assert_eq!((x(0) + c(1)).eval(&env), Interval::at_least(1));
        assert_eq!((-x(0)).eval(&env), Interval::at_most(0));
        assert_eq!((x(0) + x(1)).eval(&env), Interval::empty());
        // The empty variable does not occur in the normalised expression.
        assert_eq!((x(0) + x(1) - x(1)).eval(&env), Interval::at_least(0));
    }

    #[test]
    fn eval_point() {
        let e = x(0).scale(&big(2)) - x(1) + c(1);
        let mut valuation = BTreeMap::new();
        valuation.insert(Var::new(0), big(5));
        assert_eq!(e.eval_point(&valuation), None);
        valuation.insert(Var::new(1), big(-4));
        assert_eq!(e.eval_point(&valuation), Some(big(15)));
        assert_eq!(c(3).eval_point(&BTreeMap::new()), Some(big(3)));
    }

    #[test]
    fn display() {
        assert_eq!(
            (x(0) + x(1).scale(&big(2)) - c(10)).to_string(),
            "x0 + 2*x1 - 10"
        );
        assert_eq!(c(0).to_string(), "0");
        assert_eq!(c(-10).to_string(), "-10");
        assert_eq!(x(0).to_string(), "x0");
        assert_eq!((-x(0)).to_string(), "-x0");
        assert_eq!((x(1) - x(0)).to_string(), "-x0 + x1");
        assert_eq!((x(0) - x(1)).to_string(), "x0 - x1");
        assert_eq!(
            (x(0).scale(&big(-3)) - x(1).scale(&big(4)) + c(5)).to_string(),
            "-3*x0 - 4*x1 + 5"
        );
    }
}
