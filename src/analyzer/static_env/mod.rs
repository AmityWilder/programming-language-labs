use crate::{
    analyzer::{
        static_env::{
            scope::{Decl, ScopeEnvironment},
            stack::StackEnvironment,
        },
        types::{StaticTypeSize, TypeSize, TypeSizeError},
    },
    error::{CheckDiagnostics, Diagnostic},
    needs_review,
    parse::ast::{self, Passthrough},
    src_code::map::SourceMap,
    todo_types::Todo,
};
use std::collections::BTreeMap;

pub mod morph;
pub mod passes;
pub mod scope;
pub mod stack;

use passes::{
    decls::DeclAnalyzed, labels::LblAnalyzed, literals::LitAnalyzed, mods::ModAnalyzed,
    offsets::OffsetAnalyzed, refs::RefAnalyzed,
};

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
        needs_review!(Ok(ast::ProgramUnit {
            file: unit.file,
            decls: unit.decls.into_iter().map(Passthrough::pass).collect()
        }))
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
