//! Type Intermediate Representation

// TODO: leaving the spans out of the HIR has proven to be a huge mistake.

#![deny(
    clippy::rest_pat_in_fully_bound_structs,
    clippy::rest_pattern_accessible_field,
    unused_variables,
    reason = "need to be aware of when the structure changes"
)]

use crate::{
    analyzer::{
        scope::visitor::{HirPass, TreeWalk, Visitor, Walkable},
        static_env::{ItemId, LabelId, ModId, TypeId, VarId, scope::ItemKind},
        types::bounds::Combinator,
    },
    error::CheckDiagnostics,
    lex::token::{Operator, punc::OpSide},
    needs_review,
    parse::ast::{self, AstNode},
    src_code::span::{FileId, RelSpan, uspan},
    types::{byte, flpt, sint, text, uint},
};
use std::collections::VecDeque;

fn convert_iter<U, A: IntoIterator<Item: Into<U>>, B: FromIterator<U>>(vec: A) -> B {
    vec.into_iter().map(Into::into).collect::<B>()
}

#[derive(Debug)]
pub struct UnlinkedPass;

impl HirPass for UnlinkedPass {
    type ModDcl = UnlinkedMod;

    type ItemDcl = UnlinkedDecl;
    type ItemRef = UnlinkedVar;

    type VarDcl = UnlinkedDecl;
    type VarRef = UnlinkedVar;

    type TypeRef = UnlinkedTypename;

    type LabelDcl = UnlinkedLabel;
    type LabelRef = UnlinkedLabel;

    type Literal = UnlinkedLiteral;
}

#[derive(Debug)]
pub struct FinalPass;

impl HirPass for FinalPass {
    type ModDcl = LinkedMod;

    type ItemDcl = LinkedDecl;
    type ItemRef = LinkedVar;

    type VarDcl = LinkedDecl;
    type VarRef = LinkedVar;

    type TypeRef = LinkedTypename;

    type LabelDcl = LinkedLabel;
    type LabelRef = LinkedLabel;

    type Literal = LinkedLiteral;
}

pub struct HirUnit<S: HirPass> {
    pub file: FileId,
    pub decls: Box<[Decl<S>]>,
}

impl<V, S: HirPass> TreeWalk<V, S> for HirUnit<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = HirUnit<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { file, decls } = self;
        visitor.clear_scopes();
        let decls = decls.walk(visitor);
        Ok(HirUnit {
            file,
            decls: decls?,
        })
    }
}

