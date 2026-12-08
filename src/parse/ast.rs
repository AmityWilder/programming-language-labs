use crate::{
    analyzer::{
        scope::hir::{HirPass, LinkedLiteralValue, TreeWalk, Visitor, Walkable},
        types::bounds::Combinator,
    },
    error::{CheckDiagnostics, ExpectedToken},
    highlight::syntax::{GetSyntax, Syntax},
    lex::token::{Operator, TokenKind, keyword::Keyword, punc::OpSide},
    needs_review,
    src_code::span::{FileId, RelSpan, uspan},
};

// TODO: exact-lexeme RelSpans could be replaced with uspans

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
    /// `hint` only has a meaning if you specifically expect it to.
    /// If you aren't expecting a meaning, don't pass it along
    /// (unless your only purpose is to pass the `visit_spans` call along)
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F);
}

impl AstNode for RelSpan {
    fn span(&self) -> RelSpan {
        *self
    }
}

impl<F: FnMut(RelSpan, Syntax)> VisitSpans<F> for RelSpan {
    fn visit_spans(&self, hint: Option<Syntax>, _brack_depth: u8, visit: &mut F) {
        debug_assert!(hint.is_some(), "missing syntax hint for raw RelSpan");
        visit(*self, hint.unwrap_or_default())
    }
}

