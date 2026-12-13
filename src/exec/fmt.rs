#![deny(
    clippy::rest_pat_in_fully_bound_structs,
    clippy::rest_pattern_accessible_field,
    unused_variables,
    clippy::todo,
    reason = "need to be aware of when the structure changes so its formatting can update"
)]
#![deny(unused_must_use, reason = "don't miss formatter errors")]

use super::{
    EnvId, Value, View,
    mir::{self, DefaultVar},
};
use crate::{
    SYNTAX_STYLE_ANSI,
    exec::{
        EnvOffset, FunId, LblId,
        builtin_op::{BuiltinConversion, ErrorHandle, TransmuteTarget},
    },
    highlight::{
        style::StyleWrapper as _,
        syntax::{GetSyntax as _, Syntax},
        write_highlight,
    },
    lex::{
        symbols::{BYTE_SUFFIX, SIGNED_SUFFIX, UNSIGNED_SUFFIX},
        token::{TokenEq, keyword::Keyword, punc::Punctuation},
    },
    types::{byte, fail, flpt, none, sint, text, uint},
};
use std::fmt::{self, Write};

pub mod helpers {
    use super::*;

    /// [`std::fmt::PadAdapter`] is private :c
    pub struct Indented<'buf> {
        buf: &'buf mut (dyn 'buf + fmt::Write),
        on_newline: bool,
    }

    impl<'buf> Indented<'buf> {
        pub const INDENT: &str = "  ";

        fn wrap<'slot, 'fmt>(
            f: &'fmt mut fmt::Formatter<'_>,
            slot: &'slot mut Option<Self>,
        ) -> fmt::Formatter<'slot>
        where
            'fmt: 'buf + 'slot,
        {
            fmt::FormattingOptions::new()
                .alternate(f.alternate()) // <- the only option that's important in this situation
                .create_formatter(slot.insert(Self {
                    buf: f,
                    on_newline: true,
                }))
        }
    }

    impl Write for Indented<'_> {
        // while this function looks exactly identical to the one in the standard library,
        // I actually wrote it BEFORE checking the implementation and I just happened to "convergent evolution" the same definition.
        fn write_str(&mut self, s: &str) -> fmt::Result {
            for line in s.split_inclusive('\n') {
                if self.on_newline {
                    self.buf.write_str(Self::INDENT)?;
                }
                self.on_newline = line.ends_with('\n');
                self.buf.write_str(line)?;
            }
            Ok(())
        }

        // this one I wrote after finding the implementation, and it's basically copy-pasted
        fn write_char(&mut self, c: char) -> fmt::Result {
            if self.on_newline {
                self.buf.write_str(Self::INDENT)?;
            }
            self.on_newline = c == '\n';
            self.buf.write_char(c)
        }
    }

    pub struct MirBlock<'fmt, 'buf> {
        f: &'fmt mut fmt::Formatter<'buf>,
        res: fmt::Result,
        has_prev: bool,
    }

    impl<'fmt, 'buf> MirBlock<'fmt, 'buf> {
        pub fn new(f: &'fmt mut fmt::Formatter<'buf>) -> Self {
            Self {
                res: f.write_str("{"),
                f,
                has_prev: false,
            }
        }

        pub fn finish(&mut self) -> fmt::Result {
            self.res?;
            self.f.write_str("}")
        }

        pub fn entry_with<F>(&mut self, fun: F) -> &mut Self
        where
            F: FnOnce(&mut fmt::Formatter<'_>) -> fmt::Result,
        {
            self.res = self.res.and_then(|()| {
                if self.f.alternate() {
                    if !self.has_prev {
                        self.f.write_str("\n")?;
                    }
                    let mut slot = None;
                    let mut writer = Indented::wrap(self.f, &mut slot);
                    fun(&mut writer)?;
                    self.f.write_str("\n")
                } else {
                    if self.has_prev {
                        self.f.write_str(" ")?;
                    }
                    fun(&mut *self.f)
                }
            });
            self.has_prev = true;
            self
        }

        pub fn entry<D>(&mut self, item: &D) -> &mut Self
        where
            D: ?Sized + MirDisplay,
        {
            self.entry_with(move |f| item.fmt(f))
        }

        pub fn entries<D, I>(&mut self, items: I) -> &mut Self
        where
            D: MirDisplay,
            I: IntoIterator<Item = D>,
        {
            for item in items {
                self.entry(&item);
            }
            self
        }
    }
}
use helpers::*;

pub trait MirDisplay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result;
}

impl<T: ?Sized + MirDisplay> MirDisplay for &T {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (*self).fmt(f)
    }
}

