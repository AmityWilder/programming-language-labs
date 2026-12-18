use crate::{
    analyzer::types::bounds::Combinator,
    error::{CheckDiagnostics, Diagnostic, DiagnosticKind, ExpectedToken},
    lex::token::{
        Operator, TokenEq, TokenKind,
        keyword::Keyword,
        punc::{BadBracketCombo, Bracket, OpSide, Punctuation},
    },
    parse::ast::FixedRelSpan,
    src_code::{
        code::SourceCode,
        span::{FileId, RelSpan, usize_to_uspan, uspan},
    },
    util::{InspectAlways as _, OrAllErrsExt as _},
};
use ast::{AstNode as _, Expectable, ExpectableExt};

pub mod ast;
pub mod fmt;

pub mod util {
    pub trait MapInner<T, E>: Sized {
        fn map_inner<U, F>(self, f: F) -> Option<Result<U, E>>
        where
            F: FnOnce(T) -> U;
    }

    impl<T, E> MapInner<T, E> for Option<Result<T, E>> {
        #[inline]
        fn map_inner<U, F>(self, f: F) -> Option<Result<U, E>>
        where
            F: FnOnce(T) -> U,
        {
            match self {
                Some(Ok(t)) => Some(Ok(f(t))),
                Some(Err(e)) => Some(Err(e)),
                None => None,
            }
        }
    }

    pub trait OkOrFlatten<T, E> {
        fn ok_or_else_flat<F>(self, error: F) -> Result<T, E>
        where
            F: FnOnce() -> E;
    }

    impl<T, E> OkOrFlatten<T, E> for Option<Result<T, E>> {
        #[inline]
        fn ok_or_else_flat<F>(self, error: F) -> Result<T, E>
        where
            F: FnOnce() -> E,
        {
            self.unwrap_or_else(move || Err(error()))
        }
    }
}
use util::{MapInner as _, OkOrFlatten as _};

pub type Result<T> = std::result::Result<T, CheckDiagnostics>;

pub trait ParserExpect {
    type Item;

    fn ok_or_unexpected<I>(self, parser: &mut Parser<I>) -> Result<Self::Item>
    where
        I: Iterator<Item = (RelSpan, TokenKind)>;
}

impl<T: ExpectableExt> ParserExpect for T {
    type Item = T::Item;

    fn ok_or_unexpected<I>(self, parser: &mut Parser<I>) -> Result<Self::Item>
    where
        I: Iterator<Item = (RelSpan, TokenKind)>,
    {
        self.ok_or_expected().map_err(|e| parser.unexpected(e))
    }
}

impl<T: Expectable> ParserExpect for Option<Result<T>> {
    type Item = T;

    fn ok_or_unexpected<I>(self, parser: &mut Parser<I>) -> Result<T>
    where
        I: Iterator<Item = (RelSpan, TokenKind)>,
    {
        self.ok_or(T::EXPECTED)
            .map_err(|e| parser.unexpected(e))
            .flatten()
    }
}

pub fn parse<'src, I>(
    iter: I,
    diagnostics: &mut Vec<Diagnostic>,
) -> std::result::Result<ast::Program<()>, CheckDiagnostics>
where
    I: IntoIterator<Item = (FileId, &'src SourceCode)>,
{
    iter.into_iter()
        .map(|(id, code)| {
            parse_unit(
                id,
                usize_to_uspan(code.content().len()),
                code.tokens().iter(),
                diagnostics,
            )
        })
        .collect_or_acc_errs()
        .map(|units| ast::Program { units })
}

pub fn parse_unit<I>(
    file: FileId,
    file_len: uspan,
    tokens: I,
    diagnostics: &mut Vec<Diagnostic>,
) -> std::result::Result<ast::ProgramUnit<()>, CheckDiagnostics>
where
    I: IntoIterator<Item = (RelSpan, TokenKind)>,
{
    Parser::new(file, file_len, tokens, diagnostics).program()
}

#[derive(Debug)]
pub struct Parser<'err, I: Iterator> {
    file: FileId,
    file_len: uspan,
    #[expect(clippy::type_complexity, reason = "type alias messes up derives")]
    tokens: std::iter::Peekable<std::iter::Filter<I, fn(&I::Item) -> bool>>,
    diagnostics: &'err mut Vec<Diagnostic>,

    /// The number of tokens "pulled" from the stream.
    #[cfg(debug_assertions)]
    consumed: usize,
    /// The list of parse methods used which have not yet returned, and the value of [`Self::consumed`] when they were called.
    /// If a method already in this gets called again, and [`Self::consumed`] has not changed since the last time it was called, there is a cycle.
    #[cfg(debug_assertions)]
    call_stack: Vec<(&'static str, usize)>,
}

macro_rules! push_parse_call {
    ($parser:ident, $fn_name:expr) => {{
        #[cfg(debug_assertions)]
        {
            let fn_name: &'static str = $fn_name;
            let prev_call = $parser
                .call_stack
                .iter()
                .copied()
                .rfind(|(name, _)| *name == fn_name);
            if cfg!(false) {
                println!(
                    "{}. {fn_name}: {}; previously {:?}",
                    $parser.call_stack.len(),
                    $parser.consumed,
                    prev_call.map(|(_, n)| n)
                );
            }
            debug_assert!(
                !prev_call.is_some_and(|(_, prev_consumed)| $parser.consumed == prev_consumed),
                "parser cycle detected\
                \n call stack: {:?}",
                $parser.call_stack,
            );
            $parser.call_stack.push((fn_name, $parser.consumed));
        }
    }};
}
macro_rules! pop_parse_call {
    ($parser:ident, $fn_name:expr, $val:expr) => {{
        #[cfg(debug_assertions)]
        {
            let fn_name: &'static str = $fn_name;
            if cfg!(false) {
                print!("  finished with {fn_name}");
                if cfg!(false) {
                    println!(", found: {:?}", $val);
                } else {
                    println!();
                }
            }
            let popped = $parser.call_stack.pop();
            debug_assert_eq!(
                popped.map(|(name, _)| name),
                Some(fn_name),
                "push and pop should be balanced"
            );
        }
    }};
}

impl<'err, I: Iterator<Item = (RelSpan, TokenKind)>> Parser<'err, I> {
    pub fn new<J>(
        file: FileId,
        file_len: uspan,
        tokens: J,
        diagnostics: &'err mut Vec<Diagnostic>,
    ) -> Self
    where
        J: IntoIterator<IntoIter = I>,
    {
        let filter: fn(&I::Item) -> bool = |&(_, kind)| !kind.is_ignored();
        Self {
            file,
            file_len,
            tokens: tokens.into_iter().filter(filter).peekable(),
            diagnostics,
            #[cfg(debug_assertions)]
            consumed: 0,
            #[cfg(debug_assertions)]
            call_stack: Vec::new(),
        }
    }

    fn peek(&mut self) -> Option<&I::Item> {
        self.tokens.peek()
    }

    fn is_next<P>(&mut self, p: P) -> bool
    where
        P: FnOnce(&I::Item) -> bool,
    {
        self.peek().is_some_and(p)
    }

    fn is_next_eq<Q>(&mut self, kind: Q) -> bool
    where
        Q: Into<TokenKind>,
    {
        self.is_next(|(_, k)| *k == kind.into())
    }

    /// Returns `false` if the next token is `)`, `]`, or `}`.
    ///
    /// See [`Self::is_next_angle_close`] if you are specifically expecting an angle bracket (`>`).
    fn is_next_not_close(&mut self) -> bool {
        self.is_next(|(_, k)| {
            !matches!(
                k,
                TokenKind::Punc(Punctuation::RBrace | Punctuation::RBrack | Punctuation::RParen)
            )
        })
    }

    /// Similar to [`Self::is_next_close`], but **also** returns `false` for `>`.
    fn is_next_not_angle_close(&mut self) -> bool {
        self.is_next(|(_, k)| {
            !matches!(
                k,
                TokenKind::Punc(
                    Punctuation::RBrace
                        | Punctuation::RBrack
                        | Punctuation::RParen
                        | Punctuation::Gt
                )
            )
        })
    }

    fn pull(&mut self) -> Option<I::Item> {
        self.tokens.next().inspect(|_| {
            #[cfg(debug_assertions)]
            (self.consumed = self.consumed.strict_add(1));
        })
    }

    fn pull_if<P>(&mut self, p: P) -> Option<I::Item>
    where
        P: FnOnce(&I::Item) -> bool,
    {
        self.tokens.next_if(p).inspect(|_| {
            #[cfg(debug_assertions)]
            (self.consumed = self.consumed.strict_add(1));
        })
    }

    fn pull_if_map<T, F>(&mut self, f: F) -> Option<T>
    where
        F: FnOnce(I::Item) -> Option<T>,
    {
        self.tokens
            .next_if_map(|item| f(item).ok_or(item))
            .inspect(|_| {
                #[cfg(debug_assertions)]
                (self.consumed = self.consumed.strict_add(1));
            })
    }

    fn pull_if_eq<Q>(&mut self, kind: Q) -> Option<RelSpan>
    where
        Q: Into<TokenKind>,
    {
        // if the kind can only be one thing, we don't need to output it.
        self.pull_if(|(_, k)| *k == kind.into())
            .map(|(span, _)| span)
    }

    fn pull_if_exactly<Q, const S: &'static str>(&mut self, kind: Q) -> Option<FixedRelSpan<S>>
    where
        Q: Into<TokenEq>,
    {
        // if the kind can only be one thing, we don't need to output it.
        self.pull_if(|(_, k)| k.to_token_eq().is_some_and(|x| x == kind.into()))
            .map(|(span, _)| span.into())
    }

    fn pull_into_if<T, P>(&mut self, p: P) -> Option<(RelSpan, T)>
    where
        TokenKind: TryInto<T>,
        P: FnOnce(&T) -> bool,
    {
        self.pull_if_map(|(span, kind)| kind.try_into().ok().filter(p).map(|t| (span, t)))
    }

    fn pull_into<T>(&mut self) -> Option<(RelSpan, T)>
    where
        TokenKind: TryInto<T>,
    {
        self.pull_into_if(|_| true)
    }

    fn try_pull<P>(&mut self, p: P, expected: ExpectedToken) -> Result<I::Item>
    where
        P: FnOnce(&I::Item) -> bool,
    {
        self.pull_if(p).ok_or_else(|| self.unexpected(expected))
    }

    fn try_pull_map<T, F>(&mut self, f: F, expected: ExpectedToken) -> Result<T>
    where
        F: FnOnce(I::Item) -> Option<T>,
    {
        self.pull_if_map(f).ok_or_else(|| self.unexpected(expected))
    }

    fn try_pull_eq<Q>(&mut self, kind: Q) -> Result<RelSpan>
    where
        Q: Into<TokenKind>,
    {
        let kind = kind.into();
        // if the kind can only be one thing, we don't need to output it.
        self.pull_if_eq(kind)
            .ok_or_else(|| self.unexpected(ExpectedToken::Verbatim(kind)))
    }

    fn try_pull_exactly<Q, const S: &'static str>(&mut self, kind: Q) -> Result<FixedRelSpan<S>>
    where
        Q: Into<TokenEq>,
    {
        let kind = kind.into();
        // if the kind can only be one thing, we don't need to output it.
        self.pull_if_exactly(kind)
            .ok_or_else(|| self.unexpected(ExpectedToken::Verbatim(kind.into())))
    }

    fn try_pull_into_if<T, P>(&mut self, expected: ExpectedToken, p: P) -> Result<(RelSpan, T)>
    where
        TokenKind: TryInto<T>,
        P: FnOnce(&T) -> bool,
    {
        self.try_pull_map(
            |(span, kind)| kind.try_into().ok().filter(p).map(|t| (span, t)),
            expected,
        )
    }

    fn try_pull_into<T>(&mut self, expected: ExpectedToken) -> Result<(RelSpan, T)>
    where
        TokenKind: TryInto<T>,
    {
        self.try_pull_map(
            |(span, kind)| kind.try_into().ok().map(|t| (span, t)),
            expected,
        )
    }

    fn rip_rangle(&mut self) -> Option<FixedRelSpan<">">> {
        #[expect(
            clippy::as_conversions,
            clippy::cast_possible_truncation,
            reason = "'>' fits into uspan"
        )]
        const RANGLE_LEN: uspan = Punctuation::Gt.as_str().len() as uspan;
        if let trivial @ Some(_) = self.pull_if_exactly(Punctuation::Gt) {
            trivial
        } else if let Some((span, kind)) = self.tokens.peek_mut() {
            *kind = match kind {
                TokenKind::Punc(Punctuation::Shr) => TokenKind::Punc(Punctuation::Gt),
                TokenKind::Punc(Punctuation::ShrAssign) => TokenKind::Punc(Punctuation::Ge),
                _ => return None,
            };
            let start = span.start;
            #[expect(
                clippy::arithmetic_side_effects,
                reason = "the span contains a '>' so because file length is not allowed to exceed u32::MAX, \
                the end position of that '>' cannot exceed u32::MAX."
            )]
            let mid = start + RANGLE_LEN;
            span.start = mid;
            Some(RelSpan(std::range::Range { start, end: mid }).into())
        } else {
            None
        }
    }

    fn bracket_mismatch(&mut self, brack: Bracket, open: RelSpan) -> CheckDiagnostics {
        let e = if let Some(&(span, kind)) = self.peek() {
            let kind = 'err_kind: {
                let close = match kind {
                    TokenKind::Punc(Punctuation::RBrack) => Bracket::Brack,
                    TokenKind::Punc(Punctuation::RParen) => Bracket::Paren,
                    TokenKind::Punc(Punctuation::RBrace) => Bracket::Brace,
                    // '>' should not be reported as an unexpected close bracket, only an unexpected token.
                    _ => {
                        break 'err_kind DiagnosticKind::UnexpectedToken {
                            expected: ExpectedToken::Verbatim(brack.close_punc().into()),
                        };
                    }
                };
                DiagnosticKind::IncorrectCloseBracket {
                    open_range: open.within_file(self.file),
                    failure: BadBracketCombo::new(brack, close)
                        .expect("matching brackets should not produce an error"),
                }
            };
            Diagnostic::new(span.within_file(self.file), kind)
        } else {
            Diagnostic::new(
                RelSpan::from(self.file_len..self.file_len).within_file(self.file),
                DiagnosticKind::MissingCloseBracket {
                    open_range: open.within_file(self.file),
                    expect: brack,
                },
            )
        };
        self.diagnostics.push(e);
        CheckDiagnostics
    }

    /// `pull_if_delim -> brack.open inner brack.close`
    // I know it's a big function, but `brack` should be a literal, so inlining should allow the compiler to cut down on some of the branches
    #[inline]
    fn pull_if_delim<R, F, const O: &'static str, const C: &'static str>(
        &mut self,
        brack: Bracket,
        inner: F,
    ) -> Option<Result<(FixedRelSpan<O>, R, FixedRelSpan<C>)>>
    where
        F: FnOnce(&mut Self) -> Result<R>,
    {
        // HACK: assumes all brackets are the same UTF8 length as angle brackets
        self.pull_if_exactly::<_, "<">(brack.open_punc())
            .map(|open| {
                let inner = inner(self)?;
                let close = if matches!(brack, Bracket::Angle) {
                    self.rip_rangle()
                } else {
                    // HACK: assumes all brackets are the same UTF8 length as angle brackets
                    self.pull_if_exactly::<_, ">">(brack.close_punc())
                }
                .ok_or_else(|| self.bracket_mismatch(brack, open.into()))?;
                Ok((open.convert(), inner, close.convert()))
            })
    }

    /// `pull_terminated -> ( f ( "," f )* ( "," )? )?`
    fn pull_terminated<Q, T, F>(&mut self, sep: Q, mut f: F) -> Result<Vec<T>>
    where
        Q: Into<TokenKind>,
        F: FnMut(&mut Self) -> Option<Result<T>>,
    {
        let mut any_err = false;
        let sep = sep.into();
        let mut items = Vec::new();
        while let Some(item) = f(self) {
            if let Ok(item) = item {
                items.push(item);
                if self.pull_if_eq(sep).is_none() {
                    break;
                }
            } else {
                any_err = true;
                self.sync();
            }
        }
        if any_err {
            Err(CheckDiagnostics)
        } else {
            Ok(items)
        }
    }

    /// Does not consume the next token
    fn unexpected(&mut self, expected: ExpectedToken) -> CheckDiagnostics {
        self.diagnose_next(|_, kind| {
            if kind.is_some() {
                DiagnosticKind::UnexpectedToken { expected }
            } else {
                DiagnosticKind::MissingToken { expected }
            }
        })
    }

    fn diagnose_next<F>(&mut self, err: F) -> CheckDiagnostics
    where
        F: FnOnce(&mut Self, Option<(RelSpan, TokenKind)>) -> DiagnosticKind,
    {
        let token = self.peek().copied();
        let err = Diagnostic::new(
            token.map_or_else(
                // TBD: should the default location be the start, or the end?
                || RelSpan::from(self.file_len..self.file_len).within_file(self.file),
                |(rel, _)| rel.within_file(self.file),
            ),
            err(self, token),
        );
        self.diagnostics.push(err);
        CheckDiagnostics
    }

    fn sync(&mut self) {
        use Keyword::{
            Alt, Cat, Cord, Def, Done, Emit, Fail, For, Fun, Give, If, Let, Loop, On, Pick, Prnt,
            Pvt, Rec, Rep, Skip, Sub, Sup, Uni,
        };
        while let Some((_, kind)) = self.pull() {
            // end of current statement
            if matches!(
                kind,
                TokenKind::Punc(Punctuation::Semi | Punctuation::RBrace)
            ) {
                break;
            }

            // start of new statement/definition
            if self.peek().is_some_and(|(_, kind)| {
                matches!(
                    kind,
                    TokenKind::Keyword(
                        Rec | Sup
                            | Cat
                            | Alt
                            | Sub
                            | Def
                            | Fun
                            | On
                            | Let
                            | Uni
                            | Pvt
                            | If
                            | Pick
                            | Rep
                            | For
                            | Loop
                            | Cord
                            | Done
                            | Skip
                            | Give
                            | Fail
                            | Emit
                            | Prnt
                    )
                )
            }) {
                break;
            }
        }
    }
}

