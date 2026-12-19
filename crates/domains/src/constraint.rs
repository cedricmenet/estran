//! Constraints over linear expressions and their verification.

use std::collections::BTreeMap;
use std::fmt;

use num_bigint::BigInt;
use num_traits::{Signed, Zero};

use crate::{Bound, Env, LinExpr, Var};

/// The answer of [`Constraint::check`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Verdict {
    /// The constraint holds for **all** valuations of the environment.
    Proved,
    /// The constraint fails for **all** valuations of the environment.
    Refuted,
    /// Neither could be established.
    Unknown,
}

/// A comparison of a linear expression with zero, over the integers.
///
/// Use the helpers ([`Constraint::le`], [`Constraint::lt`], ...) to build a
/// constraint from two expressions.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Constraint {
    /// `expr <= 0`.
    Le(LinExpr),
    /// `expr == 0`.
    Eq(LinExpr),
    /// `expr != 0`.
    Ne(LinExpr),
}

impl Constraint {
    /// `a <= b`.
    pub fn le(a: &LinExpr, b: &LinExpr) -> Constraint {
        Constraint::Le(a - b)
    }

    /// `a >= b`.
    pub fn ge(a: &LinExpr, b: &LinExpr) -> Constraint {
        Constraint::Le(b - a)
    }

    /// `a < b`, encoded on the integers as `a - b + 1 <= 0`.
    pub fn lt(a: &LinExpr, b: &LinExpr) -> Constraint {
        Constraint::Le(a - b + LinExpr::constant(1))
    }

    /// `a > b`, encoded on the integers as `b - a + 1 <= 0`.
    pub fn gt(a: &LinExpr, b: &LinExpr) -> Constraint {
        Constraint::lt(b, a)
    }

    /// `a == b`.
    pub fn eq(a: &LinExpr, b: &LinExpr) -> Constraint {
        Constraint::Eq(a - b)
    }

    /// `a != b`.
    pub fn ne(a: &LinExpr, b: &LinExpr) -> Constraint {
        Constraint::Ne(a - b)
    }

    /// The expression compared with zero.
    pub fn expr(&self) -> &LinExpr {
        match self {
            Constraint::Le(e) | Constraint::Eq(e) | Constraint::Ne(e) => e,
        }
    }

    /// Replaces every occurrence of `var` by `replacement`.
    ///
    /// # Warning
    ///
    /// Chaining calls is sequential, not simultaneous, which is wrong when
    /// the replacements mention the replaced variables (e.g. a call
    /// `f(x1, x0)`); see [`LinExpr::substitute`]. Use
    /// [`Constraint::substitute_all`] to instantiate a contract at a call
    /// site.
    #[must_use]
    pub fn substitute(&self, var: Var, replacement: &LinExpr) -> Constraint {
        self.with_expr(self.expr().substitute(var, replacement))
    }

    /// Simultaneously replaces every variable that has an entry in
    /// `replacements` (see [`LinExpr::substitute_all`]). Variables without
    /// an entry are kept.
    #[must_use]
    pub fn substitute_all(&self, replacements: &BTreeMap<Var, LinExpr>) -> Constraint {
        self.with_expr(self.expr().substitute_all(replacements))
    }

    /// The same comparison applied to another expression.
    fn with_expr(&self, e: LinExpr) -> Constraint {
        match self {
            Constraint::Le(_) => Constraint::Le(e),
            Constraint::Eq(_) => Constraint::Eq(e),
            Constraint::Ne(_) => Constraint::Ne(e),
        }
    }

    /// The logical negation.
    ///
    /// On the integers every constraint of this language has an exact
    /// negation in the same language, so there is no inexpressible case:
    /// `e <= 0` becomes `-e + 1 <= 0` (i.e. `e >= 1`), and `e == 0` and
    /// `e != 0` are exchanged.
    ///
    /// Note that in an environment without valuation ([`Env::is_bottom`])
    /// both a constraint and its negation are [`Verdict::Proved`] by
    /// [`Constraint::check`]; in any other environment their verdicts are
    /// opposite (`Proved`/`Refuted` exchanged, `Unknown` kept).
    #[must_use]
    pub fn negate(&self) -> Constraint {
        match self {
            Constraint::Le(e) => Constraint::Le(-e + LinExpr::constant(1)),
            Constraint::Eq(e) => Constraint::Ne(e.clone()),
            Constraint::Ne(e) => Constraint::Eq(e.clone()),
        }
    }

