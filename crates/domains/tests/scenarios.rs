//! End-to-end scenarios with `i32` bounds.

use std::collections::BTreeMap;

use estran_domains::{BigInt, Constraint, Env, Interval, IntervalSet, LinExpr, Var, Verdict};

/// `i32::MIN` = -2^31.
fn min() -> BigInt {
    -(BigInt::from(1) << 31u32)
}

/// `i32::MAX` = 2^31 - 1.
fn max() -> BigInt {
    (BigInt::from(1) << 31u32) - 1
}

/// All `i32` values.
fn i32_range() -> Interval {
    Interval::new(min(), max())
}

#[test]
fn bounds_match_i32() {
    assert_eq!(min(), BigInt::from(i32::MIN));
    assert_eq!(max(), BigInt::from(i32::MAX));
}

/// `fn add(a: i32, b: i32) -> i32 { a + b }` requires `a + b <= MAX`.
#[test]
fn addition_overflow() {
    let (a, b) = (Var::new(0), Var::new(1));
    let no_overflow = Constraint::le(
        &(LinExpr::var(a) + LinExpr::var(b)),
        &LinExpr::constant(max()),
    );
    let env = |ia: Interval, ib: Interval| Env::new().with(a, ia).with(b, ib);

    let small = env(Interval::new(0, 10), Interval::new(0, 100));
    assert_eq!(no_overflow.check(&small), Verdict::Proved);

    let any_positive = env(Interval::new(0, max()), Interval::new(0, max()));
    assert_eq!(no_overflow.check(&any_positive), Verdict::Unknown);

    let both_max = env(Interval::point(max()), Interval::point(max()));
    assert_eq!(no_overflow.check(&both_max), Verdict::Refuted);

    // The lower bound of the same contract.
    let no_underflow = Constraint::ge(
        &(LinExpr::var(a) + LinExpr::var(b)),
        &LinExpr::constant(min()),
    );
    assert_eq!(no_underflow.check(&small), Verdict::Proved);
    let both_min = env(Interval::point(min()), Interval::point(min()));
    assert_eq!(no_underflow.check(&both_min), Verdict::Refuted);
    let full = env(i32_range(), i32_range());
    assert_eq!(no_underflow.check(&full), Verdict::Unknown);
    assert_eq!(no_overflow.check(&full), Verdict::Unknown);
}

/// `fn double(y: i32) -> i32 { 2 * y }` requires `MIN/2 <= y <= MAX/2`.
/// A caller doing `double(x + 10)` inherits `MIN/2 - 10 <= x <= MAX/2 - 10`.
#[test]
fn backward_substitution_through_a_call() {
    let (x, y) = (Var::new(0), Var::new(1));
    // MIN is even, MAX is odd: MIN/2 is exact, MAX/2 rounds down.
    let half_min: BigInt = min() / 2;
    let half_max: BigInt = (max() - 1) / 2;
    assert_eq!(&half_min * 2, min());
    assert_eq!(&half_max * 2 + 1, max());

    let lower = Constraint::ge(&LinExpr::var(y), &LinExpr::constant(half_min.clone()));
    let upper = Constraint::le(&LinExpr::var(y), &LinExpr::constant(half_max.clone()));

    let arg = LinExpr::var(x) + LinExpr::constant(10);
    let lower_x = lower.substitute(y, &arg);
    let upper_x = upper.substitute(y, &arg);

    // Syntactically: the expected constraints over x.
    let x_min: BigInt = &half_min - 10;
    let x_max: BigInt = &half_max - 10;
    assert_eq!(
        lower_x,
        Constraint::ge(&LinExpr::var(x), &LinExpr::constant(x_min.clone()))
    );
    assert_eq!(
        upper_x,
        Constraint::le(&LinExpr::var(x), &LinExpr::constant(x_max.clone()))
    );
    assert_eq!(lower_x.expr().vars().collect::<Vec<_>>(), [x]);

    // Semantically: exactly [x_min, x_max] is accepted.
    let env = |lo: &BigInt, hi: &BigInt| Env::new().with(x, Interval::new(lo.clone(), hi.clone()));
    let exact = env(&x_min, &x_max);
    assert_eq!(lower_x.check(&exact), Verdict::Proved);
    assert_eq!(upper_x.check(&exact), Verdict::Proved);

    let one_below = env(&(&x_min - 1), &x_max);
    assert_eq!(lower_x.check(&one_below), Verdict::Unknown);
    assert_eq!(upper_x.check(&one_below), Verdict::Proved);

    let one_above = env(&x_min, &(&x_max + 1));
    assert_eq!(lower_x.check(&one_above), Verdict::Proved);
    assert_eq!(upper_x.check(&one_above), Verdict::Unknown);

    let just_outside_low = env(&(&x_min - 1), &(&x_min - 1));
    assert_eq!(lower_x.check(&just_outside_low), Verdict::Refuted);
    let just_outside_high = env(&(&x_max + 1), &(&x_max + 1));
    assert_eq!(upper_x.check(&just_outside_high), Verdict::Refuted);

    // The whole i32 range is not enough.
    let full = Env::new().with(x, i32_range());
    assert_eq!(lower_x.check(&full), Verdict::Unknown);
    assert_eq!(upper_x.check(&full), Verdict::Unknown);
}

