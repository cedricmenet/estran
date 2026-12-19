//! Operands, statements and terminators.

use num_bigint::BigInt;

use crate::ids::{BlockId, FunctionId, LocalId};
use crate::ty::{FloatTy, IntTy, IntWidth, Ty, Variant};

/// A constant value.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Const {
    /// An integer, as a mathematical value, with its type.
    Int(BigInt, IntTy),
    /// A boolean.
    Bool(bool),
    /// The unit value.
    Unit,
    /// A constant the analysis does not interpret (floats, strings, ...).
    Opaque {
        /// Type of the constant.
        ty: Ty,
        /// Source-like text, kept for display only.
        text: String,
    },
}

impl Const {
    /// Type of the constant.
    pub fn ty(&self) -> Ty {
        match self {
            Const::Int(_, ty) => Ty::Int(*ty),
            Const::Bool(_) => Ty::Bool,
            Const::Unit => Ty::Unit,
            Const::Opaque { ty, .. } => ty.clone(),
        }
    }
}

/// An argument of an operation: a local or a constant.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Operand {
    /// The current value of a local.
    Local(LocalId),
    /// A constant.
    Const(Const),
}

impl Operand {
    /// An integer constant.
    pub fn int(value: impl Into<BigInt>, ty: IntTy) -> Operand {
        Operand::Const(Const::Int(value.into(), ty))
    }

    /// A boolean constant.
    pub fn bool(value: bool) -> Operand {
        Operand::Const(Const::Bool(value))
    }

    /// The local read by this operand, if any.
    pub fn local(&self) -> Option<LocalId> {
        match self {
            Operand::Local(local) => Some(*local),
            Operand::Const(_) => None,
        }
    }
}

impl From<LocalId> for Operand {
    fn from(local: LocalId) -> Self {
        Operand::Local(local)
    }
}

impl From<Const> for Operand {
    fn from(constant: Const) -> Self {
        Operand::Const(constant)
    }
}

/// What an integer operation does when its mathematical result does not fit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Overflow {
    /// Leaving the type is an error (bare `+`, `-`, `*`, ...), in every
    /// build profile.
    Error,
    /// The result wraps (`wrapping_*`).
    Wrap,
    /// The result is clamped to the bounds of the type (`saturating_*`).
    Saturate,
    /// The result is `Option<T>`: `None` when it does not fit (`checked_*`).
    Checked,
}

/// Binary integer arithmetic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArithOp {
    /// Addition.
    Add,
    /// Subtraction.
    Sub,
    /// Multiplication.
    Mul,
    /// Division, truncated toward zero.
    Div,
    /// Remainder of the truncated division.
    Rem,
}

/// Comparison operators; the result is a `bool`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CmpOp {
    /// `==`.
    Eq,
    /// `!=`.
    Ne,
    /// `<`.
    Lt,
    /// `<=`.
    Le,
    /// `>`.
    Gt,
    /// `>=`.
    Ge,
}

impl CmpOp {
    /// Whether the operator needs an order (`<`, `<=`, `>`, `>=`).
    pub fn is_ordering(self) -> bool {
        !matches!(self, CmpOp::Eq | CmpOp::Ne)
    }
}

/// Bitwise operators, on integers or booleans.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BitOp {
    /// `&`.
    And,
    /// `|`.
    Or,
    /// `^`.
    Xor,
}

/// Shift operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShiftOp {
    /// `<<`.
    Shl,
    /// `>>` (arithmetic on signed types).
    Shr,
}

