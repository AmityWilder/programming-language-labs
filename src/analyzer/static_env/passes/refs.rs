use crate::{analyzer::static_env::DeclId, parse::ast};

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
