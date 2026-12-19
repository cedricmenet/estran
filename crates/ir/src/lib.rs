//! Simplified internal representation analysed by estran.
//!
//! Functions, basic blocks, operations and calls, independent of the
//! compiler. The front end translates rustc's MIR into this representation,
//! and the analysis reads nothing else.
//!
//! # Shape
//!
//! A [`Function`] is a control-flow graph of [`BasicBlock`]s over typed
//! locals. Local `_0` is the return place, parameters follow. A block is a
//! list of [`Statement`]s closed by one [`Terminator`]. There are no place
//! projections: every statement reads [`Operand`]s (locals or constants) and
//! writes one local.
//!
//! # Fallible operations
//!
//! Every operation that can leave the validity domain is explicit and does
//! not depend on the build profile: arithmetic carries its [`Overflow`] mode,
//! integer casts name both types, `unwrap` is a [`Rvalue::Payload`], and
//! `panic!` is [`Terminator::Panic`]. [`Statement::fallible`],
//! [`Terminator::fallible`] and [`Function::fallible_ops`] list the
//! [`Fallible`] kinds an operation carries; the conditions themselves are
//! derived by the analysis crate.
//!
//! # Example
//!
//! ```
//! use estran_ir::{ArithOp, Fallible, FunctionBuilder, IntTy, Operand, Rvalue, Ty};
//!
//! // pub fn double(x: i32) -> i32 { x * 2 }
//! let mut b = FunctionBuilder::new("double", Ty::Int(IntTy::I32));
//! let x = b.param("x", Ty::Int(IntTy::I32));
//! let bb0 = b.entry();
//! let two = Operand::int(2, IntTy::I32);
//! b.assign(bb0, b.return_place(), Rvalue::strict(ArithOp::Mul, IntTy::I32, x, two));
//! b.ret(bb0);
//! let f = b.finish();
//!
//! assert!(f.validate().is_empty());
//! let kinds: Vec<_> = f.fallible_ops().into_iter().map(|op| op.kind).collect();
//! assert_eq!(kinds, [Fallible::Overflow]);
//! ```
//!
//! # Not yet
//!
//! - Any analysis, including the conditions attached to fallible operations.
//! - Translation from rustc MIR or Charon.
//! - Serialization, and parsing of the textual form.
//! - Aggregates and variant construction, float arithmetic.
//!
//! The MIR front end will need the following, all missing today:
//!
//! - Place projections: fields and tuples, such as the `(T, bool)` pair that
//!   checked arithmetic produces in MIR.
//! - Reference creation and writes through `&mut`.
//! - `SwitchInt` and enum discriminants ([`Terminator::Branch`] is two-way,
//!   on a `bool`).
//! - Diverging calls ([`Terminator::Call`] always has a `next` block).
//! - `Drop`.
//! - Loops and SSA: locals may be assigned several times and nothing here
//!   computes dominators, phi nodes or loop structure.
//! - Dataflow checks in [`Function::validate`]: read-before-write of a
//!   local, and `Return` reached without `_0` assigned.
//!
//! The functions hand-built in this crate's tests are simplified and do not
//! mirror real MIR: for instance `RangeInclusive::contains` is a call in
//! MIR, not two comparisons.

mod builder;
mod fallible;
mod function;
mod ids;
mod ops;
mod pretty;
mod ty;
mod validate;

pub use builder::FunctionBuilder;
pub use fallible::{Fallible, FallibleOp};
pub use function::{BasicBlock, Function, Local, Location};
pub use ids::{BlockId, FunctionId, LocalId};
pub use ops::{
    ArithOp, BitOp, CastKind, CmpOp, Const, Operand, Overflow, Rvalue, ShiftOp, Statement,
    Terminator,
};
pub use ty::{FloatTy, IntTy, IntWidth, PointerWidth, Ty, Variant, VariantTy};
pub use validate::ValidationError;

pub use num_bigint::BigInt;
