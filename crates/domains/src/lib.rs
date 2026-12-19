//! Constraint language and verification domains for estran.
//!
//! The crate is split in two layers:
//!
//! - the **constraint language**: [`LinExpr`], a normalised linear expression
//!   over variables ([`Var`]), and [`Constraint`], a comparison of such an
//!   expression with zero. Both support substitution, which is how a callee's
//!   contract is rewritten in terms of the caller's parameters;
//! - the **verification domain**: [`Interval`] and [`IntervalSet`], used only
//!   to *check* a constraint in an environment ([`Env`]) with
//!   [`Constraint::check`], which answers with a [`Verdict`].
//!
//! All bounds, coefficients and constants are mathematical integers
//! ([`num_bigint::BigInt`]), never machine integers. Machine integer types
//! and their ranges live in `estran-ir`.
//!
//! # Soundness
//!
//! - [`LinExpr::eval`] over-approximates: every value the expression takes on
//!   a valuation of the environment lies in the returned interval.
//! - [`Verdict::Proved`] means the constraint holds for **all** valuations of
//!   the environment, [`Verdict::Refuted`] that it fails for **all** of them;
//!   anything else is [`Verdict::Unknown`].
//!
//! Because expressions are normalised, `x - x` is the constant `0` and
//! evaluates to the point `0`, not to a wide interval.
//!
//! # Example
//!
//! ```
//! use estran_domains::{BigInt, Constraint, Env, Interval, LinExpr, Var, Verdict};
//!
//! let (a, b) = (Var::new(0), Var::new(1));
//! // a + b <= i32::MAX
//! let c = Constraint::le(
//!     &(LinExpr::var(a) + LinExpr::var(b)),
//!     &LinExpr::constant(BigInt::from(i32::MAX)),
//! );
//! let env = Env::new()
//!     .with(a, Interval::new(0, 10))
//!     .with(b, Interval::new(0, 100));
//! assert_eq!(c.check(&env), Verdict::Proved);
//! ```
//!
//! # Not yet
//!
//! - non-linear expressions (products of variables, division, remainder,
//!   shifts);
//! - relational domains (octagons);
//! - widening;
//! - guarded constraints (`if cond then constraint`);
//! - anything about MIR or machine integer types;
//! - a cap on the number of pieces of an [`IntervalSet`].

mod constraint;
mod env;
mod interval;
mod linexpr;
mod set;
mod var;

pub use constraint::{Constraint, Verdict};
pub use env::Env;
pub use interval::{Bound, Interval};
pub use linexpr::LinExpr;
pub use set::IntervalSet;
pub use var::Var;

pub use num_bigint::BigInt;
