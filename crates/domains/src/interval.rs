//! Bounds and integer intervals.

use std::fmt;

use num_bigint::BigInt;
use num_traits::{Signed, Zero};

/// An interval bound: a mathematical integer or an infinity.
///
/// The derived order is the natural one: `NegInf < Finite(_) < PosInf`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Bound {
    /// Minus infinity.
    NegInf,
    /// A finite integer.
    Finite(BigInt),
    /// Plus infinity.
    PosInf,
}

impl Bound {
    /// Creates a finite bound.
    pub fn finite(value: impl Into<BigInt>) -> Self {
        Bound::Finite(value.into())
    }

    /// Returns the integer if the bound is finite.
    pub fn as_finite(&self) -> Option<&BigInt> {
        match self {
            Bound::Finite(v) => Some(v),
            _ => None,
        }
    }

    /// Returns `true` if the bound is finite.
    pub fn is_finite(&self) -> bool {
        matches!(self, Bound::Finite(_))
    }

    fn negated(&self) -> Bound {
        match self {
            Bound::NegInf => Bound::PosInf,
            Bound::Finite(v) => Bound::Finite(-v),
            Bound::PosInf => Bound::NegInf,
        }
    }

    /// Sum of two bounds of the same side (never `-inf + +inf`): an infinite
    /// operand wins.
    fn plus(&self, other: &Bound) -> Bound {
        match (self, other) {
            (Bound::Finite(a), Bound::Finite(b)) => Bound::Finite(a + b),
            (Bound::Finite(_), inf) | (inf, _) => inf.clone(),
        }
    }

    /// Product by a strictly positive factor.
    fn times_positive(&self, k: &BigInt) -> Bound {
        match self {
            Bound::Finite(v) => Bound::Finite(v * k),
            inf => inf.clone(),
        }
    }
}

impl From<BigInt> for Bound {
    fn from(value: BigInt) -> Self {
        Bound::Finite(value)
    }
}

impl fmt::Display for Bound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Bound::NegInf => f.write_str("-inf"),
            Bound::Finite(v) => write!(f, "{v}"),
            Bound::PosInf => f.write_str("+inf"),
        }
    }
}

/// A set of integers of the form `{ x | lo <= x <= hi }`, possibly unbounded
/// on either side, or the empty set.
///
/// Values are kept canonical (there is a single representation of the empty
/// interval), so `==` is set equality.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Interval {
    // Invariant: either `lo <= hi` with `lo != PosInf` and `hi != NegInf`,
    // or the canonical empty interval `(PosInf, NegInf)`.
    lo: Bound,
    hi: Bound,
}

impl Interval {
    /// The interval `[lo, hi]`; empty if `lo > hi`.
    pub fn new(lo: impl Into<BigInt>, hi: impl Into<BigInt>) -> Self {
        Interval::from_bounds(Bound::Finite(lo.into()), Bound::Finite(hi.into()))
    }

    /// The interval between two bounds.
    ///
    /// The result is empty if `lo > hi`, if `lo` is `+inf` or if `hi` is
    /// `-inf` (infinities are never members).
    pub fn from_bounds(lo: Bound, hi: Bound) -> Self {
        if lo > hi || lo == Bound::PosInf || hi == Bound::NegInf {
            Interval::empty()
        } else {
            Interval { lo, hi }
        }
    }

    /// The singleton `{value}`.
    pub fn point(value: impl Into<BigInt>) -> Self {
        let value = value.into();
        Interval {
            lo: Bound::Finite(value.clone()),
            hi: Bound::Finite(value),
        }
    }

    /// The set of all integers.
    pub fn top() -> Self {
        Interval {
            lo: Bound::NegInf,
            hi: Bound::PosInf,
        }
    }

    /// The empty set.
    pub fn empty() -> Self {
        Interval {
            lo: Bound::PosInf,
            hi: Bound::NegInf,
        }
    }

    /// The half-line `[lo, +inf)`.
    pub fn at_least(lo: impl Into<BigInt>) -> Self {
        Interval {
            lo: Bound::Finite(lo.into()),
            hi: Bound::PosInf,
        }
    }

    /// The half-line `(-inf, hi]`.
    pub fn at_most(hi: impl Into<BigInt>) -> Self {
        Interval {
            lo: Bound::NegInf,
            hi: Bound::Finite(hi.into()),
        }
    }