    /// Checks the constraint against every valuation of `env`.
    ///
    /// Returns [`Verdict::Proved`] if it holds for all of them,
    /// [`Verdict::Refuted`] if it fails for all of them, and
    /// [`Verdict::Unknown`] otherwise.
    ///
    /// If `env` has no valuation at all ([`Env::is_bottom`]), both statements
    /// are vacuously true and `Proved` is returned: unreachable code violates
    /// nothing.
    ///
    /// For `<=` the answer is exact (`Unknown` means that the constraint
    /// holds for some valuations and fails for others). For `==` and `!=` it
    /// may be `Unknown` although a divisibility argument would decide, e.g.
    /// `2*x - 1 != 0`.
    pub fn check(&self, env: &Env) -> Verdict {
        if env.is_bottom() {
            return Verdict::Proved;
        }
        let range = self.expr().eval(env);
        let zero = BigInt::zero();
        let is_zero = range.as_point() == Some(&zero);
        let (holds_everywhere, fails_everywhere) = match self {
            Constraint::Le(_) => (
                *range.hi() <= Bound::Finite(zero.clone()),
                *range.lo() > Bound::Finite(zero),
            ),
            Constraint::Eq(_) => (is_zero, !range.contains(&zero)),
            Constraint::Ne(_) => (!range.contains(&zero), is_zero),
        };
        if holds_everywhere {
            Verdict::Proved
        } else if fails_everywhere {
            Verdict::Refuted
        } else {
            Verdict::Unknown
        }
    }

    /// Decides the constraint on concrete values.
    ///
    /// Returns `None` if a variable of the constraint has no value in
    /// `valuation`.
    pub fn holds(&self, valuation: &BTreeMap<Var, BigInt>) -> Option<bool> {
        let value = self.expr().eval_point(valuation)?;
        Some(match self {
            Constraint::Le(_) => !value.is_positive(),
            Constraint::Eq(_) => value.is_zero(),
            Constraint::Ne(_) => !value.is_zero(),
        })
    }
}

