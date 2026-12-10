//! Syntax used for highlighting

use crate::{
    highlight::style::Style,
    lex::token::{IdentCase, Operator, TokenEq, TokenKind, keyword::Keyword, punc::Punctuation},
};

/// Syntactic element category for highlighting
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Syntax {
    /// Any element not described by other syntax categories
    #[default]
    Normal,
    /// Whitespace
    Dimmed,
    /// Comments
    Comment,
    /// Any number literal
    NumberLiteral,
    /// A character literal (excluding escape sequences)
    CharLiteral,
    /// A string literal (excluding escape sequences)
    TextLiteral,
    /// The escape sequence of either a character or string literal
    EscapeSeq,
    /// An ANSI escape sequence in a string literal
    AnsiEscape,
    /// A language-defined constant like `true`/`fals`
    LanguageDefined,
    /// A language-defined variable like `me`
    LanguageVariable,
    /// A jump label
    Label,
    /// A local variable
    Variable,
    /// A static variable
    Uniform,
    /// A structure field
    Field,
    /// A function parameter
    Param,
    /// A value that does not change at runtime
    Constant,
    /// A categorical type discriminant
    Discriminant,
    /// A supertype variant
    Variant,
    /// A function, method, or variable being called
    Callable,
    /// A language keyword that defines items or variables
    Keyword,
    /// A language keyword that resembles assembly labels
    FlowKeyword,
    /// A primitive type name
    Primitive,
    /// A type name
    Typename,
    /// A module/library name
    Modname,
    /// The name of a macro
    MacroName,
    /// The name of a macro parameter
    MacroParam,
    /// A bracket with depth-based coloring (other punctuation handled with [`Self::Normal`])
    Bracket(u8),
    /// Syntax errors
    Invalid,
}

/// A style table for [`Syntax`] elements.
/// `T`: The type used for styling
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct SyntaxStyle<T, A> {
    /// Style for [`Syntax::Normal`]
    pub normal: T,
    /// Style for [`Syntax::Comment`]
    pub comment: T,
    /// Style for [`Syntax::Dimmed`]
    pub dimmed: T,
    /// Style for [`Syntax::NumberLiteral`]
    pub number_literal: T,
    /// Style for [`Syntax::CharLiteral`]
    pub char_literal: T,
    /// Style for [`Syntax::TextLiteral`]
    pub text_literal: T,
    /// Style for [`Syntax::EscapeSeq`]
    pub escape_seq: T,
    /// Style for [`Syntax::AnsiEscape`]
    pub ansi_escape: T,
    /// Style for [`Syntax::LanguageDefined`]
    pub language_defined: T,
    /// Style for [`Syntax::LanguageVariable`]
    pub language_variable: T,
    /// Style for [`Syntax::Label`]
    pub label: T,
    /// Style for [`Syntax::Variable`]
    pub variable: T,
    /// Style for [`Syntax::Uniform`]
    pub uniform: T,
    /// Style for [`Syntax::Field`]
    pub field: T,
    /// Style for [`Syntax::Param`]
    pub param: T,
    /// Style for [`Syntax::Constant`]
    pub constant: T,
    /// Style for [`Syntax::Discriminant`]
    pub discriminant: T,
    /// Style for [`Syntax::Variant`]
    pub variant: T,
    /// Style for [`Syntax::Callable`]
    pub callable: T,
    /// Style for [`Syntax::Keyword`]
    pub keyword: T,
    /// Style for [`Syntax::FlowKeyword`]
    pub flow_keyword: T,
    /// Style for [`Syntax::Primitive`]
    pub primitive: T,
    /// Style for [`Syntax::Typename`]
    pub typename: T,
    /// Style for [`Syntax::Modname`]
    pub modname: T,
    /// Style for [`Syntax::MacroName`]
    pub macro_name: T,
    /// Style for [`Syntax::MacroParam`]
    pub macro_param: T,
    /// Style for [`Syntax::Bracket`]
    /// WARNING: Cannot be empty
    pub bracket: A,
    /// Style for [`Syntax::Invalid`]
    pub invalid: T,
}

