//! Property tests: soundness of evaluation and checking, exactness of
//! interval and interval-set operations against brute-force models.

use std::collections::{BTreeMap, BTreeSet};

use estran_domains::{
    BigInt, Bound, Constraint, Env, Interval, IntervalSet, LinExpr, Var, Verdict,
};
use proptest::prelude::*;

const NUM_VARS: u32 = 4;

fn big(v: i64) -> BigInt {
    BigInt::from(v)
}

/// A random linear expression over `x0..x3`; repeated variables and zero
/// coefficients are generated on purpose to exercise normalisation.
fn lin_expr() -> impl Strategy<Value = LinExpr> {
    (
        -100i64..=100,
        prop::collection::vec((0..NUM_VARS, -6i64..=6), 0..6),
    )
        .prop_map(|(c0, terms)| {
            terms
                .into_iter()
                .fold(LinExpr::constant(c0), |acc, (v, c)| {
                    acc + LinExpr::term(c, Var::new(v))
                })
        })
}

fn constraint() -> impl Strategy<Value = Constraint> {
    (lin_expr(), 0..3u8).prop_map(|(e, kind)| match kind {
        0 => Constraint::Le(e),
        1 => Constraint::Eq(e),
        _ => Constraint::Ne(e),
    })
}

/// A non-empty interval, finite or not, together with one of its elements.
fn interval_with_member() -> impl Strategy<Value = (Interval, BigInt)> {
    (0..8u8, -40i64..=40, 0i64..=25, 0i64..=1000).prop_map(|(kind, lo, len, t)| match kind {
        0 => (Interval::at_least(lo), big(lo + t)),
        1 => (Interval::at_most(lo), big(lo - t)),
        2 => (Interval::top(), big(lo * t)),
        // Small intervals are the interesting ones: over-represent them.
        3 | 4 => {
            let len = len % 3;
            (Interval::new(lo, lo + len), big(lo + t % (len + 1)))
        }
        _ => (Interval::new(lo, lo + len), big(lo + t % (len + 1))),
    })
}

/// A finite non-empty interval with small bounds.
fn small_interval() -> impl Strategy<Value = Interval> {
    (-12i64..=12, 0i64..=8).prop_map(|(lo, len)| Interval::new(lo, lo + len))
}

/// An environment binding every variable, with a valuation inside it.
/// Never bottom: properties about empty environments use
/// `small_env_maybe_empty` instead.
fn env_with_valuation() -> impl Strategy<Value = (Env, BTreeMap<Var, BigInt>)> {
    prop::collection::vec(interval_with_member(), NUM_VARS as usize).prop_map(|items| {
        let mut env = Env::new();
        let mut valuation = BTreeMap::new();
        for (i, (interval, member)) in items.into_iter().enumerate() {
            let var = Var::new(i as u32);
            env.set(var, interval);
            valuation.insert(var, member);
        }
        (env, valuation)
    })
}

/// Every valuation of a small finite environment.
fn all_valuations(intervals: &[Interval]) -> Vec<BTreeMap<Var, BigInt>> {
    let mut result = vec![BTreeMap::new()];
    for (i, interval) in intervals.iter().enumerate() {
        let (lo, hi) = finite_bounds(interval);
        let mut next = Vec::new();
        for partial in &result {
            for v in lo..=hi {
                let mut valuation = partial.clone();
                valuation.insert(Var::new(i as u32), big(v));
                next.push(valuation);
            }
        }
        result = next;
    }
    result
}

fn finite_bounds(interval: &Interval) -> (i64, i64) {
    let get = |b: &Bound| i64::try_from(b.as_finite().expect("finite bound")).unwrap();
    (get(interval.lo()), get(interval.hi()))
}

fn members(interval: &Interval) -> BTreeSet<i64> {
    if interval.is_empty() {
        return BTreeSet::new();
    }
    let (lo, hi) = finite_bounds(interval);
    (lo..=hi).collect()
}

fn hull_of(values: &BTreeSet<i64>) -> Interval {
    match (values.first(), values.last()) {
        (Some(lo), Some(hi)) => Interval::new(*lo, *hi),
        _ => Interval::empty(),
    }
}