impl From<ast::ProgramUnit> for HirUnit<UnlinkedPass> {
    fn from(ast::ProgramUnit { file, decls }: ast::ProgramUnit) -> Self {
        Self {
            file,
            decls: convert_iter(decls),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum PrimitiveType {
    #[default]
    None,
    Nevr,
    Fail,
    Bool,
    Byte,
    Uint,
    Sint,
    Flpt,
    Char,
    Text,
}

impl From<ast::TypenameKeyword> for PrimitiveType {
    fn from(value: ast::TypenameKeyword) -> Self {
        match value {
            ast::TypenameKeyword::None => Self::None,
            ast::TypenameKeyword::Nevr => Self::Nevr,
            ast::TypenameKeyword::Fail => Self::Fail,
            ast::TypenameKeyword::Bool => Self::Bool,
            ast::TypenameKeyword::Byte => Self::Byte,
            ast::TypenameKeyword::Uint => Self::Uint,
            ast::TypenameKeyword::Sint => Self::Sint,
            ast::TypenameKeyword::Flpt => Self::Flpt,
            ast::TypenameKeyword::Char => Self::Char,
            ast::TypenameKeyword::Text => Self::Text,
        }
    }
}

impl From<ast::PrimitiveType> for PrimitiveType {
    fn from(ast::PrimitiveType { ty, span: _ }: ast::PrimitiveType) -> Self {
        ty.into()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Hash, Default)]
pub struct Primitive {
    pub kind: PrimitiveType,
    pub span: RelSpan,
}

impl AstNode for Primitive {
    fn span(&self) -> RelSpan {
        self.span
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for Primitive
where
    V: ?Sized + Visitor<S>,
{
    type Output = Self;

    fn walk(self, _visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        Ok(self)
    }
}

impl From<ast::PrimitiveType> for Primitive {
    fn from(ast::PrimitiveType { ty, span }: ast::PrimitiveType) -> Self {
        Self {
            kind: ty.into(),
            span,
        }
    }
}

pub type UnlinkedTypename = UnlinkedVar;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkedTypename {
    pub ident: RelSpan,
    pub id: TypeId,
}

impl AstNode for LinkedTypename {
    fn span(&self) -> RelSpan {
        self.ident
    }
}

#[derive(Debug)]
pub enum GenericParam<S: HirPass> {
    Type(S::ItemDcl),
}

impl<S: HirPass> AstNode for GenericParam<S> {
    fn span_start(&self) -> uspan {
        match self {
            Self::Type(x) => x.span_start(),
        }
    }

    fn span_end(&self) -> uspan {
        match self {
            Self::Type(x) => x.span_end(),
        }
    }

    fn span(&self) -> RelSpan {
        match self {
            Self::Type(x) => x.span(),
        }
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for GenericParam<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = GenericParam<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        match self {
            Self::Type(x) => visitor.visit_item_dcl(x).map(GenericParam::Type),
        }
    }
}

impl From<ast::GenericParam> for GenericParam<UnlinkedPass> {
    fn from(value: ast::GenericParam) -> Self {
        match value {
            ast::GenericParam::Type(ident) => Self::Type(UnlinkedDecl {
                kind: ItemKind::TypeParam,
                ident,
            }),
        }
    }
}

#[derive(Debug, Walkable)]
pub struct GenericParams<S: HirPass>(pub Box<[GenericParam<S>]>);

impl From<ast::GenericParams> for GenericParams<UnlinkedPass> {
    fn from(value: ast::GenericParams) -> Self {
        Self(convert_iter(value.list))
    }
}

#[derive(Debug)]
pub struct GenericArgs<S: HirPass> {
    /// `<`
    pub open: RelSpan,
    pub list: Box<[TypeExpr<S>]>,
    /// `>`
    pub close: RelSpan,
}

impl<S: HirPass> AstNode for GenericArgs<S> {
    fn span_start(&self) -> uspan {
        self.open.start
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for GenericArgs<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = GenericArgs<V::Output>;
    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { open, list, close } = self;
        let list = list.walk(visitor);
        Ok(GenericArgs {
            open,
            list: list?,
            close,
        })
    }
}

impl From<ast::GenericArgs> for GenericArgs<UnlinkedPass> {
    fn from(ast::GenericArgs { open, list, close }: ast::GenericArgs) -> Self {
        Self {
            open,
            list: convert_iter(list),
            close,
        }
    }
}

#[derive(Debug)]
pub struct TypeInstance<S: HirPass> {
    pub name: S::TypeRef,
    pub args: Option<GenericArgs<S>>,
}

impl<S: HirPass> AstNode for TypeInstance<S> {
    fn span_start(&self) -> uspan {
        self.name.span_start()
    }

    fn span_end(&self) -> uspan {
        if let Some(args) = &self.args {
            args.span_end()
        } else {
            self.name.span_end()
        }
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for TypeInstance<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = TypeInstance<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { name, args } = self;
        let name = visitor.visit_type_ref(name);
        let args = args.walk(visitor);
        Ok(TypeInstance {
            name: name?,
            args: args?,
        })
    }
}

impl From<ast::TypeInstance> for TypeInstance<UnlinkedPass> {
    fn from(ast::TypeInstance { name, args }: ast::TypeInstance) -> Self {
        Self {
            name: name.into(),
            args: args.map(Into::into),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum OrType {
    #[default]
    None,
    Fail,
    Nevr,
}

impl From<ast::OrTypeKeyword> for OrType {
    fn from(value: ast::OrTypeKeyword) -> Self {
        match value {
            ast::OrTypeKeyword::None => Self::None,
            ast::OrTypeKeyword::Nevr => Self::Nevr,
            ast::OrTypeKeyword::Fail => Self::Fail,
        }
    }
}

/// Fallible Type
#[derive(Debug)]
pub struct FallType<S: HirPass> {
    pub then_ty: TypeExpr<S>,
    pub ty: OrType,
    pub ty_span: RelSpan,
}

impl<S: HirPass> AstNode for FallType<S> {
    fn span_start(&self) -> uspan {
        self.then_ty.span_start()
    }

    fn span_end(&self) -> uspan {
        self.ty_span.span_end()
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for FallType<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = FallType<V::Output>;
    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            then_ty,
            ty,
            ty_span,
        } = self;
        let then_ty = then_ty.walk(visitor);
        Ok(FallType {
            then_ty: then_ty?,
            ty,
            ty_span,
        })
    }
}

impl From<ast::FallType> for FallType<UnlinkedPass> {
    fn from(
        ast::FallType {
            then_ty,
            pipe: _,
            ty,
            ty_span,
        }: ast::FallType,
    ) -> Self {
        Self {
            then_ty: (*then_ty).into(),
            ty: ty.into(),
            ty_span,
        }
    }
}

#[derive(Debug)]
pub struct RefType<S: HirPass> {
    /// `@`
    pub sym: RelSpan,
    // TBD: reference mutability?
    pub ty: TypeExpr<S>,
}

impl<S: HirPass> AstNode for RefType<S> {
    fn span_start(&self) -> uspan {
        self.sym.span_start()
    }

    fn span_end(&self) -> uspan {
        self.ty.span_end()
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for RefType<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = RefType<V::Output>;
    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { sym, ty } = self;
        let ty = ty.walk(visitor);
        Ok(RefType { sym, ty: ty? })
    }
}

impl From<ast::RefType> for RefType<UnlinkedPass> {
    fn from(ast::RefType { sym, ty }: ast::RefType) -> Self {
        Self {
            sym,
            ty: (*ty).into(),
        }
    }
}

#[derive(Debug)]
pub struct ViewType<S: HirPass> {
    /// `[`
    pub open: RelSpan,
    pub item: TypeExpr<S>,
    pub count: Option<Expr<S>>,
    /// `]`
    pub close: RelSpan,
}

impl<S: HirPass> AstNode for ViewType<S> {
    fn span_start(&self) -> uspan {
        self.open.start
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for ViewType<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = ViewType<V::Output>;
    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            open,
            item,
            count,
            close,
        } = self;
        let item = item.walk(visitor);
        let count = count.walk(visitor);
        Ok(ViewType {
            open,
            item: item?,
            count: count?,
            close,
        })
    }
}

impl From<ast::ViewType> for ViewType<UnlinkedPass> {
    fn from(
        ast::ViewType {
            open,
            item,
            count,
            close,
        }: ast::ViewType,
    ) -> Self {
        Self {
            open,
            item: (*item).into(),
            count: count.map(|ast::ArrCount { semi: _, count }| count.into()),
            close,
        }
    }
}

#[derive(Debug)]
pub enum AssocTypeSource<S: HirPass> {
    Simple(S::TypeRef),
    Grouped(TypeExpr<S>),
}

impl<S: HirPass> AstNode for AssocTypeSource<S> {
    fn span_start(&self) -> uspan {
        match self {
            Self::Simple(x) => x.span_start(),
            Self::Grouped(x) => x.span_start(),
        }
    }

    fn span_end(&self) -> uspan {
        match self {
            Self::Simple(x) => x.span_end(),
            Self::Grouped(x) => x.span_end(),
        }
    }

    fn span(&self) -> RelSpan {
        match self {
            Self::Simple(x) => x.span(),
            Self::Grouped(x) => x.span(),
        }
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for AssocTypeSource<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = AssocTypeSource<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        match self {
            Self::Simple(x) => visitor.visit_type_ref(x).map(AssocTypeSource::Simple),
            Self::Grouped(x) => x.walk(visitor).map(AssocTypeSource::Grouped),
        }
    }
}

impl From<ast::AssocTypeSource> for AssocTypeSource<UnlinkedPass> {
    fn from(value: ast::AssocTypeSource) -> Self {
        match value {
            ast::AssocTypeSource::Simple(inner) => Self::Simple(inner.into()),
            ast::AssocTypeSource::Grouped(inner) => Self::Grouped(inner.inner.into()),
        }
    }
}

#[derive(Debug, Walkable)]
pub struct AssocType<S: HirPass> {
    pub base: AssocTypeSource<S>,
    pub assoc: TypeInstance<S>,
}

impl<S: HirPass> AstNode for AssocType<S> {
    fn span_start(&self) -> uspan {
        self.base.span_start()
    }

    fn span_end(&self) -> uspan {
        self.assoc.span_end()
    }
}

impl From<ast::AssocType> for AssocType<UnlinkedPass> {
    fn from(
        ast::AssocType {
            base,
            sep: _,
            assoc,
        }: ast::AssocType,
    ) -> Self {
        Self {
            base: base.into(),
            assoc: assoc.into(),
        }
    }
}

#[derive(Debug)]
pub struct FunType<S: HirPass> {
    /// `fun`
    pub kw: RelSpan,
    /// `(`
    pub open: RelSpan,
    pub params: Box<[TypeExpr<S>]>,
    /// `)`
    pub close: RelSpan,
    pub ret: Option<Box<TypeExpr<S>>>,
}

impl<S: HirPass> AstNode for FunType<S> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        if let Some(ret) = self.ret.as_deref() {
            ret.span_end()
        } else {
            self.close.end
        }
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for FunType<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = FunType<V::Output>;
    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            kw,
            open,
            params,
            close,
            ret,
        } = self;
        let params = params.walk(visitor);
        let ret = ret.walk(visitor);
        Ok(FunType {
            kw,
            open,
            params: params?,
            close,
            ret: ret?,
        })
    }
}

impl From<ast::FunType> for FunType<UnlinkedPass> {
    fn from(
        ast::FunType {
            kw,
            open,
            params,
            close,
            ret,
        }: ast::FunType,
    ) -> Self {
        Self {
            kw,
            open,
            params: convert_iter(params),
            close,
            ret: ret.map(|ast::FunRet { arrow: _, ty }| Box::new(ty.into())),
        }
    }
}

#[derive(Debug)]
pub struct OpaqueType<S: HirPass> {
    pub sym: RelSpan,
    pub bound: TypeBound<S>,
}

impl<S: HirPass> AstNode for OpaqueType<S> {
    fn span_start(&self) -> uspan {
        self.sym.start
    }

    fn span_end(&self) -> uspan {
        self.bound.span_end()
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for OpaqueType<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = OpaqueType<V::Output>;
    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { sym, bound } = self;
        let bound = bound.walk(visitor);
        Ok(OpaqueType { sym, bound: bound? })
    }
}

impl From<ast::OpaqueType> for OpaqueType<UnlinkedPass> {
    fn from(ast::OpaqueType { colon: sym, bound }: ast::OpaqueType) -> Self {
        Self {
            sym,
            bound: bound.into(),
        }
    }
}

/// All/Any/One
#[derive(Debug)]
pub struct ComboBound<S: HirPass> {
    pub cmb: Combinator,
    pub bounds: Box<[TypeBound<S>]>,
}

impl<S: HirPass> AstNode for ComboBound<S> {
    fn span_start(&self) -> uspan {
        self.bounds
            .first()
            .expect("ComboBound should have at least 2 elements")
            .span_start()
    }

    fn span_end(&self) -> uspan {
        self.bounds
            .last()
            .expect("ComboBound should have at least 2 elements")
            .span_end()
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for ComboBound<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = ComboBound<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { cmb, bounds } = self;
        let bounds = bounds.walk(visitor);
        Ok(ComboBound {
            cmb,
            bounds: bounds?,
        })
    }
}

impl From<ast::ComboBound> for ComboBound<UnlinkedPass> {
    fn from(
        ast::ComboBound {
            lhs,
            sep,
            sep_span: _,
            rhs,
        }: ast::ComboBound,
    ) -> Self {
        // TODO: chain?
        Self {
            cmb: sep,
            bounds: Box::from([lhs, rhs].map(Into::into)),
        }
    }
}

/// Not
#[derive(Debug)]
pub struct NegativeBound<S: HirPass> {
    pub sym: RelSpan,
    pub bound: TypeBound<S>,
}

impl<S: HirPass> AstNode for NegativeBound<S> {
    fn span_start(&self) -> uspan {
        self.sym.start
    }

    fn span_end(&self) -> uspan {
        self.bound.span_end()
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for NegativeBound<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = NegativeBound<V::Output>;
    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { sym, bound } = self;
        let bound = bound.walk(visitor);
        Ok(NegativeBound { sym, bound: bound? })
    }
}

impl From<ast::NegativeBound> for NegativeBound<UnlinkedPass> {
    fn from(ast::NegativeBound { not: sym, rhs }: ast::NegativeBound) -> Self {
        Self {
            sym,
            bound: rhs.into(),
        }
    }
}

/// Only
#[derive(Debug)]
pub struct ExactTypeBound<S: HirPass> {
    /// `only`
    pub kw: RelSpan,
    pub ty: TypeExpr<S>,
}

impl<S: HirPass> AstNode for ExactTypeBound<S> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.ty.span_end()
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for ExactTypeBound<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = ExactTypeBound<V::Output>;
    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { kw, ty } = self;
        let ty = ty.walk(visitor);
        Ok(ExactTypeBound { kw, ty: ty? })
    }
}

impl From<ast::ExactTypeBound> for ExactTypeBound<UnlinkedPass> {
    fn from(ast::ExactTypeBound { kw, ty }: ast::ExactTypeBound) -> Self {
        Self { kw, ty: ty.into() }
    }
}

/// Has
#[derive(Debug)]
pub struct MemberBound<S: HirPass> {
    /// `has`
    pub kw: RelSpan,
    /// Identifier
    // TBD: should this be an ID at any point before monomorphization?
    pub member: RelSpan,
    pub req: Option<TypeBound<S>>,
}

impl<S: HirPass> AstNode for MemberBound<S> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        if let Some(req) = &self.req {
            req.span_end()
        } else {
            self.member.end
        }
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for MemberBound<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = MemberBound<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { kw, member, req } = self;
        let req = req.walk(visitor);
        Ok(MemberBound {
            kw,
            member,
            req: req?,
        })
    }
}

impl From<ast::MemberBound> for MemberBound<UnlinkedPass> {
    fn from(ast::MemberBound { kw, member, req }: ast::MemberBound) -> Self {
        Self {
            kw,
            member,
            req: req.map(|ast::ColonBound { colon: _, bound }| bound.into()),
        }
    }
}

/// Shape
#[derive(Debug, Walkable)]
pub struct ShapeBound<S: HirPass>(pub FunType<S>);

impl<S: HirPass> AstNode for ShapeBound<S> {
    fn span_start(&self) -> uspan {
        self.0.span_start()
    }

    fn span_end(&self) -> uspan {
        self.0.span_end()
    }

    fn span(&self) -> RelSpan {
        self.0.span()
    }
}

impl From<ast::FunType> for ShapeBound<UnlinkedPass> {
    fn from(value: ast::FunType) -> Self {
        Self(value.into())
    }
}

/// Supports
#[derive(Debug, Walkable)]
pub struct OverloadBound {
    // TODO
}

impl AstNode for OverloadBound {
    fn span_start(&self) -> uspan {
        todo!()
    }

    fn span_end(&self) -> uspan {
        todo!()
    }

    fn span(&self) -> RelSpan {
        todo!()
    }
}

impl From<ast::OverloadBound> for OverloadBound {
    fn from(ast::OverloadBound {}: ast::OverloadBound) -> Self {
        Self {}
    }
}

