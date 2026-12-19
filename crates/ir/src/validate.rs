//! Structural validation of functions.

use std::fmt;

use crate::function::{Function, Location};
use crate::ids::{BlockId, LocalId};
use crate::ops::{ArithOp, Const, Operand, Overflow, Rvalue, Statement, Terminator};
use crate::ty::{IntTy, Ty};

/// A structural defect found by [`Function::validate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationError {
    /// The entry block does not exist.
    MissingEntry {
        /// The declared entry.
        entry: BlockId,
    },
    /// The function has no local `_0`.
    MissingReturnPlace,
    /// The type of `_0` differs from the declared return type.
    ReturnTypeMismatch {
        /// The declared return type.
        expected: Ty,
        /// The type of `_0`.
        found: Ty,
    },
    /// A parameter is not a declared local, is `_0`, or is listed twice.
    BadParam {
        /// The offending parameter.
        local: LocalId,
    },
    /// A local has an unsized type (a slice held by value).
    UnsizedLocal {
        /// The offending local.
        local: LocalId,
    },
    /// A block has no terminator.
    MissingTerminator {
        /// The unterminated block.
        block: BlockId,
    },
    /// A terminator targets a block that does not exist.
    UnknownBlock {
        /// Position of the terminator.
        location: Location,
        /// The missing block.
        target: BlockId,
    },
    /// A statement or terminator uses a local that is not declared.
    UndeclaredLocal {
        /// Position of the use.
        location: Location,
        /// The missing local.
        local: LocalId,
    },
    /// The types at a statement or terminator are inconsistent.
    TypeMismatch {
        /// Position of the operation.
        location: Location,
        /// What is wrong.
        message: String,
    },
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ValidationError::MissingEntry { entry } => {
                write!(f, "entry block {entry} does not exist")
            }
            ValidationError::MissingReturnPlace => f.write_str("return place _0 is not declared"),
            ValidationError::ReturnTypeMismatch { expected, found } => {
                write!(
                    f,
                    "_0 has type {found}, but the function returns {expected}"
                )
            }
            ValidationError::BadParam { local } => {
                write!(f, "parameter {local} is undeclared, duplicated or _0")
            }
            ValidationError::UnsizedLocal { local } => {
                write!(f, "local {local} has an unsized type")
            }
            ValidationError::MissingTerminator { block } => {
                write!(f, "{block} has no terminator")
            }
            ValidationError::UnknownBlock { location, target } => {
                write!(f, "{location}: target {target} does not exist")
            }
            ValidationError::UndeclaredLocal { location, local } => {
                write!(f, "{location}: local {local} is not declared")
            }
            ValidationError::TypeMismatch { location, message } => {
                write!(f, "{location}: {message}")
            }
        }
    }
}

impl std::error::Error for ValidationError {}

impl Function {
    /// Checks the structure of the function and returns every defect found;
    /// an empty list means the function is well formed.
    ///
    /// Checked: the entry and all jump targets exist, every block has a
    /// terminator, every local used is declared and sized, `_0` matches the
    /// return type, integer constants fit their type at the function's
    /// pointer width, operations exist in Rust, and operand types are
    /// consistent where that is cheap to see. Call arguments are not checked
    /// against the callee.
    pub fn validate(&self) -> Vec<ValidationError> {
        let mut checker = Checker {
            function: self,
            errors: Vec::new(),
            location: Location {
                block: BlockId(0),
                statement: 0,
            },
        };
        checker.signature();
        for (block, data) in self.blocks_with_ids() {
            for (statement, data) in data.statements.iter().enumerate() {
                checker.location = Location { block, statement };
                checker.statement(data);
            }
            checker.location = Location {
                block,
                statement: data.statements.len(),
            };
            match &data.terminator {
                Some(terminator) => checker.terminator(terminator),
                None => checker
                    .errors
                    .push(ValidationError::MissingTerminator { block }),
            }
        }
        checker.errors
    }
}

struct Checker<'a> {
    function: &'a Function,
    errors: Vec<ValidationError>,
    location: Location,
}

