use crate::{
    analyzer::types::bounds::Combinator,
    error::ExpectedToken,
    highlight::syntax::{GetSyntax as _, Syntax},
    lex::token::{
        Operator, TokenEq, TokenKind,
        keyword::Keyword,
        punc::{OpSide, Punctuation},
    },
    src_code::span::{FileId, RelSpan, uspan},
    util::OrAllErrsExt as _,
};

// TODO: exact-lexeme RelSpans could be replaced with uspans

#[cfg(false)]
pub mod walk;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct FixedRelSpan<const S: &'static str>(pub uspan);

impl<const S: &'static str> std::fmt::Debug for FixedRelSpan<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("FixedRelSpan")
            .field(&self.0)
            .field(&S)
            .finish()
    }
}

impl<const S: &'static str> FixedRelSpan<S> {
    const LEN: uspan = {
        let len = S.len();
        assert!(uspan::try_from(len).is_ok(), "invalid FixedRelSpan");
        len as uspan
    };

    pub const fn new(span: RelSpan<uspan>) -> Option<Self> {
        if span.len() == Self::LEN {
            Some(Self(span.0.start))
        } else {
            None
        }
    }

    pub const fn new_unchecked(span: RelSpan<uspan>) -> Self {
        debug_assert!(span.len() == Self::LEN, "contract broken");
        Self(span.0.start)
    }

    pub const fn start(self) -> uspan {
        self.0
    }

    pub const fn end(self) -> uspan {
        let Self(start) = self;
        debug_assert!(
            start.checked_add(Self::LEN).is_some(),
            "invalid FixedRelSpan"
        );
        start + Self::LEN
    }

    pub const fn to_span(self) -> RelSpan<uspan> {
        RelSpan(std::range::Range {
            start: self.start(),
            end: self.end(),
        })
    }

    #[inline]
    pub const fn convert<const T: &'static str>(self) -> FixedRelSpan<T> {
        const {
            assert!(Self::LEN == FixedRelSpan::<T>::LEN, "len mismatch");
        }
        FixedRelSpan(self.0)
    }
}

impl<const S: &'static str> From<FixedRelSpan<S>> for RelSpan<uspan> {
    fn from(value: FixedRelSpan<S>) -> Self {
        value.to_span()
    }
}

impl<const S: &'static str> From<RelSpan<uspan>> for FixedRelSpan<S> {
    fn from(value: RelSpan<uspan>) -> Self {
        Self::new_unchecked(value)
    }
}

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

pub trait Visit<T> {
    type Output;

    fn visit(&mut self, x: T) -> Self::Output;
}

pub trait VisitSpans<F: FnMut(RelSpan, Syntax)> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F);
}

pub const trait OpPrecedence {
    fn precedence(&self) -> ExprPrecedence;
}

pub const trait Passthrough<T> {
    fn pass(self) -> T;
}

/// Marker trait for types that can implement [`Passthrough`] using [`std::mem::transmute`].
///
/// While this would reasonably be reflexive, making a blanket reflexivity-impl
/// would prevent us from making more useful impls that overlap the reflexive case.
///
/// # Circular Dependency
///
/// Example:
/// ```ignore
/// struct Foo<T>(Box<Bar<T>>);
///
/// impl<T, U> SameAs<Foo<U>> for Foo<T>
/// where
///     Bar<T>: SameAs<Bar<U>>
/// {
///     // ...
/// }
///
/// struct Bar<T>(Box<Foo<T>>);
///
/// impl<T, U> SameAs<Bar<U>> for Bar<T>
/// where
///     Foo<T>: SameAs<Foo<U>>
/// //  ^^^^^^^^^^^^^^^^^^^^^^ circular dependency
/// {
///     // ...
/// }
/// ```
///
/// In cases of circular-dependency, it should be the responsibility of the **most-used** type
/// to base its dependencies on those of its constituents, as this will minimize duplication of
/// proofs.
///
/// As a heuristic for this, all enums (unless they are clearly more specialized than their variants)
/// shall bear this responsbility by default, so their variants may simply depend on the enum.
///
/// # Safety
/// Implementors must ensure it is safe to [`std::mem::transmute`] `Self` -> `T`.
#[cfg_attr(not(debug_assertions), expect(dead_code, reason = "marker trait"))]
pub unsafe trait SameAs<U: ?Sized> {
    /// Should not be called outside of [`SameAs`] definitions.
    /// This method only exists to trigger a compile error if the requirements of [`SameAs`]
    /// are no longer upheld as a result of `Self`'s structure changing.
    ///
    /// Only [`std::convert::identity`], [`Self::_proof`], and provably bitwise-equivalent conversions should be used,
    /// to ensure that cases where [`Self::_proof`] is unimplemented on required members will create a compile error.
    fn _proof(self) -> U
    where
        Self: Sized,
        U: Sized;
}

mod same_as;

const impl<T: SameAs<U>, U> Passthrough<U> for T {
    fn pass(self) -> U {
        const {
            assert!(
                std::mem::size_of::<T>() == std::mem::size_of::<U>(),
                "must be same size to transmute"
            );
            assert!(
                std::mem::align_of::<T>() == std::mem::align_of::<U>(),
                "must be same alignment to transmute"
            );
        }
        // SAFETY: implementors of `SameAs` must uphold safety contract
        unsafe { std::mem::transmute_neo::<T, U>(self) }
    }
}

#[cfg(debug_assertions)]
mod test_same_as {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    #[expect(dead_code, reason = "only used in type expressions")]
    struct Foo;

    impl HirPass for Foo {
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

    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    #[expect(dead_code, reason = "only used in type expressions")]
    struct Bar;

    impl HirPass for Bar {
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

    /// If compilation succeeds, the test passes.
    #[expect(dead_code, reason = "only used to discover compile errors")]
    fn test_decl_passthrough() {
        _ = <Vec<Decl<Foo>> as Passthrough<Vec<Decl<Bar>>>>::pass(Vec::new());
    }
}

impl AstNode for RelSpan {
    fn span(&self) -> RelSpan {
        *self
    }
}

impl<const CH: &'static str> AstNode for FixedRelSpan<CH> {
    fn span_start(&self) -> uspan {
        self.0
    }

    fn span_end(&self) -> uspan {
        debug_assert!(
            self.0.checked_add(Self::LEN).is_some(),
            "invalid FixedRelSpan"
        );
        self.0 + Self::LEN
    }