macro_rules! AstNodeEnum {
    derive() {
        $(#[$m:meta])*
        $vis:vis enum $Enum:ident {
            $(
                $(#[$vm:meta])*
                $Variant:ident(
                    $(#[$fm:meta])*
                    $Type:ty
                )
            ),* $(,)?
        }
    } => {
        impl $crate::parse::ast::AstNode for $Enum {
            fn span_start(&self) -> $crate::src_code::span::uspan {
                match self {
                    $(Self::$Variant(x) => x.span_start()),*
                }
            }

            fn span_end(&self) -> $crate::src_code::span::uspan {
                match self {
                    $(Self::$Variant(x) => x.span_end()),*
                }
            }

            fn span(&self) -> $crate::src_code::span::RelSpan {
                match self {
                    $(Self::$Variant(x) => x.span()),*
                }
            }
        }
    };

    derive() {
        $(#[$m:meta])*
        $vis:vis enum $Enum:ident<S: HirPass> {
            $(
                $(#[$vm:meta])*
                $Variant:ident(
                    $(#[$fm:meta])*
                    $Type:ty
                )
            ),* $(,)?
        }
    } => {
        impl<S: HirPass> $crate::parse::ast::AstNode for $Enum<S>
        where $(
            for<'a> <&'a $Type as std::ops::Deref>::Target: $crate::parse::ast::AstNode
        ),*
        {
            fn span_start(&self) -> $crate::src_code::span::uspan {
                match self {
                    $(Self::$Variant(x) => x.span_start()),*
                }
            }

            fn span_end(&self) -> $crate::src_code::span::uspan {
                match self {
                    $(Self::$Variant(x) => x.span_end()),*
                }
            }

            fn span(&self) -> $crate::src_code::span::RelSpan {
                match self {
                    $(Self::$Variant(x) => x.span()),*
                }
            }
        }
    };
}

macro_rules! VisitSpansEnum {
    derive() {
        $(#[$m:meta])*
        $vis:vis enum $Enum:ident {
            $(
                $(#[$vm:meta])*
                $Variant:ident(
                    $(#[$fm:meta])*
                    $Type:ty
                )
            ),* $(,)?
        }
    } => {
        impl<F: FnMut(RelSpan, Syntax)> $crate::parse::ast::VisitSpans<F> for $Enum {
            fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
                match self {
                    $(Self::$Variant(x) => x.visit_spans(hint, brack_depth, visit)),*
                }
            }
        }
    };
    derive() {
        $(#[$m:meta])*
        $vis:vis enum $Enum:ident<S: HirPass> {
            $(
                $(#[$vm:meta])*
                $Variant:ident(
                    $(#[$fm:meta])*
                    $Type:ty
                )
            ),* $(,)?
        }
    } => {
        impl<S: HirPass, F: FnMut(RelSpan, Syntax)> $crate::parse::ast::VisitSpans<F> for $Enum<S>
        where $(
            $Type: $crate::parse::ast::VisitSpans<F>
        ),*
        {
            fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
                match self {
                    $(Self::$Variant(x) => x.visit_spans(hint, brack_depth, visit)),*
                }
            }
        }
    };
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

#[derive(Debug)]
pub struct Binary<S: HirPass> {
    pub lhs: Expr<S>,
    pub op: Operator,
    pub op_span: RelSpan,
    pub rhs: Expr<S>,
}

impl<S: HirPass> AstNode for Binary<S>
where
    Expr<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.lhs.span_start()
    }

    fn span_end(&self) -> uspan {
        self.rhs.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Binary<S>
where
    Expr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        self.lhs.visit_spans(None, brack_depth, visit);
        visit(
            self.op_span,
            match self.op {
                Operator::Coalesce => Syntax::FlowKeyword,

                Operator::Exists
                | Operator::Convert
                | Operator::Transmute
                | Operator::Incr
                | Operator::Decr
                | Operator::Szof => Syntax::Keyword,

                _ => Syntax::Normal,
            },
        );
        self.rhs.visit_spans(None, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for Binary<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = Binary<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            lhs,
            op,
            op_span,
            rhs,
        } = self;
        let lhs = lhs.walk(visitor);
        let rhs = rhs.walk(visitor);
        Ok(Binary {
            lhs: lhs?,
            op,
            op_span,
            rhs: rhs?,
        })
    }
}

impl<S: HirPass> Binary<S> {
    pub const fn precedence(&self) -> ExprPrecedence {
        if matches!(self.op, Operator::Sub) {
            ExprPrecedence::Term
        } else {
            self.op.precedence()
        }
    }
}

#[derive(Debug)]
pub struct Unary<S: HirPass> {
    pub op: Operator,
    pub op_span: RelSpan,
    pub operand: Expr<S>,
    pub side: OpSide,
}

impl<S: HirPass> AstNode for Unary<S>
where
    Expr<S>: AstNode,
{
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

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Unary<S>
where
    Expr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let op_syn = match self.op {
            Operator::Coalesce => Syntax::FlowKeyword,

            Operator::Exists
            | Operator::Convert
            | Operator::Transmute
            | Operator::Incr
            | Operator::Decr
            | Operator::Szof => Syntax::Keyword,

            _ => Syntax::Normal,
        };
        match self.side {
            OpSide::Postfix => {
                self.operand.visit_spans(None, brack_depth, visit);
                visit(self.op_span, op_syn);
            }
            OpSide::Prefix => {
                visit(self.op_span, op_syn);
                self.operand.visit_spans(None, brack_depth, visit);
            }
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

impl<S: HirPass> Unary<S> {
    pub const fn precedence(&self) -> ExprPrecedence {
        if matches!(self.op, Operator::Neg) {
            ExprPrecedence::UnaryPre
        } else {
            self.op.precedence()
        }
    }
}

#[derive(Debug)]
pub struct Subscript<S: HirPass> {
    pub arr: Expr<S>,
    /// `[`
    pub open: RelSpan,
    pub index: Expr<S>,
    /// `]`
    pub close: RelSpan,
}

impl<S: HirPass> AstNode for Subscript<S>
where
    Expr<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.arr.span_start()
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Subscript<S>
where
    Expr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        self.arr.visit_spans(None, brack_depth, visit);
        visit(self.open, Syntax::Bracket(brack_depth));
        self.index
            .visit_spans(None, brack_depth.wrapping_add(1), visit);
        visit(self.close, Syntax::Bracket(brack_depth));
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
            index,
            close,
        } = self;
        let arr = arr.walk(visitor);
        let index = index.walk(visitor);
        Ok(Subscript {
            arr: arr?,
            open,
            index: index?,
            close,
        })
    }
}

impl<S: HirPass> Subscript<S> {
    pub const fn precedence() -> ExprPrecedence {
        ExprPrecedence::UnaryPost
    }
}

#[derive(Debug)]
pub struct FnCall<S: HirPass> {
    pub fun: Expr<S>,
    /// `(`
    pub open: RelSpan,
    /// Comma-separated, but the commas arent kept
    pub args: Vec<Expr<S>>,
    /// `)`
    pub close: RelSpan,
}

impl<S: HirPass> AstNode for FnCall<S>
where
    Expr<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.fun.span_start()
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for FnCall<S>
where
    Expr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let Self {
            ref fun,
            open,
            ref args,
            close,
        } = *self;
        fun.visit_spans(Some(Syntax::Callable), brack_depth, visit);
        visit(open, Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for arg in args {
            arg.visit_spans(None, inner_depth, visit);
        }
        visit(close, Syntax::Bracket(brack_depth));
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for FnCall<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = FnCall<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            fun,
            open,
            args,
            close,
        } = self;
        let fun = fun.walk(visitor);
        let args = args.walk(visitor);
        Ok(FnCall {
            fun: fun?,
            open,
            args: args?,
            close,
        })
    }
}

impl<S: HirPass> FnCall<S> {
    pub const fn precedence() -> ExprPrecedence {
        ExprPrecedence::UnaryPost
    }
}

#[derive(Debug)]
pub struct Grouping<S: HirPass> {
    /// `(`
    pub open: RelSpan,
    pub expr: Expr<S>,
    /// `)`
    pub close: RelSpan,
}

impl<S: HirPass> AstNode for Grouping<S> {
    fn span_start(&self) -> uspan {
        self.open.start
    }

    fn span_end(&self) -> uspan {
        self.open.end
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Grouping<S>
where
    Expr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.open, Syntax::Bracket(brack_depth));
        self.expr
            .visit_spans(hint, brack_depth.wrapping_add(1), visit);
        visit(self.close, Syntax::Bracket(brack_depth));
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for Grouping<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = Grouping<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { open, expr, close } = self;
        let expr = expr.walk(visitor);
        Ok(Grouping {
            open,
            expr: expr?,
            close,
        })
    }
}

impl<S: HirPass> Expectable for Grouping<S> {
    const EXPECTED: ExpectedToken = ExpectedToken::ParenExpr;
}

#[derive(Debug)]
pub struct Sequence<S: HirPass> {
    /// `[`
    pub open: RelSpan,
    /// Comma-separated list (commas are not stored)
    pub items: Vec<Expr<S>>,
    /// `]`
    pub close: RelSpan,
}

impl<S: HirPass> AstNode for Sequence<S> {
    fn span_start(&self) -> uspan {
        self.open.start
    }

    fn span_end(&self) -> uspan {
        self.open.end
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Sequence<S>
where
    Expr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.open, Syntax::Bracket(brack_depth));
        for item in &self.items {
            item.visit_spans(None, brack_depth.wrapping_add(1), visit);
        }
        visit(self.close, Syntax::Bracket(brack_depth));
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for Sequence<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = Sequence<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { open, items, close } = self;
        let items = items.walk(visitor);
        Ok(Sequence {
            open,
            items: items?,
            close,
        })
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

#[derive(Debug, AstNodeEnum)]
pub enum GenericParam<S: HirPass> {
    Type(S::ItemDcl),
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for GenericParam<S>
where
    S::ItemDcl: VisitSpans<F>,
{
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        match self {
            Self::Type(x) => {
                x.visit_spans(Some(hint.unwrap_or(Syntax::Typename)), brack_depth, visit)
            }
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

#[derive(Debug)]
pub struct GenericParams<S: HirPass> {
    /// `<`
    pub open: RelSpan,
    pub list: Vec<GenericParam<S>>,
    /// `>`
    pub close: RelSpan,
}

impl<S: HirPass> AstNode for GenericParams<S> {
    fn span_start(&self) -> uspan {
        self.open.start
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for GenericParams<S>
where
    GenericParam<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.open, Syntax::Bracket(brack_depth));
        for item in &self.list {
            item.visit_spans(Some(Syntax::Typename), brack_depth, visit);
        }
        visit(self.close, Syntax::Bracket(brack_depth));
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for GenericParams<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = GenericParams<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { open, list, close } = self;
        let list = list.walk(visitor);
        Ok(GenericParams {
            open,
            list: list?,
            close,
        })
    }
}

#[derive(Debug)]
pub struct GenericArgs<S: HirPass> {
    /// `<`
    pub open: RelSpan,
    pub list: Vec<TypeExpr<S>>,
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

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for GenericArgs<S>
where
    TypeExpr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.open, Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for item in &self.list {
            item.visit_spans(None, inner_depth, visit);
        }
        visit(self.close, Syntax::Bracket(brack_depth));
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

#[derive(Debug)]
pub struct TypeBoundClause<S: HirPass> {
    pub ty: TypeExpr<S>,
    /// `:`
    pub colon: RelSpan,
    pub bound: TypeBound<S>,
}

impl<S: HirPass> AstNode for TypeBoundClause<S>
where
    TypeExpr<S>: AstNode,
    TypeBound<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.ty.span_start()
    }

    fn span_end(&self) -> uspan {
        self.bound.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for TypeBoundClause<S>
where
    TypeExpr<S>: VisitSpans<F>,
    TypeBound<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        self.ty.visit_spans(None, brack_depth, visit);
        visit(self.colon, Syntax::Normal);
        self.bound.visit_spans(None, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for TypeBoundClause<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = TypeBoundClause<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { ty, colon, bound } = self;
        let ty = ty.walk(visitor);
        let bound = bound.walk(visitor);
        Ok(TypeBoundClause {
            ty: ty?,
            colon,
            bound: bound?,
        })
    }
}

#[derive(Debug)]
pub struct IffClause<S: HirPass> {
    /// `<=>`
    pub iff: RelSpan,
    /// Comma separated (comma is not stored)
    pub bounds: Vec<TypeBoundClause<S>>,
}

impl<S: HirPass> AstNode for IffClause<S>
where
    TypeBoundClause<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.iff.start
    }

    fn span_end(&self) -> uspan {
        self.bounds
            .last()
            .map_or(self.iff.end, TypeBoundClause::span_end)
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for IffClause<S>
where
    TypeBoundClause<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.iff, Syntax::Keyword);
        for bound in &self.bounds {
            bound.visit_spans(None, brack_depth, visit);
        }
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for IffClause<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = IffClause<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { iff, bounds } = self;
        let bounds = bounds.walk(visitor);
        Ok(IffClause {
            iff,
            bounds: bounds?,
        })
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
        visit(self.span, Syntax::Primitive);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for PrimitiveType
where
    V: ?Sized + Visitor<S>,
{
    type Output = PrimitiveType;

    fn walk(self, _visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        Ok(self)
    }
}

#[derive(Debug)]
pub struct TypeInstance<S: HirPass> {
    pub name: S::TypeRef,
    pub args: Option<GenericArgs<S>>,
}

impl<S: HirPass> Expectable for TypeInstance<S> {
    const EXPECTED: ExpectedToken = ExpectedToken::Typename;
}

impl<S: HirPass> AstNode for TypeInstance<S>
where
    S::TypeRef: AstNode,
{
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

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for TypeInstance<S>
where
    S::TypeRef: VisitSpans<F>,
    GenericArgs<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        self.name.visit_spans(None, brack_depth, visit);
        if let Some(args) = &self.args {
            args.visit_spans(None, brack_depth, visit);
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

/// Fallible Type
#[derive(Debug)]
pub struct FallType<S: HirPass> {
    pub then_ty: Box<TypeExpr<S>>,
    // `|`
    pub pipe: RelSpan,
    // `none`, `fail`, or `nevr`
    pub ty: OrTypeKeyword,
    pub ty_span: RelSpan,
}

impl<S: HirPass> AstNode for FallType<S>
where
    TypeExpr<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.then_ty.span_start()
    }

    fn span_end(&self) -> uspan {
        self.ty_span.end
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for FallType<S>
where
    TypeExpr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        self.then_ty.visit_spans(None, brack_depth, visit);
        visit(self.pipe, Syntax::Keyword); // TBD: what syntax should this be?
        visit(self.ty_span, Syntax::Primitive);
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
            pipe,
            ty,
            ty_span,
        } = self;
        let then_ty = then_ty.walk(visitor);
        Ok(FallType {
            then_ty: then_ty?,
            pipe,
            ty,
            ty_span,
        })
    }
}

#[derive(Debug)]
pub struct RefType<S: HirPass> {
    /// `@`
    pub sym: RelSpan,
    // TBD: reference mutability?
    pub ty: Box<TypeExpr<S>>,
}

impl<S: HirPass> AstNode for RefType<S>
where
    TypeExpr<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.sym.span_start()
    }

    fn span_end(&self) -> uspan {
        self.ty.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for RefType<S>
where
    TypeExpr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.sym, Syntax::Keyword); // TBD: what syntax should this be?
        self.ty.visit_spans(None, brack_depth, visit);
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

#[derive(Debug)]
pub struct ArrCount<S: HirPass> {
    /// `;`
    pub semi: RelSpan,
    pub count: Expr<S>,
}

impl<S: HirPass> AstNode for ArrCount<S>
where
    Expr<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.semi.start
    }

    fn span_end(&self) -> uspan {
        self.count.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ArrCount<S>
where
    Expr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.semi, Syntax::Normal);
        self.count.visit_spans(None, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for ArrCount<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = ArrCount<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { semi, count } = self;
        let count = count.walk(visitor);
        Ok(ArrCount {
            semi,
            count: count?,
        })
    }
}

#[derive(Debug)]
pub struct ViewType<S: HirPass> {
    /// `[`
    pub open: RelSpan,
    pub item: Box<TypeExpr<S>>,
    pub count: Option<ArrCount<S>>,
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

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ViewType<S>
where
    TypeExpr<S>: VisitSpans<F>,
    ArrCount<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.open, Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        self.item.visit_spans(None, inner_depth, visit);
        if let Some(count) = &self.count {
            count.visit_spans(None, inner_depth, visit);
        }
        visit(self.close, Syntax::Bracket(brack_depth));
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

#[derive(Debug)]
pub struct GroupedType<S: HirPass> {
    /// `<`
    pub open: RelSpan,
    pub inner: TypeExpr<S>,
    /// `>`
    pub close: RelSpan,
}

impl<S: HirPass> AstNode for GroupedType<S> {
    fn span_start(&self) -> uspan {
        self.open.span_start()
    }

    fn span_end(&self) -> uspan {
        self.close.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for GroupedType<S>
where
    TypeExpr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.open, Syntax::Bracket(brack_depth));
        self.inner
            .visit_spans(hint, brack_depth.wrapping_add(1), visit);
        visit(self.close, Syntax::Bracket(brack_depth));
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for GroupedType<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = GroupedType<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { open, inner, close } = self;
        let inner = inner.walk(visitor);
        Ok(GroupedType {
            open,
            inner: inner?,
            close,
        })
    }
}

#[derive(Debug, AstNodeEnum, VisitSpansEnum)]
pub enum AssocTypeSource<S: HirPass> {
    Simple(S::TypeRef),
    Grouped(GroupedType<S>),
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

#[derive(Debug)]
pub struct AssocType<S: HirPass> {
    pub base: AssocTypeSource<S>,
    /// `::`
    pub sep: RelSpan,
    pub assoc: TypeInstance<S>,
}

impl<S: HirPass> AstNode for AssocType<S>
where
    AssocTypeSource<S>: AstNode,
    TypeInstance<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.base.span_start()
    }

    fn span_end(&self) -> uspan {
        self.assoc.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for AssocType<S>
where
    AssocTypeSource<S>: VisitSpans<F>,
    TypeInstance<S>: VisitSpans<F>,
{
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        self.base.visit_spans(None, brack_depth, visit);
        visit(self.sep, Syntax::Normal);
        self.assoc.visit_spans(hint, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for AssocType<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = AssocType<V::Output>;
    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { base, sep, assoc } = self;
        let base = base.walk(visitor);
        let assoc = assoc.walk(visitor);
        Ok(AssocType {
            base: base?,
            sep,
            assoc: assoc?,
        })
    }
}

#[derive(Debug)]
pub struct FunRet<S: HirPass> {
    /// `->`
    pub arrow: RelSpan,
    pub ty: TypeExpr<S>,
}

impl<S: HirPass> AstNode for FunRet<S>
where
    TypeExpr<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.arrow.start
    }

    fn span_end(&self) -> uspan {
        self.ty.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for FunRet<S>
where
    TypeExpr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.arrow, Syntax::Normal);
        self.ty.visit_spans(None, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for FunRet<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = FunRet<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { arrow, ty } = self;
        let ty = ty.walk(visitor);
        Ok(FunRet { arrow, ty: ty? })
    }
}

#[derive(Debug)]
pub struct FunType<S: HirPass> {
    /// `fun`
    pub kw: RelSpan,
    /// `(`
    pub open: RelSpan,
    pub params: Vec<TypeExpr<S>>,
    /// `)`
    pub close: RelSpan,
    pub ret: Option<Box<FunRet<S>>>,
}

impl<S: HirPass> AstNode for FunType<S>
where
    FunRet<S>: AstNode,
{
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

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for FunType<S>
where
    TypeExpr<S>: VisitSpans<F>,
    FunRet<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.kw, Syntax::Keyword);
        visit(self.open, Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for param in &self.params {
            param.visit_spans(None, inner_depth, visit);
        }
        visit(self.close, Syntax::Bracket(brack_depth));
        if let Some(ret) = self.ret.as_deref() {
            ret.visit_spans(None, brack_depth, visit);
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

#[derive(Debug)]
pub struct OpaqueType<S: HirPass> {
    /// `:`
    pub colon: RelSpan,
    pub bound: TypeBound<S>,
}

impl<S: HirPass> AstNode for OpaqueType<S>
where
    TypeBound<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.colon.start
    }

    fn span_end(&self) -> uspan {
        self.bound.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for OpaqueType<S>
where
    TypeBound<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.colon, Syntax::Keyword);
        self.bound.visit_spans(None, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for OpaqueType<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = OpaqueType<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { colon, bound } = self;
        let bound = bound.walk(visitor);
        Ok(OpaqueType {
            colon,
            bound: bound?,
        })
    }
}

#[derive(Debug, AstNodeEnum, VisitSpansEnum, Walkable)]
pub enum TypeExpr<S: HirPass> {
    Primitive(PrimitiveType),
    Instance(TypeInstance<S>),
    Fallible(FallType<S>),
    Ref(RefType<S>),
    View(ViewType<S>),
    Assoc(Box<AssocType<S>>),
    FunPtr(FunType<S>),
    Opaque(OpaqueType<S>),
}

impl<S: HirPass> Expectable for TypeExpr<S> {
    const EXPECTED: ExpectedToken = ExpectedToken::TypeExpr;
}

#[derive(Debug)]
pub struct ComboBound<S: HirPass> {
    pub lhs: TypeBound<S>,
    pub sep: Combinator,
    pub sep_span: RelSpan,
    pub rhs: TypeBound<S>,
}

impl<S: HirPass> AstNode for ComboBound<S>
where
    TypeBound<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.lhs.span_start()
    }

    fn span_end(&self) -> uspan {
        self.rhs.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ComboBound<S>
where
    TypeBound<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        self.lhs.visit_spans(None, brack_depth, visit);
        visit(self.sep_span, Syntax::Normal);
        self.rhs.visit_spans(None, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for ComboBound<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = ComboBound<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            lhs,
            sep,
            sep_span,
            rhs,
        } = self;
        let lhs = lhs.walk(visitor);
        let rhs = rhs.walk(visitor);
        Ok(ComboBound {
            lhs: lhs?,
            sep,
            sep_span,
            rhs: rhs?,
        })
    }
}