impl<I: Iterator<Item = (RelSpan, TokenKind)>> Parser<'_, I> {
    /// `program -> ( declaration | expression_statement )*`
    pub fn program(&mut self) -> Result<ast::ProgramUnit<()>> {
        push_parse_call!(self, "program");
        std::iter::from_fn(|| {
            self.peek().is_some().then(|| {
                self.declaration()
                    .unwrap_or_else(|| {
                        self.expression_statement()
                            .map(|x| ast::Decl::Stmt(ast::Stmt::Expr(x)))
                    })
                    .inspect_err(|_| self.sync())
            })
        })
        .collect_or_acc_errs()
        .map(|decls| ast::ProgramUnit {
            file: self.file,
            decls,
        })
        .inspect_always(|x| pop_parse_call!(self, "program", x))
    }

    /// `declaration -> rec_declaration | cat_declaration | mod_declaration | on_declaration | var_declaration | fun_declaration | dfer_declaration | nonexpression_statement`
    pub fn declaration(&mut self) -> Option<Result<ast::Decl<()>>> {
        push_parse_call!(self, "declaration");
        self.rec_declaration()
            .map_inner(ast::DeclType::Rec)
            .or_else(|| self.cat_declaration().map_inner(ast::DeclType::Cat))
            .map_inner(ast::Decl::Type)
            .or_else(|| self.mod_declaration().map_inner(ast::Decl::Mod))
            .or_else(|| self.on_declaration().map_inner(ast::Decl::On))
            .or_else(|| self.var_declaration().map_inner(ast::Decl::Var))
            .or_else(|| self.fun_declaration().map_inner(ast::Decl::Fun))
            .or_else(|| self.dfer_declaration().map_inner(ast::Decl::Dfer))
            .or_else(|| self.nonexpression_statement().map_inner(ast::Decl::Stmt))
            .inspect_always(|x| pop_parse_call!(self, "declaration", x))
    }

    /// `assignment -> "=" expression`
    pub fn assignment(&mut self) -> Option<Result<ast::Assignment<()>>> {
        push_parse_call!(self, "assignment");
        self.pull_if_exactly(Punctuation::Assign)
            .map(|op| {
                Ok(ast::Assignment {
                    op,
                    expr: self.expression()?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "assignment", x))
    }

    /// `mod_declaration -> "mod" IDENT ";"`
    pub fn mod_declaration(&mut self) -> Option<Result<ast::DeclMod>> {
        push_parse_call!(self, "mod_declaration");
        self.pull_if_exactly(Keyword::Mod)
            .map(|kw| {
                Ok(ast::DeclMod {
                    kw,
                    name: self.try_pull_eq(TokenKind::Ident)?,
                    semi: self.try_pull_exactly(Punctuation::Semi)?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "mod_declaration", x))
    }

    /// `var_declaration -> ( "uni" | "pvt" | "let" ) bind_pattern ( type_annotation )? ( assignment )? ";"`
    pub fn var_declaration(&mut self) -> Option<Result<ast::DeclVar<()>>> {
        push_parse_call!(self, "var_declaration");
        self.pull_into()
            .map(|(kw_span, kw)| {
                Ok(ast::DeclVar {
                    kw,
                    kw_span: kw_span.into(),
                    binding: self.bind_pattern().ok_or_unexpected(self)?,
                    ty: self.type_annotation().transpose()?,
                    assignment: self.assignment().transpose()?,
                    semi: self.try_pull_exactly(Punctuation::Semi)?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "var_declaration", x))
    }

    /// `fun_declaration -> fun_signature ( ";" | block_statement )`
    pub fn fun_declaration(&mut self) -> Option<Result<ast::DeclFun<()>>> {
        push_parse_call!(self, "fun_declaration");
        self.fun_signature()
            .map(|head| {
                Ok(ast::DeclFun {
                    head: head?,
                    body: self
                        .pull_if_exactly(Punctuation::Semi)
                        .map(|semi| Ok(ast::FunBody::Declare(semi)))
                        .or_else(|| self.block_statement().map_inner(ast::FunBody::Define))
                        .ok_or_else_flat(|| self.unexpected(ExpectedToken::SemiOrBody))?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "fun_declaration", x))
    }

    /// `fun_signature -> "fun" IDENT ( generic_params )?
    ///     "(" ( fun_param ( "," fun_param )* ( "," )? )? ")"
    ///     ( fun_ret )? ( iff_clause )?`
    pub fn fun_signature(&mut self) -> Option<Result<ast::FnSignature<()>>> {
        push_parse_call!(self, "fun_signature");
        self.pull_if_exactly(Keyword::Fun)
            .map(|kw| {
                let name = self.try_pull_eq(TokenKind::Ident)?;
                let generics = self.generic_params().transpose()?;
                let (open, (self_param, params), close) = self
                    .pull_if_delim(Bracket::Paren, |p| {
                        let kw = p
                            .pull_if_exactly(Keyword::Me)
                            .map(|span| ast::SelfParam { span, id: () });
                        if kw.is_some() && p.pull_if_eq(Punctuation::Comma).is_none() {
                            return Ok((kw, Vec::new()));
                        }
                        p.pull_terminated(Punctuation::Comma, Self::fun_param)
                            .map(|x| (kw, x))
                    })
                    .ok_or_else_flat(|| {
                        self.unexpected(ExpectedToken::Verbatim(TokenKind::Punc(
                            Punctuation::LParen,
                        )))
                    })?;
                Ok(ast::FnSignature {
                    kw,
                    name,
                    id: (),
                    generics,
                    open,
                    self_param,
                    params,
                    close,
                    ret: self.fun_ret().transpose()?,
                    iff: self.iff_clause().transpose()?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "fun_signature", x))
    }

    /// `fun_param -> IDENT type_annotation`
    pub fn fun_param(&mut self) -> Option<Result<ast::FnParam<()>>> {
        push_parse_call!(self, "fun_param");
        self.pull_if_eq(TokenKind::Ident)
            .map(|name| {
                Ok(ast::FnParam {
                    name,
                    id: (),
                    ty: self.type_annotation().ok_or_unexpected(self)?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "fun_param", x))
    }

    /// `on_declaration -> "on" ( generic_params )? type_expression ( iff_clause )? block_statement`
    pub fn on_declaration(&mut self) -> Option<Result<ast::DeclOn<()>>> {
        push_parse_call!(self, "on_declaration");
        self.pull_if_exactly(Keyword::On)
            .map(|kw| {
                Ok(ast::DeclOn {
                    kw,
                    params: self.generic_params().transpose()?,
                    ty: self.type_expression().ok_or_unexpected(self)?,
                    iff: self.iff_clause().transpose()?,
                    body: self.block_statement().ok_or_unexpected(self)?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "on_declaration", x))
    }

    /// `rec_declaration -> "rec" IDENT ( generic_params )? field_set`
    pub fn rec_declaration(&mut self) -> Option<Result<ast::DeclRec<()>>> {
        push_parse_call!(self, "rec_declaration");
        self.pull_if_exactly(Keyword::Rec)
            .map(|kw| {
                Ok(ast::DeclRec {
                    kw,
                    name: self.try_pull_eq(TokenKind::Ident)?,
                    id: (),
                    generics: self.generic_params().transpose()?,
                    body: self
                        .field_set()
                        .ok_or_else_flat(|| self.unexpected(ExpectedToken::RecBody))?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "rec_declaration", x))
    }

    /// `field_set -> "{" ( field ( "," field )* ( "," )? )? "}"`
    pub fn field_set(&mut self) -> Option<Result<ast::FieldSet<()>>> {
        push_parse_call!(self, "field_set");
        self.pull_if_delim(Bracket::Brace, |parser| {
            parser.pull_terminated(Punctuation::Comma, Self::field)
        })
        .map_inner(|(open, fields, close)| ast::FieldSet {
            open,
            fields,
            close,
        })
        .inspect_always(|x| pop_parse_call!(self, "field_set", x))
    }

    /// `field -> IDENT type_annotation`
    pub fn field(&mut self) -> Option<Result<ast::Field<()>>> {
        push_parse_call!(self, "field");
        self.pull_if_eq(TokenKind::Ident)
            .map(|name| {
                Ok(ast::Field {
                    name,
                    id: (),
                    ty: self.type_annotation().ok_or_unexpected(self)?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "field", x))
    }

    // TODO: repr type annotation
    /// `cat_declaration -> "cat" name ( generic_params )? cat_disc_set`
    pub fn cat_declaration(&mut self) -> Option<Result<ast::DeclCat<()>>> {
        push_parse_call!(self, "cat_declaration");
        self.pull_if_exactly(Keyword::Cat)
            .map(|kw| {
                Ok(ast::DeclCat {
                    kw,
                    name: self.try_pull_eq(TokenKind::Ident)?,
                    id: (),
                    discriminants: self.cat_disc_set().ok_or_else_flat(|| {
                        self.unexpected(ExpectedToken::Verbatim(TokenKind::Punc(
                            Punctuation::LBrace,
                        )))
                    })?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "cat_declaration", x))
    }

    /// `cat_disc_set -> "{" ( cat_disc ( "," cat_disc )* ( "," )? )? "}"`
    pub fn cat_disc_set(&mut self) -> Option<Result<ast::CatDiscSet<()>>> {
        push_parse_call!(self, "cat_disc_set");
        self.pull_if_delim(Bracket::Brace, |parser| {
            parser.pull_terminated(Punctuation::Comma, Self::cat_disc)
        })
        .map_inner(|(open, items, close)| ast::CatDiscSet { open, items, close })
        .inspect_always(|x| pop_parse_call!(self, "cat_disc_set", x))
    }

    /// `cat_disc -> IDENT ( assignment )?`
    pub fn cat_disc(&mut self) -> Option<Result<ast::CatDisc<()>>> {
        push_parse_call!(self, "cat_disc");
        self.pull_if_eq(TokenKind::Ident)
            .map(|name| {
                Ok(ast::CatDisc {
                    name,
                    val: self.assignment().transpose()?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "cat_disc", x))
    }

    /// `type_annotation -> ":" type_expression`
    pub fn type_annotation(&mut self) -> Option<Result<ast::TypeAnnotation<()>>> {
        push_parse_call!(self, "type_annotation");
        self.pull_if_exactly(Punctuation::Colon)
            .map(|colon| {
                Ok(ast::TypeAnnotation {
                    colon,
                    ty: self.type_expression().ok_or_unexpected(self)?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "type_annotation", x))
    }

    /// `nonexpression_statement -> block_statement
    ///     | fail_statement
    ///     | give_statement
    ///     | emit_statement
    ///     | done_statement
    ///     | skip_statement
    ///     | if_statement
    ///     | pick_statement
    ///     | loop_block`
    pub fn nonexpression_statement(&mut self) -> Option<Result<ast::Stmt<()>>> {
        push_parse_call!(self, "nonexpression_statement");
        self.block_statement()
            .map_inner(ast::Stmt::Block)
            .or_else(|| self.fail_statement().map_inner(ast::Stmt::Fail))
            .or_else(|| self.give_statement().map_inner(ast::Stmt::Give))
            .or_else(|| self.emit_statement().map_inner(ast::Stmt::Emit))
            .or_else(|| self.done_statement().map_inner(ast::Stmt::Done))
            .or_else(|| self.skip_statement().map_inner(ast::Stmt::Skip))
            .or_else(|| self.if_statement(None).map_inner(ast::Stmt::If))
            .or_else(|| self.pick_statement().map_inner(ast::Stmt::Pick))
            .or_else(|| self.loop_block().map_inner(ast::Stmt::Loop))
            .inspect_always(|x| pop_parse_call!(self, "nonexpression_statement", x))
    }

    /// `statement_expression -> assign`
    pub fn statement_expression(&mut self) -> Result<ast::Expr<()>> {
        push_parse_call!(self, "statement_expression");
        self.assign()
            .inspect_always(|x| pop_parse_call!(self, "statement_expression", x))
    }

    /// `expression_statement -> statement_expression ";"`
    pub fn expression_statement(&mut self) -> Result<ast::ExprStmt<()>> {
        push_parse_call!(self, "expression_statement");
        self.statement_expression()
            .and_then(|expr| {
                Ok(ast::ExprStmt {
                    expr,
                    semi: self.try_pull_exactly(Punctuation::Semi)?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "expression_statement", x))
    }

    /// `dfer_declaration -> "dfer" ( dfer_param )? block_statement`
    pub fn dfer_declaration(&mut self) -> Option<Result<ast::DeclDfer<()>>> {
        push_parse_call!(self, "dfer_declaration");
        self.pull_if_exactly(Keyword::Dfer)
            .map(|kw| {
                Ok(ast::DeclDfer {
                    kw,
                    param: self.dfer_param().transpose()?,
                    on_pop: self.block_statement().ok_or_unexpected(self)?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "dfer_declaration", x))
    }

    /// `dfer_param -> "(" bind_pattern ")"`
    pub fn dfer_param(&mut self) -> Option<Result<ast::DferParam<()>>> {
        push_parse_call!(self, "dfer_param");
        self.pull_if_delim(Bracket::Paren, |parser| {
            parser.bind_pattern().ok_or_unexpected(parser)
        })
        .map_inner(|(open, param, close)| ast::DferParam { open, param, close })
        .inspect_always(|x| pop_parse_call!(self, "dfer_param", x))
    }

    /// `pick_statement -> "pick" expression "{" ( pick_arm )* "}"`
    pub fn pick_statement(&mut self) -> Option<Result<ast::PickStmt<()>>> {
        push_parse_call!(self, "pick_statement");
        self.pull_if_exactly(Keyword::Pick)
            .map(|kw| {
                let expr = self.expression()?;
                let (open, arms, close) = self
                    .pull_if_delim(Bracket::Brace, |parser| {
                        let mut arms = Vec::new();
                        while parser.is_next_not_close() {
                            arms.push(parser.pick_arm(kw)?);
                        }
                        Ok(arms)
                    })
                    .ok_or_else_flat(|| {
                        self.unexpected(ExpectedToken::Verbatim(TokenKind::Punc(
                            Punctuation::LBrace,
                        )))
                    })?;
                Ok(ast::PickStmt {
                    kw,
                    expr,
                    open,
                    arms,
                    close,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "pick_statement", x))
    }

    /// `pick_arm -> pick_pattern "=>" block_statement`
    pub fn pick_arm(
        &mut self,
        pick_span: FixedRelSpan<{ Keyword::Pick.as_str() }>,
    ) -> Result<ast::PickArm<()>> {
        push_parse_call!(self, "pick_arm");
        self.pick_pattern()
            .ok_or_else_flat(|| self.unexpected(ExpectedToken::Pattern))
            .and_then(|pattern| {
                Ok(ast::PickArm {
                    pattern,
                    then: self
                        .block_expression(Some(pick_span))
                        .ok_or_else_flat(|| self.unexpected(ExpectedToken::BlockStmt))?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "pick_arm", x))
    }

    /// `pick_pattern -> default_pattern | or_pattern`
    pub fn pick_pattern(&mut self) -> Option<Result<ast::PickPattern<()>>> {
        push_parse_call!(self, "pick_pattern");
        self.default_pattern()
            .map_inner(ast::PickPattern::Default)
            .or_else(|| self.or_pattern().map_inner(ast::PickPattern::Values))
            .inspect_always(|x| pop_parse_call!(self, "pick_pattern", x))
    }

    /// `or_pattern -> pick_value_pattern ( "|" pick_value_pattern )* "=>"`
    pub fn or_pattern(&mut self) -> Option<Result<ast::OrPattern<()>>> {
        push_parse_call!(self, "or_pattern");
        self.pick_value_pattern()
            .map(|res| {
                let mut options = vec![res?];
                while self.pull_if_eq(Punctuation::Or).is_some() {
                    options.push(
                        self.pick_value_pattern()
                            .ok_or_else_flat(|| self.unexpected(ExpectedToken::Pattern))?,
                    );
                }
                let arrow = self.try_pull_exactly(Punctuation::FatArrow)?;
                Ok(ast::OrPattern { options, arrow })
            })
            .inspect_always(|x| pop_parse_call!(self, "or_pattern", x))
    }

    /// `pick_value_pattern -> literal | non_me_variable`
    pub fn pick_value_pattern(&mut self) -> Option<Result<ast::PickPatternValue<()>>> {
        push_parse_call!(self, "pick_value_pattern");
        self.literal()
            .map_inner(ast::PickPatternValue::Literal)
            .or_else(|| {
                self.non_me_variable()
                    .map_inner(ast::PickPatternValue::Constant)
            })
            .inspect_always(|x| pop_parse_call!(self, "pick_value_pattern", x))
    }

    /// `default_pattern -> "or" ( default_pattern_bind )?`
    pub fn default_pattern(&mut self) -> Option<Result<ast::PickPatternDefault<()>>> {
        push_parse_call!(self, "default_pattern");
        self.pull_if_exactly(Keyword::Or)
            .map(|kw| {
                Ok(ast::PickPatternDefault {
                    kw,
                    bind: self.default_pattern_bind().transpose()?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "default_pattern", x))
    }

    /// `default_pattern_bind -> bind_pattern "=>"`
    pub fn default_pattern_bind(&mut self) -> Option<Result<ast::PickDefaultBinding<()>>> {
        push_parse_call!(self, "default_pattern_bind");
        self.bind_pattern()
            .map(|name| {
                Ok(ast::PickDefaultBinding {
                    name,
                    arrow: self.try_pull_exactly(Punctuation::FatArrow)?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "default_pattern_bind", x))
    }

    /// `if_statement -> "if" expression block_statement ( or_statement )?`
    pub fn if_statement(
        &mut self,
        pick_span: Option<FixedRelSpan<{ Keyword::Pick.as_str() }>>,
    ) -> Option<Result<ast::IfStmt<()>>> {
        push_parse_call!(self, "if_statement");
        self.pull_if_exactly(Keyword::If)
            .map(|kw| {
                Ok(ast::IfStmt {
                    kw,
                    pred: self.expression()?,
                    then: self.block_statement().ok_or_unexpected(self)?,
                    or: self.or_statement(kw, pick_span).transpose()?.map(Box::new),
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "if_statement", x))
    }

    /// `or_statement -> "or" block_expression`
    pub fn or_statement(
        &mut self,
        if_span: FixedRelSpan<{ Keyword::If.as_str() }>,
        pick_span: Option<FixedRelSpan<{ Keyword::Pick.as_str() }>>,
    ) -> Option<Result<ast::OrStmt<()>>> {
        push_parse_call!(self, "or_statement");
        self.pull_if_exactly(Keyword::Or)
            .map(|kw| {
                Ok(ast::OrStmt {
                    kw,
                    body: if self.is_next_eq(TokenKind::Ident) {
                        use Keyword::{Or, Pick, If};
                        use crate::error::{Severity, DiagnosticCategory, inline::CodeRef};
                        return Err(self.diagnose_next(|parser, _| DiagnosticKind::Other {
                            severity: Severity::Error,
                            category: DiagnosticCategory::Syntax,
                            msg: format!("an `{Or}` can only be followed by a binding in the default case of a `{Pick}` statement"),
                            inline: Some("nothing to bind"),
                            refs: pick_span
                                .map(|span| CodeRef::new(Severity::Info, span.to_span().within_file(parser.file), "within this `pick` statement"))
                                .into_iter()
                                .chain(
                                    std::iter::once(CodeRef::new(Severity::Info, if_span.to_span().within_file(parser.file), "attached to this `if` statement"))
                                )
                                .collect(),
                            help: pick_span.is_some().then(|| format!("you seem to be trying to write the default case of a `{Pick}` \
                                statement, but the previous case is an unwrapped `{If}` expression.\n\
                                consider enclosing the entire `{If}` statement in braces or check if you've added the binding by mistake.")),
                        }));
                    } else {
                        self.block_expression(pick_span)
                            .ok_or_else_flat(|| self.unexpected(ExpectedToken::BlockExpr))?
                    },
                })
            })
            .inspect(|res| {
                use Keyword::{Or, Pick, If};
                use crate::error::{Severity, DiagnosticCategory, inline::CodeRef};
                if let Ok(or) = res {
                    if let Some(pick_span) = pick_span {
                        self.diagnostics.push(
                            Diagnostic::new(
                                or.span().within_file(self.file),
                                DiagnosticKind::Other {
                                    severity: Severity::Warning,
                                    category: DiagnosticCategory::Syntax,
                                    msg: format!("this `{Or}` could be mistaken for the default case of a `{Pick}` statement, \
                                        but is actually attached to an `{If}` statement"),
                                    inline: Some("not a default case"),
                                    refs: [
                                        CodeRef::new(Severity::Info, pick_span.to_span().within_file(self.file), "within this `pick` statement"),
                                        CodeRef::new(Severity::Info, if_span.to_span().within_file(self.file), "attached to this `if` statement"),
                                    ].to_vec(),
                                    help: Some(format!(
                                        "consider enclosing the entire `{If}`/`{Or}` statement in braces for clarity if this is the intent,\n\
                                        or just the `{If}` statement if this is meant to be a default for the pick statement.")),
                                }
                            )
                        );
                    } else if self.is_next_eq(Keyword::Or) {
                        // can't be in a pick statement, because it might be the default case
                        self.diagnose_next(|parser, _| {
                            DiagnosticKind::Other {
                                severity: Severity::Error,
                                category: DiagnosticCategory::Syntax,
                                msg: format!("additional `{Or}` case after all cases were exhausted"),
                                inline: Some("excess case"),
                                refs: {
                                    let (end, (msg, default)) = match &or.body {
                                        ast::BlockExpr::If(_) => unreachable!("should have consumed the `or`"),
                                        // TODO: why isn't this being reached?
                                        ast::BlockExpr::Pick(x) => (x.kw.span_end(), (
                                            "all remaining cases enter a `pick` statement",
                                            x.arms.iter().find_map(|arm| match &arm.pattern {
                                                ast::PickPattern::Default(pat) => Some(pat.kw),
                                                ast::PickPattern::Values(_) => None,
                                            }),
                                        )),
                                        ast::BlockExpr::Loop(x) => (x.kw.end, (match &x.kind {
                                            ast::LoopKind::Loop => "all remaining cases enter a `loop`",
                                            ast::LoopKind::Cord => "all remaining cases enter a `cord`",
                                            ast::LoopKind::Rep { .. } => "all remaining cases enter a `rep` loop",
                                            ast::LoopKind::For { .. } => "all remaining cases enter a `for` loop",
                                        }, None)),
                                        ast::BlockExpr::Block(x) => (x.open.span_end(), ("unconditionally exhausts all remaining cases", None)),
                                    };
                                    std::iter::once(CodeRef::new(
                                        Severity::Info,
                                        RelSpan(std::range::Range {
                                            start: or.kw.span_start(),
                                            end,
                                        })
                                        .within_file(parser.file),
                                        msg,
                                    ))
                                    .chain(default.map(|span| CodeRef::new(
                                        Severity::Info,
                                        span.to_span().within_file(parser.file),
                                        "unconditionally exhausts all remaining `pick` cases",
                                    )))
                                    .collect()
                                },
                                help: Some("either remove this case or add a condition to the previous one".to_owned()),
                            }
                        });
                        _ = self.tokens.next(); // consume the `or` case since we already diagnosed it here.
                        // we don't `sync` here, because the `or` case could be otherwise perfectly well-formed,
                        // and it would be more useful to get diagnostics on its body.
                        // the parser is context-free, and the `or` body could just as easily be a statement,
                        // so the fact that the `or` got skipped won't cause any cascading errors.
                        // (in fact, `sync`ing could CAUSE cascading errors, since it might skip to a declaration
                        // within the `or`-case body, leaving a trailing `}`!)
                    }
                }
            })
            .inspect_always(|x| pop_parse_call!(self, "or_statement", x))
    }

    /// `loop_block -> ( scope_label )? loop_block1`
    pub fn loop_block(&mut self) -> Option<Result<ast::LoopBlock<()>>> {
        push_parse_call!(self, "loop_block");
        // this may consume the label if there's no block...
        match self.scope_label().transpose() {
            Ok(lbl) => match (lbl, self.loop_block1()) {
                // no label: success is up to the loop.
                (None, block) => block,

                // labelled loop: supported language feature.
                (lbl @ Some(_), Some(block)) => Some(block.map(|mut block| {
                    block.label = lbl;
                    block
                })),

                // loopless label: not a supported feature. should use `cord` for this behavior.
                (Some(_), None) => Some(Err(CheckDiagnostics)),
            },

            // invalid label
            Err(e) => Some(Err(e)),
        }
        .inspect_always(|x| pop_parse_call!(self, "loop_block", x))
    }

    /// `label -> "." IDENTIFIER`
    pub fn label(&mut self) -> Option<Result<ast::Label<()>>> {
        push_parse_call!(self, "label");
        self.pull_if_exactly(Punctuation::Dot)
            .map(|dot| {
                Ok(ast::Label {
                    dot,
                    name: self.try_pull_eq(TokenKind::Ident)?,
                    id: (),
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "label", x))
    }

    /// `scope_label -> label ":"`
    pub fn scope_label(&mut self) -> Option<Result<ast::ScopeLabel<()>>> {
        push_parse_call!(self, "scope_label");
        self.label()
            .map(|label| {
                Ok(ast::ScopeLabel {
                    label: label?,
                    colon: self.try_pull_exactly(Punctuation::Colon)?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "scope_label", x))
    }

    /// `loop_block1 -> ( "loop" | "cord" | "for" bind_pattern "in" expression | "rep" expression ) block_statement`
    pub fn loop_block1(&mut self) -> Option<Result<ast::LoopBlock<()>>> {
        push_parse_call!(self, "loop_block1");
        self.pull_if_eq(Keyword::Loop)
            .map(|kw| Result::Ok((kw, ast::LoopKind::Loop)))
            .or_else(|| {
                self.pull_if_eq(Keyword::Cord)
                    .map(|kw| Ok((kw, ast::LoopKind::Cord)))
            })
            .or_else(|| {
                self.pull_if_eq(Keyword::For).map(|kw| {
                    Ok((
                        kw,
                        ast::LoopKind::For {
                            bind: self.bind_pattern().ok_or_unexpected(self)?,
                            in_kw: self.try_pull_exactly(Keyword::In)?,
                            iter: self.expression()?,
                        },
                    ))
                })
            })
            .or_else(|| {
                self.pull_if_eq(Keyword::Rep).map(|kw| {
                    Ok((
                        kw,
                        ast::LoopKind::Rep {
                            pred: self.expression()?,
                        },
                    ))
                })
            })
            .map(|res| {
                let (kw, kind) = res?;
                self.block_statement()
                    .ok_or_unexpected(self)
                    .map(|block| ast::LoopBlock {
                        label: None,
                        kw,
                        kind,
                        block,
                    })
            })
            .inspect_always(|x| pop_parse_call!(self, "loop_block1", x))
    }

    /// `fail_statement -> "fail" ( expression )? ";"`
    pub fn fail_statement(&mut self) -> Option<Result<ast::FailStmt<()>>> {
        push_parse_call!(self, "fail_statement");
        self.pull_if_exactly(Keyword::Fail)
            .map(|kw| {
                let semi_upcoming = self.is_next_eq(Punctuation::Semi);
                Ok(ast::FailStmt {
                    kw,
                    value: (!semi_upcoming).then(|| self.expression()).transpose()?,
                    semi: self.try_pull_exactly(Punctuation::Semi)?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "fail_statement", x))
    }

    /// `give_statement -> "give" ( expression )? ";"`
    pub fn give_statement(&mut self) -> Option<Result<ast::GiveStmt<()>>> {
        push_parse_call!(self, "give_statement");
        self.pull_if_exactly(Keyword::Give)
            .map(|kw| {
                let semi_upcoming = self.is_next_eq(Punctuation::Semi);
                Ok(ast::GiveStmt {
                    kw,
                    value: (!semi_upcoming).then(|| self.expression()).transpose()?,
                    semi: self.try_pull_exactly(Punctuation::Semi)?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "give_statement", x))
    }

    /// `emit_statement -> "emit" ( expression )? ";"`
    pub fn emit_statement(&mut self) -> Option<Result<ast::EmitStmt<()>>> {
        push_parse_call!(self, "emit_statement");
        self.pull_if_exactly(Keyword::Emit)
            .map(|kw| {
                let semi_upcoming = self.is_next_eq(Punctuation::Semi);
                Ok(ast::EmitStmt {
                    kw,
                    value: (!semi_upcoming).then(|| self.expression()).transpose()?,
                    semi: self.try_pull_exactly(Punctuation::Semi)?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "emit_statement", x))
    }

    /// `done_statement -> "done" ( label )? ( expression )? ";"`
    pub fn done_statement(&mut self) -> Option<Result<ast::DoneStmt<()>>> {
        push_parse_call!(self, "done_statement");
        self.pull_if_exactly(Keyword::Done)
            .map(|kw| {
                let label = self.label().transpose()?;
                let semi_upcoming = self.is_next_eq(Punctuation::Semi);
                Ok(ast::DoneStmt {
                    kw,
                    label,
                    value: (!semi_upcoming).then(|| self.expression()).transpose()?,
                    semi: self.try_pull_exactly(Punctuation::Semi)?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "done_statement", x))
    }

    /// `skip_statement -> "skip" ( label )? ";"`
    pub fn skip_statement(&mut self) -> Option<Result<ast::SkipStmt<()>>> {
        push_parse_call!(self, "skip_statement");
        self.pull_into()
            .map(|(kw_span, kw)| {
                Ok(ast::SkipStmt {
                    kw,
                    kw_span: kw_span.into(),
                    label: self.label().transpose()?,
                    semi: self.try_pull_exactly(Punctuation::Semi)?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "skip_statement", x))
    }

    /// `block_statement -> "{" ( declaration | statement_expression ";" )* ( statement_expression )? "}"`
    pub fn block_statement(&mut self) -> Option<Result<ast::BlockStmt<()>>> {
        push_parse_call!(self, "block_statement");
        self.pull_if_delim(Bracket::Brace, |parser| {
            let mut body = Vec::new();
            let mut out = None;
            let mut any_errs = false;
            while parser.is_next_not_close() {
                if let Some(decl) = parser.declaration() {
                    if let Ok(decl) = decl {
                        body.push(decl);
                    } else {
                        parser.sync();
                        any_errs = true;
                    }
                } else {
                    if let Ok(expr) = parser.statement_expression() {
                        if let Some(semi) = parser.pull_if_exactly(Punctuation::Semi) {
                            body.push(ast::Decl::Stmt(ast::Stmt::Expr(ast::ExprStmt {
                                expr,
                                semi,
                            })));
                        } else {
                            out = Some(expr);
                            break;
                        }
                    } else {
                        parser.sync();
                        any_errs = true;
                    }
                }
            }
            // convert trailing block statement into block expression
            if out.is_none() {
                out = body
                    .pop_if(|x| {
                        matches!(
                            x,
                            ast::Decl::Stmt(
                                ast::Stmt::Block(_)
                                    | ast::Stmt::If(_)
                                    | ast::Stmt::Loop(_)
                                    | ast::Stmt::Pick(_)
                            )
                        )
                    })
                    .map(|x| {
                        ast::Expr::Block(match x {
                            ast::Decl::Stmt(ast::Stmt::If(x)) => ast::BlockExpr::If(Box::new(x)),
                            ast::Decl::Stmt(ast::Stmt::Pick(x)) => {
                                ast::BlockExpr::Pick(Box::new(x))
                            }
                            ast::Decl::Stmt(ast::Stmt::Loop(x)) => {
                                ast::BlockExpr::Loop(Box::new(x))
                            }
                            ast::Decl::Stmt(ast::Stmt::Block(x)) => ast::BlockExpr::Block(x),
                            _ => unreachable!("guarded by pop_if condition"),
                        })
                    });
            }
            if any_errs {
                Err(CheckDiagnostics)
            } else {
                Ok((body, out))
            }
        })
        .map_inner(|(open, (body, out), close)| ast::BlockStmt {
            open,
            body,
            out: out.map(Box::new),
            close,
        })
        .inspect_always(|x| pop_parse_call!(self, "block_statement", x))
    }

    /// `assign -> expression (
    ///       "="
    ///     | "+="
    ///     | "-="
    ///     | "*="
    ///     | "/="
    ///     | "%="
    ///     | "**="
    ///     | "<<="
    ///     | ">>="
    ///     | "[<<]="
    ///     | "[>>]="
    ///     | "|="
    ///     | "&="
    ///     | "^="
    ///     | "!|="
    ///     | "!&="
    ///     | "!^="
    /// ) expression | expression`
    fn assign(&mut self) -> Result<ast::Expr<()>> {
        push_parse_call!(self, "assign");
        self.expression()
            .and_then(|expr| {
                if let Some((op_span, op)) = self.pull_into_if(|op| {
                    matches!(
                        op,
                        Operator::Assign
                            | Operator::AddAssign
                            | Operator::SubAssign
                            | Operator::MulAssign
                            | Operator::DivAssign
                            | Operator::RemAssign
                            | Operator::PowAssign
                            | Operator::ShlAssign
                            | Operator::ShrAssign
                            | Operator::RotlAssign
                            | Operator::RotrAssign
                            | Operator::OrAssign
                            | Operator::AndAssign
                            | Operator::XorAssign
                            | Operator::NorAssign
                            | Operator::NandAssign
                            | Operator::XnorAssign
                    )
                }) {
                    Ok(ast::Expr::Binary(Box::new(ast::Binary {
                        lhs: expr,
                        op,
                        op_span,
                        rhs: self.expression()?,
                    })))
                } else {
                    Ok(expr)
                }
            })
            .inspect_always(|x| pop_parse_call!(self, "assign", x))
    }

    /// `expression -> block_expression | or`
    pub fn expression(&mut self) -> Result<ast::Expr<()>> {
        push_parse_call!(self, "expression");
        self.block_expression(None)
            .map_inner(ast::Expr::Block)
            .unwrap_or_else(|| self.or())
            .inspect_always(|x| pop_parse_call!(self, "expression", x))
    }

    /// `expression -> if_statement | pick_statement | loop_block | block_statement`
    pub fn block_expression(
        &mut self,
        pick_span: Option<FixedRelSpan<{ Keyword::Pick.as_str() }>>,
    ) -> Option<Result<ast::BlockExpr<()>>> {
        push_parse_call!(self, "block_expression");
        self.if_statement(pick_span)
            .map_inner(|x| ast::BlockExpr::If(Box::new(x)))
            .or_else(|| {
                self.pick_statement()
                    .map_inner(|x| ast::BlockExpr::Pick(Box::new(x)))
            })
            .or_else(|| {
                self.loop_block()
                    .map_inner(|x| ast::BlockExpr::Loop(Box::new(x)))
            })
            .or_else(|| self.block_statement().map_inner(ast::BlockExpr::Block))
            .inspect_always(|x| pop_parse_call!(self, "block_expression", x))
    }

    /// `or -> xor ( ( "|" | "!|" ) xor )*`
    fn or(&mut self) -> Result<ast::Expr<()>> {
        push_parse_call!(self, "or");
        self.xor()
            .and_then(|mut expr| {
                while let Some((op_span, op)) =
                    self.pull_into_if(|kind| matches!(kind, Operator::Or | Operator::Nor))
                {
                    let rhs = self.xor()?;
                    expr = ast::Expr::Binary(Box::new(ast::Binary {
                        lhs: expr,
                        op,
                        op_span,
                        rhs,
                    }));
                }
                Ok(expr)
            })
            .inspect_always(|x| pop_parse_call!(self, "or", x))
    }

    /// `xor -> and ( ( "^" | "!^" ) and )*`
    fn xor(&mut self) -> Result<ast::Expr<()>> {
        push_parse_call!(self, "xor");
        self.and()
            .and_then(|mut expr| {
                while let Some((op_span, op)) =
                    self.pull_into_if(|kind| matches!(kind, Operator::Xor | Operator::Xnor))
                {
                    let rhs = self.and()?;
                    expr = ast::Expr::Binary(Box::new(ast::Binary {
                        lhs: expr,
                        op,
                        op_span,
                        rhs,
                    }));
                }
                Ok(expr)
            })
            .inspect_always(|x| pop_parse_call!(self, "xor", x))
    }

    /// `and -> equality ( ( "&" | "!&" ) equality )*`
    fn and(&mut self) -> Result<ast::Expr<()>> {
        push_parse_call!(self, "and");
        self.equality()
            .and_then(|mut expr| {
                while let Some((op_span, op)) =
                    self.pull_into_if(|kind| matches!(kind, Operator::And | Operator::Nand))
                {
                    let rhs = self.equality()?;
                    expr = ast::Expr::Binary(Box::new(ast::Binary {
                        lhs: expr,
                        op,
                        op_span,
                        rhs,
                    }));
                }
                Ok(expr)
            })
            .inspect_always(|x| pop_parse_call!(self, "and", x))
    }

    /// `equality -> comparison ( ( "!=" | "==" ) comparison )*`
    fn equality(&mut self) -> Result<ast::Expr<()>> {
        push_parse_call!(self, "equality");
        self.comparison()
            .and_then(|mut expr| {
                while let Some((op_span, op)) =
                    self.pull_into_if(|kind| matches!(kind, Operator::Ne | Operator::Eq))
                {
                    let rhs = self.comparison()?;
                    expr = ast::Expr::Binary(Box::new(ast::Binary {
                        lhs: expr,
                        op,
                        op_span,
                        rhs,
                    }));
                }
                Ok(expr)
            })
            .inspect_always(|x| pop_parse_call!(self, "equality", x))
    }

    /// `comparison -> shift ( ( ">" | ">=" | "<" | "<=" ) shift )*`
    fn comparison(&mut self) -> Result<ast::Expr<()>> {
        push_parse_call!(self, "comparison");
        self.shift()
            .and_then(|mut expr| {
                while let Some((op_span, op)) = self.pull_into_if(|kind| {
                    matches!(
                        kind,
                        Operator::Gt | Operator::Ge | Operator::Lt | Operator::Le
                    )
                }) {
                    let rhs = self.shift()?;
                    expr = ast::Expr::Binary(Box::new(ast::Binary {
                        lhs: expr,
                        op,
                        op_span,
                        rhs,
                    }));
                }
                Ok(expr)
            })
            .inspect_always(|x| pop_parse_call!(self, "comparison", x))
    }

    /// `shift -> term ( ( "<<" | ">>" | "[<<]" | "[>>]" ) term )*`
    fn shift(&mut self) -> Result<ast::Expr<()>> {
        push_parse_call!(self, "shift");
        self.term()
            .and_then(|mut expr| {
                while let Some((op_span, op)) = self.pull_into_if(|kind| {
                    matches!(
                        kind,
                        Operator::Shl | Operator::Shr | Operator::Rotl | Operator::Rotr
                    )
                }) {
                    let rhs = self.term()?;
                    expr = ast::Expr::Binary(Box::new(ast::Binary {
                        lhs: expr,
                        op,
                        op_span,
                        rhs,
                    }));
                }
                Ok(expr)
            })
            .inspect_always(|x| pop_parse_call!(self, "shift", x))
    }

    /// `term -> factor ( ( "+" | "-" ) factor )*`
    fn term(&mut self) -> Result<ast::Expr<()>> {
        push_parse_call!(self, "term");
        self.factor()
            .and_then(|mut expr| {
                while let Some((op_span, op)) =
                    self.pull_into_if(|kind| matches!(kind, Operator::Add | Operator::SubNeg))
                {
                    let rhs = self.factor()?;
                    expr = ast::Expr::Binary(Box::new(ast::Binary {
                        lhs: expr,
                        op,
                        op_span,
                        rhs,
                    }));
                }
                Ok(expr)
            })
            .inspect_always(|x| pop_parse_call!(self, "term", x))
    }

    /// `factor -> unary_prefix ( ( "*" | "/" | "%" ) unary_prefix )*`
    fn factor(&mut self) -> Result<ast::Expr<()>> {
        push_parse_call!(self, "factor");
        self.unary_prefix()
            .and_then(|mut expr| {
                while let Some((op_span, op)) = self.pull_into_if(|kind| {
                    matches!(kind, Operator::Mul | Operator::Div | Operator::Rem)
                }) {
                    let rhs = self.unary_prefix()?;
                    expr = ast::Expr::Binary(Box::new(ast::Binary {
                        lhs: expr,
                        op,
                        op_span,
                        rhs,
                    }));
                }
                Ok(expr)
            })
            .inspect_always(|x| pop_parse_call!(self, "factor", x))
    }

    // TBD: what precedence should `@` have?
    /// `unary_prefix -> ( "@" | "!" | "!!" | "-" )* exponent`
    fn unary_prefix(&mut self) -> Result<ast::Expr<()>> {
        use Operator::{Exists, Not, Ref, SubNeg};
        push_parse_call!(self, "unary_prefix");
        if let Some((op_span, op)) = self.pull_into_if(|k| matches!(k, Ref | Not | Exists | SubNeg))
        {
            self.unary_prefix().map(|operand| {
                ast::Expr::Unary(Box::new(ast::Unary {
                    op,
                    op_span,
                    operand,
                    side: OpSide::Prefix,
                }))
            })
        } else {
            self.exponent()
        }
        .inspect_always(|x| pop_parse_call!(self, "unary_prefix", x))
    }

    /// `exponent -> szof ( "**" szof )*`
    fn exponent(&mut self) -> Result<ast::Expr<()>> {
        push_parse_call!(self, "exponent");
        self.szof()
            .and_then(|mut expr| {
                while let Some((op_span, op)) =
                    self.pull_into_if(|kind| matches!(kind, Operator::Pow))
                {
                    let rhs = self.szof()?;
                    expr = ast::Expr::Binary(Box::new(ast::Binary {
                        lhs: expr,
                        op,
                        op_span,
                        rhs,
                    }));
                }
                Ok(expr)
            })
            .inspect_always(|x| pop_parse_call!(self, "exponent", x))
    }

    /// `szof -> ( "szof" )* conversion`
    fn szof(&mut self) -> Result<ast::Expr<()>> {
        use Operator::Szof;
        push_parse_call!(self, "szof");
        if let Some((op_span, op)) = self.pull_into_if(|k| matches!(k, Szof)) {
            self.szof().map(|operand| {
                ast::Expr::Unary(Box::new(ast::Unary {
                    op,
                    op_span,
                    operand,
                    side: OpSide::Prefix,
                }))
            })
        } else {
            self.conversion()
        }
        .inspect_always(|x| pop_parse_call!(self, "szof", x))
    }

    /// `conversion -> unary_postfix ( "-:>" | "=:>" ) type_expression`
    fn conversion(&mut self) -> Result<ast::Expr<()>> {
        push_parse_call!(self, "conversion");
        self.unary_postfix()
            .and_then(|mut expr| {
                if let Some((op_span, op)) = self.pull_into() {
                    expr = ast::Expr::Conversion(Box::new(ast::Conversion {
                        value: expr,
                        op,
                        op_span,
                        target: self.type_expression().ok_or_unexpected(self)?,
                    }));
                }
                Ok(expr)
            })
            .inspect_always(|x| pop_parse_call!(self, "conversion", x))
    }

    /// `unary_postfix -> member_access ( "?" | "++" | "--" )*`
    fn unary_postfix(&mut self) -> Result<ast::Expr<()>> {
        push_parse_call!(self, "unary_postfix");
        self.member_access()
            .map(|mut expr| {
                while let Some((op_span, op)) = self.pull_into_if(|kind| {
                    matches!(kind, Operator::Coalesce | Operator::Incr | Operator::Decr)
                }) {
                    expr = ast::Expr::Unary(Box::new(ast::Unary {
                        op,
                        op_span,
                        operand: expr,
                        side: OpSide::Postfix,
                    }));
                }
                expr
            })
            .inspect_always(|x| pop_parse_call!(self, "unary_postfix", x))
    }

    /// `member_access -> primary ( "." IDENT | "[" expression "]" | "(" ( expression ( "," expression )* ( "," )? )? ")" )*`
    fn member_access(&mut self) -> Result<ast::Expr<()>> {
        push_parse_call!(self, "member_access");
        self.primary()
            .ok_or_else_flat(|| self.unexpected(ExpectedToken::Expr))
            .and_then(|mut expr| {
                Ok(loop {
                    expr = if let Some((op_span, op)) = self.pull_into_if(|op| *op == Operator::Dot)
                    {
                        ast::Expr::Binary(Box::new(ast::Binary {
                            lhs: expr,
                            op,
                            op_span,
                            rhs: ast::Expr::Variable(ast::Variable {
                                path: Some(Vec::new()),
                                ident: self.try_pull_eq(TokenKind::Ident)?,
                                id: (),
                            }),
                        }))
                    } else if let Some((open, index, close)) = self
                        .pull_if_delim(Bracket::Brack, Self::expression)
                        .transpose()?
                    {
                        ast::Expr::Index(Box::new(ast::Subscript {
                            arr: expr,
                            open,
                            index,
                            close,
                        }))
                    } else if let Some((open, args, close)) = self
                        .pull_if_delim(Bracket::Paren, |parser| {
                            parser.pull_terminated(Punctuation::Comma, |parser| {
                                parser.is_next_not_close().then(|| parser.expression())
                            })
                        })
                        .transpose()?
                    {
                        ast::Expr::Call(Box::new(ast::FnCall {
                            fun: expr,
                            open,
                            args,
                            close,
                        }))
                    } else {
                        break expr;
                    };
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "member_access", x))
    }

    /// `primary -> literal | sequence | group | directive | variable`
    fn primary(&mut self) -> Option<Result<ast::Expr<()>>> {
        push_parse_call!(self, "primary");
        self.literal()
            .map_inner(ast::Expr::Literal)
            .or_else(|| {
                self.sequence()
                    .map_inner(|x| ast::Expr::Sequence(Box::new(x)))
            })
            .or_else(|| self.group().map_inner(|x| ast::Expr::Grouping(Box::new(x))))
            .or_else(|| self.directive().map(|x| Ok(ast::Expr::Directive(x))))
            .or_else(|| self.variable().map_inner(ast::Expr::Variable))
            .inspect_always(|x| pop_parse_call!(self, "primary", x))
    }

    /// `directive -> "inpt" | "prnt" | "read" | "wrte" | "new" | "rsz" | "gro" | "del"`
    fn directive(&mut self) -> Option<ast::Directive> {
        push_parse_call!(self, "directive");
        self.pull_into()
            .map(|(kw_span, kw)| ast::Directive { kw, kw_span })
            .inspect_always(|x| pop_parse_call!(self, "directive", x))
    }

    /// `bind_pattern -> IDENTIFIER`
    fn bind_pattern(&mut self) -> Option<ast::BindingPattern<()>> {
        push_parse_call!(self, "bind_pattern");
        self.pull_if_eq(TokenKind::Ident)
            .map(|ident| ast::BindingPattern { ident, id: () })
            .inspect_always(|x| pop_parse_call!(self, "bind_pattern", x))
    }

    /// `variable -> "me" | non_me_variable`
    fn variable(&mut self) -> Option<Result<ast::Variable<()>>> {
        push_parse_call!(self, "variable");
        self.pull_if_eq(Keyword::Me)
            .map(|ident| {
                Ok(ast::Variable {
                    path: None,
                    ident,
                    id: (),
                })
            })
            .or_else(|| self.non_me_variable())
            .inspect_always(|x| pop_parse_call!(self, "variable", x))
    }

    /// `non_me_variable -> ( IDENT "::" )* IDENT`
    fn non_me_variable(&mut self) -> Option<Result<ast::Variable<()>>> {
        push_parse_call!(self, "non_me_variable");
        self.pull_if_eq(TokenKind::Ident)
            .map(|mut ident| {
                let mut path = Vec::new();
                while let Some(sep) = self.pull_if_exactly(Punctuation::PathSep) {
                    path.push(ast::ModPathPart { ident, sep });
                    ident = self.try_pull_eq(TokenKind::Ident)?;
                }
                Ok(ast::Variable {
                    path: Some(path),
                    ident,
                    id: (),
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "non_me_variable", x))
    }

    /// `literal -> "true" | "fals" | "none" | "nevr" | BYTE | ( "-" )? NUM | CHAR | TEXT | MACRO`
    fn literal(&mut self) -> Option<Result<ast::Literal<()>>> {
        push_parse_call!(self, "literal");
        // we are already looking for a literal, not an expression.
        // if we find a `-`, it would be an error anyway.
        let neg = self.pull_if_exactly(Punctuation::SubNeg);
        self.pull_into()
            .map(|(span, mut kind)| {
                if neg.is_some() {
                    if let ast::LiteralKind::Number(slot) = &mut kind {
                        debug_assert_eq!(*slot, None, "should not have been initialized yet");
                        *slot = neg;
                    } else {
                        return Err(self.unexpected(ExpectedToken::Literal));
                    }
                }
                Ok(ast::Literal {
                    kind,
                    span,
                    val: (),
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "literal", x))
    }

    /// `sequence -> "[" ( expression ( "," expression )* ( "," )? )? "]"`
    fn sequence(&mut self) -> Option<Result<ast::Sequence<()>>> {
        push_parse_call!(self, "sequence");
        self.pull_if_delim(Bracket::Brack, |parser| {
            parser.pull_terminated(Punctuation::Comma, |parser| {
                parser.is_next_not_close().then(|| parser.expression())
            })
        })
        .map_inner(|(open, items, close)| ast::Sequence { open, items, close })
        .inspect_always(|x| pop_parse_call!(self, "sequence", x))
    }

    /// `group -> "(" expression ")"`
    fn group(&mut self) -> Option<Result<ast::Grouping<()>>> {
        push_parse_call!(self, "group");
        self.pull_if_delim(Bracket::Paren, Self::expression)
            .map_inner(|(open, expr, close)| ast::Grouping { open, expr, close })
            .inspect_always(|x| pop_parse_call!(self, "group", x))
    }

    /// `type_param -> IDENT`
    fn type_param(&mut self) -> Option<ast::TypeParam<()>> {
        push_parse_call!(self, "type_param");
        self.pull_if_eq(TokenKind::Ident)
            .map(|ident| ast::TypeParam { ident, id: () })
            .inspect_always(|x| pop_parse_call!(self, "type_param", x))
    }

    /// `generic_param -> type_param`
    fn generic_param(&mut self) -> Option<Result<ast::GenericParam<()>>> {
        // TODO: constants
        push_parse_call!(self, "generic_param");
        self.type_param()
            .map(|x| Ok(ast::GenericParam::Type(x)))
            .inspect_always(|x| pop_parse_call!(self, "generic_param", x))
    }

    /// `generic_params -> "<" ( generic_param ( "," generic_param )* ( "," )? )? ">"`
    fn generic_params(&mut self) -> Option<Result<ast::GenericParams<()>>> {
        push_parse_call!(self, "generic_params");
        self.pull_if_delim(Bracket::Angle, |parser| {
            parser.pull_terminated(Punctuation::Comma, |parser| {
                if parser.is_next_not_angle_close() {
                    parser.generic_param()
                } else {
                    None
                }
            })
        })
        .map_inner(|(open, list, close)| ast::GenericParams { open, list, close })
        .inspect_always(|x| pop_parse_call!(self, "generic_params", x))
    }

    /// `generic_args -> "<" ( type_expression ( "," type_expression )* ( "," )? )? ">"`
    fn generic_args(&mut self) -> Option<Result<ast::GenericArgs<()>>> {
        push_parse_call!(self, "generic_args");
        self.pull_if_delim(Bracket::Angle, |parser| {
            parser.pull_terminated(Punctuation::Comma, |parser| {
                parser
                    .is_next_not_angle_close()
                    .then(|| parser.type_expression().ok_or_unexpected(parser))
            })
        })
        .map_inner(|(open, list, close)| ast::GenericArgs { open, list, close })
        .inspect_always(|x| pop_parse_call!(self, "generic_args", x))
    }

    /// `type_expression -> fallible_type`
    fn type_expression(&mut self) -> Option<Result<ast::TypeExpr<()>>> {
        push_parse_call!(self, "type_expression");
        self.fallible_type()
            .inspect_always(|x| pop_parse_call!(self, "type_expression", x))
    }

    /// `fallible_type -> ref_type ( "|" ( "none" | "nevr" | "fail" ) )?`
    fn fallible_type(&mut self) -> Option<Result<ast::TypeExpr<()>>> {
        push_parse_call!(self, "fallible_type");
        self.ref_type()
            .map(|then_ty| {
                let then_ty = then_ty?;
                Ok(if let Some(pipe) = self.pull_if_exactly(Punctuation::Or) {
                    let (ty_span, ty) = self.try_pull_into(ExpectedToken::OrType)?;
                    ast::TypeExpr::Fallible(ast::FallType {
                        then_ty: Box::new(then_ty),
                        pipe,
                        ty,
                        ty_span: ty_span.into(),
                    })
                } else {
                    then_ty
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "fallible_type", x))
    }

    /// `ref_type -> "@" ref_type | assoc_type`
    fn ref_type(&mut self) -> Option<Result<ast::TypeExpr<()>>> {
        push_parse_call!(self, "ref_type");
        self.pull_if_exactly(Punctuation::Ref)
            .map(|sym| {
                self.ref_type().ok_or_unexpected(self).map(|t| {
                    ast::TypeExpr::Ref(ast::RefType {
                        sym,
                        ty: Box::new(t),
                    })
                })
            })
            .or_else(|| self.assoc_type())
            .inspect_always(|x| pop_parse_call!(self, "ref_type", x))
    }

    /// `assoc_type -> ( type_source ( "::" type_instance )? ) | primary_type`
    fn assoc_type(&mut self) -> Option<Result<ast::TypeExpr<()>>> {
        push_parse_call!(self, "assoc_type");
        self.type_source()
            .map(|base| {
                let base = base?;
                // can't chain because both branches need to use `base`
                Ok(
                    if let Some(sep) = self.pull_if_exactly(Punctuation::PathSep) {
                        ast::TypeExpr::Assoc(Box::new(ast::AssocType {
                            base,
                            sep,
                            assoc: self.type_instance().ok_or_unexpected(self)?,
                        }))
                    } else {
                        match base {
                            ast::AssocTypeSource::Simple(name) => {
                                ast::TypeExpr::Instance(ast::TypeInstance {
                                    name,
                                    args: self.generic_args().transpose()?,
                                })
                            }
                            ast::AssocTypeSource::Grouped(group) => {
                                ast::TypeExpr::Group(Box::new(group))
                            }
                        }
                    },
                )
            })
            .or_else(|| self.primary_type())
            .inspect_always(|x| pop_parse_call!(self, "assoc_type", x))
    }

    /// `type_source -> grouped_type | typename`
    fn type_source(&mut self) -> Option<Result<ast::AssocTypeSource<()>>> {
        push_parse_call!(self, "type_source");
        self.grouped_type()
            .map_inner(ast::AssocTypeSource::Grouped)
            .or_else(|| self.typename().map_inner(ast::AssocTypeSource::Simple))
            .inspect_always(|x| pop_parse_call!(self, "type_source", x))
    }

    /// `primary_type -> opaque_type | view_type | fun_type | primitive_type | type_instance`
    fn primary_type(&mut self) -> Option<Result<ast::TypeExpr<()>>> {
        push_parse_call!(self, "primary_type");
        self.opaque_type()
            .map_inner(ast::TypeExpr::Opaque)
            .or_else(|| self.view_type().map_inner(ast::TypeExpr::View))
            .or_else(|| self.fun_type().map_inner(ast::TypeExpr::FunPtr))
            .or_else(|| {
                self.primitive_type()
                    .map(|x| Ok(ast::TypeExpr::Primitive(x)))
            })
            .or_else(|| self.type_instance().map_inner(ast::TypeExpr::Instance))
            .inspect_always(|x| pop_parse_call!(self, "primary_type", x))
    }

    /// `opaque_type -> ":" type_bound`
    fn opaque_type(&mut self) -> Option<Result<ast::OpaqueType<()>>> {
        push_parse_call!(self, "opaque_type");
        self.pull_if_exactly(Punctuation::Colon)
            .map(|colon| {
                Ok(ast::OpaqueType {
                    colon,
                    bound: self.type_bound()?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "opaque_type", x))
    }

    /// `fun_type -> "fun" "(" ( type_expression ( "," type_expression )* ( "," )? )? ")" "->" type_expression`
    fn fun_type(&mut self) -> Option<Result<ast::FunType<()>>> {
        push_parse_call!(self, "fun_type");
        self.pull_if_exactly(Keyword::Fun)
            .map(|kw| {
                let (open, args, close) = self
                    .pull_if_delim(Bracket::Paren, |parser| {
                        parser.pull_terminated(Punctuation::Comma, |parser| {
                            parser
                                .is_next_not_close()
                                .then(|| parser.type_expression().ok_or_unexpected(parser))
                        })
                    })
                    .ok_or_else_flat(|| {
                        self.unexpected(ExpectedToken::Verbatim(TokenKind::Punc(
                            Punctuation::LParen,
                        )))
                    })?;
                Ok(ast::FunType {
                    kw,
                    open,
                    params: args,
                    close,
                    ret: self.fun_ret().transpose()?.map(Box::new),
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "fun_type", x))
    }

    /// `fun_ret -> "->" type_expression`
    fn fun_ret(&mut self) -> Option<Result<ast::FunRet<()>>> {
        push_parse_call!(self, "fun_ret");
        self.pull_if_exactly(Punctuation::Arrow)
            .map(|arrow| {
                Ok(ast::FunRet {
                    arrow,
                    ty: self.type_expression().ok_or_unexpected(self)?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "fun_ret", x))
    }

    /// `grouped_type -> "<" type_expression ">"`
    fn grouped_type(&mut self) -> Option<Result<ast::GroupedType<()>>> {
        push_parse_call!(self, "grouped_type");
        self.pull_if_delim(Bracket::Angle, |parser| {
            parser.type_expression().ok_or_unexpected(parser)
        })
        .map_inner(|(open, inner, close)| ast::GroupedType { open, inner, close })
        .inspect_always(|x| pop_parse_call!(self, "grouped_type", x))
    }

    /// `view_type -> "[" type_expression ( ";" expression )? "]"`
    fn view_type(&mut self) -> Option<Result<ast::ViewType<()>>> {
        push_parse_call!(self, "view_type");
        self.pull_if_delim(Bracket::Brack, |parser| {
            let item = parser.type_expression().ok_or_unexpected(parser)?;
            let count = parser
                .pull_if_exactly(Punctuation::Semi)
                .map(|semi| {
                    Ok(ast::ArrCount {
                        semi,
                        count: parser.expression()?,
                    })
                })
                .transpose()?;
            Ok((item, count))
        })
        .map_inner(|(open, (item, count), close)| ast::ViewType {
            open,
            item: Box::new(item),
            count,
            close,
        })
        .inspect_always(|x| pop_parse_call!(self, "view_type", x))
    }

    /// `primitive_type -> "none" | "nevr" | "fail" | "bool" | "byte" | "uint" | "sint" | "flpt" | "char" | "text"`
    fn primitive_type(&mut self) -> Option<ast::PrimitiveType> {
        push_parse_call!(self, "primitive_type");
        self.pull_into()
            .map(|(span, ty)| ast::PrimitiveType {
                ty,
                span: span.into(),
            })
            .inspect_always(|x| pop_parse_call!(self, "primitive_type", x))
    }

    /// `type_instance -> typename ( generic_args )?`
    fn type_instance(&mut self) -> Option<Result<ast::TypeInstance<()>>> {
        push_parse_call!(self, "type_instance");
        self.typename()
            .map(|name| {
                Ok(ast::TypeInstance {
                    name: name?,
                    args: self.generic_args().transpose()?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "type_instance", x))
    }

    /// `typename -> variable`
    fn typename(&mut self) -> Option<Result<ast::Typename<()>>> {
        push_parse_call!(self, "typename");
        self.variable()
            .inspect_always(|x| pop_parse_call!(self, "typename", x))
    }

    /// `type_bound_clause -> type_expression ":" type_bound`
    fn type_bound_clause(&mut self) -> Option<Result<ast::TypeBoundClause<()>>> {
        push_parse_call!(self, "iff_clause");
        self.type_expression()
            .map(|ty| {
                Ok(ast::TypeBoundClause {
                    ty: ty?,
                    colon: self.try_pull_exactly(Punctuation::Colon)?,
                    bound: self.type_bound()?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "iff_clause", x))
    }

    /// `iff_clause -> "<=>" type_bound_clause ( "," type_bound_clause )* ( "," )?`
    fn iff_clause(&mut self) -> Option<Result<ast::IffClause<()>>> {
        push_parse_call!(self, "iff_clause");
        self.pull_if_exactly(Punctuation::Iff)
            .map(|iff| {
                Ok(ast::IffClause {
                    iff,
                    bounds: match self
                        .pull_terminated(Punctuation::Comma, Self::type_bound_clause)?
                    {
                        v @ [_, ..] => v,
                        [] => return Err(self.unexpected(ExpectedToken::TypeBound)),
                    },
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "iff_clause", x))
    }

    /// `type_bound -> or_bound`
    fn type_bound(&mut self) -> Result<ast::TypeBound<()>> {
        push_parse_call!(self, "type_bound");
        self.or_bound()
            .inspect_always(|x| pop_parse_call!(self, "type_bound", x))
    }

    /// `or_bound -> xor_bound ( "|" xor_bound )*`
    fn or_bound(&mut self) -> Result<ast::TypeBound<()>> {
        push_parse_call!(self, "or_bound");
        self.xor_bound()
            .and_then(|mut bound| {
                while let Some(sep_span) = self.pull_if_eq(Punctuation::Or) {
                    let rhs = self.xor_bound()?;
                    bound = ast::TypeBound::Combo(Box::new(ast::ComboBound {
                        lhs: bound,
                        sep: Combinator::Any,
                        sep_span,
                        rhs,
                    }));
                }
                Ok(bound)
            })
            .inspect_always(|x| pop_parse_call!(self, "or_bound", x))
    }

    /// `xor_bound -> and_bound ( "/" and_bound )*`
    fn xor_bound(&mut self) -> Result<ast::TypeBound<()>> {
        push_parse_call!(self, "xor_bound");
        self.and_bound()
            .and_then(|mut bound| {
                while let Some(sep_span) = self.pull_if_eq(Punctuation::Div) {
                    let rhs = self.and_bound()?;
                    bound = ast::TypeBound::Combo(Box::new(ast::ComboBound {
                        lhs: bound,
                        sep: Combinator::One,
                        sep_span,
                        rhs,
                    }));
                }
                Ok(bound)
            })
            .inspect_always(|x| pop_parse_call!(self, "xor_bound", x))
    }

    /// `and_bound -> not_bound ( "+" not_bound )*`
    fn and_bound(&mut self) -> Result<ast::TypeBound<()>> {
        push_parse_call!(self, "and_bound");
        self.not_bound()
            .and_then(|mut bound| {
                while let Some(sep_span) = self.pull_if_eq(Punctuation::Add) {
                    let rhs = self.not_bound()?;
                    bound = ast::TypeBound::Combo(Box::new(ast::ComboBound {
                        lhs: bound,
                        sep: Combinator::All,
                        sep_span,
                        rhs,
                    }));
                }
                Ok(bound)
            })
            .inspect_always(|x| pop_parse_call!(self, "and_bound", x))
    }

    /// `not_bound -> ( "!" )* primary_bound`
    fn not_bound(&mut self) -> Result<ast::TypeBound<()>> {
        push_parse_call!(self, "not_bound");
        if let Some(sym) = self.pull_if_exactly(Punctuation::Not) {
            self.not_bound()
                .map(|rhs| ast::TypeBound::Not(Box::new(ast::NegativeBound { sym, rhs })))
        } else {
            self.primary_bound()
        }
        .inspect_always(|x| pop_parse_call!(self, "not_bound", x))
    }

    /// `primary_bound -> exact_bound | has_bound | fun_type | satisfies_bound | grouped_bound`
    fn primary_bound(&mut self) -> Result<ast::TypeBound<()>> {
        push_parse_call!(self, "primary_bound");
        self.exact_bound()
            .map_inner(|x| ast::TypeBound::Exact(Box::new(x)))
            .or_else(|| {
                self.has_bound()
                    .map_inner(|x| ast::TypeBound::Has(Box::new(x)))
            })
            .or_else(|| {
                self.fun_type()
                    .map_inner(|x| ast::TypeBound::Shape(Box::new(x)))
            })
            .or_else(|| {
                self.satisfies_bound()
                    .map_inner(|x| ast::TypeBound::Satisfies(Box::new(x)))
            })
            .or_else(|| {
                self.grouped_bound()
                    .map_inner(|x| ast::TypeBound::Group(Box::new(x)))
            })
            .ok_or_else_flat(|| self.unexpected(ExpectedToken::TypeBound))
            .inspect_always(|x| pop_parse_call!(self, "primary_bound", x))
    }

    /// `exact_bound -> "only" type_expression`
    fn exact_bound(&mut self) -> Option<Result<ast::ExactTypeBound<()>>> {
        push_parse_call!(self, "exact_bound");
        self.pull_if_exactly(Keyword::Only)
            .map(|kw| {
                Ok(ast::ExactTypeBound {
                    kw,
                    ty: self.type_expression().ok_or_unexpected(self)?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "exact_bound", x))
    }

    /// `has_bound -> "has" IDENTIFIER ( colon_bound )?`
    fn has_bound(&mut self) -> Option<Result<ast::MemberBound<()>>> {
        push_parse_call!(self, "has_bound");
        self.pull_if_exactly(Keyword::Has)
            .map(|kw| {
                Ok(ast::MemberBound {
                    kw,
                    member: self.try_pull_eq(TokenKind::Ident)?,
                    req: self.colon_bound().transpose()?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "has_bound", x))
    }

    /// `colon_bound -> ":" type_bound`
    fn colon_bound(&mut self) -> Option<Result<ast::ColonBound<()>>> {
        push_parse_call!(self, "colon_bound");
        self.pull_if_exactly(Punctuation::Colon)
            .map(|colon| {
                Ok(ast::ColonBound {
                    colon,
                    bound: self.type_bound()?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "colon_bound", x))
    }

    /// `satisfies_bound -> "for" IDENTIFIER ":" expression`
    fn satisfies_bound(&mut self) -> Option<Result<ast::ExprBound<()>>> {
        push_parse_call!(self, "satisfies_bound");
        self.pull_if_exactly(Keyword::For)
            .map(|kw| {
                Ok(ast::ExprBound {
                    kw,
                    name: self.try_pull_eq(TokenKind::Ident)?,
                    id: (),
                    colon: self.try_pull_exactly(Punctuation::Colon)?,
                    expr: self.expression()?,
                })
            })
            .inspect_always(|x| pop_parse_call!(self, "satisfies_bound", x))
    }

    /// `grouped_bound -> "(" type_bound ")"`
    fn grouped_bound(&mut self) -> Option<Result<ast::GroupedBound<()>>> {
        push_parse_call!(self, "grouped_bound");
        self.pull_if_delim(Bracket::Paren, Self::type_bound)
            .map_inner(|(open, inner, close)| ast::GroupedBound { open, inner, close })
            .inspect_always(|x| pop_parse_call!(self, "grouped_bound", x))
    }
}