#[derive(Clone, Copy)]
pub struct DisplayMir<'mir, T: ?Sized>(pub &'mir T);

impl<T: ?Sized + MirDisplay> fmt::Display for DisplayMir<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl MirDisplay for mir::Program {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut has_prev = false;
        let Self { funs, stmts } = self;
        for stmt in stmts {
            if has_prev {
                writeln!(f)?;
            } else {
                has_prev = true;
            }
            stmt.fmt(f)?;
        }
        for (id, fun) in funs {
            if has_prev {
                writeln!(f)?;
                writeln!(f)?;
            } else {
                has_prev = true;
            }
            (Some(*id), fun).fmt(f)?;
        }
        Ok(())
    }
}

impl MirDisplay for (Option<FunId>, &mir::Func) {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (
            id,
            mir::Func {
                #[cfg(feature = "runtime_fun_names")]
                name,
                params,
                body,
            },
        ) = self;
        write!(
            f,
            "{}",
            SYNTAX_STYLE_ANSI.read().keyword.style(Keyword::Fun)
        )?;
        if let Some(id) = id {
            f.write_str(" ")?;
            cfg_select! {
                feature = "runtime_fun_names" => {
                    write!(f, "{}{{", SYNTAX_STYLE_ANSI.read().callable.style(name))?;
                    id.fmt(f)?;
                    f.write_char('}')?;
                }
                _ => id.fmt(f)?,
            }
        }
        f.write_str("(")?;
        let mut has_prev = false;
        for param in params {
            if has_prev {
                f.write_str(", ")?;
            } else {
                has_prev = true;
            }
            param.fmt(f)?;
        }
        write!(
            f,
            ") -> {} ",
            SYNTAX_STYLE_ANSI.read().typename.style("__auto__")
        )?;
        body.fmt(f)
    }
}

impl MirDisplay for mir::Stmt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Expr(x) => {
                x.fmt(f)?;
                f.write_char(';')
            }
            Self::Loop(x) => x.fmt(f),
            Self::Dfer(x) => x.fmt(f),
            Self::Branch(x) => x.fmt(f),
            Self::Give(x) => x.fmt(f),
            Self::Fail(x) => x.fmt(f),
            Self::Skip(x) => x.fmt(f),
            Self::Done(x) => x.fmt(f),
        }
    }
}

impl MirDisplay for mir::Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Literal(x) => x.fmt(f),
            Self::Access(x) => x.fmt(f),
            Self::Operation(x) => x.fmt(f),
            Self::Block(x) => x.fmt(f),
        }
    }
}

impl MirDisplay for View {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { start, count } = self;
        write!(f, "[")?;
        start.fmt(f)?;
        f.write_str("; ")?;
        count.fmt(f)?;
        f.write_str("]")
    }
}

impl MirDisplay for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => ().fmt(f),
            Self::Fail(x) => x.fmt(f),
            Self::Bool(x) => x.fmt(f),
            Self::Byte(x) => x.fmt(f),
            Self::Uint(x) => x.fmt(f),
            Self::Sint(x) => x.fmt(f),
            Self::Flpt(x) => x.fmt(f),
            Self::Char(x) => x.fmt(f),
            Self::Text(x) => x.fmt(f),
            Self::Var(x) => x.fmt(f),
            Self::Func(x) => x.fmt(f),
            Self::View(x) => x.fmt(f),
        }
    }
}

impl MirDisplay for none {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}",
            SYNTAX_STYLE_ANSI
                .read()
                .language_defined
                .style(Keyword::None)
        )
    }
}

impl MirDisplay for fail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}({self})",
            SYNTAX_STYLE_ANSI.read().keyword.style(Keyword::Fail)
        )
    }
}

impl MirDisplay for bool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}",
            SYNTAX_STYLE_ANSI.read().language_defined.style(if *self {
                Keyword::True
            } else {
                Keyword::Fals
            })
        )
    }
}

impl MirDisplay for byte {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let style = SYNTAX_STYLE_ANSI.read().number_literal;
        write!(f, "{}{self}{BYTE_SUFFIX}{}", style.begin(), style.end())
    }
}

impl MirDisplay for uint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let style = SYNTAX_STYLE_ANSI.read().number_literal;
        write!(f, "{}{self}{UNSIGNED_SUFFIX}{}", style.begin(), style.end())
    }
}

impl MirDisplay for sint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let style = SYNTAX_STYLE_ANSI.read().number_literal;
        write!(f, "{}{self}{SIGNED_SUFFIX}{}", style.begin(), style.end())
    }
}