#[derive(Debug)]
pub struct NegativeBound<S: HirPass> {
    /// `!`
    pub not: RelSpan,
    pub rhs: TypeBound<S>,
}

impl<S: HirPass> AstNode for NegativeBound<S>
where
    TypeBound<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.not.start
    }

    fn span_end(&self) -> uspan {
        self.rhs.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for NegativeBound<S>
where
    TypeBound<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.not, Syntax::Normal);
        self.rhs.visit_spans(None, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for NegativeBound<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = NegativeBound<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { not, rhs } = self;
        let rhs = rhs.walk(visitor);
        Ok(NegativeBound { not, rhs: rhs? })
    }
}

#[derive(Debug)]
pub struct ExactTypeBound<S: HirPass> {
    /// `only`
    pub kw: RelSpan,
    pub ty: TypeExpr<S>,
}

impl<S: HirPass> AstNode for ExactTypeBound<S>
where
    TypeExpr<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.ty.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ExactTypeBound<S>
where
    TypeExpr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.kw, Syntax::Keyword);
        self.ty.visit_spans(None, brack_depth, visit);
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

#[derive(Debug)]
pub struct ColonBound<S: HirPass> {
    /// `:`
    pub colon: RelSpan,
    pub bound: TypeBound<S>,
}

impl<S: HirPass> AstNode for ColonBound<S>
where
    TypeBound<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.colon.start
    }

    fn span_end(&self) -> uspan {
        self.bound.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ColonBound<S>
where
    TypeBound<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.colon, Syntax::Normal);
        self.bound.visit_spans(None, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for ColonBound<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = ColonBound<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { colon, bound } = self;
        let bound = bound.walk(visitor);
        Ok(ColonBound {
            colon,
            bound: bound?,
        })
    }
}

#[derive(Debug)]
pub struct MemberBound<S: HirPass> {
    /// `has`
    pub kw: RelSpan,
    /// Identifier
    pub member: RelSpan,
    pub req: Option<ColonBound<S>>,
}

impl<S: HirPass> AstNode for MemberBound<S>
where
    ColonBound<S>: AstNode,
{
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

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for MemberBound<S>
where
    ColonBound<S>: VisitSpans<F>,
{
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.kw, Syntax::Keyword);
        visit(self.member, hint.unwrap_or(Syntax::Param));
        if let Some(req) = &self.req {
            req.visit_spans(None, brack_depth, visit);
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

/// UNDER CONSTRUCTION
#[derive(Debug)]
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
        todo!()
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for OverloadBound
where
    V: ?Sized + Visitor<S>,
{
    type Output = OverloadBound;

    fn walk(self, _visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        todo!()
    }
}

#[derive(Debug)]
pub struct ExprBound<S: HirPass> {
    /// `for`
    pub kw: RelSpan,
    /// Identifier
    pub param: S::VarDcl,
    /// `:`
    pub colon: RelSpan,
    pub expr: Expr<S>,
}

impl<S: HirPass> AstNode for ExprBound<S>
where
    Expr<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.expr.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ExprBound<S>
where
    S::VarDcl: VisitSpans<F>,
    Expr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.kw, Syntax::Keyword);
        self.param
            .visit_spans(Some(Syntax::Param), brack_depth, visit);
        visit(self.colon, Syntax::Keyword);
        self.expr.visit_spans(None, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for ExprBound<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = ExprBound<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            kw,
            param,
            colon,
            expr,
        } = self;
        visitor.push_layer();
        let param = visitor.visit_var_dcl(param);
        let expr = expr.walk(visitor);
        visitor.pop_layer();
        Ok(ExprBound {
            kw,
            param: param?,
            colon,
            expr: expr?,
        })
    }
}