    /// Lower bound. For the empty interval this is `+inf`.
    pub fn lo(&self) -> &Bound {
        &self.lo
    }

    /// Upper bound. For the empty interval this is `-inf`.
    pub fn hi(&self) -> &Bound {
        &self.hi
    }

    /// Returns `true` if the interval contains no integer.
    pub fn is_empty(&self) -> bool {
        self.lo == Bound::PosInf
    }

    /// Returns `true` if the interval contains every integer.
    pub fn is_top(&self) -> bool {
        self.lo == Bound::NegInf && self.hi == Bound::PosInf
    }

    /// Returns the value if the interval is a singleton.
    pub fn as_point(&self) -> Option<&BigInt> {
        match (&self.lo, &self.hi) {
            (Bound::Finite(a), Bound::Finite(b)) if a == b => Some(a),
            _ => None,
        }
    }

    /// Returns `true` if `value` belongs to the interval.
    pub fn contains(&self, value: &BigInt) -> bool {
        let above = match &self.lo {
            Bound::NegInf => true,
            Bound::Finite(lo) => lo <= value,
            Bound::PosInf => false,
        };
        let below = match &self.hi {
            Bound::NegInf => false,
            Bound::Finite(hi) => value <= hi,
            Bound::PosInf => true,
        };
        above && below
    }

    /// Returns `true` if every element of `self` belongs to `other`.
    pub fn is_subset_of(&self, other: &Interval) -> bool {
        self.is_empty() || (!other.is_empty() && other.lo <= self.lo && self.hi <= other.hi)
    }

    /// Set intersection (exact).
    #[must_use]
    pub fn intersect(&self, other: &Interval) -> Interval {
        Interval::from_bounds(
            (&self.lo).max(&other.lo).clone(),
            (&self.hi).min(&other.hi).clone(),
        )
    }

    /// Convex hull: the smallest interval containing both operands.
    #[must_use]
    pub fn hull(&self, other: &Interval) -> Interval {
        if self.is_empty() {
            return other.clone();
        }
        if other.is_empty() {
            return self.clone();
        }
        Interval {
            lo: (&self.lo).min(&other.lo).clone(),
            hi: (&self.hi).max(&other.hi).clone(),
        }
    }

    /// `{ a + b | a in self, b in other }` (exact). Empty if either operand
    /// is empty.
    #[must_use]
    pub fn add(&self, other: &Interval) -> Interval {
        if self.is_empty() || other.is_empty() {
            return Interval::empty();
        }
        Interval {
            lo: self.lo.plus(&other.lo),
            hi: self.hi.plus(&other.hi),
        }
    }

    /// `{ -a | a in self }` (exact).
    #[must_use]
    pub fn neg(&self) -> Interval {
        // Also maps the canonical empty interval to itself.
        Interval {
            lo: self.hi.negated(),
            hi: self.lo.negated(),
        }
    }

    /// `{ a - b | a in self, b in other }` (exact). Empty if either operand
    /// is empty.
    #[must_use]
    pub fn sub(&self, other: &Interval) -> Interval {
        self.add(&other.neg())
    }

    /// The smallest interval containing `{ k * a | a in self }`.
    ///
    /// Both bounds are attained (when finite), but for `|k| > 1` the set of
    /// products has holes that an interval cannot express. Scaling the empty
    /// interval gives the empty interval; scaling a non-empty interval by
    /// zero gives the point `0`, even if the interval is unbounded.
    #[must_use]
    pub fn scale(&self, k: &BigInt) -> Interval {
        if self.is_empty() {
            Interval::empty()
        } else if k.is_zero() {
            Interval::point(0)
        } else if k.is_positive() {
            Interval {
                lo: self.lo.times_positive(k),
                hi: self.hi.times_positive(k),
            }
        } else {
            self.scale(&-k).neg()
        }
    }
}

