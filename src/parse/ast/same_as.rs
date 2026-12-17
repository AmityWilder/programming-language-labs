#![expect(clippy::used_underscore_items, reason = "only used recursively")]

use super::*;

// ====== STD ======

/// [`Box`] is uniquely allowed to ignore certain requirements of [`SameAs`] to enable unsized passthrough to work.
/// Its safety must therefore be reviewed manually.
// SAFETY: since the inner value of the box is transmutable, casting its pointer is safe
unsafe impl<T: ?Sized + SameAs<U>, U: ?Sized> SameAs<Box<U>> for Box<T> {
    fn _proof(self) -> Box<U> {
        self.pass()
    }
}

// SAFETY: since all elements of the slice are transmutable, so is the slice as a whole
// TODO: NEEDS REVIEW
unsafe impl<T: SameAs<U>, U> SameAs<[U]> for [T] {
    // unsized can't use `_proof` because it takes self by value
}

// SAFETY: since all elements of the vec are transmutable, so is the vec as a whole
// TODO: NEEDS REVIEW
unsafe impl<T: SameAs<U>, U> SameAs<Vec<U>> for Vec<T> {
    fn _proof(self) -> Vec<U> {
        Vec::from_iter(self.into_iter().map(T::_proof))
    }
}

// SAFETY: since the inner value of the option is transmutable,
// there must not be any niches that would make an Option unsound to transmute
// TODO: NEEDS REVIEW
unsafe impl<T: SameAs<U>, U> SameAs<Option<U>> for Option<T> {
    fn _proof(self) -> Option<U> {
        self.map(T::_proof)
    }
}

// SAFETY: since the inner value of the option is transmutable,
// there must not be any niches that would make an Option unsound to transmute
// TODO: NEEDS REVIEW
unsafe impl<const N: usize, T: SameAs<U>, U> SameAs<[U; N]> for [T; N] {
    fn _proof(self) -> [U; N] {
        self.map(T::_proof)
    }
}