#[derive(Debug)]
pub struct GroupedBound<S: HirPass> {
    /// `(`
    pub open: RelSpan,
    pub inner: TypeBound<S>,
    /// `)`
    pub close: RelSpan,
}

impl<S: HirPass> AstNode for GroupedBound<S> {
    fn span_start(&self) -> uspan {
        self.open.start
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for GroupedBound<S>
where
    TypeBound<S>: VisitSpans<F>,
{
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.open, Syntax::Bracket(brack_depth));
        self.inner
            .visit_spans(hint, brack_depth.wrapping_add(1), visit);
        visit(self.close, Syntax::Bracket(brack_depth));
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for GroupedBound<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = GroupedBound<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { open, inner, close } = self;
        let inner = inner.walk(visitor);
        Ok(GroupedBound {
            open,
            inner: inner?,
            close,
        })
    }
}

#[derive(Debug, AstNodeEnum, VisitSpansEnum, Walkable)]
pub enum TypeBound<S: HirPass> {
    Combo(Box<ComboBound<S>>),
    Not(Box<NegativeBound<S>>),
    Exact(Box<ExactTypeBound<S>>),
    Has(Box<MemberBound<S>>),
    Shape(Box<FunType<S>>),
    Supports(Box<OverloadBound>),
    Satisfies(Box<ExprBound<S>>),
    Group(Box<GroupedBound<S>>),
}

impl<S: HirPass> Expectable for TypeBound<S> {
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
pub struct Literal<S: HirPass> {
    pub kind: S::Literal,
    pub span: RelSpan,
}

impl<S: HirPass> AstNode for Literal<S> {
    fn span(&self) -> RelSpan {
        self.span
    }
}

impl GetSyntax for LiteralKind {
    fn syntax(&self) -> Syntax {
        match self {
            Self::None | Self::Nevr | Self::Bool(_) => Syntax::LanguageDefined,
            Self::Number(_) => Syntax::NumberLiteral,
            Self::Char => Syntax::CharLiteral,
            Self::Text => Syntax::TextLiteral,
            Self::Macro => Syntax::MacroName,
        }
    }
}

impl GetSyntax for LinkedLiteralValue {
    fn syntax(&self) -> Syntax {
        match self {
            Self::None | Self::Nevr | Self::Bool(_) => Syntax::LanguageDefined,
            Self::Byte(_) | Self::Uint(_) | Self::Sint(_) | Self::Flpt(_) => Syntax::NumberLiteral,
            Self::Char(_) => Syntax::CharLiteral,
            Self::Text(_) => Syntax::TextLiteral,
        }
    }
}

impl<S: HirPass<Literal: GetSyntax>, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Literal<S> {
    fn visit_spans(&self, _hint: Option<Syntax>, _brack_depth: u8, visit: &mut F) {
        needs_review!((), "what about the negative sign span?");
        visit(self.span, self.kind.syntax());
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for Literal<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = Literal<V::Output>;
    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { kind, span } = self;
        let kind = visitor.visit_literal(kind);
        Ok(Literal { kind: kind?, span })
    }
}

impl<S: HirPass> Expectable for Literal<S> {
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
        visit(self.kw_span, Syntax::LanguageDefined);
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
    fn visit_spans(&self, _hint: Option<Syntax>, _brack_depth: u8, visit: &mut F) {
        visit(self.ident, Syntax::Modname);
        visit(self.sep, Syntax::Normal);
    }
}

#[derive(Debug)]
pub struct Member {
    /// Identifier
    pub ident: RelSpan,
}

impl AstNode for Member {
    fn span(&self) -> RelSpan {
        self.ident
    }
}

impl<F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Member {
    fn visit_spans(&self, _hint: Option<Syntax>, _brack_depth: u8, visit: &mut F) {
        visit(self.ident, Syntax::Variable); // TODO: it depends; a member could be a function
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for Member
where
    V: ?Sized + Visitor<S>,
{
    type Output = Member;

    fn walk(self, _visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        needs_review!(Ok(self), "missing implementation")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Variable {
    /// [`None`] if `me`, otherwise not a `me` variable
    pub path: Option<Vec<ModPathPart>>,
    /// Identifier or `me`
    pub ident: RelSpan,
}

impl Variable {
    pub const fn is_me(&self) -> bool {
        self.path.is_none()
    }
}

impl AstNode for Variable {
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

impl<F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Variable {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        if let Some(path) = &self.path {
            for part in path {
                part.visit_spans(None, brack_depth, visit);
            }
        }
        visit(
            self.ident,
            hint.unwrap_or(if self.is_me() {
                Syntax::LanguageVariable
            } else {
                Syntax::Variable
            }),
        );
    }
}

#[derive(Debug, AstNodeEnum, VisitSpansEnum, Walkable)]
pub enum BlockExpr<S: HirPass> {
    If(Box<IfStmt<S>>),
    Pick(Box<PickStmt<S>>),
    Loop(Box<LoopBlock<S>>),
    Block(BlockStmt<S>),
}

#[derive(Debug, AstNodeEnum, VisitSpansEnum)]
pub enum Expr<S: HirPass> {
    Block(BlockExpr<S>),
    Binary(Box<Binary<S>>),
    Unary(Box<Unary<S>>),
    Index(Box<Subscript<S>>),
    Call(Box<FnCall<S>>),
    Literal(Literal<S>),
    /// Array literal
    Sequence(Box<Sequence<S>>),
    // TODO: `rec` literal
    Directive(Directive),
    Member(Member),
    Variable(S::VarRef),
    Grouping(Box<Grouping<S>>),
    Type(Box<TypeExpr<S>>),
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
            Self::Unary(x) => x.walk(visitor).map(Expr::Unary),
            Self::Index(x) => x.walk(visitor).map(Expr::Index),
            Self::Call(x) => x.walk(visitor).map(Expr::Call),
            Self::Literal(x) => x.walk(visitor).map(Expr::Literal),
            Self::Sequence(x) => x.walk(visitor).map(Expr::Sequence),
            Self::Directive(x) => Ok(Expr::Directive(x)),
            Self::Member(x) => x.walk(visitor).map(Expr::Member),
            Self::Variable(x) => visitor.visit_var_ref(x).map(Expr::Variable),
            Self::Grouping(x) => x.walk(visitor).map(Expr::Grouping),
            Self::Type(x) => x.walk(visitor).map(Expr::Type),
        }
    }
}

impl<S: HirPass> Expectable for Expr<S> {
    const EXPECTED: ExpectedToken = ExpectedToken::Expr;
}

#[derive(Debug, AstNodeEnum, VisitSpansEnum, Walkable)]
pub enum OrBody<S: HirPass> {
    More(IfStmt<S>),
    Last(BlockStmt<S>),
}

impl<S: HirPass> Expectable for OrBody<S> {
    const EXPECTED: ExpectedToken = ExpectedToken::BlockOrIf;
}

#[derive(Debug)]
pub struct OrStmt<S: HirPass> {
    /// `or`
    pub kw: RelSpan,
    pub body: OrBody<S>,
}

impl<S: HirPass> AstNode for OrStmt<S> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.body.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for OrStmt<S>
where
    OrBody<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.kw, Syntax::FlowKeyword);
        self.body.visit_spans(None, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for OrStmt<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = OrStmt<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { kw, body } = self;
        let body = body.walk(visitor);
        Ok(OrStmt { kw, body: body? })
    }
}

#[derive(Debug)]
pub struct IfStmt<S: HirPass> {
    /// `if`
    pub kw: RelSpan,
    pub pred: Expr<S>,
    pub then: BlockStmt<S>,
    pub or: Option<Box<OrStmt<S>>>,
}

impl<S: HirPass> AstNode for IfStmt<S> {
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

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for IfStmt<S>
where
    Expr<S>: VisitSpans<F>,
    BlockStmt<S>: VisitSpans<F>,
    OrStmt<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.kw, Syntax::FlowKeyword);
        self.pred.visit_spans(None, brack_depth, visit);
        self.then.visit_spans(None, brack_depth, visit);
        if let Some(or) = &self.or {
            or.visit_spans(None, brack_depth, visit);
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

#[derive(Debug)]
pub struct PickPatternDefault<S: HirPass> {
    /// `or`
    pub kw: RelSpan,
    /// Ident
    pub name: S::VarDcl,
}

impl<S: HirPass> AstNode for PickPatternDefault<S>
where
    S::VarDcl: AstNode,
{
    fn span_start(&self) -> uspan {
        self.kw.span_start()
    }

    fn span_end(&self) -> uspan {
        self.name.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for PickPatternDefault<S>
where
    S::VarDcl: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.kw, Syntax::Keyword);
        self.name
            .visit_spans(Some(Syntax::Variable), brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for PickPatternDefault<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = PickPatternDefault<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { kw, name } = self;
        let name = visitor.visit_var_dcl(name);
        Ok(PickPatternDefault { kw, name: name? })
    }
}

#[derive(Debug)]
pub struct OrPattern<S: HirPass> {
    /// Must have at least 1 element.
    /// Separated by `|` (which is not stored)
    pub options: Vec<PickPatternValue<S>>,
}

impl<S: HirPass> AstNode for OrPattern<S>
where
    PickPatternValue<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.options
            .first()
            .expect("or-pattern should have at least 2 elements")
            .span_start()
    }