// ---------------------------------------------------------------------------
// Linear expressions
// ---------------------------------------------------------------------------

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    /// Soundness of `eval`: concrete values lie in the abstract result.
    #[test]
    fn eval_contains_every_concrete_value(
        e in lin_expr(),
        (env, valuation) in env_with_valuation(),
    ) {
        let concrete = e.eval_point(&valuation).unwrap();
        let abstract_ = e.eval(&env);
        prop_assert!(
            abstract_.contains(&concrete),
            "{e} = {concrete} not in {abstract_}"
        );
    }

    /// `eval` is the exact hull on small finite environments.
    #[test]
    fn eval_is_the_tightest_interval(
        e in lin_expr(),
        intervals in prop::collection::vec(
            (-5i64..=5, 0i64..=2).prop_map(|(lo, len)| Interval::new(lo, lo + len)),
            NUM_VARS as usize,
        ),
    ) {
        let env: Env = intervals
            .iter()
            .enumerate()
            .map(|(i, interval)| (Var::new(i as u32), interval.clone()))
            .collect();
        let values: Vec<BigInt> = all_valuations(&intervals)
            .iter()
            .map(|v| e.eval_point(v).unwrap())
            .collect();
        let expected = Interval::new(
            values.iter().min().unwrap().clone(),
            values.iter().max().unwrap().clone(),
        );
        prop_assert_eq!(e.eval(&env), expected);
    }

    /// `e - e` is the constant 0 and evaluates to the point 0 in any
    /// environment, including the unconstrained one.
    #[test]
    fn x_minus_x_is_the_point_zero(e in lin_expr(), (env, _) in env_with_valuation()) {
        let diff = &e - &e;
        prop_assert!(diff.is_constant());
        prop_assert_eq!(diff.eval(&env), Interval::point(0));
        prop_assert_eq!(diff.eval(&Env::new()), Interval::point(0));
    }

    /// The operations agree with their meaning on concrete values, and
    /// normalised equality is semantic.
    #[test]
    fn operations_are_homomorphic(
        a in lin_expr(),
        b in lin_expr(),
        k in -7i64..=7,
        (_, valuation) in env_with_valuation(),
    ) {
        let at = |e: &LinExpr| e.eval_point(&valuation).unwrap();
        prop_assert_eq!(at(&(&a + &b)), at(&a) + at(&b));
        prop_assert_eq!(at(&(&a - &b)), at(&a) - at(&b));
        prop_assert_eq!(at(&-&a), -at(&a));
        prop_assert_eq!(at(&a.scale(&big(k))), at(&a) * k);
        prop_assert_eq!(&a + &b, &b + &a);
        prop_assert_eq!(&(&a + &b) - &b, a.clone());
        prop_assert!(a.terms().all(|(_, c)| c != &big(0)));
    }

    /// `e[x := r]` at `s` equals `e` at `s[x -> r(s)]`.
    #[test]
    fn substitution_lemma(
        e in lin_expr(),
        r in lin_expr(),
        var in 0..NUM_VARS,
        (_, valuation) in env_with_valuation(),
    ) {
        let var = Var::new(var);
        let substituted = e.substitute(var, &r).eval_point(&valuation).unwrap();
        let mut updated = valuation.clone();
        updated.insert(var, r.eval_point(&valuation).unwrap());
        prop_assert_eq!(substituted, e.eval_point(&updated).unwrap());
    }
}

// ---------------------------------------------------------------------------
// Constraints
// ---------------------------------------------------------------------------

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    /// `Proved` implies the constraint holds, `Refuted` implies it fails, on
    /// a valuation sampled in a (possibly unbounded) environment.
    #[test]
    fn verdicts_are_sound_on_sampled_valuations(
        c in constraint(),
        (env, valuation) in env_with_valuation(),
    ) {
        let holds = c.holds(&valuation).unwrap();
        match c.check(&env) {
            Verdict::Proved => prop_assert!(holds, "{c} proved but fails at {valuation:?}"),
            Verdict::Refuted => prop_assert!(!holds, "{c} refuted but holds at {valuation:?}"),
            Verdict::Unknown => {}
        }
    }

    /// Same, exhaustively over all valuations of a small environment. Also
    /// checks that `<=` is decided exactly.
    #[test]
    fn verdicts_are_sound_exhaustively(
        c in constraint(),
        intervals in prop::collection::vec(
            (-4i64..=4, 0i64..=2).prop_map(|(lo, len)| Interval::new(lo, lo + len)),
            NUM_VARS as usize,
        ),
    ) {
        let env: Env = intervals
            .iter()
            .enumerate()
            .map(|(i, interval)| (Var::new(i as u32), interval.clone()))
            .collect();
        let results: Vec<bool> = all_valuations(&intervals)
            .iter()
            .map(|v| c.holds(v).unwrap())
            .collect();
        let all = results.iter().all(|b| *b);
        let none = results.iter().all(|b| !*b);
        match c.check(&env) {
            Verdict::Proved => prop_assert!(all),
            Verdict::Refuted => prop_assert!(none),
            Verdict::Unknown => {
                if matches!(c, Constraint::Le(_)) {
                    prop_assert!(!all && !none);
                }
            }
        }
    }

    /// `negate` is the exact logical negation, and verdicts swap (the
    /// environment is not bottom here; see `bottom_environment_*`).
    #[test]
    fn negation_is_exact(c in constraint(), (env, valuation) in env_with_valuation()) {
        let n = c.negate();
        prop_assert_eq!(n.holds(&valuation).unwrap(), !c.holds(&valuation).unwrap());
        prop_assert_eq!(n.negate(), c.clone());
        let expected = match c.check(&env) {
            Verdict::Proved => Verdict::Refuted,
            Verdict::Refuted => Verdict::Proved,
            Verdict::Unknown => Verdict::Unknown,
        };
        prop_assert_eq!(n.check(&env), expected);
    }

    /// The comparison helpers mean what they say.
    #[test]
    fn helpers_agree_with_integer_comparisons(
        a in lin_expr(),
        b in lin_expr(),
        (_, valuation) in env_with_valuation(),
    ) {
        let (va, vb) = (a.eval_point(&valuation).unwrap(), b.eval_point(&valuation).unwrap());
        let holds = |c: Constraint| c.holds(&valuation).unwrap();
        prop_assert_eq!(holds(Constraint::le(&a, &b)), va <= vb);
        prop_assert_eq!(holds(Constraint::ge(&a, &b)), va >= vb);
        prop_assert_eq!(holds(Constraint::lt(&a, &b)), va < vb);
        prop_assert_eq!(holds(Constraint::gt(&a, &b)), va > vb);
        prop_assert_eq!(holds(Constraint::eq(&a, &b)), va == vb);
        prop_assert_eq!(holds(Constraint::ne(&a, &b)), va != vb);
    }

    /// Substitution in a constraint follows the substitution lemma.
    #[test]
    fn constraint_substitution_lemma(
        c in constraint(),
        r in lin_expr(),
        var in 0..NUM_VARS,
        (_, valuation) in env_with_valuation(),
    ) {
        let var = Var::new(var);
        let mut updated = valuation.clone();
        updated.insert(var, r.eval_point(&valuation).unwrap());
        prop_assert_eq!(
            c.substitute(var, &r).holds(&valuation).unwrap(),
            c.holds(&updated).unwrap()
        );
    }
}

