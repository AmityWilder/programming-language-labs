use crate::{exec::EnvOffset, parse::ast};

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