impl MirDisplay for flpt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}",
            SYNTAX_STYLE_ANSI.read().number_literal.style_dbg(self)
        )
    }
}

impl MirDisplay for char {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_highlight(
            std::iter::once((format!("{self:?}").as_str(), Syntax::CharLiteral)),
            f,
            &*SYNTAX_STYLE_ANSI.read(),
        )
    }
}

impl MirDisplay for text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_highlight(
            std::iter::once((format!("{self:?}").as_str(), Syntax::TextLiteral)),
            f,
            &*SYNTAX_STYLE_ANSI.read(),
        )
    }
}

impl MirDisplay for EnvId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", SYNTAX_STYLE_ANSI.read().variable.style_dbg(self))
    }
}

impl MirDisplay for EnvOffset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", SYNTAX_STYLE_ANSI.read().variable.style_dbg(self))
    }
}

impl MirDisplay for FunId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", SYNTAX_STYLE_ANSI.read().callable.style_dbg(self))
    }
}

impl MirDisplay for mir::Operation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { what, args } = self;
        match what {
            mir::Callable::Builtin(op) => {
                enum Arity {
                    Nullary,
                    UnaryPre,
                    UnaryPost,
                    Binary,
                    Subscript,
                    Call,
                }
                let arity = match op {
                    mir::BuiltinOp::Inpt
                    | mir::BuiltinOp::__DbgEnv
                    | mir::BuiltinOp::__DbgStack
                    | mir::BuiltinOp::__DbgHeap
                    | mir::BuiltinOp::__Time => Arity::Nullary,

                    mir::BuiltinOp::Exists
                    | mir::BuiltinOp::Not
                    | mir::BuiltinOp::Neg
                    | mir::BuiltinOp::Ref
                    | mir::BuiltinOp::Szof => Arity::UnaryPre,

                    mir::BuiltinOp::Incr
                    | mir::BuiltinOp::Decr
                    | mir::BuiltinOp::Coalesce
                    | mir::BuiltinOp::Convert(_, _)
                    | mir::BuiltinOp::Transmute(_) => Arity::UnaryPost,

                    mir::BuiltinOp::Assign
                    | mir::BuiltinOp::AndAssign
                    | mir::BuiltinOp::OrAssign
                    | mir::BuiltinOp::XorAssign
                    | mir::BuiltinOp::NandAssign
                    | mir::BuiltinOp::NorAssign
                    | mir::BuiltinOp::XnorAssign
                    | mir::BuiltinOp::AddAssign
                    | mir::BuiltinOp::SubAssign
                    | mir::BuiltinOp::MulAssign
                    | mir::BuiltinOp::PowAssign
                    | mir::BuiltinOp::DivAssign
                    | mir::BuiltinOp::RemAssign
                    | mir::BuiltinOp::ShlAssign
                    | mir::BuiltinOp::ShrAssign
                    | mir::BuiltinOp::RotlAssign
                    | mir::BuiltinOp::RotrAssign
                    | mir::BuiltinOp::And
                    | mir::BuiltinOp::Or
                    | mir::BuiltinOp::Xor
                    | mir::BuiltinOp::Nand
                    | mir::BuiltinOp::Nor
                    | mir::BuiltinOp::Xnor
                    | mir::BuiltinOp::Eq
                    | mir::BuiltinOp::Ne
                    | mir::BuiltinOp::Lt
                    | mir::BuiltinOp::Gt
                    | mir::BuiltinOp::Le
                    | mir::BuiltinOp::Ge
                    | mir::BuiltinOp::Add
                    | mir::BuiltinOp::Sub
                    | mir::BuiltinOp::Mul
                    | mir::BuiltinOp::Div
                    | mir::BuiltinOp::Rem
                    | mir::BuiltinOp::Pow
                    | mir::BuiltinOp::Shl
                    | mir::BuiltinOp::Shr
                    | mir::BuiltinOp::Rotl
                    | mir::BuiltinOp::Rotr => Arity::Binary,

                    mir::BuiltinOp::Index | mir::BuiltinOp::Slice => Arity::Subscript,

                    mir::BuiltinOp::Prnt
                    | mir::BuiltinOp::Read
                    | mir::BuiltinOp::Wrte
                    | mir::BuiltinOp::New
                    | mir::BuiltinOp::Rsz
                    | mir::BuiltinOp::Gro
                    | mir::BuiltinOp::Del
                    | mir::BuiltinOp::Call => Arity::Call,
                };
                let sym = match op {
                    mir::BuiltinOp::Convert(_, _) => Punctuation::Convert.as_str(),
                    mir::BuiltinOp::Transmute(_) => Punctuation::Transmute.as_str(),
                    mir::BuiltinOp::Assign => Punctuation::Assign.as_str(),
                    mir::BuiltinOp::AndAssign => Punctuation::AndAssign.as_str(),
                    mir::BuiltinOp::OrAssign => Punctuation::OrAssign.as_str(),
                    mir::BuiltinOp::XorAssign => Punctuation::XorAssign.as_str(),
                    mir::BuiltinOp::NandAssign => Punctuation::NandAssign.as_str(),
                    mir::BuiltinOp::NorAssign => Punctuation::NorAssign.as_str(),
                    mir::BuiltinOp::XnorAssign => Punctuation::XnorAssign.as_str(),
                    mir::BuiltinOp::AddAssign => Punctuation::AddAssign.as_str(),
                    mir::BuiltinOp::SubAssign => Punctuation::SubAssign.as_str(),
                    mir::BuiltinOp::MulAssign => Punctuation::MulAssign.as_str(),
                    mir::BuiltinOp::PowAssign => Punctuation::PowAssign.as_str(),
                    mir::BuiltinOp::DivAssign => Punctuation::DivAssign.as_str(),
                    mir::BuiltinOp::RemAssign => Punctuation::RemAssign.as_str(),
                    mir::BuiltinOp::ShlAssign => Punctuation::ShlAssign.as_str(),
                    mir::BuiltinOp::ShrAssign => Punctuation::ShrAssign.as_str(),
                    mir::BuiltinOp::RotlAssign => Punctuation::RotlAssign.as_str(),
                    mir::BuiltinOp::RotrAssign => Punctuation::RotrAssign.as_str(),
                    mir::BuiltinOp::Inpt => Keyword::Inpt.as_str(),
                    mir::BuiltinOp::Prnt => Keyword::Prnt.as_str(),
                    mir::BuiltinOp::Read => Keyword::Read.as_str(),
                    mir::BuiltinOp::Wrte => Keyword::Wrte.as_str(),
                    mir::BuiltinOp::New => Keyword::New.as_str(),
                    mir::BuiltinOp::Rsz => Keyword::Rsz.as_str(),
                    mir::BuiltinOp::Gro => Keyword::Gro.as_str(),
                    mir::BuiltinOp::Del => Keyword::Del.as_str(),
                    mir::BuiltinOp::Exists => Punctuation::Exists.as_str(),
                    mir::BuiltinOp::Szof => Keyword::Szof.as_str(),
                    mir::BuiltinOp::Index | mir::BuiltinOp::Slice => "",
                    mir::BuiltinOp::Incr => Punctuation::Incr.as_str(),
                    mir::BuiltinOp::Decr => Punctuation::Decr.as_str(),
                    mir::BuiltinOp::Coalesce => Punctuation::Coalesce.as_str(),
                    mir::BuiltinOp::Not => Punctuation::Not.as_str(),
                    mir::BuiltinOp::And => Punctuation::And.as_str(),
                    mir::BuiltinOp::Or => Punctuation::Or.as_str(),
                    mir::BuiltinOp::Xor => Punctuation::Xor.as_str(),
                    mir::BuiltinOp::Nand => Punctuation::Nand.as_str(),
                    mir::BuiltinOp::Nor => Punctuation::Nor.as_str(),
                    mir::BuiltinOp::Xnor => Punctuation::Xnor.as_str(),
                    mir::BuiltinOp::Eq => Punctuation::Eq.as_str(),
                    mir::BuiltinOp::Ne => Punctuation::Ne.as_str(),
                    mir::BuiltinOp::Lt => Punctuation::Lt.as_str(),
                    mir::BuiltinOp::Gt => Punctuation::Gt.as_str(),
                    mir::BuiltinOp::Le => Punctuation::Le.as_str(),
                    mir::BuiltinOp::Ge => Punctuation::Ge.as_str(),
                    mir::BuiltinOp::Add => Punctuation::Add.as_str(),
                    mir::BuiltinOp::Neg | mir::BuiltinOp::Sub => Punctuation::SubNeg.as_str(),
                    mir::BuiltinOp::Mul => Punctuation::Mul.as_str(),
                    mir::BuiltinOp::Div => Punctuation::Div.as_str(),
                    mir::BuiltinOp::Rem => Punctuation::Rem.as_str(),
                    mir::BuiltinOp::Pow => Punctuation::Pow.as_str(),
                    mir::BuiltinOp::Shl => Punctuation::Shl.as_str(),
                    mir::BuiltinOp::Shr => Punctuation::Shr.as_str(),
                    mir::BuiltinOp::Rotl => Punctuation::Rotl.as_str(),
                    mir::BuiltinOp::Rotr => Punctuation::Rotr.as_str(),
                    mir::BuiltinOp::Call => "__call",
                    mir::BuiltinOp::Ref => Punctuation::Ref.as_str(),
                    mir::BuiltinOp::__DbgEnv => "__dbg_env",
                    mir::BuiltinOp::__DbgStack => "__dbg_stack",
                    mir::BuiltinOp::__DbgHeap => "__dbg_heap",
                    mir::BuiltinOp::__Time => "__time",
                };
                let sym_syn = 'syn: {
                    match op {
                        mir::BuiltinOp::__DbgEnv
                        | mir::BuiltinOp::__DbgStack
                        | mir::BuiltinOp::__DbgHeap
                        | mir::BuiltinOp::__Time
                        | mir::BuiltinOp::Call => break 'syn Syntax::LanguageDefined,

                        mir::BuiltinOp::Convert(_, _) => TokenEq::Punctuation(Punctuation::Convert),
                        mir::BuiltinOp::Transmute(_) => {
                            TokenEq::Punctuation(Punctuation::Transmute)
                        }
                        mir::BuiltinOp::Assign => TokenEq::Punctuation(Punctuation::Assign),
                        mir::BuiltinOp::AndAssign => TokenEq::Punctuation(Punctuation::AndAssign),
                        mir::BuiltinOp::OrAssign => TokenEq::Punctuation(Punctuation::OrAssign),
                        mir::BuiltinOp::XorAssign => TokenEq::Punctuation(Punctuation::XorAssign),
                        mir::BuiltinOp::NandAssign => TokenEq::Punctuation(Punctuation::NandAssign),
                        mir::BuiltinOp::NorAssign => TokenEq::Punctuation(Punctuation::NorAssign),
                        mir::BuiltinOp::XnorAssign => TokenEq::Punctuation(Punctuation::XnorAssign),
                        mir::BuiltinOp::AddAssign => TokenEq::Punctuation(Punctuation::AddAssign),
                        mir::BuiltinOp::SubAssign => TokenEq::Punctuation(Punctuation::SubAssign),
                        mir::BuiltinOp::MulAssign => TokenEq::Punctuation(Punctuation::MulAssign),
                        mir::BuiltinOp::PowAssign => TokenEq::Punctuation(Punctuation::PowAssign),
                        mir::BuiltinOp::DivAssign => TokenEq::Punctuation(Punctuation::DivAssign),
                        mir::BuiltinOp::RemAssign => TokenEq::Punctuation(Punctuation::RemAssign),
                        mir::BuiltinOp::ShlAssign => TokenEq::Punctuation(Punctuation::ShlAssign),
                        mir::BuiltinOp::ShrAssign => TokenEq::Punctuation(Punctuation::ShrAssign),
                        mir::BuiltinOp::RotlAssign => TokenEq::Punctuation(Punctuation::RotlAssign),
                        mir::BuiltinOp::RotrAssign => TokenEq::Punctuation(Punctuation::RotrAssign),
                        mir::BuiltinOp::Inpt => TokenEq::Keyword(Keyword::Inpt),
                        mir::BuiltinOp::Prnt => TokenEq::Keyword(Keyword::Prnt),
                        mir::BuiltinOp::Read => TokenEq::Keyword(Keyword::Read),
                        mir::BuiltinOp::Wrte => TokenEq::Keyword(Keyword::Wrte),
                        mir::BuiltinOp::New => TokenEq::Keyword(Keyword::New),
                        mir::BuiltinOp::Rsz => TokenEq::Keyword(Keyword::Rsz),
                        mir::BuiltinOp::Gro => TokenEq::Keyword(Keyword::Gro),
                        mir::BuiltinOp::Del => TokenEq::Keyword(Keyword::Del),
                        mir::BuiltinOp::Szof => TokenEq::Keyword(Keyword::Szof),
                        mir::BuiltinOp::Exists => TokenEq::Punctuation(Punctuation::Exists),
                        mir::BuiltinOp::Index | mir::BuiltinOp::Slice => {
                            break 'syn Default::default();
                        }
                        mir::BuiltinOp::Incr => TokenEq::Punctuation(Punctuation::Incr),
                        mir::BuiltinOp::Decr => TokenEq::Punctuation(Punctuation::Decr),
                        mir::BuiltinOp::Coalesce => TokenEq::Punctuation(Punctuation::Coalesce),
                        mir::BuiltinOp::Not => TokenEq::Punctuation(Punctuation::Not),
                        mir::BuiltinOp::And => TokenEq::Punctuation(Punctuation::And),
                        mir::BuiltinOp::Or => TokenEq::Punctuation(Punctuation::Or),
                        mir::BuiltinOp::Xor => TokenEq::Punctuation(Punctuation::Xor),
                        mir::BuiltinOp::Nand => TokenEq::Punctuation(Punctuation::Nand),
                        mir::BuiltinOp::Nor => TokenEq::Punctuation(Punctuation::Nor),
                        mir::BuiltinOp::Xnor => TokenEq::Punctuation(Punctuation::Xnor),
                        mir::BuiltinOp::Eq => TokenEq::Punctuation(Punctuation::Eq),
                        mir::BuiltinOp::Ne => TokenEq::Punctuation(Punctuation::Ne),
                        mir::BuiltinOp::Lt => TokenEq::Punctuation(Punctuation::Lt),
                        mir::BuiltinOp::Gt => TokenEq::Punctuation(Punctuation::Gt),
                        mir::BuiltinOp::Le => TokenEq::Punctuation(Punctuation::Le),
                        mir::BuiltinOp::Ge => TokenEq::Punctuation(Punctuation::Ge),
                        mir::BuiltinOp::Add => TokenEq::Punctuation(Punctuation::Add),
                        mir::BuiltinOp::Sub | mir::BuiltinOp::Neg => {
                            TokenEq::Punctuation(Punctuation::SubNeg)
                        }
                        mir::BuiltinOp::Mul => TokenEq::Punctuation(Punctuation::Mul),
                        mir::BuiltinOp::Div => TokenEq::Punctuation(Punctuation::Div),
                        mir::BuiltinOp::Rem => TokenEq::Punctuation(Punctuation::Rem),
                        mir::BuiltinOp::Pow => TokenEq::Punctuation(Punctuation::Pow),
                        mir::BuiltinOp::Shl => TokenEq::Punctuation(Punctuation::Shl),
                        mir::BuiltinOp::Shr => TokenEq::Punctuation(Punctuation::Shr),
                        mir::BuiltinOp::Rotl => TokenEq::Punctuation(Punctuation::Rotl),
                        mir::BuiltinOp::Rotr => TokenEq::Punctuation(Punctuation::Rotr),
                        mir::BuiltinOp::Ref => TokenEq::Punctuation(Punctuation::Ref),
                    }
                    .syntax()
                };
                let sym_style = &SYNTAX_STYLE_ANSI.read()[sym_syn];
                match arity {
                    Arity::Nullary => {
                        let [] = args else { return Err(fmt::Error) };
                        write!(f, "{}", sym_style.style(sym))
                    }
                    Arity::UnaryPre => {
                        let [x] = args else { return Err(fmt::Error) };
                        write!(f, "{}", sym_style.style(sym))?;
                        f.write_char('(')?;
                        x.fmt(f)?;
                        f.write_char(')')
                    }
                    Arity::UnaryPost => {
                        let [x] = args else { return Err(fmt::Error) };
                        f.write_char('(')?;
                        x.fmt(f)?;
                        f.write_char(')')?;
                        write!(
                            f,
                            "{0}{1}{0}",
                            match op {
                                mir::BuiltinOp::Convert(_, _) | mir::BuiltinOp::Transmute(_) => " ",
                                _ => "",
                            },
                            sym_style.style(sym)
                        )?;
                        match op {
                            mir::BuiltinOp::Convert(target, on_err) => write!(
                                f,
                                "{} {} {}",
                                SYNTAX_STYLE_ANSI.read().typename.style(match target {
                                    BuiltinConversion::Bool => "bool",
                                    BuiltinConversion::Byte => "byte",
                                    BuiltinConversion::Uint => "uint",
                                    BuiltinConversion::Sint => "sint",
                                    BuiltinConversion::Flpt => "flpt",
                                    BuiltinConversion::Char => "char",
                                    BuiltinConversion::Text => "text",
                                }),
                                SYNTAX_STYLE_ANSI.read().keyword.style(Punctuation::Or),
                                SYNTAX_STYLE_ANSI.read().typename.style(match on_err {
                                    ErrorHandle::Empty => "none",
                                    ErrorHandle::Error => "fail",
                                    ErrorHandle::Panic => "nevr",
                                }),
                            ),
                            mir::BuiltinOp::Transmute(target) => {
                                write!(
                                    f,
                                    "{}",
                                    SYNTAX_STYLE_ANSI.read().typename.style(match target {
                                        TransmuteTarget::None => "none",
                                        TransmuteTarget::Fail => "fail",
                                        TransmuteTarget::Bool => "bool",
                                        TransmuteTarget::Byte => "byte",
                                        TransmuteTarget::Uint => "uint",
                                        TransmuteTarget::Sint => "sint",
                                        TransmuteTarget::Flpt => "flpt",
                                        TransmuteTarget::Char => "char",
                                        TransmuteTarget::Text => "text",
                                    }),
                                )
                            }
                            _ => Ok(()),
                        }
                    }
                    Arity::Binary => {
                        let [a, b] = args else { return Err(fmt::Error) };
                        f.write_char('(')?;
                        a.fmt(f)?;
                        f.write_char(')')?;
                        write!(f, " {} ", sym_style.style(sym))?;
                        f.write_char('(')?;
                        b.fmt(f)?;
                        f.write_char(')')
                    }
                    Arity::Subscript => {
                        let [x, i] = args else { return Err(fmt::Error) };
                        x.fmt(f)?;
                        f.write_char('[')?;
                        i.fmt(f)?;
                        f.write_char(']')
                    }
                    Arity::Call => {
                        write!(f, "{}", SYNTAX_STYLE_ANSI.read().keyword.style(sym))?;
                        f.write_char('(')?;
                        let mut has_prev = false;
                        for arg in args {
                            if has_prev {
                                f.write_str(", ")?;
                            } else {
                                has_prev = true;
                            }
                            arg.fmt(f)?;
                        }
                        f.write_char(')')
                    }
                }
            }

            mir::Callable::UserDefined(x) => {
                x.fmt(f)?;
                f.write_char('(')?;
                let mut has_prev = false;
                for arg in args {
                    if has_prev {
                        f.write_str(", ")?;
                    } else {
                        has_prev = true;
                    }
                    arg.fmt(f)?;
                }
                f.write_char(')')
            }
        }
    }
}

