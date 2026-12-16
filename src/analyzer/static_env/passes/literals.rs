use crate::{analyzer::LiteralValue, parse::ast};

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
