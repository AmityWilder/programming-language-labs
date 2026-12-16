use crate::{analyzer::static_env::DeclId, parse::ast};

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