impl MirDisplay for mir::BlockExpr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Loop(x) => x.fmt(f),
            Self::Branch(x) => x.fmt(f),
            Self::Block(x) => x.fmt(f),
        }
    }
}

impl MirDisplay for mir::Loop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { label, block } = self;
        if let Some(label) = label {
            label.fmt(f)?;
            f.write_str(": ")?;
        }
        write!(
            f,
            "{} ",
            SYNTAX_STYLE_ANSI.read().flow_keyword.style(Keyword::Loop)
        )?;
        block.fmt(f)
    }
}

impl MirDisplay for LblId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let style = SYNTAX_STYLE_ANSI.read().label;
        write!(f, ".{}label@{:X}{}", style.begin(), self.0, style.end())
    }
}

impl MirDisplay for mir::Block {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { stmts, out } = self;
        let mut f = MirBlock::new(f);
        f.entries(stmts);
        if let Some(out) = out.as_deref() {
            f.entry_with(|f| {
                write!(
                    f,
                    "{} ",
                    SYNTAX_STYLE_ANSI.read().flow_keyword.style("implied-out:")
                )?;
                out.fmt(f)
            });
        }
        f.finish()
    }
}

impl MirDisplay for mir::Dfer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            do_first,
            ret_param,
            on_pop,
        } = self;
        write!(
            f,
            "{}",
            SYNTAX_STYLE_ANSI.read().flow_keyword.style(Keyword::Dfer)
        )?;
        if let Some(ret_param) = ret_param {
            f.write_char('(')?;
            ret_param.fmt(f)?;
            f.write_char(')')?;
        }
        f.write_char(' ')?;
        on_pop.fmt(f)?;
        let mir::Block { stmts, out } = do_first;
        for stmt in stmts {
            f.write_char('\n')?;
            stmt.fmt(f)?;
        }
        if let Some(out) = out.as_deref() {
            out.fmt(f)?;
        }
        Ok(())
    }
}