    fn span(&self) -> RelSpan {
        (*self).into()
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

impl<T: HirPass> Binary<T> {
    pub fn try_map<V, U: HirPass, E>(self, visitor: &mut V) -> Result<Binary<U>, E>
    where
        V: ?Sized + Visit<Expr<T>, Output = Result<Expr<U>, E>>,
    {
        let Self {
            lhs,
            op,
            op_span,
            rhs,
        } = self;
        let lhs = visitor.visit(lhs);
        let rhs = visitor.visit(rhs);
        Ok(Binary {
            lhs: lhs?,
            op,
            op_span,
            rhs: rhs?,
        })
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

const impl<T: HirPass> OpPrecedence for Binary<T> {
    fn precedence(&self) -> ExprPrecedence {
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

impl<T: HirPass> Unary<T> {
    pub fn try_map<V, U: HirPass, E>(self, visitor: &mut V) -> Result<Unary<U>, E>
    where
        V: ?Sized + Visit<Expr<T>, Output = Result<Expr<U>, E>>,
    {
        let Self {
            op,
            op_span,
            operand,
            side,
        } = self;
        let operand = visitor.visit(operand);
        Ok(Unary {
            op,
            op_span,
            operand: operand?,
            side,
        })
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

const impl<T: HirPass> OpPrecedence for Unary<T> {
    fn precedence(&self) -> ExprPrecedence {
        if matches!(self.op, Operator::Neg) {
            ExprPrecedence::UnaryPre
        } else {
            self.op.precedence()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConversionOp {
    Convert,
    Transmute,
}

impl ConversionOp {
    pub const fn new(value: Operator) -> Option<Self> {
        match value {
            Operator::Convert => Some(Self::Convert),
            Operator::Transmute => Some(Self::Transmute),
            _ => None,
        }
    }

    pub const fn to_operator(self) -> Operator {
        match self {
            Self::Convert => Operator::Convert,
            Self::Transmute => Operator::Transmute,
        }
    }
}

impl TryFrom<Operator> for ConversionOp {
    type Error = ();

    fn try_from(value: Operator) -> Result<Self, Self::Error> {
        match value {
            Operator::Convert => Ok(Self::Convert),
            Operator::Transmute => Ok(Self::Transmute),
            _ => Err(()),
        }
    }
}

impl TryFrom<TokenKind> for ConversionOp {
    type Error = ();

    fn try_from(value: TokenKind) -> Result<Self, Self::Error> {
        value
            .to_token_eq()
            .and_then(TokenEq::to_operator)
            .ok_or(())?
            .try_into()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Conversion<T: HirPass> {
    pub value: Expr<T>,
    pub op: ConversionOp,
    pub op_span: RelSpan,
    pub target: TypeExpr<T>,
}

impl<T: HirPass> Conversion<T> {
    pub fn try_map<V, U: HirPass, E>(self, visitor: &mut V) -> Result<Conversion<U>, E>
    where
        V: ?Sized
            + Visit<Expr<T>, Output = Result<Expr<U>, E>>
            + Visit<TypeExpr<T>, Output = Result<TypeExpr<U>, E>>,
    {
        let Self {
            value,
            op,
            op_span,
            target,
        } = self;
        let value = visitor.visit(value);
        let target = visitor.visit(target);
        Ok(Conversion {
            value: value?,
            op,
            op_span,
            target: target?,
        })
    }
}

impl<T: HirPass> AstNode for Conversion<T> {
    fn span_start(&self) -> uspan {
        self.value.span_start()
    }

    fn span_end(&self) -> uspan {
        self.target.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Conversion<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            value: ref lhs,
            op,
            op_span,
            target: ref rhs,
        } = self;
        lhs.visit_spans(None, brack_depth, visit);
        visit(op_span, op.to_operator().syntax());
        rhs.visit_spans(None, brack_depth, visit);
    }
}

const impl<T: HirPass> OpPrecedence for Conversion<T> {
    fn precedence(&self) -> ExprPrecedence {
        ExprPrecedence::Conversion
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Subscript<T: HirPass> {
    pub arr: Expr<T>,
    /// `[`
    pub open: FixedRelSpan<"[">,
    pub index: Expr<T>,
    /// `]`
    pub close: FixedRelSpan<"]">,
}

impl<T: HirPass> Subscript<T> {
    pub fn try_map<V, U: HirPass, E>(self, visitor: &mut V) -> Result<Subscript<U>, E>
    where
        V: ?Sized + Visit<Expr<T>, Output = Result<Expr<U>, E>>,
    {
        let Self {
            arr,
            open,
            index,
            close,
        } = self;
        let arr = visitor.visit(arr);
        let index = visitor.visit(index);
        Ok(Subscript {
            arr: arr?,
            open,
            index: index?,
            close,
        })
    }
}

impl<T: HirPass> AstNode for Subscript<T> {
    fn span_start(&self) -> uspan {
        self.arr.span_start()
    }

    fn span_end(&self) -> uspan {
        self.close.span_end()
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
        visit(open.into(), Syntax::Bracket(brack_depth));
        index.visit_spans(None, brack_depth.wrapping_add(1), visit);
        visit(close.into(), Syntax::Bracket(brack_depth));
    }
}

const impl<T: HirPass> OpPrecedence for Subscript<T> {
    fn precedence(&self) -> ExprPrecedence {
        ExprPrecedence::UnaryPost
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FnCall<T: HirPass> {
    pub fun: Expr<T>,
    /// `(`
    pub open: FixedRelSpan<"(">,
    /// Comma-separated, but the commas arent kept
    pub args: Vec<Expr<T>>,
    /// `)`
    pub close: FixedRelSpan<")">,
}

impl<T: HirPass> FnCall<T> {
    pub fn try_map<V, U: HirPass, E, B>(self, visitor: &mut V) -> Result<FnCall<U>, B>
    where
        V: ?Sized + Visit<Expr<T>, Output = Result<Expr<U>, E>>,
        B: FromIterator<E> + From<E>,
    {
        let Self {
            fun,
            open,
            args,
            close,
        } = self;
        let fun = visitor.visit(fun);
        let args = args
            .into_iter()
            .map(|x| visitor.visit(x))
            .collect_or_acc_errs::<_, B>();
        Ok(FnCall {
            fun: fun?,
            open,
            args: args?,
            close,
        })
    }
}

impl<T: HirPass> AstNode for FnCall<T> {
    fn span_start(&self) -> uspan {
        self.fun.span_start()
    }

    fn span_end(&self) -> uspan {
        self.close.span_end()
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
        visit(open.into(), Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for arg in args {
            arg.visit_spans(None, inner_depth, visit);
        }
        visit(close.into(), Syntax::Bracket(brack_depth));
    }
}

const impl<T: HirPass> OpPrecedence for FnCall<T> {
    fn precedence(&self) -> ExprPrecedence {
        ExprPrecedence::UnaryPost
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Grouping<T: HirPass> {
    /// `(`
    pub open: FixedRelSpan<"(">,
    pub expr: Expr<T>,
    /// `)`
    pub close: FixedRelSpan<")">,
}

impl<T: HirPass> Grouping<T> {
    pub fn try_map<V, U: HirPass, E>(self, visitor: &mut V) -> Result<Grouping<U>, E>
    where
        V: ?Sized + Visit<Expr<T>, Output = Result<Expr<U>, E>>,
    {
        let Self { open, expr, close } = self;
        let expr = visitor.visit(expr);
        Ok(Grouping {
            open,
            expr: expr?,
            close,
        })
    }
}

impl<T: HirPass> AstNode for Grouping<T> {
    fn span_start(&self) -> uspan {
        self.open.span_start()
    }

    fn span_end(&self) -> uspan {
        self.close.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Grouping<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            open,
            ref expr,
            close,
        } = self;
        visit(open.into(), Syntax::Bracket(brack_depth));
        expr.visit_spans(hint, brack_depth.wrapping_add(1), visit);
        visit(close.into(), Syntax::Bracket(brack_depth));
    }
}

impl<T: HirPass> Expectable for Grouping<T> {
    const EXPECTED: ExpectedToken = ExpectedToken::ParenExpr;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sequence<T: HirPass> {
    /// `[`
    pub open: FixedRelSpan<"[">,
    /// Comma-separated list (commas are not stored)
    pub items: Vec<Expr<T>>,
    /// `]`
    pub close: FixedRelSpan<"]">,
}

impl<T: HirPass> Sequence<T> {
    pub fn try_map<V, U: HirPass, E, B>(self, visitor: &mut V) -> Result<Sequence<U>, B>
    where
        V: ?Sized + Visit<Expr<T>, Output = Result<Expr<U>, E>>,
        B: FromIterator<E>,
    {
        let Self { open, items, close } = self;
        let items = items
            .into_iter()
            .map(|x| visitor.visit(x))
            .collect_or_acc_errs();
        Ok(Sequence {
            open,
            items: items?,
            close,
        })
    }
}

impl<T: HirPass> AstNode for Sequence<T> {
    fn span_start(&self) -> uspan {
        self.open.span_start()
    }

    fn span_end(&self) -> uspan {
        self.close.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Sequence<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            open,
            ref items,
            close,
        } = self;
        visit(open.into(), Syntax::Bracket(brack_depth));
        for item in items {
            item.visit_spans(None, brack_depth.wrapping_add(1), visit);
        }
        visit(close.into(), Syntax::Bracket(brack_depth));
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

impl<T: HirPass> GenericParam<T> {
    pub fn try_map<V, U: HirPass, E>(self, visitor: &mut V) -> Result<GenericParam<U>, E>
    where
        V: ?Sized + Visit<TypeParam<T>, Output = Result<TypeParam<U>, E>>,
    {
        match self {
            Self::Type(x) => visitor.visit(x).map(GenericParam::Type),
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
    pub open: FixedRelSpan<{ Punctuation::Lt.as_str() }>,
    pub list: Vec<GenericParam<T>>,
    /// `>`
    pub close: FixedRelSpan<{ Punctuation::Gt.as_str() }>,
}

impl<T: HirPass> GenericParams<T> {
    pub fn try_map<V, U: HirPass, E, B>(self, visitor: &mut V) -> Result<GenericParams<U>, B>
    where
        V: ?Sized + Visit<GenericParam<T>, Output = Result<GenericParam<U>, E>>,
        B: FromIterator<E>,
    {
        let Self { open, list, close } = self;
        let list = list
            .into_iter()
            .map(|x| visitor.visit(x))
            .collect_or_acc_errs::<_, B>();
        Ok(GenericParams {
            open,
            list: list?,
            close,
        })
    }
}

impl<T: HirPass> AstNode for GenericParams<T> {
    fn span_start(&self) -> uspan {
        self.open.span_start()
    }

    fn span_end(&self) -> uspan {
        self.close.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for GenericParams<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            open,
            ref list,
            close,
        } = self;
        visit(open.into(), Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for item in list {
            item.visit_spans(None, inner_depth, visit);
        }
        visit(close.into(), Syntax::Bracket(brack_depth));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GenericArgs<T: HirPass> {
    /// `<`
    pub open: FixedRelSpan<{ Punctuation::Lt.as_str() }>,
    pub list: Vec<TypeExpr<T>>,
    /// `>`
    pub close: FixedRelSpan<{ Punctuation::Gt.as_str() }>,
}

impl<T: HirPass> GenericArgs<T> {
    pub fn try_map<V, U: HirPass, E, B>(self, visitor: &mut V) -> Result<GenericArgs<U>, B>
    where
        V: ?Sized + Visit<TypeExpr<T>, Output = Result<TypeExpr<U>, E>>,
        B: FromIterator<E>,
    {
        let Self { open, list, close } = self;
        let list = list
            .into_iter()
            .map(|x| visitor.visit(x))
            .collect_or_acc_errs::<_, B>();
        Ok(GenericArgs {
            open,
            list: list?,
            close,
        })
    }
}

impl<T: HirPass> AstNode for GenericArgs<T> {
    fn span_start(&self) -> uspan {
        self.open.span_start()
    }

    fn span_end(&self) -> uspan {
        self.close.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for GenericArgs<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            open,
            ref list,
            close,
        } = self;
        visit(open.into(), Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for item in list {
            item.visit_spans(None, inner_depth, visit);
        }
        visit(close.into(), Syntax::Bracket(brack_depth));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypeBoundClause<T: HirPass> {
    pub ty: TypeExpr<T>,
    /// `:`
    pub colon: FixedRelSpan<":">,
    pub bound: TypeBound<T>,
}

impl<T: HirPass> TypeBoundClause<T> {
    pub fn try_map<V, U: HirPass, E>(self, visitor: &mut V) -> Result<TypeBoundClause<U>, E>
    where
        V: ?Sized
            + Visit<TypeExpr<T>, Output = Result<TypeExpr<U>, E>>
            + Visit<TypeBound<T>, Output = Result<TypeBound<U>, E>>,
    {
        let Self { ty, colon, bound } = self;
        let ty = visitor.visit(ty);
        let bound = visitor.visit(bound);
        Ok(TypeBoundClause {
            ty: ty?,
            colon,
            bound: bound?,
        })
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
        visit(colon.into(), Syntax::Normal);
        bound.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct IffClause<T: HirPass> {
    /// `<=>`
    pub iff: FixedRelSpan<{ Punctuation::Iff.as_str() }>,
    /// Comma separated (comma is not stored)
    pub bounds: Vec<TypeBoundClause<T>>,
}

impl<T: HirPass> IffClause<T> {
    pub fn try_map<V, U: HirPass, E, B>(self, visitor: &mut V) -> Result<IffClause<U>, B>
    where
        V: ?Sized + Visit<TypeBoundClause<T>, Output = Result<TypeBoundClause<U>, E>>,
        B: FromIterator<E>,
    {
        let Self { iff, bounds } = self;
        let bounds = bounds
            .into_iter()
            .map(|x| visitor.visit(x))
            .collect_or_acc_errs::<_, B>();
        Ok(IffClause {
            iff,
            bounds: bounds?,
        })
    }
}

impl<T: HirPass> AstNode for IffClause<T> {
    fn span_start(&self) -> uspan {
        self.iff.span_start()
    }

    fn span_end(&self) -> uspan {
        self.bounds
            .last()
            .map_or_else(|| self.iff.span_end(), TypeBoundClause::span_end)
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for IffClause<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { iff, ref bounds } = self;
        visit(iff.into(), Syntax::Keyword);
        for bound in bounds {
            bound.visit_spans(None, brack_depth, visit);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrimitiveType {
    pub ty: TypenameKeyword,
    // HACK: assumes all primitive types have 4 characters
    pub span: FixedRelSpan<"none">,
}

impl AstNode for PrimitiveType {
    fn span(&self) -> RelSpan {
        self.span.into()
    }
}

impl<F: FnMut(RelSpan, Syntax)> VisitSpans<F> for PrimitiveType {
    fn visit_spans(&self, _hint: Option<Syntax>, _brack_depth: u8, visit: &mut F) {
        let &Self { ty: _, span } = self;
        visit(span.into(), Syntax::Primitive);
    }
}

/// Alias for [`Variable`]
pub type Typename<T> = Variable<T>;

#[derive(Debug, Clone, PartialEq)]
pub struct TypeInstance<T: HirPass> {
    pub name: Typename<T::TyRef>,
    pub args: Option<GenericArgs<T>>,
}

impl<T: HirPass> TypeInstance<T> {
    pub fn try_map<V, U: HirPass, E>(self, visitor: &mut V) -> Result<TypeInstance<U>, E>
    where
        V: ?Sized
            + Visit<Typename<T::TyRef>, Output = Result<Typename<U::TyRef>, E>>
            + Visit<GenericArgs<T>, Output = Result<GenericArgs<U>, E>>,
    {
        let Self { name, args } = self;
        let name = visitor.visit(name);
        let args = args.map(|x| visitor.visit(x)).transpose();
        Ok(TypeInstance {
            name: name?,
            args: args?,
        })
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
    pub pipe: FixedRelSpan<"|">,
    // `none`, `fail`, or `nevr`
    pub ty: OrTypeKeyword,
    // HACK: assumes all or-type names have 4 characters
    pub ty_span: FixedRelSpan<"none">,
}

impl<T: HirPass> FallType<T> {
    pub fn try_map<V, U: HirPass, E>(self, visitor: &mut V) -> Result<FallType<U>, E>
    where
        V: ?Sized + Visit<TypeExpr<T>, Output = Result<TypeExpr<U>, E>>,
    {
        let Self {
            then_ty,
            pipe,
            ty,
            ty_span,
        } = self;
        let then_ty = Box::try_map(then_ty, |x| visitor.visit(x));
        Ok(FallType {
            then_ty: then_ty?,
            pipe,
            ty,
            ty_span,
        })
    }
}

impl<T: HirPass> AstNode for FallType<T> {
    fn span_start(&self) -> uspan {
        self.then_ty.span_start()
    }

    fn span_end(&self) -> uspan {
        self.ty_span.span_end()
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
        visit(pipe.into(), Syntax::Keyword); // TBD: what syntax should this be?
        visit(ty_span.into(), Syntax::Primitive);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RefType<T: HirPass> {
    /// `@`
    pub sym: FixedRelSpan<{ Punctuation::Ref.as_str() }>,
    // TBD: reference mutability?
    pub ty: Box<TypeExpr<T>>,
}

impl<T: HirPass> RefType<T> {
    pub fn try_map<V, U: HirPass, E>(self, visitor: &mut V) -> Result<RefType<U>, E>
    where
        V: ?Sized + Visit<TypeExpr<T>, Output = Result<TypeExpr<U>, E>>,
    {
        let Self { sym, ty } = self;
        let ty = Box::try_map(ty, |x| visitor.visit(x));
        Ok(RefType { sym, ty: ty? })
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
        visit(sym.into(), Syntax::Keyword); // TBD: what syntax should this be?
        ty.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArrCount<T: HirPass> {
    /// `;`
    pub semi: FixedRelSpan<";">,
    pub count: Expr<T>,
}

// impl<T: HirPass> ArrCount<T> {
//     pub fn try_map<V, U: HirPass, E>(self, visitor: &mut V) -> Result<ArrCount<U>, E>
//     where
//         V: ?Sized + Visit<TypeExpr<T>, Output = Result<TypeExpr<U>, E>>,
//     {
//         let Self { sym, ty } = self;
//         let ty = Box::try_map(ty, |x| visitor.visit(x));
//         Ok(ArrCount { sym, ty: ty? })
//     }
// }

impl<T: HirPass> AstNode for ArrCount<T> {
    fn span_start(&self) -> uspan {
        self.semi.span_start()
    }

    fn span_end(&self) -> uspan {
        self.count.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ArrCount<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { semi, ref count } = self;
        visit(semi.into(), Syntax::Normal);
        count.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViewType<T: HirPass> {
    /// `[`
    pub open: FixedRelSpan<"[">,
    pub item: Box<TypeExpr<T>>,
    pub count: Option<ArrCount<T>>,
    /// `]`
    pub close: FixedRelSpan<"]">,
}

impl<T: HirPass> AstNode for ViewType<T> {
    fn span_start(&self) -> uspan {
        self.open.span_start()
    }

    fn span_end(&self) -> uspan {
        self.close.span_end()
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
        visit(open.into(), Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        item.visit_spans(None, inner_depth, visit);
        if let Some(count) = count {
            count.visit_spans(None, inner_depth, visit);
        }
        visit(close.into(), Syntax::Bracket(brack_depth));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroupedType<T: HirPass> {
    /// `<`
    pub open: FixedRelSpan<{ Punctuation::Lt.as_str() }>,
    pub inner: TypeExpr<T>,
    /// `>`
    pub close: FixedRelSpan<{ Punctuation::Gt.as_str() }>,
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
        visit(open.into(), Syntax::Bracket(brack_depth));
        inner.visit_spans(
            Some(hint.unwrap_or(Syntax::Typename)),
            brack_depth.wrapping_add(1),
            visit,
        );
        visit(close.into(), Syntax::Bracket(brack_depth));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AssocTypeSource<T: HirPass> {
    Simple(Typename<T::TyRef>),
    Grouped(GroupedType<T>),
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
    pub sep: FixedRelSpan<"::">,
    pub assoc: TypeInstance<T>,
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
        visit(sep.into(), Syntax::Normal);
        assoc.visit_spans(hint, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FunRet<T: HirPass> {
    /// `->`
    pub arrow: FixedRelSpan<"->">,
    pub ty: TypeExpr<T>,
}

impl<T: HirPass> AstNode for FunRet<T> {
    fn span_start(&self) -> uspan {
        self.arrow.span_start()
    }

    fn span_end(&self) -> uspan {
        self.ty.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for FunRet<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { arrow, ref ty } = self;
        visit(arrow.into(), Syntax::Normal);
        ty.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FunType<T: HirPass> {
    /// `fun`
    pub kw: FixedRelSpan<{ Keyword::Fun.as_str() }>,
    /// `(`
    pub open: FixedRelSpan<"(">,
    pub params: Vec<TypeExpr<T>>,
    /// `)`
    pub close: FixedRelSpan<")">,
    pub ret: Option<Box<FunRet<T>>>,
}

impl<T: HirPass> AstNode for FunType<T> {
    fn span_start(&self) -> uspan {
        self.kw.span_start()
    }

    fn span_end(&self) -> uspan {
        if let Some(ret) = &self.ret {
            ret.span_end()
        } else {
            self.close.span_end()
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
        visit(kw.into(), Syntax::Keyword);
        visit(open.into(), Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for param in params {
            param.visit_spans(None, inner_depth, visit);
        }
        visit(close.into(), Syntax::Bracket(brack_depth));
        if let Some(ret) = ret.as_deref() {
            ret.visit_spans(None, brack_depth, visit);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpaqueType<T: HirPass> {
    /// `:`
    pub colon: FixedRelSpan<":">,
    pub bound: TypeBound<T>,
}

impl<T: HirPass> AstNode for OpaqueType<T> {
    fn span_start(&self) -> uspan {
        self.colon.span_start()
    }

    fn span_end(&self) -> uspan {
        self.bound.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for OpaqueType<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { colon, ref bound } = self;
        visit(colon.into(), Syntax::Keyword);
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
    pub sym: FixedRelSpan<"!">,
    pub rhs: TypeBound<T>,
}

impl<T: HirPass> AstNode for NegativeBound<T> {
    fn span_start(&self) -> uspan {
        self.sym.span_start()
    }

    fn span_end(&self) -> uspan {
        self.rhs.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for NegativeBound<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { sym, ref rhs } = self;
        visit(sym.into(), Syntax::Normal);
        rhs.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExactTypeBound<T: HirPass> {
    /// `only`
    pub kw: FixedRelSpan<{ Keyword::Only.as_str() }>,
    pub ty: TypeExpr<T>,
}

impl<T: HirPass> AstNode for ExactTypeBound<T> {
    fn span_start(&self) -> uspan {
        self.kw.span_start()
    }

    fn span_end(&self) -> uspan {
        self.ty.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ExactTypeBound<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { kw, ref ty } = self;
        visit(kw.into(), Syntax::Keyword);
        ty.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColonBound<T: HirPass> {
    /// `:`
    pub colon: FixedRelSpan<":">,
    pub bound: TypeBound<T>,
}

impl<T: HirPass> AstNode for ColonBound<T> {
    fn span_start(&self) -> uspan {
        self.colon.span_start()
    }

    fn span_end(&self) -> uspan {
        self.bound.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ColonBound<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { colon, ref bound } = self;
        visit(colon.into(), Syntax::Normal);
        bound.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MemberBound<T: HirPass> {
    /// `has`
    pub kw: FixedRelSpan<{ Keyword::Has.as_str() }>,
    /// Identifier
    pub member: RelSpan,
    pub req: Option<ColonBound<T>>,
}

impl<T: HirPass> AstNode for MemberBound<T> {
    fn span_start(&self) -> uspan {
        self.kw.span_start()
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
        visit(kw.into(), Syntax::Keyword);
        visit(member, Syntax::Param);
        if let Some(req) = &req {
            req.visit_spans(None, brack_depth, visit);
        }
    }
}

/// UNDER CONSTRUCTION
#[derive(Debug, Clone, PartialEq)]
pub struct OverloadBound<T: HirPass> {
    _marker: std::marker::PhantomData<T>,
    // TODO
}

impl<T: HirPass> AstNode for OverloadBound<T> {
    fn span_start(&self) -> uspan {
        todo!()
    }

    fn span_end(&self) -> uspan {
        todo!()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for OverloadBound<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, _brack_depth: u8, _visit: &mut F) {
        let &Self { _marker: _ } = self;
        todo!()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExprBound<T: HirPass> {
    /// `for`
    pub kw: FixedRelSpan<{ Keyword::For.as_str() }>,
    /// Identifier
    pub name: RelSpan,
    pub id: T::VarDcl,
    /// `:`
    pub colon: FixedRelSpan<":">,
    pub expr: Expr<T>,
}

impl<T: HirPass> AstNode for ExprBound<T> {
    fn span_start(&self) -> uspan {
        self.kw.span_start()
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
        visit(kw.into(), Syntax::Keyword);
        visit(name, Syntax::Param);
        visit(colon.into(), Syntax::Keyword);
        expr.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroupedBound<T: HirPass> {
    /// `(`
    pub open: FixedRelSpan<"(">,
    pub inner: TypeBound<T>,
    /// `)`
    pub close: FixedRelSpan<")">,
}

impl<T: HirPass> AstNode for GroupedBound<T> {
    fn span_start(&self) -> uspan {
        self.open.span_start()
    }

    fn span_end(&self) -> uspan {
        self.close.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for GroupedBound<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            open,
            ref inner,
            close,
        } = self;
        visit(open.into(), Syntax::Bracket(brack_depth));
        inner.visit_spans(None, brack_depth.wrapping_add(1), visit);
        visit(close.into(), Syntax::Bracket(brack_depth));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeBound<T: HirPass> {
    Combo(Box<ComboBound<T>>),
    Not(Box<NegativeBound<T>>),
    Exact(Box<ExactTypeBound<T>>),
    Has(Box<MemberBound<T>>),
    Shape(Box<FunType<T>>),
    Supports(Box<OverloadBound<T>>),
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
    Number(Option<FixedRelSpan<"-">>),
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
            visit(neg.into(), Syntax::NumberLiteral);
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
    pub sep: FixedRelSpan<"::">,
}

impl AstNode for ModPathPart {
    fn span_start(&self) -> uspan {
        self.ident.start
    }

    fn span_end(&self) -> uspan {
        self.sep.span_end()
    }
}

impl<F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ModPathPart {
    fn visit_spans(&self, hint: Option<Syntax>, _brack_depth: u8, visit: &mut F) {
        let &Self { ident, sep } = self;
        visit(ident, hint.unwrap_or(Syntax::Modname));
        visit(sep.into(), Syntax::Normal);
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
    Conversion(Box<Conversion<T>>),
    Index(Box<Subscript<T>>),
    Call(Box<FnCall<T>>),
    Literal(Literal<T>),
    Sequence(Box<Sequence<T>>),
    Directive(Directive),
    Member(Member<T::MbrRef>),
    Variable(Variable<T::VarRef>),
    Grouping(Box<Grouping<T>>),
    // TODO: `rec` literal
}

impl<T: HirPass> AstNode for Expr<T> {
    fn span_start(&self) -> uspan {
        match self {
            Self::Block(x) => x.span_start(),
            Self::Binary(x) => x.span_start(),
            Self::Unary(x) => x.span_start(),
            Self::Conversion(x) => x.span_start(),
            Self::Index(x) => x.span_start(),
            Self::Call(x) => x.span_start(),
            Self::Literal(x) => x.span_start(),
            Self::Sequence(x) => x.span_start(),
            Self::Directive(x) => x.span_start(),
            Self::Member(x) => x.span_start(),
            Self::Variable(x) => x.span_start(),
            Self::Grouping(x) => x.span_start(),
        }
    }
    fn span_end(&self) -> uspan {
        match self {
            Self::Block(x) => x.span_end(),
            Self::Binary(x) => x.span_end(),
            Self::Unary(x) => x.span_end(),
            Self::Conversion(x) => x.span_end(),
            Self::Index(x) => x.span_end(),
            Self::Call(x) => x.span_end(),
            Self::Literal(x) => x.span_end(),
            Self::Sequence(x) => x.span_end(),
            Self::Directive(x) => x.span_end(),
            Self::Member(x) => x.span_end(),
            Self::Variable(x) => x.span_end(),
            Self::Grouping(x) => x.span_end(),
        }
    }
    fn span(&self) -> RelSpan {
        match self {
            Self::Block(x) => x.span(),
            Self::Binary(x) => x.span(),
            Self::Unary(x) => x.span(),
            Self::Conversion(x) => x.span(),
            Self::Index(x) => x.span(),
            Self::Call(x) => x.span(),
            Self::Literal(x) => x.span(),
            Self::Sequence(x) => x.span(),
            Self::Directive(x) => x.span(),
            Self::Member(x) => x.span(),
            Self::Variable(x) => x.span(),
            Self::Grouping(x) => x.span(),
        }
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Expr<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        match self {
            Self::Block(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Binary(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Unary(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Conversion(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Index(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Call(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Literal(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Sequence(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Directive(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Member(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Variable(x) => x.visit_spans(hint, brack_depth, visit),
            Self::Grouping(x) => x.visit_spans(hint, brack_depth, visit),
        }
    }
}

impl<T: HirPass> Expectable for Expr<T> {
    const EXPECTED: ExpectedToken = ExpectedToken::Expr;
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrStmt<T: HirPass> {
    /// `or`
    pub kw: FixedRelSpan<{ Keyword::Or.as_str() }>,
    pub body: BlockExpr<T>,
}

impl<T: HirPass> AstNode for OrStmt<T> {
    fn span_start(&self) -> uspan {
        self.kw.span_start()
    }

    fn span_end(&self) -> uspan {
        self.body.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for OrStmt<T> {
    fn visit_spans(&self, hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { kw, ref body } = self;
        visit(kw.into(), Syntax::FlowKeyword);
        body.visit_spans(hint, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Case<T: HirPass> {
    More { pred: Expr<T>, then: BlockStmt<T> },
    Last(BlockExpr<T>),
}

#[derive(Default)]
pub enum IfStmtIntoIter<T: HirPass> {
    #[default]
    None,
    More(IfStmt<T>),
    /// Excluding `If` variant
    Last(BlockExpr<T>),
}

impl<T: HirPass> IfStmtIntoIter<T> {
    const fn new(stmt: IfStmt<T>) -> Self {
        Self::More(stmt)
    }
}

impl<T: HirPass> Iterator for IfStmtIntoIter<T> {
    type Item = Case<T>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        match std::mem::take(self) {
            Self::More(IfStmt {
                kw: _,
                pred,
                then,
                or,
            }) => {
                if let Some(OrStmt { kw: _, body }) = or {
                    *self = match body {
                        BlockExpr::If(x) => Self::More(*x),
                        x => Self::Last(x),
                    };
                } else {
                    // already handled by `take`
                }
                Some(Case::More { pred, then })
            }

            Self::Last(then) => Some(Case::Last(then)),

            Self::None => None,
        }
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        match self {
            Self::None => (0, Some(0)),
            Self::Last(_) => (1, Some(1)),
            Self::More(_) => (1, None),
        }
    }
}

impl<T: HirPass> IntoIterator for IfStmt<T> {
    type Item = Case<T>;
    type IntoIter = IfStmtIntoIter<T>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        IfStmtIntoIter::new(self)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct IfStmt<T: HirPass> {
    /// `if`
    pub kw: FixedRelSpan<{ Keyword::If.as_str() }>,
    pub pred: Expr<T>,
    pub then: BlockStmt<T>,
    pub or: Option<Box<OrStmt<T>>>,
}

impl<T: HirPass> AstNode for IfStmt<T> {
    fn span_start(&self) -> uspan {
        self.kw.span_start()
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
        visit(kw.into(), Syntax::FlowKeyword);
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
    pub arrow: FixedRelSpan<{ Punctuation::FatArrow.as_str() }>,
}

impl<T: HirPass> AstNode for PickDefaultBinding<T> {
    fn span_start(&self) -> uspan {
        self.name.span_start()
    }

    fn span_end(&self) -> uspan {
        self.arrow.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for PickDefaultBinding<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { ref name, arrow } = self;
        name.visit_spans(Some(Syntax::Variable), brack_depth, visit);
        visit(arrow.into(), Syntax::FlowKeyword);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PickPatternDefault<T: HirPass> {
    /// `or`
    pub kw: FixedRelSpan<{ Keyword::Or.as_str() }>,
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
        visit(kw.into(), Syntax::FlowKeyword);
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
    pub arrow: FixedRelSpan<{ Punctuation::FatArrow.as_str() }>,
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
        visit(arrow.into(), Syntax::FlowKeyword);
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
    pub kw: FixedRelSpan<{ Keyword::Pick.as_str() }>,
    pub expr: Expr<T>,
    /// `{`
    pub open: FixedRelSpan<"{">,
    pub arms: Vec<PickArm<T>>,
    /// `}`
    pub close: FixedRelSpan<"}">,
}

impl<T: HirPass> AstNode for PickStmt<T> {
    fn span_start(&self) -> uspan {
        self.kw.span_start()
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
        visit(kw.into(), Syntax::FlowKeyword);
        expr.visit_spans(None, brack_depth, visit);
        visit(open.into(), Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for arm in arms {
            arm.visit_spans(hint, inner_depth, visit);
        }
        visit(close.into(), Syntax::Bracket(brack_depth));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DferParam<T: HirPass> {
    /// `(`
    pub open: FixedRelSpan<"(">,
    pub param: BindingPattern<T>,
    /// `)`
    pub close: FixedRelSpan<")">,
}

impl<T: HirPass> AstNode for DferParam<T> {
    fn span_start(&self) -> uspan {
        self.open.span_start()
    }

    fn span_end(&self) -> uspan {
        self.close.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for DferParam<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            open,
            ref param,
            close,
        } = self;
        visit(open.into(), Syntax::Bracket(brack_depth));
        param.visit_spans(None, brack_depth.wrapping_add(1), visit);
        visit(close.into(), Syntax::Bracket(brack_depth));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeclDfer<T: HirPass> {
    /// `dfer`
    pub kw: FixedRelSpan<{ Keyword::Dfer.as_str() }>,
    pub param: Option<DferParam<T>>,
    pub on_pop: BlockStmt<T>,
}

impl<T: HirPass> AstNode for DeclDfer<T> {
    fn span_start(&self) -> uspan {
        self.kw.span_start()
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
        visit(kw.into(), Syntax::FlowKeyword);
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
        in_kw: FixedRelSpan<{ Keyword::In.as_str() }>,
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
                visit((*in_kw).into(), Syntax::FlowKeyword);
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
    pub kw: FixedRelSpan<{ Keyword::Fail.as_str() }>,
    pub value: Option<Expr<T>>,
    /// `;`
    pub semi: FixedRelSpan<";">,
}

impl<T: HirPass> AstNode for FailStmt<T> {
    fn span_start(&self) -> uspan {
        self.kw.span_start()
    }

    fn span_end(&self) -> uspan {
        self.semi.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for FailStmt<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            kw,
            ref value,
            semi,
        } = self;
        visit(kw.into(), Syntax::FlowKeyword);
        if let Some(value) = value {
            value.visit_spans(None, brack_depth, visit);
        }
        visit(semi.into(), Syntax::Normal);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GiveStmt<T: HirPass> {
    /// `give`
    pub kw: FixedRelSpan<{ Keyword::Give.as_str() }>,
    pub value: Option<Expr<T>>,
    /// `;`
    pub semi: FixedRelSpan<";">,
}

impl<T: HirPass> AstNode for GiveStmt<T> {
    fn span_start(&self) -> uspan {
        self.kw.span_start()
    }

    fn span_end(&self) -> uspan {
        self.semi.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for GiveStmt<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            kw,
            ref value,
            semi,
        } = self;
        visit(kw.into(), Syntax::FlowKeyword);
        if let Some(value) = value {
            value.visit_spans(None, brack_depth, visit);
        }
        visit(semi.into(), Syntax::Normal);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EmitStmt<T: HirPass> {
    /// `emit`
    pub kw: FixedRelSpan<{ Keyword::Emit.as_str() }>,
    pub value: Option<Expr<T>>,
    /// `;`
    pub semi: FixedRelSpan<";">,
}

impl<T: HirPass> AstNode for EmitStmt<T> {
    fn span_start(&self) -> uspan {
        self.kw.span_start()
    }

    fn span_end(&self) -> uspan {
        self.semi.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for EmitStmt<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            kw,
            ref value,
            semi,
        } = self;
        visit(kw.into(), Syntax::FlowKeyword);
        if let Some(value) = value {
            value.visit_spans(None, brack_depth, visit);
        }
        visit(semi.into(), Syntax::Normal);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DoneStmt<T: HirPass> {
    /// `done`
    pub kw: FixedRelSpan<{ Keyword::Done.as_str() }>,
    pub label: Option<Label<T::LblRef>>,
    pub value: Option<Expr<T>>,
    /// `;`
    pub semi: FixedRelSpan<";">,
}

impl<T: HirPass> AstNode for DoneStmt<T> {
    fn span_start(&self) -> uspan {
        self.kw.span_start()
    }

    fn span_end(&self) -> uspan {
        self.semi.span_end()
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
        visit(kw.into(), Syntax::FlowKeyword);
        if let Some(label) = label {
            label.visit_spans(None, brack_depth, visit);
        }
        if let Some(value) = value {
            value.visit_spans(None, brack_depth, visit);
        }
        visit(semi.into(), Syntax::Normal);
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
    // HACK: assumes all SkipRedo keywords are the same length (4 characters)
    pub kw_span: FixedRelSpan<"skip">,
    pub label: Option<Label<T::LblRef>>,
    /// `;`
    pub semi: FixedRelSpan<";">,
}

impl<T: HirPass> AstNode for SkipStmt<T> {
    fn span_start(&self) -> uspan {
        self.kw_span.span_start()
    }

    fn span_end(&self) -> uspan {
        self.semi.span_end()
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
        visit(kw_span.into(), Syntax::FlowKeyword);
        if let Some(label) = label {
            label.visit_spans(None, brack_depth, visit);
        }
        visit(semi.into(), Syntax::Normal);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockStmt<T: HirPass> {
    /// `{`
    pub open: FixedRelSpan<"{">,
    pub body: Vec<Decl<T>>,
    pub out: Option<Box<Expr<T>>>,
    /// `}`
    pub close: FixedRelSpan<"}">,
}

impl<T: HirPass> AstNode for BlockStmt<T> {
    fn span_start(&self) -> uspan {
        self.open.span_start()
    }

    fn span_end(&self) -> uspan {
        self.close.span_end()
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
        visit(open.into(), Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for decl in body {
            decl.visit_spans(None, inner_depth, visit);
        }
        if let Some(out) = out {
            out.visit_spans(hint, inner_depth, visit);
        }
        visit(close.into(), Syntax::Bracket(brack_depth));
    }
}

impl<T: HirPass> Expectable for BlockStmt<T> {
    const EXPECTED: ExpectedToken = ExpectedToken::BlockStmt;
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExprStmt<T: HirPass> {
    pub expr: Expr<T>,
    /// `;`
    pub semi: FixedRelSpan<";">,
}

impl<T: HirPass> AstNode for ExprStmt<T> {
    fn span_start(&self) -> uspan {
        self.expr.span_start()
    }

    fn span_end(&self) -> uspan {
        self.semi.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ExprStmt<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { ref expr, semi } = self;
        expr.visit_spans(None, brack_depth, visit);
        visit(semi.into(), Syntax::Normal);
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
    pub kw: FixedRelSpan<{ Keyword::Mod.as_str() }>,
    /// Identifier
    pub name: RelSpan,
    /// `;`
    pub semi: FixedRelSpan<";">,
}

impl AstNode for DeclMod {
    fn span_start(&self) -> uspan {
        self.kw.span_start()
    }

    fn span_end(&self) -> uspan {
        self.semi.span_end()
    }
}

impl<F: FnMut(RelSpan, Syntax)> VisitSpans<F> for DeclMod {
    fn visit_spans(&self, hint: Option<Syntax>, _brack_depth: u8, visit: &mut F) {
        let &Self { kw, name, semi } = self;
        visit(kw.into(), Syntax::Keyword);
        visit(name, hint.unwrap_or(Syntax::Modname));
        visit(semi.into(), Syntax::Normal);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeclOn<T: HirPass> {
    /// `on`
    pub kw: FixedRelSpan<{ Keyword::On.as_str() }>,
    pub params: Option<GenericParams<T>>,
    pub ty: TypeExpr<T>,
    pub iff: Option<IffClause<T>>,
    pub body: BlockStmt<T>,
}

impl<T: HirPass> AstNode for DeclOn<T> {
    fn span_start(&self) -> uspan {
        self.kw.span_start()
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
        visit(kw.into(), Syntax::Keyword);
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
    // HACK: assumes all VarKeywords are 3 characters
    pub kw_span: FixedRelSpan<"uni">,
    pub binding: BindingPattern<T>,
    pub ty: Option<TypeAnnotation<T>>,
    pub assignment: Option<Assignment<T>>,
    /// `;`
    pub semi: FixedRelSpan<";">,
}

impl<T: HirPass> AstNode for DeclVar<T> {
    fn span_start(&self) -> uspan {
        self.kw_span.span_start()
    }

    fn span_end(&self) -> uspan {
        self.semi.span_end()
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
        visit(kw_span.into(), Syntax::Keyword);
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
        visit(semi.into(), Syntax::Normal);
    }
}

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
    pub span: FixedRelSpan<{ Keyword::Me.as_str() }>,
    pub id: T,
}

impl<T> AstNode for SelfParam<T> {
    fn span(&self) -> RelSpan {
        self.span.into()
    }
}

impl<T, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for SelfParam<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, _brack_depth: u8, visit: &mut F) {
        let &Self { span, id: _ } = self;
        visit(span.into(), Syntax::LanguageVariable);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FnSignature<T: HirPass> {
    /// `fun`
    pub kw: FixedRelSpan<{ Keyword::Fun.as_str() }>,
    /// Ident
    pub name: RelSpan,
    pub id: T::FunDcl,
    pub generics: Option<GenericParams<T>>,
    /// `(`
    pub open: FixedRelSpan<"(">,
    pub self_param: Option<SelfParam<T::VarDcl>>,
    /// Comma-separated (commas are not stored)
    pub params: Vec<FnParam<T>>,
    /// `)`
    pub close: FixedRelSpan<")">,
    pub ret: Option<FunRet<T>>,
    pub iff: Option<IffClause<T>>,
}

impl<T: HirPass> AstNode for FnSignature<T> {
    fn span_start(&self) -> uspan {
        self.kw.span_start()
    }

    fn span_end(&self) -> uspan {
        if let Some(iff) = &self.iff {
            iff.span_end()
        } else if let Some(ret) = &self.ret {
            ret.span_end()
        } else {
            self.close.span_end()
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
        visit(kw.into(), Syntax::Keyword);
        visit(name, Syntax::Callable);
        if let Some(generics) = &generics {
            generics.visit_spans(None, brack_depth, visit);
        }
        visit(open.into(), Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        if let Some(self_param) = self_param {
            self_param.visit_spans(None, brack_depth, visit);
        }
        for param in params {
            param.visit_spans(None, inner_depth, visit);
        }
        visit(close.into(), Syntax::Bracket(brack_depth));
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
    Declare(FixedRelSpan<";">),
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
            &Self::Declare(x) => visit(x.into(), Syntax::Normal),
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
    pub colon: FixedRelSpan<":">,
    // TODO: should type annotations be different from type expressions?
    pub ty: TypeExpr<T>,
}

impl<T: HirPass> AstNode for TypeAnnotation<T> {
    fn span_start(&self) -> uspan {
        self.colon.span_start()
    }

    fn span_end(&self) -> uspan {
        self.ty.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for TypeAnnotation<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { colon, ref ty } = self;
        visit(colon.into(), Syntax::Normal);
        ty.visit_spans(None, brack_depth, visit);
    }
}

impl<T: HirPass> Expectable for TypeAnnotation<T> {
    const EXPECTED: ExpectedToken = ExpectedToken::TypeAnnotation;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Assignment<T: HirPass> {
    /// `=`
    pub op: FixedRelSpan<"=">,
    pub expr: Expr<T>,
}

impl<T: HirPass> AstNode for Assignment<T> {
    fn span_start(&self) -> uspan {
        self.op.span_start()
    }

    fn span_end(&self) -> uspan {
        self.expr.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Assignment<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { op, ref expr } = self;
        visit(op.into(), Syntax::Keyword);
        expr.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Label<T> {
    /// `.`
    pub dot: FixedRelSpan<".">,
    /// identifier
    pub name: RelSpan,
    pub id: T,
}

impl<T> AstNode for Label<T> {
    fn span_start(&self) -> uspan {
        self.dot.span_start()
    }

    fn span_end(&self) -> uspan {
        self.name.end
    }
}

impl<T, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for Label<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, _brack_depth: u8, visit: &mut F) {
        let &Self { dot, name, id: _ } = self;
        visit(dot.into(), Syntax::Label);
        visit(name, Syntax::Label);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScopeLabel<T: HirPass> {
    pub label: Label<T::LblDcl>,
    /// `:`
    pub colon: FixedRelSpan<":">,
}

impl<T: HirPass> AstNode for ScopeLabel<T> {
    fn span_start(&self) -> uspan {
        self.label.span_start()
    }

    fn span_end(&self) -> uspan {
        self.colon.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for ScopeLabel<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self { ref label, colon } = self;
        label.visit_spans(None, brack_depth, visit);
        visit(colon.into(), Syntax::Normal);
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
    pub kw: FixedRelSpan<{ Keyword::Rec.as_str() }>,
    /// Identifier
    pub name: RelSpan,
    pub id: T::TyDcl,
    pub generics: Option<GenericParams<T>>,
    pub body: FieldSet<T>,
}

impl<T: HirPass> AstNode for DeclRec<T> {
    fn span_start(&self) -> uspan {
        self.kw.span_start()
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
        visit(kw.into(), Syntax::Keyword);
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
    pub id: T::MbrDcl,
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
        let &Self {
            name,
            id: _,
            ref ty,
        } = self;
        visit(name, hint.unwrap_or(Syntax::Field));
        ty.visit_spans(None, brack_depth, visit);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldSet<T: HirPass> {
    /// `{`
    pub open: FixedRelSpan<"{">,
    /// Comma-separated, but commas are not stored
    pub fields: Vec<Field<T>>,
    /// `}`
    pub close: FixedRelSpan<"}">,
}

impl<T: HirPass> AstNode for FieldSet<T> {
    fn span_start(&self) -> uspan {
        self.open.span_start()
    }

    fn span_end(&self) -> uspan {
        self.close.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for FieldSet<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            open,
            ref fields,
            close,
        } = self;
        visit(open.into(), Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for field in fields {
            field.visit_spans(None, inner_depth, visit);
        }
        visit(close.into(), Syntax::Bracket(brack_depth));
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
    pub open: FixedRelSpan<"{">,
    /// Comma-separated, but commas aren't kept
    pub items: Vec<CatDisc<T>>,
    /// `}`
    pub close: FixedRelSpan<"}">,
}

impl<T: HirPass> AstNode for CatDiscSet<T> {
    fn span_start(&self) -> uspan {
        self.open.span_start()
    }

    fn span_end(&self) -> uspan {
        self.close.span_end()
    }
}

impl<T: HirPass, F: FnMut(RelSpan, Syntax)> VisitSpans<F> for CatDiscSet<T> {
    fn visit_spans(&self, _hint: Option<Syntax>, brack_depth: u8, visit: &mut F) {
        let &Self {
            open,
            ref items,
            close,
        } = self;
        visit(open.into(), Syntax::Bracket(brack_depth));
        let inner_depth = brack_depth.wrapping_add(1);
        for item in items {
            item.visit_spans(None, inner_depth, visit);
        }
        visit(close.into(), Syntax::Bracket(brack_depth));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeclCat<T: HirPass> {
    /// `cat`
    pub kw: FixedRelSpan<{ Keyword::Cat.as_str() }>,
    /// Identifier
    pub name: RelSpan,
    pub id: T::TyDcl,
    pub discriminants: CatDiscSet<T>,
}

impl<T: HirPass> AstNode for DeclCat<T> {
    fn span_start(&self) -> uspan {
        self.kw.span_start()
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
        visit(kw.into(), Syntax::Keyword);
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