    fn span_end(&self) -> uspan {
        self.options
            .last()
            .expect("or-pattern should have at least 2 elements")
            .span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for OrPattern<S>
where
    PickPatternValue<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let Self { options } = self;
        for option in options {
            option.visit_spans(None, brack_depth, visit);
        }
    }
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

#[derive(Debug, AstNodeEnum, VisitSpansEnum)]
pub enum PickPatternValue<S: HirPass> {
    Constant(S::VarRef),
    Literal(Literal<S>),
}

impl<V, S: HirPass> TreeWalk<V, S> for PickPatternValue<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = PickPatternValue<V::Output>;
    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        match self {
            Self::Constant(x) => visitor.visit_var_ref(x).map(PickPatternValue::Constant),
            Self::Literal(x) => x.walk(visitor).map(PickPatternValue::Literal),
        }
    }
}

#[derive(Debug, AstNodeEnum, VisitSpansEnum, Walkable)]
pub enum PickPattern<S: HirPass> {
    Values(OrPattern<S>),
    Default(PickPatternDefault<S>),
}

#[derive(Debug)]
pub struct PickArm<S: HirPass> {
    pub pattern: PickPattern<S>,
    /// `=>`
    pub arrow: RelSpan,
    pub then: BlockStmt<S>,
}

impl<S: HirPass> AstNode for PickArm<S>
where
    PickPattern<S>: AstNode,
    BlockStmt<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.pattern.span_start()
    }

    fn span_end(&self) -> uspan {
        self.then.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for PickArm<S>
where
    PickPattern<S>: VisitSpans<F>,
    BlockStmt<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        self.pattern.visit_spans(None, brack_depth, visit);
        visit(self.arrow, Syntax::Normal);
        self.then.visit_spans(None, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for PickArm<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = PickArm<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            pattern,
            arrow,
            then,
        } = self;
        let pattern = pattern.walk(visitor);
        let then = then.walk(visitor);
        Ok(PickArm {
            pattern: pattern?,
            arrow,
            then: then?,
        })
    }
}

#[derive(Debug)]
pub struct PickStmt<S: HirPass> {
    /// `pick`
    pub kw: RelSpan,
    pub expr: Expr<S>,
    /// `{`
    pub open: RelSpan,
    pub arms: Vec<PickArm<S>>,
    /// `}`
    pub close: RelSpan,
}

impl<S: HirPass> AstNode for PickStmt<S> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.close.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for PickStmt<S>
where
    Expr<S>: VisitSpans<F>,
    PickArm<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.kw, Syntax::FlowKeyword);
        self.expr.visit_spans(None, brack_depth, visit);
        visit(self.open, Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for arm in &self.arms {
            arm.visit_spans(None, inner_depth, visit);
        }
        visit(self.close, Syntax::Bracket(brack_depth));
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for PickStmt<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = PickStmt<V::Output>;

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
        Ok(PickStmt {
            kw,
            expr: expr?,
            open,
            arms: arms?,
            close,
        })
    }
}

#[derive(Debug)]
pub struct DferParam<S: HirPass> {
    /// `(`
    pub open: RelSpan,
    pub param: BindingPattern<S>,
    /// `)`
    pub close: RelSpan,
}

impl<S: HirPass> AstNode for DferParam<S> {
    fn span_start(&self) -> uspan {
        self.open.start
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for DferParam<S>
where
    BindingPattern<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.open, Syntax::Bracket(brack_depth));
        self.param
            .visit_spans(None, brack_depth.wrapping_add(1), visit);
        visit(self.close, Syntax::Bracket(brack_depth));
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for DferParam<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = DferParam<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { open, param, close } = self;
        let param = param.walk(visitor);
        Ok(DferParam {
            open,
            param: param?,
            close,
        })
    }
}

#[derive(Debug)]
pub struct DeclDfer<S: HirPass> {
    /// `dfer`
    pub kw: RelSpan,
    pub param: Option<DferParam<S>>,
    pub on_pop: BlockStmt<S>,
}

impl<S: HirPass> AstNode for DeclDfer<S> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.on_pop.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for DeclDfer<S>
where
    DferParam<S>: VisitSpans<F>,
    BlockStmt<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.kw, Syntax::FlowKeyword);
        if let Some(param) = &self.param {
            param.visit_spans(None, brack_depth, visit);
        }
        self.on_pop.visit_spans(None, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for DeclDfer<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = DeclDfer<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { kw, param, on_pop } = self;
        let param = param.walk(visitor);
        let on_pop = on_pop.walk(visitor);
        Ok(DeclDfer {
            kw,
            param: param?,
            on_pop: on_pop?,
        })
    }
}

#[derive(Debug)]
pub enum LoopKind<S: HirPass> {
    /// `kw` is `loop`
    Loop,

    /// `kw` is `cord`
    Cord,

    /// `kw` is `rep`
    Rep {
        /// The condition on which the loop will continue
        pred: Expr<S>,
    },

    /// `kw` is `for`
    For {
        /// The variable `iter` items are stored in
        bind: BindingPattern<S>,
        /// `in`
        in_kw: RelSpan,
        /// An expression which produces an iterable value
        /// (i.e. a value which overloads `++`)
        iter: Expr<S>,
    },
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for LoopKind<S>
where
    Expr<S>: VisitSpans<F>,
    BindingPattern<S>: VisitSpans<F>,
{
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        match self {
            Self::Loop | Self::Cord => {}
            Self::Rep { pred } => pred.visit_spans(hint, brack_depth, visit),
            Self::For { bind, in_kw, iter } => {
                bind.visit_spans(Some(Syntax::Variable), brack_depth, visit);
                visit(*in_kw, Syntax::FlowKeyword);
                iter.visit_spans(None, brack_depth, visit);
            }
        }
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for LoopKind<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = LoopKind<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        Ok(match self {
            Self::Loop => LoopKind::Loop,
            Self::Cord => LoopKind::Cord,
            Self::Rep { pred } => {
                let pred = pred.walk(visitor);
                LoopKind::Rep { pred: pred? }
            }
            Self::For { bind, in_kw, iter } => {
                let bind = bind.walk(visitor);
                let iter = iter.walk(visitor);
                LoopKind::For {
                    bind: bind?,
                    in_kw,
                    iter: iter?,
                }
            }
        })
    }
}

#[derive(Debug)]
pub struct LoopBlock<S: HirPass> {
    pub label: Option<ScopeLabel<S>>,
    /// variant-dependent
    pub kw: RelSpan,
    pub kind: LoopKind<S>,
    /// the code that gets repeated
    pub block: BlockStmt<S>,
}

impl<S: HirPass> AstNode for LoopBlock<S>
where
    ScopeLabel<S>: AstNode,
    BlockStmt<S>: AstNode,
{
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

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for LoopBlock<S>
where
    ScopeLabel<S>: VisitSpans<F>,
    LoopKind<S>: VisitSpans<F>,
    BlockStmt<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        if let Some(label) = &self.label {
            label.visit_spans(None, brack_depth, visit);
        }
        visit(self.kw, Syntax::FlowKeyword);
        self.kind.visit_spans(None, brack_depth, visit);
        self.block.visit_spans(None, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for LoopBlock<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = LoopBlock<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            label,
            kw,
            kind,
            block,
        } = self;
        let label = label.walk(visitor);
        let kind = kind.walk(visitor);
        let block = block.walk(visitor);
        Ok(LoopBlock {
            label: label?,
            kw,
            kind: kind?,
            block: block?,
        })
    }
}

impl<S: HirPass> Expectable for LoopBlock<S> {
    const EXPECTED: ExpectedToken = ExpectedToken::LoopBlock;
}

