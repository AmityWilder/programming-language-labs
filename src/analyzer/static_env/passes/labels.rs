use super::mods::ModAnalyzed;
use crate::{
    analyzer::static_env::{DeclId, ModId, StaticEnvironment, passes::Analyze},
    error::{CheckDiagnostics, Diagnostic},
    parse::ast::{self, Passthrough as _},
    src_code::{map::SourceMap, span::FileId},
    util::OrAllErrsExt as _,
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

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::ProgramUnit<T> {
    type Output = ast::ProgramUnit<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { file, decls } = self;
        debug_assert_eq!(file, visitor.file, "malformed visitor");
        decls
            .into_iter()
            .map(|decl| decl.analyze(visitor))
            .collect_or_acc_errs()
            .map(|decls| ast::ProgramUnit { file, decls })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::Decl<T> {
    type Output = ast::Decl<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        match self {
            x @ Self::Mod(_) => Ok(x.pass()),
            Self::On(x) => x.analyze(visitor).map(ast::Decl::On),
            Self::Var(x) => x.analyze(visitor).map(ast::Decl::Var),
            Self::Fun(x) => x.analyze(visitor).map(ast::Decl::Fun),
            Self::Type(x) => x.analyze(visitor).map(ast::Decl::Type),
            Self::Dfer(x) => x.analyze(visitor).map(ast::Decl::Dfer),
            Self::Stmt(x) => x.analyze(visitor).map(ast::Decl::Stmt),
        }
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::DeclOn<T> {
    type Output = ast::DeclOn<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            kw,
            params,
            ty,
            iff,
            body,
        } = self;
        let params = params.pass();
        let ty = ty.analyze(visitor);
        let iff = iff.analyze(visitor);
        let body = body.analyze(visitor);
        Ok(ast::DeclOn {
            kw,
            params,
            ty: ty?,
            iff: iff?,
            body: body?,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::TypeExpr<T> {
    type Output = ast::TypeExpr<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        match self {
            Self::Group(x) => x.analyze(visitor).map(ast::TypeExpr::Group),
            x @ Self::Primitive(_) => Ok(x.pass()),
            Self::Instance(x) => x.analyze(visitor).map(ast::TypeExpr::Instance),
            Self::Fallible(x) => x.analyze(visitor).map(ast::TypeExpr::Fallible),
            Self::Ref(x) => x.analyze(visitor).map(ast::TypeExpr::Ref),
            Self::View(x) => x.analyze(visitor).map(ast::TypeExpr::View),
            Self::Assoc(x) => x.analyze(visitor).map(ast::TypeExpr::Assoc),
            Self::FunPtr(x) => x.analyze(visitor).map(ast::TypeExpr::FunPtr),
            Self::Opaque(x) => x.analyze(visitor).map(ast::TypeExpr::Opaque),
        }
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::GroupedType<T> {
    type Output = ast::GroupedType<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { open, inner, close } = self;
        let inner = inner.analyze(visitor);
        Ok(ast::GroupedType {
            open,
            inner: inner?,
            close,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::TypeInstance<T> {
    type Output = ast::TypeInstance<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { name, args } = self;
        let args = args.analyze(visitor);
        Ok(ast::TypeInstance { name, args: args? })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::GenericArgs<T> {
    type Output = ast::GenericArgs<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { open, list, close } = self;
        let list = list.analyze(visitor);
        Ok(ast::GenericArgs {
            open,
            list: list?,
            close,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::FallType<T> {
    type Output = ast::FallType<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            then_ty,
            pipe,
            ty,
            ty_span,
        } = self;
        let then_ty = then_ty.analyze(visitor);
        Ok(ast::FallType {
            then_ty: then_ty?,
            pipe,
            ty,
            ty_span,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::RefType<T> {
    type Output = ast::RefType<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { sym, ty } = self;
        let ty = ty.analyze(visitor);
        Ok(ast::RefType { sym, ty: ty? })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::ViewType<T> {
    type Output = ast::ViewType<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            open,
            item,
            count,
            close,
        } = self;
        let item = item.analyze(visitor);
        let count = count.analyze(visitor);
        Ok(ast::ViewType {
            open,
            item: item?,
            count: count?,
            close,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::ArrCount<T> {
    type Output = ast::ArrCount<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { semi, count } = self;
        let count = count.analyze(visitor);
        Ok(ast::ArrCount {
            semi,
            count: count?,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::Expr<T> {
    type Output = ast::Expr<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        match self {
            x @ (Self::Literal(_) | Self::Variable(_) | Self::Member(_) | Self::Directive(_)) => {
                Ok(x.pass())
            }
            Self::Block(x) => x.analyze(visitor).map(ast::Expr::Block),
            Self::Binary(x) => x.analyze(visitor).map(ast::Expr::Binary),
            Self::Unary(x) => x.analyze(visitor).map(ast::Expr::Unary),
            Self::Conversion(x) => x.analyze(visitor).map(ast::Expr::Conversion),
            Self::Index(x) => x.analyze(visitor).map(ast::Expr::Index),
            Self::Call(x) => x.analyze(visitor).map(ast::Expr::Call),
            Self::Sequence(x) => x.analyze(visitor).map(ast::Expr::Sequence),
            Self::Grouping(x) => x.analyze(visitor).map(ast::Expr::Grouping),
        }
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::BlockExpr<T> {
    type Output = ast::BlockExpr<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        match self {
            Self::If(x) => x.analyze(visitor).map(ast::BlockExpr::If),
            Self::Pick(x) => x.analyze(visitor).map(ast::BlockExpr::Pick),
            Self::Loop(x) => x.analyze(visitor).map(ast::BlockExpr::Loop),
            Self::Block(x) => x.analyze(visitor).map(ast::BlockExpr::Block),
        }
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::IfStmt<T> {
    type Output = ast::IfStmt<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { kw, pred, then, or } = self;
        let pred = pred.analyze(visitor);
        let then = then.analyze(visitor);
        let or = or.analyze(visitor);
        Ok(ast::IfStmt {
            kw,
            pred: pred?,
            then: then?,
            or: or?,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::OrStmt<T> {
    type Output = ast::OrStmt<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { kw, body } = self;
        let body = body.analyze(visitor);
        Ok(ast::OrStmt { kw, body: body? })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::PickStmt<T> {
    type Output = ast::PickStmt<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            kw,
            expr,
            open,
            arms,
            close,
        } = self;
        let expr = expr.analyze(visitor);
        Ok(ast::PickStmt {
            kw,
            expr: expr?,
            open,
            arms: arms.pass(),
            close,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::LoopBlock<T> {
    type Output = ast::LoopBlock<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            label,
            kw,
            kind,
            block,
        } = self;
        let label = label.analyze(visitor);
        let kind = kind.analyze(visitor);
        let block = block.analyze(visitor);
        Ok(ast::LoopBlock {
            label: label?,
            kw,
            kind: kind?,
            block: block?,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::LoopKind<T> {
    type Output = ast::LoopKind<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        match self {
            x @ (Self::Loop | Self::Cord) => Ok(x.pass()),
            Self::Rep { pred } => {
                let pred = pred.analyze(visitor);
                Ok(ast::LoopKind::Rep { pred: pred? })
            }
            Self::For { bind, in_kw, iter } => {
                let iter = iter.analyze(visitor);
                Ok(ast::LoopKind::For {
                    bind: bind.pass(),
                    in_kw,
                    iter: iter?,
                })
            }
        }
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::ScopeLabel<T> {
    type Output = ast::ScopeLabel<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { label, colon } = self;
        let label = todo!("analyze label declaration");
        Ok(ast::ScopeLabel { label, colon })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::Label<T::LblRef> {
    type Output = ast::Label<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { dot, name, id } = self;
        let id = todo!("analyze label reference");
        Ok(ast::Label { dot, name, id })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::Binary<T> {
    type Output = ast::Binary<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            lhs,
            op,
            op_span,
            rhs,
        } = self;
        let lhs = lhs.analyze(visitor);
        let rhs = rhs.analyze(visitor);
        Ok(ast::Binary {
            lhs: lhs?,
            op,
            op_span,
            rhs: rhs?,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::Unary<T> {
    type Output = ast::Unary<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            op,
            op_span,
            operand,
            side,
        } = self;
        let operand = operand.analyze(visitor);
        Ok(ast::Unary {
            op,
            op_span,
            operand: operand?,
            side,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::Conversion<T> {
    type Output = ast::Conversion<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            value,
            op,
            op_span,
            target,
        } = self;
        let value = value.analyze(visitor);
        let target = target.analyze(visitor);
        Ok(ast::Conversion {
            value: value?,
            op,
            op_span,
            target: target?,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::Subscript<T> {
    type Output = ast::Subscript<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            arr,
            open,
            index,
            close,
        } = self;
        let arr = arr.analyze(visitor);
        let index = index.analyze(visitor);
        Ok(ast::Subscript {
            arr: arr?,
            open,
            index: index?,
            close,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::FnCall<T> {
    type Output = ast::FnCall<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            fun,
            open,
            args,
            close,
        } = self;
        let fun = fun.analyze(visitor);
        let args = args.analyze(visitor);
        Ok(ast::FnCall {
            fun: fun?,
            open,
            args: args?,
            close,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::Sequence<T> {
    type Output = ast::Sequence<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { open, items, close } = self;
        let items = items.analyze(visitor);
        Ok(ast::Sequence {
            open,
            items: items?,
            close,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::Grouping<T> {
    type Output = ast::Grouping<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { open, expr, close } = self;
        let expr = expr.analyze(visitor);
        Ok(ast::Grouping {
            open,
            expr: expr?,
            close,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::IffClause<T> {
    type Output = ast::IffClause<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { iff, bounds } = self;
        let bounds = bounds.analyze(visitor);
        Ok(ast::IffClause {
            iff,
            bounds: bounds?,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::TypeBoundClause<T> {
    type Output = ast::TypeBoundClause<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { ty, colon, bound } = self;
        let ty = ty.analyze(visitor);
        let bound = bound.analyze(visitor);
        Ok(ast::TypeBoundClause {
            ty: ty?,
            colon,
            bound: bound?,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::BlockStmt<T> {
    type Output = ast::BlockStmt<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        todo!()
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::DeclVar<T> {
    type Output = ast::DeclVar<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        todo!()
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::DeclFun<T> {
    type Output = ast::DeclFun<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        todo!()
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::DeclType<T> {
    type Output = ast::DeclType<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        todo!()
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::DeclDfer<T> {
    type Output = ast::DeclDfer<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        todo!()
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::Stmt<T> {
    type Output = ast::Stmt<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        todo!()
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::AssocType<T> {
    type Output = ast::AssocType<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { base, sep, assoc } = self;
        let base = base.analyze(visitor);
        let assoc = assoc.analyze(visitor);
        Ok(ast::AssocType {
            base: base?,
            sep,
            assoc: assoc?,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::AssocTypeSource<T> {
    type Output = ast::AssocTypeSource<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        match self {
            x @ Self::Simple(_) => Ok(x.pass()),
            Self::Grouped(x) => x.analyze(visitor).map(ast::AssocTypeSource::Grouped),
        }
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::FunType<T> {
    type Output = ast::FunType<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            kw,
            open,
            params,
            close,
            ret,
        } = self;
        let params = params.analyze(visitor);
        let ret = ret.analyze(visitor);
        Ok(ast::FunType {
            kw,
            open,
            params: params?,
            close,
            ret: ret?,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::FunRet<T> {
    type Output = ast::FunRet<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { arrow, ty } = self;
        let ty = ty.analyze(visitor);
        Ok(ast::FunRet { arrow, ty: ty? })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::OpaqueType<T> {
    type Output = ast::OpaqueType<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { colon, bound } = self;
        let bound = bound.analyze(visitor);
        Ok(ast::OpaqueType {
            colon,
            bound: bound?,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::TypeBound<T> {
    type Output = ast::TypeBound<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        match self {
            Self::Combo(x) => x.analyze(visitor).map(ast::TypeBound::Combo),
            Self::Not(x) => x.analyze(visitor).map(ast::TypeBound::Not),
            Self::Exact(x) => x.analyze(visitor).map(ast::TypeBound::Exact),
            Self::Has(x) => x.analyze(visitor).map(ast::TypeBound::Has),
            Self::Shape(x) => x.analyze(visitor).map(ast::TypeBound::Shape),
            Self::Supports(x) => x.analyze(visitor).map(ast::TypeBound::Supports),
            Self::Satisfies(x) => x.analyze(visitor).map(ast::TypeBound::Satisfies),
            Self::Group(x) => x.analyze(visitor).map(ast::TypeBound::Group),
        }
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::ComboBound<T> {
    type Output = ast::ComboBound<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            lhs,
            sep,
            sep_span,
            rhs,
        } = self;
        let lhs = lhs.analyze(visitor);
        let rhs = rhs.analyze(visitor);
        Ok(ast::ComboBound {
            lhs: lhs?,
            sep,
            sep_span,
            rhs: rhs?,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::NegativeBound<T> {
    type Output = ast::NegativeBound<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { sym, rhs } = self;
        let rhs = rhs.analyze(visitor);
        Ok(ast::NegativeBound { sym, rhs: rhs? })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::ExactTypeBound<T> {
    type Output = ast::ExactTypeBound<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { kw, ty } = self;
        let ty = ty.analyze(visitor);
        Ok(ast::ExactTypeBound { kw, ty: ty? })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::MemberBound<T> {
    type Output = ast::MemberBound<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { kw, member, req } = self;
        let req = req.analyze(visitor);
        Ok(ast::MemberBound {
            kw,
            member,
            req: req?,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::ColonBound<T> {
    type Output = ast::ColonBound<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { colon, bound } = self;
        let bound = bound.analyze(visitor);
        Ok(ast::ColonBound {
            colon,
            bound: bound?,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::OverloadBound<T> {
    type Output = ast::OverloadBound<ModAnalyzed<T>>;

    fn analyze(self, _visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        todo!()
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::ExprBound<T> {
    type Output = ast::ExprBound<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            kw,
            name,
            id,
            colon,
            expr,
        } = self;
        let expr = expr.analyze(visitor);
        Ok(ast::ExprBound {
            kw,
            name,
            id,
            colon,
            expr: expr?,
        })
    }
}

impl<T: ast::HirPass> Analyze<T, Visitor<'_, '_, '_>> for ast::GroupedBound<T> {
    type Output = ast::GroupedBound<ModAnalyzed<T>>;

    fn analyze(self, visitor: &mut Visitor<'_, '_, '_>) -> Result<Self::Output, CheckDiagnostics> {
        let Self { open, inner, close } = self;
        let inner = inner.analyze(visitor);
        Ok(ast::GroupedBound {
            open,
            inner: inner?,
            close,
        })
    }
}
