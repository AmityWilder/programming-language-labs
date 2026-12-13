//! The representation of the program that will actually be interpreted

pub use super::builtin_op::BuiltinOp;
use crate::{
    error::fail::Failure,
    exec::{
        ControlFlow, EnvOffset, FunId, LblId, Value,
        env::Environment,
        funcs::FuncTable,
        invalid_id,
        serde::{Deserialize, DeserializeExt as _, Serialize},
    },
    lex::{
        symbols::UNSIGNED_SUFFIX,
        token::{keyword::Keyword, punc::Punctuation},
    },
    types::{byte, sint, text, uint},
    util::{InspectNone as _, Utf8Iter},
};
use std::{collections::BTreeSet, range::RangeInclusive};

const STATIC_GUARANTEE: &str = "should be guaranteed by static analysis";

thread_local! {
    /// For debugging
    static DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Program {
    pub funs: FuncTable,
    pub stmts: Box<[Stmt]>,
}

impl Serialize for Program {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        let Self { funs, stmts } = self;
        funs.serialize(stream)?;
        stmts.serialize(stream)
    }
}

impl Deserialize for Program {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(Self {
            funs: stream.deserialize()?,
            stmts: stream.deserialize()?,
        })
    }
}

impl Program {
    pub fn exec(&self, env: &mut Environment) -> Result<(), Failure> {
        for stmt in &self.stmts {
            match stmt.eval(&self.funs, env) {
                ControlFlow::Ok(res) => {
                    if cfg!(debug_assertions) && res != Value::None {
                        println!("warning: non-none output from statement\n output: {res:?}");
                    }
                }
                ControlFlow::Err(e) => return Err(e),

                ControlFlow::Skip { .. } => todo!("error: attempted to `skip` outside of a loop"),
                ControlFlow::Break { .. } => todo!("error: attempted to `done` outside of a loop"),
                ControlFlow::Return { .. } => {
                    todo!("error: attempted to `give` outside of a function")
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Expr(Expr),
    Loop(Loop),
    Dfer(Dfer),
    Branch(Branch),
    Give(Give),
    Fail(Fail),
    Skip(Skip),
    Done(Done),
}

impl Serialize for Stmt {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        (match self {
            Self::Expr(_) => 0u8,
            Self::Loop(_) => 1u8,
            Self::Dfer(_) => 2u8,
            Self::Branch(_) => 3u8,
            Self::Give(_) => 4u8,
            Self::Fail(_) => 5u8,
            Self::Skip(_) => 6u8,
            Self::Done(_) => 7u8,
        })
        .serialize(stream)?;
        match self {
            Self::Expr(x) => x.serialize(stream),
            Self::Loop(x) => x.serialize(stream),
            Self::Dfer(x) => x.serialize(stream),
            Self::Branch(x) => x.serialize(stream),
            Self::Give(x) => x.serialize(stream),
            Self::Fail(x) => x.serialize(stream),
            Self::Skip(x) => x.serialize(stream),
            Self::Done(x) => x.serialize(stream),
        }
    }
}

impl Deserialize for Stmt {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        let x = u8::deserialize(stream)?;
        match x {
            0u8 => stream.deserialize().map(Self::Expr),
            1u8 => stream.deserialize().map(Self::Loop),
            2u8 => stream.deserialize().map(Self::Dfer),
            3u8 => stream.deserialize().map(Self::Branch),
            4u8 => stream.deserialize().map(Self::Give),
            5u8 => stream.deserialize().map(Self::Fail),
            6u8 => stream.deserialize().map(Self::Skip),
            7u8 => stream.deserialize().map(Self::Done),
            _ => Err(std::io::Error::other(format!(
                "unknown variant for Stmt: {x}"
            ))),
        }
    }
}

impl Stmt {
    pub fn eval(&self, funs: &FuncTable, env: &mut Environment) -> ControlFlow<Failure, Value> {
        #[cfg(all(debug_assertions, false))]
        println!("{}:{} {:#}", file!(), line!(), super::fmt::DisplayMir(self));
        match self {
            Self::Expr(x) => x.eval(funs, env),
            Self::Loop(x) => x.eval(funs, env),
            Self::Dfer(x) => x.eval(funs, env),
            Self::Branch(x) => x.eval(funs, env),
            Self::Give(x) => x.eval(funs, env),
            Self::Fail(x) => x.eval(funs, env),
            Self::Skip(x) => x.eval(funs, env),
            Self::Done(x) => x.eval(funs, env),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Literal(Value),
    Access(EnvOffset),
    Operation(Operation),
    Block(Box<BlockExpr>),
}

impl Serialize for Expr {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        (match self {
            Self::Literal(_) => 0u8,
            Self::Access(_) => 1u8,
            Self::Operation(_) => 2u8,
            Self::Block(_) => 3u8,
        })
        .serialize(stream)?;
        match self {
            Self::Literal(x) => x.serialize(stream),
            Self::Access(x) => x.serialize(stream),
            Self::Operation(x) => x.serialize(stream),
            Self::Block(x) => x.serialize(stream),
        }
    }
}

impl Deserialize for Expr {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        let x = u8::deserialize(stream)?;
        match x {
            0u8 => stream.deserialize().map(Self::Literal),
            1u8 => stream.deserialize().map(Self::Access),
            2u8 => stream.deserialize().map(Self::Operation),
            3u8 => stream.deserialize().map(Self::Block),
            _ => Err(std::io::Error::other(format!(
                "unknown variant for Expr: {x}"
            ))),
        }
    }
}

impl Default for Expr {
    fn default() -> Self {
        Self::Literal(Value::None)
    }
}

impl Expr {
    pub fn eval(
        &self,
        funs: &FuncTable,
        env: &mut Environment,
    ) -> ControlFlow<Failure, Value, Value> {
        #[cfg(all(debug_assertions, false))]
        println!("{}:{} Expr::eval({self:?})", file!(), line!());
        if cfg!(all(debug_assertions, false)) {
            for _ in 0..DEPTH.get() {
                print!("  ");
            }
            println!("{}:{} <evaluating: {self:?}>", file!(), line!());
            DEPTH.update(|n| n + 1);
        }
        let res = match self {
            Self::Literal(x) => ControlFlow::Ok(x.clone()),
            Self::Access(x) => ControlFlow::Ok(Value::Var(
                env.rel_to_abs(*x).ok_or(Failure::StackOverflow)?,
            )),
            Self::Operation(x) => x.eval(funs, env),
            Self::Block(x) => x.eval(funs, env),
        };
        if cfg!(all(debug_assertions, false)) {
            DEPTH.update(|n| n - 1);
            for _ in 0..DEPTH.get() {
                print!("  ");
            }
            println!("{}:{}  <result: {res:?}>", file!(), line!());
        }
        res
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Operation {
    pub what: Callable,
    pub args: Box<[Expr]>,
}

impl Serialize for Operation {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        let Self { what, args } = self;
        what.serialize(stream)?;
        args.serialize(stream)
    }
}

impl Deserialize for Operation {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(Self {
            what: stream.deserialize()?,
            args: stream.deserialize()?,
        })
    }
}

impl Operation {
    pub fn eval(&self, funs: &FuncTable, env: &mut Environment) -> ControlFlow<Failure, Value> {
        #[cfg(all(debug_assertions, false))]
        println!("{}:{} {:#}", file!(), line!(), super::fmt::DisplayMir(self));
        self.what.eval(funs, env, &self.args)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Callable {
    Builtin(BuiltinOp),
    UserDefined(FunId),
}

impl Serialize for Callable {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        match self {
            Self::Builtin(_) => 0u8,
            Self::UserDefined(_) => 1u8,
        }
        .serialize(stream)?;
        match self {
            Self::Builtin(x) => x.serialize(stream),
            Self::UserDefined(x) => x.serialize(stream),
        }
    }
}

impl Deserialize for Callable {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        let x = u8::deserialize(stream)?;
        match x {
            0u8 => stream.deserialize().map(Self::Builtin),
            1u8 => stream.deserialize().map(Self::UserDefined),
            _ => Err(std::io::Error::other(format!(
                "unknown variantfor Callable:: {x}"
            ))),
        }
    }
}

impl Callable {
    pub fn eval(
        &self,
        funs: &FuncTable,
        env: &mut Environment,
        args: &[Expr],
    ) -> ControlFlow<Failure, Value> {
        match self {
            Callable::Builtin(op) => op.eval(funs, env, args),
            Callable::UserDefined(id) => funs[*id]
                .eval(
                    #[cfg(feature = "stack_frame_track")]
                    *id,
                    funs,
                    env,
                    args,
                )
                .into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Func {
    #[cfg(feature = "runtime_fun_names")]
    pub name: String,

    pub params: Vec<EnvOffset>,
    pub body: Block,
}

impl Serialize for Func {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        let Self { name, params, body } = self;
        name.serialize(stream)?;
        params.serialize(stream)?;
        body.serialize(stream)
    }
}

impl Deserialize for Func {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(Self {
            name: stream.deserialize()?,
            params: stream.deserialize()?,
            body: stream.deserialize()?,
        })
    }
}

impl Func {
    pub fn eval(
        &self,
        #[cfg(feature = "stack_frame_track")] id: FunId,
        funs: &FuncTable,
        env: &mut Environment,
        args: &[Expr],
    ) -> Result<Value, Failure> {
        #[cfg(all(debug_assertions, false))]
        println!(
            "{}:{} ({:#})({args:?})",
            file!(),
            line!(),
            super::fmt::DisplayMir(&(
                cfg_select! {
                    feature = "stack_frame_track" => Some(id),
                    _ => None,
                },
                self
            ))
        );
        let Self {
            #[cfg(feature = "runtime_fun_names")]
                name: _,
            params,
            body,
        } = self;
        // need to evaluate these before the stack pushes and changes the IDs of their intermediate values
        let args = args
            .iter()
            .map(|arg| arg.eval(funs, env).into_fun_result())
            .collect::<Result<Vec<_>, _>>()?;
        env.with_frame(
            #[cfg(feature = "stack_frame_track")]
            id,
            move |env| {
                for (param, val) in params.iter().copied().zip(args) {
                    env.rel_to_abs(param)
                        .map(|id| env.assign(id, val))
                        .ok_or(Failure::StackOverflow)?;
                }
                body.eval(funs, env).into_fun_result().map(|val| {
                    // copy before it gets popped
                    env.copy_temp(val)
                        .unwrap_or_else(|id| invalid_id!(id, env, self))
                })
            },
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum BlockExpr {
    Loop(Loop),
    Branch(Branch),
    Block(Block),
}

impl Default for BlockExpr {
    fn default() -> Self {
        Self::Block(Block::default())
    }
}

impl Serialize for BlockExpr {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        match self {
            Self::Loop(_) => 0u8,
            Self::Branch(_) => 1u8,
            Self::Block(_) => 2u8,
        }
        .serialize(stream)?;
        match self {
            Self::Loop(x) => x.serialize(stream),
            Self::Branch(x) => x.serialize(stream),
            Self::Block(x) => x.serialize(stream),
        }
    }
}

impl Deserialize for BlockExpr {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        let x = u8::deserialize(stream)?;
        match x {
            0u8 => stream.deserialize().map(Self::Loop),
            1u8 => stream.deserialize().map(Self::Branch),
            2u8 => stream.deserialize().map(Self::Block),
            _ => Err(std::io::Error::other(format!(
                "unknown variant for BlockExpr: {x}"
            ))),
        }
    }
}

impl BlockExpr {
    pub fn eval(&self, funs: &FuncTable, env: &mut Environment) -> ControlFlow<Failure, Value> {
        #[cfg(all(debug_assertions, false))]
        println!("{}:{} {:#}", file!(), line!(), super::fmt::DisplayMir(self));
        match self {
            Self::Loop(x) => x.eval(funs, env),
            Self::Branch(x) => x.eval(funs, env),
            Self::Block(x) => x.eval(funs, env),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Loop {
    pub label: Option<LblId>,
    pub block: Block,
}

impl Serialize for Loop {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        let Self { label, block } = self;
        label.serialize(stream)?;
        block.serialize(stream)
    }
}

impl Deserialize for Loop {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(Self {
            label: stream.deserialize()?,
            block: stream.deserialize()?,
        })
    }
}

impl Loop {
    fn eval(&self, funs: &FuncTable, env: &mut Environment) -> ControlFlow<Failure, Value> {
        #[cfg(all(debug_assertions, false))]
        println!("{}:{} {:#}", file!(), line!(), super::fmt::DisplayMir(self));
        let Self { label, block } = self;
        loop {
            match block.eval(funs, env) {
                ControlFlow::Ok(res) => {
                    if cfg!(debug_assertions) && res != Value::None {
                        println!("warning: non-none loop body\n output: {res:?}");
                    }
                }

                ControlFlow::Skip { label: target } if target.is_none() || target == *label => {
                    // continue the loop; it has already broken out of the remaining lines
                }

                ControlFlow::Break {
                    label: target,
                    value,
                } if target.is_none() || target == *label => {
                    break ControlFlow::Ok(value);
                }

                res => break res,
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Dfer {
    pub ret_param: Option<EnvOffset>,
    pub do_first: Block,
    pub on_pop: Block,
}

impl Serialize for Dfer {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        let Self {
            ret_param,
            do_first,
            on_pop,
        } = self;
        ret_param.serialize(stream)?;
        do_first.serialize(stream)?;
        on_pop.serialize(stream)
    }
}

impl Deserialize for Dfer {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(Self {
            ret_param: stream.deserialize()?,
            do_first: stream.deserialize()?,
            on_pop: stream.deserialize()?,
        })
    }
}

impl Dfer {
    fn eval(&self, funs: &FuncTable, env: &mut Environment) -> ControlFlow<Failure, Value> {
        #[cfg(all(debug_assertions, false))]
        println!("{}:{} {:#}", file!(), line!(), super::fmt::DisplayMir(self));
        let res = self.do_first.eval(funs, env);
        if let Some(id) = self.ret_param {
            let (label, value) = match res {
                ControlFlow::Ok(x) => (ControlFlow::Ok(()), x),
                ControlFlow::Err(e) => (ControlFlow::Err(()), Value::Fail(e)),
                ControlFlow::Skip { label } => (ControlFlow::Skip { label }, Value::None),
                ControlFlow::Break { label, value } => {
                    (ControlFlow::Break { label, value: () }, value)
                }
                ControlFlow::Return(x) => (ControlFlow::Return(()), x),
            };
            env.assign(env.rel_to_abs(id).ok_or(Failure::StackOverflow)?, value);
            let value = self.on_pop.eval(funs, env)?;
            if cfg!(debug_assertions)
                && matches!(label, ControlFlow::Skip { .. })
                && value != Value::None
            {
                println!("warning: non-none dfer result in skip\n output: {value:?}");
            }
            match label {
                ControlFlow::Ok(()) => ControlFlow::Ok(value),
                // failure has been absolved
                ControlFlow::Err(()) => ControlFlow::Ok(Value::None),
                ControlFlow::Skip { label } => ControlFlow::Skip { label },
                ControlFlow::Break { label, value: () } => ControlFlow::Break { label, value },
                ControlFlow::Return(()) => ControlFlow::Return(value),
            }
        } else {
            let on_pop_res = self.on_pop.eval(funs, env)?;
            debug_assert_eq!(
                on_pop_res,
                Value::None,
                "on_pop has a non-none output, but doesn't accept the return as a parameter"
            );
            res
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Branch {
    Cases(Cases),
    Table(JumpTable),
}

impl Serialize for Branch {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        match self {
            Self::Cases(_) => 0u8,
            Self::Table(_) => 1u8,
        }
        .serialize(stream)?;
        match self {
            Self::Cases(x) => x.serialize(stream),
            Self::Table(x) => x.serialize(stream),
        }
    }
}

impl Deserialize for Branch {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        let x = u8::deserialize(stream)?;
        match x {
            0u8 => stream.deserialize().map(Self::Cases),
            1u8 => stream.deserialize().map(Self::Table),
            _ => Err(std::io::Error::other(format!(
                "unknown variant for Branch: {x}"
            ))),
        }
    }
}

impl Branch {
    fn eval(&self, funs: &FuncTable, env: &mut Environment) -> ControlFlow<Failure, Value> {
        #[cfg(all(debug_assertions, false))]
        println!("{}:{} {:#}", file!(), line!(), super::fmt::DisplayMir(self));
        match self {
            Self::Cases(x) => x.eval(funs, env),
            Self::Table(x) => x.eval(funs, env),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cases {
    /// Trailing `or` case should have its predicate be a tautology
    pub cases: Box<[Case]>,
}

impl Serialize for Cases {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        let Self { cases } = self;
        cases.serialize(stream)
    }
}

impl Deserialize for Cases {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(Self {
            cases: stream.deserialize()?,
        })
    }
}

impl Cases {
    fn eval(&self, funs: &FuncTable, env: &mut Environment) -> ControlFlow<Failure, Value> {
        #[cfg(all(debug_assertions, false))]
        println!("{}:{} {:#}", file!(), line!(), super::fmt::DisplayMir(self));
        let Self { cases } = self;
        for Case { pred, then } in cases {
            let pred = pred.eval(funs, env)?;
            match env
                .get_read(pred)
                .unwrap_or_else(|id| invalid_id!(id, env, self))
            {
                Value::Bool(pred) => {
                    if pred {
                        return then.eval(funs, env);
                    }
                }
                actual => panic!("expected bool, found {actual:?}; {STATIC_GUARANTEE}"),
            }
        }
        ControlFlow::Ok(Value::None)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Case {
    /// Promised by static analysis to output a boolean
    pub pred: Expr,
    pub then: Block,
}

impl Serialize for Case {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        let Self { pred, then } = self;
        pred.serialize(stream)?;
        then.serialize(stream)
    }
}

impl Deserialize for Case {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(Self {
            pred: stream.deserialize()?,
            then: stream.deserialize()?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum DefaultVar<T> {
    #[default]
    None,
    NoVar,
    Some(T),
}

impl<T> DefaultVar<T> {
    #[inline]
    pub const fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }
}

impl<T: Serialize> Serialize for DefaultVar<T> {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        match self {
            Self::None => 0u8,
            Self::NoVar => 1u8,
            Self::Some(_) => 2u8,
        }
        .serialize(stream)?;
        match self {
            Self::Some(x) => x.serialize(stream),
            _ => Ok(()),
        }
    }
}

impl<T: Deserialize> Deserialize for DefaultVar<T> {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(match u8::deserialize(stream)? {
            0u8 => Self::None,
            1u8 => Self::NoVar,
            2u8 => Self::Some(stream.deserialize()?),
            x => {
                return Err(std::io::Error::other(format!(
                    "unknown variant for DefaultVar: {x}"
                )));
            }
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct JumpTable {
    pub expr: Expr,
    pub transformer: JumpLookup,
    /// Converts the output of `transformer` to an index in `thens`
    pub remap: Option<JumpRemap>,
    /// If this is [`Some`], the last `then` is assumed to be the default case
    pub default_param: DefaultVar<EnvOffset>,
    pub thens: Box<[BlockExpr]>,
}

impl Serialize for JumpTable {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        let Self {
            expr,
            transformer,
            remap,
            default_param: default_var,
            thens,
        } = self;
        expr.serialize(stream)?;
        transformer.serialize(stream)?;
        remap.serialize(stream)?;
        default_var.serialize(stream)?;
        thens.serialize(stream)
    }
}

impl Deserialize for JumpTable {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(Self {
            expr: stream.deserialize()?,
            transformer: stream.deserialize()?,
            remap: stream.deserialize()?,
            default_param: stream.deserialize()?,
            thens: stream.deserialize()?,
        })
    }
}

impl JumpTable {
    fn eval(&self, funs: &FuncTable, env: &mut Environment) -> ControlFlow<Failure, Value> {
        #[cfg(all(debug_assertions, false))]
        println!("{}:{} {:#}", file!(), line!(), super::fmt::DisplayMir(self));
        let Self {
            expr,
            transformer,
            remap,
            default_param: default_var,
            thens,
        } = self;
        // TODO: assign the default case variable
        let val = expr.eval(funs, env)?;
        let val = env
            .get_read(val)
            .unwrap_or_else(|id| invalid_id!(id, env, self));
        let mut idx = transformer.find(&val);
        if let Some(remap) = remap {
            idx = remap.lookup(idx).unwrap_or_else(|| {
                panic!(
                    "encountered a case not covered by pick arms\
                    \n value: {val:?}\
                    \n  case: {idx}\
                    \n remap: {remap:#?}"
                )
            });
        }
        assert!(
            idx < thens.len(),
            "encountered a case not covered by pick arms; {STATIC_GUARANTEE}\
            \n value: {val:?}\
            \n  case: {idx}\
            \n thens: [{}]",
            thens.iter().fold(&mut String::new(), |acc, x| {
                use std::fmt::Write as _;
                _ = write!(acc, "\n    {x:?}");
                acc
            })
        );
        if let DefaultVar::Some(var) = default_var
            && thens.len().checked_sub(1) == Some(idx)
        {
            env.assign(env.rel_to_abs(*var).ok_or(Failure::StackOverflow)?, val);
        }
        #[expect(clippy::indexing_slicing, reason = "asserted")]
        thens[idx].eval(funs, env)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JumpRemap {
    Linear(Box<[usize]>),
    Clusters(Box<[RangeInclusive<usize>]>),
}

impl Serialize for JumpRemap {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        match self {
            Self::Linear(_) => 0u8,
            Self::Clusters(_) => 1u8,
        }
        .serialize(stream)?;
        match self {
            Self::Linear(x) => x.serialize(stream),
            Self::Clusters(x) => x.serialize(stream),
        }
    }
}

impl Deserialize for JumpRemap {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        let x = u8::deserialize(stream)?;
        match x {
            0u8 => stream.deserialize().map(Self::Linear),
            1u8 => stream.deserialize().map(Self::Clusters),
            _ => Err(std::io::Error::other(format!(
                "unknown variant for JumpRemap: {x}"
            ))),
        }
    }
}

impl JumpRemap {
    /// Inputs should be indices, outputs should be values in `mapping`.
    ///
    /// `mapping` should be ordered and contain no gaps, but may contain duplicates.
    pub fn build<T>(mapping: T) -> Self
    where
        T: Into<Box<[usize]>> + AsRef<[usize]>,
    {
        if let mapping = mapping.as_ref()
            && mapping.as_ref().is_sorted()
        {
            if cfg!(debug_assertions) {
                for i in 0..mapping.iter().copied().max().unwrap_or(0) {
                    debug_assert!(mapping.contains(&i), "mapping should not contain gaps");
                }
            }

            // current implementation swaps inputs and outputs so that inputs perform a binary search
            // where the position of the matching element is the output.
            let mut end = 0;
            Self::Clusters(
                mapping
                    .chunk_by(|a, b| a == b)
                    .map(|chunk| {
                        let start = end;
                        #[expect(
                            clippy::arithmetic_side_effects,
                            reason = "chunk_by should not output empty chunks"
                        )]
                        let n = chunk.len() - 1;
                        #[expect(
                            clippy::arithmetic_side_effects,
                            reason = "`end + n` is at most the number of elements in `mapping`, \
                        which are in memory and thus cannot exceed usize::MAX"
                        )]
                        (end += n);
                        let res = RangeInclusive { start, last: end };
                        // if this overflows, we must be on the final chunk
                        // and there won't be a next one to read this.
                        end = end.wrapping_add(1);
                        res
                    })
                    .collect(),
            )
        } else {
            Self::Linear(mapping.into())
        }
    }

    pub fn lookup(&self, seek: usize) -> Option<usize> {
        match self {
            Self::Linear(btree_map) => btree_map.get(seek).copied(),

            Self::Clusters(mapping) => mapping
                .binary_search_by(|probe| {
                    if probe.contains(&seek) {
                        std::cmp::Ordering::Equal
                    } else {
                        probe.start.cmp(&seek)
                    }
                })
                .inspect_err(|&e| {
                    if let Some(back) = mapping.last() {
                        debug_assert!(e > back.last, "should not contain gaps");
                    }
                })
                .ok(),
        }
    }
}

impl super::fmt::MirDisplay for JumpRemap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use super::fmt::helpers::MirBlock;
        use crate::{
            SYNTAX_STYLE_ANSI, highlight::style::StyleWrapper as _, lex::symbols::UNSIGNED_SUFFIX,
        };

        let mut f = MirBlock::new(f);
        match self {
            Self::Linear(mapping) => {
                for (i, x) in mapping.iter().enumerate() {
                    f.entry_with(|f| {
                        let style = SYNTAX_STYLE_ANSI.read().number_literal;
                        write!(
                            f,
                            "{}{i}{UNSIGNED_SUFFIX}{} {} {{ {}{x}{UNSIGNED_SUFFIX}{} }}",
                            style.begin(),
                            style.end(),
                            Punctuation::FatArrow,
                            style.begin(),
                            style.end()
                        )
                    });
                }
            }

            Self::Clusters(mapping) => {
                for (i, x) in mapping.iter().enumerate() {
                    f.entry_with(|f| {
                        let style = SYNTAX_STYLE_ANSI.read().number_literal;
                        write!(
                            f,
                            "{}{}{UNSIGNED_SUFFIX}{}",
                            style.begin(),
                            x.start,
                            style.end()
                        )?;
                        if x.start != x.last {
                            write!(
                                f,
                                "..={}{}{UNSIGNED_SUFFIX}{}",
                                style.begin(),
                                x.last,
                                style.end()
                            )?;
                        }
                        write!(
                            f,
                            " {} {{ {}{i}{UNSIGNED_SUFFIX}{} }}",
                            Punctuation::FatArrow,
                            style.begin(),
                            style.end()
                        )
                    });
                }
            }
        }
        f.finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cluster<Idx> {
    pub values: RangeInclusive<Idx>,
    pub offset: usize,
}

impl<Idx: Serialize> Serialize for Cluster<Idx> {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        let Self { values, offset } = self;
        values.serialize(stream)?;
        offset.serialize(stream)
    }
}

impl<Idx: Deserialize> Deserialize for Cluster<Idx> {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(Self {
            values: stream.deserialize()?,
            offset: stream.deserialize()?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpClusters<Idx> {
    /// Ranges must be ordered cannot overlap/repeat
    clusters: Vec<Cluster<Idx>>,
    default_offset: usize,
}

impl<Idx: Serialize> Serialize for JumpClusters<Idx> {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        let Self {
            clusters,
            default_offset,
        } = self;
        clusters.serialize(stream)?;
        default_offset.serialize(stream)
    }
}

impl<Idx: Deserialize> Deserialize for JumpClusters<Idx> {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(Self {
            clusters: stream.deserialize()?,
            default_offset: stream.deserialize()?,
        })
    }
}

impl<Idx: std::fmt::Debug + Copy + Ord> JumpClusters<Idx> {
    pub fn new<P, F>(patterns: &[Idx], is_adjacent: P, mut range_len: F) -> Self
    where
        P: FnMut(&Idx, &Idx) -> bool,
        F: FnMut(RangeInclusive<Idx>) -> usize,
    {
        debug_assert!(patterns.is_sorted(), "should be sorted");
        // just confirmed it is sorted, so we only need to check adjacent elements
        debug_assert!(
            patterns.array_windows::<2>().all(|[a, b]| a != b),
            "should not contain duplicates"
        );
        let mut offset: usize = 0;
        Self {
            clusters: patterns
                .chunk_by(is_adjacent)
                .map(|chunk| {
                    // first and last are possibly the same element. this is fine.
                    let (start, last) = chunk
                        .first()
                        .copied()
                        .zip(chunk.last().copied())
                        .expect("chunk_by should not return empty chunks");
                    let values = RangeInclusive { start, last };
                    let res = Cluster { values, offset };
                    offset += range_len(values);
                    res
                })
                .collect(),
            default_offset: offset,
        }
    }
}

impl<Idx: Ord + std::ops::Sub<Output = Idx>> JumpClusters<Idx> {
    fn find(&self, seek: &Idx) -> Option<&Cluster<Idx>> {
        self.clusters
            .binary_search_by(|probe| {
                if probe.values.contains(seek) {
                    std::cmp::Ordering::Equal
                } else {
                    // only need to check one end, it doesn't matter which because we've excluded the range itself
                    probe.values.start.cmp(seek)
                }
            })
            .ok()
            .map(
                #[expect(
                    clippy::indexing_slicing,
                    reason = "binary_search_by should return a valid index on Ok"
                )]
                |idx| &self.clusters[idx],
            )
    }
}

impl<Idx: std::fmt::Display + PartialEq> super::fmt::MirDisplay for (&JumpClusters<Idx>, &Expr) {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use crate::{SYNTAX_STYLE_ANSI, highlight::style::StyleWrapper as _};
        let &(map, expr) = self;
        write!(
            f,
            "({} ",
            SYNTAX_STYLE_ANSI.read().flow_keyword.style(Keyword::Pick)
        )?;
        expr.fmt(f)?;
        f.write_str(" ")?;
        {
            let mut f = super::fmt::helpers::MirBlock::new(f);
            for pattern in &map.clusters {
                f.entry_with(|f| {
                    write!(
                        f,
                        "{}",
                        SYNTAX_STYLE_ANSI
                            .read()
                            .number_literal
                            .style(&pattern.values.start)
                    )?;
                    if pattern.values.start != pattern.values.last {
                        write!(
                            f,
                            "..={}",
                            SYNTAX_STYLE_ANSI
                                .read()
                                .number_literal
                                .style(&pattern.values.last),
                        )?;
                    }
                    f.write_str(" => ")?;
                    write!(
                        f,
                        "{} + ({} - {}) {} {} {} {},",
                        SYNTAX_STYLE_ANSI
                            .read()
                            .number_literal
                            .style(&pattern.offset),
                        SYNTAX_STYLE_ANSI
                            .read()
                            .language_variable
                            .style("__pick_arg__"),
                        SYNTAX_STYLE_ANSI
                            .read()
                            .number_literal
                            .style(&pattern.values.start),
                        SYNTAX_STYLE_ANSI.read().keyword.style(Punctuation::Convert),
                        SYNTAX_STYLE_ANSI.read().typename.style(Keyword::Uint),
                        SYNTAX_STYLE_ANSI.read().keyword.style(Punctuation::Or),
                        SYNTAX_STYLE_ANSI.read().typename.style(Keyword::Nevr),
                    )
                });
            }
            f.finish()?;
        }
        f.write_str(")")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextJumpTable {
    root: TextJumpNode,
}

impl Serialize for TextJumpTable {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        let Self { root } = self;
        root.serialize(stream)
    }
}

impl Deserialize for TextJumpTable {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(Self {
            root: stream.deserialize()?,
        })
    }
}

impl TextJumpTable {
    pub fn new(options: &BTreeSet<text>) -> Self {
        // still sorted and unique
        let options = options.iter().map(text::as_bytes).collect::<Box<_>>();
        let mut children = TextJumpNode::build(&options);
        match &children {
            [] => todo!("error: empty table"),

            [_] => Self {
                root: children.pop().expect("guarded by arm"),
            },

            [..] => Self {
                root: TextJumpNode {
                    shared: Box::default(),
                    endpoint_count: if children.is_empty() {
                        todo!("error: empty table")
                    } else {
                        children.iter().map(|x| x.endpoint_count).sum()
                    },
                    children,
                },
            },
        }
    }

    fn find(&self, seek: &[u8]) -> usize {
        self.root.find(seek).unwrap_or(self.root.endpoint_count)
    }
}

impl super::fmt::MirDisplay for (&TextJumpTable, &Expr) {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use crate::{SYNTAX_STYLE_ANSI, highlight::style::StyleWrapper as _};
        let &(map, expr) = self;
        write!(
            f,
            "{} {{",
            SYNTAX_STYLE_ANSI
                .read()
                .macro_name
                .style("\\__pick_magic__")
        )?;
        expr.fmt(f)?;
        f.write_str("} ")?;
        {
            let mut f = super::fmt::helpers::MirBlock::new(f);
            f.entry_with(|f| {
                write!(
                    f,
                    "{} ({}) ",
                    SYNTAX_STYLE_ANSI.read().flow_keyword.style(Keyword::Pick),
                    SYNTAX_STYLE_ANSI
                        .read()
                        .language_variable
                        .style("__next_chunk__"),
                )?;
                map.fmt(f)
            });
            f.finish()?;
        }
        write!(
            f,
            ") {} {} {} {}",
            SYNTAX_STYLE_ANSI.read().keyword.style(Punctuation::Convert),
            SYNTAX_STYLE_ANSI.read().typename.style(Keyword::Uint),
            SYNTAX_STYLE_ANSI.read().keyword.style(Punctuation::Or),
            SYNTAX_STYLE_ANSI.read().typename.style(Keyword::Nevr),
        )
    }
}

impl super::fmt::MirDisplay for TextJumpTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self { root } = self;
        super::fmt::helpers::MirBlock::new(f)
            .entry_with(|f| root.fmt(0, f))
            .finish()
    }
}

// I'm quite proud of this :>
#[derive(Clone, PartialEq, Eq)]
struct TextJumpNode {
    shared: Box<[u8]>,
    /// Total endpoints reachable through this node
    endpoint_count: usize,
    children: Vec<TextJumpNode>,
}

impl Serialize for TextJumpNode {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        let Self {
            shared,
            endpoint_count: _,
            children,
        } = self;
        shared.len().serialize(stream)?;
        stream.write_all(shared)?;
        children.serialize(stream)
    }
}

impl Deserialize for TextJumpNode {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        let shared = {
            let len = usize::deserialize(stream)?;
            let mut buf = vec![0u8; len];
            stream.read_exact(&mut buf)?;
            buf.into_boxed_slice()
        };
        let children: Vec<Self> = stream.deserialize()?;
        let endpoint_count = if children.is_empty() {
            1
        } else {
            children
                .iter()
                .map(|node| node.endpoint_count)
                .sum::<usize>()
        };
        Ok(Self {
            shared,
            endpoint_count,
            children,
        })
    }
}