// ---------------------------------------------------------------------------
// Intervals
// ---------------------------------------------------------------------------

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    /// Arithmetic is sound on possibly unbounded intervals.
    #[test]
    fn interval_arithmetic_is_sound(
        (a, x) in interval_with_member(),
        (b, y) in interval_with_member(),
        k in -6i64..=6,
    ) {
        prop_assert!(a.add(&b).contains(&(&x + &y)));
        prop_assert!(a.sub(&b).contains(&(&x - &y)));
        prop_assert!(a.neg().contains(&-&x));
        prop_assert!(a.scale(&big(k)).contains(&(&x * k)));
        prop_assert!(a.hull(&b).contains(&x) && a.hull(&b).contains(&y));
        prop_assert_eq!(
            a.intersect(&b).contains(&x),
            b.contains(&x)
        );
        if a.is_subset_of(&b) {
            prop_assert!(b.contains(&x));
        }
    }

    /// Arithmetic and lattice operations are exact on small finite
    /// intervals (against a brute-force set model).
    #[test]
    fn interval_operations_are_exact(
        a in prop_oneof![4 => small_interval(), 1 => Just(Interval::empty())],
        b in prop_oneof![4 => small_interval(), 1 => Just(Interval::empty())],
        k in -4i64..=4,
    ) {
        let (ma, mb) = (members(&a), members(&b));
        let pairs = |f: fn(i64, i64) -> i64| -> BTreeSet<i64> {
            ma.iter().flat_map(|x| mb.iter().map(move |y| f(*x, *y))).collect()
        };
        prop_assert_eq!(members(&a.add(&b)), pairs(|x, y| x + y));
        prop_assert_eq!(members(&a.sub(&b)), pairs(|x, y| x - y));
        prop_assert_eq!(members(&a.neg()), ma.iter().map(|x| -x).collect::<BTreeSet<_>>());
        let scaled: BTreeSet<i64> = ma.iter().map(|x| k * x).collect();
        prop_assert_eq!(a.scale(&big(k)), hull_of(&scaled));
        prop_assert_eq!(
            members(&a.intersect(&b)),
            ma.intersection(&mb).copied().collect::<BTreeSet<_>>()
        );
        let union: BTreeSet<i64> = ma.union(&mb).copied().collect();
        prop_assert_eq!(a.hull(&b), hull_of(&union));
        prop_assert_eq!(a.is_subset_of(&b), ma.is_subset(&mb));
        prop_assert_eq!(a.is_empty(), ma.is_empty());
        for v in -30..=30 {
            prop_assert_eq!(a.contains(&big(v)), ma.contains(&v));
        }
    }
}

// ---------------------------------------------------------------------------
// Interval sets
// ---------------------------------------------------------------------------

/// Window on which sets are compared with the model. Finite bounds are
/// generated within `[-12, 12]`, so every piece boundary (and its neighbours)
/// is inside the window and unbounded pieces behave uniformly outside it.
const WINDOW: std::ops::RangeInclusive<i64> = -20..=20;

fn set_piece() -> impl Strategy<Value = Interval> {
    (0..10u8, -12i64..=12, 0i64..=5).prop_map(|(kind, lo, len)| match kind {
        0 => Interval::at_least(lo),
        1 => Interval::at_most(lo),
        2 => Interval::empty(),
        _ => Interval::new(lo, (lo + len).min(12)),
    })
}

fn interval_set() -> impl Strategy<Value = IntervalSet> {
    prop_oneof![
        20 => prop::collection::vec(set_piece(), 0..6).prop_map(IntervalSet::from_intervals),
        1 => Just(IntervalSet::top()),
    ]
}

/// Brute-force model: the elements of the set inside the window.
fn model(set: &IntervalSet) -> BTreeSet<i64> {
    WINDOW.filter(|v| set.contains(&big(*v))).collect()
}