#[derive(Debug)]
pub struct FailStmt<S: HirPass> {
    /// `fail`
    pub kw: RelSpan,
    pub value: Option<Expr<S>>,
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

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for FailStmt<S>
where
    Expr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.kw, Syntax::FlowKeyword);
        if let Some(value) = &self.value {
            value.visit_spans(None, brack_depth, visit);
        }
        visit(self.semi, Syntax::Normal);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for FailStmt<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = FailStmt<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { kw, value, semi } = self;
        let value = value.walk(visitor);
        Ok(FailStmt {
            kw,
            value: value?,
            semi,
        })
    }
}

#[derive(Debug)]
pub struct GiveStmt<S: HirPass> {
    /// `give`
    pub kw: RelSpan,
    pub value: Option<Expr<S>>,
    /// `;`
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

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for GiveStmt<S>
where
    Expr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.kw, Syntax::FlowKeyword);
        if let Some(value) = &self.value {
            value.visit_spans(None, brack_depth, visit);
        }
        visit(self.semi, Syntax::Normal);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for GiveStmt<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = GiveStmt<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { kw, value, semi } = self;
        let value = value.walk(visitor);
        Ok(GiveStmt {
            kw,
            value: value?,
            semi,
        })
    }
}

#[derive(Debug)]
pub struct EmitStmt<S: HirPass> {
    /// `emit`
    pub kw: RelSpan,
    pub value: Option<Expr<S>>,
    /// `;`
    pub semi: RelSpan,
}

impl<S: HirPass> AstNode for EmitStmt<S> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.semi.end
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for EmitStmt<S>
where
    Expr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.kw, Syntax::FlowKeyword);
        if let Some(value) = &self.value {
            value.visit_spans(None, brack_depth, visit);
        }
        visit(self.semi, Syntax::Normal);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for EmitStmt<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = EmitStmt<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { kw, value, semi } = self;
        let value = value.walk(visitor);
        Ok(EmitStmt {
            kw,
            value: value?,
            semi,
        })
    }
}

#[derive(Debug)]
pub struct DoneStmt<S: HirPass> {
    /// `done`
    pub kw: RelSpan,
    pub label: Option<S::LabelRef>,
    pub value: Option<Expr<S>>,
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

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for DoneStmt<S>
where
    S::LabelRef: VisitSpans<F>,
    Expr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.kw, Syntax::FlowKeyword);
        if let Some(label) = &self.label {
            label.visit_spans(None, brack_depth, visit);
        }
        if let Some(value) = &self.value {
            value.visit_spans(None, brack_depth, visit);
        }
        visit(self.semi, Syntax::Normal);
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
            value,
            semi,
        } = self;
        let label = label.map(|x| visitor.visit_label_ref(x)).transpose();
        let value = value.walk(visitor);
        Ok(DoneStmt {
            kw,
            label: label?,
            value: value?,
            semi,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkipStmt<S: HirPass> {
    /// `skip`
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

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for SkipStmt<S>
where
    S::LabelRef: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.kw, Syntax::FlowKeyword);
        if let Some(label) = &self.label {
            label.visit_spans(None, brack_depth, visit);
        }
        visit(self.semi, Syntax::Normal);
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

#[derive(Debug)]
pub struct BlockStmt<S: HirPass> {
    /// `{`
    pub open: RelSpan,
    pub body: Vec<Decl<S>>,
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

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for BlockStmt<S>
where
    Decl<S>: VisitSpans<F>,
    Expr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let Self {
            open,
            ref body,
            ref out,
            close,
        } = *self;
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

impl<V, S: HirPass> TreeWalk<V, S> for BlockStmt<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = BlockStmt<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            open,
            body,
            out,
            close,
        } = self;
        let body = body.walk(visitor);
        let out = out.walk(visitor);
        Ok(BlockStmt {
            open,
            body: body?,
            out: out?,
            close,
        })
    }
}

impl<S: HirPass> Expectable for BlockStmt<S> {
    const EXPECTED: ExpectedToken = ExpectedToken::BlockStmt;
}

#[derive(Debug)]
pub struct ExprStmt<S: HirPass> {
    pub expr: Expr<S>,
    /// `;`
    pub semi: RelSpan,
}

impl<S: HirPass> AstNode for ExprStmt<S>
where
    Expr<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.expr.span_start()
    }

    fn span_end(&self) -> uspan {
        self.semi.end
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ExprStmt<S>
where
    Expr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        self.expr.visit_spans(None, brack_depth, visit);
        visit(self.semi, Syntax::Normal);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for ExprStmt<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = ExprStmt<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { expr, semi } = self;
        let expr = expr.walk(visitor);
        Ok(ExprStmt { expr: expr?, semi })
    }
}

#[derive(Debug, AstNodeEnum, VisitSpansEnum, Walkable)]
pub enum Stmt<S: HirPass> {
    Expr(ExprStmt<S>),
    If(IfStmt<S>),
    Pick(PickStmt<S>),
    Loop(LoopBlock<S>),
    Fail(FailStmt<S>),
    Give(GiveStmt<S>),
    Emit(EmitStmt<S>),
    Done(DoneStmt<S>),
    Skip(SkipStmt<S>),
    Block(BlockStmt<S>),
}

impl<S: HirPass> Expectable for Stmt<S> {
    const EXPECTED: ExpectedToken = ExpectedToken::Statement;
}

#[derive(Debug)]
pub struct Program<S: HirPass> {
    pub units: Vec<ProgramUnit<S>>,
}

impl<S: HirPass> std::ops::Deref for Program<S> {
    type Target = Vec<ProgramUnit<S>>;

    fn deref(&self) -> &Self::Target {
        &self.units
    }
}

impl<S: HirPass> std::ops::DerefMut for Program<S> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.units
    }
}

impl<S: HirPass> IntoIterator for Program<S> {
    type Item = ProgramUnit<S>;
    type IntoIter = std::vec::IntoIter<ProgramUnit<S>>;

    fn into_iter(self) -> Self::IntoIter {
        self.units.into_iter()
    }
}

impl<'prgm, S: HirPass> IntoIterator for &'prgm Program<S> {
    type Item = &'prgm ProgramUnit<S>;
    type IntoIter = std::slice::Iter<'prgm, ProgramUnit<S>>;

    fn into_iter(self) -> Self::IntoIter {
        self.units.iter()
    }
}

impl<'prgm, S: HirPass> IntoIterator for &'prgm mut Program<S> {
    type Item = &'prgm mut ProgramUnit<S>;
    type IntoIter = std::slice::IterMut<'prgm, ProgramUnit<S>>;

    fn into_iter(self) -> Self::IntoIter {
        self.units.iter_mut()
    }
}

#[derive(Debug)]
pub struct ProgramUnit<S: HirPass> {
    pub file: FileId,
    pub decls: Vec<Decl<S>>,
}

impl<S: HirPass> std::ops::Deref for ProgramUnit<S> {
    type Target = Vec<Decl<S>>;

    fn deref(&self) -> &Self::Target {
        &self.decls
    }
}

impl<S: HirPass> std::ops::DerefMut for ProgramUnit<S> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.decls
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for ProgramUnit<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = ProgramUnit<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { file, decls } = self;
        let decls = decls.walk(visitor);
        Ok(ProgramUnit {
            file,
            decls: decls?,
        })
    }
}

#[derive(Debug, AstNodeEnum, VisitSpansEnum, Walkable)]
pub enum Decl<S: HirPass> {
    Mod(DeclMod<S>),
    On(DeclOn<S>),
    Var(DeclVar<S>),
    Fun(DeclFun<S>),
    Type(DeclType<S>),
    Dfer(DeclDfer<S>),
    Stmt(Stmt<S>),
}

impl<S: HirPass> Expectable for Decl<S> {
    const EXPECTED: ExpectedToken = ExpectedToken::Declaration;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeclMod<S: HirPass> {
    // TBD: visibility?
    /// `mod`
    pub kw: RelSpan,
    /// Identifier
    pub name: S::ModDcl,
    /// `;`
    pub semi: RelSpan,
}

impl<S: HirPass> AstNode for DeclMod<S> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.semi.end
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for DeclMod<S>
where
    S::ModDcl: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.kw, Syntax::Keyword);
        self.name
            .visit_spans(Some(Syntax::Modname), brack_depth, visit);
        visit(self.semi, Syntax::Normal);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for DeclMod<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = DeclMod<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { kw, name, semi } = self;
        let name = visitor.visit_mod_dcl(name);
        Ok(DeclMod {
            kw,
            name: name?,
            semi,
        })
    }
}

#[derive(Debug)]
pub struct DeclOn<S: HirPass> {
    /// `on`
    pub kw: RelSpan,
    pub params: Option<GenericParams<S>>,
    pub target: TypeExpr<S>,
    pub iff: Option<IffClause<S>>,
    pub body: BlockStmt<S>,
}

impl<S: HirPass> AstNode for DeclOn<S>
where
    BlockStmt<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.body.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for DeclOn<S>