impl std::fmt::Debug for TextJumpNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextJumpNode")
            .field(
                "shared",
                cfg_select! {
                    debug_assertions => {
                        &str::from_utf8(&self.shared).expect("should be strings in example")
                    }
                    _ => &self.shared,
                },
            )
            .field("endpoint_count", &self.endpoint_count)
            .field("children", &self.children)
            .finish()
    }
}

impl TextJumpNode {
    fn build(options: &[&[u8]]) -> Vec<Self> {
        options.chunk_by(|a, b| a.first() == b.first()).map(|chunk| {
            // this is Rust's equivalent to a Batscript `cord`
            let shared = 'leaf: {
                if let &[shared] = chunk {
                    break 'leaf shared;
                }

                // find the longest segment shared by every item in the chunk
                let shared = chunk
                    .iter()
                    .copied()
                    .reduce(|acc, x| {
                        let len = std::iter::zip(acc, x).take_while(|(a, b)| a == b).count();
                        #[expect(
                            clippy::indexing_slicing,
                            reason = "`len` is at most the *shorter* item length, thus *either* slice can be indexed with it",
                        )]
                        &acc[..len]
                    })
                    .expect("chunk_by should not output empty chunks");

                debug_assert_ne!(shared, b"", "at least the first character should be shared due to chunk_by");

                let shared_len = shared.len();
                let children = TextJumpNode::build(&chunk.iter()
                    .copied()
                    .map(
                        #[expect(clippy::indexing_slicing, reason = "shared_len is in every item")]
                        |x| &x[shared_len..]
                    )
                    .collect::<Vec<_>>());
                debug_assert!(children.iter().filter(|x| x.shared.is_empty()).count() <= 1, "should have at most 1 child with an empty `shared`");
                debug_assert_ne!(children.len(), 1, "should have either 0 children (leaf) or multiple children (branch)\n children: {children:?}");
                if let [only] = &children && only.shared.is_empty() {
                    debug_assert_eq!(only.children, [], "node with empty distinguisher should not have children");
                    // children.clear();
                }

                if children.is_empty() {
                    // leaf
                    break 'leaf shared;
                }

                let endpoint_count = children.iter().map(|x| x.endpoint_count).sum::<usize>();


                return Self {
                    shared: Box::from(shared),
                    endpoint_count,
                    children,
                };
            };
            Self {
                shared: Box::from(shared),
                endpoint_count: 1, // the node itself is an endpoint
                children: Vec::new(),
            }
        }).collect()
    }

    fn find(&self, seek: &[u8]) -> Option<usize> {
        let rest = seek.strip_prefix(&*self.shared)?;
        let prefix = rest.first();
        #[cfg(all(debug_assertions, false))]
        println!("{}:{} looking for {prefix:?}", file!(), line!());
        if self.children.is_empty() {
            // leaf; if the rest is non-empty then it hasnt matched
            return if prefix.is_none() {
                #[cfg(all(debug_assertions, false))]
                println!("{}:{} reached a leaf", file!(), line!());
                Some(0)
            } else {
                #[cfg(all(debug_assertions, false))]
                println!(
                    "{}:{} no children to search within, but search has some bytes leftover",
                    file!(),
                    line!()
                );
                None
            };
        }
        // children are grouped by at least 1 shared byte
        // separate children have a different shared byte, and are sorted
        let i = self
            .children
            .binary_search_by_key(&rest.first(), |probe| probe.shared.first())
            .ok()?;
        #[expect(
            clippy::indexing_slicing,
            reason = "binary_search_by should return a valid index (so the item should exist) on Ok"
        )]
        let [previous @ .., child] = &self.children[..=i] else {
            unreachable!()
        };
        #[cfg(all(debug_assertions, false))]
        println!("{}:{} candidate child: {child:#?}", file!(), line!());
        child
            .find(rest)
            .map(|n| {
                let skipped = previous
                    .iter()
                    .map(|child| child.endpoint_count)
                    .sum::<usize>();
                #[cfg(all(debug_assertions, false))]
                println!(
                    "{}:{} matched: skipping {skipped}, following branch {n}",
                    file!(),
                    line!()
                );
                skipped + n
            })
            .inspect_none(|| {
                #[cfg(all(debug_assertions, false))]
                println!("{}:{} did not match", file!(), line!());
            })
    }
}