impl<T, A> std::ops::Index<Syntax> for SyntaxStyle<T, A>
where
    A: AsRef<[T]>,
{
    type Output = T;

    fn index(&self, index: Syntax) -> &Self::Output {
        match index {
            Syntax::Normal => &self.normal,
            Syntax::Dimmed => &self.dimmed,
            Syntax::Comment => &self.comment,
            Syntax::NumberLiteral => &self.number_literal,
            Syntax::CharLiteral => &self.char_literal,
            Syntax::TextLiteral => &self.text_literal,
            Syntax::EscapeSeq => &self.escape_seq,
            Syntax::AnsiEscape => &self.ansi_escape,
            Syntax::LanguageDefined => &self.language_defined,
            Syntax::LanguageVariable => &self.language_variable,
            Syntax::Label => &self.label,
            Syntax::Variable => &self.variable,
            Syntax::Uniform => &self.uniform,
            Syntax::Field => &self.field,
            Syntax::Param => &self.param,
            Syntax::Constant => &self.constant,
            Syntax::Discriminant => &self.discriminant,
            Syntax::Variant => &self.variant,
            Syntax::Callable => &self.callable,
            Syntax::Keyword => &self.keyword,
            Syntax::FlowKeyword => &self.flow_keyword,
            Syntax::Primitive => &self.primitive,
            Syntax::Typename => &self.typename,
            Syntax::Modname => &self.modname,
            Syntax::MacroName => &self.macro_name,
            Syntax::MacroParam => &self.macro_param,
            Syntax::Bracket(depth) => self
                .bracket
                .as_ref()
                .get(
                    usize::from(depth)
                        .checked_rem(self.bracket.as_ref().len())
                        .expect("BracketPair list should be non-empty"),
                )
                .expect("arr[n % len(arr)] should always be valid"),

            Syntax::Invalid => &self.invalid,
        }
    }
}

impl<const N: usize> SyntaxStyle<Style, [Style; N]> {
    /// Constructs an empty syntax style
    pub const fn new() -> Self {
        Self {
            normal: Style::new(),
            comment: Style::new(),
            dimmed: Style::new(),
            number_literal: Style::new(),
            char_literal: Style::new(),
            text_literal: Style::new(),
            escape_seq: Style::new(),
            ansi_escape: Style::new(),
            language_defined: Style::new(),
            language_variable: Style::new(),
            label: Style::new(),
            variable: Style::new(),
            uniform: Style::new(),
            field: Style::new(),
            param: Style::new(),
            constant: Style::new(),
            discriminant: Style::new(),
            variant: Style::new(),
            callable: Style::new(),
            keyword: Style::new(),
            flow_keyword: Style::new(),
            primitive: Style::new(),
            typename: Style::new(),
            modname: Style::new(),
            macro_name: Style::new(),
            macro_param: Style::new(),
            bracket: [Style::new(); N],
            invalid: Style::new(),
        }
    }
}

impl SyntaxStyle<Style, &[Style]> {
    /// Constructs an empty syntax style
    pub const fn new() -> Self {
        Self {
            normal: Style::new(),
            comment: Style::new(),
            dimmed: Style::new(),
            number_literal: Style::new(),
            char_literal: Style::new(),
            text_literal: Style::new(),
            escape_seq: Style::new(),
            ansi_escape: Style::new(),
            language_defined: Style::new(),
            language_variable: Style::new(),
            label: Style::new(),
            variable: Style::new(),
            uniform: Style::new(),
            field: Style::new(),
            param: Style::new(),
            constant: Style::new(),
            discriminant: Style::new(),
            variant: Style::new(),
            callable: Style::new(),
            keyword: Style::new(),
            flow_keyword: Style::new(),
            primitive: Style::new(),
            typename: Style::new(),
            modname: Style::new(),
            macro_name: Style::new(),
            macro_param: Style::new(),
            bracket: const { &[Style::new()] },
            invalid: Style::new(),
        }
    }
}

pub trait GetSyntax {
    fn syntax(&self) -> Syntax;
}