impl MirDisplay for mir::Branch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cases(x) => x.fmt(f),
            Self::Table(x) => x.fmt(f),
        }
    }
}

impl MirDisplay for mir::Cases {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { cases } = self;
        let mut has_prev = false;
        for case in cases {
            if has_prev {
                write!(
                    f,
                    " {} ",
                    SYNTAX_STYLE_ANSI.read().flow_keyword.style(Keyword::Or)
                )?;
            } else {
                has_prev = true;
            }
            case.fmt(f)?;
        }
        Ok(())
    }
}

impl MirDisplay for mir::Case {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { pred, then } = self;
        write!(
            f,
            "{} ",
            SYNTAX_STYLE_ANSI.read().flow_keyword.style(Keyword::If)
        )?;
        pred.fmt(f)?;
        f.write_char(' ')?;
        then.fmt(f)
    }
}

impl MirDisplay for mir::JumpTable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            expr,
            transformer,
            remap,
            default_param: default_var,
            thens,
        } = self;
        if remap.is_some() {
            write!(
                f,
                "{} (",
                SYNTAX_STYLE_ANSI.read().flow_keyword.style(Keyword::Pick)
            )?;
        }
        write!(
            f,
            "{} ",
            SYNTAX_STYLE_ANSI.read().flow_keyword.style(Keyword::Pick)
        )?;
        match transformer {
            mir::JumpLookup::None => {
                write!(
                    f,
                    "({}(",
                    SYNTAX_STYLE_ANSI.read().keyword.style(Punctuation::Exists)
                )?;
                expr.fmt(f)?;
                write!(
                    f,
                    ")) {} {} {} {}",
                    SYNTAX_STYLE_ANSI.read().keyword.style(Punctuation::Convert),
                    SYNTAX_STYLE_ANSI.read().typename.style(Keyword::Uint),
                    SYNTAX_STYLE_ANSI.read().keyword.style(Punctuation::Or),
                    SYNTAX_STYLE_ANSI.read().typename.style(Keyword::Nevr),
                )?;
            }

            mir::JumpLookup::Bools => {
                f.write_str("(")?;
                expr.fmt(f)?;
                write!(
                    f,
                    ") {} {} {} {}",
                    SYNTAX_STYLE_ANSI.read().keyword.style(Punctuation::Convert),
                    SYNTAX_STYLE_ANSI.read().typename.style(Keyword::Uint),
                    SYNTAX_STYLE_ANSI.read().keyword.style(Punctuation::Or),
                    SYNTAX_STYLE_ANSI.read().typename.style(Keyword::Nevr),
                )?;
            }

            mir::JumpLookup::Bytes(x) => (x, expr).fmt(f)?,
            mir::JumpLookup::Uints(x) => (x, expr).fmt(f)?,
            mir::JumpLookup::Sints(x) => (x, expr).fmt(f)?,
            mir::JumpLookup::Chars(x) => (x, expr).fmt(f)?,

            mir::JumpLookup::Strings(x) => (x, expr).fmt(f)?,
        }
        if let Some(remap) = remap {
            f.write_str(" ")?;
            remap.fmt(f)?;
            f.write_str(")")?;
        }
        f.write_str(" ")?;
        let mut f = MirBlock::new(f);
        let last_idx = thens.len().saturating_sub(1);
        for (i, x) in thens.iter().enumerate() {
            f.entry_with(|f| {
                if matches!(default_var, DefaultVar::NoVar | DefaultVar::Some(_)) && i == last_idx {
                    write!(
                        f,
                        "{}",
                        SYNTAX_STYLE_ANSI.read().flow_keyword.style(Keyword::Or)
                    )?;
                    if let DefaultVar::Some(default_var) = default_var {
                        f.write_str(" ")?;
                        default_var.fmt(f)?;
                    }
                } else {
                    let style = SYNTAX_STYLE_ANSI.read().number_literal;
                    write!(f, "{}{i}{UNSIGNED_SUFFIX}{}", style.begin(), style.end())?;
                }
                write!(f, " {} ", Punctuation::FatArrow)?;
                x.fmt(f)
            });
        }
        f.finish()
    }
}