/// The kinds of `as` cast the IR represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CastKind {
    /// Integer to integer. Carries a condition: the value must be
    /// representable in `to`.
    IntToInt {
        /// Source type.
        from: IntTy,
        /// Target type.
        to: IntTy,
    },
    /// Integer to float. Total by decision of the specification: the cast
    /// rounds but never fails, and floats are opaque to the analysis, so no
    /// condition is attached even when precision is lost.
    IntToFloat {
        /// Source type.
        from: IntTy,
        /// Target type.
        to: FloatTy,
    },
    /// Float to integer. Total by decision of the specification, not by
    /// oversight: the cast saturates (and maps NaN to zero) instead of
    /// failing, and since floats are opaque the analysis treats the result
    /// as an unconstrained value of `to`.
    FloatToInt {
        /// Source type.
        from: FloatTy,
        /// Target type.
        to: IntTy,
    },
    /// `bool` to integer (`false` is 0, `true` is 1). Total.
    BoolToInt {
        /// Target type.
        to: IntTy,
    },
    /// `char` to integer. Total when `to` always holds every scalar value
    /// (32 bits or more); otherwise carries the same condition as
    /// [`CastKind::IntToInt`].
    CharToInt {
        /// Target type.
        to: IntTy,
    },
    /// `u8` to `char`, the only integer-to-`char` cast Rust has. Total.
    U8ToChar,
}

impl CastKind {
    /// Whether the cast carries a representability condition.
    ///
    /// `char` to a pointer-sized integer is reported lossy because it is
    /// lossy on 16-bit targets and this does not look at the target.
    pub fn is_lossy(self) -> bool {
        match self {
            CastKind::IntToInt { .. } => true,
            CastKind::CharToInt { to } => {
                !matches!(to.width, IntWidth::W32 | IntWidth::W64 | IntWidth::W128)
            }
            CastKind::IntToFloat { .. }
            | CastKind::FloatToInt { .. }
            | CastKind::BoolToInt { .. }
            | CastKind::U8ToChar => false,
        }
    }

    /// Type of the cast operand.
    pub fn source_ty(self) -> Ty {
        match self {
            CastKind::IntToInt { from, .. } | CastKind::IntToFloat { from, .. } => Ty::Int(from),
            CastKind::FloatToInt { from, .. } => Ty::Float(from),
            CastKind::BoolToInt { .. } => Ty::Bool,
            CastKind::CharToInt { .. } => Ty::Char,
            CastKind::U8ToChar => Ty::Int(IntTy::U8),
        }
    }

    /// Type of the cast result.
    pub fn target_ty(self) -> Ty {
        match self {
            CastKind::IntToInt { to, .. }
            | CastKind::FloatToInt { to, .. }
            | CastKind::BoolToInt { to }
            | CastKind::CharToInt { to } => Ty::Int(to),
            CastKind::IntToFloat { to, .. } => Ty::Float(to),
            CastKind::U8ToChar => Ty::Char,
        }
    }
}