where
    GenericParams<S>: VisitSpans<F>,
    TypeExpr<S>: VisitSpans<F>,
    IffClause<S>: VisitSpans<F>,
    BlockStmt<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.kw, Syntax::Keyword);
        if let Some(params) = &self.params {
            params.visit_spans(None, brack_depth, visit);
        }
        self.target.visit_spans(None, brack_depth, visit);
        if let Some(iff) = &self.iff {
            iff.visit_spans(None, brack_depth, visit);
        }
        self.body.visit_spans(None, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for DeclOn<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = DeclOn<V::Output>;
    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            kw,
            params,
            target,
            iff,
            body,
        } = self;
        let params = params.walk(visitor);
        let target = target.walk(visitor);
        let iff = iff.walk(visitor);
        let body = body.walk(visitor);

        Ok(DeclOn {
            kw,
            params: params?,
            target: target?,
            iff: iff?,
            body: body?,
        })
    }
}

#[derive(Debug)]
pub struct DeclVar<S: HirPass> {
    /// `uni`, `let`, or `pvt`
    pub kw: VarKeyword,
    pub kw_span: RelSpan,
    pub binding: BindingPattern<S>,
    pub ty: Option<TypeAnnotation<S>>,
    pub assignment: Option<Assignment<S>>,
    /// `;`
    pub semi: RelSpan,
}

impl<S: HirPass> AstNode for DeclVar<S> {
    fn span_start(&self) -> uspan {
        self.kw_span.start
    }

    fn span_end(&self) -> uspan {
        self.semi.end
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for DeclVar<S>
where
    BindingPattern<S>: VisitSpans<F>,
    TypeAnnotation<S>: VisitSpans<F>,
    Assignment<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.kw_span, Syntax::Keyword);
        self.binding.visit_spans(
            Some(match self.kw {
                VarKeyword::Let => Syntax::Variable,
                VarKeyword::Uni => Syntax::Uniform,
                VarKeyword::Pvt => Syntax::Constant,
            }),
            brack_depth,
            visit,
        );
        if let Some(ty) = &self.ty {
            ty.visit_spans(None, brack_depth, visit);
        }
        if let Some(assignment) = &self.assignment {
            assignment.visit_spans(None, brack_depth, visit);
        }
        visit(self.semi, Syntax::Normal);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for DeclVar<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = DeclVar<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            kw,
            kw_span,
            binding,
            ty,
            assignment,
            semi,
        } = self;
        let binding = binding.walk(visitor);
        let ty = ty.walk(visitor);
        let assignment = assignment.walk(visitor);
        Ok(DeclVar {
            kw,
            kw_span,
            binding: binding?,
            ty: ty?,
            assignment: assignment?,
            semi,
        })
    }
}

/// Same syntax as [`Field`], for now.
/// Guaranteed not to use visibility modifiers in the future, and uses [`Syntax::Param`] instead of [`Syntax::Field`].
#[derive(Debug)]
pub struct FnParam<S: HirPass> {
    /// Ident
    pub name: S::VarDcl,
    pub ty: TypeAnnotation<S>,
}

impl<S: HirPass> AstNode for FnParam<S>
where
    S::VarDcl: AstNode,
    TypeAnnotation<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.name.span_start()
    }

    fn span_end(&self) -> uspan {
        self.ty.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for FnParam<S>
where
    S::VarDcl: VisitSpans<F>,
    TypeAnnotation<S>: VisitSpans<F>,
{
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        self.name
            .visit_spans(Some(Syntax::Param), brack_depth, visit);
        self.ty.visit_spans(hint, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for FnParam<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = FnParam<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { name, ty } = self;
        let name = visitor.visit_var_dcl(name);
        let ty = ty.walk(visitor);
        Ok(FnParam {
            name: name?,
            ty: ty?,
        })
    }
}

// TBD: is this a VarDcl?
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SelfParam<S: HirPass> {
    /// `me`
    pub span: S::VarDcl,
}

impl<S: HirPass> AstNode for SelfParam<S>
where
    S::VarDcl: AstNode,
{
    fn span(&self) -> RelSpan {
        self.span.span()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for SelfParam<S>
where
    S::VarDcl: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        self.span
            .visit_spans(Some(Syntax::LanguageVariable), brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for SelfParam<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = SelfParam<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { span } = self;
        let span = visitor.visit_var_dcl(span);
        Ok(SelfParam { span: span? })
    }
}

#[derive(Debug)]
pub struct FnSignature<S: HirPass> {
    /// `fun`
    pub kw: RelSpan,
    /// Ident
    pub name: S::ItemDcl,
    pub generics: Option<GenericParams<S>>,
    /// `(`
    pub open: RelSpan,
    pub self_param: Option<SelfParam<S>>,
    /// Comma-separated (commas are not stored)
    pub params: Vec<FnParam<S>>,
    /// `)`
    pub close: RelSpan,
    pub ret: Option<FunRet<S>>,
    pub iff: Option<IffClause<S>>,
}

impl<S: HirPass> AstNode for FnSignature<S>
where
    IffClause<S>: AstNode,
    FunRet<S>: AstNode,
{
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

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for FnSignature<S>
where
    S::ItemDcl: VisitSpans<F>,
    GenericParams<S>: VisitSpans<F>,
    SelfParam<S>: VisitSpans<F>,
    FnParam<S>: VisitSpans<F>,
    FunRet<S>: VisitSpans<F>,
    IffClause<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.kw, Syntax::Keyword);
        self.name
            .visit_spans(Some(Syntax::Callable), brack_depth, visit);
        if let Some(generics) = &self.generics {
            generics.visit_spans(None, brack_depth, visit);
        }
        visit(self.open, Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        if let Some(self_param) = &self.self_param {
            self_param.visit_spans(None, brack_depth, visit);
        }
        for param in &self.params {
            param.visit_spans(None, inner_depth, visit);
        }
        visit(self.close, Syntax::Bracket(brack_depth));
        if let Some(ret) = &self.ret {
            ret.visit_spans(None, brack_depth, visit);
        }
        if let Some(iff) = &self.iff {
            iff.visit_spans(None, brack_depth, visit);
        }
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for FnSignature<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = FnSignature<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            kw,
            name,
            generics,
            open,
            self_param,
            params,
            close,
            ret,
            iff,
        } = self;
        let name = visitor.visit_item_dcl(name);
        let generics = generics.walk(visitor);
        let self_param = self_param.walk(visitor);
        let params = params.walk(visitor);
        let ret = ret.walk(visitor);
        let iff = iff.walk(visitor);
        Ok(FnSignature {
            kw,
            name: name?,
            generics: generics?,
            open,
            self_param: self_param?,
            params: params?,
            close,
            ret: ret?,
            iff: iff?,
        })
    }
}

#[derive(Debug)]
pub struct DefFun<S: HirPass> {
    pub head: FnSignature<S>,
    pub body: BlockStmt<S>,
}

impl<S: HirPass> AstNode for DefFun<S>
where
    FnSignature<S>: AstNode,
    BlockStmt<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.head.span_start()
    }

    fn span_end(&self) -> uspan {
        self.body.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for DefFun<S>
where
    FnSignature<S>: VisitSpans<F>,
    BlockStmt<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        self.head.visit_spans(None, brack_depth, visit);
        self.body.visit_spans(None, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for DefFun<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = DefFun<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { head, body } = self;
        let head = head.walk(visitor);
        let body = body.walk(visitor);
        Ok(DefFun {
            head: head?,
            body: body?,
        })
    }
}

#[derive(Debug)]
pub struct AnnounceFun<S: HirPass> {
    pub head: FnSignature<S>,
    /// `;`
    pub semi: RelSpan,
}

impl<S: HirPass> AstNode for AnnounceFun<S>
where
    FnSignature<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.head.span_start()
    }

    fn span_end(&self) -> uspan {
        self.semi.end
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for AnnounceFun<S>
where
    FnSignature<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        self.head.visit_spans(None, brack_depth, visit);
        visit(self.semi, Syntax::Normal);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for AnnounceFun<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = AnnounceFun<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { head, semi } = self;
        let head = head.walk(visitor);
        Ok(AnnounceFun { head: head?, semi })
    }
}

#[derive(Debug, AstNodeEnum, VisitSpansEnum, Walkable)]
pub enum DeclFun<S: HirPass> {
    Declare(AnnounceFun<S>),
    Define(DefFun<S>),
}

#[derive(Debug)]
pub struct BindingPattern<S: HirPass> {
    // TBD: what else can a pattern be?
    pub ident: S::VarDcl,
}