impl MirDisplay for mir::Give {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { value } = self;
        write!(
            f,
            "{} ",
            SYNTAX_STYLE_ANSI.read().flow_keyword.style(Keyword::Give)
        )?;
        value.fmt(f)?;
        f.write_char(';')
    }
}

impl MirDisplay for mir::Fail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { src: _, value } = self;
        write!(
            f,
            "{} ",
            SYNTAX_STYLE_ANSI.read().flow_keyword.style(Keyword::Fail)
        )?;
        value.fmt(f)?;
        f.write_char(';')
    }
}

impl MirDisplay for mir::Skip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { label } = self;
        write!(
            f,
            "{}",
            SYNTAX_STYLE_ANSI.read().flow_keyword.style(Keyword::Skip)
        )?;
        if let Some(label) = label {
            f.write_char(' ')?;
            label.fmt(f)?;
        }
        f.write_char(';')
    }
}

impl MirDisplay for mir::Done {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { label, value } = self;
        write!(
            f,
            "{} ",
            SYNTAX_STYLE_ANSI.read().flow_keyword.style(Keyword::Done)
        )?;
        if let Some(label) = label {
            label.fmt(f)?;
            f.write_str(" ")?;
        }
        value.fmt(f)?;
        f.write_char(';')
    }
}

impl MirDisplay for ! {
    fn fmt(&self, _f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Err(fmt::Error)
    }
}
