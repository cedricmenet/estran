//! Functions and basic blocks.

use std::fmt;

use crate::ids::{BlockId, FunctionId, LocalId};
use crate::ops::{Statement, Terminator};
use crate::ty::{PointerWidth, Ty};

/// A local variable or temporary.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Local {
    /// Type of the local.
    pub ty: Ty,
    /// Source name, when the local comes from a user variable.
    pub name: Option<String>,
}

/// A straight-line sequence of statements closed by a terminator.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct BasicBlock {
    /// The statements, in execution order.
    pub statements: Vec<Statement>,
    /// The terminator. `None` only while the block is being built;
    /// [`Function::validate`] reports it.
    pub terminator: Option<Terminator>,
}

/// A position in a function: a statement of a block, or its terminator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Location {
    /// The block.
    pub block: BlockId,
    /// Index in the block's statements; equal to their number for the
    /// terminator.
    pub statement: usize,
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}[{}]", self.block, self.statement)
    }
}

/// One function instantiation, as a control-flow graph.
///
/// Local `_0` is the return place. `params` lists the locals bound to the
/// arguments, in order.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Function {
    /// Identity of the function.
    pub id: FunctionId,
    /// Width of `usize`/`isize` on the target the function was built for.
    pub pointer_width: PointerWidth,
    /// Locals holding the arguments, in order.
    pub params: Vec<LocalId>,
    /// Type of the returned value, i.e. of `_0`.
    pub return_ty: Ty,
    /// All locals, indexed by [`LocalId`].
    pub locals: Vec<Local>,
    /// All blocks, indexed by [`BlockId`].
    pub blocks: Vec<BasicBlock>,
    /// The block where execution starts.
    pub entry: BlockId,
}

impl Function {
    /// The local with the given id, if declared.
    pub fn local(&self, id: LocalId) -> Option<&Local> {
        self.locals.get(id.index())
    }

    /// The block with the given id, if it exists.
    pub fn block(&self, id: BlockId) -> Option<&BasicBlock> {
        self.blocks.get(id.index())
    }

    /// Blocks paired with their ids, in index order.
    pub fn blocks_with_ids(&self) -> impl Iterator<Item = (BlockId, &BasicBlock)> {
        self.blocks
            .iter()
            .enumerate()
            .map(|(index, block)| (BlockId(index as u32), block))
    }
}