/// Satisfies
#[derive(Debug)]
pub struct ExprBound<S: HirPass> {
    /// `for`
    pub kw: RelSpan,
    // TBD: should this be a special ID since it never actually appears in the program?
    pub param: S::VarDcl,
    pub expr: Expr<S>,
}

impl<S: HirPass> AstNode for ExprBound<S> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.expr.span_end()
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for ExprBound<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = ExprBound<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        visitor.with_layer(|visitor| {
            let Self { kw, param, expr } = self;
            let param = visitor.visit_var_dcl(param);
            let expr = expr.walk(visitor);
            Ok(ExprBound {
                kw,
                param: param?,
                expr: expr?,
            })
        })
    }
}

impl From<ast::ExprBound> for ExprBound<UnlinkedPass> {
    fn from(
        ast::ExprBound {
            kw,
            name,
            colon: _,
            expr,
        }: ast::ExprBound,
    ) -> Self {
        Self {
            kw,
            param: UnlinkedDecl {
                kind: ItemKind::BoundParam,
                ident: name,
            },
            expr: expr.into(),
        }
    }
}

#[derive(Debug, Walkable)]
pub enum TypeBound<S: HirPass> {
    Combo(ComboBound<S>),
    Not(Box<NegativeBound<S>>),
    Exact(ExactTypeBound<S>),
    Has(Box<MemberBound<S>>),
    Shape(ShapeBound<S>),
    Supports(Box<OverloadBound>),
    Satisfies(Box<ExprBound<S>>),
}

impl<S: HirPass> AstNode for TypeBound<S> {
    fn span_start(&self) -> uspan {
        match self {
            Self::Combo(x) => x.span_start(),
            Self::Not(x) => x.span_start(),
            Self::Exact(x) => x.span_start(),
            Self::Has(x) => x.span_start(),
            Self::Shape(x) => x.span_start(),
            Self::Supports(x) => x.span_start(),
            Self::Satisfies(x) => x.span_start(),
        }
    }

    fn span_end(&self) -> uspan {
        match self {
            Self::Combo(x) => x.span_end(),
            Self::Not(x) => x.span_end(),
            Self::Exact(x) => x.span_end(),
            Self::Has(x) => x.span_end(),
            Self::Shape(x) => x.span_end(),
            Self::Supports(x) => x.span_end(),
            Self::Satisfies(x) => x.span_end(),
        }
    }

    fn span(&self) -> RelSpan {
        match self {
            Self::Combo(x) => x.span(),
            Self::Not(x) => x.span(),
            Self::Exact(x) => x.span(),
            Self::Has(x) => x.span(),
            Self::Shape(x) => x.span(),
            Self::Supports(x) => x.span(),
            Self::Satisfies(x) => x.span(),
        }
    }
}

impl From<ast::TypeBound> for TypeBound<UnlinkedPass> {
    fn from(value: ast::TypeBound) -> Self {
        match value {
            ast::TypeBound::Combo(inner) => Self::Combo((*inner).into()),
            ast::TypeBound::Not(inner) => Self::Not(Box::new((*inner).into())),
            ast::TypeBound::Exact(inner) => Self::Exact((*inner).into()),
            ast::TypeBound::Has(inner) => Self::Has(Box::new((*inner).into())),
            ast::TypeBound::Shape(inner) => Self::Shape((*inner).into()),
            ast::TypeBound::Supports(inner) => Self::Supports(Box::new((*inner).into())),
            ast::TypeBound::Satisfies(inner) => Self::Satisfies(Box::new((*inner).into())),
            ast::TypeBound::Group(ast::GroupedBound {
                open: _,
                inner,
                close: _,
            }) => inner.into(),
        }
    }
}

#[derive(Debug, Walkable)]
pub enum TypeExpr<S: HirPass> {
    Primitive(Primitive),
    Instance(TypeInstance<S>),
    Fallible(Box<FallType<S>>),
    Ref(Box<RefType<S>>),
    View(Box<ViewType<S>>),
    Assoc(Box<AssocType<S>>),
    FunPtr(FunType<S>),
    Opaque(Box<OpaqueType<S>>),
}

impl<S: HirPass> AstNode for TypeExpr<S> {
    fn span_start(&self) -> uspan {
        match self {
            Self::Primitive(x) => x.span_start(),
            Self::Instance(x) => x.span_start(),
            Self::Fallible(x) => x.span_start(),
            Self::Ref(x) => x.span_start(),
            Self::View(x) => x.span_start(),
            Self::Assoc(x) => x.span_start(),
            Self::FunPtr(x) => x.span_start(),
            Self::Opaque(x) => x.span_start(),
        }
    }

    fn span_end(&self) -> uspan {
        match self {
            Self::Primitive(x) => x.span_end(),
            Self::Instance(x) => x.span_end(),
            Self::Fallible(x) => x.span_end(),
            Self::Ref(x) => x.span_end(),
            Self::View(x) => x.span_end(),
            Self::Assoc(x) => x.span_end(),
            Self::FunPtr(x) => x.span_end(),
            Self::Opaque(x) => x.span_end(),
        }
    }

    fn span(&self) -> RelSpan {
        match self {
            Self::Primitive(x) => x.span(),
            Self::Instance(x) => x.span(),
            Self::Fallible(x) => x.span(),
            Self::Ref(x) => x.span(),
            Self::View(x) => x.span(),
            Self::Assoc(x) => x.span(),
            Self::FunPtr(x) => x.span(),
            Self::Opaque(x) => x.span(),
        }
    }
}

impl From<ast::TypeExpr> for TypeExpr<UnlinkedPass> {
    fn from(value: ast::TypeExpr) -> Self {
        match value {
            ast::TypeExpr::Group(inner) => inner.inner.into(),
            ast::TypeExpr::Primitive(inner) => Self::Primitive(inner.into()),
            ast::TypeExpr::Instance(inner) => Self::Instance(inner.into()),
            ast::TypeExpr::Fallible(inner) => Self::Fallible(Box::new(inner.into())),
            ast::TypeExpr::Ref(inner) => Self::Ref(Box::new(inner.into())),
            ast::TypeExpr::View(inner) => Self::View(Box::new(inner.into())),
            ast::TypeExpr::Assoc(inner) => Self::Assoc(Box::new((*inner).into())),
            ast::TypeExpr::FunPtr(inner) => Self::FunPtr(inner.into()),
            ast::TypeExpr::Opaque(inner) => Self::Opaque(Box::new(inner.into())),
        }
    }
}

impl From<ast::TypeAnnotation> for TypeExpr<UnlinkedPass> {
    fn from(ast::TypeAnnotation { colon: _, ty }: ast::TypeAnnotation) -> Self {
        ty.into()
    }
}

#[derive(Debug)]
pub struct BindingPattern<S: HirPass> {
    pub var: S::VarDcl,
}

impl<V, S: HirPass> TreeWalk<V, S> for BindingPattern<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = BindingPattern<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { var } = self;
        let var = visitor.visit_var_dcl(var);
        Ok(BindingPattern { var: var? })
    }
}

#[derive(Debug)]
pub enum PickPattern<S: HirPass> {
    Values(OrPattern<S>),
    Default {
        kw: RelSpan,
        bind: Option<S::VarDcl>,
    },
}

impl<V, S: HirPass> TreeWalk<V, S> for PickPattern<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = PickPattern<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        match self {
            Self::Values(x) => x.walk(visitor).map(PickPattern::Values),
            Self::Default { kw, bind } => bind
                .map(|x| visitor.visit_var_dcl(x))
                .transpose()
                .map(|bind| PickPattern::Default { kw, bind }),
        }
    }
}

impl From<ast::PickPattern> for PickPattern<UnlinkedPass> {
    fn from(value: ast::PickPattern) -> Self {
        match value {
            ast::PickPattern::Values(x) => Self::Values(x.into()),
            ast::PickPattern::Default(ast::PickPatternDefault { kw, bind }) => Self::Default {
                kw,
                bind: bind.map(
                    |ast::PickDefaultBinding {
                         name: ast::BindingPattern { ident },
                         arrow: _,
                     }| UnlinkedDecl {
                        kind: ItemKind::PickDefault,
                        ident,
                    },
                ),
            },
        }
    }
}

#[derive(Debug)]
pub struct OrPattern<S: HirPass> {
    /// Must have at least 2 elements, and they cannot contain a default pattern
    pub options: Vec<PickPatternValue<S>>,
}

impl<V, S: HirPass> TreeWalk<V, S> for OrPattern<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = OrPattern<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { options } = self;
        let options = options
            .into_iter()
            .map(|option| option.walk(visitor))
            .collect::<Result<Vec<_>, _>>();
        Ok(OrPattern { options: options? })
    }
}

impl From<ast::OrPattern> for OrPattern<UnlinkedPass> {
    fn from(ast::OrPattern { options, arrow: _ }: ast::OrPattern) -> Self {
        Self {
            options: options.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug)]
pub enum PickPatternValue<S: HirPass> {
    Constant(S::ItemRef),
    Literal(S::Literal),
}

impl<V, S: HirPass> TreeWalk<V, S> for PickPatternValue<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = PickPatternValue<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        match self {
            Self::Constant(x) => visitor.visit_item_ref(x).map(PickPatternValue::Constant),
            Self::Literal(x) => visitor.visit_literal(x).map(PickPatternValue::Literal),
        }
    }
}

impl From<ast::PickPatternValue> for PickPatternValue<UnlinkedPass> {
    fn from(value: ast::PickPatternValue) -> Self {
        match value {
            ast::PickPatternValue::Constant(x) => Self::Constant(x.into()),
            ast::PickPatternValue::Literal(x) => Self::Literal(x.into()),
        }
    }
}

