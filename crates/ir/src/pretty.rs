//! MIR-like textual form.
//!
//! The output is deterministic and meant to be snapshotted in tests. There is
//! no parser for it.

use std::fmt;

use crate::function::Function;
use crate::ops::{
    ArithOp, BitOp, CastKind, CmpOp, Const, Operand, Overflow, Rvalue, ShiftOp, Statement,
    Terminator,
};

impl fmt::Display for Const {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Const::Int(value, ty) => write!(f, "const {value}_{ty}"),
            Const::Bool(value) => write!(f, "const {value}"),
            Const::Unit => f.write_str("const ()"),
            Const::Opaque { ty, text } => write!(f, "const {text}: {ty}"),
        }
    }
}

impl fmt::Display for Operand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Operand::Local(local) => local.fmt(f),
            Operand::Const(constant) => constant.fmt(f),
        }
    }
}

impl fmt::Display for Overflow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Overflow::Error => "strict",
            Overflow::Wrap => "wrapping",
            Overflow::Saturate => "saturating",
            Overflow::Checked => "checked",
        })
    }
}

impl fmt::Display for ArithOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ArithOp::Add => "Add",
            ArithOp::Sub => "Sub",
            ArithOp::Mul => "Mul",
            ArithOp::Div => "Div",
            ArithOp::Rem => "Rem",
        })
    }
}

impl fmt::Display for CmpOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            CmpOp::Eq => "Eq",
            CmpOp::Ne => "Ne",
            CmpOp::Lt => "Lt",
            CmpOp::Le => "Le",
            CmpOp::Gt => "Gt",
            CmpOp::Ge => "Ge",
        })
    }
}

impl fmt::Display for BitOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            BitOp::And => "BitAnd",
            BitOp::Or => "BitOr",
            BitOp::Xor => "BitXor",
        })
    }
}

impl fmt::Display for ShiftOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ShiftOp::Shl => "Shl",
            ShiftOp::Shr => "Shr",
        })
    }
}

impl fmt::Display for Rvalue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Rvalue::Use(operand) => operand.fmt(f),
            Rvalue::Deref(operand) => write!(f, "Deref({operand})"),
            Rvalue::Arith {
                op,
                mode,
                ty,
                lhs,
                rhs,
            } => write!(f, "{mode} {op}::<{ty}>({lhs}, {rhs})"),
            Rvalue::Neg { mode, ty, operand } => write!(f, "{mode} Neg::<{ty}>({operand})"),
            Rvalue::Not(operand) => write!(f, "Not({operand})"),
            Rvalue::Compare { op, lhs, rhs } => write!(f, "{op}({lhs}, {rhs})"),
            Rvalue::Bitwise { op, lhs, rhs } => write!(f, "{op}({lhs}, {rhs})"),
            Rvalue::Shift {
                op,
                mode,
                ty,
                lhs,
                rhs,
            } => write!(f, "{mode} {op}::<{ty}>({lhs}, {rhs})"),
            Rvalue::Cast { kind, operand } => {
                let (from, to) = (kind.source_ty(), kind.target_ty());
                let name = match kind {
                    CastKind::IntToInt { .. } => "IntToInt",
                    CastKind::IntToFloat { .. } => "IntToFloat",
                    CastKind::FloatToInt { .. } => "FloatToInt",
                    CastKind::BoolToInt { .. } => "BoolToInt",
                    CastKind::CharToInt { .. } => "CharToInt",
                    CastKind::U8ToChar => "U8ToChar",
                };
                write!(f, "Cast::<{from} -> {to}>({name}, {operand})")
            }
            Rvalue::Len(operand) => write!(f, "Len({operand})"),
            Rvalue::Index { base, index } => write!(f, "Index({base}, {index})"),
            Rvalue::IsVariant { operand, variant } => write!(f, "IsVariant({operand}, {variant})"),
            Rvalue::Payload { operand, variant } => write!(f, "Payload({operand}, {variant})"),
        }
    }
}

impl fmt::Display for Statement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Statement::Assign { dest, rvalue } => write!(f, "{dest} = {rvalue}"),
            Statement::Assert { cond } => write!(f, "assert({cond})"),
        }
    }
}

impl fmt::Display for Terminator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Terminator::Goto { target } => write!(f, "goto -> {target}"),
            Terminator::Branch {
                cond,
                then_block,
                else_block,
            } => write!(
                f,
                "branch({cond}) -> [true: {then_block}, false: {else_block}]"
            ),
            Terminator::Call {
                callee,
                args,
                dest,
                next,
            } => {
                write!(f, "{dest} = call {callee}(")?;
                for (i, arg) in args.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    arg.fmt(f)?;
                }
                write!(f, ") -> {next}")
            }
            Terminator::Return => f.write_str("return"),
            Terminator::Panic => f.write_str("panic"),
        }
    }
}

impl fmt::Display for Function {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "fn {}(", self.id)?;
        for (i, param) in self.params.iter().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            match self.local(*param) {
                Some(local) => write!(f, "{param}: {}", local.ty)?,
                None => write!(f, "{param}: <undeclared>")?,
            }
        }
        let bits = self.pointer_width.bits();
        writeln!(f, ") -> {} @ ptr{bits} {{", self.return_ty)?;

        for (index, local) in self.locals.iter().enumerate() {
            if let Some(name) = &local.name {
                writeln!(f, "    debug {name} => _{index};")?;
            }
        }
        for (index, local) in self.locals.iter().enumerate() {
            if !self.params.iter().any(|param| param.index() == index) {
                writeln!(f, "    let _{index}: {};", local.ty)?;
            }
        }
        if self.entry.index() != 0 {
            writeln!(f, "    entry {};", self.entry)?;
        }

        for (id, block) in self.blocks_with_ids() {
            writeln!(f)?;
            writeln!(f, "    {id}: {{")?;
            for statement in &block.statements {
                writeln!(f, "        {statement};")?;
            }
            match &block.terminator {
                Some(terminator) => writeln!(f, "        {terminator};")?,
                None => writeln!(f, "        <missing terminator>;")?,
            }
            writeln!(f, "    }}")?;
        }
        writeln!(f, "}}")
    }
}