// ====== AST ======

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<Binary<U>> for Binary<T>
where
    Expr<T>: SameAs<Expr<U>>,
{
    fn _proof(self) -> Binary<U> {
        let Self {
            lhs,
            op,
            op_span,
            rhs,
        } = self;
        Binary {
            lhs: lhs._proof(),
            op,
            op_span,
            rhs: rhs._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<Unary<U>> for Unary<T>
where
    Expr<T>: SameAs<Expr<U>>,
{
    fn _proof(self) -> Unary<U> {
        let Self {
            op,
            op_span,
            operand,
            side,
        } = self;
        Unary {
            op,
            op_span,
            operand: operand._proof(),
            side,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<Conversion<U>> for Conversion<T>
where
    Expr<T>: SameAs<Expr<U>>,
    TypeExpr<T>: SameAs<TypeExpr<U>>,
{
    fn _proof(self) -> Conversion<U> {
        let Self {
            value,
            op,
            op_span,
            target,
        } = self;
        Conversion {
            value: value._proof(),
            op,
            op_span,
            target: target._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<Subscript<U>> for Subscript<T>
where
    Expr<T>: SameAs<Expr<U>>,
{
    fn _proof(self) -> Subscript<U> {
        let Self {
            arr,
            open,
            index,
            close,
        } = self;
        Subscript {
            arr: arr._proof(),
            open,
            index: index._proof(),
            close,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<FnCall<U>> for FnCall<T>
where
    Expr<T>: SameAs<Expr<U>>,
{
    fn _proof(self) -> FnCall<U> {
        let Self {
            fun,
            open,
            args,
            close,
        } = self;
        FnCall {
            fun: fun._proof(),
            open,
            args: args._proof(),
            close,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<Grouping<U>> for Grouping<T>
where
    Expr<T>: SameAs<Expr<U>>,
{
    fn _proof(self) -> Grouping<U> {
        let Self { open, expr, close } = self;
        Grouping {
            open,
            expr: expr._proof(),
            close,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<Sequence<U>> for Sequence<T>
where
    Expr<T>: SameAs<Expr<U>>,
{
    fn _proof(self) -> Sequence<U> {
        let Self { open, items, close } = self;
        Sequence {
            open,
            items: items._proof(),
            close,
        }
    }
}

// SAFETY: every field is concrete except for TyDcl, which is required to be the same type in both forms
unsafe impl<T: HirPass, U: HirPass<TyDcl = T::TyDcl>> SameAs<TypeParam<U>> for TypeParam<T> {
    fn _proof(self) -> TypeParam<U> {
        let Self { ident, id } = self;
        TypeParam { ident, id }
    }
}

// SAFETY: each variant of GenericParam is indpendently required to satisfy the contract.
// since none of them change, the enum disciminant must also be identical. TODO: NEEDS REVIEW
unsafe impl<T: HirPass, U: HirPass> SameAs<GenericParam<U>> for GenericParam<T>
where
    TypeParam<T>: SameAs<TypeParam<U>>,
{
    fn _proof(self) -> GenericParam<U> {
        match self {
            Self::Type(x) => GenericParam::Type(x._proof()),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<GenericParams<U>> for GenericParams<T>
where
    GenericParam<T>: SameAs<GenericParam<U>>,
{
    fn _proof(self) -> GenericParams<U> {
        let Self { open, list, close } = self;
        GenericParams {
            open,
            list: list._proof(),
            close,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<GenericArgs<U>> for GenericArgs<T>
where
    TypeExpr<T>: SameAs<TypeExpr<U>>,
{
    fn _proof(self) -> GenericArgs<U> {
        let Self { open, list, close } = self;
        GenericArgs {
            open,
            list: list._proof(),
            close,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<TypeBoundClause<U>> for TypeBoundClause<T>
where
    TypeExpr<T>: SameAs<TypeExpr<U>>,
    TypeBound<T>: SameAs<TypeBound<U>>,
{
    fn _proof(self) -> TypeBoundClause<U> {
        let Self { ty, colon, bound } = self;
        TypeBoundClause {
            ty: ty._proof(),
            colon,
            bound: bound._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<IffClause<U>> for IffClause<T>
where
    TypeBoundClause<T>: SameAs<TypeBoundClause<U>>,
{
    fn _proof(self) -> IffClause<U> {
        let Self { iff, bounds } = self;
        IffClause {
            iff,
            bounds: bounds._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass<TyRef = T::TyRef>> SameAs<TypeInstance<U>> for TypeInstance<T>
where
    GenericArgs<T>: SameAs<GenericArgs<U>>,
{
    fn _proof(self) -> TypeInstance<U> {
        let Self { name, args } = self;
        TypeInstance {
            name,
            args: args._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<FallType<U>> for FallType<T>
where
    TypeExpr<T>: SameAs<TypeExpr<U>>,
{
    fn _proof(self) -> FallType<U> {
        let Self {
            then_ty,
            pipe,
            ty,
            ty_span,
        } = self;
        FallType {
            then_ty: then_ty._proof(),
            pipe,
            ty,
            ty_span,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<RefType<U>> for RefType<T>
where
    TypeExpr<T>: SameAs<TypeExpr<U>>,
{
    fn _proof(self) -> RefType<U> {
        let Self { sym, ty } = self;
        RefType {
            sym,
            ty: ty._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<ArrCount<U>> for ArrCount<T>
where
    Expr<T>: SameAs<Expr<U>>,
{
    fn _proof(self) -> ArrCount<U> {
        let Self { semi, count } = self;
        ArrCount {
            semi,
            count: count._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<ViewType<U>> for ViewType<T>
where
    TypeExpr<T>: SameAs<TypeExpr<U>>,
    ArrCount<T>: SameAs<ArrCount<U>>,
{
    fn _proof(self) -> ViewType<U> {
        let Self {
            open,
            item,
            count,
            close,
        } = self;
        ViewType {
            open,
            item: item._proof(),
            count: count._proof(),
            close,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<GroupedType<U>> for GroupedType<T>
where
    TypeExpr<T>: SameAs<TypeExpr<U>>,
{
    fn _proof(self) -> GroupedType<U> {
        let Self { open, inner, close } = self;
        GroupedType {
            open,
            inner: inner._proof(),
            close,
        }
    }
}

// SAFETY: each variant of AssocTypeSource is indpendently required to satisfy the contract.
// since none of them change, the enum disciminant must also be identical. TODO: NEEDS REVIEW
unsafe impl<T: HirPass, U: HirPass<TyRef = T::TyRef>> SameAs<AssocTypeSource<U>>
    for AssocTypeSource<T>
where
    GroupedType<T>: SameAs<GroupedType<U>>,
{
    fn _proof(self) -> AssocTypeSource<U> {
        match self {
            Self::Simple(x) => AssocTypeSource::Simple(x._proof()),
            Self::Grouped(x) => AssocTypeSource::Grouped(x._proof()),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<AssocType<U>> for AssocType<T>
where
    AssocTypeSource<T>: SameAs<AssocTypeSource<U>>,
    TypeInstance<T>: SameAs<TypeInstance<U>>,
{
    fn _proof(self) -> AssocType<U> {
        let Self { base, sep, assoc } = self;
        AssocType {
            base: base._proof(),
            sep,
            assoc: assoc._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<FunRet<U>> for FunRet<T>
where
    TypeExpr<T>: SameAs<TypeExpr<U>>,
{
    fn _proof(self) -> FunRet<U> {
        let Self { arrow, ty } = self;
        FunRet {
            arrow,
            ty: ty._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<FunType<U>> for FunType<T>
where
    TypeExpr<T>: SameAs<TypeExpr<U>>,
    FunRet<T>: SameAs<FunRet<U>>,
{
    fn _proof(self) -> FunType<U> {
        let Self {
            kw,
            open,
            params,
            close,
            ret,
        } = self;
        FunType {
            kw,
            open,
            params: params._proof(),
            close,
            ret: ret._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<OpaqueType<U>> for OpaqueType<T>
where
    TypeBound<T>: SameAs<TypeBound<U>>,
{
    fn _proof(self) -> OpaqueType<U> {
        let Self { colon, bound } = self;
        OpaqueType {
            colon,
            bound: bound._proof(),
        }
    }
}

// SAFETY: each variant of TypeExpr is indpendently required to satisfy the contract.
// since none of them change, the enum disciminant must also be identical. TODO: NEEDS REVIEW
unsafe impl<
    T: HirPass,
    U: HirPass<
            VarDcl = T::VarDcl,
            MbrDcl = T::MbrDcl,
            FunDcl = T::FunDcl,
            TyDcl = T::TyDcl,
            LblDcl = T::LblDcl,
            VarRef = T::VarRef,
            MbrRef = T::MbrRef,
            FunRef = T::FunRef,
            TyRef = T::TyRef,
            LblRef = T::LblRef,
            LitVal = T::LitVal,
        >,
> SameAs<TypeExpr<U>> for TypeExpr<T>
{
    fn _proof(self) -> TypeExpr<U> {
        match self {
            Self::Group(x) => TypeExpr::Group(x._proof()),
            Self::Primitive(x) => TypeExpr::Primitive(x),
            Self::Instance(x) => TypeExpr::Instance(x._proof()),
            Self::Fallible(x) => TypeExpr::Fallible(x._proof()),
            Self::Ref(x) => TypeExpr::Ref(x._proof()),
            Self::View(x) => TypeExpr::View(x._proof()),
            Self::Assoc(x) => TypeExpr::Assoc(x._proof()),
            Self::FunPtr(x) => TypeExpr::FunPtr(x._proof()),
            Self::Opaque(x) => TypeExpr::Opaque(x._proof()),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<ComboBound<U>> for ComboBound<T>
where
    TypeBound<T>: SameAs<TypeBound<U>>,
{
    fn _proof(self) -> ComboBound<U> {
        let Self {
            lhs,
            sep,
            sep_span,
            rhs,
        } = self;
        ComboBound {
            lhs: lhs._proof(),
            sep,
            sep_span,
            rhs: rhs._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<NegativeBound<U>> for NegativeBound<T>
where
    TypeBound<T>: SameAs<TypeBound<U>>,
{
    fn _proof(self) -> NegativeBound<U> {
        let Self { sym: not, rhs } = self;
        NegativeBound {
            sym: not,
            rhs: rhs._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<ExactTypeBound<U>> for ExactTypeBound<T>
where
    TypeExpr<T>: SameAs<TypeExpr<U>>,
{
    fn _proof(self) -> ExactTypeBound<U> {
        let Self { kw, ty } = self;
        ExactTypeBound {
            kw,
            ty: ty._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<ColonBound<U>> for ColonBound<T>
where
    TypeBound<T>: SameAs<TypeBound<U>>,
{
    fn _proof(self) -> ColonBound<U> {
        let Self { colon, bound } = self;
        ColonBound {
            colon,
            bound: bound._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<MemberBound<U>> for MemberBound<T>
where
    ColonBound<T>: SameAs<ColonBound<U>>,
{
    fn _proof(self) -> MemberBound<U> {
        let Self { kw, member, req } = self;
        MemberBound {
            kw,
            member,
            req: req._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<OverloadBound<U>> for OverloadBound<T> {
    fn _proof(self) -> OverloadBound<U> {
        let Self { _marker } = self;
        OverloadBound {
            _marker: std::marker::PhantomData,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass<VarDcl = T::VarDcl>> SameAs<ExprBound<U>> for ExprBound<T>
where
    Expr<T>: SameAs<Expr<U>>,
{
    fn _proof(self) -> ExprBound<U> {
        let Self {
            kw,
            name,
            id,
            colon,
            expr,
        } = self;
        ExprBound {
            kw,
            name,
            id,
            colon,
            expr: expr._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass<VarDcl = T::VarDcl>> SameAs<GroupedBound<U>> for GroupedBound<T>
where
    TypeBound<T>: SameAs<TypeBound<U>>,
{
    fn _proof(self) -> GroupedBound<U> {
        let Self { open, inner, close } = self;
        GroupedBound {
            open,
            inner: inner._proof(),
            close,
        }
    }
}

// SAFETY: each variant's constitutents are indpendently required to satisfy the contract.
// since none of them change, the enum disciminant must also be identical. TODO: NEEDS REVIEW
unsafe impl<
    T: HirPass,
    U: HirPass<
            VarDcl = T::VarDcl,
            MbrDcl = T::MbrDcl,
            FunDcl = T::FunDcl,
            TyDcl = T::TyDcl,
            LblDcl = T::LblDcl,
            VarRef = T::VarRef,
            MbrRef = T::MbrRef,
            FunRef = T::FunRef,
            TyRef = T::TyRef,
            LblRef = T::LblRef,
            LitVal = T::LitVal,
        >,
> SameAs<TypeBound<U>> for TypeBound<T>
{
    fn _proof(self) -> TypeBound<U> {
        match self {
            Self::Combo(x) => TypeBound::Combo(x._proof()),
            Self::Not(x) => TypeBound::Not(x._proof()),
            Self::Exact(x) => TypeBound::Exact(x._proof()),
            Self::Has(x) => TypeBound::Has(x._proof()),
            Self::Shape(x) => TypeBound::Shape(x._proof()),
            Self::Supports(x) => TypeBound::Supports(x._proof()),
            Self::Satisfies(x) => TypeBound::Satisfies(x._proof()),
            Self::Group(x) => TypeBound::Group(x._proof()),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass<LitVal = T::LitVal>> SameAs<Literal<U>> for Literal<T> {
    fn _proof(self) -> Literal<U> {
        let Self { kind, span, val } = self;
        Literal { kind, span, val }
    }
}

// SAFETY: every field is concrete except for T, which fulfills SameAs through reflexivity.
unsafe impl<T> SameAs<Member<T>> for Member<T> {
    fn _proof(self) -> Member<T> {
        self
    }
}

// SAFETY: every field is concrete except for T, which fulfills SameAs through reflexivity.
unsafe impl<T> SameAs<Variable<T>> for Variable<T> {
    fn _proof(self) -> Variable<T> {
        self
    }
}

// SAFETY: each variant indpendently required to satisfy the contract.
// since none of them change, the enum disciminant must also be identical. TODO: NEEDS REVIEW
unsafe impl<
    T: HirPass,
    U: HirPass<
            VarDcl = T::VarDcl,
            MbrDcl = T::MbrDcl,
            FunDcl = T::FunDcl,
            TyDcl = T::TyDcl,
            LblDcl = T::LblDcl,
            VarRef = T::VarRef,
            MbrRef = T::MbrRef,
            FunRef = T::FunRef,
            TyRef = T::TyRef,
            LblRef = T::LblRef,
            LitVal = T::LitVal,
        >,
> SameAs<BlockExpr<U>> for BlockExpr<T>
{
    fn _proof(self) -> BlockExpr<U> {
        match self {
            Self::If(x) => BlockExpr::If(x._proof()),
            Self::Pick(x) => BlockExpr::Pick(x._proof()),
            Self::Loop(x) => BlockExpr::Loop(x._proof()),
            Self::Block(x) => BlockExpr::Block(x._proof()),
        }
    }
}

// SAFETY: each variant indpendently required to satisfy the contract.
// since none of them change, the enum disciminant must also be identical. TODO: NEEDS REVIEW
unsafe impl<
    T: HirPass,
    U: HirPass<
            VarDcl = T::VarDcl,
            MbrDcl = T::MbrDcl,
            FunDcl = T::FunDcl,
            TyDcl = T::TyDcl,
            LblDcl = T::LblDcl,
            VarRef = T::VarRef,
            MbrRef = T::MbrRef,
            FunRef = T::FunRef,
            TyRef = T::TyRef,
            LblRef = T::LblRef,
            LitVal = T::LitVal,
        >,
> SameAs<Expr<U>> for Expr<T>
{
    fn _proof(self) -> Expr<U> {
        match self {
            Self::Block(x) => Expr::Block(x._proof()),
            Self::Binary(x) => Expr::Binary(x._proof()),
            Self::Unary(x) => Expr::Unary(x._proof()),
            Self::Conversion(x) => Expr::Conversion(x._proof()),
            Self::Index(x) => Expr::Index(x._proof()),
            Self::Call(x) => Expr::Call(x._proof()),
            Self::Literal(x) => Expr::Literal(x._proof()),
            Self::Sequence(x) => Expr::Sequence(x._proof()),
            Self::Directive(x) => Expr::Directive(x),
            Self::Member(x) => Expr::Member(x._proof()),
            Self::Variable(x) => Expr::Variable(x._proof()),
            Self::Grouping(x) => Expr::Grouping(x._proof()),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<OrStmt<U>> for OrStmt<T>
where
    BlockExpr<T>: SameAs<BlockExpr<U>>,
{
    fn _proof(self) -> OrStmt<U> {
        let Self { kw, body } = self;
        OrStmt {
            kw,
            body: body._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<IfStmt<U>> for IfStmt<T>
where
    Expr<T>: SameAs<Expr<U>>,
    BlockStmt<T>: SameAs<BlockStmt<U>>,
    OrStmt<T>: SameAs<OrStmt<U>>,
{
    fn _proof(self) -> IfStmt<U> {
        let Self { kw, pred, then, or } = self;
        IfStmt {
            kw,
            pred: pred._proof(),
            then: then._proof(),
            or: or._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<PickDefaultBinding<U>> for PickDefaultBinding<T>
where
    BindingPattern<T>: SameAs<BindingPattern<U>>,
{
    fn _proof(self) -> PickDefaultBinding<U> {
        let Self { name, arrow } = self;
        PickDefaultBinding {
            name: name._proof(),
            arrow,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<PickPatternDefault<U>> for PickPatternDefault<T>
where
    PickDefaultBinding<T>: SameAs<PickDefaultBinding<U>>,
{
    fn _proof(self) -> PickPatternDefault<U> {
        let Self { kw, bind } = self;
        PickPatternDefault {
            kw,
            bind: bind._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<OrPattern<U>> for OrPattern<T>
where
    PickPatternValue<T>: SameAs<PickPatternValue<U>>,
{
    fn _proof(self) -> OrPattern<U> {
        let Self { options, arrow } = self;
        OrPattern {
            options: options._proof(),
            arrow,
        }
    }
}

// SAFETY: each variant indpendently required to satisfy the contract.
// since none of them change, the enum disciminant must also be identical. TODO: NEEDS REVIEW
unsafe impl<T: HirPass, U: HirPass<VarRef = T::VarRef>> SameAs<PickPatternValue<U>>
    for PickPatternValue<T>
where
    Literal<T>: SameAs<Literal<U>>,
{
    fn _proof(self) -> PickPatternValue<U> {
        match self {
            Self::Constant(x) => PickPatternValue::Constant(x._proof()),
            Self::Literal(x) => PickPatternValue::Literal(x._proof()),
        }
    }
}

// SAFETY: each variant indpendently required to satisfy the contract.
// since none of them change, the enum disciminant must also be identical. TODO: NEEDS REVIEW
unsafe impl<T: HirPass, U: HirPass> SameAs<PickPattern<U>> for PickPattern<T>
where
    OrPattern<T>: SameAs<OrPattern<U>>,
    PickPatternDefault<T>: SameAs<PickPatternDefault<U>>,
{
    fn _proof(self) -> PickPattern<U> {
        match self {
            Self::Values(x) => PickPattern::Values(x._proof()),
            Self::Default(x) => PickPattern::Default(x._proof()),
        }
    }
}

// SAFETY: every field is itself required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<PickArm<U>> for PickArm<T>
where
    PickPattern<T>: SameAs<PickPattern<U>>,
    BlockExpr<T>: SameAs<BlockExpr<U>>,
{
    fn _proof(self) -> PickArm<U> {
        let Self { pattern, then } = self;
        PickArm {
            pattern: pattern._proof(),
            then: then._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<PickStmt<U>> for PickStmt<T>
where
    Expr<T>: SameAs<Expr<U>>,
    PickArm<T>: SameAs<PickArm<U>>,
{
    fn _proof(self) -> PickStmt<U> {
        let Self {
            kw,
            expr,
            open,
            arms,
            close,
        } = self;
        PickStmt {
            kw,
            expr: expr._proof(),
            open,
            arms: arms._proof(),
            close,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<DferParam<U>> for DferParam<T>
where
    BindingPattern<T>: SameAs<BindingPattern<U>>,
{
    fn _proof(self) -> DferParam<U> {
        let Self { open, param, close } = self;
        DferParam {
            open,
            param: param._proof(),
            close,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<DeclDfer<U>> for DeclDfer<T>
where
    DferParam<T>: SameAs<DferParam<U>>,
    BlockStmt<T>: SameAs<BlockStmt<U>>,
{
    fn _proof(self) -> DeclDfer<U> {
        let Self { kw, param, on_pop } = self;
        DeclDfer {
            kw,
            param: param._proof(),
            on_pop: on_pop._proof(),
        }
    }
}

// SAFETY: each variant indpendently required to satisfy the contract.
// since none of them change, the enum disciminant must also be identical. TODO: NEEDS REVIEW
unsafe impl<T: HirPass, U: HirPass<VarRef = T::VarRef>> SameAs<LoopKind<U>> for LoopKind<T>
where
    Expr<T>: SameAs<Expr<U>>,
    BindingPattern<T>: SameAs<BindingPattern<U>>,
{
    fn _proof(self) -> LoopKind<U> {
        match self {
            Self::Loop => LoopKind::Loop,
            Self::Cord => LoopKind::Cord,
            Self::Rep { pred } => LoopKind::Rep {
                pred: pred._proof(),
            },
            Self::For { bind, in_kw, iter } => LoopKind::For {
                bind: bind._proof(),
                in_kw,
                iter: iter._proof(),
            },
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<LoopBlock<U>> for LoopBlock<T>
where
    ScopeLabel<T>: SameAs<ScopeLabel<U>>,
    LoopKind<T>: SameAs<LoopKind<U>>,
    BlockStmt<T>: SameAs<BlockStmt<U>>,
{
    fn _proof(self) -> LoopBlock<U> {
        let Self {
            label,
            kw,
            kind,
            block,
        } = self;
        LoopBlock {
            label: label._proof(),
            kw,
            kind: kind._proof(),
            block: block._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<FailStmt<U>> for FailStmt<T>
where
    Expr<T>: SameAs<Expr<U>>,
{
    fn _proof(self) -> FailStmt<U> {
        let Self { kw, value, semi } = self;
        FailStmt {
            kw,
            value: value._proof(),
            semi,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<GiveStmt<U>> for GiveStmt<T>
where
    Expr<T>: SameAs<Expr<U>>,
{
    fn _proof(self) -> GiveStmt<U> {
        let Self { kw, value, semi } = self;
        GiveStmt {
            kw,
            value: value._proof(),
            semi,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<EmitStmt<U>> for EmitStmt<T>
where
    Expr<T>: SameAs<Expr<U>>,
{
    fn _proof(self) -> EmitStmt<U> {
        let Self { kw, value, semi } = self;
        EmitStmt {
            kw,
            value: value._proof(),
            semi,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass<LblRef = T::LblRef>> SameAs<DoneStmt<U>> for DoneStmt<T>
where
    Expr<T>: SameAs<Expr<U>>,
{
    fn _proof(self) -> DoneStmt<U> {
        let Self {
            kw,
            label,
            value,
            semi,
        } = self;
        DoneStmt {
            kw,
            label,
            value: value._proof(),
            semi,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass<LblRef = T::LblRef>> SameAs<SkipStmt<U>> for SkipStmt<T> {
    fn _proof(self) -> SkipStmt<U> {
        let Self {
            kw,
            kw_span,
            label,
            semi,
        } = self;
        SkipStmt {
            kw,
            kw_span,
            label,
            semi,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<BlockStmt<U>> for BlockStmt<T>
where
    Decl<T>: SameAs<Decl<U>>,
    Expr<T>: SameAs<Expr<U>>,
{
    fn _proof(self) -> BlockStmt<U> {
        let Self {
            open,
            body,
            out,
            close,
        } = self;
        BlockStmt {
            open,
            body: body._proof(),
            out: out._proof(),
            close,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<ExprStmt<U>> for ExprStmt<T>
where
    Expr<T>: SameAs<Expr<U>>,
{
    fn _proof(self) -> ExprStmt<U> {
        let Self { expr, semi } = self;
        ExprStmt {
            expr: expr._proof(),
            semi,
        }
    }
}

// SAFETY: each variant indpendently required to satisfy the contract.
// since none of them change, the enum disciminant must also be identical. TODO: NEEDS REVIEW
unsafe impl<
    T: HirPass,
    U: HirPass<
            VarDcl = T::VarDcl,
            MbrDcl = T::MbrDcl,
            FunDcl = T::FunDcl,
            TyDcl = T::TyDcl,
            LblDcl = T::LblDcl,
            VarRef = T::VarRef,
            MbrRef = T::MbrRef,
            FunRef = T::FunRef,
            TyRef = T::TyRef,
            LblRef = T::LblRef,
            LitVal = T::LitVal,
        >,
> SameAs<Stmt<U>> for Stmt<T>
{
    fn _proof(self) -> Stmt<U> {
        match self {
            Self::Expr(x) => Stmt::Expr(x._proof()),
            Self::If(x) => Stmt::If(x._proof()),
            Self::Pick(x) => Stmt::Pick(x._proof()),
            Self::Loop(x) => Stmt::Loop(x._proof()),
            Self::Fail(x) => Stmt::Fail(x._proof()),
            Self::Give(x) => Stmt::Give(x._proof()),
            Self::Emit(x) => Stmt::Emit(x._proof()),
            Self::Done(x) => Stmt::Done(x._proof()),
            Self::Skip(x) => Stmt::Skip(x._proof()),
            Self::Block(x) => Stmt::Block(x._proof()),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<Program<U>> for Program<T>
where
    Decl<T>: SameAs<Decl<U>>,
{
    fn _proof(self) -> Program<U> {
        let Self { units } = self;
        Program {
            units: units._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<ProgramUnit<U>> for ProgramUnit<T>
where
    Decl<T>: SameAs<Decl<U>>,
{
    fn _proof(self) -> ProgramUnit<U> {
        let Self { file, decls } = self;
        ProgramUnit {
            file,
            decls: decls._proof(),
        }
    }
}

// SAFETY: each variant indpendently required to satisfy the contract.
// since none of them change, the enum disciminant must also be identical. TODO: NEEDS REVIEW
unsafe impl<
    T: HirPass,
    U: HirPass<
            VarDcl = T::VarDcl,
            MbrDcl = T::MbrDcl,
            FunDcl = T::FunDcl,
            TyDcl = T::TyDcl,
            LblDcl = T::LblDcl,
            VarRef = T::VarRef,
            MbrRef = T::MbrRef,
            FunRef = T::FunRef,
            TyRef = T::TyRef,
            LblRef = T::LblRef,
            LitVal = T::LitVal,
        >,
> SameAs<Decl<U>> for Decl<T>
{
    fn _proof(self) -> Decl<U> {
        match self {
            Self::Mod(x) => Decl::Mod(x),
            Self::On(x) => Decl::On(x._proof()),
            Self::Var(x) => Decl::Var(x._proof()),
            Self::Fun(x) => Decl::Fun(x._proof()),
            Self::Type(x) => Decl::Type(x._proof()),
            Self::Dfer(x) => Decl::Dfer(x._proof()),
            Self::Stmt(x) => Decl::Stmt(x._proof()),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<DeclOn<U>> for DeclOn<T>
where
    GenericParams<T>: SameAs<GenericParams<U>>,
    TypeExpr<T>: SameAs<TypeExpr<U>>,
    IffClause<T>: SameAs<IffClause<U>>,
    BlockStmt<T>: SameAs<BlockStmt<U>>,
{
    fn _proof(self) -> DeclOn<U> {
        let Self {
            kw,
            params,
            ty,
            iff,
            body,
        } = self;
        DeclOn {
            kw,
            params: params._proof(),
            ty: ty._proof(),
            iff: iff._proof(),
            body: body._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<DeclVar<U>> for DeclVar<T>
where
    BindingPattern<T>: SameAs<BindingPattern<U>>,
    TypeAnnotation<T>: SameAs<TypeAnnotation<U>>,
    Assignment<T>: SameAs<Assignment<U>>,
{
    fn _proof(self) -> DeclVar<U> {
        let Self {
            kw,
            kw_span,
            binding,
            ty,
            assignment,
            semi,
        } = self;
        DeclVar {
            kw,
            kw_span,
            binding: binding._proof(),
            ty: ty._proof(),
            assignment: assignment._proof(),
            semi,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass<VarDcl = T::VarDcl>> SameAs<FnParam<U>> for FnParam<T>
where
    TypeAnnotation<T>: SameAs<TypeAnnotation<U>>,
{
    fn _proof(self) -> FnParam<U> {
        let Self { name, id, ty } = self;
        FnParam {
            name,
            id,
            ty: ty._proof(),
        }
    }
}

// SAFETY: every field is concrete except for T, which fulfills SameAs through reflexivity.
unsafe impl<T> SameAs<SelfParam<T>> for SelfParam<T> {
    fn _proof(self) -> SelfParam<T> {
        self
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass<FunDcl = T::FunDcl, VarDcl = T::VarDcl>> SameAs<FnSignature<U>>
    for FnSignature<T>
where
    GenericParams<T>: SameAs<GenericParams<U>>,
    FnParam<T>: SameAs<FnParam<U>>,
    FunRet<T>: SameAs<FunRet<U>>,
    IffClause<T>: SameAs<IffClause<U>>,
{
    fn _proof(self) -> FnSignature<U> {
        let Self {
            kw,
            name,
            id,
            generics,
            open,
            self_param,
            params,
            close,
            ret,
            iff,
        } = self;
        FnSignature {
            kw,
            name,
            id,
            generics: generics._proof(),
            open,
            self_param,
            params: params._proof(),
            close,
            ret: ret._proof(),
            iff: iff._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<DeclFun<U>> for DeclFun<T>
where
    FnSignature<T>: SameAs<FnSignature<U>>,
    FunBody<T>: SameAs<FunBody<U>>,
{
    fn _proof(self) -> DeclFun<U> {
        let Self { head, body } = self;
        DeclFun {
            head: head._proof(),
            body: body._proof(),
        }
    }
}

// SAFETY: each variant indpendently required to satisfy the contract.
// since none of them change, the enum disciminant must also be identical. TODO: NEEDS REVIEW
unsafe impl<
    T: HirPass,
    U: HirPass<
            VarDcl = T::VarDcl,
            MbrDcl = T::MbrDcl,
            FunDcl = T::FunDcl,
            TyDcl = T::TyDcl,
            LblDcl = T::LblDcl,
            VarRef = T::VarRef,
            MbrRef = T::MbrRef,
            FunRef = T::FunRef,
            TyRef = T::TyRef,
            LblRef = T::LblRef,
            LitVal = T::LitVal,
        >,
> SameAs<FunBody<U>> for FunBody<T>
{
    fn _proof(self) -> FunBody<U> {
        match self {
            Self::Declare(x) => FunBody::Declare(x),
            Self::Define(x) => FunBody::Define(x._proof()),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass<VarDcl = T::VarDcl>> SameAs<BindingPattern<U>>
    for BindingPattern<T>
{
    fn _proof(self) -> BindingPattern<U> {
        let Self { ident, id } = self;
        BindingPattern { ident, id }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<TypeAnnotation<U>> for TypeAnnotation<T>
where
    TypeExpr<T>: SameAs<TypeExpr<U>>,
{
    fn _proof(self) -> TypeAnnotation<U> {
        let Self { colon, ty } = self;
        TypeAnnotation {
            colon,
            ty: ty._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<Assignment<U>> for Assignment<T>
where
    Expr<T>: SameAs<Expr<U>>,
{
    fn _proof(self) -> Assignment<U> {
        let Self { op, expr } = self;
        Assignment {
            op,
            expr: expr._proof(),
        }
    }
}

// SAFETY: every field is concrete except for T, which fulfills SameAs through reflexivity.
unsafe impl<T> SameAs<Label<T>> for Label<T> {
    fn _proof(self) -> Label<T> {
        self
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass<LblDcl = T::LblDcl>> SameAs<ScopeLabel<U>> for ScopeLabel<T> {
    fn _proof(self) -> ScopeLabel<U> {
        let Self { label, colon } = self;
        ScopeLabel {
            label: label._proof(),
            colon,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass<TyDcl = T::TyDcl>> SameAs<DeclRec<U>> for DeclRec<T>
where
    GenericParams<T>: SameAs<GenericParams<U>>,
    FieldSet<T>: SameAs<FieldSet<U>>,
{
    fn _proof(self) -> DeclRec<U> {
        let Self {
            kw,
            name,
            id,
            generics,
            body,
        } = self;
        DeclRec {
            kw,
            name,
            id,
            generics: generics._proof(),
            body: body._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass<MbrDcl = T::MbrDcl>> SameAs<Field<U>> for Field<T>
where
    TypeAnnotation<T>: SameAs<TypeAnnotation<U>>,
{
    fn _proof(self) -> Field<U> {
        let Self { name, id, ty } = self;
        Field {
            name,
            id,
            ty: ty._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<FieldSet<U>> for FieldSet<T>
where
    Field<T>: SameAs<Field<U>>,
{
    fn _proof(self) -> FieldSet<U> {
        let Self {
            open,
            fields,
            close,
        } = self;
        FieldSet {
            open,
            fields: fields._proof(),
            close,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<CatDisc<U>> for CatDisc<T>
where
    Assignment<T>: SameAs<Assignment<U>>,
{
    fn _proof(self) -> CatDisc<U> {
        let Self { name, val } = self;
        CatDisc {
            name,
            val: val._proof(),
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass> SameAs<CatDiscSet<U>> for CatDiscSet<T>
where
    CatDisc<T>: SameAs<CatDisc<U>>,
{
    fn _proof(self) -> CatDiscSet<U> {
        let Self { open, items, close } = self;
        CatDiscSet {
            open,
            items: items._proof(),
            close,
        }
    }
}

// SAFETY: every field is concrete except for those which are themselves required to satisfy the contract.
unsafe impl<T: HirPass, U: HirPass<TyDcl = T::TyDcl>> SameAs<DeclCat<U>> for DeclCat<T>
where
    CatDiscSet<T>: SameAs<CatDiscSet<U>>,
{
    fn _proof(self) -> DeclCat<U> {
        let Self {
            kw,
            name,
            id,
            discriminants,
        } = self;
        DeclCat {
            kw,
            name,
            id,
            discriminants: discriminants._proof(),
        }
    }
}

// SAFETY: each variant indpendently required to satisfy the contract.
// since none of them change, the enum disciminant must also be identical. TODO: NEEDS REVIEW
unsafe impl<
    T: HirPass,
    U: HirPass<
            VarDcl = T::VarDcl,
            MbrDcl = T::MbrDcl,
            FunDcl = T::FunDcl,
            TyDcl = T::TyDcl,
            LblDcl = T::LblDcl,
            VarRef = T::VarRef,
            MbrRef = T::MbrRef,
            FunRef = T::FunRef,
            TyRef = T::TyRef,
            LblRef = T::LblRef,
            LitVal = T::LitVal,
        >,
> SameAs<DeclType<U>> for DeclType<T>
{
    fn _proof(self) -> DeclType<U> {
        match self {
            Self::Rec(x) => DeclType::Rec(x._proof()),
            Self::Cat(x) => DeclType::Cat(x._proof()),
        }
    }
}