#[derive(Debug, Walkable)]
pub enum Decl<S: HirPass> {
    Mod(DeclMod<S>),
    On(DeclOn<S>),
    Fun(DeclFun<S>),
    Rec(DeclRec<S>),
    Cat(DeclCat<S>),
    Uni(DeclUni<S>),
    Let(DeclLet<S>),
    Pvt(DeclPvt<S>),
    Dfer(DeclDfer<S>),
    Stmt(Stmt<S>),
}

impl From<ast::Decl> for Decl<UnlinkedPass> {
    fn from(value: ast::Decl) -> Self {
        match value {
            ast::Decl::Mod(inner) => Self::Mod(inner.into()),
            ast::Decl::On(inner) => Self::On(inner.into()),
            ast::Decl::Var(ast::DeclVar {
                kw,
                kw_span: _,
                binding,
                ty,
                assignment,
                semi: _,
            }) => {
                let ast::BindingPattern { ident } = binding;
                let ty = ty.map(Into::into);
                let init = assignment.map(Into::into);
                match kw {
                    ast::VarKeyword::Let => Self::Let(DeclLet {
                        id: UnlinkedDecl {
                            kind: ItemKind::Var,
                            ident,
                        },
                        ty,
                        init,
                    }),
                    ast::VarKeyword::Uni => Self::Uni(DeclUni {
                        id: UnlinkedDecl {
                            kind: ItemKind::Uni,
                            ident,
                        },
                        ty,
                        init,
                    }),
                    ast::VarKeyword::Pvt => Self::Pvt(DeclPvt {
                        id: UnlinkedDecl {
                            kind: ItemKind::Pvt,
                            ident,
                        },
                        ty,
                        init: needs_review!(
                            init.expect("pvt should have initializer"),
                            "make this the parser's job"
                        ),
                    }),
                }
            }
            ast::Decl::Fun(inner) => Self::Fun(inner.into()),
            ast::Decl::Type(ast::DeclType::Rec(inner)) => Self::Rec(inner.into()),
            ast::Decl::Type(ast::DeclType::Cat(inner)) => Self::Cat(inner.into()),
            ast::Decl::Dfer(inner) => Self::Dfer(inner.into()),
            ast::Decl::Stmt(inner) => Self::Stmt(inner.into()),
        }
    }
}

#[derive(Debug)]
pub struct DeclMod<S: HirPass> {
    pub id: S::ModDcl,
}

impl<V, S: HirPass> TreeWalk<V, S> for DeclMod<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = DeclMod<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { id } = self;
        let id = visitor.visit_mod_dcl(id);
        Ok(DeclMod { id: id? })
    }
}

impl From<ast::DeclMod> for DeclMod<UnlinkedPass> {
    fn from(decl: ast::DeclMod) -> Self {
        Self { id: decl.into() }
    }
}

#[derive(Debug, Walkable)]
pub struct TypeBoundClause<S: HirPass> {
    pub target: TypeExpr<S>,
    pub bound: TypeBound<S>,
}

impl From<ast::TypeBoundClause> for TypeBoundClause<UnlinkedPass> {
    fn from(
        ast::TypeBoundClause {
            ty,
            colon: _,
            bound,
        }: ast::TypeBoundClause,
    ) -> Self {
        Self {
            target: ty.into(),
            bound: bound.into(),
        }
    }
}

#[derive(Debug, Walkable)]
pub struct IffClause<S: HirPass>(pub Box<[TypeBoundClause<S>]>);

impl From<ast::IffClause> for IffClause<UnlinkedPass> {
    fn from(ast::IffClause { iff: _, bounds }: ast::IffClause) -> Self {
        Self(convert_iter(bounds))
    }
}

#[derive(Debug)]
pub struct DeclOn<S: HirPass> {
    pub generics: Option<GenericParams<S>>,
    pub target: TypeExpr<S>,
    pub iff: Option<IffClause<S>>,
    pub members: Box<[Decl<S>]>,
}

impl<V, S: HirPass> TreeWalk<V, S> for DeclOn<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = DeclOn<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            generics,
            target,
            iff,
            members,
        } = self;
        let generics = generics.walk(visitor);
        let target = target.walk(visitor);
        let iff = iff.walk(visitor);
        let members = visitor.with_layer(|visitor| members.walk(visitor));
        Ok(DeclOn {
            generics: generics?,
            target: target?,
            iff: iff?,
            members: members?,
        })
    }
}

impl From<ast::DeclOn> for DeclOn<UnlinkedPass> {
    fn from(
        ast::DeclOn {
            kw: _,
            params,
            ty,
            iff,
            body:
                ast::BlockStmt {
                    open: _,
                    body,
                    out,
                    close: _,
                },
        }: ast::DeclOn,
    ) -> Self {
        debug_assert_eq!(out, None, "should be guaranteed by parser"); // TODO
        Self {
            generics: params.map(Into::into),
            target: ty.into(),
            iff: iff.map(Into::into),
            members: convert_iter(body),
        }
    }
}

#[derive(Debug)]
pub struct SelfParam<S: HirPass> {
    pub id: S::VarDcl,
}

impl<V, S: HirPass> TreeWalk<V, S> for SelfParam<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = SelfParam<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { id } = self;
        let id = visitor.visit_var_dcl(id);
        Ok(SelfParam { id: id? })
    }
}

impl From<ast::SelfParam> for SelfParam<UnlinkedPass> {
    fn from(ast::SelfParam { span }: ast::SelfParam) -> Self {
        Self {
            id: UnlinkedDecl {
                kind: ItemKind::Me,
                ident: span,
            },
        }
    }
}

#[derive(Debug)]
pub struct DeclFun<S: HirPass> {
    pub id: S::ItemDcl,
    pub generics: Option<GenericParams<S>>,
    pub self_param: Option<SelfParam<S>>,
    pub params: Box<[FunParam<S>]>,
    pub ret: Option<TypeExpr<S>>,
    pub iff: Option<IffClause<S>>,
    pub body: Option<BlockStmt<S>>,
}

impl<V, S: HirPass> TreeWalk<V, S> for DeclFun<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = DeclFun<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            id,
            generics,
            self_param,
            params,
            ret,
            iff,
            body,
        } = self;
        let id = visitor.visit_item_dcl(id);
        let generics = generics.walk(visitor);
        let ret = ret.walk(visitor);
        let iff = iff.walk(visitor);
        let (self_param, params, body) = visitor.with_layer(|visitor| {
            // Don't need to push a scope because layers start with a root scope
            let self_param = self_param.walk(visitor);
            let params = params.walk(visitor);
            let body = body.walk(visitor);
            Ok((self_param?, params?, body?))
        })?;

        Ok(DeclFun {
            id: id?,
            generics: generics?,
            self_param,
            params,
            ret: ret?,
            iff: iff?,
            body,
        })
    }
}

impl From<ast::DeclFun> for DeclFun<UnlinkedPass> {
    fn from(value: ast::DeclFun) -> Self {
        let (
            ast::FnSignature {
                kw: _,
                name,
                generics,
                open: _,
                self_param,
                params,
                close: _,
                ret,
                iff,
            },
            body,
        ) = match value {
            ast::DeclFun::Declare(ast::AnnounceFun { head, semi: _ }) => (head, None),
            ast::DeclFun::Define(ast::DefFun { head, body }) => (head, Some(body)),
        };
        Self {
            id: UnlinkedDecl {
                kind: ItemKind::Fun,
                ident: name,
            },
            generics: generics.map(Into::into),
            self_param: self_param.map(Into::into),
            params: convert_iter(params),
            ret: ret.map(|ast::FunRet { arrow: _, ty }| ty.into()),
            iff: iff.map(Into::into),
            body: body.map(Into::into),
        }
    }
}

#[derive(Debug)]
pub struct FunParam<S: HirPass> {
    /// Treated as a member of the function
    pub id: S::VarDcl,
    pub ty: TypeExpr<S>,
}

impl<V, S: HirPass> TreeWalk<V, S> for FunParam<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = FunParam<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { id, ty } = self;
        let id = visitor.visit_var_dcl(id);
        let ty = ty.walk(visitor);
        Ok(FunParam { id: id?, ty: ty? })
    }
}

impl From<ast::FnParam> for FunParam<UnlinkedPass> {
    fn from(ast::FnParam { name, ty }: ast::FnParam) -> Self {
        Self {
            id: UnlinkedDecl {
                kind: ItemKind::Param,
                ident: name,
            },
            ty: ty.into(),
        }
    }
}

#[derive(Debug)]
pub struct DeclRec<S: HirPass> {
    pub id: S::ItemDcl,
    pub generics: Option<GenericParams<S>>,
    pub fields: Box<[Field<S>]>,
}

impl<V, S: HirPass> TreeWalk<V, S> for DeclRec<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = DeclRec<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            id,
            generics,
            fields,
        } = self;
        let id = visitor.visit_item_dcl(id);
        let generics = generics.walk(visitor);

        let fields = visitor.with_layer(|visitor| {
            needs_review!(
                fields.walk(visitor),
                "need to associate the fields with the parent"
            )
        });

        Ok(DeclRec {
            id: id?,
            generics: generics?,
            fields: fields?,
        })
    }
}

impl From<ast::DeclRec> for DeclRec<UnlinkedPass> {
    fn from(
        ast::DeclRec {
            kw: _,
            name,
            generics,
            body:
                ast::FieldSet {
                    open: _,
                    fields,
                    close: _,
                },
        }: ast::DeclRec,
    ) -> Self {
        Self {
            id: UnlinkedDecl {
                kind: ItemKind::Rec,
                ident: name,
            },
            generics: generics.map(Into::into),
            fields: convert_iter(fields),
        }
    }
}

#[derive(Debug)]
pub struct Field<S: HirPass> {
    pub id: S::ItemDcl, // TODO: these should be treated like unique items
    pub ty: TypeExpr<S>,
}

