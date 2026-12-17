use crate::{
    error::CheckDiagnostics,
    parse::ast::{self, HirPass},
    util::OrAllErrsExt as _,
};

#[cfg(debug_assertions)]
mod test {
    use super::*;

    struct TestVisitor;

    impl Visit<ast::Decl<()>> for TestVisitor {
        type Output = ast::Decl<()>;
    }

    impl Visit<ast::DeclMod> for TestVisitor {
        type Output = ast::DeclMod;
    }

    fn test() {
        _ = Vec::<ast::Decl<()>>::new().walk(&mut TestVisitor);
    }
}

type Result<T> = std::result::Result<T, CheckDiagnostics>;

/// Default implementation for [`Visit`] that simply calls [`Walk::walk`].
///
/// Prefer to use [`ast::Passthrough::pass`] if you know that every descendent of the node will always be ignored.
pub trait DefaultVisit<V: ?Sized> {
    type Output;

    fn default_visit(self, visitor: &mut V) -> Result<Self>
    where
        Self: Sized;
}

impl<T: Walk<V>, V: ?Sized> DefaultVisit<V> for T {
    type Output = T::Output;

    fn default_visit(self, visitor: &mut V) -> Result<Self>
    where
        Self: Sized,
    {
        self.walk(visitor)
    }
}

pub trait Visit<T: DefaultVisit<Self>> {
    fn visit(&mut self, x: T) -> Result<T::Output> {
        T::Output::default_visit(x, self)
    }
}

pub trait Walk<V: ?Sized> {
    type Output;

    /// Visit the children of this node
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

impl<const N: usize, T, V: ?Sized + Visit<T>> Walk<V> for [T; N] {
    type Output = [V::Output; N];

    fn walk(self, visitor: &mut V) -> Result<Self::Output> {
        self.map(|x| visitor.visit(x))
            .try_map(std::convert::identity)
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

impl<V: ?Sized> DefaultVisit<Self, V> for ast::DeclMod {
    fn default_visit(x: T, visitor: &mut V) -> Result<Self>
    where
        Self: Sized,
    {
        x.walk(visitor)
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