/// The right-hand side of an assignment.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Rvalue {
    /// Copy or move of an operand.
    Use(Operand),
    /// Read through a reference. Total: references are always valid.
    Deref(Operand),
    /// Binary integer arithmetic on two operands of type `ty`.
    ///
    /// The result has type `ty`, or `Option<ty>` in [`Overflow::Checked`]
    /// mode. Division and remainder by zero are errors in every mode but
    /// `Checked`. `Rem` has no `Saturate` mode; validation rejects it.
    Arith {
        /// The operation.
        op: ArithOp,
        /// Behaviour when the result does not fit in `ty`.
        mode: Overflow,
        /// Type of both operands.
        ty: IntTy,
        /// Left operand.
        lhs: Operand,
        /// Right operand.
        rhs: Operand,
    },
    /// Integer negation; same result type rule as [`Rvalue::Arith`].
    Neg {
        /// Behaviour when the result does not fit in `ty`.
        mode: Overflow,
        /// Type of the operand.
        ty: IntTy,
        /// The negated operand.
        operand: Operand,
    },
    /// Logical (on `bool`) or bitwise (on integers) complement.
    Not(Operand),
    /// Comparison of two operands of the same type. Ordering comparisons
    /// are not defined on unit, opaque, reference, slice or array types.
    Compare {
        /// The operator.
        op: CmpOp,
        /// Left operand.
        lhs: Operand,
        /// Right operand.
        rhs: Operand,
    },
    /// Bitwise operation on two operands of the same type.
    Bitwise {
        /// The operator.
        op: BitOp,
        /// Left operand.
        lhs: Operand,
        /// Right operand.
        rhs: Operand,
    },
    /// Shift of `lhs`, of type `ty`, by `rhs`, of any integer type.
    ///
    /// In [`Overflow::Error`] mode the amount must be in `0..bits(ty)`;
    /// `Wrap` masks the amount and `Checked` yields `Option<ty>`.
    /// `Saturate` does not exist for shifts: validation rejects it and it is
    /// reported as fallible like `Error`.
    Shift {
        /// The operator.
        op: ShiftOp,
        /// Behaviour when the amount is out of range.
        mode: Overflow,
        /// Type of the shifted operand and of the result.
        ty: IntTy,
        /// Shifted operand.
        lhs: Operand,
        /// Shift amount.
        rhs: Operand,
    },
    /// An `as` cast.
    Cast {
        /// Source and target types.
        kind: CastKind,
        /// The value being cast.
        operand: Operand,
    },
    /// Length, as a `usize`, of an array or slice (possibly behind
    /// references).
    Len(Operand),
    /// Read of element `index` of an array or slice (possibly behind
    /// references). Requires `index < len`.
    Index {
        /// The array or slice.
        base: Operand,
        /// The `usize` index.
        index: Operand,
    },
    /// Whether an option-like or result-like value is the given variant.
    IsVariant {
        /// The tested value.
        operand: Operand,
        /// The variant tested for.
        variant: Variant,
    },
    /// Payload of the given variant. Requires the value to be that variant:
    /// this is how `unwrap` and `expect` are represented.
    Payload {
        /// The value whose payload is read.
        operand: Operand,
        /// The variant the value must be.
        variant: Variant,
    },
}

impl Rvalue {
    /// Arithmetic with an explicit overflow mode.
    pub fn arith(
        op: ArithOp,
        mode: Overflow,
        ty: IntTy,
        lhs: impl Into<Operand>,
        rhs: impl Into<Operand>,
    ) -> Rvalue {
        Rvalue::Arith {
            op,
            mode,
            ty,
            lhs: lhs.into(),
            rhs: rhs.into(),
        }
    }

    /// Arithmetic as written with a bare operator: overflow is an error.
    pub fn strict(
        op: ArithOp,
        ty: IntTy,
        lhs: impl Into<Operand>,
        rhs: impl Into<Operand>,
    ) -> Rvalue {
        Rvalue::arith(op, Overflow::Error, ty, lhs, rhs)
    }

    /// A copy of an operand.
    pub fn use_(operand: impl Into<Operand>) -> Rvalue {
        Rvalue::Use(operand.into())
    }

    /// A read through a reference.
    pub fn deref(operand: impl Into<Operand>) -> Rvalue {
        Rvalue::Deref(operand.into())
    }

    /// A negation.
    pub fn neg(mode: Overflow, ty: IntTy, operand: impl Into<Operand>) -> Rvalue {
        Rvalue::Neg {
            mode,
            ty,
            operand: operand.into(),
        }
    }

    /// A complement.
    pub fn not(operand: impl Into<Operand>) -> Rvalue {
        Rvalue::Not(operand.into())
    }

    /// A comparison.
    pub fn compare(op: CmpOp, lhs: impl Into<Operand>, rhs: impl Into<Operand>) -> Rvalue {
        Rvalue::Compare {
            op,
            lhs: lhs.into(),
            rhs: rhs.into(),
        }
    }

    /// A bitwise operation.
    pub fn bitwise(op: BitOp, lhs: impl Into<Operand>, rhs: impl Into<Operand>) -> Rvalue {
        Rvalue::Bitwise {
            op,
            lhs: lhs.into(),
            rhs: rhs.into(),
        }
    }