impl<V, S: HirPass> TreeWalk<V, S> for Field<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = Field<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { id, ty } = self;
        let id = visitor.visit_item_dcl(id);
        let ty = ty.walk(visitor);
        Ok(Field { id: id?, ty: ty? })
    }
}

impl From<ast::Field> for Field<UnlinkedPass> {
    fn from(ast::Field { name, ty }: ast::Field) -> Self {
        Self {
            id: UnlinkedDecl {
                kind: ItemKind::Field,
                ident: name,
            },
            ty: ty.into(),
        }
    }
}

#[derive(Debug)]
pub struct DeclCat<S: HirPass> {
    pub id: S::ItemDcl, // TODO: these should be treated like unique items
    pub discriminants: Box<[Discriminant<S>]>,
}

impl<V, S: HirPass> TreeWalk<V, S> for DeclCat<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = DeclCat<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { id, discriminants } = self;
        let id = visitor.visit_item_dcl(id);
        let discriminants = discriminants.walk(visitor);
        Ok(DeclCat {
            id: id?,
            discriminants: discriminants?,
        })
    }
}

impl From<ast::DeclCat> for DeclCat<UnlinkedPass> {
    fn from(
        ast::DeclCat {
            kw: _,
            name,
            discriminants:
                ast::CatDiscSet {
                    open: _,
                    items,
                    close: _,
                },
        }: ast::DeclCat,
    ) -> Self {
        Self {
            id: UnlinkedDecl {
                kind: ItemKind::Cat,
                ident: name,
            },
            discriminants: convert_iter(items),
        }
    }
}

#[derive(Debug)]
pub struct Discriminant<S: HirPass> {
    pub id: S::ItemDcl,
    pub val: Option<Expr<S>>,
}

impl<V, S: HirPass> TreeWalk<V, S> for Discriminant<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = Discriminant<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { id, val } = self;
        let id = visitor.visit_item_dcl(id);
        let val = val.walk(visitor);
        Ok(Discriminant { id: id?, val: val? })
    }
}

impl From<ast::CatDisc> for Discriminant<UnlinkedPass> {
    fn from(ast::CatDisc { name, val }: ast::CatDisc) -> Self {
        Self {
            id: UnlinkedDecl {
                kind: ItemKind::Discrim,
                ident: name,
            },
            val: val.map(Into::into),
        }
    }
}

#[derive(Debug)]
pub struct DeclUni<S: HirPass> {
    pub id: S::ItemDcl,
    pub ty: Option<TypeExpr<S>>,
    pub init: Option<Expr<S>>,
}

impl<V, S: HirPass> TreeWalk<V, S> for DeclUni<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = DeclUni<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { id, ty, init } = self;
        let ty = ty.walk(visitor);
        let init = init.walk(visitor);
        // ID must be declared AFTER initializer and type
        let id = visitor.visit_item_dcl(id);
        Ok(DeclUni {
            id: id?,
            ty: ty?,
            init: init?,
        })
    }
}

#[derive(Debug)]
pub enum Expr<S: HirPass> {
    Block(BlockExpr<S>),
    Binary(Box<Binary<S>>),
    Conversion(Box<Conversion<S>>),
    Unary(Box<Unary<S>>),
    Index(Box<Subscript<S>>),
    Call(Box<FnCall<S>>),
    Literal(S::Literal),
    Sequence(Box<Sequence<S>>),
    Directive(Directive),
    Variable(S::VarRef),
}

impl<S: HirPass> AstNode for Expr<S> {
    fn span_start(&self) -> uspan {
        match self {
            Self::Block(x) => x.span_start(),
            Self::Binary(x) => x.span_start(),
            Self::Conversion(x) => x.span_start(),
            Self::Unary(x) => x.span_start(),
            Self::Index(x) => x.span_start(),
            Self::Call(x) => x.span_start(),
            Self::Literal(x) => x.span_start(),
            Self::Sequence(x) => x.span_start(),
            Self::Directive(x) => x.span_start(),
            Self::Variable(x) => x.span_start(),
        }
    }

    fn span_end(&self) -> uspan {
        match self {
            Self::Block(x) => x.span_end(),
            Self::Binary(x) => x.span_end(),
            Self::Conversion(x) => x.span_end(),
            Self::Unary(x) => x.span_end(),
            Self::Index(x) => x.span_end(),
            Self::Call(x) => x.span_end(),
            Self::Literal(x) => x.span_end(),
            Self::Sequence(x) => x.span_end(),
            Self::Directive(x) => x.span_end(),
            Self::Variable(x) => x.span_end(),
        }
    }

    fn span(&self) -> RelSpan {
        match self {
            Self::Block(x) => x.span(),
            Self::Binary(x) => x.span(),
            Self::Conversion(x) => x.span(),
            Self::Unary(x) => x.span(),
            Self::Index(x) => x.span(),
            Self::Call(x) => x.span(),
            Self::Literal(x) => x.span(),
            Self::Sequence(x) => x.span(),
            Self::Directive(x) => x.span(),
            Self::Variable(x) => x.span(),
        }
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for Expr<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = Expr<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        match self {
            Self::Block(x) => x.walk(visitor).map(Expr::Block),
            Self::Binary(x) => x.walk(visitor).map(Expr::Binary),
            Self::Conversion(x) => x.walk(visitor).map(Expr::Conversion),
            Self::Unary(x) => x.walk(visitor).map(Expr::Unary),
            Self::Index(x) => x.walk(visitor).map(Expr::Index),
            Self::Call(x) => x.walk(visitor).map(Expr::Call),
            Self::Literal(x) => visitor.visit_literal(x).map(Expr::Literal),
            Self::Sequence(x) => x.walk(visitor).map(Expr::Sequence),
            Self::Directive(x) => x.walk(visitor).map(Expr::Directive),
            Self::Variable(x) => visitor.visit_var_ref(x).map(Expr::Variable),
        }
    }
}

impl From<ast::Expr> for Expr<UnlinkedPass> {
    fn from(value: ast::Expr) -> Self {
        match value {
            ast::Expr::Block(inner) => Self::Block(inner.into()),
            ast::Expr::Binary(inner) => match inner.op {
                Operator::Convert | Operator::Transmute => {
                    let ast::Binary {
                        lhs,
                        op,
                        op_span: _,
                        rhs,
                    } = inner;
                    let ast::Expr::Type(rhs) = rhs else {
                        todo!("error: expected type") // should be guaranteed by parser (maybe?)
                    };
                    Self::Conversion(Box::new(Conversion {
                        op,
                        value: lhs.into(),
                        target: (*rhs).into(),
                    }))
                }
                _ => Self::Binary(Box::new((*inner).into())),
            },
            ast::Expr::Unary(inner) => Self::Unary(Box::new((*inner).into())),
            ast::Expr::Index(inner) => Self::Index(Box::new((*inner).into())),
            ast::Expr::Call(inner) => Self::Call(Box::new((*inner).into())),
            ast::Expr::Literal(inner) => Self::Literal(inner.into()),
            ast::Expr::Sequence(inner) => Self::Sequence(Box::new((*inner).into())),
            ast::Expr::Directive(inner) => Self::Directive(inner.into()),
            ast::Expr::Member(x) => todo!("member: {x:?}"),
            ast::Expr::Variable(inner) => Self::Variable(inner.into()),
            ast::Expr::Grouping(inner) => (*inner).into(),
            ast::Expr::Type(x) => todo!("error: type `{x:?}` is not an expression"),
        }
    }
}

impl From<ast::Assignment> for Expr<UnlinkedPass> {
    fn from(ast::Assignment { op: _, expr }: ast::Assignment) -> Self {
        expr.into()
    }
}

impl From<ast::Grouping> for Expr<UnlinkedPass> {
    fn from(
        ast::Grouping {
            open: _,
            expr,
            close: _,
        }: ast::Grouping,
    ) -> Self {
        expr.into()
    }
}

#[derive(Debug)]
pub struct Binary<S: HirPass> {
    pub op: Operator,
    pub lhs: Expr<S>,
    pub rhs: Expr<S>,
}

impl<S: HirPass> AstNode for Binary<S> {
    fn span_start(&self) -> uspan {
        self.lhs.span_start()
    }

    fn span_end(&self) -> uspan {
        self.rhs.span_end()
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for Binary<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = Binary<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { op, lhs, rhs } = self;
        let lhs = lhs.walk(visitor);
        let rhs = rhs.walk(visitor);
        Ok(Binary {
            op,
            lhs: lhs?,
            rhs: rhs?,
        })
    }
}

impl From<ast::Binary> for Binary<UnlinkedPass> {
    fn from(
        ast::Binary {
            lhs,
            op,
            op_span: _,
            rhs,
        }: ast::Binary,
    ) -> Self {
        Self {
            op,
            lhs: lhs.into(),
            rhs: rhs.into(),
        }
    }
}

#[derive(Debug)]
pub struct Conversion<S: HirPass> {
    pub op: Operator,
    pub value: Expr<S>,
    pub target: TypeExpr<S>,
}

impl<S: HirPass> AstNode for Conversion<S> {
    fn span_start(&self) -> uspan {
        self.value.span_start()
    }

    fn span_end(&self) -> uspan {
        self.target.span_end()
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for Conversion<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = Conversion<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { op, value, target } = self;
        let value = value.walk(visitor);
        let target = target.walk(visitor);
        Ok(Conversion {
            op,
            value: value?,
            target: target?,
        })
    }
}

#[derive(Debug)]
pub struct Unary<S: HirPass> {
    pub op: Operator,
    pub op_span: RelSpan,
    pub operand: Expr<S>,
    pub side: OpSide,
}

impl<S: HirPass> AstNode for Unary<S> {
    fn span_start(&self) -> uspan {
        match self.side {
            OpSide::Postfix => self.operand.span_start(),
            OpSide::Prefix => self.op_span.start,
        }
    }

