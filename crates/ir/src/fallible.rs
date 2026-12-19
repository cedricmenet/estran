//! Enumeration of the operations that carry a validity condition.

use std::fmt;

use crate::function::{Function, Location};
use crate::ops::{ArithOp, Overflow, Rvalue, Statement, Terminator};

/// A way an operation can leave the validity domain.
///
/// Only the kind is given here; the condition on the operands is derived by
/// the analysis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fallible {
    /// The mathematical result must fit in the type of the operation.
    Overflow,
    /// The divisor must not be zero.
    DivisionByZero,
    /// A signed division or remainder must not be `MIN / -1`.
    SignedDivOverflow,
    /// The shift amount must be smaller than the bit width.
    ShiftAmount,
    /// The cast value must be representable in the target integer type.
    LossyCast,
    /// The index must be smaller than the length.
    IndexOutOfBounds,
    /// The asserted condition must hold.
    AssertFailed,
    /// The value must be the variant whose payload is read.
    WrongVariant,
    /// The panic must not be reached.
    ReachedPanic,
}

impl fmt::Display for Fallible {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Fallible::Overflow => "arithmetic overflow",
            Fallible::DivisionByZero => "division by zero",
            Fallible::SignedDivOverflow => "signed division overflow",
            Fallible::ShiftAmount => "shift amount out of range",
            Fallible::LossyCast => "lossy cast",
            Fallible::IndexOutOfBounds => "index out of bounds",
            Fallible::AssertFailed => "assertion failed",
            Fallible::WrongVariant => "wrong variant",
            Fallible::ReachedPanic => "reached panic",
        })
    }
}

/// A fallible operation and where it occurs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FallibleOp {
    /// Position of the statement or terminator.
    pub location: Location,
    /// What can go wrong there.
    pub kind: Fallible,
}

impl Rvalue {
    /// The ways this computation can fail; empty when it is total.
    pub fn fallible(&self) -> Vec<Fallible> {
        match self {
            Rvalue::Arith {
                op: ArithOp::Div | ArithOp::Rem,
                mode,
                ty,
                ..
            } => match mode {
                Overflow::Checked => Vec::new(),
                Overflow::Error if ty.signed => {
                    vec![Fallible::DivisionByZero, Fallible::SignedDivOverflow]
                }
                // `wrapping_div` and `saturating_div` still panic on zero.
                _ => vec![Fallible::DivisionByZero],
            },
            Rvalue::Arith {
                mode: Overflow::Error,
                ..
            }
            | Rvalue::Neg {
                mode: Overflow::Error,
                ..
            } => vec![Fallible::Overflow],
            // Conservative: only the modes known to be total are exempt.
            Rvalue::Shift {
                mode: Overflow::Error | Overflow::Saturate,
                ..
            } => vec![Fallible::ShiftAmount],
            Rvalue::Cast { kind, .. } if kind.is_lossy() => vec![Fallible::LossyCast],
            Rvalue::Index { .. } => vec![Fallible::IndexOutOfBounds],
            Rvalue::Payload { .. } => vec![Fallible::WrongVariant],
            Rvalue::Use(_)
            | Rvalue::Deref(_)
            | Rvalue::Arith { .. }
            | Rvalue::Neg { .. }
            | Rvalue::Not(_)
            | Rvalue::Compare { .. }
            | Rvalue::Bitwise { .. }
            | Rvalue::Shift { .. }
            | Rvalue::Cast { .. }
            | Rvalue::Len(_)
            | Rvalue::IsVariant { .. } => Vec::new(),
        }
    }
}

impl Statement {
    /// The ways this statement can fail; empty when it is total.
    pub fn fallible(&self) -> Vec<Fallible> {
        match self {
            Statement::Assign { rvalue, .. } => rvalue.fallible(),
            Statement::Assert { .. } => vec![Fallible::AssertFailed],
        }
    }
}

impl Terminator {
    /// The ways this terminator can fail; empty when it is total.
    ///
    /// A call is not fallible by itself: the domain of the callee is the
    /// business of the analysis.
    pub fn fallible(&self) -> Vec<Fallible> {
        match self {
            Terminator::Panic => vec![Fallible::ReachedPanic],
            Terminator::Goto { .. }
            | Terminator::Branch { .. }
            | Terminator::Call { .. }
            | Terminator::Return => Vec::new(),
        }
    }
}

impl Function {
    /// Every fallible operation of the function, in block then statement
    /// order. Blocks are listed whether or not they are reachable.
    pub fn fallible_ops(&self) -> Vec<FallibleOp> {
        let mut ops = Vec::new();
        for (block, data) in self.blocks_with_ids() {
            let terminator = data.terminator.iter().map(Terminator::fallible);
            let kinds = data
                .statements
                .iter()
                .map(Statement::fallible)
                .chain(terminator);
            for (statement, kinds) in kinds.enumerate() {
                let location = Location { block, statement };
                ops.extend(kinds.into_iter().map(|kind| FallibleOp { location, kind }));
            }
        }
        ops
    }
}