impl fmt::Display for Constraint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let op = match self {
            Constraint::Le(_) => "<=",
            Constraint::Eq(_) => "==",
            Constraint::Ne(_) => "!=",
        };
        write!(f, "{} {op} 0", self.expr())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Interval;

    fn x(i: u32) -> LinExpr {
        LinExpr::var(Var::new(i))
    }

    fn c(v: i64) -> LinExpr {
        LinExpr::constant(v)
    }

    fn env1(lo: i64, hi: i64) -> Env {
        Env::new().with(Var::new(0), Interval::new(lo, hi))
    }

    fn at(v: i64) -> BTreeMap<Var, BigInt> {
        BTreeMap::from([(Var::new(0), BigInt::from(v))])
    }

    #[test]
    fn helpers_build_the_expected_expressions() {
        assert_eq!(Constraint::le(&x(0), &c(5)), Constraint::Le(x(0) - c(5)));
        assert_eq!(Constraint::ge(&x(0), &c(5)), Constraint::Le(c(5) - x(0)));
        assert_eq!(Constraint::lt(&x(0), &c(5)), Constraint::Le(x(0) - c(4)));
        assert_eq!(Constraint::gt(&x(0), &c(5)), Constraint::Le(c(6) - x(0)));
        assert_eq!(Constraint::eq(&x(0), &x(1)), Constraint::Eq(x(0) - x(1)));
        assert_eq!(Constraint::ne(&x(0), &x(1)), Constraint::Ne(x(0) - x(1)));
        assert_eq!(Constraint::lt(&x(0), &c(5)).expr(), &(x(0) - c(4)));
    }

    #[test]
    fn holds_on_concrete_values() {
        let five = c(5);
        for v in 3..=7 {
            let p = at(v);
            assert_eq!(Constraint::le(&x(0), &five).holds(&p), Some(v <= 5));
            assert_eq!(Constraint::ge(&x(0), &five).holds(&p), Some(v >= 5));
            assert_eq!(Constraint::lt(&x(0), &five).holds(&p), Some(v < 5));
            assert_eq!(Constraint::gt(&x(0), &five).holds(&p), Some(v > 5));
            assert_eq!(Constraint::eq(&x(0), &five).holds(&p), Some(v == 5));
            assert_eq!(Constraint::ne(&x(0), &five).holds(&p), Some(v != 5));
        }
        assert_eq!(Constraint::le(&x(1), &five).holds(&at(0)), None);
    }

    #[test]
    fn negate() {
        let le = Constraint::le(&x(0), &c(5));
        assert_eq!(le.negate(), Constraint::gt(&x(0), &c(5)));
        assert_eq!(le.negate().negate(), le);
        let eq = Constraint::eq(&x(0), &c(5));
        assert_eq!(eq.negate(), Constraint::ne(&x(0), &c(5)));
        assert_eq!(eq.negate().negate(), eq);
        for v in 3..=7 {
            for k in [&le, &eq] {
                assert_eq!(k.negate().holds(&at(v)), k.holds(&at(v)).map(|b| !b));
            }
        }
    }

    #[test]
    fn substitute() {
        let k = Constraint::le(&x(0), &c(5)).substitute(Var::new(0), &(x(1) + c(2)));
        assert_eq!(k, Constraint::le(&x(1), &c(3)));
        let k = Constraint::ne(&x(0), &c(0)).substitute(Var::new(0), &(x(1) - x(2)));
        assert_eq!(k, Constraint::ne(&x(1), &x(2)));
        let k = Constraint::eq(&x(0), &c(0)).substitute(Var::new(7), &c(1));
        assert_eq!(k, Constraint::eq(&x(0), &c(0)));
    }

    #[test]
    fn substitute_all_handles_swapped_arguments() {
        let (v0, v1) = (Var::new(0), Var::new(1));
        // Callee contract `x0 - 2*x1 <= 0`, call `f(x1, x0)`.
        let contract = Constraint::le(&x(0), &x(1).scale(&BigInt::from(2)));
        let args = BTreeMap::from([(v0, x(1)), (v1, x(0))]);
        let at_call = contract.substitute_all(&args);
        assert_eq!(
            at_call,
            Constraint::le(&x(1), &x(0).scale(&BigInt::from(2)))
        );

        let env = Env::new()
            .with(v0, Interval::point(1))
            .with(v1, Interval::point(5));
        assert_eq!(at_call.check(&env), Verdict::Refuted);
        // The sequential version is wrong: it proves a false constraint.
        let sequential = contract.substitute(v0, &x(1)).substitute(v1, &x(0));
        assert_eq!(sequential.check(&env), Verdict::Proved);

        // Identity and empty maps; every kind of constraint.
        let identity = BTreeMap::from([(v0, x(0)), (v1, x(1))]);
        for k in [
            contract.clone(),
            Constraint::eq(&x(0), &x(1)),
            Constraint::ne(&x(0), &c(3)),
        ] {
            assert_eq!(k.substitute_all(&identity), k);
            assert_eq!(k.substitute_all(&BTreeMap::new()), k);
        }
        assert_eq!(
            Constraint::ne(&x(0), &c(3)).substitute_all(&args),
            Constraint::ne(&x(1), &c(3))
        );
        assert_eq!(
            Constraint::eq(&x(0), &c(3)).substitute_all(&args),
            Constraint::eq(&x(1), &c(3))
        );
    }

    #[test]
    fn check_le() {
        let k = Constraint::le(&x(0), &c(5));
        assert_eq!(k.check(&env1(0, 5)), Verdict::Proved);
        assert_eq!(k.check(&env1(0, 6)), Verdict::Unknown);
        assert_eq!(k.check(&env1(6, 9)), Verdict::Refuted);
        assert_eq!(k.check(&Env::new()), Verdict::Unknown);
        let half = |i| Env::new().with(Var::new(0), i);
        assert_eq!(k.check(&half(Interval::at_most(5))), Verdict::Proved);
        assert_eq!(k.check(&half(Interval::at_most(6))), Verdict::Unknown);
        assert_eq!(k.check(&half(Interval::at_least(6))), Verdict::Refuted);
        assert_eq!(k.check(&half(Interval::at_least(5))), Verdict::Unknown);
    }

    #[test]
    fn check_strict() {
        let k = Constraint::lt(&x(0), &c(5));
        assert_eq!(k.check(&env1(0, 4)), Verdict::Proved);
        assert_eq!(k.check(&env1(0, 5)), Verdict::Unknown);
        assert_eq!(k.check(&env1(5, 5)), Verdict::Refuted);
    }

    #[test]
    fn check_eq_and_ne() {
        let eq = Constraint::eq(&x(0), &c(5));
        let ne = eq.negate();
        assert_eq!(eq.check(&env1(5, 5)), Verdict::Proved);
        assert_eq!(ne.check(&env1(5, 5)), Verdict::Refuted);
        assert_eq!(eq.check(&env1(4, 6)), Verdict::Unknown);
        assert_eq!(ne.check(&env1(4, 6)), Verdict::Unknown);
        assert_eq!(eq.check(&env1(6, 9)), Verdict::Refuted);
        assert_eq!(ne.check(&env1(6, 9)), Verdict::Proved);
        assert_eq!(eq.check(&Env::new()), Verdict::Unknown);
        assert_eq!(ne.check(&Env::new()), Verdict::Unknown);
    }

    #[test]
    fn check_constant_constraints() {
        let env = Env::new();
        assert_eq!(Constraint::le(&c(1), &c(2)).check(&env), Verdict::Proved);
        assert_eq!(Constraint::le(&c(3), &c(2)).check(&env), Verdict::Refuted);
        assert_eq!(Constraint::eq(&c(2), &c(2)).check(&env), Verdict::Proved);
        assert_eq!(Constraint::ne(&c(2), &c(2)).check(&env), Verdict::Refuted);
        // Normalisation decides `x == x` without knowing anything about x.
        assert_eq!(Constraint::eq(&x(0), &x(0)).check(&env), Verdict::Proved);
        assert_eq!(Constraint::lt(&x(0), &x(0)).check(&env), Verdict::Refuted);
    }

    #[test]
    fn check_in_bottom_environment_is_proved() {
        // The empty variable need not occur in the constraint.
        let env = Env::new().with(Var::new(1), Interval::empty());
        assert_eq!(Constraint::le(&c(3), &c(2)).check(&env), Verdict::Proved);
        assert_eq!(Constraint::eq(&x(0), &c(2)).check(&env), Verdict::Proved);
        assert_eq!(Constraint::ne(&x(1), &x(1)).check(&env), Verdict::Proved);
    }

    #[test]
    fn a_constraint_and_its_negation_are_both_proved_in_bottom() {
        let env = env1(1, 0);
        assert!(env.is_bottom());
        for k in [
            Constraint::le(&x(0), &c(5)),
            Constraint::eq(&x(0), &c(5)),
            Constraint::ne(&x(0), &c(5)),
            Constraint::le(&c(1), &c(0)),
        ] {
            assert_eq!(k.check(&env), Verdict::Proved);
            assert_eq!(k.negate().check(&env), Verdict::Proved);
        }
    }

    #[test]
    fn check_eq_ne_on_points_and_infinite_bounds() {
        let (v0, v1) = (Var::new(0), Var::new(1));
        // Points making the expression exactly 0.
        let env = Env::new()
            .with(v0, Interval::point(7))
            .with(v1, Interval::point(-7));
        let sum = x(0) + x(1);
        assert_eq!(Constraint::Eq(sum.clone()).check(&env), Verdict::Proved);
        assert_eq!(Constraint::Ne(sum.clone()).check(&env), Verdict::Refuted);
        assert_eq!(Constraint::Le(sum).check(&env), Verdict::Proved);
        // Half-lines.
        let half = |i| Env::new().with(v0, i);
        let (eq, ne) = (Constraint::Eq(x(0)), Constraint::Ne(x(0)));
        assert_eq!(eq.check(&half(Interval::at_least(1))), Verdict::Refuted);
        assert_eq!(ne.check(&half(Interval::at_least(1))), Verdict::Proved);
        assert_eq!(eq.check(&half(Interval::at_least(0))), Verdict::Unknown);
        assert_eq!(ne.check(&half(Interval::at_least(0))), Verdict::Unknown);
        assert_eq!(eq.check(&half(Interval::at_most(-1))), Verdict::Refuted);
        assert_eq!(ne.check(&half(Interval::at_most(-1))), Verdict::Proved);
        assert_eq!(eq.check(&half(Interval::at_most(0))), Verdict::Unknown);
        // A negative coefficient flips the half-line.
        let k = Constraint::le(&(-x(0)), &c(-1));
        assert_eq!(k.check(&half(Interval::at_least(1))), Verdict::Proved);
        assert_eq!(k.check(&half(Interval::at_most(0))), Verdict::Refuted);
        assert_eq!(k.check(&half(Interval::at_least(0))), Verdict::Unknown);
    }

    #[test]
    fn check_beyond_machine_integers() {
        let (v0, v1) = (Var::new(0), Var::new(1));
        let huge: BigInt = BigInt::from(1) << 200u32;
        let env = Env::new()
            .with(v0, Interval::new(-&huge, huge.clone()))
            .with(v1, Interval::point(huge.clone()));
        let scaled = x(0).scale(&huge);
        let limit = LinExpr::constant(&huge * &huge);
        assert_eq!(Constraint::le(&scaled, &limit).check(&env), Verdict::Proved);
        assert_eq!(
            Constraint::lt(&scaled, &limit).check(&env),
            Verdict::Unknown
        );
        let above = LinExpr::constant(&huge * &huge + 1);
        assert_eq!(
            Constraint::ge(&scaled, &above).check(&env),
            Verdict::Refuted
        );
        assert_eq!(
            Constraint::eq(&x(1), &LinExpr::constant(huge.clone())).check(&env),
            Verdict::Proved
        );
        assert_eq!(
            Constraint::ne(&x(1), &LinExpr::constant(huge.clone())).check(&env),
            Verdict::Refuted
        );
        assert_eq!(
            Constraint::ne(&x(1), &LinExpr::constant(&huge + 1)).check(&env),
            Verdict::Proved
        );
    }

    #[test]
    fn display() {
        assert_eq!(Constraint::le(&x(0), &c(5)).to_string(), "x0 - 5 <= 0");
        assert_eq!(Constraint::eq(&x(0), &x(1)).to_string(), "x0 - x1 == 0");
        assert_eq!(Constraint::ne(&x(1), &c(0)).to_string(), "x1 != 0");
    }
}
