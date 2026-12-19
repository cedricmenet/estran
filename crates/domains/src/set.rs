//! Finite unions of intervals.

use std::fmt;

use num_bigint::BigInt;

use crate::{Bound, Interval};

/// A set of integers represented as a finite union of intervals.
///
/// The pieces are kept non-empty, sorted, pairwise disjoint and non-adjacent
/// (`[0, 3]` and `[4, 7]` are merged into `[0, 7]`), so the representation is
/// canonical and `==` is set equality. All operations are exact.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct IntervalSet {
    pieces: Vec<Interval>,
}

impl IntervalSet {
    /// The empty set.
    pub fn empty() -> Self {
        IntervalSet::default()
    }

    /// The set of all integers.
    pub fn top() -> Self {
        IntervalSet::from_interval(Interval::top())
    }

    /// The set with the same elements as `interval`.
    pub fn from_interval(interval: Interval) -> Self {
        if interval.is_empty() {
            IntervalSet::empty()
        } else {
            IntervalSet {
                pieces: vec![interval],
            }
        }
    }

    /// The union of arbitrary intervals (overlapping, adjacent, empty and
    /// unsorted intervals are all accepted).
    pub fn from_intervals(intervals: impl IntoIterator<Item = Interval>) -> Self {
        IntervalSet::normalise(intervals.into_iter().collect())
    }

    /// The pieces of the set: non-empty, sorted, disjoint and non-adjacent.
    pub fn intervals(&self) -> &[Interval] {
        &self.pieces
    }

    /// Returns `true` if the set contains no integer.
    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }

    /// Returns `true` if the set contains every integer.
    pub fn is_top(&self) -> bool {
        self.pieces.len() == 1 && self.pieces[0].is_top()
    }

    /// Returns `true` if `value` belongs to the set.
    pub fn contains(&self, value: &BigInt) -> bool {
        self.pieces.iter().any(|p| p.contains(value))
    }

    /// Returns `true` if every element of `self` belongs to `other`.
    pub fn is_subset_of(&self, other: &IntervalSet) -> bool {
        // The pieces of `other` are non-adjacent, so an interval is included
        // in their union only if it is included in one of them.
        self.pieces
            .iter()
            .all(|p| other.pieces.iter().any(|q| p.is_subset_of(q)))
    }

    /// Set union.
    #[must_use]
    pub fn union(&self, other: &IntervalSet) -> IntervalSet {
        let mut pieces = self.pieces.clone();
        pieces.extend(other.pieces.iter().cloned());
        IntervalSet::normalise(pieces)
    }

    /// Set intersection.
    #[must_use]
    pub fn intersect(&self, other: &IntervalSet) -> IntervalSet {
        let mut pieces = Vec::new();
        for p in &self.pieces {
            for q in &other.pieces {
                pieces.push(p.intersect(q));
            }
        }
        IntervalSet::normalise(pieces)
    }

    /// Set complement with respect to all integers.
    #[must_use]
    pub fn complement(&self) -> IntervalSet {
        let mut pieces = Vec::new();
        // Lower bound of the next gap.
        let mut cursor = Bound::NegInf;
        for p in &self.pieces {
            if let Bound::Finite(lo) = p.lo() {
                pieces.push(Interval::from_bounds(cursor, Bound::Finite(lo - 1)));
            }
            match p.hi() {
                Bound::Finite(hi) => cursor = Bound::Finite(hi + 1),
                // Nothing lies above an unbounded piece.
                _ => return IntervalSet { pieces },
            }
        }
        pieces.push(Interval::from_bounds(cursor, Bound::PosInf));
        IntervalSet { pieces }
    }

    /// The smallest interval containing the set.
    pub fn hull(&self) -> Interval {
        match (self.pieces.first(), self.pieces.last()) {
            (Some(first), Some(last)) => {
                Interval::from_bounds(first.lo().clone(), last.hi().clone())
            }
            _ => Interval::empty(),
        }
    }

    /// Drops empty intervals, sorts, and merges overlapping or adjacent ones.
    fn normalise(mut pieces: Vec<Interval>) -> IntervalSet {
        pieces.retain(|p| !p.is_empty());
        pieces.sort_by(|a, b| a.lo().cmp(b.lo()));
        let mut merged: Vec<Interval> = Vec::with_capacity(pieces.len());
        for p in pieces {
            match merged.last_mut() {
                Some(last) if touches(last.hi(), p.lo()) => *last = last.hull(&p),
                _ => merged.push(p),
            }
        }
        IntervalSet { pieces: merged }
    }
}

