use crate::{
    analyzer::types::bounds::Combinator,
    error::ExpectedToken,
    highlight::syntax::{GetSyntax as _, Syntax},
    lex::token::{Operator, TokenKind, keyword::Keyword, punc::OpSide},
    src_code::span::{FileId, RelSpan, uspan},
};

// TODO: exact-lexeme RelSpans could be replaced with uspans

pub trait HirPass: std::fmt::Debug + Clone + PartialEq {
    type ModDcl: std::fmt::Debug + Clone + PartialEq;
    type VarDcl: std::fmt::Debug + Clone + PartialEq;
    type MbrDcl: std::fmt::Debug + Clone + PartialEq;
    type FunDcl: std::fmt::Debug + Clone + PartialEq;
    type TyDcl: std::fmt::Debug + Clone + PartialEq;
    type LblDcl: std::fmt::Debug + Clone + PartialEq;
    type VarRef: std::fmt::Debug + Clone + PartialEq;
    type MbrRef: std::fmt::Debug + Clone + PartialEq;
    type FunRef: std::fmt::Debug + Clone + PartialEq;
    type TyRef: std::fmt::Debug + Clone + PartialEq;
    type LblRef: std::fmt::Debug + Clone + PartialEq;
    type LitVal: std::fmt::Debug + Clone + PartialEq;
}

impl HirPass for () {
    type ModDcl = ();
    type VarDcl = ();
    type MbrDcl = ();
    type FunDcl = ();
    type TyDcl = ();
    type LblDcl = ();
    type VarRef = ();
    type MbrRef = ();
    type FunRef = ();
    type TyRef = ();
    type LblRef = ();
    type LitVal = ();
}

pub trait Expectable {
    const EXPECTED: ExpectedToken;
}

/// MUST implement either [`Self::span`] or BOTH [`Self::span_start`] and [`Self::span_end`]
pub trait AstNode {
    #[inline]
    fn span_start(&self) -> uspan {
        self.span().start
    }

    #[inline]
    fn span_end(&self) -> uspan {
        self.span().end
    }

    #[inline]
    fn span(&self) -> RelSpan {
        let start = self.span_start();
        let end = self.span_end();
        debug_assert!(
            start <= end,
            "span should be ordered\
            \n start: {start}\
            \n   end: {end}"
        );
        RelSpan(std::range::Range { start, end })
    }
}

pub trait VisitSpans<F: FnMut(RelSpan, Syntax)> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F);
}

pub trait PassFrom<T> {
    fn pass_from(value: T) -> Self;
}

pub trait PassInto<U> {
    fn pass(self) -> U;
}

impl<T, U: PassFrom<T>> PassInto<U> for T {
    fn pass(self) -> U {
        U::pass_from(self)
    }
}

impl<T, U> PassFrom<Vec<T>> for Vec<U>
where
    T: PassInto<U>,
{
    fn pass_from(value: Vec<T>) -> Self {
        Vec::from_iter(value.into_iter().map(T::pass))
    }
}

// TODO: what about unsized?
impl<T, U> PassFrom<Box<T>> for Box<U>
where
    T: PassInto<U>,
{
    fn pass_from(value: Box<T>) -> Self {
        Box::new((*value).pass())
    }
}

impl<T, U> PassFrom<Option<T>> for Option<U>
where
    T: PassInto<U>,
{
    fn pass_from(value: Option<T>) -> Self {
        value.map(T::pass)
    }
}

impl AstNode for RelSpan {
    fn span(&self) -> RelSpan {
        *self
    }
}

pub trait ExpectableExt: Sized {
    type Item;

    fn ok_or_expected(self) -> Result<Self::Item, ExpectedToken>;
}

impl<T: Expectable> ExpectableExt for Option<T> {
    type Item = T;