impl GetSyntax for Operator {
    fn syntax(&self) -> Syntax {
        match self {
            Self::MacroConcat | Self::MacroStringify | Self::MacroConst | Self::Coalesce => {
                Syntax::FlowKeyword
            }

            Self::Exists
            | Self::Convert
            | Self::Transmute
            | Self::Incr
            | Self::Decr
            | Self::Szof => Syntax::Keyword,

            Self::Assign
            | Self::And
            | Self::Or
            | Self::Nand
            | Self::Nor
            | Self::Xor
            | Self::Xnor
            | Self::AndAssign
            | Self::OrAssign
            | Self::XorAssign
            | Self::NandAssign
            | Self::NorAssign
            | Self::XnorAssign
            | Self::Not
            | Self::Add
            | Self::SubNeg
            | Self::Mul
            | Self::Pow
            | Self::Div
            | Self::Rem
            | Self::AddAssign
            | Self::SubAssign
            | Self::MulAssign
            | Self::PowAssign
            | Self::DivAssign
            | Self::RemAssign
            | Self::Shl
            | Self::Shr
            | Self::Rotl
            | Self::Rotr
            | Self::ShlAssign
            | Self::ShrAssign
            | Self::RotlAssign
            | Self::RotrAssign
            | Self::Lt
            | Self::Gt
            | Self::Ne
            | Self::Le
            | Self::Eq
            | Self::Ge
            | Self::Ref
            | Self::Dot => Syntax::Normal,
        }
    }
}

impl GetSyntax for TokenEq {
    fn syntax(&self) -> Syntax {
        if let Some(x) = self.to_operator() {
            x.syntax()
        } else {
            match self {
                Self::Keyword(kw) => match kw {
                    Keyword::True | Keyword::Fals | Keyword::None => Syntax::LanguageDefined,

                    Keyword::Me => Syntax::LanguageVariable,

                    Keyword::If
                    | Keyword::Or
                    | Keyword::Tor
                    | Keyword::Pick
                    | Keyword::Rep
                    | Keyword::For
                    | Keyword::In
                    | Keyword::Loop
                    | Keyword::Cord
                    | Keyword::Dfer
                    | Keyword::Done
                    | Keyword::Skip
                    | Keyword::Redo
                    | Keyword::Give
                    | Keyword::Fail
                    | Keyword::Emit
                    | Keyword::Def
                    | Keyword::Rot => Syntax::FlowKeyword,

                    Keyword::Nevr
                    | Keyword::Bool
                    | Keyword::Byte
                    | Keyword::Uint
                    | Keyword::Sint
                    | Keyword::Flpt
                    | Keyword::Char
                    | Keyword::Text => Syntax::Typename,

                    Keyword::Mod
                    | Keyword::Rec
                    | Keyword::Sup
                    | Keyword::Cat
                    | Keyword::Alt
                    | Keyword::Sub
                    | Keyword::Fun
                    | Keyword::On
                    | Keyword::Let
                    | Keyword::Uni
                    | Keyword::Pvt
                    | Keyword::Has
                    | Keyword::Only
                    | Keyword::Prnt
                    | Keyword::Inpt
                    | Keyword::Read
                    | Keyword::Wrte
                    | Keyword::New
                    | Keyword::Rsz
                    | Keyword::Gro
                    | Keyword::Del => Syntax::Keyword,

                    Keyword::Szof => unreachable!("operator"),
                },

                Self::Punctuation(Punctuation::Iff) => Syntax::Keyword,

                Self::Punctuation(
                    Punctuation::MacroConcat
                    | Punctuation::MacroStringify
                    | Punctuation::MacroConst
                    | Punctuation::Coalesce
                    | Punctuation::Exists
                    | Punctuation::Convert
                    | Punctuation::Transmute
                    | Punctuation::Incr
                    | Punctuation::Decr
                    | Punctuation::Assign
                    | Punctuation::And
                    | Punctuation::Or
                    | Punctuation::Nand
                    | Punctuation::Nor
                    | Punctuation::Xor
                    | Punctuation::Xnor
                    | Punctuation::AndAssign
                    | Punctuation::OrAssign
                    | Punctuation::XorAssign
                    | Punctuation::NandAssign
                    | Punctuation::NorAssign
                    | Punctuation::XnorAssign
                    | Punctuation::Not
                    | Punctuation::Add
                    | Punctuation::SubNeg
                    | Punctuation::Mul
                    | Punctuation::Pow
                    | Punctuation::Div
                    | Punctuation::Rem
                    | Punctuation::AddAssign
                    | Punctuation::SubAssign
                    | Punctuation::MulAssign
                    | Punctuation::PowAssign
                    | Punctuation::DivAssign
                    | Punctuation::RemAssign
                    | Punctuation::Shl
                    | Punctuation::Shr
                    | Punctuation::Rotl
                    | Punctuation::Rotr
                    | Punctuation::ShlAssign
                    | Punctuation::ShrAssign
                    | Punctuation::RotlAssign
                    | Punctuation::RotrAssign
                    | Punctuation::Lt
                    | Punctuation::Gt
                    | Punctuation::Ne
                    | Punctuation::Le
                    | Punctuation::Eq
                    | Punctuation::Ge
                    | Punctuation::Ref
                    | Punctuation::Dot,
                ) => unreachable!("operator"),

                Self::Punctuation(
                    Punctuation::LBrace
                    | Punctuation::RBrace
                    | Punctuation::LParen
                    | Punctuation::RParen
                    | Punctuation::LBrack
                    | Punctuation::RBrack
                    | Punctuation::Comma
                    | Punctuation::Semi
                    | Punctuation::Arrow
                    | Punctuation::FatArrow
                    | Punctuation::SquigArrow
                    | Punctuation::DotDot
                    | Punctuation::Ellipsis
                    | Punctuation::PathSep
                    | Punctuation::ColonEq
                    | Punctuation::Colon,
                ) => Syntax::Normal,
            }
        }
    }
}

