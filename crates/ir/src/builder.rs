//! Incremental construction of functions, mostly for tests and front ends.

use crate::function::{BasicBlock, Function, Local};
use crate::ids::{BlockId, FunctionId, LocalId};
use crate::ops::{Operand, Rvalue, Statement, Terminator};
use crate::ty::{PointerWidth, Ty};

/// Builds a [`Function`] block by block.
///
/// The builder creates the return place `_0` and an entry block `bb0`, and
/// targets 64-bit pointers unless [`FunctionBuilder::pointer_width`] says
/// otherwise.
/// It does not check anything: call [`Function::validate`] on the result.
/// Methods taking a [`BlockId`] panic if the block was not created by this
/// builder.
#[derive(Debug, Clone)]
pub struct FunctionBuilder {
    function: Function,
}

impl FunctionBuilder {
    /// Starts a function with the given identity and return type.
    pub fn new(id: impl Into<FunctionId>, return_ty: Ty) -> Self {
        FunctionBuilder {
            function: Function {
                id: id.into(),
                pointer_width: PointerWidth::W64,
                params: Vec::new(),
                return_ty: return_ty.clone(),
                locals: vec![Local {
                    ty: return_ty,
                    name: None,
                }],
                blocks: vec![BasicBlock::default()],
                entry: BlockId(0),
            },
        }
    }

    /// Sets the width of `usize`/`isize` on the target (64 bits by default).
    pub fn pointer_width(&mut self, width: PointerWidth) -> &mut Self {
        self.function.pointer_width = width;
        self
    }

    /// The return place, `_0`.
    pub fn return_place(&self) -> LocalId {
        LocalId::RETURN
    }

    /// The entry block, `bb0`.
    pub fn entry(&self) -> BlockId {
        self.function.entry
    }

    /// Declares the next parameter.
    pub fn param(&mut self, name: &str, ty: Ty) -> LocalId {
        let id = self.push_local(ty, Some(name.to_owned()));
        self.function.params.push(id);
        id
    }

    /// Declares an anonymous temporary.
    pub fn local(&mut self, ty: Ty) -> LocalId {
        self.push_local(ty, None)
    }

    /// Declares a local that carries a source name.
    pub fn named_local(&mut self, name: &str, ty: Ty) -> LocalId {
        self.push_local(ty, Some(name.to_owned()))
    }

    /// Creates a new, empty block.
    pub fn block(&mut self) -> BlockId {
        let id = BlockId(self.function.blocks.len() as u32);
        self.function.blocks.push(BasicBlock::default());
        id
    }

    /// Appends a statement to `block`.
    pub fn statement(&mut self, block: BlockId, statement: Statement) {
        self.function.blocks[block.index()]
            .statements
            .push(statement);
    }

    /// Appends `dest = rvalue` to `block`.
    pub fn assign(&mut self, block: BlockId, dest: LocalId, rvalue: Rvalue) {
        self.statement(block, Statement::Assign { dest, rvalue });
    }

    /// Appends `assert(cond)` to `block`.
    pub fn assert(&mut self, block: BlockId, cond: impl Into<Operand>) {
        self.statement(block, Statement::Assert { cond: cond.into() });
    }

    /// Sets the terminator of `block`, replacing any previous one.
    pub fn terminate(&mut self, block: BlockId, terminator: Terminator) {
        self.function.blocks[block.index()].terminator = Some(terminator);
    }

    /// Terminates `block` with a jump to `target`.
    pub fn goto(&mut self, block: BlockId, target: BlockId) {
        self.terminate(block, Terminator::Goto { target });
    }

    /// Terminates `block` with a two-way branch.
    pub fn branch(
        &mut self,
        block: BlockId,
        cond: impl Into<Operand>,
        then_block: BlockId,
        else_block: BlockId,
    ) {
        self.terminate(
            block,
            Terminator::Branch {
                cond: cond.into(),
                then_block,
                else_block,
            },
        );
    }

    /// Terminates `block` with a call that resumes at `next`.
    pub fn call(
        &mut self,
        block: BlockId,
        dest: LocalId,
        callee: impl Into<FunctionId>,
        args: impl IntoIterator<Item = Operand>,
        next: BlockId,
    ) {
        self.terminate(
            block,
            Terminator::Call {
                callee: callee.into(),
                args: args.into_iter().collect(),
                dest,
                next,
            },
        );
    }

    /// Terminates `block` with a return.
    pub fn ret(&mut self, block: BlockId) {
        self.terminate(block, Terminator::Return);
    }

    /// Terminates `block` with a panic.
    pub fn panic(&mut self, block: BlockId) {
        self.terminate(block, Terminator::Panic);
    }

    /// The function built so far.
    pub fn finish(self) -> Function {
        self.function
    }

    fn push_local(&mut self, ty: Ty, name: Option<String>) -> LocalId {
        let id = LocalId(self.function.locals.len() as u32);
        self.function.locals.push(Local { ty, name });
        id
    }
}
