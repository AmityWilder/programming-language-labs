use crate::{
    error::CheckDiagnostics,
    parse::ast::{self, HirPass},
    util::OrAllErrsExt as _,
};

#[cfg(debug_assertions)]
mod test {
    use super::*;

    struct TestVisitor;

    impl Ignore<ast::Decl<()>> for TestVisitor {}
    impl Visit<ast::DeclMod> for TestVisitor {
        type Output = ast::DeclMod;
        fn visit(&mut self, x: ast::DeclMod) -> Result<Self::Output> {
            Ok(x)
        }
    }
    impl Ignore<ast::DeclOn<()>> for TestVisitor {}
    impl Ignore<ast::DeclVar<()>> for TestVisitor {}
    impl Ignore<ast::DeclFun<()>> for TestVisitor {}
    impl Ignore<ast::DeclType<()>> for TestVisitor {}
    impl Ignore<ast::DeclDfer<()>> for TestVisitor {}
    impl Ignore<ast::Stmt<()>> for TestVisitor {}

    fn test() {
        _ = TestVisitor.visit(Vec::<ast::Decl<()>>::new());
    }
}

type Result<T> = std::result::Result<T, CheckDiagnostics>;

pub trait Visit<T> {
    type Output;

    fn visit(&mut self, x: T) -> Result<Self::Output>;
}

/// Default implementation for [`Visit`] that simply calls [`Walk::walk`].
///
/// Prefer to use [`ast::Passthrough::pass`] if you know that every descendent of the node will always be ignored.
pub trait Ignore<T: Walk<Self>> {}

impl<T: Walk<V>, V: ?Sized + Ignore<T>> Visit<T> for V {
    type Output = T::Output;

    #[inline]
    fn visit(&mut self, x: T) -> Result<Self::Output> {
        x.walk(self)
    }
}

impl<T: ?Sized + Walk<V>, V: ?Sized + Ignore<T>> VisitRef<T> for V {
    type Output = T::Output;

    #[inline]
    fn visit_ref(&mut self, x: &T) -> Result<Self::Output> {
        x.walk(self)
    }
}

pub trait Walk<V: ?Sized> {
    type Output;

    fn walk(self, visitor: &mut V) -> Result<Self::Output>;
}

// ====== STD ======

impl<T, V: ?Sized + Visit<T>> Walk<V> for Vec<T> {
    type Output = Vec<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output> {
        self.into_iter()
            .map(|x| visitor.visit(x))
            .collect_or_acc_errs()
    }
}

impl<T, V: ?Sized + Visit<T>> Walk<V> for Box<T> {
    type Output = Box<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output> {
        Box::try_map(self, |x| visitor.visit(x))
    }
}

impl<T, V: ?Sized + Visit<T>> Walk<V> for Option<T> {
    type Output = Option<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output> {
        self.map(|x| visitor.visit(x)).transpose()
    }
}

// ====== AST ======

impl<T: HirPass, U: HirPass, V> Walk<V> for ast::Decl<T>
where
    V: ?Sized
        + Visit<ast::DeclMod, Output = ast::DeclMod>
        + Visit<ast::DeclOn<T>, Output = ast::DeclOn<U>>
        + Visit<ast::DeclVar<T>, Output = ast::DeclVar<U>>
        + Visit<ast::DeclFun<T>, Output = ast::DeclFun<U>>
        + Visit<ast::DeclType<T>, Output = ast::DeclType<U>>
        + Visit<ast::DeclDfer<T>, Output = ast::DeclDfer<U>>
        + Visit<ast::Stmt<T>, Output = ast::Stmt<U>>,
{
    type Output = ast::Decl<U>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output> {
        match self {
            Self::Mod(x) => visitor.visit(x).map(ast::Decl::Mod),
            Self::On(x) => visitor.visit(x).map(ast::Decl::On),
            Self::Var(x) => visitor.visit(x).map(ast::Decl::Var),
            Self::Fun(x) => visitor.visit(x).map(ast::Decl::Fun),
            Self::Type(x) => visitor.visit(x).map(ast::Decl::Type),
            Self::Dfer(x) => visitor.visit(x).map(ast::Decl::Dfer),
            Self::Stmt(x) => visitor.visit(x).map(ast::Decl::Stmt),
        }
    }
}

impl<T: HirPass, U: HirPass, V> Walk<V> for ast::DeclOn<T>
where
    V: ?Sized
        + Visit<ast::GenericParams<T>, Output = ast::GenericParams<U>>
        + Visit<ast::TypeExpr<T>, Output = ast::TypeExpr<U>>
        + Visit<ast::IffClause<T>, Output = ast::IffClause<U>>
        + Visit<ast::BlockStmt<T>, Output = ast::BlockStmt<U>>,
{
    type Output = ast::DeclOn<U>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output> {
        let Self {
            kw,
            params,
            ty,
            iff,
            body,
        } = self;
        let params = params.walk(visitor);
        let ty = visitor.visit(ty);
        let iff = iff.walk(visitor);
        let body = visitor.visit(body);
        Ok(ast::DeclOn {
            kw,
            params: params?,
            ty: ty?,
            iff: iff?,
            body: body?,
        })
    }
}

impl<T: HirPass, U: HirPass, V> Walk<V> for ast::DeclVar<T>
where
    V: ?Sized
        + Visit<ast::BindingPattern<T>, Output = ast::BindingPattern<U>>
        + Visit<ast::TypeAnnotation<T>, Output = ast::TypeAnnotation<U>>
        + Visit<ast::Assignment<T>, Output = ast::Assignment<U>>,
{
    type Output = ast::DeclVar<U>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output> {
        let Self {
            kw,
            kw_span,
            binding,
            ty,
            assignment,
            semi,
        } = self;
        let binding = visitor.visit(binding);
        let ty = ty.walk(visitor);
        let assignment = assignment.walk(visitor);
        Ok(ast::DeclVar {
            kw,
            kw_span,
            binding: binding?,
            ty: ty?,
            assignment: assignment?,
            semi,
        })
    }
}

impl<T: HirPass, U: HirPass, V> Walk<V> for ast::DeclFun<T>
where
    V: ?Sized
        + Visit<ast::FnSignature<T>, Output = ast::FnSignature<U>>
        + Visit<ast::FunBody<T>, Output = ast::FunBody<U>>,
{
    type Output = ast::DeclFun<U>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output> {
        let Self { head, body } = self;
        let head = visitor.visit(head);
        let body = visitor.visit(body);
        Ok(ast::DeclFun {
            head: head?,
            body: body?,
        })
    }
}

impl<T: HirPass, U: HirPass, V> Walk<V> for ast::GenericParams<T>
where
    V: ?Sized + Visit<ast::GenericParam<T>, Output = ast::GenericParam<U>>,
{
    type Output = ast::GenericParams<U>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output> {
        let Self { open, list, close } = self;
        let list = list.walk(visitor);
        Ok(ast::GenericParams {
            open,
            list: list?,
            close,
        })
    }
}

impl<T: HirPass, U: HirPass, V> Walk<V> for ast::GenericParam<T>
where
    V: ?Sized + Visit<ast::TypeParam<T>, Output = ast::TypeParam<U>>,
{
    type Output = ast::GenericParam<U>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output> {
        match self {
            Self::Type(x) => visitor.visit(x).map(ast::GenericParam::Type),
        }
    }
}