impl Checker<'_> {
    fn signature(&mut self) {
        let function = self.function;
        if function.block(function.entry).is_none() {
            self.errors.push(ValidationError::MissingEntry {
                entry: function.entry,
            });
        }
        match function.local(LocalId::RETURN) {
            None => self.errors.push(ValidationError::MissingReturnPlace),
            Some(local) if local.ty != function.return_ty => {
                self.errors.push(ValidationError::ReturnTypeMismatch {
                    expected: function.return_ty.clone(),
                    found: local.ty.clone(),
                });
            }
            Some(_) => {}
        }
        for (index, local) in function.locals.iter().enumerate() {
            if !local.ty.is_sized() {
                self.errors.push(ValidationError::UnsizedLocal {
                    local: LocalId(index as u32),
                });
            }
        }
        for (position, &local) in function.params.iter().enumerate() {
            let duplicated = function.params[..position].contains(&local);
            if function.local(local).is_none() || local == LocalId::RETURN || duplicated {
                self.errors.push(ValidationError::BadParam { local });
            }
        }
    }

    fn mismatch(&mut self, message: String) {
        self.errors.push(ValidationError::TypeMismatch {
            location: self.location,
            message,
        });
    }

    /// Type of a local, reporting it when undeclared.
    fn local_ty(&mut self, local: LocalId) -> Option<Ty> {
        match self.function.local(local) {
            Some(data) => Some(data.ty.clone()),
            None => {
                self.errors.push(ValidationError::UndeclaredLocal {
                    location: self.location,
                    local,
                });
                None
            }
        }
    }

    /// Type of an operand; `None` when it reads an undeclared local.
    fn operand_ty(&mut self, operand: &Operand) -> Option<Ty> {
        match operand {
            Operand::Local(local) => self.local_ty(*local),
            Operand::Const(constant) => {
                if let Const::Int(value, ty) = constant {
                    let ptr = self.function.pointer_width;
                    if !ty.contains(value, ptr) {
                        let bits = ptr.bits();
                        self.mismatch(format!("constant {value} does not fit in {ty} (ptr{bits})"));
                    }
                }
                Some(constant.ty())
            }
        }
    }

    /// Checks that `operand` has type `expected`.
    fn expect(&mut self, what: &str, operand: &Operand, expected: &Ty) {
        if let Some(found) = self.operand_ty(operand) {
            if found != *expected {
                self.mismatch(format!("{what} has type {found}, expected {expected}"));
            }
        }
    }

    /// Checks that both operands have the same type and returns it.
    fn same(&mut self, lhs: &Operand, rhs: &Operand) -> Option<Ty> {
        let (lhs, rhs) = (self.operand_ty(lhs), self.operand_ty(rhs));
        let (lhs, rhs) = (lhs?, rhs?);
        if lhs != rhs {
            self.mismatch(format!("operands have types {lhs} and {rhs}"));
            return None;
        }
        Some(lhs)
    }

    fn statement(&mut self, statement: &Statement) {
        match statement {
            Statement::Assign { dest, rvalue } => {
                let found = self.rvalue_ty(rvalue);
                let expected = self.local_ty(*dest);
                if let (Some(found), Some(expected)) = (found, expected) {
                    if found != expected {
                        self.mismatch(format!(
                            "value of type {found} assigned to {dest} of type {expected}"
                        ));
                    }
                }
            }
            Statement::Assert { cond } => self.expect("asserted condition", cond, &Ty::Bool),
        }
    }

    fn terminator(&mut self, terminator: &Terminator) {
        match terminator {
            Terminator::Branch { cond, .. } => self.expect("branch condition", cond, &Ty::Bool),
            Terminator::Call { args, dest, .. } => {
                for arg in args {
                    self.operand_ty(arg);
                }
                self.local_ty(*dest);
            }
            Terminator::Goto { .. } | Terminator::Return | Terminator::Panic => {}
        }
        for target in terminator.successors() {
            if self.function.block(target).is_none() {
                self.errors.push(ValidationError::UnknownBlock {
                    location: self.location,
                    target,
                });
            }
        }
    }

    /// Checks an rvalue and returns the type of its result when known.
    fn rvalue_ty(&mut self, rvalue: &Rvalue) -> Option<Ty> {
        match rvalue {
            Rvalue::Use(operand) => self.operand_ty(operand),
            Rvalue::Deref(operand) => match self.operand_ty(operand)? {
                Ty::Ref(inner) => Some(*inner),
                other => {
                    self.mismatch(format!("cannot dereference a value of type {other}"));
                    None
                }
            },
            Rvalue::Arith {
                op,
                mode,
                ty,
                lhs,
                rhs,
            } => {
                if (*op, *mode) == (ArithOp::Rem, Overflow::Saturate) {
                    self.mismatch("remainder has no saturating mode".to_owned());
                }
                self.expect("left operand", lhs, &Ty::Int(*ty));
                self.expect("right operand", rhs, &Ty::Int(*ty));
                Some(result_ty(*mode, *ty))
            }
            Rvalue::Neg { mode, ty, operand } => {
                self.expect("operand", operand, &Ty::Int(*ty));
                Some(result_ty(*mode, *ty))
            }
            Rvalue::Not(operand) => {
                let ty = self.operand_ty(operand)?;
                self.bool_or_int(ty)
            }
            Rvalue::Compare { op, lhs, rhs } => {
                if let Some(ty) = self.same(lhs, rhs) {
                    let unordered = matches!(
                        ty,
                        Ty::Unit | Ty::Opaque(_) | Ty::Ref(_) | Ty::Slice(_) | Ty::Array(..)
                    );
                    if op.is_ordering() && unordered {
                        self.mismatch(format!("ordering comparison on type {ty}"));
                    }
                }
                Some(Ty::Bool)
            }
            Rvalue::Bitwise { lhs, rhs, .. } => {
                let ty = self.same(lhs, rhs)?;
                self.bool_or_int(ty)
            }
            Rvalue::Shift {
                mode, ty, lhs, rhs, ..
            } => {
                self.expect("shifted operand", lhs, &Ty::Int(*ty));
                if let Some(amount) = self.operand_ty(rhs) {
                    if !matches!(amount, Ty::Int(_)) {
                        self.mismatch(format!("shift amount has type {amount}"));
                    }
                }
                if *mode == Overflow::Saturate {
                    self.mismatch("shifts have no saturating mode".to_owned());
                }
                Some(result_ty(*mode, *ty))
            }
            Rvalue::Cast { kind, operand } => {
                self.expect("cast operand", operand, &kind.source_ty());
                Some(kind.target_ty())
            }
            Rvalue::Len(operand) => {
                if let Some(ty) = self.operand_ty(operand) {
                    self.element_ty(&ty);
                }
                Some(Ty::Int(IntTy::USIZE))
            }
            Rvalue::Index { base, index } => {
                self.expect("index", index, &Ty::Int(IntTy::USIZE));
                let base = self.operand_ty(base)?;
                self.element_ty(&base)
            }
            Rvalue::IsVariant { operand, variant } => {
                self.payload_ty(operand, *variant);
                Some(Ty::Bool)
            }
            Rvalue::Payload { operand, variant } => self.payload_ty(operand, *variant),
        }
    }

    fn bool_or_int(&mut self, ty: Ty) -> Option<Ty> {
        if matches!(ty, Ty::Bool | Ty::Int(_)) {
            Some(ty)
        } else {
            self.mismatch(format!("operand of type {ty} is neither bool nor integer"));
            None
        }
    }

    fn element_ty(&mut self, base: &Ty) -> Option<Ty> {
        let element = base.element().cloned();
        if element.is_none() {
            self.mismatch(format!("{base} is neither an array nor a slice"));
        }
        element
    }

    fn payload_ty(&mut self, operand: &Operand, variant: crate::ty::Variant) -> Option<Ty> {
        let ty = self.operand_ty(operand)?;
        let payload = match &ty {
            Ty::Variant(variants) => variants.payload(variant),
            _ => None,
        };
        if payload.is_none() {
            self.mismatch(format!("{ty} has no variant {variant}"));
        }
        payload
    }
}

/// Result type of an integer operation on `ty` in the given mode.
fn result_ty(mode: Overflow, ty: IntTy) -> Ty {
    match mode {
        Overflow::Checked => Ty::option(Ty::Int(ty)),
        Overflow::Error | Overflow::Wrap | Overflow::Saturate => Ty::Int(ty),
    }
}
