//! Analysis passes.
//!
//! - Backward pass: infers each function's input domain by substitution.
//! - Forward pass: checks every call site against the callee's effective
//!   contract and computes the output domain.
//! - Summaries: one per function instantiation, stored for incremental runs.
//! - Diagnostics.
//!
//! Nothing is implemented yet (step 0).