/// `fn div(a: i32, b: i32) -> i32 { a / b }` requires `b != 0`.
#[test]
fn division_by_zero() {
    let b = Var::new(1);
    let non_zero = Constraint::ne(&LinExpr::var(b), &LinExpr::constant(0));
    let env = |lo: i64, hi: i64| Env::new().with(b, Interval::new(lo, hi));

    assert_eq!(non_zero.check(&env(1, 5)), Verdict::Proved);
    assert_eq!(non_zero.check(&env(0, 0)), Verdict::Refuted);
    assert_eq!(non_zero.check(&env(-1, 1)), Verdict::Unknown);
    assert_eq!(non_zero.check(&env(-5, -1)), Verdict::Proved);
    assert_eq!(non_zero.check(&Env::new()), Verdict::Unknown);

    // The same domain as a set: (-inf, -1] U [1, +inf).
    let domain = IntervalSet::from_interval(Interval::point(0)).complement();
    assert_eq!(
        domain.intervals(),
        &[Interval::at_most(-1), Interval::at_least(1)]
    );
    assert!(IntervalSet::from_interval(Interval::new(1, 5)).is_subset_of(&domain));
    assert!(!IntervalSet::from_interval(Interval::new(-1, 1)).is_subset_of(&domain));
    assert!(IntervalSet::from_interval(Interval::point(0))
        .intersect(&domain)
        .is_empty());
}

/// `x - x` never overflows, whatever is known about `x`.
#[test]
fn normalisation_avoids_the_dependency_problem() {
    let x = LinExpr::var(Var::new(0));
    let diff = &x - &x;
    let env = Env::new().with(Var::new(0), i32_range());
    assert_eq!(diff.eval(&env), Interval::point(0));
    // Naive interval arithmetic would give [MIN - MAX, MAX - MIN].
    let naive = x.eval(&env).sub(&x.eval(&env));
    assert_eq!(naive, Interval::new(min() - max(), max() - min()));
    let in_range = Constraint::le(&diff, &LinExpr::constant(max()));
    assert_eq!(in_range.check(&Env::new()), Verdict::Proved);
}

/// Callee `f(p0, p1)` requires `p0 - 2*p1 <= 0`; the caller does
/// `f(x1, x0)`. The arguments must be substituted simultaneously.
#[test]
fn contract_instantiation_with_swapped_arguments() {
    let (v0, v1) = (Var::new(0), Var::new(1));
    let (x0, x1) = (LinExpr::var(v0), LinExpr::var(v1));
    let two = BigInt::from(2);
    let contract = Constraint::le(&x0, &x1.scale(&two));
    let args = BTreeMap::from([(v0, x1.clone()), (v1, x0.clone())]);
    let at_call = contract.substitute_all(&args);
    assert_eq!(at_call, Constraint::le(&x1, &x0.scale(&two)));

    // x1 - 2*x0 <= 0 is false at x0 = 1, x1 = 5.
    let env = Env::new()
        .with(v0, Interval::point(1))
        .with(v1, Interval::point(5));
    assert_ne!(at_call.check(&env), Verdict::Proved);
    assert_eq!(at_call.check(&env), Verdict::Refuted);
    // ... and true at x0 = 5, x1 = 1.
    let env = Env::new()
        .with(v0, Interval::point(5))
        .with(v1, Interval::point(1));
    assert_eq!(at_call.check(&env), Verdict::Proved);
}
