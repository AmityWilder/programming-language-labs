use super::mods::ModAnalyzed;
use crate::{
    analyzer::static_env::{DeclId, ModId, StaticEnvironment},
    error::{CheckDiagnostics, Diagnostic},
    parse::ast,
    src_code::{map::SourceMap, span::FileId},
    util::OrAllErrsExt,
};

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

#[derive(Debug)]
pub struct Visitor<'env, 'err, 'src> {
    env: &'env mut StaticEnvironment,
    diagnostics: &'err mut Vec<Diagnostic>,
    source: &'src SourceMap,
    mod_id: ModId,
    file: FileId,
}

impl<'env, 'err, 'src> Visitor<'env, 'err, 'src> {
    pub const fn new(
        env: &'env mut StaticEnvironment,
        diagnostics: &'err mut Vec<Diagnostic>,
        source: &'src SourceMap,
        mod_id: ModId,
        file: FileId,
    ) -> Self {
        Self {
            env,
            diagnostics,
            source,
            mod_id,
            file,
        }
    }
}

pub trait AnalyzeLabels<T> {
    type Output;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics>;
}

impl<T: ast::HirPass> AnalyzeLabels<T> for ast::ProgramUnit<T> {
    type Output = ast::ProgramUnit<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { file, decls } = self;
        debug_assert_eq!(file, visitor.file);
        decls
            .into_iter()
            .map(|decl| decl.analyze(visitor))
            .collect_or_acc_errs()
            .map(|decls| ast::ProgramUnit { file, decls })
    }
}

impl<T: ast::HirPass> AnalyzeLabels<T> for ast::Decl<T> {
    type Output = ast::Decl<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        match self {
            Self::Mod(x) => Ok(ast::Decl::Mod(x)),
            Self::On(x) => x.analyze(visitor),
            Self::Var(x) => x.analyze(visitor),
            Self::Fun(x) => x.analyze(visitor),
            Self::Type(x) => x.analyze(visitor),
            Self::Dfer(x) => x.analyze(visitor),
            Self::Stmt(x) => x.analyze(visitor),
        }
    }
}

impl<T: ast::HirPass> AnalyzeLabels<T> for ast::DeclOn<T> {
    type Output = ast::Decl<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        todo!()
    }
}

impl<T: ast::HirPass> AnalyzeLabels<T> for ast::DeclVar<T> {
    type Output = ast::DeclVar<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            kw,
            kw_span,
            binding,
            ty,
            assignment,
            semi,
        } = self;
        let binding = binding;
        Ok(ast::DeclVar {
            kw,
            kw_span,
            binding,
            ty: todo!(),
            assignment: todo!(),
            semi,
        })
    }
}

impl<T: ast::HirPass> AnalyzeLabels<T> for ast::BindingPattern<T> {
    type Output = ast::DeclVar<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { ident, id } = self;
        Ok(ast::BindingPattern { ident, id })
    }
}
