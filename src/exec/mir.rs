//! The representation of the program that will actually be interpreted

use super::ControlFlow;
pub use super::builtin_op::BuiltinOp;
use crate::{
    error::fail::Failure,
    exec::{EnvId, EnvOffset, FunId, LblId, Value, env::Environment, funcs::FuncTable, invalid_id},
    lex::token::{keyword::Keyword, punc::Punctuation},
    types::{byte, fail, flpt, none, sint, text, uint},
    util::{InspectAlways as _, InspectNone as _},
};
use std::{collections::BTreeSet, range::RangeInclusive};

const STATIC_GUARANTEE: &str = "should be guaranteed by static analysis";

#[cfg(debug_assertions)]
thread_local! {
    /// For debugging
    static DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Program {
    pub funs: FuncTable,
    pub stmts: Box<[Stmt]>,
}

impl Program {
    pub fn exec(&self, env: &mut Environment) -> Result<(), Failure> {
        for stmt in &self.stmts {
            match stmt.eval(&self.funs, env) {
                ControlFlow::Ok(res) => {
                    debug_assert_eq!(res, Value::None, "non-none output from statement");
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

    pub fn eval_none(
        &self,
        funs: &FuncTable,
        env: &mut Environment,
    ) -> ControlFlow<Failure, none, Value> {
        self.eval(funs, env).map(|x| match x {
            Value::None => (),
            x => panic!("expected none, found {x:?}. {STATIC_GUARANTEE}"),
        })
    }

    pub fn eval_fail(
        &self,
        funs: &FuncTable,
        env: &mut Environment,
    ) -> ControlFlow<Failure, fail, Value> {
        self.eval(funs, env).map(|x| match x {
            Value::Fail(x) => x,
            x => panic!("expected fail, found {x:?}. {STATIC_GUARANTEE}"),
        })
    }

    pub fn eval_bool(
        &self,
        funs: &FuncTable,
        env: &mut Environment,
    ) -> ControlFlow<Failure, bool, Value> {
        self.eval(funs, env).map(|x| match x {
            Value::Bool(x) => x,
            x => panic!("expected bool, found {x:?}. {STATIC_GUARANTEE}"),
        })
    }

    pub fn eval_byte(
        &self,
        funs: &FuncTable,
        env: &mut Environment,
    ) -> ControlFlow<Failure, byte, Value> {
        self.eval(funs, env).map(|x| match x {
            Value::Byte(x) => x,
            x => panic!("expected byte, found {x:?}. {STATIC_GUARANTEE}"),
        })
    }

    pub fn eval_uint(
        &self,
        funs: &FuncTable,
        env: &mut Environment,
    ) -> ControlFlow<Failure, uint, Value> {
        self.eval(funs, env).map(|x| match x {
            Value::Uint(x) => x,
            x => panic!("expected uint, found {x:?}. {STATIC_GUARANTEE}"),
        })
    }

    pub fn eval_sint(
        &self,
        funs: &FuncTable,
        env: &mut Environment,
    ) -> ControlFlow<Failure, sint, Value> {
        self.eval(funs, env).map(|x| match x {
            Value::Sint(x) => x,
            x => panic!("expected sint, found {x:?}. {STATIC_GUARANTEE}"),
        })
    }

    pub fn eval_flpt(
        &self,
        funs: &FuncTable,
        env: &mut Environment,
    ) -> ControlFlow<Failure, flpt, Value> {
        self.eval(funs, env).map(|x| match x {
            Value::Flpt(x) => x,
            x => panic!("expected flpt, found {x:?}. {STATIC_GUARANTEE}"),
        })
    }

    pub fn eval_char(
        &self,
        funs: &FuncTable,
        env: &mut Environment,
    ) -> ControlFlow<Failure, char, Value> {
        self.eval(funs, env).map(|x| match x {
            Value::Char(x) => x,
            x => panic!("expected char, found {x:?}. {STATIC_GUARANTEE}"),
        })
    }

    pub fn eval_text(
        &self,
        funs: &FuncTable,
        env: &mut Environment,
    ) -> ControlFlow<Failure, text, Value> {
        self.eval(funs, env).map(|x| match x {
            Value::Text(x) => x,
            x => panic!("expected text, found {x:?}. {STATIC_GUARANTEE}"),
        })
    }

    pub fn eval_var(
        &self,
        funs: &FuncTable,
        env: &mut Environment,
    ) -> ControlFlow<Failure, EnvId, Value> {
        self.eval(funs, env).map(|x| match x {
            Value::Var(x) => x,
            x => panic!("expected var, found {x:?}. {STATIC_GUARANTEE}"),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Operation {
    pub what: Callable,
    pub args: Box<[Expr]>,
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
                    #[cfg(debug_assertions)]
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
    pub params: Vec<EnvOffset>,
    pub body: Block,
}

impl Func {
    pub fn eval(
        &self,
        #[cfg(debug_assertions)] id: FunId,
        funs: &FuncTable,
        env: &mut Environment,
        args: &[Expr],
    ) -> Result<Value, Failure> {
        #[cfg(all(debug_assertions, true))]
        println!(
            "{}:{} ({:#})({args:?})",
            file!(),
            line!(),
            super::fmt::DisplayMir(&(
                cfg_select! {
                    debug_assertions => Some(id),
                    _ => None,
                },
                self
            ))
        );
        let Self { params, body } = self;
        #[cfg(all(debug_assertions, true))]
        println!("pre args: {:#?}", env.stack_dbg());
        // need to evaluate these before the stack pushes and changes the IDs of their intermediate values
        let mut arg_values = Vec::with_capacity(args.len());
        for arg in args {
            let arg = arg.eval(funs, env).into_fun_result()?;
            let arg = env
                .get_read(arg)
                .unwrap_or_else(|id| invalid_id!(id, env, self));
            debug_assert!(
                !matches!(arg, Value::Var(_)),
                "should not return a temporary" // TODO: lifetime check
            );
            arg_values.push(arg);
        }
        #[cfg(all(debug_assertions, true))]
        println!("{}:{} {args:?} -> {arg_values:?}", file!(), line!());
        #[cfg(all(debug_assertions, true))]
        println!("post args: {:#?}", env.stack_dbg());
        env.with_frame(
            #[cfg(debug_assertions)]
            id,
            move |env| {
                params
                    .iter()
                    .copied()
                    .zip(arg_values)
                    .try_for_each(|(param, val)| {
                        env.rel_to_abs(param)
                            .map(|id| env.assign(id, val))
                            .ok_or(Failure::StackOverflow)
                    })
                    .and_then(|()| {
                        #[cfg(all(debug_assertions, true))]
                        println!("post params: {:#?}", env.stack_dbg());
                        body.eval(funs, env)
                            .into_fun_result()
                            // copy before it gets popped
                            .map(|val| {
                                env.get_read(val)
                                    .unwrap_or_else(|id| invalid_id!(id, env, self))
                            })
                    })
                    .inspect_always(|res| {
                        #[cfg(all(debug_assertions, true))]
                        println!("inner return: {res:?}");
                        #[cfg(all(debug_assertions, true))]
                        println!("post inner return: {:#?}", env.stack_dbg());
                    })
            },
        )
        .inspect_always(|res| {
            #[cfg(all(debug_assertions, true))]
            println!("outer return: {res:?}");
            #[cfg(all(debug_assertions, true))]
            println!("post outer return: {:#?}", env.stack_dbg());
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum BlockExpr {
    Loop(Loop),
    Branch(Branch),
    Block(Block),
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

impl Loop {
    fn eval(&self, funs: &FuncTable, env: &mut Environment) -> ControlFlow<Failure, Value> {
        #[cfg(all(debug_assertions, false))]
        println!("{}:{} {:#}", file!(), line!(), super::fmt::DisplayMir(self));
        let Self { label, block } = self;
        loop {
            match block.eval(funs, env) {
                ControlFlow::Ok(res) => {
                    debug_assert_eq!(res, Value::None, "non-none loop body");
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
    pub do_first: Block,
    pub ret_param: Option<EnvOffset>,
    pub on_pop: Block,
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
            if matches!(label, ControlFlow::Skip { .. }) {
                debug_assert_eq!(value, Value::None, "non-none dfer result in skip");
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

impl Cases {
    fn eval(&self, funs: &FuncTable, env: &mut Environment) -> ControlFlow<Failure, Value> {
        #[cfg(all(debug_assertions, false))]
        println!("{}:{} {:#}", file!(), line!(), super::fmt::DisplayMir(self));
        let Self { cases } = self;
        for Case { pred, then } in cases {
            if pred.eval_bool(funs, env)? {
                return then.eval(funs, env);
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

#[derive(Debug, Clone, PartialEq)]
pub struct JumpTable {
    pub expr: Expr,
    pub transformer: JumpLookup,
    /// Converts the output of `transformer` to an index in `thens`
    pub remap: Option<JumpRemap>,
    /// If this is [`Some`], the last `then` is assumed to be the default case
    pub default_var: Option<EnvOffset>,
    pub thens: Box<[Block]>,
}

impl JumpTable {
    fn eval(&self, funs: &FuncTable, env: &mut Environment) -> ControlFlow<Failure, Value> {
        #[cfg(all(debug_assertions, false))]
        println!("{}:{} {:#}", file!(), line!(), super::fmt::DisplayMir(self));
        let Self {
            expr,
            transformer,
            remap,
            default_var,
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
        if let Some(var) = default_var
            && thens.len().checked_sub(1) == Some(idx)
        {
            env.assign(env.rel_to_abs(*var).ok_or(Failure::StackOverflow)?, val);
        }
        #[expect(clippy::indexing_slicing, reason = "asserted")]
        thens[idx].eval(funs, env)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpRemap(Box<[RangeInclusive<usize>]>);

impl JumpRemap {
    /// Inputs should be indices, outputs should be values in `mapping`.
    ///
    /// `mapping` should be ordered and contain no gaps, but may contain duplicates.
    pub fn build(mapping: &[usize]) -> Self {
        if cfg!(debug_assertions) {
            debug_assert!(mapping.is_sorted(), "mapping should be sorted");
            if let Some(max) = mapping.iter().copied().max() {
                for i in 0..max {
                    debug_assert!(mapping.contains(&i), "mapping should not contain gaps");
                }
            }
        }
        // current implementation swaps inputs and outputs so that inputs perform a binary search
        // where the position of the matching element is the output.
        let mut end = 0;
        Self(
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
    }

    pub fn lookup(&self, seek: usize) -> Option<usize> {
        self.0
            .binary_search_by(|probe| {
                if probe.contains(&seek) {
                    std::cmp::Ordering::Equal
                } else {
                    probe.start.cmp(&seek)
                }
            })
            .inspect_err(|&e| {
                if let Some(back) = self.0.last() {
                    debug_assert!(e > back.last, "should not contain gaps");
                }
            })
            .ok()
    }
}

impl super::fmt::MirDisplay for JumpRemap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use super::fmt::helpers::MirBlock;
        use crate::{
            SYNTAX_STYLE_ANSI, highlight::style::StyleWrapper as _, lex::symbols::UNSIGNED_SUFFIX,
        };

        let mut f = MirBlock::new(f);
        for (i, x) in self.0.iter().enumerate() {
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
                write!(f, " {} ", Punctuation::FatArrow)?;
                write!(f, "{}{i}{UNSIGNED_SUFFIX}{}", style.begin(), style.end())
            });
        }
        f.finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cluster<Idx> {
    pub values: RangeInclusive<Idx>,
    pub offset: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpClusters<Idx> {
    /// Ranges must be ordered cannot overlap/repeat
    clusters: Vec<Cluster<Idx>>,
    default_offset: usize,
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
                        "{} + ({} - {}) {} {},",
                        SYNTAX_STYLE_ANSI
                            .read()
                            .number_literal
                            .style(&pattern.offset),
                        SYNTAX_STYLE_ANSI
                            .read()
                            .language_variable
                            .style("{pick argument}"),
                        SYNTAX_STYLE_ANSI
                            .read()
                            .number_literal
                            .style(&pattern.values.start),
                        SYNTAX_STYLE_ANSI.read().keyword.style(Punctuation::Convert),
                        SYNTAX_STYLE_ANSI.read().typename.style(Keyword::Uint),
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
        write!(f, "({}(", SYNTAX_STYLE_ANSI.read().keyword.style("magic!!"))?;
        expr.fmt(f)?;
        let comment_style = SYNTAX_STYLE_ANSI.read().comment;
        write!(f, ") {}/* magic: ", comment_style.begin())?;
        f.debug_set()
            .entry_with(|f| std::fmt::Display::fmt(&map.root.magic(), f))
            .finish()?;
        write!(
            f,
            " */{}) {} {}",
            comment_style.end(),
            SYNTAX_STYLE_ANSI.read().keyword.style(Punctuation::Convert),
            SYNTAX_STYLE_ANSI.read().typename.style(Keyword::Uint),
        )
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

    const fn magic(&self) -> DisplayMagic<'_> {
        DisplayMagic(self)
    }
}

struct DisplayMagic<'a>(&'a TextJumpNode);

impl std::fmt::Display for DisplayMagic<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self(TextJumpNode {
            shared,
            endpoint_count,
            children,
        }) = self;
        match str::from_utf8(shared) {
            Ok(s) => write!(f, "{s:?}")?,
            Err(bytes) => write!(f, "{bytes:X?}")?,
        }
        write!(
            f,
            " ({}: {endpoint_count} endpoint{}): ",
            match endpoint_count.cmp(&1) {
                std::cmp::Ordering::Less => unreachable!("should not have a zero-endpoint node"),
                std::cmp::Ordering::Equal => "leaf",
                std::cmp::Ordering::Greater => "branch",
            },
            if *endpoint_count == 1 { "" } else { "s" }
        )?;
        {
            let mut f = f.debug_set();
            for child in children {
                f.entry_with(|f| child.magic().fmt(f));
            }
            f.finish()?;
        }
        Ok(())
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

impl Give {
    fn eval(&self, funs: &FuncTable, env: &mut Environment) -> ControlFlow<Failure, Value> {
        #[cfg(all(debug_assertions, false))]
        println!("{}:{} {:#}", file!(), line!(), super::fmt::DisplayMir(self));
        let Self { value } = self;
        ControlFlow::Return(value.eval(funs, env)?)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Fail {
    pub value: Expr,
}

impl Fail {
    fn eval(&self, funs: &FuncTable, env: &mut Environment) -> ControlFlow<Failure, Value> {
        #[cfg(all(debug_assertions, false))]
        println!("{}:{} {:#}", file!(), line!(), super::fmt::DisplayMir(self));
        ControlFlow::Err(Failure::Other(self.value.eval_text(funs, env)?))
    }
}

#[derive(Debug, Clone, PartialEq, PartialOrd, Default)]
pub struct Skip {
    pub label: Option<LblId>,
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