impl TextJumpNode {
    fn fmt(&self, offset: usize, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use crate::{
            SYNTAX_STYLE_ANSI,
            highlight::style::StyleWrapper as _,
            lex::{
                symbols::{BLOCK_COMMENT_CLOSE, BLOCK_COMMENT_OPEN},
                token::TokenKind,
            },
        };
        let Self {
            shared,
            endpoint_count,
            children,
        } = self;
        let mut parts = Utf8Iter::new(shared).peekable();
        if matches!(parts.peek(), Some((_, Err(_)))) {
            // TODO: subtoken highlighting
            // TBD: should arbitrary bytestrings be a superset of text literals in `crate::highlight`?
            //      what about the body (without delimiters) of a text literal?
            let styles = &SYNTAX_STYLE_ANSI.read();
            write!(f, "{}\"", styles.text_literal.begin())?;
            for (valid, err) in parts {
                write!(f, "{}", valid.escape_debug())?;
                match err {
                    Ok(()) => {}
                    Err(e) => {
                        write!(f, "{}{}", styles.text_literal.end(), styles.invalid.begin())?;
                        for &byte in e {
                            write!(f, "\\u{{{byte:02X}}}")?;
                        }
                        write!(f, "{}{}", styles.invalid.end(), styles.text_literal.begin())?;
                    }
                }
            }
            write!(f, "\"{}", styles.text_literal.end())?;
        } else {
            let s = parts.next().map_or_default(|(x, _)| x);
            crate::highlight::write_highlight(
                std::iter::once((format!("{s:?}").as_str(), TokenKind::TextLit)),
                f,
                &SYNTAX_STYLE_ANSI.read(),
            )?;
        }
        if false {
            let comment_style = &SYNTAX_STYLE_ANSI.read().comment;
            write!(
                f,
                " {}{BLOCK_COMMENT_OPEN} ({}: {endpoint_count} endpoint{}) {BLOCK_COMMENT_CLOSE}{}",
                comment_style.begin(),
                if children.is_empty() {
                    "leaf"
                } else {
                    "branch"
                },
                if *endpoint_count == 1 { "" } else { "s" },
                comment_style.end(),
            )?;
        }
        write!(f, " {} ", Punctuation::FatArrow)?;
        if children.is_empty() {
            let style = SYNTAX_STYLE_ANSI.read().number_literal;
            write!(
                f,
                "{{ {}{offset}{UNSIGNED_SUFFIX}{} }}",
                style.begin(),
                style.end(),
            )
        } else {
            write!(
                f,
                "{} ({}) ",
                SYNTAX_STYLE_ANSI.read().flow_keyword.style(Keyword::Pick),
                SYNTAX_STYLE_ANSI
                    .read()
                    .language_variable
                    .style("__next_chunk__"),
            )?;
            let mut f = super::fmt::helpers::MirBlock::new(f);
            let mut offset = offset;
            for child in children {
                f.entry_with(|f| child.fmt(offset, f));
                offset += child.endpoint_count;
            }
            f.finish()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum JumpLookup {
    None,
    Bools,
    Bytes(JumpClusters<byte>),
    Uints(JumpClusters<uint>),
    Sints(JumpClusters<sint>),
    Chars(JumpClusters<u32>),
    Strings(TextJumpTable),
}

impl Serialize for JumpLookup {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        match self {
            Self::None => 0u8,
            Self::Bools => 1u8,
            Self::Bytes(_) => 2u8,
            Self::Uints(_) => 3u8,
            Self::Sints(_) => 4u8,
            Self::Chars(_) => 5u8,
            Self::Strings(_) => 6u8,
        }
        .serialize(stream)?;
        match self {
            Self::None | Self::Bools => Ok(()),
            Self::Bytes(x) => x.serialize(stream),
            Self::Uints(x) => x.serialize(stream),
            Self::Sints(x) => x.serialize(stream),
            Self::Chars(x) => x.serialize(stream),
            Self::Strings(x) => x.serialize(stream),
        }
    }
}

impl Deserialize for JumpLookup {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        let x = u8::deserialize(stream)?;
        match x {
            0u8 => Ok(Self::None),
            1u8 => Ok(Self::Bools),
            2u8 => stream.deserialize().map(Self::Bytes),
            3u8 => stream.deserialize().map(Self::Uints),
            4u8 => stream.deserialize().map(Self::Sints),
            5u8 => stream.deserialize().map(Self::Chars),
            6u8 => stream.deserialize().map(Self::Strings),
            _ => Err(std::io::Error::other(format!(
                "unknown variant for JumpLookup: {x}"
            ))),
        }
    }
}

impl JumpLookup {
    fn find(&self, val: &Value) -> usize {
        match self {
            Self::None => (!matches!(val, Value::None)).into(),

            Self::Bools => match val {
                Value::Bool(x) => *x,
                val => panic!("expected a bool; {STATIC_GUARANTEE}\n actual: {val:?}"),
            }
            .into(),

            Self::Bytes(map) => {
                let val = match val {
                    Value::Byte(x) => x,
                    val => panic!("expected a byte; {STATIC_GUARANTEE}\n actual: {val:?}"),
                };
                map.find(val).map_or(map.default_offset, |x| {
                    x.offset + usize::from(val - x.values.start)
                })
            }
            Self::Uints(map) => {
                let val = match val {
                    Value::Uint(x) => x,
                    val => panic!("expected a uint; {STATIC_GUARANTEE}\n actual: {val:?}"),
                };
                map.find(val).map_or(map.default_offset, |x| {
                    x.offset + usize::from(val - x.values.start)
                })
            }
            Self::Sints(map) => {
                let val = match val {
                    Value::Sint(x) => x,
                    val => panic!("expected a sint; {STATIC_GUARANTEE}\n actual: {val:?}"),
                };
                map.find(val).map_or(map.default_offset, |x| {
                    x.offset + usize::try_from(val - x.values.start).expect(STATIC_GUARANTEE)
                })
            }
            Self::Chars(map) => {
                let val = match val {
                    Value::Char(x) => x,
                    val => panic!("expected a char; {STATIC_GUARANTEE}\n actual: {val:?}"),
                }
                .to_u32();
                map.find(&val).map_or(map.default_offset, |x| {
                    x.offset + usize::try_from(val - x.values.start).expect(STATIC_GUARANTEE)
                })
            }

            Self::Strings(map) => map.find(
                match val {
                    Value::Text(x) => x,
                    val => panic!("expected text; {STATIC_GUARANTEE}\n actual: {val:?}"),
                }
                .as_bytes(),
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Block {
    pub stmts: Box<[Stmt]>,
    pub out: Option<Box<Expr>>,
}

impl Serialize for Block {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        let Self { stmts, out } = self;
        stmts.serialize(stream)?;
        out.serialize(stream)
    }
}

impl Deserialize for Block {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(Self {
            stmts: stream.deserialize()?,
            out: stream.deserialize()?,
        })
    }
}

impl Block {
    fn eval(&self, funs: &FuncTable, env: &mut Environment) -> ControlFlow<Failure, Value> {
        let Self { stmts, out } = self;
        #[cfg(all(debug_assertions, false))]
        println!("{}:{} {:#}", file!(), line!(), super::fmt::DisplayMir(self));
        for stmt in stmts {
            stmt.eval(funs, env)?;
        }
        out.as_deref()
            .map_or(ControlFlow::Ok(Value::None), |x| x.eval(funs, env))
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Give {
    pub value: Expr,
}

impl Serialize for Give {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        let Self { value } = self;
        value.serialize(stream)
    }
}

impl Deserialize for Give {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(Self {
            value: stream.deserialize()?,
        })
    }
}

impl Give {
    fn eval(&self, funs: &FuncTable, env: &mut Environment) -> ControlFlow<Failure, Value> {
        #[cfg(all(debug_assertions, false))]
        println!("{}:{} {:#}", file!(), line!(), super::fmt::DisplayMir(self));
        let Self { value } = self;
        ControlFlow::Return(value.eval(funs, env)?)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fail {
    pub src: String,
    pub value: Expr,
}

impl Serialize for Fail {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        let Self { src, value } = self;
        src.serialize(stream)?;
        value.serialize(stream)
    }
}

impl Deserialize for Fail {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(Self {
            src: stream.deserialize()?,
            value: stream.deserialize()?,
        })
    }
}

impl Fail {
    fn eval(&self, funs: &FuncTable, env: &mut Environment) -> ControlFlow<Failure, Value> {
        #[cfg(all(debug_assertions, false))]
        println!("{}:{} {:#}", file!(), line!(), super::fmt::DisplayMir(self));
        let Self { src, value } = self;
        let msg = value.eval(funs, env)?;
        let msg = env
            .get_read(msg)
            .unwrap_or_else(|id| invalid_id!(id, env, self));
        ControlFlow::Err(match msg {
            Value::Fail(e) => e,
            Value::Text(x) => Failure::Other(format!("at {src}: {x}")),
            _ => unimplemented!(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, PartialOrd, Default)]
pub struct Skip {
    pub label: Option<LblId>,
}

impl Serialize for Skip {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        let Self { label } = self;
        label.serialize(stream)
    }
}

impl Deserialize for Skip {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(Self {
            label: stream.deserialize()?,
        })
    }
}

impl Skip {
    fn eval(&self, _funs: &FuncTable, _env: &mut Environment) -> ControlFlow<Failure, Value> {
        #[cfg(all(debug_assertions, false))]
        println!("{}:{} {:#}", file!(), line!(), super::fmt::DisplayMir(self));
        let Self { label } = self;
        ControlFlow::Skip { label: *label }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Done {
    pub label: Option<LblId>,
    pub value: Expr,
}

impl Serialize for Done {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        let Self { label, value } = self;
        label.serialize(stream)?;
        value.serialize(stream)
    }
}

impl Deserialize for Done {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(Self {
            label: stream.deserialize()?,
            value: stream.deserialize()?,
        })
    }
}

impl Done {
    fn eval(&self, funs: &FuncTable, env: &mut Environment) -> ControlFlow<Failure, Value> {
        #[cfg(all(debug_assertions, false))]
        println!("{}:{} {:#}", file!(), line!(), super::fmt::DisplayMir(self));
        let Self { label, value } = self;
        ControlFlow::Break {
            label: *label,
            value: value.eval(funs, env)?,
        }
    }
}
