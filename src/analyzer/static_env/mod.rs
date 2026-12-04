use crate::{
    analyzer::{
        static_env::{
            scope::{Item, ScopeEnvironment},
            stack::StackEnvironment,
        },
        types::{StaticTypeSize, TypeSize, TypeSizeError},
    },
    todo_types::Todo,
};

pub mod morph;
pub mod scope;
pub mod stack;

#[derive(Debug, Default)]
pub struct StaticEnvironment {
    items: ScopeEnvironment,
    rels: StackEnvironment,
}

impl StaticEnvironment {
    pub fn new() -> Self {
        Self {
            items: ScopeEnvironment::new(),
            rels: StackEnvironment::new(),
        }
    }

    pub fn get_decl(&self, id: ItemId) -> Option<(&Item, Option<&RelId>)> {
        self.items
            .get_decl(id)
            .map(|item| (item, self.rels.get_decl(id)))
    }

    pub const fn scope_env(&self) -> &ScopeEnvironment {
        &self.items
    }

    pub const fn scope_env_mut(&mut self) -> &mut ScopeEnvironment {
        &mut self.items
    }

    pub const fn stack_env(&self) -> &StackEnvironment {
        &self.rels
    }

    pub const fn stack_env_mut(&mut self) -> &mut StackEnvironment {
        &mut self.rels
    }
}

/// A unique ID for distinguishing items that may have the same identifier.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ItemId(pub(self) usize);

impl ItemId {
    pub const fn get(self) -> usize {
        self.0
    }
}

pub type TypeId = ItemId;
pub type VarId = ItemId;
pub type LabelId = ItemId;

impl std::fmt::Debug for ItemId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ItemId({:#X})", self.0)
    }
}

impl std::fmt::Display for ItemId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "item.{:#x}", self.0)
    }
}

/// A relative ID for determining the offset of an item from the runtime stack pointer.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RelId(pub(self) usize);

impl RelId {
    pub const fn get(self) -> usize {
        self.0
    }
}

impl std::fmt::Debug for RelId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RelId({:#X})", self.0)
    }
}

impl std::fmt::Display for RelId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "item{{sp+{:#x}}}", self.0)
    }
}

/// A unique ID for modules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModId(pub(self) usize);

pub type LibId = ModId;

impl std::fmt::Display for ModId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "mod.{:#x}", self.0)
    }
}

/// Like a literal, but can be more a more complex type
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConstantValue(Todo);

impl TypeSize for ConstantValue {
    fn size(&self) -> Option<Result<usize, TypeSizeError>> {
        Some(self.static_size())
    }
}
impl StaticTypeSize for ConstantValue {
    fn static_size(&self) -> Result<usize, TypeSizeError> {
        todo!("constants must be statically sized")
    }
}