impl<S: HirPass> AstNode for BindingPattern<S>
where
    S::VarDcl: AstNode,
{
    fn span(&self) -> RelSpan {
        self.ident.span()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for BindingPattern<S>
where
    S::VarDcl: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        self.ident
            .visit_spans(Some(Syntax::Variable), brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for BindingPattern<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = BindingPattern<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { ident } = self;
        let ident = visitor.visit_var_dcl(ident);
        Ok(BindingPattern { ident: ident? })
    }
}

impl<S: HirPass> Expectable for BindingPattern<S> {
    const EXPECTED: ExpectedToken = ExpectedToken::Pattern;
}

#[derive(Debug)]
pub struct TypeAnnotation<S: HirPass> {
    /// `:`
    pub colon: RelSpan,
    // TODO: should type annotations be different from type expressions?
    pub ty: TypeExpr<S>,
}

impl<S: HirPass> AstNode for TypeAnnotation<S>
where
    TypeExpr<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.colon.start
    }

    fn span_end(&self) -> uspan {
        self.ty.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for TypeAnnotation<S>
where
    TypeExpr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.colon, Syntax::Normal);
        self.ty.visit_spans(None, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for TypeAnnotation<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = TypeAnnotation<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { colon, ty } = self;
        let ty = ty.walk(visitor);
        Ok(TypeAnnotation { colon, ty: ty? })
    }
}

impl<S: HirPass> Expectable for TypeAnnotation<S> {
    const EXPECTED: ExpectedToken = ExpectedToken::TypeAnnotation;
}

#[derive(Debug)]
pub struct Assignment<S: HirPass> {
    /// `=`
    pub op: RelSpan,
    pub expr: Expr<S>,
}

impl<S: HirPass> AstNode for Assignment<S>
where
    Expr<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.op.start
    }

    fn span_end(&self) -> uspan {
        self.expr.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Assignment<S>
where
    Expr<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.op, Syntax::Normal);
        self.expr.visit_spans(None, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for Assignment<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = Assignment<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { op, expr } = self;
        let expr = expr.walk(visitor);
        Ok(Assignment { op, expr: expr? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Label {
    /// `.`
    pub dot: RelSpan,
    /// identifier
    pub name: RelSpan,
}

impl AstNode for Label {
    fn span_start(&self) -> uspan {
        self.dot.start
    }

    fn span_end(&self) -> uspan {
        self.name.end
    }
}

impl<F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Label {
    fn visit_spans(&self, _hint: Option<Syntax>, _brack_depth: u8, visit: &mut F) {
        visit(self.dot, Syntax::Normal);
        visit(self.name, Syntax::Label);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScopeLabel<S: HirPass> {
    pub label: S::LabelDcl,
    /// `:`
    pub colon: RelSpan,
}

impl<S: HirPass> AstNode for ScopeLabel<S>
where
    S::LabelDcl: AstNode,
{
    fn span_start(&self) -> uspan {
        self.label.span_start()
    }

    fn span_end(&self) -> uspan {
        self.colon.end
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ScopeLabel<S>
where
    S::LabelDcl: VisitSpans<F>,
{
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        self.label.visit_spans(hint, brack_depth, visit);
        visit(self.colon, Syntax::Normal);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for ScopeLabel<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = ScopeLabel<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { label, colon } = self;
        let label = visitor.visit_label_dcl(label);
        Ok(ScopeLabel {
            label: label?,
            colon,
        })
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

#[derive(Debug)]
pub struct DeclRec<S: HirPass> {
    // TODO: visibility?
    /// `rec`
    pub kw: RelSpan,
    /// Identifier
    pub name: S::ItemDcl,
    pub generics: Option<GenericParams<S>>,
    pub body: FieldSet<S>,
}

impl<S: HirPass> AstNode for DeclRec<S> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.body.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for DeclRec<S>
where
    S::ItemDcl: VisitSpans<F>,
    GenericParams<S>: VisitSpans<F>,
    FieldSet<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.kw, Syntax::Keyword);
        self.name
            .visit_spans(Some(Syntax::Typename), brack_depth, visit);
        if let Some(generics) = &self.generics {
            generics.visit_spans(None, brack_depth, visit);
        }
        self.body.visit_spans(None, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for DeclRec<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = DeclRec<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            kw,
            name,
            generics,
            body,
        } = self;
        let name = visitor.visit_item_dcl(name);
        let generics = generics.walk(visitor);
        let body = body.walk(visitor);
        Ok(DeclRec {
            kw,
            name: name?,
            generics: generics?,
            body: body?,
        })
    }
}

#[derive(Debug)]
pub struct Field<S: HirPass> {
    // TODO: visibility?
    /// Identifier
    pub name: RelSpan,
    pub ty: TypeAnnotation<S>,
}

impl<S: HirPass> AstNode for Field<S>
where
    TypeAnnotation<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.name.start
    }

    fn span_end(&self) -> uspan {
        self.ty.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Field<S>
where
    TypeAnnotation<S>: VisitSpans<F>,
{
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.name, hint.unwrap_or(Syntax::Field));
        self.ty.visit_spans(None, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for Field<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = Field<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { name, ty } = self;
        let ty = ty.walk(visitor);
        Ok(Field { name, ty: ty? })
    }
}

#[derive(Debug)]
pub struct FieldSet<S: HirPass> {
    /// `{`
    pub open: RelSpan,
    /// Comma-separated, but commas are not stored
    pub fields: Vec<Field<S>>,
    /// `}`
    pub close: RelSpan,
}

impl<S: HirPass> AstNode for FieldSet<S> {
    fn span_start(&self) -> uspan {
        self.open.start
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for FieldSet<S>
where
    Field<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.open, Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for field in &self.fields {
            field.visit_spans(None, inner_depth, visit);
        }
        visit(self.close, Syntax::Bracket(brack_depth));
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for FieldSet<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = FieldSet<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            open,
            fields,
            close,
        } = self;
        let fields = fields.walk(visitor);
        Ok(FieldSet {
            open,
            fields: fields?,
            close,
        })
    }
}

#[derive(Debug)]
pub struct CatDisc<S: HirPass> {
    /// Identifier
    pub name: S::ItemDcl,
    pub val: Option<Assignment<S>>,
}

impl<S: HirPass> AstNode for CatDisc<S>
where
    S::ItemDcl: AstNode,
    Assignment<S>: AstNode,
{
    fn span_start(&self) -> uspan {
        self.name.span_start()
    }

    fn span_end(&self) -> uspan {
        if let Some(val) = &self.val {
            val.span_end()
        } else {
            self.name.span_end()
        }
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for CatDisc<S>
where
    S::ItemDcl: VisitSpans<F>,
    Assignment<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        self.name
            .visit_spans(Some(Syntax::Typename), brack_depth, visit);
        if let Some(val) = &self.val {
            val.visit_spans(None, brack_depth, visit);
        }
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for CatDisc<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = CatDisc<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { name, val } = self;
        let name = visitor.visit_item_dcl(name);
        let val = val.walk(visitor);
        Ok(CatDisc {
            name: name?,
            val: val?,
        })
    }
}

#[derive(Debug)]
pub struct CatDiscSet<S: HirPass> {
    /// `{`
    pub open: RelSpan,
    /// Comma-separated, but commas aren't kept
    pub items: Vec<CatDisc<S>>,
    /// `}`
    pub close: RelSpan,
}

impl<S: HirPass> AstNode for CatDiscSet<S> {
    fn span_start(&self) -> uspan {
        self.open.start
    }

    fn span_end(&self) -> uspan {
        self.close.end
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for CatDiscSet<S>
where
    CatDisc<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.open, Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for item in &self.items {
            item.visit_spans(None, inner_depth, visit);
        }
        visit(self.close, Syntax::Bracket(brack_depth));
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for CatDiscSet<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = CatDiscSet<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self { open, items, close } = self;
        let items = items.walk(visitor);
        Ok(CatDiscSet {
            open,
            items: items?,
            close,
        })
    }
}

#[derive(Debug)]
pub struct DeclCat<S: HirPass> {
    /// `cat`
    pub kw: RelSpan,
    /// Identifier
    pub name: S::ItemDcl,
    pub discriminants: CatDiscSet<S>,
}

impl<S: HirPass> AstNode for DeclCat<S> {
    fn span_start(&self) -> uspan {
        self.kw.start
    }

    fn span_end(&self) -> uspan {
        self.discriminants.span_end()
    }
}

impl<S: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for DeclCat<S>
where
    S::ItemDcl: VisitSpans<F>,
    CatDiscSet<S>: VisitSpans<F>,
{
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        visit(self.kw, Syntax::Keyword);
        self.name
            .visit_spans(Some(Syntax::Typename), brack_depth, visit);
        self.discriminants.visit_spans(None, brack_depth, visit);
    }
}

impl<V, S: HirPass> TreeWalk<V, S> for DeclCat<S>
where
    V: ?Sized + Visitor<S>,
{
    type Output = DeclCat<V::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            kw,
            name,
            discriminants,
        } = self;
        let name = visitor.visit_item_dcl(name);
        let discriminants = discriminants.walk(visitor);
        Ok(DeclCat {
            kw,
            name: name?,
            discriminants: discriminants?,
        })
    }
}

#[derive(Debug, AstNodeEnum, VisitSpansEnum, Walkable)]
pub enum DeclType<S: HirPass> {
    Rec(DeclRec<S>),
    Cat(DeclCat<S>),
    // TODO: subtypes
    // TODO: supertypes
    // TODO: category types
    // TBD: aliases?
}