    fn span_end(&self) -> uspan {
        match self.side {
            OpSide::Postfix => self.op_span.end,
            OpSide::Prefix => self.operand.span_end(),
        }
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for Unary<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = Unary<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            op,
            op_span,
            operand,
            side,
        } = self;
        let operand = operand.walk(visitor);
        Ok(Unary {
            op,
            op_span,
            operand: operand?,
            side,
        })
    }
}

impl From<ast::Unary> for Unary<UnlinkedPass> {
    fn from(
        ast::Unary {
            op,
            op_span,
            operand,
            side,
        }: ast::Unary,
    ) -> Self {
        Self {
            op,
            op_span,
            operand: operand.into(),
            side,
        }
    }
}

#[derive(Debug)]
pub struct Sequence<S: HirPass> {
    /// `]`
    pub open: RelSpan,
    pub items: Vec<Expr<S>>,
    /// `[`
    pub close: RelSpan,
}

impl<S: HirPass> AstNode for Sequence<S> {
    fn span_start(&self) -> uspan {
        self.open.start
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for Sequence<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = Sequence<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { open, items, close } = self;
        let items = visitor.visit_seq_dcl(items);
        Ok(Sequence {
            open,
            items: items?,
            close,
        })
    }
}

impl From<ast::Sequence> for Sequence<UnlinkedPass> {
    fn from(ast::Sequence { open, items, close }: ast::Sequence) -> Self {
        Self {
            open,
            items: items.into_iter().map(Into::into).collect(),
            close,
        }
    }
}

#[derive(Debug)]
pub struct Subscript<S: HirPass> {
    pub arr: Expr<S>,
    /// `[`
    pub open: RelSpan,
    pub idx: Expr<S>,
    /// `]`
    pub close: RelSpan,
}

impl<S: HirPass> AstNode for Subscript<S> {
    fn span_start(&self) -> uspan {
        self.arr.span_start()
    }

    fn span_end(&self) -> uspan {
        self.close.span_end()
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for Subscript<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = Subscript<V::Output>;
    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            arr,
            open,
            idx,
            close,
        } = self;
        let arr = arr.walk(visitor);
        let idx = idx.walk(visitor);
        Ok(Subscript {
            arr: arr?,
            open,
            idx: idx?,
            close,
        })
    }
}

impl From<ast::Subscript> for Subscript<UnlinkedPass> {
    fn from(
        ast::Subscript {
            arr,
            open,
            index,
            close,
        }: ast::Subscript,
    ) -> Self {
        Self {
            arr: arr.into(),
            open,
            idx: index.into(),
            close,
        }
    }
}

#[derive(Debug)]
pub struct FnCall<S: HirPass> {
    pub fun: Expr<S>,
    /// `(`
    pub open: RelSpan,
    pub args: Box<[Expr<S>]>,
    /// `)`
    pub close: RelSpan,
}

impl<S: HirPass> AstNode for FnCall<S> {
    fn span_start(&self) -> uspan {
        self.fun.span_start()
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for FnCall<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = FnCall<V::Output>;
    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            open,
            fun,
            args,
            close,
        } = self;
        let fun = fun.walk(visitor);
        let args = args.walk(visitor);
        Ok(FnCall {
            open,
            fun: fun?,
            close,
            args: args?,
        })
    }
}