impl fmt::Display for Interval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_empty() {
            return f.write_str("empty");
        }
        match &self.lo {
            Bound::Finite(lo) => write!(f, "[{lo}, ")?,
            _ => f.write_str("(-inf, ")?,
        }
        match &self.hi {
            Bound::Finite(hi) => write!(f, "{hi}]"),
            _ => f.write_str("+inf)"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn big(v: i64) -> BigInt {
        BigInt::from(v)
    }

    #[test]
    fn bound_order_and_accessors() {
        assert!(Bound::NegInf < Bound::finite(-1000));
        assert!(Bound::finite(-1) < Bound::finite(1));
        assert!(Bound::finite(1000) < Bound::PosInf);
        assert_eq!(Bound::finite(3).as_finite(), Some(&big(3)));
        assert_eq!(Bound::PosInf.as_finite(), None);
        assert!(Bound::from(big(1)).is_finite());
        assert!(!Bound::NegInf.is_finite());
        assert_eq!(Bound::NegInf.to_string(), "-inf");
        assert_eq!(Bound::finite(-4).to_string(), "-4");
        assert_eq!(Bound::PosInf.to_string(), "+inf");
    }

    #[test]
    fn empty_has_a_single_representation() {
        let e = Interval::empty();
        assert!(e.is_empty());
        assert_eq!(Interval::new(3, 2), e);
        assert_eq!(Interval::from_bounds(Bound::PosInf, Bound::PosInf), e);
        assert_eq!(Interval::from_bounds(Bound::NegInf, Bound::NegInf), e);
        assert_eq!(Interval::from_bounds(Bound::PosInf, Bound::NegInf), e);
        assert_eq!(Interval::from_bounds(Bound::finite(0), Bound::NegInf), e);
        assert!(!Interval::new(2, 2).is_empty());
        assert!(!Interval::top().is_empty());
    }

    #[test]
    fn constructors() {
        assert_eq!(Interval::point(4), Interval::new(4, 4));
        assert_eq!(Interval::point(4).as_point(), Some(&big(4)));
        assert_eq!(Interval::new(4, 5).as_point(), None);
        assert_eq!(Interval::empty().as_point(), None);
        assert!(Interval::top().is_top());
        assert!(!Interval::at_least(0).is_top());
        assert_eq!(
            Interval::from_bounds(Bound::NegInf, Bound::PosInf),
            Interval::top()
        );
        assert_eq!(Interval::at_least(1).lo(), &Bound::finite(1));
        assert_eq!(Interval::at_least(1).hi(), &Bound::PosInf);
        assert_eq!(Interval::at_most(1).lo(), &Bound::NegInf);
    }

    #[test]
    fn contains() {
        let i = Interval::new(-2, 3);
        assert!(i.contains(&big(-2)));
        assert!(i.contains(&big(3)));
        assert!(!i.contains(&big(-3)));
        assert!(!i.contains(&big(4)));
        assert!(Interval::top().contains(&big(i64::MIN)));
        assert!(Interval::at_least(5).contains(&big(i64::MAX)));
        assert!(!Interval::at_least(5).contains(&big(4)));
        assert!(Interval::at_most(5).contains(&big(i64::MIN)));
        assert!(!Interval::at_most(5).contains(&big(6)));
        assert!(!Interval::empty().contains(&big(0)));
    }

    #[test]
    fn subset() {
        let e = Interval::empty();
        assert!(e.is_subset_of(&e));
        assert!(e.is_subset_of(&Interval::point(0)));
        assert!(!Interval::point(0).is_subset_of(&e));
        assert!(Interval::new(1, 2).is_subset_of(&Interval::new(0, 2)));
        assert!(!Interval::new(0, 3).is_subset_of(&Interval::new(0, 2)));
        assert!(Interval::new(0, 3).is_subset_of(&Interval::top()));
        assert!(!Interval::top().is_subset_of(&Interval::at_least(0)));
        assert!(Interval::at_least(1).is_subset_of(&Interval::at_least(0)));
        assert!(!Interval::at_least(0).is_subset_of(&Interval::new(0, 1_000_000)));
    }

    #[test]
    fn intersect() {
        assert_eq!(
            Interval::new(0, 5).intersect(&Interval::new(3, 9)),
            Interval::new(3, 5)
        );
        assert_eq!(
            Interval::new(0, 2).intersect(&Interval::new(3, 9)),
            Interval::empty()
        );
        assert_eq!(
            Interval::at_least(0).intersect(&Interval::at_most(0)),
            Interval::point(0)
        );
        assert_eq!(
            Interval::top().intersect(&Interval::new(1, 2)),
            Interval::new(1, 2)
        );
        assert_eq!(
            Interval::empty().intersect(&Interval::top()),
            Interval::empty()
        );
        assert_eq!(
            Interval::top().intersect(&Interval::empty()),
            Interval::empty()
        );
    }

    #[test]
    fn hull() {
        assert_eq!(
            Interval::new(0, 1).hull(&Interval::new(5, 6)),
            Interval::new(0, 6)
        );
        assert_eq!(
            Interval::empty().hull(&Interval::new(5, 6)),
            Interval::new(5, 6)
        );
        assert_eq!(
            Interval::new(5, 6).hull(&Interval::empty()),
            Interval::new(5, 6)
        );
        assert_eq!(
            Interval::empty().hull(&Interval::empty()),
            Interval::empty()
        );
        assert_eq!(
            Interval::at_most(0).hull(&Interval::at_least(9)),
            Interval::top()
        );
    }

    #[test]
    fn add_and_sub() {
        assert_eq!(
            Interval::new(1, 2).add(&Interval::new(10, 20)),
            Interval::new(11, 22)
        );
        assert_eq!(
            Interval::new(1, 2).sub(&Interval::new(10, 20)),
            Interval::new(-19, -8)
        );
        assert_eq!(
            Interval::at_least(1).add(&Interval::new(1, 2)),
            Interval::at_least(2)
        );
        assert_eq!(
            Interval::at_least(1).add(&Interval::at_most(1)),
            Interval::top()
        );
        assert_eq!(
            Interval::at_least(1).sub(&Interval::at_most(1)),
            Interval::at_least(0)
        );
        assert_eq!(
            Interval::at_least(1).sub(&Interval::at_least(1)),
            Interval::top()
        );
        assert_eq!(Interval::top().add(&Interval::top()), Interval::top());
    }

    #[test]
    fn arithmetic_on_empty_is_empty() {
        let e = Interval::empty();
        let t = Interval::top();
        assert_eq!(e.add(&t), e);
        assert_eq!(t.add(&e), e);
        assert_eq!(e.sub(&t), e);
        assert_eq!(t.sub(&e), e);
        assert_eq!(e.neg(), e);
        assert_eq!(e.scale(&big(0)), e);
        assert_eq!(e.scale(&big(3)), e);
        assert_eq!(e.scale(&big(-3)), e);
    }

    #[test]
    fn neg() {
        assert_eq!(Interval::new(-1, 5).neg(), Interval::new(-5, 1));
        assert_eq!(Interval::at_least(2).neg(), Interval::at_most(-2));
        assert_eq!(Interval::at_most(2).neg(), Interval::at_least(-2));
        assert_eq!(Interval::top().neg(), Interval::top());
    }

    #[test]
    fn scale() {
        let i = Interval::new(-1, 5);
        assert_eq!(i.scale(&big(3)), Interval::new(-3, 15));
        assert_eq!(i.scale(&big(-3)), Interval::new(-15, 3));
        assert_eq!(i.scale(&big(1)), i);
        assert_eq!(i.scale(&big(-1)), i.neg());
        assert_eq!(Interval::at_least(2).scale(&big(2)), Interval::at_least(4));
        assert_eq!(Interval::at_least(2).scale(&big(-2)), Interval::at_most(-4));
        assert_eq!(Interval::at_most(2).scale(&big(-2)), Interval::at_least(-4));
        assert_eq!(Interval::top().scale(&big(-7)), Interval::top());
    }

    #[test]
    fn scale_by_zero_is_the_point_zero() {
        let zero = big(0);
        assert_eq!(Interval::new(-1, 5).scale(&zero), Interval::point(0));
        assert_eq!(Interval::top().scale(&zero), Interval::point(0));
        assert_eq!(Interval::at_least(3).scale(&zero), Interval::point(0));
        assert_eq!(Interval::at_most(3).scale(&zero), Interval::point(0));
    }

    #[test]
    fn works_beyond_machine_integers() {
        let max = BigInt::from(u128::MAX);
        let i = Interval::new(0, max.clone());
        assert_eq!(i.add(&i), Interval::new(0, &max * 2));
        assert_eq!(i.scale(&max), Interval::new(0, &max * &max));
    }

    #[test]
    fn display() {
        assert_eq!(Interval::new(-1, 5).to_string(), "[-1, 5]");
        assert_eq!(Interval::at_least(0).to_string(), "[0, +inf)");
        assert_eq!(Interval::at_most(0).to_string(), "(-inf, 0]");
        assert_eq!(Interval::top().to_string(), "(-inf, +inf)");
        assert_eq!(Interval::empty().to_string(), "empty");
    }
}