/// For non-empty intervals `a` and `b` with `a.lo <= b.lo`: does `b` overlap
/// `a` or start right after it?
fn touches(a_hi: &Bound, b_lo: &Bound) -> bool {
    match (a_hi, b_lo) {
        (Bound::Finite(hi), Bound::Finite(lo)) => *lo <= hi + 1,
        _ => true,
    }
}

impl From<Interval> for IntervalSet {
    fn from(interval: Interval) -> Self {
        IntervalSet::from_interval(interval)
    }
}

impl fmt::Display for IntervalSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.pieces.is_empty() {
            return f.write_str("empty");
        }
        for (i, p) in self.pieces.iter().enumerate() {
            if i > 0 {
                f.write_str(" U ")?;
            }
            write!(f, "{p}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn big(v: i64) -> BigInt {
        BigInt::from(v)
    }

    fn set(pieces: &[(i64, i64)]) -> IntervalSet {
        IntervalSet::from_intervals(pieces.iter().map(|&(a, b)| Interval::new(a, b)))
    }

    fn non_zero() -> IntervalSet {
        IntervalSet::from_intervals([Interval::at_most(-1), Interval::at_least(1)])
    }

    #[test]
    fn from_interval() {
        assert!(IntervalSet::from_interval(Interval::empty()).is_empty());
        assert_eq!(
            IntervalSet::from_interval(Interval::empty()).intervals(),
            &[]
        );
        let s = IntervalSet::from(Interval::new(1, 2));
        assert_eq!(s.intervals(), &[Interval::new(1, 2)]);
        assert!(IntervalSet::top().is_top());
        assert!(!s.is_top());
    }

    #[test]
    fn normalisation_merges_overlapping_and_adjacent() {
        assert_eq!(set(&[(0, 3), (4, 7)]).intervals(), &[Interval::new(0, 7)]);
        assert_eq!(set(&[(4, 7), (0, 3)]).intervals(), &[Interval::new(0, 7)]);
        assert_eq!(set(&[(0, 5), (2, 3)]).intervals(), &[Interval::new(0, 5)]);
        assert_eq!(set(&[(0, 5), (3, 9)]).intervals(), &[Interval::new(0, 9)]);
        assert_eq!(
            set(&[(0, 3), (5, 7)]).intervals(),
            &[Interval::new(0, 3), Interval::new(5, 7)]
        );
        assert_eq!(
            set(&[(9, 9), (3, 1), (0, 0), (1, 1), (5, 6), (7, 7)]).intervals(),
            &[Interval::new(0, 1), Interval::new(5, 7), Interval::point(9)]
        );
    }

    #[test]
    fn normalisation_with_infinities() {
        let s = IntervalSet::from_intervals([
            Interval::at_least(10),
            Interval::new(0, 9),
            Interval::at_most(-5),
        ]);
        assert_eq!(
            s.intervals(),
            &[Interval::at_most(-5), Interval::at_least(0)]
        );
        let t = IntervalSet::from_intervals([Interval::at_most(-1), Interval::at_least(0)]);
        assert!(t.is_top());
        let u = IntervalSet::from_intervals([Interval::top(), Interval::new(0, 1)]);
        assert!(u.is_top());
    }

    #[test]
    fn union() {
        assert_eq!(
            set(&[(0, 1), (10, 11)]).union(&set(&[(2, 9)])),
            set(&[(0, 11)])
        );
        assert_eq!(set(&[(0, 1)]).union(&set(&[(5, 6)])).intervals().len(), 2);
        assert_eq!(set(&[(0, 1)]).union(&IntervalSet::empty()), set(&[(0, 1)]));
        assert!(set(&[(0, 1)]).union(&IntervalSet::top()).is_top());
    }

    #[test]
    fn intersect() {
        assert_eq!(
            set(&[(0, 5), (10, 15)]).intersect(&set(&[(4, 11)])),
            set(&[(4, 5), (10, 11)])
        );
        assert_eq!(
            non_zero().intersect(&set(&[(-1, 1)])),
            set(&[(-1, -1), (1, 1)])
        );
        assert!(set(&[(0, 1)]).intersect(&set(&[(2, 3)])).is_empty());
        assert!(set(&[(0, 1)]).intersect(&IntervalSet::empty()).is_empty());
        assert_eq!(
            set(&[(0, 1)]).intersect(&IntervalSet::top()),
            set(&[(0, 1)])
        );
    }

    #[test]
    fn complement_of_top_and_empty() {
        assert!(IntervalSet::top().complement().is_empty());
        assert!(IntervalSet::empty().complement().is_top());
    }

    #[test]
    fn complement() {
        assert_eq!(set(&[(0, 0)]).complement(), non_zero());
        assert_eq!(non_zero().complement(), set(&[(0, 0)]));
        assert_eq!(
            set(&[(0, 3), (7, 9)]).complement().intervals(),
            &[
                Interval::at_most(-1),
                Interval::new(4, 6),
                Interval::at_least(10)
            ]
        );
        assert_eq!(
            IntervalSet::from(Interval::at_least(5)).complement(),
            IntervalSet::from(Interval::at_most(4))
        );
        assert_eq!(
            IntervalSet::from(Interval::at_most(4)).complement(),
            IntervalSet::from(Interval::at_least(5))
        );
        let s = set(&[(-3, 3), (7, 9), (20, 20)]);
        assert_eq!(s.complement().complement(), s);
    }

    #[test]
    fn contains() {
        let s = non_zero();
        assert!(s.contains(&big(-1)));
        assert!(s.contains(&big(1)));
        assert!(!s.contains(&big(0)));
        assert!(s.contains(&big(i64::MAX)));
        assert!(!IntervalSet::empty().contains(&big(0)));
    }

    #[test]
    fn subset() {
        assert!(IntervalSet::empty().is_subset_of(&IntervalSet::empty()));
        assert!(IntervalSet::empty().is_subset_of(&set(&[(0, 0)])));
        assert!(!set(&[(0, 0)]).is_subset_of(&IntervalSet::empty()));
        assert!(set(&[(1, 5)]).is_subset_of(&non_zero()));
        assert!(!set(&[(-1, 1)]).is_subset_of(&non_zero()));
        assert!(set(&[(-5, -1), (2, 3)]).is_subset_of(&non_zero()));
        assert!(non_zero().is_subset_of(&IntervalSet::top()));
        assert!(!IntervalSet::top().is_subset_of(&non_zero()));
        // Spans two adjacent source intervals that were merged.
        assert!(set(&[(2, 5)]).is_subset_of(&set(&[(0, 3), (4, 7)])));
        assert!(!set(&[(2, 5)]).is_subset_of(&set(&[(0, 3), (5, 7)])));
    }

    #[test]
    fn hull() {
        assert_eq!(IntervalSet::empty().hull(), Interval::empty());
        assert_eq!(set(&[(0, 1), (8, 9)]).hull(), Interval::new(0, 9));
        assert_eq!(non_zero().hull(), Interval::top());
        assert_eq!(
            IntervalSet::from_intervals([Interval::new(0, 1), Interval::at_least(5)]).hull(),
            Interval::at_least(0)
        );
    }

    #[test]
    fn display() {
        assert_eq!(IntervalSet::empty().to_string(), "empty");
        assert_eq!(non_zero().to_string(), "(-inf, -1] U [1, +inf)");
    }
}