impl From<ast::FnCall> for FnCall<UnlinkedPass> {
    fn from(
        ast::FnCall {
            fun,
            open,
            args,
            close,
        }: ast::FnCall,
    ) -> Self {
        Self {
            fun: fun.into(),
            open,
            args: convert_iter(args),
            close,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnlinkedLiteral(pub ast::Literal);

impl AstNode for UnlinkedLiteral {
    fn span_start(&self) -> uspan {
        self.0.span_start()
    }

    fn span_end(&self) -> uspan {
        self.0.span_end()
    }

    fn span(&self) -> RelSpan {
        self.0.span()
    }
}

impl From<ast::Literal> for UnlinkedLiteral {
    fn from(value: ast::Literal) -> Self {
        Self(value)
    }
}

#[derive(Debug, Clone, PartialEq, PartialOrd, Default)]
pub enum LinkedLiteralValue {
    #[default]
    None,
    Nevr,
    Bool(bool),
    Byte(byte),
    Uint(uint),
    Sint(sint),
    Flpt(flpt),
    Char(char),
    Text(text),
}

#[derive(Debug, Clone, PartialEq, PartialOrd, Default)]
pub struct LinkedLiteral {
    pub span: RelSpan,
    pub val: LinkedLiteralValue,
}

impl AstNode for LinkedLiteral {
    fn span(&self) -> RelSpan {
        self.span
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Walkable)]
pub enum DirectiveKind {
    Inpt,
    Prnt,
    Read,
    Wrte,
    New,
    Rsz,
    Gro,
    Del,
}

impl From<ast::DirectiveKw> for DirectiveKind {
    fn from(kw: ast::DirectiveKw) -> Self {
        match kw {
            ast::DirectiveKw::Inpt => DirectiveKind::Inpt,
            ast::DirectiveKw::Prnt => DirectiveKind::Prnt,
            ast::DirectiveKw::Read => DirectiveKind::Read,
            ast::DirectiveKw::Wrte => DirectiveKind::Wrte,
            ast::DirectiveKw::New => DirectiveKind::New,
            ast::DirectiveKw::Rsz => DirectiveKind::Rsz,
            ast::DirectiveKw::Gro => DirectiveKind::Gro,
            ast::DirectiveKw::Del => DirectiveKind::Del,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Hash, Walkable)]
pub struct Directive {
    pub span: RelSpan,
    pub kind: DirectiveKind,
}

impl AstNode for Directive {
    fn span(&self) -> RelSpan {
        self.span
    }
}

impl From<ast::Directive> for Directive {
    fn from(ast::Directive { kw, kw_span }: ast::Directive) -> Self {
        Self {
            span: kw_span,
            kind: kw.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Hash)]
pub struct UnlinkedDecl {
    pub kind: ItemKind,
    pub ident: RelSpan,
}

impl AstNode for UnlinkedDecl {
    fn span(&self) -> RelSpan {
        self.ident
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkedDecl {
    pub ident: RelSpan,
    pub id: ItemId,
}

impl AstNode for LinkedDecl {
    fn span(&self) -> RelSpan {
        self.ident
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnlinkedMod(pub ast::DeclMod);

impl AstNode for UnlinkedMod {
    fn span_start(&self) -> uspan {
        self.0.span_start()
    }

    fn span_end(&self) -> uspan {
        self.0.span_end()
    }

    fn span(&self) -> RelSpan {
        self.0.span()
    }
}

impl From<ast::DeclMod> for UnlinkedMod {
    fn from(value: ast::DeclMod) -> Self {
        Self(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkedMod {
    pub ident: RelSpan,
    pub id: ModId,
}

impl AstNode for LinkedMod {
    fn span(&self) -> RelSpan {
        self.ident
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnlinkedVar(pub ast::Variable);

impl AstNode for UnlinkedVar {
    fn span_start(&self) -> uspan {
        self.0.span_start()
    }

    fn span_end(&self) -> uspan {
        self.0.span_end()
    }

    fn span(&self) -> RelSpan {
        self.0.span()
    }
}

impl From<ast::Variable> for UnlinkedVar {
    fn from(value: ast::Variable) -> Self {
        Self(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkedVar {
    pub span: RelSpan,
    pub id: VarId,
}

impl AstNode for LinkedVar {
    fn span(&self) -> RelSpan {
        self.span
    }
}

/// An [`Expr`] whose value comes from a block-like context
#[derive(Debug, Walkable)]
pub enum BlockExpr<S: HirPass> {
    If(Box<IfStmt<S>>),
    Pick(Box<PickExpr<S>>),
    Loop(Box<LoopStmt<S>>),
    Cord(Box<CordStmt<S>>),
    Rep(Box<RepStmt<S>>),
    For(Box<ForStmt<S>>),
    Block(BlockStmt<S>),
}

impl<S: HirPass> AstNode for BlockExpr<S> {
    fn span_start(&self) -> uspan {
        match self {
            Self::If(x) => x.span_start(),
            Self::Pick(x) => x.span_start(),
            Self::Loop(x) => x.span_start(),
            Self::Cord(x) => x.span_start(),
            Self::Rep(x) => x.span_start(),
            Self::For(x) => x.span_start(),
            Self::Block(x) => x.span_start(),
        }
    }

    fn span_end(&self) -> uspan {
        match self {
            Self::If(x) => x.span_end(),
            Self::Pick(x) => x.span_end(),
            Self::Loop(x) => x.span_end(),
            Self::Cord(x) => x.span_end(),
            Self::Rep(x) => x.span_end(),
            Self::For(x) => x.span_end(),
            Self::Block(x) => x.span_end(),
        }
    }

    fn span(&self) -> RelSpan {
        match self {
            Self::If(x) => x.span(),
            Self::Pick(x) => x.span(),
            Self::Loop(x) => x.span(),
            Self::Cord(x) => x.span(),
            Self::Rep(x) => x.span(),
            Self::For(x) => x.span(),
            Self::Block(x) => x.span(),
        }
    }
}

impl From<ast::BlockExpr> for BlockExpr<UnlinkedPass> {
    fn from(value: ast::BlockExpr) -> Self {
        match value {
            ast::BlockExpr::If(inner) => Self::If(Box::new((*inner).into())),
            ast::BlockExpr::Pick(inner) => Self::Pick(Box::new((*inner).into())),
            ast::BlockExpr::Loop(ast::LoopBlock {
                label,
                kw,
                kind,
                block,
            }) => {
                let label = label.map(Into::into);
                let body = block.into();
                match kind {
                    ast::LoopKind::Loop => Self::Loop(Box::new(LoopStmt { label, kw, body })),
                    ast::LoopKind::Cord => Self::Cord(Box::new(CordStmt { label, kw, body })),
                    ast::LoopKind::Rep { pred } => Self::Rep(Box::new(RepStmt {
                        label,
                        kw,
                        pred: pred.into(),
                        body,
                    })),
                    ast::LoopKind::For {
                        bind: ast::BindingPattern { ident },
                        in_kw: _,
                        iter,
                    } => Self::For(Box::new(ForStmt {
                        label,
                        kw,
                        var: BindingPattern {
                            var: UnlinkedDecl {
                                kind: ItemKind::ForParam,
                                ident,
                            },
                        },
                        iter: iter.into(),
                        body,
                    })),
                }
            }
            ast::BlockExpr::Block(inner) => Self::Block(inner.into()),
        }
    }
}

#[derive(Debug)]
pub struct DeclPvt<S: HirPass> {
    pub id: S::ItemDcl,
    pub ty: Option<TypeExpr<S>>,
    pub init: Expr<S>,
}

impl<V, S: HirPass> TreeWalk<V, S> for DeclPvt<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = DeclPvt<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { id, ty, init } = self;
        let ty = ty.walk(visitor);
        let init = init.walk(visitor);
        // ID must be declared AFTER initializer and type
        let id = visitor.visit_item_dcl(id);
        Ok(DeclPvt {
            id: id?,
            ty: ty?,
            init: init?,
        })
    }
}

#[derive(Debug)]
pub struct DeclLet<S: HirPass> {
    // TODO: complex bindings
    pub id: S::VarDcl,
    pub ty: Option<TypeExpr<S>>,
    pub init: Option<Expr<S>>,
}

impl<V, S: HirPass> TreeWalk<V, S> for DeclLet<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = DeclLet<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { id, ty, init } = self;
        let ty = ty.walk(visitor);
        let init = init.walk(visitor);
        // ID must be declared AFTER initializer and type
        let id = visitor.visit_var_dcl(id);
        Ok(DeclLet {
            id: id?,
            ty: ty?,
            init: init?,
        })
    }
}

#[derive(Debug, Walkable)]
pub struct DeclDfer<S: HirPass> {
    pub param: Option<BindingPattern<S>>,
    pub on_pop: BlockStmt<S>,
}

impl From<ast::DeclDfer> for DeclDfer<UnlinkedPass> {
    fn from(
        ast::DeclDfer {
            kw: _,
            param,
            on_pop,
        }: ast::DeclDfer,
    ) -> Self {
        Self {
            param: param.map(
                |ast::DferParam {
                     open: _,
                     param: ast::BindingPattern { ident },
                     close: _,
                 }| BindingPattern {
                    var: UnlinkedDecl {
                        kind: ItemKind::DferParam,
                        ident,
                    },
                },
            ),
            on_pop: on_pop.into(),
        }
    }
}

#[derive(Debug, Walkable)]
pub enum Stmt<S: HirPass> {
    Expr(ExprStmt<S>),
    If(IfStmt<S>),
    Pick(PickExpr<S>),
    Loop(LoopStmt<S>),
    Cord(CordStmt<S>),
    Rep(RepStmt<S>),
    For(ForStmt<S>),
    Give(GiveStmt<S>),
    Fail(FailStmt<S>),
    Done(DoneStmt<S>),
    Skip(SkipStmt<S>),
    Block(BlockStmt<S>),
}

impl<S: HirPass> AstNode for Stmt<S> {
    fn span_start(&self) -> uspan {
        match self {
            Self::Expr(x) => x.span_start(),
            Self::If(x) => x.span_start(),
            Self::Pick(x) => x.span_start(),
            Self::Loop(x) => x.span_start(),
            Self::Cord(x) => x.span_start(),
            Self::Rep(x) => x.span_start(),
            Self::For(x) => x.span_start(),
            Self::Give(x) => x.span_start(),
            Self::Fail(x) => x.span_start(),
            Self::Done(x) => x.span_start(),
            Self::Skip(x) => x.span_start(),
            Self::Block(x) => x.span_start(),
        }
    }

    fn span_end(&self) -> uspan {
        match self {
            Self::Expr(x) => x.span_end(),
            Self::If(x) => x.span_end(),
            Self::Pick(x) => x.span_end(),
            Self::Loop(x) => x.span_end(),
            Self::Cord(x) => x.span_end(),
            Self::Rep(x) => x.span_end(),
            Self::For(x) => x.span_end(),
            Self::Give(x) => x.span_end(),
            Self::Fail(x) => x.span_end(),
            Self::Done(x) => x.span_end(),
            Self::Skip(x) => x.span_end(),
            Self::Block(x) => x.span_end(),
        }
    }

    fn span(&self) -> RelSpan {
        match self {
            Self::Expr(x) => x.span(),
            Self::If(x) => x.span(),
            Self::Pick(x) => x.span(),
            Self::Loop(x) => x.span(),
            Self::Cord(x) => x.span(),
            Self::Rep(x) => x.span(),
            Self::For(x) => x.span(),
            Self::Give(x) => x.span(),
            Self::Fail(x) => x.span(),
            Self::Done(x) => x.span(),
            Self::Skip(x) => x.span(),
            Self::Block(x) => x.span(),
        }
    }
}

impl From<ast::Stmt> for Stmt<UnlinkedPass> {
    fn from(value: ast::Stmt) -> Self {
        match value {
            ast::Stmt::Expr(inner) => Self::Expr(inner.into()),
            ast::Stmt::If(inner) => Self::If(inner.into()),
            ast::Stmt::Pick(inner) => Self::Pick(inner.into()),
            ast::Stmt::Loop(ast::LoopBlock {
                label,
                kw,
                kind,
                block,
            }) => {
                let label = label.map(Into::into);
                let body = block.into();
                match kind {
                    ast::LoopKind::Loop => Self::Loop(LoopStmt { label, kw, body }),
                    ast::LoopKind::Cord => Self::Cord(CordStmt { label, kw, body }),
                    ast::LoopKind::Rep { pred } => Self::Rep(RepStmt {
                        label,
                        kw,
                        pred: pred.into(),
                        body,
                    }),
                    ast::LoopKind::For {
                        bind: ast::BindingPattern { ident },
                        in_kw: _,
                        iter,
                    } => Self::For(ForStmt {
                        label,
                        kw,
                        var: BindingPattern {
                            var: UnlinkedDecl {
                                kind: ItemKind::Var,
                                ident,
                            },
                        },
                        iter: iter.into(),
                        body,
                    }),
                }
            }
            ast::Stmt::Fail(inner) => Self::Fail(inner.into()),
            ast::Stmt::Give(inner) => Self::Give(inner.into()),
            ast::Stmt::Emit(_) => todo!("emit"),
            ast::Stmt::Done(inner) => Self::Done(inner.into()),
            ast::Stmt::Skip(inner) => Self::Skip(inner.into()),
            ast::Stmt::Block(inner) => Self::Block(inner.into()),
        }
    }
}

#[derive(Debug, Walkable)]
pub struct ExprStmt<S: HirPass>(pub Expr<S>);

impl<S: HirPass> AstNode for ExprStmt<S> {
    fn span(&self) -> RelSpan {
        self.0.span()
    }
}

impl From<ast::ExprStmt> for ExprStmt<UnlinkedPass> {
    fn from(ast::ExprStmt { expr, semi: _ }: ast::ExprStmt) -> Self {
        Self(expr.into())
    }
}

#[derive(Debug)]
pub struct IfStmt<S: HirPass> {
    /// `if`
    pub kw: RelSpan,
    pub pred: Expr<S>,
    pub then: BlockStmt<S>,
    pub or: Option<Box<BlockExpr<S>>>,
}

impl<S: HirPass> AstNode for IfStmt<S> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        if let Some(or) = self.or.as_deref() {
            or.span_end()
        } else {
            self.then.span_end()
        }
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for IfStmt<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = IfStmt<V::Output>;
    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { kw, pred, then, or } = self;
        let pred = pred.walk(visitor);
        let then = then.walk(visitor);
        let or = or.walk(visitor);
        Ok(IfStmt {
            kw,
            pred: pred?,
            then: then?,
            or: or?,
        })
    }
}

impl From<ast::IfStmt> for IfStmt<UnlinkedPass> {
    fn from(ast::IfStmt { kw, pred, then, or }: ast::IfStmt) -> Self {
        Self {
            kw,
            pred: pred.into(),
            then: then.into(),
            or: or.map(|x| Box::new((*x).into())),
        }
    }
}

impl From<ast::OrStmt> for BlockExpr<UnlinkedPass> {
    fn from(ast::OrStmt { kw: _, body }: ast::OrStmt) -> Self {
        body.into()
    }
}

#[derive(Debug)]
pub struct PickExpr<S: HirPass> {
    /// `pick`
    pub kw: RelSpan,
    pub expr: Expr<S>,
    /// `{`
    pub open: RelSpan,
    pub arms: Box<[PickArm<S>]>,
    /// `}`
    pub close: RelSpan,
}

impl<S: HirPass> AstNode for PickExpr<S> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for PickExpr<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = PickExpr<V::Output>;
    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            kw,
            expr,
            open,
            arms,
            close,
        } = self;
        let expr = expr.walk(visitor);
        let arms = arms.walk(visitor);
        Ok(PickExpr {
            kw,
            expr: expr?,
            open,
            arms: arms?,
            close,
        })
    }
}

impl From<ast::PickStmt> for PickExpr<UnlinkedPass> {
    fn from(
        ast::PickStmt {
            kw,
            expr,
            open,
            arms,
            close,
        }: ast::PickStmt,
    ) -> Self {
        Self {
            kw,
            expr: expr.into(),
            open,
            arms: convert_iter(arms),
            close,
        }
    }
}

#[derive(Debug, Walkable)]
pub struct PickArm<S: HirPass> {
    pub pat: PickPattern<S>,
    pub expr: BlockExpr<S>,
}

impl From<ast::PickArm> for PickArm<UnlinkedPass> {
    fn from(ast::PickArm { pattern, then }: ast::PickArm) -> Self {
        Self {
            pat: pattern.into(),
            expr: then.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Hash)]
pub struct UnlinkedLabel(pub RelSpan);

impl AstNode for UnlinkedLabel {
    fn span(&self) -> RelSpan {
        self.0
    }
}

impl From<ast::Label> for UnlinkedLabel {
    fn from(ast::Label { dot: _, name }: ast::Label) -> Self {
        Self(name)
    }
}

impl From<ast::ScopeLabel> for UnlinkedLabel {
    fn from(ast::ScopeLabel { label, colon: _ }: ast::ScopeLabel) -> Self {
        label.into()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Hash)]
pub struct LinkedLabel {
    pub name: RelSpan,
    pub id: LabelId,
}

impl AstNode for LinkedLabel {
    fn span(&self) -> RelSpan {
        self.name
    }
}

#[derive(Debug)]
pub struct LoopStmt<S: HirPass> {
    pub label: Option<S::LabelDcl>,
    /// `loop`
    pub kw: RelSpan,
    pub body: BlockStmt<S>,
}

impl<S: HirPass> AstNode for LoopStmt<S> {
    fn span_start(&self) -> uspan {
        if let Some(label) = &self.label {
            label.span_start()
        } else {
            self.kw.start
        }
    }

    fn span_end(&self) -> uspan {
        self.body.span_end()
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for LoopStmt<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = LoopStmt<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { label, kw, body } = self;
        let (label, body, ()) = body.walk_scoped(
            visitor,
            |visitor| label.map(|x| visitor.visit_label_dcl(x)).transpose(),
            |_| Ok(()),
        )?;
        Ok(LoopStmt { label, kw, body })
    }
}

#[derive(Debug)]
pub struct CordStmt<S: HirPass> {
    pub label: Option<S::LabelDcl>,
    /// `cord`
    pub kw: RelSpan,
    pub body: BlockStmt<S>,
}

impl<S: HirPass> AstNode for CordStmt<S> {
    fn span_start(&self) -> uspan {
        if let Some(label) = &self.label {
            label.span_start()
        } else {
            self.kw.start
        }
    }

    fn span_end(&self) -> uspan {
        self.body.span_end()
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for CordStmt<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = CordStmt<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { label, kw, body } = self;
        let (label, body, ()) = body.walk_scoped(
            visitor,
            |visitor| label.map(|x| visitor.visit_label_dcl(x)).transpose(),
            |_| Ok(()),
        )?;
        Ok(CordStmt { label, kw, body })
    }
}

#[derive(Debug)]
pub struct RepStmt<S: HirPass> {
    pub label: Option<S::LabelDcl>,
    /// `rep`
    pub kw: RelSpan,
    pub pred: Expr<S>,
    pub body: BlockStmt<S>,
}

impl<S: HirPass> AstNode for RepStmt<S> {
    fn span_start(&self) -> uspan {
        if let Some(label) = &self.label {
            label.span_start()
        } else {
            self.kw.start
        }
    }

    fn span_end(&self) -> uspan {
        self.body.span_end()
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for RepStmt<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = RepStmt<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            label,
            kw,
            pred,
            body,
        } = self;
        let label = label.map(|x| visitor.visit_label_dcl(x)).transpose();
        let pred = pred.walk(visitor);
        let body = body.walk(visitor);
        Ok(RepStmt {
            label: label?,
            kw,
            pred: pred?,
            body: body?,
        })
    }
}

#[derive(Debug)]
pub struct ForStmt<S: HirPass> {
    pub label: Option<S::LabelDcl>,
    /// `for`
    pub kw: RelSpan,
    pub var: BindingPattern<S>,
    pub iter: Expr<S>,
    pub body: BlockStmt<S>,
}

impl<S: HirPass> AstNode for ForStmt<S> {
    fn span_start(&self) -> uspan {
        if let Some(label) = &self.label {
            label.span_start()
        } else {
            self.kw.start
        }
    }

    fn span_end(&self) -> uspan {
        self.body.span_end()
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for ForStmt<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = ForStmt<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            kw,
            label,
            var,
            iter,
            body,
        } = self;
        let iter = iter.walk(visitor);
        let ((label, var), body, ()) = body.walk_scoped(
            visitor,
            |visitor| {
                let label = label.map(|x| visitor.visit_label_dcl(x)).transpose();
                let var = var.walk(visitor);
                Ok((label?, var?))
            },
            |_| Ok(()),
        )?;
        Ok(ForStmt {
            kw,
            label,
            var,
            iter: iter?,
            body,
        })
    }
}

#[derive(Debug)]
pub struct GiveStmt<S: HirPass> {
    pub kw: RelSpan,
    pub expr: Option<Expr<S>>,
    pub semi: RelSpan,
}

impl<S: HirPass> AstNode for GiveStmt<S> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.semi.end
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for GiveStmt<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = GiveStmt<V::Output>;
    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { kw, expr, semi } = self;
        let expr = expr.walk(visitor);
        Ok(GiveStmt {
            kw,
            expr: expr?,
            semi,
        })
    }
}

impl From<ast::GiveStmt> for GiveStmt<UnlinkedPass> {
    fn from(ast::GiveStmt { kw, value, semi }: ast::GiveStmt) -> Self {
        Self {
            kw,
            expr: value.map(Into::into),
            semi,
        }
    }
}

#[derive(Debug)]
pub struct FailStmt<S: HirPass> {
    /// `fail`
    pub kw: RelSpan,
    pub expr: Option<Expr<S>>,
    /// `;`
    pub semi: RelSpan,
}

impl<S: HirPass> AstNode for FailStmt<S> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.semi.end
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for FailStmt<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = FailStmt<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { kw, expr, semi } = self;
        let expr = expr.walk(visitor);
        Ok(FailStmt {
            kw,
            expr: expr?,
            semi,
        })
    }
}

impl From<ast::FailStmt> for FailStmt<UnlinkedPass> {
    fn from(stmt: ast::FailStmt) -> Self {
        let ast::FailStmt { kw, value, semi } = stmt;
        Self {
            kw,
            expr: value.map(Into::into),
            semi,
        }
    }
}

#[derive(Debug)]
pub struct DoneStmt<S: HirPass> {
    /// `done`
    pub kw: RelSpan,
    pub label: Option<S::LabelRef>,
    pub expr: Option<Expr<S>>,
    /// `;`
    pub semi: RelSpan,
}

impl<S: HirPass> AstNode for DoneStmt<S> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.semi.end
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for DoneStmt<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = DoneStmt<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            kw,
            label,
            expr,
            semi,
        } = self;
        let label = label.map(|x| visitor.visit_label_ref(x)).transpose();
        let expr = expr.walk(visitor);
        Ok(DoneStmt {
            kw,
            label: label?,
            expr: expr?,
            semi,
        })
    }
}

