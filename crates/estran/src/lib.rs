//! `estran` is a validity-domain checker for Rust, under development.
//!
//! **This crate is a placeholder.** Version 0.0.0 reserves the name on
//! crates.io and contains no code: there is nothing to call or to use yet.
//!
//! The goal of the project is to infer, for every function, the set of
//! inputs for which no operation leaves its domain (arithmetic overflow,
//! division by zero, out-of-bounds index, lossy `as` conversion, reachable
//! panic), and to check every call site against it.
//!
//! Development happens at <https://github.com/cedricmenet/estran>, where the
//! README describes the current state.