impl GetSyntax for (&str, TokenKind) {
    fn syntax(&self) -> Syntax {
        if let Some(x) = self.1.to_token_eq() {
            x.syntax()
        } else {
            match self.1 {
                TokenKind::Invalid => Syntax::Invalid,
                TokenKind::Comment => Syntax::Comment,
                TokenKind::WSpace => Syntax::Dimmed,
                TokenKind::NumberLit => Syntax::NumberLiteral,
                TokenKind::CharLit => Syntax::CharLiteral,
                TokenKind::TextLit => Syntax::TextLiteral,
                TokenKind::Macro => Syntax::MacroName,
                TokenKind::MParam => Syntax::MacroParam,

                TokenKind::Ident => {
                    let case = IdentCase::str_case(self.0).unwrap_or(IdentCase::Other);
                    match case {
                        IdentCase::Pascal => Syntax::Typename,
                        IdentCase::Screaming => Syntax::Constant,
                        IdentCase::Other | IdentCase::Snake | IdentCase::Camel => Syntax::Variable,
                    }
                }

                TokenKind::Keyword(_) | TokenKind::Punc(_) => unreachable!("should be TokenEq"),
            }
        }
    }
}

impl GetSyntax for (&str, Syntax) {
    fn syntax(&self) -> Syntax {
        self.1
    }
}

/// Define a syntax style using JSON-style syntax (without quotes)
macro_rules! syntax_style {
    ($(
        $item:ident:
        // simple
        $({ $($key:ident: $value:expr),* })?
        // bracket
        $([$({ $($brack_key:ident: $brack_value:expr),* }),+])?
    ),*) => {{
        #[allow(unused_imports)]
        use $crate::highlight::style::Color::*;
        let mut style = $crate::highlight::syntax::SyntaxStyle::<$crate::highlight::style::Style, [_; _]>::new();
        $(
            style.$item = (
                // simple
                $(
                    $crate::highlight::style::Style::new()$(.$key($value))*
                )?
                // bracket
                $(const {
                    [$( $crate::highlight::style::Style::new()$(.$brack_key($brack_value))* ),+]
                })?
            );
        )*
        style
    }};
}
pub(crate) use syntax_style;
