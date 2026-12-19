//! Extraction of rustc's MIR into the estran internal representation.
//!
//! This is the only crate meant to depend on the compiler, directly or
//! through an extraction tool. Conditions are derived from the operations
//! themselves, never from the overflow assertions present in the MIR, which
//! depend on the build profile.
//!
//! Nothing is implemented yet (step 0).