    /// A shift with an explicit mode.
    pub fn shift(
        op: ShiftOp,
        mode: Overflow,
        ty: IntTy,
        lhs: impl Into<Operand>,
        rhs: impl Into<Operand>,
    ) -> Rvalue {
        Rvalue::Shift {
            op,
            mode,
            ty,
            lhs: lhs.into(),
            rhs: rhs.into(),
        }
    }

    /// An integer-to-integer `as` cast.
    pub fn int_cast(from: IntTy, to: IntTy, operand: impl Into<Operand>) -> Rvalue {
        Rvalue::Cast {
            kind: CastKind::IntToInt { from, to },
            operand: operand.into(),
        }
    }

    /// The length of an array or slice.
    pub fn len(operand: impl Into<Operand>) -> Rvalue {
        Rvalue::Len(operand.into())
    }

    /// A primitive index read.
    pub fn index(base: impl Into<Operand>, index: impl Into<Operand>) -> Rvalue {
        Rvalue::Index {
            base: base.into(),
            index: index.into(),
        }
    }

    /// A variant test.
    pub fn is_variant(operand: impl Into<Operand>, variant: Variant) -> Rvalue {
        Rvalue::IsVariant {
            operand: operand.into(),
            variant,
        }
    }

    /// A payload extraction.
    pub fn payload(operand: impl Into<Operand>, variant: Variant) -> Rvalue {
        Rvalue::Payload {
            operand: operand.into(),
            variant,
        }
    }

    /// The operands read by this rvalue, in source order.
    pub fn operands(&self) -> Vec<&Operand> {
        match self {
            Rvalue::Use(operand)
            | Rvalue::Deref(operand)
            | Rvalue::Neg { operand, .. }
            | Rvalue::Not(operand)
            | Rvalue::Cast { operand, .. }
            | Rvalue::Len(operand)
            | Rvalue::IsVariant { operand, .. }
            | Rvalue::Payload { operand, .. } => vec![operand],
            Rvalue::Arith { lhs, rhs, .. }
            | Rvalue::Compare { lhs, rhs, .. }
            | Rvalue::Bitwise { lhs, rhs, .. }
            | Rvalue::Shift { lhs, rhs, .. } => vec![lhs, rhs],
            Rvalue::Index { base, index } => vec![base, index],
        }
    }
}

/// A statement of a basic block.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Statement {
    /// `dest = rvalue`.
    Assign {
        /// The local written.
        dest: LocalId,
        /// The value computed.
        rvalue: Rvalue,
    },
    /// `assert!(cond)`: requires `cond` to hold.
    Assert {
        /// The asserted boolean.
        cond: Operand,
    },
}

/// The last operation of a basic block.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Terminator {
    /// Unconditional jump.
    Goto {
        /// The next block.
        target: BlockId,
    },
    /// Two-way branch on a boolean.
    Branch {
        /// The condition.
        cond: Operand,
        /// Block taken when `cond` is true.
        then_block: BlockId,
        /// Block taken when `cond` is false.
        else_block: BlockId,
    },
    /// Call of a named function; execution resumes at `next`.
    Call {
        /// The function called, with its type arguments.
        callee: FunctionId,
        /// The arguments.
        args: Vec<Operand>,
        /// The local receiving the result.
        dest: LocalId,
        /// The block executed after the call returns.
        next: BlockId,
    },
    /// Return of the value held in `_0`.
    Return,
    /// An explicit panic (`panic!`, `unreachable!`, ...): must be
    /// unreachable inside the validity domain.
    Panic,
}

impl Terminator {
    /// The blocks this terminator can jump to.
    pub fn successors(&self) -> Vec<BlockId> {
        match self {
            Terminator::Goto { target } => vec![*target],
            Terminator::Branch {
                then_block,
                else_block,
                ..
            } => vec![*then_block, *else_block],
            Terminator::Call { next, .. } => vec![*next],
            Terminator::Return | Terminator::Panic => Vec::new(),
        }
    }
}
