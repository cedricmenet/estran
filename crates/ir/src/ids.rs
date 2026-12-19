//! Identifiers of functions, locals and blocks.

use std::fmt;

use crate::ty::Ty;

/// Identity of a function: its path and concrete type arguments.
///
/// Generic functions are analysed once per instantiation, so two
/// instantiations of the same path are two different functions.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FunctionId {
    /// Path of the function, e.g. `examples::generic_sum`.
    pub path: String,
    /// Concrete type arguments of this instantiation.
    pub type_args: Vec<Ty>,
}

impl FunctionId {
    /// A non-generic function.
    pub fn new(path: impl Into<String>) -> Self {
        FunctionId {
            path: path.into(),
            type_args: Vec::new(),
        }
    }

    /// An instantiation of a generic function.
    pub fn generic(path: impl Into<String>, type_args: impl IntoIterator<Item = Ty>) -> Self {
        FunctionId {
            path: path.into(),
            type_args: type_args.into_iter().collect(),
        }
    }
}

impl From<&str> for FunctionId {
    fn from(path: &str) -> Self {
        FunctionId::new(path)
    }
}

impl fmt::Display for FunctionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.path)?;
        if let Some((first, rest)) = self.type_args.split_first() {
            write!(f, "::<{first}")?;
            for ty in rest {
                write!(f, ", {ty}")?;
            }
            f.write_str(">")?;
        }
        Ok(())
    }
}

/// Index of a local in [`Function::locals`](crate::Function::locals).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LocalId(pub u32);

impl LocalId {
    /// The return place, `_0`.
    pub const RETURN: LocalId = LocalId(0);

    /// Position in the list of locals.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl fmt::Display for LocalId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "_{}", self.0)
    }
}

/// Index of a block in [`Function::blocks`](crate::Function::blocks).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockId(pub u32);

impl BlockId {
    /// Position in the list of blocks.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl fmt::Display for BlockId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "bb{}", self.0)
    }
}
