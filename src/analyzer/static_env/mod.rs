use crate::{
    analyzer::{
        LiteralValue,
        static_env::{
            scope::{Decl, ScopeEnvironment},
            stack::StackEnvironment,
        },
        types::{StaticTypeSize, TypeSize, TypeSizeError},
    },
    error::{CheckDiagnostics, Diagnostic},
    exec::EnvOffset,
    parse::ast,
    src_code::map::SourceMap,
    todo_types::Todo,
};
use std::collections::BTreeMap;

pub mod morph;
pub mod scope;
pub mod stack;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ModAnalyzed<T>(pub T);

impl<T: ast::HirPass> ast::HirPass for ModAnalyzed<T> {
    type ModDcl = ModId;
    type VarDcl = T::VarDcl;
    type MbrDcl = T::MbrDcl;
    type FunDcl = T::FunDcl;
    type TyDcl = T::TyDcl;
    type LblDcl = T::LblDcl;
    type VarRef = T::VarRef;
    type MbrRef = T::MbrRef;
    type FunRef = T::FunRef;
    type TyRef = T::TyRef;
    type LblRef = T::LblRef;
    type LitVal = T::LitVal;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct DeclAnalyzed<T>(pub T);

impl<T: ast::HirPass> ast::HirPass for DeclAnalyzed<T> {
    type ModDcl = T::ModDcl;
    type VarDcl = DeclId;
    type MbrDcl = DeclId;
    type FunDcl = DeclId;
    type TyDcl = DeclId;
    type LblDcl = T::LblDcl;
    type VarRef = T::VarRef;
    type MbrRef = T::MbrRef;
    type FunRef = T::FunRef;
    type TyRef = T::TyRef;
    type LblRef = T::LblRef;
    type LitVal = T::LitVal;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct RefAnalyzed<T>(pub T);

impl<T: ast::HirPass> ast::HirPass for RefAnalyzed<T> {
    type ModDcl = T::ModDcl;
    type VarDcl = T::VarDcl;
    type MbrDcl = T::MbrDcl;
    type FunDcl = T::FunDcl;
    type TyDcl = T::TyDcl;
    type LblDcl = T::LblDcl;
    type VarRef = DeclId;
    type MbrRef = DeclId;
    type FunRef = DeclId;
    type TyRef = DeclId;
    type LblRef = T::LblRef;
    type LitVal = T::LitVal;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct LblAnalyzed<T>(pub T);

impl<T: ast::HirPass> ast::HirPass for LblAnalyzed<T> {
    type ModDcl = T::ModDcl;
    type VarDcl = T::VarDcl;
    type MbrDcl = T::MbrDcl;
    type FunDcl = T::FunDcl;
    type TyDcl = T::TyDcl;
    type LblDcl = DeclId;
    type VarRef = T::VarRef;
    type MbrRef = T::MbrRef;
    type FunRef = T::FunRef;
    type TyRef = T::TyRef;
    type LblRef = DeclId;
    type LitVal = T::LitVal;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct LitAnalyzed<T>(pub T);

impl<T: ast::HirPass> ast::HirPass for LitAnalyzed<T> {
    type ModDcl = T::ModDcl;
    type VarDcl = T::VarDcl;
    type MbrDcl = T::MbrDcl;
    type FunDcl = T::FunDcl;
    type TyDcl = T::TyDcl;
    type LblDcl = T::LblDcl;
    type VarRef = T::VarRef;
    type MbrRef = T::MbrRef;
    type FunRef = T::FunRef;
    type TyRef = T::TyRef;
    type LblRef = T::LblRef;
    type LitVal = LiteralValue;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct OffsetAnalyzed<T>(pub T);

impl<T: ast::HirPass> ast::HirPass for OffsetAnalyzed<T> {
    type ModDcl = T::ModDcl;
    type VarDcl = (T::VarDcl, EnvOffset);
    type MbrDcl = (T::MbrDcl, EnvOffset);
    type FunDcl = T::FunDcl;
    type TyDcl = T::TyDcl;
    type LblDcl = T::LblDcl;
    type VarRef = (T::VarRef, EnvOffset);
    type MbrRef = (T::MbrRef, EnvOffset);
    type FunRef = T::FunRef;
    type TyRef = T::TyRef;
    type LblRef = T::LblRef;
    type LitVal = T::LitVal;
}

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

    pub fn analyze_mods<T: ast::HirPass>(
        &mut self,
        unit: ast::ProgramUnit<T>,
        source: &SourceMap,
        diagnostics: &mut Vec<Diagnostic>,
        mod_id: ModId,
        submods: &mut BTreeMap<String, ModId>,
    ) -> Result<ast::ProgramUnit<ModAnalyzed<T>>, CheckDiagnostics> {
        todo!()
    }

    pub fn analyze_decls<T: ast::HirPass>(
        &mut self,
        unit: ast::ProgramUnit<T>,
        source: &SourceMap,
        diagnostics: &mut Vec<Diagnostic>,
        mod_id: ModId,
    ) -> Result<ast::ProgramUnit<DeclAnalyzed<T>>, CheckDiagnostics> {
        todo!()
    }

    pub fn analyze_refs<T>(
        &mut self,
        unit: ast::ProgramUnit<T>,
        source: &SourceMap,
        diagnostics: &mut Vec<Diagnostic>,
        mod_id: ModId,
    ) -> Result<ast::ProgramUnit<RefAnalyzed<T>>, CheckDiagnostics>
    where
        T: ast::HirPass<VarDcl = DeclId, MbrDcl = DeclId, FunDcl = DeclId, TyDcl = DeclId>,
    {
        todo!()
    }

    pub fn analyze_labels<T: ast::HirPass>(
        &mut self,
        unit: ast::ProgramUnit<T>,
        source: &SourceMap,
        diagnostics: &mut Vec<Diagnostic>,
        mod_id: ModId,
    ) -> Result<ast::ProgramUnit<LblAnalyzed<T>>, CheckDiagnostics> {
        todo!()
    }

    pub fn analyze_literals<T: ast::HirPass>(
        &mut self,
        unit: ast::ProgramUnit<T>,
        source: &SourceMap,
        diagnostics: &mut Vec<Diagnostic>,
        mod_id: ModId,
    ) -> Result<ast::ProgramUnit<LitAnalyzed<T>>, CheckDiagnostics> {
        todo!()
    }

    pub fn analyze_offsets<T>(
        &mut self,
        unit: ast::ProgramUnit<T>,
        source: &SourceMap,
        diagnostics: &mut Vec<Diagnostic>,
        mod_id: ModId,
    ) -> Result<ast::ProgramUnit<OffsetAnalyzed<T>>, CheckDiagnostics>
    where
        T: ast::HirPass<VarRef = DeclId, MbrRef = DeclId>,
    {
        todo!()
    }

    pub fn get_decl(&self, id: DeclId) -> Option<(&Decl, Option<&RelId>)> {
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
pub struct DeclId(pub(self) usize);

impl DeclId {
    pub const fn get(self) -> usize {
        self.0
    }
}

pub type TypeId = DeclId;
pub type VarId = DeclId;
pub type LabelId = DeclId;

impl std::fmt::Debug for DeclId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DeclId({:#X})", self.0)
    }
}

impl std::fmt::Display for DeclId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "decl.{:#x}", self.0)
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
        write!(f, "decl{{sp+{:#x}}}", self.0)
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