    fn ok_or_expected(self) -> Result<Self::Item, ExpectedToken> {
        self.ok_or(T::EXPECTED)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum ExprPrecedence {
    #[default]
    Statement,
    Assignment,
    Or,
    Xor,
    And,
    Equality,
    Comparison,
    Shift,
    Term,
    Factor,
    UnaryPre,
    Exponent,
    Conversion,
    UnaryPost,
    MemberAccess,
    Primary,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Binary<T: HirPass> {
    pub lhs: Expr<T>,
    pub op: Operator,
    pub op_span: RelSpan,
    pub rhs: Expr<T>,
}

impl<T: HirPass, U: HirPass> PassFrom<Binary<T>> for Binary<U>
where
    Expr<T>: PassInto<Expr<U>>,
{
    fn pass_from(
        Binary {
            lhs,
            op,
            op_span,
            rhs,
        }: Binary<T>,
    ) -> Self {
        Self {
            lhs: lhs.pass(),
            op,
            op_span,
            rhs: rhs.pass(),
        }
    }
}

impl<T: HirPass> AstNode for Binary<T> {
    fn span_start(&self) -> uspan {
        self.lhs.span_start()
    }

    fn span_end(&self) -> uspan {
        self.rhs.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Binary<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            ref lhs,
            op,
            op_span,
            ref rhs,
        } = self;
        lhs.visit_spans(None, brack_depth, visit);
        visit(op_span, op.syntax());
        rhs.visit_spans(None, brack_depth, visit);
    }
}

impl<T: HirPass> Binary<T> {
    pub const fn precedence(&self) -> ExprPrecedence {
        if matches!(self.op, Operator::Sub) {
            ExprPrecedence::Term
        } else {
            self.op.precedence()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Unary<T: HirPass> {
    pub op: Operator,
    pub op_span: RelSpan,
    pub operand: Expr<T>,
    pub side: OpSide,
}

impl<T: HirPass, U: HirPass> PassFrom<Unary<T>> for Unary<U>
where
    Expr<T>: PassInto<Expr<U>>,
{
    fn pass_from(
        Unary {
            op,
            op_span,
            operand,
            side,
        }: Unary<T>,
    ) -> Self {
        Self {
            op,
            op_span,
            operand: operand.pass(),
            side,
        }
    }
}

impl<T: HirPass> AstNode for Unary<T> {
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

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Unary<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            op,
            op_span,
            ref operand,
            side,
        } = self;
        let op_syn = op.syntax();
        match side {
            OpSide::Postfix => {
                operand.visit_spans(None, brack_depth, visit);
                visit(op_span, op_syn);
            }
            OpSide::Prefix => {
                visit(op_span, op_syn);
                operand.visit_spans(None, brack_depth, visit);
            }
        }
    }
}

impl<T: HirPass> Unary<T> {
    pub const fn precedence(&self) -> ExprPrecedence {
        if matches!(self.op, Operator::Neg) {
            ExprPrecedence::UnaryPre
        } else {
            self.op.precedence()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Subscript<T: HirPass> {
    pub arr: Expr<T>,
    /// `[`
    pub open: RelSpan,
    pub index: Expr<T>,
    /// `]`
    pub close: RelSpan,
}

impl<T: HirPass, U: HirPass> PassFrom<Subscript<T>> for Subscript<U>
where
    Expr<T>: PassInto<Expr<U>>,
{
    fn pass_from(
        Subscript {
            arr,
            open,
            index,
            close,
        }: Subscript<T>,
    ) -> Self {
        Self {
            arr: arr.pass(),
            open,
            index: index.pass(),
            close,
        }
    }
}

impl<T: HirPass> AstNode for Subscript<T> {
    fn span_start(&self) -> uspan {
        self.arr.span_start()
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Subscript<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            ref arr,
            open,
            ref index,
            close,
        } = self;
        arr.visit_spans(None, brack_depth, visit);
        visit(open, Syntax::Bracket(brack_depth));
        index.visit_spans(None, brack_depth.wrapping_add(1), visit);
        visit(close, Syntax::Bracket(brack_depth));
    }
}

impl<T: HirPass> Subscript<T> {
    pub const fn precedence() -> ExprPrecedence {
        ExprPrecedence::UnaryPost
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FnCall<T: HirPass> {
    pub fun: Expr<T>,
    /// `(`
    pub open: RelSpan,
    /// Comma-separated, but the commas arent kept
    pub args: Vec<Expr<T>>,
    /// `)`
    pub close: RelSpan,
}

impl<T: HirPass, U: HirPass> PassFrom<FnCall<T>> for FnCall<U>
where
    Expr<T>: PassInto<Expr<U>>,
{
    fn pass_from(
        FnCall {
            fun,
            open,
            args,
            close,
        }: FnCall<T>,
    ) -> Self {
        Self {
            fun: fun.pass(),
            open,
            args: args.pass(),
            close,
        }
    }
}

impl<T: HirPass> AstNode for FnCall<T> {
    fn span_start(&self) -> uspan {
        self.fun.span_start()
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for FnCall<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            ref fun,
            open,
            ref args,
            close,
        } = self;
        fun.visit_spans(Some(Syntax::Callable), brack_depth, visit);
        visit(open, Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for arg in args {
            arg.visit_spans(None, inner_depth, visit);
        }
        visit(close, Syntax::Bracket(brack_depth));
    }
}

impl<T: HirPass> FnCall<T> {
    pub const fn precedence() -> ExprPrecedence {
        ExprPrecedence::UnaryPost
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Grouping<T: HirPass> {
    /// `(`
    pub open: RelSpan,
    pub expr: Expr<T>,
    /// `)`
    pub close: RelSpan,
}

impl<T: HirPass, U: HirPass> PassFrom<Grouping<T>> for Grouping<U>
where
    Expr<T>: PassInto<Expr<U>>,
{
    fn pass_from(Grouping { open, expr, close }: Grouping<T>) -> Self {
        Self {
            open,
            expr: expr.pass(),
            close,
        }
    }
}

impl<T: HirPass> AstNode for Grouping<T> {
    fn span_start(&self) -> uspan {
        self.open.start
    }

    fn span_end(&self) -> uspan {
        self.open.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Grouping<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            open,
            ref expr,
            close,
        } = self;
        visit(open, Syntax::Bracket(brack_depth));
        expr.visit_spans(hint, brack_depth.wrapping_add(1), visit);
        visit(close, Syntax::Bracket(brack_depth));
    }
}

impl<T: HirPass> Expectable for Grouping<T> {
    const EXPECTED: ExpectedToken = ExpectedToken::ParenExpr;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sequence<T: HirPass> {
    /// `[`
    pub open: RelSpan,
    /// Comma-separated list (commas are not stored)
    pub items: Vec<Expr<T>>,
    /// `]`
    pub close: RelSpan,
}

impl<T: HirPass, U: HirPass> PassFrom<Sequence<T>> for Sequence<U>
where
    Expr<T>: PassInto<Expr<U>>,
{
    fn pass_from(Sequence { open, items, close }: Sequence<T>) -> Self {
        Self {
            open,
            items: items.pass(),
            close,
        }
    }
}

impl<T: HirPass> AstNode for Sequence<T> {
    fn span_start(&self) -> uspan {
        self.open.start
    }

    fn span_end(&self) -> uspan {
        self.open.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Sequence<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            open,
            ref items,
            close,
        } = self;
        visit(open, Syntax::Bracket(brack_depth));
        for item in items {
            item.visit_spans(None, brack_depth.wrapping_add(1), visit);
        }
        visit(close, Syntax::Bracket(brack_depth));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum OrTypeKeyword {
    #[default]
    None,
    Nevr,
    Fail,
}

impl Expectable for OrTypeKeyword {
    const EXPECTED: ExpectedToken = ExpectedToken::OrType;
}

impl OrTypeKeyword {
    pub const fn new(value: Keyword) -> Option<Self> {
        Some(match value {
            Keyword::None => Self::None,
            Keyword::Nevr => Self::Nevr,
            Keyword::Fail => Self::Fail,
            _ => return None,
        })
    }

    pub const fn to_keyword(self) -> Keyword {
        match self {
            Self::None => Keyword::None,
            Self::Nevr => Keyword::Nevr,
            Self::Fail => Keyword::Fail,
        }
    }

    pub const fn as_str(self) -> &'static str {
        self.to_keyword().as_str()
    }
}
impl TryFrom<Keyword> for OrTypeKeyword {
    type Error = ();

    fn try_from(value: Keyword) -> Result<Self, Self::Error> {
        Self::new(value).ok_or(())
    }
}

impl TryFrom<TokenKind> for OrTypeKeyword {
    type Error = ();

    fn try_from(value: TokenKind) -> Result<Self, Self::Error> {
        if let TokenKind::Keyword(value) = value {
            Self::try_from(value)
        } else {
            Err(())
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum TypenameKeyword {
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

/// TODO: link this to [`Keyword::is_type()`]
impl TypenameKeyword {
    pub const fn new(value: Keyword) -> Option<Self> {
        Some(match value {
            Keyword::None => Self::None,
            Keyword::Nevr => Self::Nevr,
            Keyword::Fail => Self::Fail,
            Keyword::Bool => Self::Bool,
            Keyword::Byte => Self::Byte,
            Keyword::Uint => Self::Uint,
            Keyword::Sint => Self::Sint,
            Keyword::Flpt => Self::Flpt,
            Keyword::Char => Self::Char,
            Keyword::Text => Self::Text,
            _ => return None,
        })
    }

    pub const fn to_keyword(self) -> Keyword {
        match self {
            Self::None => Keyword::None,
            Self::Nevr => Keyword::Nevr,
            Self::Fail => Keyword::Fail,
            Self::Bool => Keyword::Bool,
            Self::Byte => Keyword::Byte,
            Self::Uint => Keyword::Uint,
            Self::Sint => Keyword::Sint,
            Self::Flpt => Keyword::Flpt,
            Self::Char => Keyword::Char,
            Self::Text => Keyword::Text,
        }
    }

    pub const fn as_str(self) -> &'static str {
        self.to_keyword().as_str()
    }
}

impl std::fmt::Display for TypenameKeyword {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        self.as_str().fmt(f)
    }
}

impl TryFrom<Keyword> for TypenameKeyword {
    type Error = ();

    fn try_from(value: Keyword) -> Result<Self, Self::Error> {
        Self::new(value).ok_or(())
    }
}

impl TryFrom<TokenKind> for TypenameKeyword {
    type Error = ();

    fn try_from(value: TokenKind) -> Result<Self, Self::Error> {
        if let TokenKind::Keyword(value) = value {
            Self::try_from(value)
        } else {
            Err(())
        }
    }
}

impl TryFrom<Keyword> for Option<TypenameKeyword> {
    type Error = ();

    fn try_from(value: Keyword) -> Result<Self, Self::Error> {
        TypenameKeyword::new(value).map(Some).ok_or(())
    }
}

impl TryFrom<TokenKind> for Option<TypenameKeyword> {
    type Error = ();

    fn try_from(value: TokenKind) -> Result<Self, Self::Error> {
        match value {
            TokenKind::Ident => Ok(None),
            TokenKind::Keyword(value) => Self::try_from(value),
            _ => Err(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypeParam<T: HirPass> {
    pub ident: RelSpan,
    // TBD: should parameters have their own ID type?
    pub id: T::TyDcl,
}

impl<T: HirPass, U: HirPass<TyDcl = T::TyDcl>> PassFrom<TypeParam<T>> for TypeParam<U> {
    fn pass_from(TypeParam { ident, id }: TypeParam<T>) -> Self {
        Self { ident, id }
    }
}

impl<T: HirPass> AstNode for TypeParam<T> {
    fn span(&self) -> RelSpan {
        self.ident
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for TypeParam<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, _brack_depth: u8, visit: &mut F) {
        let &Self { ident, id: _ } = self;
        visit(ident, Syntax::Typename);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GenericParam<T: HirPass> {
    Type(TypeParam<T>),
    // TODO: constant
}

impl<T: HirPass, U: HirPass> PassFrom<GenericParam<T>> for GenericParam<U>
where
    TypeParam<T>: PassInto<TypeParam<U>>,
{
    fn pass_from(value: GenericParam<T>) -> Self {
        match value {
            GenericParam::Type(x) => Self::Type(x.pass()),
        }
    }
}

impl<T: HirPass> AstNode for GenericParam<T> {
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

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for GenericParam<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        match self {
            Self::Type(x) => x.visit_spans(None, brack_depth, visit),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GenericParams<T: HirPass> {
    /// `<`
    pub open: RelSpan,
    pub list: Vec<GenericParam<T>>,
    /// `>`
    pub close: RelSpan,
}

impl<T: HirPass, U: HirPass> PassFrom<GenericParams<T>> for GenericParams<U>
where
    GenericParam<T>: PassInto<GenericParam<U>>,
{
    fn pass_from(GenericParams { open, list, close }: GenericParams<T>) -> Self {
        Self {
            open,
            list: list.pass(),
            close,
        }
    }
}

impl<T: HirPass> AstNode for GenericParams<T> {
    fn span_start(&self) -> uspan {
        self.open.start
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for GenericParams<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            open,
            ref list,
            close,
        } = self;
        visit(open, Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for item in list {
            item.visit_spans(None, inner_depth, visit);
        }
        visit(close, Syntax::Bracket(brack_depth));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GenericArgs<T: HirPass> {
    /// `<`
    pub open: RelSpan,
    pub list: Vec<TypeExpr<T>>,
    /// `>`
    pub close: RelSpan,
}

impl<T: HirPass, U: HirPass> PassFrom<GenericArgs<T>> for GenericArgs<U>
where
    TypeExpr<T>: PassInto<TypeExpr<U>>,
{
    fn pass_from(GenericArgs { open, list, close }: GenericArgs<T>) -> Self {
        Self {
            open,
            list: list.pass(),
            close,
        }
    }
}

impl<T: HirPass> AstNode for GenericArgs<T> {
    fn span_start(&self) -> uspan {
        self.open.start
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for GenericArgs<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            open,
            ref list,
            close,
        } = self;
        visit(open, Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for item in list {
            item.visit_spans(None, inner_depth, visit);
        }
        visit(close, Syntax::Bracket(brack_depth));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypeBoundClause<T: HirPass> {
    pub ty: TypeExpr<T>,
    /// `:`
    pub colon: RelSpan,
    pub bound: TypeBound<T>,
}

impl<T: HirPass, U: HirPass> PassFrom<TypeBoundClause<T>> for TypeBoundClause<U>
where
    TypeExpr<T>: PassInto<TypeExpr<U>>,
    TypeBound<T>: PassInto<TypeBound<U>>,
{
    fn pass_from(TypeBoundClause { ty, colon, bound }: TypeBoundClause<T>) -> Self {
        Self {
            ty: ty.pass(),
            colon,
            bound: bound.pass(),
        }
    }
}

impl<T: HirPass> AstNode for TypeBoundClause<T> {
    fn span_start(&self) -> uspan {
        self.ty.span_start()
    }

    fn span_end(&self) -> uspan {
        self.bound.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for TypeBoundClause<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            ref ty,
            colon,
            ref bound,
        } = self;
        ty.visit_spans(None, brack_depth, visit);
        visit(colon, Syntax::Normal);
        bound.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct IffClause<T: HirPass> {
    /// `<=>`
    pub iff: RelSpan,
    /// Comma separated (comma is not stored)
    pub bounds: Vec<TypeBoundClause<T>>,
}

impl<T: HirPass, U: HirPass> PassFrom<IffClause<T>> for IffClause<U>
where
    TypeBoundClause<T>: PassInto<TypeBoundClause<U>>,
{
    fn pass_from(IffClause { iff, bounds }: IffClause<T>) -> Self {
        Self {
            iff,
            bounds: bounds.pass(),
        }
    }
}

impl<T: HirPass> AstNode for IffClause<T> {
    fn span_start(&self) -> uspan {
        self.iff.start
    }

    fn span_end(&self) -> uspan {
        self.bounds
            .last()
            .map_or(self.iff.end, TypeBoundClause::span_end)
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for IffClause<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { iff, ref bounds } = self;
        visit(iff, Syntax::Keyword);
        for bound in bounds {
            bound.visit_spans(None, brack_depth, visit);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrimitiveType {
    pub ty: TypenameKeyword,
    pub span: RelSpan,
}

impl AstNode for PrimitiveType {
    fn span(&self) -> RelSpan {
        self.span
    }
}

impl<F: FnMut(RelSpan, Syntax)> VisitSpans<F> for PrimitiveType {
    fn visit_spans(&self, _hint: Option<Syntax>, _brack_depth: u8, visit: &mut F) {
        let &Self { ty: _, span } = self;
        visit(span, Syntax::Primitive);
    }
}

/// Alias for [`Variable`]
pub type Typename<T> = Variable<T>;

#[derive(Debug, Clone, PartialEq)]
pub struct TypeInstance<T: HirPass> {
    pub name: Typename<T::TyRef>,
    pub args: Option<GenericArgs<T>>,
}

impl<T: HirPass, U: HirPass<TyRef = T::TyRef>> PassFrom<TypeInstance<T>> for TypeInstance<U>
where
    GenericArgs<T>: PassInto<GenericArgs<U>>,
{
    fn pass_from(TypeInstance { name, args }: TypeInstance<T>) -> Self {
        Self {
            name,
            args: args.pass(),
        }
    }
}

impl<T: HirPass> Expectable for TypeInstance<T> {
    const EXPECTED: ExpectedToken = ExpectedToken::Typename;
}

impl<T: HirPass> AstNode for TypeInstance<T> {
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

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for TypeInstance<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let Self { name, args } = self;
        name.visit_spans(Some(hint.unwrap_or(Syntax::Typename)), brack_depth, visit);
        if let Some(args) = args {
            args.visit_spans(None, brack_depth, visit);
        }
    }
}

/// Fallible Type
#[derive(Debug, Clone, PartialEq)]
pub struct FallType<T: HirPass> {
    pub then_ty: Box<TypeExpr<T>>,
    // `|`
    pub pipe: RelSpan,
    // `none`, `fail`, or `nevr`
    pub ty: OrTypeKeyword,
    pub ty_span: RelSpan,
}

impl<T: HirPass, U: HirPass> PassFrom<FallType<T>> for FallType<U>
where
    TypeExpr<T>: PassInto<TypeExpr<U>>,
{
    fn pass_from(
        FallType {
            then_ty,
            pipe,
            ty,
            ty_span,
        }: FallType<T>,
    ) -> Self {
        Self {
            then_ty: then_ty.pass(),
            pipe,
            ty,
            ty_span,
        }
    }
}

impl<T: HirPass> AstNode for FallType<T> {
    fn span_start(&self) -> uspan {
        self.then_ty.span_start()
    }

    fn span_end(&self) -> uspan {
        self.ty_span.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for FallType<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            ref then_ty,
            pipe,
            ty: _,
            ty_span,
        } = self;
        then_ty.visit_spans(None, brack_depth, visit);
        visit(pipe, Syntax::Keyword); // TBD: what syntax should this be?
        visit(ty_span, Syntax::Primitive);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RefType<T: HirPass> {
    /// `@`
    pub sym: RelSpan,
    // TBD: reference mutability?
    pub ty: Box<TypeExpr<T>>,
}

impl<T: HirPass, U: HirPass> PassFrom<RefType<T>> for RefType<U>
where
    TypeExpr<T>: PassInto<TypeExpr<U>>,
{
    fn pass_from(RefType { sym, ty }: RefType<T>) -> Self {
        Self { sym, ty: ty.pass() }
    }
}

impl<T: HirPass> AstNode for RefType<T> {
    fn span_start(&self) -> uspan {
        self.sym.span_start()
    }

    fn span_end(&self) -> uspan {
        self.ty.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for RefType<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { sym, ref ty } = self;
        visit(sym, Syntax::Keyword); // TBD: what syntax should this be?
        ty.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArrCount<T: HirPass> {
    /// `;`
    pub semi: RelSpan,
    pub count: Expr<T>,
}

impl<T: HirPass, U: HirPass> PassFrom<ArrCount<T>> for ArrCount<U>
where
    Expr<T>: PassInto<Expr<U>>,
{
    fn pass_from(ArrCount { semi, count }: ArrCount<T>) -> Self {
        Self {
            semi,
            count: count.pass(),
        }
    }
}

impl<T: HirPass> AstNode for ArrCount<T> {
    fn span_start(&self) -> uspan {
        self.semi.start
    }

    fn span_end(&self) -> uspan {
        self.count.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ArrCount<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { semi, ref count } = self;
        visit(semi, Syntax::Normal);
        count.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViewType<T: HirPass> {
    /// `[`
    pub open: RelSpan,
    pub item: Box<TypeExpr<T>>,
    pub count: Option<ArrCount<T>>,
    /// `]`
    pub close: RelSpan,
}

impl<T: HirPass, U: HirPass> PassFrom<ViewType<T>> for ViewType<U>
where
    TypeExpr<T>: PassInto<TypeExpr<U>>,
    ArrCount<T>: PassInto<ArrCount<U>>,
{
    fn pass_from(
        ViewType {
            open,
            item,
            count,
            close,
        }: ViewType<T>,
    ) -> Self {
        Self {
            open,
            item: item.pass(),
            count: count.pass(),
            close,
        }
    }
}

impl<T: HirPass> AstNode for ViewType<T> {
    fn span_start(&self) -> uspan {
        self.open.start
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ViewType<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            open,
            ref item,
            ref count,
            close,
        } = self;
        visit(open, Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        item.visit_spans(None, inner_depth, visit);
        if let Some(count) = count {
            count.visit_spans(None, inner_depth, visit);
        }
        visit(close, Syntax::Bracket(brack_depth));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroupedType<T: HirPass> {
    /// `<`
    pub open: RelSpan,
    pub inner: TypeExpr<T>,
    /// `>`
    pub close: RelSpan,
}

impl<T: HirPass, U: HirPass> PassFrom<GroupedType<T>> for GroupedType<U>
where
    TypeExpr<T>: PassInto<TypeExpr<U>>,
{
    fn pass_from(GroupedType { open, inner, close }: GroupedType<T>) -> Self {
        Self {
            open,
            inner: inner.pass(),
            close,
        }
    }
}

impl<T: HirPass> AstNode for GroupedType<T> {
    fn span_start(&self) -> uspan {
        self.open.span_start()
    }

    fn span_end(&self) -> uspan {
        self.close.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for GroupedType<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            open,
            ref inner,
            close,
        } = self;
        visit(open, Syntax::Bracket(brack_depth));
        inner.visit_spans(
            Some(hint.unwrap_or(Syntax::Typename)),
            brack_depth.wrapping_add(1),
            visit,
        );
        visit(close, Syntax::Bracket(brack_depth));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AssocTypeSource<T: HirPass> {
    Simple(Typename<T::TyRef>),
    Grouped(GroupedType<T>),
}

impl<T: HirPass, U: HirPass<TyRef = T::TyRef>> PassFrom<AssocTypeSource<T>> for AssocTypeSource<U>
where
    TypeExpr<T>: PassInto<TypeExpr<U>>,
{
    fn pass_from(value: AssocTypeSource<T>) -> Self {
        match value {
            AssocTypeSource::Simple(x) => Self::Simple(x),
            AssocTypeSource::Grouped(x) => Self::Grouped(x.pass()),
        }
    }
}

impl<T: HirPass> AstNode for AssocTypeSource<T> {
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

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for AssocTypeSource<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        match self {
            Self::Simple(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Grouped(x) => x.visit_spans(hint, brack_depth, visit),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AssocType<T: HirPass> {
    pub base: AssocTypeSource<T>,
    /// `::`
    pub sep: RelSpan,
    pub assoc: TypeInstance<T>,
}

impl<T: HirPass, U: HirPass> PassFrom<AssocType<T>> for AssocType<U>
where
    AssocTypeSource<T>: PassInto<AssocTypeSource<U>>,
    TypeInstance<T>: PassInto<TypeInstance<U>>,
{
    fn pass_from(AssocType { base, sep, assoc }: AssocType<T>) -> Self {
        Self {
            base: base.pass(),
            sep,
            assoc: assoc.pass(),
        }
    }
}

impl<T: HirPass> AstNode for AssocType<T> {
    fn span_start(&self) -> uspan {
        self.base.span_start()
    }

    fn span_end(&self) -> uspan {
        self.assoc.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for AssocType<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            ref base,
            sep,
            ref assoc,
        } = self;
        base.visit_spans(Some(Syntax::Typename), brack_depth, visit);
        visit(sep, Syntax::Normal);
        assoc.visit_spans(hint, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FunRet<T: HirPass> {
    /// `->`
    pub arrow: RelSpan,
    pub ty: TypeExpr<T>,
}

impl<T: HirPass, U: HirPass> PassFrom<FunRet<T>> for FunRet<U>
where
    TypeExpr<T>: PassInto<TypeExpr<U>>,
{
    fn pass_from(FunRet { arrow, ty }: FunRet<T>) -> Self {
        Self {
            arrow,
            ty: ty.pass(),
        }
    }
}

impl<T: HirPass> AstNode for FunRet<T> {
    fn span_start(&self) -> uspan {
        self.arrow.start
    }

    fn span_end(&self) -> uspan {
        self.ty.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for FunRet<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { arrow, ref ty } = self;
        visit(arrow, Syntax::Normal);
        ty.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FunType<T: HirPass> {
    /// `fun`
    pub kw: RelSpan,
    /// `(`
    pub open: RelSpan,
    pub params: Vec<TypeExpr<T>>,
    /// `)`
    pub close: RelSpan,
    pub ret: Option<Box<FunRet<T>>>,
}

impl<T: HirPass, U: HirPass> PassFrom<FunType<T>> for FunType<U>
where
    TypeExpr<T>: PassInto<TypeExpr<U>>,
{
    fn pass_from(
        FunType {
            kw,
            open,
            params,
            close,
            ret,
        }: FunType<T>,
    ) -> Self {
        Self {
            kw,
            open,
            params: params.pass(),
            close,
            ret: ret.pass(),
        }
    }
}

impl<T: HirPass> AstNode for FunType<T> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        if let Some(ret) = &self.ret {
            ret.span_end()
        } else {
            self.close.end
        }
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for FunType<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            kw,
            open,
            ref params,
            close,
            ref ret,
        } = self;
        visit(kw, Syntax::Keyword);
        visit(open, Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for param in params {
            param.visit_spans(None, inner_depth, visit);
        }
        visit(close, Syntax::Bracket(brack_depth));
        if let Some(ret) = ret.as_deref() {
            ret.visit_spans(None, brack_depth, visit);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpaqueType<T: HirPass> {
    /// `:`
    pub colon: RelSpan,
    pub bound: TypeBound<T>,
}

impl<T: HirPass, U: HirPass> PassFrom<OpaqueType<T>> for OpaqueType<U>
where
    TypeExpr<T>: PassInto<TypeExpr<U>>,
{
    fn pass_from(OpaqueType { colon, bound }: OpaqueType<T>) -> Self {
        Self {
            colon,
            bound: todo!(),
        }
    }
}

impl<T: HirPass> AstNode for OpaqueType<T> {
    fn span_start(&self) -> uspan {
        self.colon.start
    }

    fn span_end(&self) -> uspan {
        self.bound.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for OpaqueType<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { colon, ref bound } = self;
        visit(colon, Syntax::Keyword);
        bound.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeExpr<T: HirPass> {
    Group(Box<GroupedType<T>>),
    Primitive(PrimitiveType),
    Instance(TypeInstance<T>),
    Fallible(FallType<T>),
    Ref(RefType<T>),
    View(ViewType<T>),
    Assoc(Box<AssocType<T>>),
    FunPtr(FunType<T>),
    Opaque(OpaqueType<T>),
}

impl<T: HirPass> AstNode for TypeExpr<T> {
    fn span_start(&self) -> uspan {
        match self {
            Self::Group(x) => x.span_start(),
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
            Self::Group(x) => x.span_end(),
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
            Self::Group(x) => x.span(),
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

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for TypeExpr<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        match self {
            Self::Group(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Primitive(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Instance(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Fallible(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Ref(x) => x.visit_spans(hint, brack_depth, visit),
            Self::View(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Assoc(x) => x.visit_spans(hint, brack_depth, visit),
            Self::FunPtr(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Opaque(x) => x.visit_spans(hint, brack_depth, visit),
        }
    }
}

impl<T: HirPass> Expectable for TypeExpr<T> {
    const EXPECTED: ExpectedToken = ExpectedToken::TypeExpr;
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComboBound<T: HirPass> {
    pub lhs: TypeBound<T>,
    pub sep: Combinator,
    pub sep_span: RelSpan,
    pub rhs: TypeBound<T>,
}

impl<T: HirPass> AstNode for ComboBound<T> {
    fn span_start(&self) -> uspan {
        self.lhs.span_start()
    }

    fn span_end(&self) -> uspan {
        self.rhs.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ComboBound<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            ref lhs,
            sep: _,
            sep_span,
            ref rhs,
        } = self;
        lhs.visit_spans(None, brack_depth, visit);
        visit(sep_span, Syntax::Normal); // TBD: should this be Normal, or Keyword?
        rhs.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NegativeBound<T: HirPass> {
    /// `!`
    pub not: RelSpan,
    pub rhs: TypeBound<T>,
}

impl<T: HirPass> AstNode for NegativeBound<T> {
    fn span_start(&self) -> uspan {
        self.not.start
    }

    fn span_end(&self) -> uspan {
        self.rhs.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for NegativeBound<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { not, ref rhs } = self;
        visit(not, Syntax::Normal);
        rhs.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExactTypeBound<T: HirPass> {
    /// `only`
    pub kw: RelSpan,
    pub ty: TypeExpr<T>,
}

impl<T: HirPass> AstNode for ExactTypeBound<T> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.ty.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ExactTypeBound<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { kw, ref ty } = self;
        visit(kw, Syntax::Keyword);
        ty.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColonBound<T: HirPass> {
    /// `:`
    pub colon: RelSpan,
    pub bound: TypeBound<T>,
}

impl<T: HirPass> AstNode for ColonBound<T> {
    fn span_start(&self) -> uspan {
        self.colon.start
    }

    fn span_end(&self) -> uspan {
        self.bound.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ColonBound<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { colon, ref bound } = self;
        visit(colon, Syntax::Normal);
        bound.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MemberBound<T: HirPass> {
    /// `has`
    pub kw: RelSpan,
    /// Identifier
    pub member: RelSpan,
    pub req: Option<ColonBound<T>>,
}

impl<T: HirPass> AstNode for MemberBound<T> {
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

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for MemberBound<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            kw,
            member,
            ref req,
        } = self;
        visit(kw, Syntax::Keyword);
        visit(member, Syntax::Param);
        if let Some(req) = &req {
            req.visit_spans(None, brack_depth, visit);
        }
    }
}

/// UNDER CONSTRUCTION
#[derive(Debug, Clone, PartialEq)]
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
}

impl<F: FnMut(RelSpan, Syntax)> VisitSpans<F> for OverloadBound {
    fn visit_spans(&self, _hint: Option<Syntax>, _brack_depth: u8, _visit: &mut F) {
        let &Self {} = self;
        todo!()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExprBound<T: HirPass> {
    /// `for`
    pub kw: RelSpan,
    /// Identifier
    pub name: RelSpan,
    pub id: T::VarDcl,
    /// `:`
    pub colon: RelSpan,
    pub expr: Expr<T>,
}

impl<T: HirPass> AstNode for ExprBound<T> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.expr.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ExprBound<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            kw,
            name,
            id: _,
            colon,
            ref expr,
        } = self;
        visit(kw, Syntax::Keyword);
        visit(name, Syntax::Param);
        visit(colon, Syntax::Keyword);
        expr.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroupedBound<T: HirPass> {
    /// `(`
    pub open: RelSpan,
    pub inner: TypeBound<T>,
    /// `)`
    pub close: RelSpan,
}

impl<T: HirPass> AstNode for GroupedBound<T> {
    fn span_start(&self) -> uspan {
        self.open.start
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for GroupedBound<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            open,
            ref inner,
            close,
        } = self;
        visit(open, Syntax::Bracket(brack_depth));
        inner.visit_spans(None, brack_depth.wrapping_add(1), visit);
        visit(close, Syntax::Bracket(brack_depth));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeBound<T: HirPass> {
    Combo(Box<ComboBound<T>>),
    Not(Box<NegativeBound<T>>),
    Exact(Box<ExactTypeBound<T>>),
    Has(Box<MemberBound<T>>),
    Shape(Box<FunType<T>>),
    Supports(Box<OverloadBound>),
    Satisfies(Box<ExprBound<T>>),
    Group(Box<GroupedBound<T>>),
}

impl<T: HirPass> AstNode for TypeBound<T> {
    fn span_start(&self) -> uspan {
        match self {
            Self::Combo(x) => x.span_start(),
            Self::Not(x) => x.span_start(),
            Self::Exact(x) => x.span_start(),
            Self::Has(x) => x.span_start(),
            Self::Shape(x) => x.span_start(),
            Self::Supports(x) => x.span_start(),
            Self::Satisfies(x) => x.span_start(),
            Self::Group(x) => x.span_start(),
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
            Self::Group(x) => x.span_end(),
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
            Self::Group(x) => x.span(),
        }
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for TypeBound<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        match self {
            Self::Combo(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Not(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Exact(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Has(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Shape(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Supports(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Satisfies(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Group(x) => x.visit_spans(hint, brack_depth, visit),
        }
    }
}

impl<T: HirPass> Expectable for TypeBound<T> {
    const EXPECTED: ExpectedToken = ExpectedToken::TypeBound;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Hash, Default)]
pub enum LiteralKind {
    #[default]
    None,
    Nevr,
    Bool(bool),
    /// Span is [`Punctuation::SubNeg`]
    Number(Option<RelSpan>),
    Char,
    Text,
    Macro,
}

impl LiteralKind {
    pub const fn new(value: TokenKind) -> Option<Self> {
        Some(match value {
            TokenKind::Keyword(Keyword::None) => Self::None,
            TokenKind::Keyword(Keyword::Nevr) => Self::Nevr,
            TokenKind::Keyword(Keyword::True) => Self::Bool(true),
            TokenKind::Keyword(Keyword::Fals) => Self::Bool(false),
            TokenKind::NumberLit => Self::Number(None),
            TokenKind::CharLit => Self::Char,
            TokenKind::TextLit => Self::Text,
            TokenKind::Macro => Self::Macro,
            _ => return None,
        })
    }

    pub const fn to_token_kind(self) -> TokenKind {
        match self {
            Self::None => TokenKind::Keyword(Keyword::None),
            Self::Nevr => TokenKind::Keyword(Keyword::Nevr),
            Self::Bool(b) => TokenKind::Keyword(if b { Keyword::True } else { Keyword::Fals }),
            Self::Number(_) => TokenKind::NumberLit,
            Self::Char => TokenKind::CharLit,
            Self::Text => TokenKind::TextLit,
            Self::Macro => TokenKind::Macro,
        }
    }
}

impl TryFrom<TokenKind> for LiteralKind {
    type Error = ();

    fn try_from(value: TokenKind) -> Result<Self, Self::Error> {
        Self::new(value).ok_or(())
    }
}

impl From<LiteralKind> for TokenKind {
    fn from(value: LiteralKind) -> Self {
        value.to_token_kind()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Literal<T: HirPass> {
    pub kind: LiteralKind,
    pub span: RelSpan,
    pub val: T::LitVal,
}

impl<T: HirPass> AstNode for Literal<T> {
    fn span(&self) -> RelSpan {
        self.span
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Literal<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, _brack_depth: u8, visit: &mut F) {
        let &Self { kind, span, val: _ } = self;
        if let LiteralKind::Number(Some(neg)) = kind {
            visit(neg, Syntax::NumberLiteral);
        }
        visit(
            span,
            match kind {
                LiteralKind::None | LiteralKind::Nevr | LiteralKind::Bool(_) => {
                    Syntax::LanguageDefined
                }
                LiteralKind::Number(_) => Syntax::NumberLiteral,
                LiteralKind::Char => Syntax::CharLiteral,
                LiteralKind::Text => Syntax::TextLiteral,
                LiteralKind::Macro => Syntax::MacroName,
            },
        );
    }
}

impl<T: HirPass> Expectable for Literal<T> {
    const EXPECTED: ExpectedToken = ExpectedToken::Literal;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DirectiveKw {
    Inpt,
    Prnt,

    Read,
    Wrte,

    New,
    Rsz,
    Gro,
    Del,
}

impl DirectiveKw {
    pub const fn new(value: Keyword) -> Option<Self> {
        match value {
            Keyword::Inpt => Some(Self::Inpt),
            Keyword::Prnt => Some(Self::Prnt),

            Keyword::Read => Some(Self::Read),
            Keyword::Wrte => Some(Self::Wrte),

            Keyword::New => Some(Self::New),
            Keyword::Rsz => Some(Self::Rsz),
            Keyword::Gro => Some(Self::Gro),
            Keyword::Del => Some(Self::Del),

            _ => None,
        }
    }

    pub const fn to_keyword(self) -> Keyword {
        match self {
            Self::Inpt => Keyword::Inpt,
            Self::Prnt => Keyword::Prnt,

            Self::Read => Keyword::Read,
            Self::Wrte => Keyword::Wrte,

            Self::New => Keyword::New,
            Self::Rsz => Keyword::Rsz,
            Self::Gro => Keyword::Gro,
            Self::Del => Keyword::Del,
        }
    }

    pub const fn as_str(self) -> &'static str {
        self.to_keyword().as_str()
    }
}

impl std::fmt::Display for DirectiveKw {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        self.as_str().fmt(f)
    }
}

impl TryFrom<Keyword> for DirectiveKw {
    type Error = ();

    fn try_from(value: Keyword) -> Result<Self, Self::Error> {
        Self::new(value).ok_or(())
    }
}

impl TryFrom<TokenKind> for DirectiveKw {
    type Error = ();

    fn try_from(value: TokenKind) -> Result<Self, Self::Error> {
        if let TokenKind::Keyword(value) = value {
            Self::try_from(value)
        } else {
            Err(())
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Directive {
    pub kw: DirectiveKw,
    pub kw_span: RelSpan,
}

impl AstNode for Directive {
    fn span(&self) -> RelSpan {
        self.kw_span
    }
}

impl<F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Directive {
    fn visit_spans(&self, _hint: Option<Syntax>, _brack_depth: u8, visit: &mut F) {
        let &Self { kw, kw_span } = self;
        visit(
            kw_span,
            match kw {
                DirectiveKw::Inpt
                | DirectiveKw::Prnt
                | DirectiveKw::Read
                | DirectiveKw::Wrte
                | DirectiveKw::New
                | DirectiveKw::Rsz
                | DirectiveKw::Gro
                | DirectiveKw::Del => Syntax::LanguageDefined,
            },
        );
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModPathPart {
    /// Identifier
    pub ident: RelSpan,
    /// `::`
    pub sep: RelSpan,
}

impl AstNode for ModPathPart {
    fn span_start(&self) -> uspan {
        self.ident.start
    }

    fn span_end(&self) -> uspan {
        self.ident.end
    }
}

impl<F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ModPathPart {
    fn visit_spans(&self, hint: Option<Syntax>, _brack_depth: u8, visit: &mut F) {
        let &Self { ident, sep } = self;
        visit(ident, hint.unwrap_or(Syntax::Modname));
        visit(sep, Syntax::Normal);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Member<T> {
    /// Identifier
    pub ident: RelSpan,
    pub id: T,
}

impl<T> AstNode for Member<T> {
    fn span(&self) -> RelSpan {
        self.ident
    }
}

impl<T, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Member<T> {
    fn visit_spans(&self, hint: Option<Syntax>, _brack_depth: u8, visit: &mut F) {
        let &Self { ident, id: _ } = self;
        visit(ident, hint.unwrap_or(Syntax::Variable)); // NOTE: a member could be a function
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Variable<T> {
    /// [`None`] if `me`, otherwise not a `me` variable
    pub path: Option<Vec<ModPathPart>>,
    /// Identifier or `me`
    pub ident: RelSpan,
    pub id: T,
}

impl<T> Variable<T> {
    pub const fn is_me(&self) -> bool {
        self.path.is_none()
    }
}

impl<T> AstNode for Variable<T> {
    fn span_start(&self) -> uspan {
        self.path
            .as_ref()
            .and_then(|x| x.first())
            .map_or(self.ident.start, ModPathPart::span_start)
    }

    fn span_end(&self) -> uspan {
        self.ident.end
    }
}

impl<T, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Variable<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            ref path,
            ident,
            id: _,
        } = self;
        if let Some(path) = path {
            let mut hint = Some(Syntax::Keyword);
            for part in path {
                part.visit_spans(hint.take(), brack_depth, visit);
            }
        }
        visit(
            ident,
            if self.is_me() {
                Syntax::LanguageVariable
            } else {
                hint.unwrap_or(Syntax::Variable)
            },
        );
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum BlockExpr<T: HirPass> {
    If(Box<IfStmt<T>>),
    Pick(Box<PickStmt<T>>),
    Loop(Box<LoopBlock<T>>),
    Block(BlockStmt<T>),
}

impl<T: HirPass> AstNode for BlockExpr<T> {
    fn span_start(&self) -> uspan {
        match self {
            Self::If(x) => x.span_start(),
            Self::Pick(x) => x.span_start(),
            Self::Loop(x) => x.span_start(),
            Self::Block(x) => x.span_start(),
        }
    }
    fn span_end(&self) -> uspan {
        match self {
            Self::If(x) => x.span_end(),
            Self::Pick(x) => x.span_end(),
            Self::Loop(x) => x.span_end(),
            Self::Block(x) => x.span_end(),
        }
    }
    fn span(&self) -> RelSpan {
        match self {
            Self::If(x) => x.span(),
            Self::Pick(x) => x.span(),
            Self::Loop(x) => x.span(),
            Self::Block(x) => x.span(),
        }
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for BlockExpr<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        match self {
            Self::If(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Pick(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Loop(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Block(x) => x.visit_spans(hint, brack_depth, visit),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr<T: HirPass> {
    Block(BlockExpr<T>),
    Binary(Box<Binary<T>>),
    Unary(Box<Unary<T>>),
    Index(Box<Subscript<T>>),
    Call(Box<FnCall<T>>),
    Literal(Literal<T>),
    /// Array literal
    Sequence(Box<Sequence<T>>),
    // TODO: `rec` literal
    Directive(Directive),
    Member(Member<T::MbrRef>),
    Variable(Variable<T::VarRef>),
    Grouping(Box<Grouping<T>>),
    Type(Box<TypeExpr<T>>),
}

impl<T: HirPass> AstNode for Expr<T> {
    fn span_start(&self) -> uspan {
        match self {
            Self::Block(x) => x.span_start(),
            Self::Binary(x) => x.span_start(),
            Self::Unary(x) => x.span_start(),
            Self::Index(x) => x.span_start(),
            Self::Call(x) => x.span_start(),
            Self::Literal(x) => x.span_start(),
            Self::Sequence(x) => x.span_start(),
            Self::Directive(x) => x.span_start(),
            Self::Member(x) => x.span_start(),
            Self::Variable(x) => x.span_start(),
            Self::Grouping(x) => x.span_start(),
            Self::Type(x) => x.span_start(),
        }
    }
    fn span_end(&self) -> uspan {
        match self {
            Self::Block(x) => x.span_end(),
            Self::Binary(x) => x.span_end(),
            Self::Unary(x) => x.span_end(),
            Self::Index(x) => x.span_end(),
            Self::Call(x) => x.span_end(),
            Self::Literal(x) => x.span_end(),
            Self::Sequence(x) => x.span_end(),
            Self::Directive(x) => x.span_end(),
            Self::Member(x) => x.span_end(),
            Self::Variable(x) => x.span_end(),
            Self::Grouping(x) => x.span_end(),
            Self::Type(x) => x.span_end(),
        }
    }
    fn span(&self) -> RelSpan {
        match self {
            Self::Block(x) => x.span(),
            Self::Binary(x) => x.span(),
            Self::Unary(x) => x.span(),
            Self::Index(x) => x.span(),
            Self::Call(x) => x.span(),
            Self::Literal(x) => x.span(),
            Self::Sequence(x) => x.span(),
            Self::Directive(x) => x.span(),
            Self::Member(x) => x.span(),
            Self::Variable(x) => x.span(),
            Self::Grouping(x) => x.span(),
            Self::Type(x) => x.span(),
        }
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Expr<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        match self {
            Self::Block(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Binary(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Unary(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Index(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Call(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Literal(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Sequence(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Directive(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Member(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Variable(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Grouping(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Type(x) => x.visit_spans(hint, brack_depth, visit),
        }
    }
}

impl<T: HirPass> Expectable for Expr<T> {
    const EXPECTED: ExpectedToken = ExpectedToken::Expr;
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrStmt<T: HirPass> {
    /// `or`
    pub kw: RelSpan,
    pub body: BlockExpr<T>,
}

impl<T: HirPass> AstNode for OrStmt<T> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.body.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for OrStmt<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { kw, ref body } = self;
        visit(kw, Syntax::FlowKeyword);
        body.visit_spans(hint, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct IfStmt<T: HirPass> {
    /// `if`
    pub kw: RelSpan,
    pub pred: Expr<T>,
    pub then: BlockStmt<T>,
    pub or: Option<Box<OrStmt<T>>>,
}

impl<T: HirPass> AstNode for IfStmt<T> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        if let Some(or) = &self.or {
            or.span_end()
        } else {
            self.then.span_end()
        }
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for IfStmt<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            kw,
            ref pred,
            ref then,
            ref or,
        } = self;
        visit(kw, Syntax::FlowKeyword);
        pred.visit_spans(None, brack_depth, visit);
        then.visit_spans(hint, brack_depth, visit);
        if let Some(or) = or {
            or.visit_spans(hint, brack_depth, visit);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PickDefaultBinding<T: HirPass> {
    /// Ident
    pub name: BindingPattern<T>,
    /// `=>`
    pub arrow: RelSpan,
}

impl<T: HirPass> AstNode for PickDefaultBinding<T> {
    fn span_start(&self) -> uspan {
        self.name.span_start()
    }

    fn span_end(&self) -> uspan {
        self.arrow.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for PickDefaultBinding<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { ref name, arrow } = self;
        name.visit_spans(Some(Syntax::Variable), brack_depth, visit);
        visit(arrow, Syntax::FlowKeyword);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PickPatternDefault<T: HirPass> {
    /// `or`
    pub kw: RelSpan,
    pub bind: Option<PickDefaultBinding<T>>,
}

impl<T: HirPass> AstNode for PickPatternDefault<T> {
    fn span_start(&self) -> uspan {
        self.kw.span_start()
    }

    fn span_end(&self) -> uspan {
        if let Some(bind) = &self.bind {
            bind.span_end()
        } else {
            self.kw.span_end()
        }
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for PickPatternDefault<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { kw, ref bind } = self;
        visit(kw, Syntax::FlowKeyword);
        if let Some(bind) = bind {
            bind.visit_spans(None, brack_depth, visit);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrPattern<T: HirPass> {
    /// Must have at least 1 element.
    /// Separated by `|` (which is not stored)
    pub options: Vec<PickPatternValue<T>>,
    /// `=>`
    pub arrow: RelSpan,
}

impl<T: HirPass> AstNode for OrPattern<T> {
    fn span_start(&self) -> uspan {
        self.options
            .first()
            .expect("or-pattern should have at least 1 element")
            .span_start()
    }

    fn span_end(&self) -> uspan {
        self.arrow.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for OrPattern<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { ref options, arrow } = self;
        for option in options {
            option.visit_spans(None, brack_depth, visit);
        }
        visit(arrow, Syntax::FlowKeyword);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PickPatternValue<T: HirPass> {
    Constant(Variable<T::VarRef>),
    Literal(Literal<T>),
}

impl<T: HirPass> AstNode for PickPatternValue<T> {
    fn span_start(&self) -> uspan {
        match self {
            Self::Constant(x) => x.span_start(),
            Self::Literal(x) => x.span_start(),
        }
    }
    fn span_end(&self) -> uspan {
        match self {
            Self::Constant(x) => x.span_end(),
            Self::Literal(x) => x.span_end(),
        }
    }
    fn span(&self) -> RelSpan {
        match self {
            Self::Constant(x) => x.span(),
            Self::Literal(x) => x.span(),
        }
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for PickPatternValue<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        match self {
            Self::Constant(x) => x.visit_spans(Some(Syntax::Constant), brack_depth, visit),
            Self::Literal(x) => x.visit_spans(None, brack_depth, visit),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PickPattern<T: HirPass> {
    Values(OrPattern<T>),
    Default(PickPatternDefault<T>),
}

impl<T: HirPass> AstNode for PickPattern<T> {
    fn span_start(&self) -> crate::src_code::span::uspan {
        match self {
            Self::Values(x) => x.span_start(),
            Self::Default(x) => x.span_start(),
        }
    }
    fn span_end(&self) -> crate::src_code::span::uspan {
        match self {
            Self::Values(x) => x.span_end(),
            Self::Default(x) => x.span_end(),
        }
    }
    fn span(&self) -> crate::src_code::span::RelSpan {
        match self {
            Self::Values(x) => x.span(),
            Self::Default(x) => x.span(),
        }
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for PickPattern<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        match self {
            Self::Values(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Default(x) => x.visit_spans(hint, brack_depth, visit),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PickArm<T: HirPass> {
    pub pattern: PickPattern<T>,
    pub then: BlockExpr<T>,
}

impl<T: HirPass> AstNode for PickArm<T> {
    fn span_start(&self) -> uspan {
        self.pattern.span_start()
    }

    fn span_end(&self) -> uspan {
        self.then.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for PickArm<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let Self { pattern, then } = self;
        pattern.visit_spans(None, brack_depth, visit);
        then.visit_spans(hint, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PickStmt<T: HirPass> {
    /// `pick`
    pub kw: RelSpan,
    pub expr: Expr<T>,
    /// `{`
    pub open: RelSpan,
    pub arms: Vec<PickArm<T>>,
    /// `}`
    pub close: RelSpan,
}

impl<T: HirPass> AstNode for PickStmt<T> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.close.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for PickStmt<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            kw,
            ref expr,
            open,
            ref arms,
            close,
        } = self;
        visit(kw, Syntax::FlowKeyword);
        expr.visit_spans(None, brack_depth, visit);
        visit(open, Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for arm in arms {
            arm.visit_spans(hint, inner_depth, visit);
        }
        visit(close, Syntax::Bracket(brack_depth));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DferParam<T: HirPass> {
    /// `(`
    pub open: RelSpan,
    pub param: BindingPattern<T>,
    /// `)`
    pub close: RelSpan,
}

impl<T: HirPass> AstNode for DferParam<T> {
    fn span_start(&self) -> uspan {
        self.open.start
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for DferParam<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            open,
            ref param,
            close,
        } = self;
        visit(open, Syntax::Bracket(brack_depth));
        param.visit_spans(None, brack_depth.wrapping_add(1), visit);
        visit(close, Syntax::Bracket(brack_depth));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeclDfer<T: HirPass> {
    /// `dfer`
    pub kw: RelSpan,
    pub param: Option<DferParam<T>>,
    pub on_pop: BlockStmt<T>,
}

impl<T: HirPass> AstNode for DeclDfer<T> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.on_pop.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for DeclDfer<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            kw,
            ref param,
            ref on_pop,
        } = self;
        visit(kw, Syntax::FlowKeyword);
        if let Some(param) = param {
            param.visit_spans(Some(Syntax::Param), brack_depth, visit);
        }
        on_pop.visit_spans(hint, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LoopKind<T: HirPass> {
    /// `kw` is `loop`
    Loop,

    /// `kw` is `cord`
    Cord,

    /// `kw` is `rep`
    Rep {
        /// The condition on which the loop will continue
        pred: Expr<T>,
    },

    /// `kw` is `for`
    For {
        /// The variable `iter` items are stored in
        bind: BindingPattern<T>,
        /// `in`
        in_kw: RelSpan,
        /// An expression which produces an iterable value
        /// (i.e. a value which overloads `++`)
        iter: Expr<T>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoopBlock<T: HirPass> {
    pub label: Option<ScopeLabel<T>>,
    /// variant-dependent
    pub kw: RelSpan,
    pub kind: LoopKind<T>,
    /// the code that gets repeated
    pub block: BlockStmt<T>,
}

impl<T: HirPass> AstNode for LoopBlock<T> {
    fn span_start(&self) -> uspan {
        if let Some(label) = &self.label {
            label.span_start()
        } else {
            self.kw.start
        }
    }

    fn span_end(&self) -> uspan {
        self.block.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for LoopBlock<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            ref label,
            kw,
            ref kind,
            ref block,
        } = self;
        if let Some(label) = label {
            label.visit_spans(None, brack_depth, visit);
        }
        visit(kw, Syntax::FlowKeyword);
        match kind {
            LoopKind::Loop | LoopKind::Cord => {}
            LoopKind::Rep { pred } => {
                pred.visit_spans(None, brack_depth, visit);
            }
            LoopKind::For { bind, in_kw, iter } => {
                bind.visit_spans(Some(Syntax::Variable), brack_depth, visit);
                visit(*in_kw, Syntax::FlowKeyword);
                iter.visit_spans(Some(Syntax::Variable), brack_depth, visit);
            }
        }
        block.visit_spans(
            match kind {
                LoopKind::Loop | LoopKind::Cord => hint,
                LoopKind::Rep { .. } | LoopKind::For { .. } => None,
            },
            brack_depth,
            visit,
        );
    }
}

impl<T: HirPass> Expectable for LoopBlock<T> {
    const EXPECTED: ExpectedToken = ExpectedToken::LoopBlock;
}

#[derive(Debug, Clone, PartialEq)]
pub struct FailStmt<T: HirPass> {
    /// `fail`
    pub kw: RelSpan,
    pub value: Option<Expr<T>>,
    /// `;`
    pub semi: RelSpan,
}

impl<T: HirPass> AstNode for FailStmt<T> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.semi.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for FailStmt<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            kw,
            ref value,
            semi,
        } = self;
        visit(kw, Syntax::FlowKeyword);
        if let Some(value) = value {
            value.visit_spans(None, brack_depth, visit);
        }
        visit(semi, Syntax::Normal);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GiveStmt<T: HirPass> {
    /// `give`
    pub kw: RelSpan,
    pub value: Option<Expr<T>>,
    /// `;`
    pub semi: RelSpan,
}

impl<T: HirPass> AstNode for GiveStmt<T> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.semi.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for GiveStmt<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            kw,
            ref value,
            semi,
        } = self;
        visit(kw, Syntax::FlowKeyword);
        if let Some(value) = value {
            value.visit_spans(None, brack_depth, visit);
        }
        visit(semi, Syntax::Normal);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EmitStmt<T: HirPass> {
    /// `emit`
    pub kw: RelSpan,
    pub value: Option<Expr<T>>,
    /// `;`
    pub semi: RelSpan,
}

impl<T: HirPass> AstNode for EmitStmt<T> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.semi.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for EmitStmt<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            kw,
            ref value,
            semi,
        } = self;
        visit(kw, Syntax::FlowKeyword);
        if let Some(value) = value {
            value.visit_spans(None, brack_depth, visit);
        }
        visit(semi, Syntax::Normal);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DoneStmt<T: HirPass> {
    /// `done`
    pub kw: RelSpan,
    pub label: Option<Label<T::LblRef>>,
    pub value: Option<Expr<T>>,
    /// `;`
    pub semi: RelSpan,
}

impl<T: HirPass> AstNode for DoneStmt<T> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.semi.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for DoneStmt<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            kw,
            ref label,
            ref value,
            semi,
        } = self;
        visit(kw, Syntax::FlowKeyword);
        if let Some(label) = label {
            label.visit_spans(None, brack_depth, visit);
        }
        if let Some(value) = value {
            value.visit_spans(None, brack_depth, visit);
        }
        visit(semi, Syntax::Normal);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SkipRedo {
    Skip,
    Redo,
}

impl TryFrom<Keyword> for SkipRedo {
    type Error = ();

    fn try_from(value: Keyword) -> Result<Self, Self::Error> {
        match value {
            Keyword::Skip => Ok(Self::Skip),
            Keyword::Redo => Ok(Self::Redo),
            _ => Err(()),
        }
    }
}

impl TryFrom<TokenKind> for SkipRedo {
    type Error = ();

    fn try_from(value: TokenKind) -> Result<Self, Self::Error> {
        match value {
            TokenKind::Keyword(x) => x.try_into(),
            _ => Err(()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkipStmt<T: HirPass> {
    pub kw: SkipRedo,
    /// `skip` | `redo`
    pub kw_span: RelSpan,
    pub label: Option<Label<T::LblRef>>,
    /// `;`
    pub semi: RelSpan,
}

impl<T: HirPass> AstNode for SkipStmt<T> {
    fn span_start(&self) -> uspan {
        self.kw_span.start
    }

    fn span_end(&self) -> uspan {
        self.semi.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for SkipStmt<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            kw: _,
            kw_span,
            ref label,
            semi,
        } = self;
        visit(kw_span, Syntax::FlowKeyword);
        if let Some(label) = label {
            label.visit_spans(None, brack_depth, visit);
        }
        visit(semi, Syntax::Normal);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockStmt<T: HirPass> {
    /// `{`
    pub open: RelSpan,
    pub body: Vec<Decl<T>>,
    pub out: Option<Box<Expr<T>>>,
    /// `}`
    pub close: RelSpan,
}

impl<T: HirPass> AstNode for BlockStmt<T> {
    fn span_start(&self) -> uspan {
        self.open.start
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for BlockStmt<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            open,
            ref body,
            ref out,
            close,
        } = self;
        visit(open, Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for decl in body {
            decl.visit_spans(None, inner_depth, visit);
        }
        if let Some(out) = out {
            out.visit_spans(hint, inner_depth, visit);
        }
        visit(close, Syntax::Bracket(brack_depth));
    }
}

impl<T: HirPass> Expectable for BlockStmt<T> {
    const EXPECTED: ExpectedToken = ExpectedToken::BlockStmt;
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExprStmt<T: HirPass> {
    pub expr: Expr<T>,
    /// `;`
    pub semi: RelSpan,
}

impl<T: HirPass> AstNode for ExprStmt<T> {
    fn span_start(&self) -> uspan {
        self.expr.span_start()
    }

    fn span_end(&self) -> uspan {
        self.semi.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ExprStmt<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { ref expr, semi } = self;
        expr.visit_spans(None, brack_depth, visit);
        visit(semi, Syntax::Normal);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt<T: HirPass> {
    Expr(ExprStmt<T>),
    If(IfStmt<T>),
    Pick(PickStmt<T>),
    Loop(LoopBlock<T>),
    Fail(FailStmt<T>),
    Give(GiveStmt<T>),
    Emit(EmitStmt<T>),
    Done(DoneStmt<T>),
    Skip(SkipStmt<T>),
    Block(BlockStmt<T>),
}

impl<T: HirPass> AstNode for Stmt<T> {
    fn span_start(&self) -> crate::src_code::span::uspan {
        match self {
            Self::Expr(x) => x.span_start(),
            Self::If(x) => x.span_start(),
            Self::Pick(x) => x.span_start(),
            Self::Loop(x) => x.span_start(),
            Self::Fail(x) => x.span_start(),
            Self::Give(x) => x.span_start(),
            Self::Emit(x) => x.span_start(),
            Self::Done(x) => x.span_start(),
            Self::Skip(x) => x.span_start(),
            Self::Block(x) => x.span_start(),
        }
    }
    fn span_end(&self) -> crate::src_code::span::uspan {
        match self {
            Self::Expr(x) => x.span_end(),
            Self::If(x) => x.span_end(),
            Self::Pick(x) => x.span_end(),
            Self::Loop(x) => x.span_end(),
            Self::Fail(x) => x.span_end(),
            Self::Give(x) => x.span_end(),
            Self::Emit(x) => x.span_end(),
            Self::Done(x) => x.span_end(),
            Self::Skip(x) => x.span_end(),
            Self::Block(x) => x.span_end(),
        }
    }
    fn span(&self) -> crate::src_code::span::RelSpan {
        match self {
            Self::Expr(x) => x.span(),
            Self::If(x) => x.span(),
            Self::Pick(x) => x.span(),
            Self::Loop(x) => x.span(),
            Self::Fail(x) => x.span(),
            Self::Give(x) => x.span(),
            Self::Emit(x) => x.span(),
            Self::Done(x) => x.span(),
            Self::Skip(x) => x.span(),
            Self::Block(x) => x.span(),
        }
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Stmt<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        match self {
            Self::Expr(x) => x.visit_spans(hint, brack_depth, visit),
            Self::If(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Pick(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Loop(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Fail(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Give(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Emit(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Done(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Skip(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Block(x) => x.visit_spans(hint, brack_depth, visit),
        }
    }
}

impl<T: HirPass> Expectable for Stmt<T> {
    const EXPECTED: ExpectedToken = ExpectedToken::Statement;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Program<T: HirPass> {
    pub units: Vec<ProgramUnit<T>>,
}

impl<T: HirPass> std::ops::Deref for Program<T> {
    type Target = Vec<ProgramUnit<T>>;

    fn deref(&self) -> &Self::Target {
        &self.units
    }
}

impl<T: HirPass> std::ops::DerefMut for Program<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.units
    }
}

impl<T: HirPass> IntoIterator for Program<T> {
    type Item = ProgramUnit<T>;
    type IntoIter = std::vec::IntoIter<ProgramUnit<T>>;

    fn into_iter(self) -> Self::IntoIter {
        self.units.into_iter()
    }
}

impl<'prgm, T: HirPass> IntoIterator for &'prgm Program<T> {
    type Item = &'prgm ProgramUnit<T>;
    type IntoIter = std::slice::Iter<'prgm, ProgramUnit<T>>;

    fn into_iter(self) -> Self::IntoIter {
        self.units.iter()
    }
}

impl<'prgm, T: HirPass> IntoIterator for &'prgm mut Program<T> {
    type Item = &'prgm mut ProgramUnit<T>;
    type IntoIter = std::slice::IterMut<'prgm, ProgramUnit<T>>;

    fn into_iter(self) -> Self::IntoIter {
        self.units.iter_mut()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProgramUnit<T: HirPass> {
    pub file: FileId,
    pub decls: Vec<Decl<T>>,
}

impl<T: HirPass> std::ops::Deref for ProgramUnit<T> {
    type Target = Vec<Decl<T>>;

    fn deref(&self) -> &Self::Target {
        &self.decls
    }
}

impl<T: HirPass> std::ops::DerefMut for ProgramUnit<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.decls
    }
}

impl<T: HirPass> IntoIterator for ProgramUnit<T> {
    type Item = Decl<T>;
    type IntoIter = std::vec::IntoIter<Decl<T>>;

    fn into_iter(self) -> Self::IntoIter {
        self.decls.into_iter()
    }
}

impl<'prgm, T: HirPass> IntoIterator for &'prgm ProgramUnit<T> {
    type Item = &'prgm Decl<T>;
    type IntoIter = std::slice::Iter<'prgm, Decl<T>>;

    fn into_iter(self) -> Self::IntoIter {
        self.decls.iter()
    }
}

impl<'prgm, T: HirPass> IntoIterator for &'prgm mut ProgramUnit<T> {
    type Item = &'prgm mut Decl<T>;
    type IntoIter = std::slice::IterMut<'prgm, Decl<T>>;

    fn into_iter(self) -> Self::IntoIter {
        self.decls.iter_mut()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Decl<T: HirPass> {
    Mod(DeclMod),
    On(DeclOn<T>),
    Var(DeclVar<T>),
    Fun(DeclFun<T>),
    Type(DeclType<T>),
    Dfer(DeclDfer<T>),
    Stmt(Stmt<T>),
}

impl<T: HirPass> AstNode for Decl<T> {
    fn span_start(&self) -> crate::src_code::span::uspan {
        match self {
            Self::Mod(x) => x.span_start(),
            Self::On(x) => x.span_start(),
            Self::Var(x) => x.span_start(),
            Self::Fun(x) => x.span_start(),
            Self::Type(x) => x.span_start(),
            Self::Dfer(x) => x.span_start(),
            Self::Stmt(x) => x.span_start(),
        }
    }
    fn span_end(&self) -> crate::src_code::span::uspan {
        match self {
            Self::Mod(x) => x.span_end(),
            Self::On(x) => x.span_end(),
            Self::Var(x) => x.span_end(),
            Self::Fun(x) => x.span_end(),
            Self::Type(x) => x.span_end(),
            Self::Dfer(x) => x.span_end(),
            Self::Stmt(x) => x.span_end(),
        }
    }
    fn span(&self) -> crate::src_code::span::RelSpan {
        match self {
            Self::Mod(x) => x.span(),
            Self::On(x) => x.span(),
            Self::Var(x) => x.span(),
            Self::Fun(x) => x.span(),
            Self::Type(x) => x.span(),
            Self::Dfer(x) => x.span(),
            Self::Stmt(x) => x.span(),
        }
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Decl<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        match self {
            Self::Mod(x) => x.visit_spans(hint, brack_depth, visit),
            Self::On(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Var(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Fun(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Type(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Dfer(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Stmt(x) => x.visit_spans(hint, brack_depth, visit),
        }
    }
}

impl<T: HirPass> Expectable for Decl<T> {
    const EXPECTED: ExpectedToken = ExpectedToken::Declaration;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeclMod {
    // TBD: visibility?
    /// `mod`
    pub kw: RelSpan,
    /// Identifier
    pub name: RelSpan,
    /// `;`
    pub semi: RelSpan,
}

impl AstNode for DeclMod {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.semi.end
    }
}

impl<F: FnMut(RelSpan, Syntax)> VisitSpans<F> for DeclMod {
    fn visit_spans(&self, hint: Option<Syntax>, _brack_depth: u8, visit: &mut F) {
        let &Self { kw, name, semi } = self;
        visit(kw, Syntax::Keyword);
        visit(name, hint.unwrap_or(Syntax::Modname));
        visit(semi, Syntax::Normal);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeclOn<T: HirPass> {
    /// `on`
    pub kw: RelSpan,
    pub params: Option<GenericParams<T>>,
    pub ty: TypeExpr<T>,
    pub iff: Option<IffClause<T>>,
    pub body: BlockStmt<T>,
}

impl<T: HirPass> AstNode for DeclOn<T> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.body.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for DeclOn<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            kw,
            ref params,
            ref ty,
            ref iff,
            ref body,
        } = self;
        visit(kw, Syntax::Keyword);
        if let Some(params) = &params {
            params.visit_spans(None, brack_depth, visit);
        }
        ty.visit_spans(None, brack_depth, visit);
        if let Some(iff) = &iff {
            iff.visit_spans(None, brack_depth, visit);
        }
        body.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeclVar<T: HirPass> {
    /// `uni`, `let`, or `pvt`
    pub kw: VarKeyword,
    pub kw_span: RelSpan,
    pub binding: BindingPattern<T>,
    pub ty: Option<TypeAnnotation<T>>,
    pub assignment: Option<Assignment<T>>,
    /// `;`
    pub semi: RelSpan,
}

impl<T: HirPass> AstNode for DeclVar<T> {
    fn span_start(&self) -> uspan {
        self.kw_span.start
    }

    fn span_end(&self) -> uspan {
        self.semi.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for DeclVar<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            kw,
            kw_span,
            ref binding,
            ref ty,
            ref assignment,
            semi,
        } = self;
        visit(kw_span, Syntax::Keyword);
        binding.visit_spans(
            Some(match kw {
                VarKeyword::Let => Syntax::Variable,
                VarKeyword::Uni => Syntax::Uniform,
                VarKeyword::Pvt => Syntax::Constant,
            }),
            brack_depth,
            visit,
        );
        if let Some(ty) = ty {
            ty.visit_spans(None, brack_depth, visit);
        }
        if let Some(assignment) = assignment {
            assignment.visit_spans(None, brack_depth, visit);
        }
        visit(semi, Syntax::Normal);
    }
}

/// Same syntax as [`Field`], for now.
/// Guaranteed not to use visibility modifiers in the future, and uses [`Syntax::Param`] instead of [`Syntax::Field`].
#[derive(Debug, Clone, PartialEq)]
pub struct FnParam<T: HirPass> {
    /// Ident
    pub name: RelSpan,
    pub id: T::VarDcl,
    pub ty: TypeAnnotation<T>,
}

impl<T: HirPass> AstNode for FnParam<T> {
    fn span_start(&self) -> uspan {
        self.name.start
    }

    fn span_end(&self) -> uspan {
        self.ty.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for FnParam<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            name,
            id: _,
            ref ty,
        } = self;
        visit(name, hint.unwrap_or(Syntax::Param));
        ty.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SelfParam<T> {
    /// `me`
    pub span: RelSpan,
    pub id: T,
}

impl<T> AstNode for SelfParam<T> {
    fn span(&self) -> RelSpan {
        self.span
    }
}

impl<T, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for SelfParam<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, _brack_depth: u8, visit: &mut F) {
        let &Self { span, id: _ } = self;
        visit(span, Syntax::LanguageVariable);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FnSignature<T: HirPass> {
    /// `fun`
    pub kw: RelSpan,
    /// Ident
    pub name: RelSpan,
    pub id: T::FunDcl,
    pub generics: Option<GenericParams<T>>,
    /// `(`
    pub open: RelSpan,
    pub self_param: Option<SelfParam<T::VarDcl>>,
    /// Comma-separated (commas are not stored)
    pub params: Vec<FnParam<T>>,
    /// `)`
    pub close: RelSpan,
    pub ret: Option<FunRet<T>>,
    pub iff: Option<IffClause<T>>,
}

impl<T: HirPass> AstNode for FnSignature<T> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        if let Some(iff) = &self.iff {
            iff.span_end()
        } else if let Some(ret) = &self.ret {
            ret.span_end()
        } else {
            self.close.end
        }
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for FnSignature<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            kw,
            name,
            id: _,
            ref generics,
            open,
            ref self_param,
            ref params,
            close,
            ref ret,
            ref iff,
        } = self;
        visit(kw, Syntax::Keyword);
        visit(name, Syntax::Callable);
        if let Some(generics) = &generics {
            generics.visit_spans(None, brack_depth, visit);
        }
        visit(open, Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        if let Some(self_param) = self_param {
            self_param.visit_spans(None, brack_depth, visit);
        }
        for param in params {
            param.visit_spans(None, inner_depth, visit);
        }
        visit(close, Syntax::Bracket(brack_depth));
        if let Some(ret) = ret {
            ret.visit_spans(None, brack_depth, visit);
        }
        if let Some(iff) = iff {
            iff.visit_spans(None, brack_depth, visit);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeclFun<T: HirPass> {
    pub head: FnSignature<T>,
    pub body: FunBody<T>,
}

impl<T: HirPass> AstNode for DeclFun<T> {
    fn span_start(&self) -> uspan {
        self.head.span_start()
    }

    fn span_end(&self) -> uspan {
        self.body.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for DeclFun<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let Self { head, body } = self;
        head.visit_spans(None, brack_depth, visit);
        body.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum FunBody<T: HirPass> {
    /// `;`
    Declare(RelSpan),
    Define(BlockStmt<T>),
}

impl<T: HirPass> AstNode for FunBody<T> {
    fn span_start(&self) -> uspan {
        match self {
            Self::Declare(x) => x.span_start(),
            Self::Define(x) => x.span_start(),
        }
    }
    fn span_end(&self) -> uspan {
        match self {
            Self::Declare(x) => x.span_end(),
            Self::Define(x) => x.span_end(),
        }
    }
    fn span(&self) -> RelSpan {
        match self {
            Self::Declare(x) => x.span(),
            Self::Define(x) => x.span(),
        }
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for FunBody<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        match self {
            Self::Declare(x) => visit(*x, Syntax::Normal),
            Self::Define(x) => x.visit_spans(hint, brack_depth, visit),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BindingPattern<T: HirPass> {
    // TBD: what else can a pattern be?
    pub ident: RelSpan,
    pub id: T::VarDcl,
}

impl<T: HirPass, U: HirPass<VarDcl = T::VarDcl>> PassFrom<BindingPattern<T>> for BindingPattern<U> {
    fn pass_from(BindingPattern { ident, id }: BindingPattern<T>) -> Self {
        Self { ident, id }
    }
}

impl<T: HirPass> AstNode for BindingPattern<T> {
    fn span(&self) -> RelSpan {
        self.ident
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for BindingPattern<T> {
    fn visit_spans(&self, hint: Option<Syntax>, _brack_depth: u8, visit: &mut F) {
        let &Self { ident, id: _ } = self;
        visit(ident, hint.unwrap_or(Syntax::Variable));
    }
}

impl<T: HirPass> Expectable for BindingPattern<T> {
    const EXPECTED: ExpectedToken = ExpectedToken::Pattern;
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypeAnnotation<T: HirPass> {
    /// `:`
    pub colon: RelSpan,
    // TODO: should type annotations be different from type expressions?
    pub ty: TypeExpr<T>,
}

impl<T: HirPass> AstNode for TypeAnnotation<T> {
    fn span_start(&self) -> uspan {
        self.colon.start
    }

    fn span_end(&self) -> uspan {
        self.ty.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for TypeAnnotation<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { colon, ref ty } = self;
        visit(colon, Syntax::Normal);
        ty.visit_spans(None, brack_depth, visit);
    }
}

impl<T: HirPass> Expectable for TypeAnnotation<T> {
    const EXPECTED: ExpectedToken = ExpectedToken::TypeAnnotation;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Assignment<T: HirPass> {
    /// `=`
    pub op: RelSpan,
    pub expr: Expr<T>,
}

impl<T: HirPass> AstNode for Assignment<T> {
    fn span_start(&self) -> uspan {
        self.op.start
    }

    fn span_end(&self) -> uspan {
        self.expr.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Assignment<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { op, ref expr } = self;
        visit(op, Syntax::Keyword);
        expr.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Label<T> {
    /// `.`
    pub dot: RelSpan,
    /// identifier
    pub name: RelSpan,
    pub id: T,
}

impl<T> AstNode for Label<T> {
    fn span_start(&self) -> uspan {
        self.dot.start
    }

    fn span_end(&self) -> uspan {
        self.name.end
    }
}

impl<T, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Label<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, _brack_depth: u8, visit: &mut F) {
        let &Self { dot, name, id: _ } = self;
        visit(dot, Syntax::Label);
        visit(name, Syntax::Label);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScopeLabel<T: HirPass> {
    pub label: Label<T::LblDcl>,
    /// `:`
    pub colon: RelSpan,
}

impl<T: HirPass> AstNode for ScopeLabel<T> {
    fn span_start(&self) -> uspan {
        self.label.span_start()
    }

    fn span_end(&self) -> uspan {
        self.colon.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ScopeLabel<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { ref label, colon } = self;
        label.visit_spans(None, brack_depth, visit);
        visit(colon, Syntax::Normal);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum VarKeyword {
    #[default]
    Let,
    Uni,
    Pvt,
}

impl VarKeyword {
    pub const fn new(value: Keyword) -> Option<Self> {
        Some(match value {
            Keyword::Let => Self::Let,
            Keyword::Uni => Self::Uni,
            Keyword::Pvt => Self::Pvt,
            _ => return None,
        })
    }

    pub const fn to_keyword(self) -> Keyword {
        match self {
            Self::Let => Keyword::Let,
            Self::Uni => Keyword::Uni,
            Self::Pvt => Keyword::Pvt,
        }
    }

    pub const fn as_str(self) -> &'static str {
        self.to_keyword().as_str()
    }
}

impl TryFrom<Keyword> for VarKeyword {
    type Error = ();

    fn try_from(value: Keyword) -> Result<Self, Self::Error> {
        Self::new(value).ok_or(())
    }
}

impl TryFrom<TokenKind> for VarKeyword {
    type Error = ();

    fn try_from(value: TokenKind) -> Result<Self, Self::Error> {
        if let TokenKind::Keyword(value) = value {
            Self::try_from(value)
        } else {
            Err(())
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeclRec<T: HirPass> {
    // TODO: visibility?
    /// `rec`
    pub kw: RelSpan,
    /// Identifier
    pub name: RelSpan,
    pub id: T::TyDcl,
    pub generics: Option<GenericParams<T>>,
    pub body: FieldSet<T>,
}

impl<T: HirPass> AstNode for DeclRec<T> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.body.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for DeclRec<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            kw,
            name,
            id: _,
            ref generics,
            ref body,
        } = self;
        visit(kw, Syntax::Keyword);
        visit(name, Syntax::Typename);
        if let Some(generics) = generics {
            generics.visit_spans(None, brack_depth, visit);
        }
        body.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field<T: HirPass> {
    // TODO: visibility?
    /// Identifier
    pub name: RelSpan,
    pub ty: TypeAnnotation<T>,
}

impl<T: HirPass> AstNode for Field<T> {
    fn span_start(&self) -> uspan {
        self.name.start
    }

    fn span_end(&self) -> uspan {
        self.ty.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Field<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { name, ref ty } = self;
        visit(name, hint.unwrap_or(Syntax::Field));
        ty.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldSet<T: HirPass> {
    /// `{`
    pub open: RelSpan,
    /// Comma-separated, but commas are not stored
    pub fields: Vec<Field<T>>,
    /// `}`
    pub close: RelSpan,
}

impl<T: HirPass> AstNode for FieldSet<T> {
    fn span_start(&self) -> uspan {
        self.open.start
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for FieldSet<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            open,
            ref fields,
            close,
        } = self;
        visit(open, Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for field in fields {
            field.visit_spans(None, inner_depth, visit);
        }
        visit(close, Syntax::Bracket(brack_depth));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CatDisc<T: HirPass> {
    /// Identifier
    pub name: RelSpan,
    pub val: Option<Assignment<T>>,
}

impl<T: HirPass> AstNode for CatDisc<T> {
    fn span_start(&self) -> uspan {
        self.name.start
    }

    fn span_end(&self) -> uspan {
        if let Some(val) = &self.val {
            val.span_end()
        } else {
            self.name.span_end()
        }
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for CatDisc<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { name, ref val } = self;
        visit(name, hint.unwrap_or(Syntax::Constant));
        if let Some(val) = val {
            val.visit_spans(None, brack_depth, visit);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CatDiscSet<T: HirPass> {
    /// `{`
    pub open: RelSpan,
    /// Comma-separated, but commas aren't kept
    pub items: Vec<CatDisc<T>>,
    /// `}`
    pub close: RelSpan,
}

impl<T: HirPass> AstNode for CatDiscSet<T> {
    fn span_start(&self) -> uspan {
        self.open.start
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for CatDiscSet<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            open,
            ref items,
            close,
        } = self;
        visit(open, Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for item in items {
            item.visit_spans(None, inner_depth, visit);
        }
        visit(close, Syntax::Bracket(brack_depth));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeclCat<T: HirPass> {
    /// `cat`
    pub kw: RelSpan,
    /// Identifier
    pub name: RelSpan,
    pub id: T::TyDcl,
    pub discriminants: CatDiscSet<T>,
}

impl<T: HirPass> AstNode for DeclCat<T> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.discriminants.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for DeclCat<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            kw,
            name,
            id: _,
            ref discriminants,
        } = self;
        visit(kw, Syntax::Keyword);
        visit(name, Syntax::Typename);
        discriminants.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DeclType<T: HirPass> {
    Rec(DeclRec<T>),
    Cat(DeclCat<T>),
    // TODO: subtypes
    // TODO: supertypes
    // TODO: category types
    // TBD: aliases?
}

impl<T: HirPass> AstNode for DeclType<T> {
    fn span_start(&self) -> crate::src_code::span::uspan {
        match self {
            Self::Rec(x) => x.span_start(),
            Self::Cat(x) => x.span_start(),
        }
    }
    fn span_end(&self) -> crate::src_code::span::uspan {
        match self {
            Self::Rec(x) => x.span_end(),
            Self::Cat(x) => x.span_end(),
        }
    }
    fn span(&self) -> crate::src_code::span::RelSpan {
        match self {
            Self::Rec(x) => x.span(),
            Self::Cat(x) => x.span(),
        }
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for DeclType<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        match self {
            Self::Rec(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Cat(x) => x.visit_spans(hint, brack_depth, visit),
        }
    }
}
