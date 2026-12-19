//! Constraint language and verification domains.
//!
//! This crate will hold two separate interfaces:
//!
//! - the constraint language: symbolic expressions over a function's
//!   parameters, substitution and normalisation;
//! - the verification domain: a trait for evaluating an expression,
//!   inclusion, union and widening, implemented first by intervals and unions
//!   of intervals.
//!
//! Bounds are mathematical integers, never machine integers.
//!
//! Nothing is implemented yet (step 0).