impl From<ast::DoneStmt> for DoneStmt<UnlinkedPass> {
    fn from(
        ast::DoneStmt {
            kw,
            label,
            value,
            semi,
        }: ast::DoneStmt,
    ) -> Self {
        Self {
            kw,
            label: label.map(Into::into),
            expr: value.map(Into::into),
            semi,
        }
    }
}

#[derive(Debug)]
pub struct SkipStmt<S: HirPass> {
    /// `skip`/`redo`
    pub kw: RelSpan,
    pub label: Option<S::LabelRef>,
    /// `;`
    pub semi: RelSpan,
}

impl<S: HirPass> AstNode for SkipStmt<S> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.semi.end
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for SkipStmt<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = SkipStmt<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { kw, label, semi } = self;
        let label = label.map(|x| visitor.visit_label_ref(x)).transpose();
        Ok(SkipStmt {
            kw,
            label: label?,
            semi,
        })
    }
}

impl From<ast::SkipStmt> for SkipStmt<UnlinkedPass> {
    fn from(
        ast::SkipStmt {
            kw: _,
            kw_span,
            label,
            semi,
        }: ast::SkipStmt,
    ) -> Self {
        Self {
            kw: kw_span,
            label: label.map(Into::into),
            semi,
        }
    }
}

#[derive(Debug)]
pub struct BlockStmt<S: HirPass> {
    /// `{`
    pub open: RelSpan,
    pub decls: VecDeque<Decl<S>>,
    pub out: Option<Box<Expr<S>>>,
    /// `}`
    pub close: RelSpan,
}

impl<S: HirPass> AstNode for BlockStmt<S> {
    fn span_start(&self) -> uspan {
        self.open.start
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for BlockStmt<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = BlockStmt<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        self.walk_scoped(visitor, |_| Ok(()), |_| Ok(()))
            .map(|((), x, ())| x)
    }
}

impl<S: HirPass> BlockStmt<S> {
    fn walk_scoped<V, T, U, F, G>(
        self,
        visitor: &mut V,
        before: F,
        after: G,
    ) -> Result<(T, BlockStmt<V::Output>, U), CheckDiagnostics>
    where
        V: ?Sized + Visitor<S>,
        F: FnOnce(&mut V) -> Result<T, CheckDiagnostics>,
        G: FnOnce(&mut V) -> Result<U, CheckDiagnostics>,
    {
        visitor.with_scope(|visitor| {
            let Self {
                open,
                decls,
                out,
                close,
            } = self;
            let a = before(visitor);
            let decls = decls.walk(visitor);
            let out = out.walk(visitor);
            let b = after(visitor);
            Ok((
                a?,
                BlockStmt {
                    open,
                    decls: decls?,
                    out: out?,
                    close,
                },
                b?,
            ))
        })
    }
}

impl From<ast::BlockStmt> for BlockStmt<UnlinkedPass> {
    fn from(
        ast::BlockStmt {
            open,
            body,
            out,
            close,
        }: ast::BlockStmt,
    ) -> Self {
        Self {
            open,
            decls: convert_iter(body),
            out: out.map(|x| Box::new((*x).into())),
            close,
        }
    }
}