/// Checks the representation invariant: non-empty, sorted, disjoint and
/// non-adjacent pieces.
fn assert_normalised(set: &IntervalSet) -> Result<(), TestCaseError> {
    let pieces = set.intervals();
    for p in pieces {
        prop_assert!(!p.is_empty(), "empty piece in {set}");
    }
    for pair in pieces.windows(2) {
        let (hi, lo) = (pair[0].hi().as_finite(), pair[1].lo().as_finite());
        match (hi, lo) {
            (Some(hi), Some(lo)) => prop_assert!(hi + 1 < *lo, "not normalised: {set}"),
            _ => prop_assert!(false, "infinite inner bound: {set}"),
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn set_construction_matches_the_model(pieces in prop::collection::vec(set_piece(), 0..6)) {
        let set = IntervalSet::from_intervals(pieces.clone());
        assert_normalised(&set)?;
        for v in WINDOW {
            let expected = pieces.iter().any(|p| p.contains(&big(v)));
            prop_assert_eq!(set.contains(&big(v)), expected);
        }
        // Order of the pieces is irrelevant.
        let mut reversed = pieces;
        reversed.reverse();
        prop_assert_eq!(IntervalSet::from_intervals(reversed), set);
    }

    #[test]
    fn set_operations_match_the_model(a in interval_set(), b in interval_set()) {
        let (ma, mb) = (model(&a), model(&b));
        let window: BTreeSet<i64> = WINDOW.collect();

        let union = a.union(&b);
        assert_normalised(&union)?;
        prop_assert_eq!(model(&union), ma.union(&mb).copied().collect::<BTreeSet<_>>());

        let inter = a.intersect(&b);
        assert_normalised(&inter)?;
        prop_assert_eq!(model(&inter), ma.intersection(&mb).copied().collect::<BTreeSet<_>>());

        let compl = a.complement();
        assert_normalised(&compl)?;
        prop_assert_eq!(model(&compl), window.difference(&ma).copied().collect::<BTreeSet<_>>());

        // Sets are determined by their window model (see `WINDOW`).
        prop_assert_eq!(a.is_subset_of(&b), ma.is_subset(&mb));
        prop_assert_eq!(a == b, ma == mb);
        prop_assert_eq!(a.is_empty(), ma.is_empty());
        prop_assert_eq!(a.is_top(), ma == window);
    }

    #[test]
    fn set_algebra_laws(a in interval_set(), b in interval_set()) {
        prop_assert_eq!(a.complement().complement(), a.clone());
        prop_assert_eq!(a.union(&b), b.union(&a));
        prop_assert_eq!(a.intersect(&b), b.intersect(&a));
        prop_assert_eq!(a.union(&a), a.clone());
        prop_assert_eq!(a.intersect(&a), a.clone());
        prop_assert!(a.intersect(&a.complement()).is_empty());
        prop_assert!(a.union(&a.complement()).is_top());
        // De Morgan.
        prop_assert_eq!(
            a.union(&b).complement(),
            a.complement().intersect(&b.complement())
        );
        // Inclusion, two ways.
        prop_assert_eq!(a.is_subset_of(&b), a.intersect(&b.complement()).is_empty());
        prop_assert!(a.intersect(&b).is_subset_of(&a));
        prop_assert!(a.is_subset_of(&a.union(&b)));
    }

    #[test]
    fn set_hull_is_the_smallest_enclosing_interval(a in interval_set()) {
        let hull = a.hull();
        prop_assert_eq!(hull.is_empty(), a.is_empty());
        prop_assert!(a.is_subset_of(&IntervalSet::from_interval(hull.clone())));
        // Tight: each finite bound of the hull belongs to the set.
        for bound in [hull.lo(), hull.hi()] {
            if let Some(v) = bound.as_finite() {
                prop_assert!(a.contains(v));
            }
        }
        let folded = a
            .intervals()
            .iter()
            .fold(Interval::empty(), |acc, p| acc.hull(p));
        prop_assert_eq!(hull, folded);
    }
}

// ---------------------------------------------------------------------------
// Simultaneous substitution
// ---------------------------------------------------------------------------

fn replacements() -> impl Strategy<Value = BTreeMap<Var, LinExpr>> {
    prop::collection::btree_map((0..NUM_VARS).prop_map(Var::new), lin_expr(), 0..=4)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    /// `e[x_i := r_i]` at `s` equals `e` at `s[x_i -> r_i(s)]`, all `r_i`
    /// being evaluated in the original `s`.
    #[test]
    fn substitute_all_agrees_with_pointwise_evaluation(
        e in lin_expr(),
        c in constraint(),
        map in replacements(),
        (_, valuation) in env_with_valuation(),
    ) {
        let mut updated = valuation.clone();
        for (var, r) in &map {
            updated.insert(*var, r.eval_point(&valuation).unwrap());
        }
        prop_assert_eq!(
            e.substitute_all(&map).eval_point(&valuation).unwrap(),
            e.eval_point(&updated).unwrap()
        );
        prop_assert_eq!(
            c.substitute_all(&map).holds(&valuation).unwrap(),
            c.holds(&updated).unwrap()
        );
        let substituted = c.substitute_all(&map);
        prop_assert_eq!(substituted.expr(), &c.expr().substitute_all(&map));
    }

    /// Identity and empty maps are neutral; a single entry is `substitute`;
    /// a permutation applied with its inverse is the identity.
    #[test]
    fn substitute_all_special_maps(e in lin_expr(), r in lin_expr(), var in 0..NUM_VARS, shift in 1..NUM_VARS) {
        let identity: BTreeMap<Var, LinExpr> =
            (0..NUM_VARS).map(|i| (Var::new(i), LinExpr::var(Var::new(i)))).collect();
        prop_assert_eq!(e.substitute_all(&identity), e.clone());
        prop_assert_eq!(e.substitute_all(&BTreeMap::new()), e.clone());
        let single = BTreeMap::from([(Var::new(var), r.clone())]);
        prop_assert_eq!(e.substitute_all(&single), e.substitute(Var::new(var), &r));
        let rotate = |by: u32| -> BTreeMap<Var, LinExpr> {
            (0..NUM_VARS)
                .map(|i| (Var::new(i), LinExpr::var(Var::new((i + by) % NUM_VARS))))
                .collect()
        };
        prop_assert_eq!(
            e.substitute_all(&rotate(shift)).substitute_all(&rotate(NUM_VARS - shift)),
            e
        );
    }
}

// ---------------------------------------------------------------------------
// Empty environments
// ---------------------------------------------------------------------------

/// Small finite intervals, one per variable; each may be empty.
fn small_env_maybe_empty() -> impl Strategy<Value = Vec<Interval>> {
    prop::collection::vec(
        prop_oneof![
            3 => (-4i64..=4, 0i64..=2).prop_map(|(lo, len)| Interval::new(lo, lo + len)),
            1 => Just(Interval::empty()),
        ],
        NUM_VARS as usize,
    )
}

fn env_of(intervals: &[Interval]) -> Env {
    intervals
        .iter()
        .enumerate()
        .map(|(i, interval)| (Var::new(i as u32), interval.clone()))
        .collect()
}

/// Like `all_valuations`, but an empty interval yields no valuation.
fn all_valuations_maybe_empty(intervals: &[Interval]) -> Vec<BTreeMap<Var, BigInt>> {
    if intervals.iter().any(Interval::is_empty) {
        Vec::new()
    } else {
        all_valuations(intervals)
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    /// Expected behaviour in an environment without valuation: `check`
    /// answers `Proved` (vacuous truth) for the constraint AND its negation.
    /// Otherwise the verdicts are sound and opposite.
    #[test]
    fn bottom_environment_is_vacuously_proved(
        c in constraint(),
        intervals in small_env_maybe_empty(),
    ) {
        let env = env_of(&intervals);
        let valuations = all_valuations_maybe_empty(&intervals);
        prop_assert_eq!(env.is_bottom(), valuations.is_empty());
        let (verdict, negated) = (c.check(&env), c.negate().check(&env));
        if env.is_bottom() {
            prop_assert_eq!(verdict, Verdict::Proved);
            prop_assert_eq!(negated, Verdict::Proved);
        } else {
            let all = valuations.iter().all(|v| c.holds(v).unwrap());
            let none = valuations.iter().all(|v| !c.holds(v).unwrap());
            match verdict {
                Verdict::Proved => {
                    prop_assert!(all);
                    prop_assert_eq!(negated, Verdict::Refuted);
                }
                Verdict::Refuted => {
                    prop_assert!(none);
                    prop_assert_eq!(negated, Verdict::Proved);
                }
                Verdict::Unknown => prop_assert_eq!(negated, Verdict::Unknown),
            }
        }
    }

    /// `eval` is empty exactly when a variable *of the expression* is
    /// empty, and still contains every concrete value (there are none when
    /// the environment is bottom).
    #[test]
    fn eval_with_empty_bindings(e in lin_expr(), intervals in small_env_maybe_empty()) {
        let env = env_of(&intervals);
        let range = e.eval(&env);
        let uses_empty = e.vars().any(|v| env.get(v).is_empty());
        prop_assert_eq!(range.is_empty(), uses_empty);
        for valuation in all_valuations_maybe_empty(&intervals) {
            prop_assert!(range.contains(&e.eval_point(&valuation).unwrap()));
        }
    }
}

// ---------------------------------------------------------------------------
// Decisive verdicts for `==` and `!=`
// ---------------------------------------------------------------------------

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    /// With every variable of the expression reduced to a point, everything
    /// is decided: reaches `Eq -> Proved` and `Ne -> Refuted`.
    #[test]
    fn point_environments_decide_everything(
        e in lin_expr(),
        points in prop::collection::vec(-50i64..=50, NUM_VARS as usize),
        delta in -3i64..=3,
        (wide, _) in interval_with_member(),
    ) {
        let mut env = Env::new();
        let mut valuation = BTreeMap::new();
        for (i, p) in points.iter().enumerate() {
            env.set(Var::new(i as u32), Interval::point(*p));
            valuation.insert(Var::new(i as u32), big(*p));
        }
        // A variable that does not occur may be anything.
        env.set(Var::new(NUM_VARS), wide);
        let value = e.eval_point(&valuation).unwrap();
        // `shifted` is exactly `delta` on the environment.
        let shifted = &e - LinExpr::constant(value) + LinExpr::constant(delta);
        prop_assert_eq!(shifted.eval(&env), Interval::point(delta));
        let verdict = |holds: bool| if holds { Verdict::Proved } else { Verdict::Refuted };
        prop_assert_eq!(Constraint::Eq(shifted.clone()).check(&env), verdict(delta == 0));
        prop_assert_eq!(Constraint::Ne(shifted.clone()).check(&env), verdict(delta != 0));
        prop_assert_eq!(Constraint::Le(shifted).check(&env), verdict(delta <= 0));
    }

    /// `x == x + d` and `x != x + d` are decided by normalisation alone,
    /// whatever the environment (unless it is bottom).
    #[test]
    fn normalisation_decides_equalities(
        e in lin_expr(),
        delta in -2i64..=2,
        (env, _) in env_with_valuation(),
    ) {
        let other = &e + LinExpr::constant(delta);
        let verdict = |holds: bool| if holds { Verdict::Proved } else { Verdict::Refuted };
        prop_assert_eq!(Constraint::eq(&e, &other).check(&env), verdict(delta == 0));
        prop_assert_eq!(Constraint::ne(&e, &other).check(&env), verdict(delta != 0));
    }
}

// ---------------------------------------------------------------------------
// Infinite bounds and very large integers
// ---------------------------------------------------------------------------

/// A member of a non-empty `interval` as close as possible to its upper
/// (`upper == true`) or lower end; `far` away along an infinite direction.
fn extreme(interval: &Interval, upper: bool, far: &BigInt) -> BigInt {
    let (wanted, other) = if upper {
        (interval.hi(), interval.lo())
    } else {
        (interval.lo(), interval.hi())
    };
    let far = if upper { far.clone() } else { -far };
    match (wanted.as_finite(), other.as_finite()) {
        (Some(v), _) => v.clone(),
        (None, Some(anchor)) => anchor + far,
        (None, None) => far,
    }
}

/// A valuation of `env` that maximises (`upper`) or minimises `e`, going
/// `far` along unbounded directions. Variables outside `e` get any member.
fn corner(e: &LinExpr, env: &Env, upper: bool, far: &BigInt) -> BTreeMap<Var, BigInt> {
    let mut valuation: BTreeMap<Var, BigInt> = env
        .iter()
        .map(|(var, interval)| (var, extreme(interval, true, far)))
        .collect();
    for (var, coeff) in e.terms() {
        let positive = *coeff > big(0);
        valuation.insert(var, extreme(&env.get(var), upper == positive, far));
    }
    valuation
}

/// Checks that `e.eval(env)` is exact: finite bounds are attained, and the
/// expression grows without limit where a bound is infinite. `far` must
/// dominate every finite quantity involved, `threshold` is what going `far`
/// must at least reach. Also checks that `<=` verdicts are exact.
fn assert_eval_exact(
    e: &LinExpr,
    env: &Env,
    far: &BigInt,
    threshold: &BigInt,
) -> Result<(), TestCaseError> {
    let range = e.eval(env);
    let (low, high) = (corner(e, env, false, far), corner(e, env, true, far));
    for (var, value) in low.iter().chain(&high) {
        prop_assert!(env.get(*var).contains(value));
    }
    let (min, max) = (e.eval_point(&low).unwrap(), e.eval_point(&high).unwrap());
    prop_assert!(range.contains(&min) && range.contains(&max));
    match range.lo().as_finite() {
        Some(lo) => prop_assert_eq!(lo, &min),
        None => prop_assert!(min < -threshold, "{e}: lower bound should be finite"),
    }
    match range.hi().as_finite() {
        Some(hi) => prop_assert_eq!(hi, &max),
        None => prop_assert!(max > *threshold, "{e}: upper bound should be finite"),
    }
    // `<=` is decided exactly: Unknown has a witness on each side.
    let le = Constraint::Le(e.clone());
    let expected = if max <= big(0) {
        Verdict::Proved
    } else if min > big(0) {
        Verdict::Refuted
    } else {
        Verdict::Unknown
    };
    prop_assert_eq!(le.check(env), expected);
    prop_assert_eq!(le.holds(&high).unwrap(), max <= big(0));
    prop_assert_eq!(le.holds(&low).unwrap(), min <= big(0));
    Ok(())
}

/// Integers of very different magnitudes, up to about 2^260.
fn huge_int() -> impl Strategy<Value = BigInt> {
    (
        any::<i64>(),
        prop::sample::select(vec![0u32, 3, 64, 70, 130, 200]),
    )
        .prop_map(|(v, shift)| BigInt::from(v) << shift)
}

/// A non-empty interval with huge bounds (sometimes a point, sometimes
/// unbounded) and one of its members.
fn huge_interval_with_member() -> impl Strategy<Value = (Interval, BigInt)> {
    (huge_int(), huge_int(), 0u32..=1000, 0..8u8).prop_map(|(lo, len, t, kind)| {
        let len: BigInt = if len < big(0) { -len } else { len };
        let offset: BigInt = &len * t / 1000;
        match kind {
            0 => (Interval::at_least(lo.clone()), lo + offset),
            1 => (Interval::at_most(lo.clone()), lo - offset),
            2 => (Interval::point(lo.clone()), lo),
            _ => (Interval::new(lo.clone(), &lo + &len), lo + offset),
        }
    })
}

fn huge_lin_expr() -> impl Strategy<Value = LinExpr> {
    (
        huge_int(),
        prop::collection::vec((0..NUM_VARS, huge_int()), 0..5),
    )
        .prop_map(|(c0, terms)| {
            terms
                .into_iter()
                .fold(LinExpr::constant(c0), |acc, (v, c)| {
                    acc + LinExpr::term(c, Var::new(v))
                })
        })
}

/// Any interval, the empty one included.
fn interval_maybe_empty() -> impl Strategy<Value = Interval> {
    prop_oneof![
        1 => Just(Interval::empty()),
        6 => interval_with_member().prop_map(|(interval, _)| interval),
    ]
}

/// Integers of every magnitude, from 0 up to about 2^260.
///
/// The right shifts spread the size of each part evenly between 0 and 63
/// bits, which fills the range between the small values of
/// `interval_with_member` and those of `huge_int` (almost always above
/// 2^50). The low part keeps huge values from all being multiples of a
/// power of two. Values where machine arithmetic would break are pinned.
fn mixed_int() -> impl Strategy<Value = BigInt> {
    let two = |exp: u32| BigInt::from(1) << exp;
    let pinned = vec![
        big(0),
        big(1),
        big(-1),
        big(i64::MAX),
        big(i64::MIN),
        two(63),
        -two(64),
        two(64),
        two(64) + 1,
        two(127),
        -two(127),
        two(128),
    ];
    prop_oneof![
        1 => prop::sample::select(pinned),
        7 => (
            any::<i64>(),
            0u32..=63,
            prop::sample::select(vec![0u32, 0, 0, 64, 130, 200]),
            any::<i64>(),
            0u32..=63,
        )
            .prop_map(|(v, right, left, low, low_right)| {
                let high = BigInt::from(v >> right) << left;
                if left == 0 { high } else { high + (low >> low_right) }
            }),
    ]
}

/// A non-empty interval whose bounds are drawn independently from
/// `mixed_int`, so one bound can be small and the other huge, together with
/// one of its elements. Sometimes a half-line, sometimes a point.
fn mixed_interval_with_member() -> impl Strategy<Value = (Interval, BigInt)> {
    (mixed_int(), mixed_int(), 0u32..=1000, 0..8u8).prop_map(|(a, b, t, kind)| {
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        let offset: BigInt = (&hi - &lo) * t / 1000;
        match kind {
            0 => (Interval::at_least(lo.clone()), lo + offset),
            1 => (Interval::at_most(hi.clone()), hi - offset),
            2 => (Interval::point(lo.clone()), lo),
            _ => (Interval::new(lo.clone(), hi), lo + offset),
        }
    })
}

/// Any interval, with bounds of every magnitude, together with one of its
/// elements; `None` exactly when the interval is empty. The point `0` and
/// the full line are pinned because random draws rarely produce them.
fn any_interval_with_member() -> impl Strategy<Value = (Interval, Option<BigInt>)> {
    prop_oneof![
        3 => Just((Interval::empty(), None)),
        1 => Just((Interval::point(0), Some(big(0)))),
        1 => Just((Interval::top(), Some(big(0)))),
        5 => interval_with_member().prop_map(|(interval, x)| (interval, Some(x))),
        5 => huge_interval_with_member().prop_map(|(interval, x)| (interval, Some(x))),
        9 => mixed_interval_with_member().prop_map(|(interval, x)| (interval, Some(x))),
    ]
}

/// A scaling factor of any sign: zero, small, huge, or of any magnitude in
/// between, up to about 2^260 in absolute value.
fn scale_factor() -> impl Strategy<Value = BigInt> {
    prop_oneof![
        1 => Just(big(0)),
        2 => (-6i64..=6).prop_map(big),
        2 => huge_int(),
        4 => mixed_int(),
    ]
}

/// Reference for one bound scaled by a non-zero factor: a finite bound is
/// multiplied, an infinite one keeps its sign for a positive factor and
/// flips it for a negative one.
fn scaled_bound(bound: &Bound, k: &BigInt) -> Bound {
    let positive = *k > big(0);
    match bound {
        Bound::Finite(v) => Bound::Finite(v * k),
        Bound::NegInf if positive => Bound::NegInf,
        Bound::NegInf => Bound::PosInf,
        Bound::PosInf if positive => Bound::PosInf,
        Bound::PosInf => Bound::NegInf,
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    /// Exactness of `eval` and of `<=` with half-lines and top.
    #[test]
    fn eval_is_exact_with_infinite_bounds(
        e in lin_expr(),
        (env, _) in env_with_valuation(),
    ) {
        // Finite contributions stay far below 10^5 in absolute value, while
        // one step of 10^9 along an unbounded direction dominates them.
        assert_eval_exact(&e, &env, &big(1_000_000_000), &big(100_000))?;
    }

    /// Bounds of addition, subtraction and negation are infinite exactly
    /// when they should, and exact when finite. Empty operands are generated
    /// too: any sum or difference involving one is empty.
    #[test]
    fn interval_arithmetic_with_infinite_bounds(
        a in interval_maybe_empty(),
        b in interval_maybe_empty(),
    ) {
        let sum = a.add(&b);
        let diff = a.sub(&b);
        if a.is_empty() || b.is_empty() {
            prop_assert_eq!(&sum, &Interval::empty());
            prop_assert_eq!(&diff, &Interval::empty());
        }
        // The empty interval is `(+inf, -inf)`, so these also hold for it.
        prop_assert_eq!(sum.lo().is_finite(), a.lo().is_finite() && b.lo().is_finite());
        prop_assert_eq!(sum.hi().is_finite(), a.hi().is_finite() && b.hi().is_finite());
        if let (Some(x), Some(y), Some(z)) =
            (a.lo().as_finite(), b.lo().as_finite(), sum.lo().as_finite())
        {
            prop_assert_eq!(z, &(x + y));
        }
        if let (Some(x), Some(y), Some(z)) =
            (a.hi().as_finite(), b.hi().as_finite(), sum.hi().as_finite())
        {
            prop_assert_eq!(z, &(x + y));
        }
        prop_assert_eq!(diff.lo().is_finite(), a.lo().is_finite() && b.hi().is_finite());
        prop_assert_eq!(diff.hi().is_finite(), a.hi().is_finite() && b.lo().is_finite());
        prop_assert_eq!(a.neg().neg(), a.clone());
        prop_assert_eq!(a.neg(), a.scale(&big(-1)));
    }

    /// Soundness and exactness far beyond 64-bit (and 128-bit) integers.
    #[test]
    fn huge_integers(
        e in huge_lin_expr(),
        kind in 0..3u8,
        items in prop::collection::vec(huge_interval_with_member(), NUM_VARS as usize),
    ) {
        let mut env = Env::new();
        let mut valuation = BTreeMap::new();
        for (i, (interval, member)) in items.into_iter().enumerate() {
            prop_assert!(interval.contains(&member));
            env.set(Var::new(i as u32), interval);
            valuation.insert(Var::new(i as u32), member);
        }
        let value = e.eval_point(&valuation).unwrap();
        prop_assert!(e.eval(&env).contains(&value));

        let c = match kind {
            0 => Constraint::Le(e.clone()),
            1 => Constraint::Eq(e.clone()),
            _ => Constraint::Ne(e.clone()),
        };
        let holds = c.holds(&valuation).unwrap();
        match c.check(&env) {
            Verdict::Proved => prop_assert!(holds),
            Verdict::Refuted => prop_assert!(!holds),
            Verdict::Unknown => {}
        }
        prop_assert_eq!(c.negate().holds(&valuation).unwrap(), !holds);

        // Everything generated is below 2^400 in absolute value.
        let far: BigInt = BigInt::from(1) << 1000u32;
        let threshold: BigInt = BigInt::from(1) << 900u32;
        assert_eval_exact(&e, &env, &far, &threshold)?;

        // Pinning every variable to its sampled value decides `==`.
        let pinned: Env = valuation
            .iter()
            .map(|(var, v)| (*var, Interval::point(v.clone())))
            .collect();
        let exact = &e - LinExpr::constant(value);
        prop_assert_eq!(Constraint::Eq(exact.clone()).check(&pinned), Verdict::Proved);
        prop_assert_eq!(Constraint::Ne(exact).check(&pinned), Verdict::Refuted);
    }
}

proptest! {
    // Cheap per case, and the rarest combinations (a small bound with a huge
    // one under a negative factor, exact powers of two) need the volume.
    #![proptest_config(ProptestConfig::with_cases(5000))]

    /// `scale` against its specification, on every shape of interval (empty,
    /// bounded, half-line, top) and with factors that are zero, small or far
    /// beyond 64 bits, of either sign.
    #[test]
    fn scale_matches_its_specification(
        (a, member) in any_interval_with_member(),
        k in scale_factor(),
    ) {
        let scaled = a.scale(&k);
        let Some(x) = member else {
            // No element to multiply: the result is empty whatever the
            // factor, zero included.
            prop_assert!(a.is_empty());
            prop_assert_eq!(scaled, Interval::empty());
            return Ok(());
        };
        // Soundness: the product of a member is a member.
        prop_assert!(scaled.contains(&(&x * &k)));
        if k == big(0) {
            // Every product is 0, even on an unbounded interval: both bounds
            // are exactly 0, not merely finite.
            prop_assert_eq!(scaled.lo(), &Bound::finite(0));
            prop_assert_eq!(scaled.hi(), &Bound::finite(0));
        } else {
            // Exactness: a negative factor swaps the bounds, and each bound
            // is the product of its source, computed here without `scale`.
            let (lo_src, hi_src) = if k > big(0) { (a.lo(), a.hi()) } else { (a.hi(), a.lo()) };
            prop_assert_eq!(scaled.lo(), &scaled_bound(lo_src, &k));
            prop_assert_eq!(scaled.hi(), &scaled_bound(hi_src, &k));
        }
    }
}
