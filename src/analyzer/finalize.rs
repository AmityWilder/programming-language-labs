use crate::{
    analyzer::{
        LiteralValue,
        static_env::{DeclId, LabelId, ModId, StaticEnvironment, VarId},
    },
    error::{CheckDiagnostics, Diagnostic, DiagnosticKind, Severity},
    exec::{EnvOffset, FunId, LblId, Value, funcs::FuncTable, mir},
    needs_review,
    parse::ast::{self, AstNode as _},
    src_code::{
        map::SourceMap,
        span::{FileId, Span},
    },
    util::OrAllErrsExt as _,
};
use std::collections::{BTreeMap, HashSet};

// TODO: this skips a lot of passes

pub trait FinalPass:
    ast::HirPass<
        ModDcl = ModId,
        VarDcl = (DeclId, EnvOffset),
        MbrDcl = (DeclId, EnvOffset),
        FunDcl = DeclId,
        TyDcl = DeclId,
        LblDcl = DeclId,
        VarRef = (DeclId, EnvOffset),
        MbrRef = (DeclId, EnvOffset),
        FunRef = DeclId,
        TyRef = DeclId,
        LblRef = DeclId,
        LitVal = LiteralValue,
    >
{
}

impl<T> FinalPass for T where
    T: ast::HirPass<
            ModDcl = ModId,
            VarDcl = (DeclId, EnvOffset),
            MbrDcl = (DeclId, EnvOffset),
            FunDcl = DeclId,
            TyDcl = DeclId,
            LblDcl = DeclId,
            VarRef = (DeclId, EnvOffset),
            MbrRef = (DeclId, EnvOffset),
            FunRef = DeclId,
            TyRef = DeclId,
            LblRef = DeclId,
            LitVal = LiteralValue,
        >
{
}

/// Indicates that an **essential** part of an expression (e.g. the **entire predicate** of an `if` statement)
/// is guaranteed to evaluate to `nevr`, and therefore no part of its evaluation can be performed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Reach<T> {
    /// This code cannot be entered, either by promise (`nevr`)
    /// or analysis (follows a `done`-less `loop` or an unconditional `done`/`skip`/`redo`/`give`/`fail` statement)
    Unreachable,

    /// This code is not [`Unreachable`]
    Reachable(T),
}
use Reach::{Reachable, Unreachable};

impl<T> Reach<T> {
    #[inline]
    pub fn map<U, F>(self, f: F) -> Reach<U>
    where
        F: FnOnce(T) -> U,
    {
        match self {
            Unreachable => Unreachable,
            Reachable(x) => Reachable(f(x)),
        }
    }

    #[inline]
    #[expect(
        clippy::missing_const_for_fn,
        reason = "no actually, it can't. the `From` impl can't be made const because for some friggin reason it calls `T`'s destructor."
    )]
    pub fn reachable(self) -> Option<T> {
        self.into()
    }

    #[inline]
    pub const fn is_unreachable(&self) -> bool {
        matches!(self, Unreachable)
    }
}

impl<T> From<Reach<T>> for Option<T> {
    #[inline]
    fn from(value: Reach<T>) -> Self {
        match value {
            Unreachable => None,
            Reachable(x) => Some(x),
        }
    }
}

impl<T> std::ops::FromResidual<Reach<!>> for Reach<T> {
    fn from_residual(residual: Reach<!>) -> Self {
        match residual {
            Unreachable => Unreachable,
            Reachable(_) => unreachable!(),
        }
    }
}

impl<T> std::ops::Residual<T> for Reach<!> {
    type TryType = Reach<T>;
}

impl<T> std::ops::Try for Reach<T> {
    type Output = T;
    type Residual = Reach<!>;

    fn from_output(output: Self::Output) -> Self {
        Reachable(output)
    }

    fn branch(self) -> std::ops::ControlFlow<Self::Residual, Self::Output> {
        match self {
            Unreachable => std::ops::ControlFlow::Break(Unreachable),
            Reachable(x) => std::ops::ControlFlow::Continue(x),
        }
    }
}

impl StaticEnvironment {
    fn get_var_id(&self, id: VarId) -> Option<EnvOffset> {
        self.get_decl(id)
            .filter(|(item, _)| item.kind.is_data())
            .and_then(|(_, rel)| rel)
            .map(|id| EnvOffset::new(id.get()).unwrap_or_else(|| todo!("error: invalid ID")))
    }

    const fn get_lbl_id(&self, id: LabelId) -> LblId {
        LblId(id.get())
    }

    const fn get_fun_id(&self, id: LabelId) -> FunId {
        // doesn't filter function definitions, because non-functions may implement call.
        FunId(id.get())
    }
}

#[derive(Debug, Clone)]
struct FuncDef {
    ident: Span,
    def: mir::Func,
    calls: BTreeMap<FunId, usize>,
}

#[derive(Debug, Clone, Default)]
struct FuncInfo {
    called_by: HashSet<Span>,
    def: Option<FuncDef>,
}

pub fn finalize<T: FinalPass>(
    units: Vec<ast::ProgramUnit<T>>,
    source: &SourceMap,
    env: &mut StaticEnvironment,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<mir::Program, CheckDiagnostics> {
    let units = units.into_iter();
    let (lo, hi) = units.size_hint();
    let mut stmts = Vec::with_capacity(hi.unwrap_or(lo));
    let mut funcs = BTreeMap::new();
    let mut calls = BTreeMap::new();
    for unit in units {
        let (unit_stmts, _, _) = finalize_decls::<_, Vec<_>, _>(
            unit.decls,
            None,
            &mut funcs,
            &mut calls,
            source,
            unit.file,
            env,
            diagnostics,
        )?;
        stmts.extend(unit_stmts);
    }

    // filter out functions that are only used by other functions
    // TODO: I'm throwing this together really fast, it's not remotely efficient. desperately needs optimization.
    let mut calls_in_unused: BTreeMap<FunId, usize> = BTreeMap::new();
    while let Some((
        &id,
        &FuncDef {
            ident,
            def: _,
            ref calls,
        },
    )) = funcs.iter().find_map(|(id, FuncInfo { called_by, def })| {
        if called_by.is_empty()
            || calls_in_unused
                .get(id)
                // every call is from an unused function
                .is_some_and(|n| *n == called_by.len())
        {
            Some((id, def.as_ref()?))
        } else {
            None
        }
    }) {
        for (call, n) in calls {
            *calls_in_unused.entry(*call).or_default() += n;
        }
        funcs.remove(&id);

        // suppress diagnostic if from standard library; nobody is expected to use the whole thing.
        // TODO: consider suppressing from general libraries too
        if !source[ident.file].loc().is_std() {
            diagnostics.push(Diagnostic::new(
                ident,
                DiagnosticKind::Other {
                    severity: Severity::Info,
                    category: crate::error::DiagnosticCategory::StaticAnalysis,
                    msg: "this function is never called, \
                        it will not be present in the final program"
                        .to_owned(),
                    inline: Some("no references"),
                    refs: Vec::new(),
                    help: None,
                },
            ));
        }
    }

    // TODO: compress IDs (would require rearranging them in all instances in the code :c)
    Ok(mir::Program {
        funs: funcs
            .into_iter()
            .map(|(id, FuncInfo { called_by, def })| {
                if let Some(FuncDef {
                    ident,
                    mut def,
                    calls: _,
                }) = def
                {
                    'builtin: {
                        if source[ident.file].loc().is_std() {
                            // builtin definitions
                            let op = match &source[ident] {
                                "debug_env" => mir::BuiltinOp::__DbgEnv,
                                "debug_stack" => mir::BuiltinOp::__DbgStack,
                                "debug_heap" => mir::BuiltinOp::__DbgHeap,
                                "time" => mir::BuiltinOp::__Time,
                                _ => break 'builtin,
                            };
                            debug_assert_eq!(def.body, mir::Block::default(), "should be empty");
                            def.body.out = Some(Box::new(mir::Expr::Operation(mir::Operation {
                                what: mir::Callable::Builtin(op),
                                args: Box::default(),
                            })));
                        }
                    }
                    Ok((id, def))
                } else {
                    for span in called_by {
                        diagnostics.push(Diagnostic::new(
                            span,
                            DiagnosticKind::Other {
                                severity: Severity::Error,
                                category: crate::error::DiagnosticCategory::StaticAnalysis,
                                msg: format!(
                                    "`{}` does not overload the `call` operator",
                                    &source[span]
                                ),
                                inline: Some("not callable"),
                                refs: Vec::new(),
                                help: None,
                            },
                        ));
                    }
                    Err(CheckDiagnostics)
                }
            })
            .collect_or_acc_errs::<Vec<_>, _>()
            .map(FuncTable::from_iter)?,
        stmts: stmts.into_boxed_slice(),
    })
}

/// Stops collecting declarations if [`Unreachable`] is encountered.
/// Still collects all previous declarations either way.
///
/// Boolean part of return indicates whether [`Unreachable`] was encountered.
fn finalize_decls<I, A, T>(
    decls: I,
    mut out: Option<ast::Expr<T>>,
    funcs: &mut BTreeMap<FunId, FuncInfo>,
    calls: &mut BTreeMap<FunId, usize>,
    source: &SourceMap,
    file: FileId,
    env: &mut StaticEnvironment,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<(A, Option<mir::Expr>, bool), CheckDiagnostics>
where
    I: IntoIterator<Item = ast::Decl<T>>,
    A: Default + Extend<mir::Stmt>,
    T: FinalPass,
{
    let mut stmts = A::default();
    let mut decls = decls.into_iter();
    let (lo, hi) = decls.size_hint();
    stmts.extend_reserve(hi.unwrap_or(lo));
    let mut has_unreachable = false;
    while let Some(decl) = decls.next() {
        match decl {
            ast::Decl::Dfer(ast::DeclDfer {
                kw: _,
                param,
                on_pop,
            }) => {
                debug_assert!(
                    !has_unreachable,
                    "if a previous declaration was unreachable this one certainly isn't"
                );
                let (do_first, do_first_out) = {
                    let (stmts, out, do_first_has_unreachable) = finalize_decls::<_, Vec<_>, _>(
                        decls,
                        out.take(),
                        funcs,
                        calls,
                        source,
                        file,
                        env,
                        diagnostics,
                    )?;
                    has_unreachable |= do_first_has_unreachable;
                    (stmts, out)
                };
                if has_unreachable {
                    debug_assert_eq!(
                        do_first_out, None,
                        "should not produce an output if unreachable was encountered"
                    );
                    stmts.extend(do_first);
                    break;
                }
                stmts.extend_one(mir::Stmt::Dfer(mir::Dfer {
                    ret_param: param.map(
                        |ast::DferParam {
                             open: _,
                             param:
                                 ast::BindingPattern {
                                     ident: _,
                                     id: (id, _),
                                 },
                             close: _,
                         }| {
                            env.get_var_id(id)
                                .expect("dfer parameter should be a var ID")
                        },
                    ),

                    do_first: mir::Block {
                        stmts: do_first.into_boxed_slice(),
                        out: do_first_out.map(Box::new),
                    },

                    on_pop: {
                        let (on_pop, on_pop_has_unreachable) =
                            on_pop.finalize(funcs, calls, source, file, env, diagnostics)?;
                        has_unreachable |= on_pop_has_unreachable;
                        on_pop
                    },
                }));
                break;
            }

            non_dfer => {
                let (additional, non_dfer_has_unreachable) =
                    non_dfer.finalize(funcs, calls, source, file, env, diagnostics)?;
                has_unreachable |= non_dfer_has_unreachable;
                stmts.extend(additional);
                if has_unreachable {
                    break;
                }
            }
        }
    }
    let out = out
        .filter(|_| !has_unreachable)
        .map(|x| x.finalize(funcs, calls, source, file, env, diagnostics))
        .transpose()?
        .inspect(|x| has_unreachable |= x.is_unreachable())
        .and_then(Reach::reachable);
    Ok((stmts, out, has_unreachable))
}

trait Finalize {
    type Output;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncInfo>,
        calls: &mut BTreeMap<FunId, usize>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics>;
}

impl<T: FinalPass> Finalize for ast::Decl<T> {
    /// Boolean indicates that an [`Unreachable`] was encountered.
    type Output = (Vec<mir::Stmt>, bool);

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncInfo>,
        calls: &mut BTreeMap<FunId, usize>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        match self {
            ast::Decl::Mod(_) => Ok((Vec::new(), false)),

            ast::Decl::On(x) => x
                .finalize(funcs, calls, source, file, env, diagnostics)
                .map(|x| (x, false)),

            ast::Decl::Fun(x) => x
                .finalize(funcs, calls, source, file, env, diagnostics)
                .map(|x| (x, false)),

            ast::Decl::Type(x) => x
                .finalize(funcs, calls, source, file, env, diagnostics)
                .map(|x| (x, false)),

            ast::Decl::Var(x) => x
                .finalize(funcs, calls, source, file, env, diagnostics)
                .map(|x| match x {
                    Some(Reachable(x)) => (vec![mir::Stmt::Expr(x)], false),
                    x @ (Some(Unreachable) | None) => (Vec::new(), x.is_some()),
                }),

            ast::Decl::Dfer(_) => {
                unimplemented!("should be handled by caller")
            }

            ast::Decl::Stmt(ast::Stmt::Block(x)) => x
                .finalize(funcs, calls, source, file, env, diagnostics)
                .map(|(x, has_unreachable)| {
                    (
                        [mir::Stmt::Expr(mir::Expr::Block(Box::new(
                            mir::BlockExpr::Block(x),
                        )))]
                        .to_vec(),
                        has_unreachable,
                    )
                }),

            ast::Decl::Stmt(x) => x
                .finalize(funcs, calls, source, file, env, diagnostics)
                .map(|x| match x {
                    Unreachable => (Vec::new(), true),
                    Reachable(x) => (vec![x], false),
                }),
        }
    }
}

impl<T: FinalPass> Finalize for ast::DeclOn<T> {
    type Output = Vec<mir::Stmt>;

    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncInfo>,
        _calls: &mut BTreeMap<FunId, usize>,
        _source: &SourceMap,
        _file: FileId,
        _env: &mut StaticEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        todo!()
    }
}

impl<T: FinalPass> Finalize for ast::DeclFun<T> {
    type Output = Vec<mir::Stmt>;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncInfo>,
        _calls: &mut BTreeMap<FunId, usize>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        // TODO: everything else
        let Self {
            head:
                ast::FnSignature {
                    kw: _,
                    name: _,
                    id,
                    generics,
                    open: _,
                    self_param,
                    params,
                    close: _,
                    ret,
                    iff,
                },
            body,
        } = self;
        if let ast::FunBody::Define(body) = body {
            let funcid = env.get_fun_id(id);
            let mut calls = BTreeMap::new();
            let (body, _) = body.finalize(funcs, &mut calls, source, file, env, diagnostics)?;
            let ident = env
                .get_decl(id)
                .expect("should not include undeclared ID")
                .0
                .decl;
            funcs.entry(funcid).or_default().def = Some(FuncDef {
                ident,
                def: mir::Func {
                    #[cfg(feature = "runtime_fun_names")]
                    name: source[ident].to_owned(),

                    params: self_param
                        .map(|x| x.id)
                        .into_iter()
                        .chain(params.iter().map(|x| x.id))
                        .map(|(id, _)| {
                            env.get_var_id(id)
                                .expect("function parameter should be a var ID")
                        })
                        .collect(),
                    body,
                },
                calls,
            });
        } else {
            // abstract decl doesnt get inserted
        }
        // TODO: function bodies may contain globals or other definitions that need to be evaluated(?)
        Ok(Vec::new())
    }
}

impl<T: FinalPass> Finalize for ast::DeclRec<T> {
    type Output = Vec<mir::Stmt>;

    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncInfo>,
        _calls: &mut BTreeMap<FunId, usize>,
        _source: &SourceMap,
        _file: FileId,
        _env: &mut StaticEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        needs_review!(Ok(Vec::new()), "does this require evaluation?")
    }
}

impl<T: FinalPass> Finalize for ast::DeclCat<T> {
    type Output = Vec<mir::Stmt>;

    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncInfo>,
        _calls: &mut BTreeMap<FunId, usize>,
        _source: &SourceMap,
        _file: FileId,
        _env: &mut StaticEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        needs_review!(Ok(Vec::new()), "evaluate discriminants(?)")
    }
}

impl<T: FinalPass> Finalize for ast::DeclType<T> {
    type Output = Vec<mir::Stmt>;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncInfo>,
        calls: &mut BTreeMap<FunId, usize>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        match self {
            ast::DeclType::Rec(x) => x.finalize(funcs, calls, source, file, env, diagnostics),
            ast::DeclType::Cat(x) => x.finalize(funcs, calls, source, file, env, diagnostics),
        }
    }
}

impl<T: FinalPass> Finalize for ast::DeclVar<T> {
    type Output = Option<Reach<mir::Expr>>;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncInfo>,
        calls: &mut BTreeMap<FunId, usize>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            kw,
            kw_span,
            binding:
                ast::BindingPattern {
                    ident: _,
                    id: (id, _),
                },
            ty,
            assignment,
            semi,
        } = self;
        match kw {
            ast::VarKeyword::Let => assignment
                .map(|ast::Assignment { op: _, expr }| {
                    let lhs = mir::Expr::Access(
                        env.get_var_id(id).expect("declaration should be a var ID"),
                    );
                    let rhs = match expr.finalize(funcs, calls, source, file, env, diagnostics)? {
                        Unreachable => return Ok(Unreachable),
                        Reachable(x) => x,
                    };
                    Ok(Reachable(mir::Expr::Operation(mir::Operation {
                        what: mir::Callable::Builtin(mir::BuiltinOp::Assign),
                        args: Box::from([lhs, rhs]),
                    })))
                })
                .transpose(),

            ast::VarKeyword::Uni => assignment
                .map(|ast::Assignment { op: _, expr }| {
                    let lhs = mir::Expr::Access(
                        env.get_var_id(id).expect("declaration should be a var ID"),
                    );
                    let rhs = match expr.finalize(funcs, calls, source, file, env, diagnostics)? {
                        Unreachable => return Ok(Unreachable),
                        Reachable(x) => x,
                    };
                    Ok(Reachable(mir::Expr::Operation(mir::Operation {
                        what: mir::Callable::Builtin(mir::BuiltinOp::Assign),
                        args: Box::from([lhs, rhs]),
                    })))
                })
                .transpose(),

            ast::VarKeyword::Pvt => {
                // TODO
                // may be converted to an immutable `uni` if large
                Ok(None)
            }
        }
    }
}

impl<T: FinalPass> Finalize for ast::Stmt<T> {
    /// [`Unreachable`] if the inner statment is.
    type Output = Reach<mir::Stmt>;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncInfo>,
        calls: &mut BTreeMap<FunId, usize>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        match self {
            Self::Expr(x) => x
                .finalize(funcs, calls, source, file, env, diagnostics)
                .map(|x| x.map(mir::Stmt::Expr)),

            Self::If(x) => x
                .finalize(funcs, calls, source, file, env, diagnostics)
                .map(|x| x.map(mir::Stmt::Branch)),
            Self::Pick(x) => x
                .finalize(funcs, calls, source, file, env, diagnostics)
                .map(|x| x.map(mir::Stmt::Branch)),

            Self::Loop(x) => x
                .finalize(funcs, calls, source, file, env, diagnostics)
                .map(mir::Stmt::Loop)
                .map(Reachable),

            Self::Give(x) => x
                .finalize(funcs, calls, source, file, env, diagnostics)
                .map(|x| x.map(mir::Stmt::Give)),
            Self::Fail(x) => x
                .finalize(funcs, calls, source, file, env, diagnostics)
                .map(|x| x.map(mir::Stmt::Fail)),
            Self::Done(x) => x
                .finalize(funcs, calls, source, file, env, diagnostics)
                .map(|x| x.map(mir::Stmt::Done)),
            Self::Skip(x) => x
                .finalize(funcs, calls, source, file, env, diagnostics)
                .map(mir::Stmt::Skip)
                .map(Reachable),

            Self::Emit(_) => todo!(),

            Self::Block(_) => unimplemented!("should be handled by caller"),
        }
    }
}

impl<T: FinalPass> Finalize for ast::ExprStmt<T> {
    /// [`Unreachable`] if the expression is.
    type Output = Reach<mir::Expr>;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncInfo>,
        calls: &mut BTreeMap<FunId, usize>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self { expr, semi: _ } = self;
        expr.finalize(funcs, calls, source, file, env, diagnostics)
    }
}

impl<T: FinalPass> Finalize for ast::Expr<T> {
    type Output = Reach<mir::Expr>;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncInfo>,
        calls: &mut BTreeMap<FunId, usize>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        match self {
            ast::Expr::Block(x) => x
                .finalize(funcs, calls, source, file, env, diagnostics)
                .map(|x| x.map(|x| mir::Expr::Block(Box::new(x)))),

            ast::Expr::Binary(x) => x.finalize(funcs, calls, source, file, env, diagnostics),
            ast::Expr::Unary(x) => x.finalize(funcs, calls, source, file, env, diagnostics),
            ast::Expr::Conversion(x) => x.finalize(funcs, calls, source, file, env, diagnostics),
            ast::Expr::Index(x) => x.finalize(funcs, calls, source, file, env, diagnostics),
            ast::Expr::Call(x) => x.finalize(funcs, calls, source, file, env, diagnostics),
            ast::Expr::Literal(x) => x
                .finalize(funcs, calls, source, file, env, diagnostics)
                .map(|res| res.map(mir::Expr::Literal)),
            ast::Expr::Sequence(x) => x.finalize(funcs, calls, source, file, env, diagnostics),

            ast::Expr::Variable(ast::Variable {
                path: _,
                ident: _,
                id: (id, _),
            }) => {
                // HACK: should function pointers be literals??
                Ok(Reachable(env.get_var_id(id).map_or_else(
                    || mir::Expr::Literal(Value::Func(env.get_fun_id(id))),
                    mir::Expr::Access,
                )))
            }

            ast::Expr::Directive(x) => {
                diagnostics.push(Diagnostic::new(
                    x.kw_span.within_file(file),
                    DiagnosticKind::Other {
                        severity: Severity::Info,
                        category: crate::error::DiagnosticCategory::StaticAnalysis,
                        msg: format!(
                            "directives are builtin functions. this may look like a value, but it is equivalent to `{}()`",
                            x.kw.to_keyword(),
                        ),
                        inline: Some("possibly unclear evaluation"),
                        refs: Vec::new(),
                        help: None,
                    },
                ));
                Ok(Reachable(mir::Expr::Operation(mir::Operation {
                    what: mir::Callable::Builtin(x.finalize(
                        funcs,
                        calls,
                        source,
                        file,
                        env,
                        diagnostics,
                    )?),
                    args: Box::default(),
                })))
            }

            ast::Expr::Member(_) => todo!("member finalization"),

            ast::Expr::Grouping(x) => x
                .expr
                .finalize(funcs, calls, source, file, env, diagnostics),
        }
    }
}

impl<T: FinalPass> Finalize for ast::BlockExpr<T> {
    type Output = Reach<mir::BlockExpr>;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncInfo>,
        calls: &mut BTreeMap<FunId, usize>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        match self {
            Self::If(x) => {
                return x
                    .finalize(funcs, calls, source, file, env, diagnostics)
                    .map(|x| x.map(mir::BlockExpr::Branch));
            }
            Self::Pick(x) => {
                return x
                    .finalize(funcs, calls, source, file, env, diagnostics)
                    .map(|x| x.map(mir::BlockExpr::Branch));
            }

            Self::Loop(x) => x
                .finalize(funcs, calls, source, file, env, diagnostics)
                .map(mir::BlockExpr::Loop),

            Self::Block(x) => x
                .finalize(funcs, calls, source, file, env, diagnostics)
                .map(|(x, _)| mir::BlockExpr::Block(x)),
        }
        .map(Reachable)
    }
}

impl<T: FinalPass> Finalize for ast::Binary<T> {
    type Output = Reach<mir::Expr>;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncInfo>,
        calls: &mut BTreeMap<FunId, usize>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        use crate::lex::token::Operator;
        let Self {
            op,
            op_span: _,
            lhs,
            rhs,
        } = self;

        let what = mir::Callable::Builtin(match op {
            Operator::Assign => mir::BuiltinOp::Assign,

            Operator::AndAssign => mir::BuiltinOp::AndAssign,
            Operator::OrAssign => mir::BuiltinOp::OrAssign,
            Operator::XorAssign => mir::BuiltinOp::XorAssign,
            Operator::NandAssign => mir::BuiltinOp::NandAssign,
            Operator::NorAssign => mir::BuiltinOp::NorAssign,
            Operator::XnorAssign => mir::BuiltinOp::XnorAssign,
            Operator::AddAssign => mir::BuiltinOp::AddAssign,
            Operator::SubAssign => mir::BuiltinOp::SubAssign,
            Operator::MulAssign => mir::BuiltinOp::MulAssign,
            Operator::PowAssign => mir::BuiltinOp::PowAssign,
            Operator::DivAssign => mir::BuiltinOp::DivAssign,
            Operator::RemAssign => mir::BuiltinOp::RemAssign,
            Operator::ShlAssign => mir::BuiltinOp::ShlAssign,
            Operator::ShrAssign => mir::BuiltinOp::ShrAssign,
            Operator::RotlAssign => mir::BuiltinOp::RotlAssign,
            Operator::RotrAssign => mir::BuiltinOp::RotrAssign,

            Operator::And => mir::BuiltinOp::And,
            Operator::Or => mir::BuiltinOp::Or,
            Operator::Nand => mir::BuiltinOp::Nand,
            Operator::Nor => mir::BuiltinOp::Nor,
            Operator::Xor => mir::BuiltinOp::Xor,
            Operator::Xnor => mir::BuiltinOp::Xnor,
            Operator::Add => mir::BuiltinOp::Add,
            Operator::Sub => mir::BuiltinOp::Sub,
            Operator::Mul => mir::BuiltinOp::Mul,
            Operator::Pow => mir::BuiltinOp::Pow,
            Operator::Div => mir::BuiltinOp::Div,
            Operator::Rem => mir::BuiltinOp::Rem,
            Operator::Shl => mir::BuiltinOp::Shl,
            Operator::Shr => mir::BuiltinOp::Shr,
            Operator::Rotl => mir::BuiltinOp::Rotl,
            Operator::Rotr => mir::BuiltinOp::Rotr,
            Operator::Lt => mir::BuiltinOp::Lt,
            Operator::Gt => mir::BuiltinOp::Gt,
            Operator::Ne => mir::BuiltinOp::Ne,
            Operator::Le => mir::BuiltinOp::Le,
            Operator::Eq => mir::BuiltinOp::Eq,
            Operator::Ge => mir::BuiltinOp::Ge,

            _ => unimplemented!("`{op}` ({op:?}) not a binary operator"),
        });

        let lhs = match lhs.finalize(funcs, calls, source, file, env, diagnostics)? {
            Unreachable => return Ok(Unreachable),
            Reachable(x) => x,
        };
        let rhs = match rhs.finalize(funcs, calls, source, file, env, diagnostics)? {
            Unreachable => {
                // short-circuit interaction with `nevr`
                // TODO: once static type analysis can identify boolean operations, `nevr` should have special boolean algebra:
                // - `x | nevr`: `nevr` proclaims it is unreachable, so it must short circuit, therefore `x` is a tautology, so the entire predicate is `true`.
                // - `a | b | nevr`: logical "or" is associative, therefore `a | b | nevr` -> `a | (b | nevr)` -> `a | true`.
                // - `x & nevr`: `nevr` proclaims it is unreachable, so it must short circuit, therefore `x` is a contradiction, so the entire predicate is `fals`.
                // - `a & b & nevr`: logical "and" is associative, therefore `a & b & nevr` -> `a & (b & nevr)` -> `a & fals` -> `fals`.
                if matches!(
                    op,
                    Operator::And | Operator::Or | Operator::Nand | Operator::Nor
                ) {
                    needs_review!(
                        mir::Expr::Literal(Value::None),
                        "logical should have special boolean algebra, bitwise should bubble up to the entire expression"
                    )
                } else {
                    return Ok(Unreachable);
                }
            }
            Reachable(x) => x,
        };
        let args = Box::from([lhs, rhs]);

        Ok(Reachable(mir::Expr::Operation(mir::Operation {
            what,
            args,
        })))
    }
}

impl<T: FinalPass> Finalize for ast::Conversion<T> {
    type Output = Reach<mir::Expr>;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncInfo>,
        calls: &mut BTreeMap<FunId, usize>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        use crate::exec::builtin_op::{BuiltinConversion, ErrorHandle, TransmuteTarget};
        let Self {
            op,
            op_span: _,
            value,
            target,
        } = self;

        let what = mir::Callable::Builtin(match op {
            ast::ConversionOp::Convert => match target {
                x @ (ast::TypeExpr::Primitive(_)
                | ast::TypeExpr::Fallible(ast::FallType {
                    then_ty: ast::TypeExpr::Primitive(_),
                    pipe: _,
                    ty: _,
                    ty_span: _,
                })) => {
                    let (t, or) = match x {
                        ast::TypeExpr::Primitive(t) => (t, None),

                        ast::TypeExpr::Fallible(ast::FallType {
                            then_ty: ast::TypeExpr::Primitive(t),
                            pipe: _,
                            ty,
                            ty_span: _,
                        }) => (t, Some(ty)),

                        _ => unreachable!(),
                    };
                    let target = match t.ty {
                        ast::TypenameKeyword::None
                        | ast::TypenameKeyword::Nevr
                        | ast::TypenameKeyword::Fail => {
                            let kind = DiagnosticKind::Other {
                                severity: Severity::Error,
                                category: crate::error::DiagnosticCategory::StaticAnalysis,
                                msg: format!(
                                    "cannot convert to `{}`",
                                    match t.ty {
                                        ast::TypenameKeyword::None => "none",
                                        ast::TypenameKeyword::Nevr => "nevr",
                                        ast::TypenameKeyword::Fail => "fail",
                                        _ => unreachable!(),
                                    }
                                ),
                                inline: None,
                                refs: Vec::new(),
                                help: Some(format!(
                                    "`{}` is an or-type, meaning it can be used in the failure case and can spawn from nothing.\n\
                                    therefore, conversion to it is meaningless. instead, consider {}.\n\
                                    otherwise, check if you may have forgotten to provide the type desired for the success case.",
                                    match t.ty {
                                        ast::TypenameKeyword::None => "none",
                                        ast::TypenameKeyword::Nevr => "nevr",
                                        ast::TypenameKeyword::Fail => "fail",
                                        _ => unreachable!(),
                                    },
                                    match t.ty {
                                        ast::TypenameKeyword::None => "replacing the conversion with a semicolon or using a `none` literal",
                                        ast::TypenameKeyword::Nevr => "using a `nevr` literal",
                                        ast::TypenameKeyword::Fail => "using the `fail` keyword to throw an error explicitly",
                                        _ => unreachable!(),
                                    }
                                    .to_owned(),
                                )),
                            };
                            diagnostics.push(Diagnostic::new(t.span().within_file(file), kind));
                            return Err(CheckDiagnostics);
                        }
                        ast::TypenameKeyword::Bool => BuiltinConversion::Bool,
                        ast::TypenameKeyword::Byte => BuiltinConversion::Byte,
                        ast::TypenameKeyword::Uint => BuiltinConversion::Uint,
                        ast::TypenameKeyword::Sint => BuiltinConversion::Sint,
                        ast::TypenameKeyword::Flpt => BuiltinConversion::Flpt,
                        ast::TypenameKeyword::Char => BuiltinConversion::Char,
                        ast::TypenameKeyword::Text => BuiltinConversion::Text,
                    };

                    mir::BuiltinOp::Convert(
                        target,
                        or.map_or_else(|| {
                            needs_review!(
                                ErrorHandle::Panic,
                                "static analysis should error if this isn't either explicit or infallible"
                            )
                        }, |t| match t {
                            ast::OrTypeKeyword::None => ErrorHandle::Empty,
                            ast::OrTypeKeyword::Fail => ErrorHandle::Error,
                            ast::OrTypeKeyword::Nevr => ErrorHandle::Panic,
                        }),
                    )
                }
                ast::TypeExpr::Instance(_) => todo!("conversion to Instance"),
                ast::TypeExpr::Fallible(_) => todo!("conversion to non-primitive Fallible"),
                ast::TypeExpr::Ref(_) => todo!("conversion to Ref"),
                ast::TypeExpr::View(_) => todo!("conversion to View"),
                ast::TypeExpr::Assoc(_) => todo!("conversion to Assoc"),
                ast::TypeExpr::FunPtr(_) => todo!("conversion to FunPtr"),
                ast::TypeExpr::Opaque(_) => todo!("conversion to Opaque"),
                ast::TypeExpr::Group(_) => todo!("should be unraveled"),
            },

            ast::ConversionOp::Transmute => mir::BuiltinOp::Transmute(match target {
                ast::TypeExpr::Primitive(t) => match t.ty {
                    ast::TypenameKeyword::None => TransmuteTarget::None,
                    ast::TypenameKeyword::Fail => TransmuteTarget::Fail,
                    ast::TypenameKeyword::Bool => TransmuteTarget::Bool,
                    ast::TypenameKeyword::Byte => TransmuteTarget::Byte,
                    ast::TypenameKeyword::Uint => TransmuteTarget::Uint,
                    ast::TypenameKeyword::Sint => TransmuteTarget::Sint,
                    ast::TypenameKeyword::Flpt => TransmuteTarget::Flpt,
                    ast::TypenameKeyword::Char => TransmuteTarget::Char,
                    ast::TypenameKeyword::Text => TransmuteTarget::Text,

                    ast::TypenameKeyword::Nevr => {
                        let kind = DiagnosticKind::Other {
                            severity: Severity::Error,
                            category: crate::error::DiagnosticCategory::StaticAnalysis,
                            msg: format!(
                                "cannot transmute to `{}`",
                                match t.ty {
                                    ast::TypenameKeyword::Nevr => "nevr",
                                    _ => unreachable!(),
                                }
                            ),
                            inline: None,
                            refs: Vec::new(),
                            help: Some(match t.ty {
                                ast::TypenameKeyword::Nevr => {
                                    "`nevr` is a representation of unreachable code, it is even less real than `none`; transmutation to it is undefined".to_owned()
                                }
                                _ => unreachable!(),
                            }),
                        };
                        diagnostics.push(Diagnostic::new(t.span().within_file(file), kind));
                        return Err(CheckDiagnostics);
                    }
                },
                ast::TypeExpr::Instance(_) => todo!("transmutation to Instance"),
                ast::TypeExpr::Fallible(_) => todo!("transmutation to Fallible"),
                ast::TypeExpr::Ref(_) => todo!("transmutation to Ref"),
                ast::TypeExpr::View(_) => todo!("transmutation to View"),
                ast::TypeExpr::Assoc(_) => todo!("transmutation to Assoc"),
                ast::TypeExpr::FunPtr(_) => todo!("transmutation to FunPtr"),
                ast::TypeExpr::Opaque(_) => todo!("transmutation to Opaque"),
                ast::TypeExpr::Group(_) => todo!("should be unraveled"),
            }),
        });

        let value = match value.finalize(funcs, calls, source, file, env, diagnostics)? {
            Unreachable => return Ok(Unreachable),
            Reachable(x) => x,
        };
        let args = Box::from([value]);

        Ok(Reachable(mir::Expr::Operation(mir::Operation {
            what,
            args,
        })))
    }
}

impl<T: FinalPass> Finalize for ast::Unary<T> {
    type Output = Reach<mir::Expr>;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncInfo>,
        calls: &mut BTreeMap<FunId, usize>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        use crate::lex::token::Operator;
        let Self {
            op,
            op_span: _,
            operand,
            side: _,
        } = self;
        let operand = match operand.finalize(funcs, calls, source, file, env, diagnostics)? {
            Unreachable => return Ok(Unreachable),
            Reachable(x) => x,
        };
        let args = Box::from([operand]);

        let what = mir::Callable::Builtin(match op {
            Operator::Not => mir::BuiltinOp::Not,
            Operator::Exists => mir::BuiltinOp::Exists,
            Operator::Incr => mir::BuiltinOp::Incr,
            Operator::Neg => mir::BuiltinOp::Neg,
            Operator::Decr => mir::BuiltinOp::Decr,
            Operator::Coalesce => mir::BuiltinOp::Coalesce,
            Operator::Ref => mir::BuiltinOp::Ref,
            Operator::Dot => todo!("mir Dot operator"),
            Operator::Szof => mir::BuiltinOp::Szof,

            _ => unimplemented!("`{op}` ({op:?}) is not a unary operator"),
        });

        Ok(Reachable(mir::Expr::Operation(mir::Operation {
            what,
            args,
        })))
    }
}

impl<T: FinalPass> Finalize for ast::Subscript<T> {
    /// [`Unreachable`] if the array or index is.
    type Output = Reach<mir::Expr>;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncInfo>,
        calls: &mut BTreeMap<FunId, usize>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            arr,
            open: _,
            index,
            close: _,
        } = self;
        let arr = match arr.finalize(funcs, calls, source, file, env, diagnostics)? {
            Unreachable => return Ok(Unreachable),
            Reachable(x) => x,
        };
        let idx = match index.finalize(funcs, calls, source, file, env, diagnostics)? {
            Unreachable => return Ok(Unreachable),
            Reachable(x) => x,
        };
        Ok(Reachable(mir::Expr::Operation(mir::Operation {
            what: mir::Callable::Builtin(mir::BuiltinOp::Index),
            args: Box::from([arr, idx]),
        })))
    }
}

impl<T: FinalPass> Finalize for ast::FnCall<T> {
    /// [`Unreachable`] if the functor or any argument is.
    type Output = Reach<mir::Expr>;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncInfo>,
        calls: &mut BTreeMap<FunId, usize>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            fun,
            open: _,
            args,
            close: _,
        } = self;
        let mut arg_exprs = Vec::with_capacity(args.len());
        let what = match fun {
            ast::Expr::Directive(x) => x
                .finalize(funcs, calls, source, file, env, diagnostics)
                .map(mir::Callable::Builtin)?,

            ast::Expr::Variable(ast::Variable {
                path,
                ident,
                id: (id, _),
            }) => {
                let id = env.get_fun_id(id);
                *calls.entry(id).or_default() += 1;
                funcs
                    .entry(id)
                    .or_default()
                    .called_by
                    .insert(ident.within_file(file));
                mir::Callable::UserDefined(id)
            }

            _ => {
                // TODO: track as a call!
                arg_exprs.push(
                    match fun.finalize(funcs, calls, source, file, env, diagnostics)? {
                        Unreachable => return Ok(Unreachable),
                        Reachable(x) => x,
                    },
                );
                mir::Callable::Builtin(mir::BuiltinOp::Call)
            }
        };
        for arg in args {
            arg_exprs.push(
                match arg.finalize(funcs, calls, source, file, env, diagnostics)? {
                    Unreachable => return Ok(Unreachable),
                    Reachable(x) => x,
                },
            );
        }
        Ok(Reachable(mir::Expr::Operation(mir::Operation {
            what,
            args: arg_exprs.into_boxed_slice(),
        })))
    }
}

impl Finalize for ast::Directive {
    type Output = mir::BuiltinOp;

    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncInfo>,
        _calls: &mut BTreeMap<FunId, usize>,
        _source: &SourceMap,
        _file: FileId,
        _env: &mut StaticEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self { kw, kw_span: _ } = self;
        Ok(match kw {
            ast::DirectiveKw::Inpt => mir::BuiltinOp::Inpt,
            ast::DirectiveKw::Prnt => mir::BuiltinOp::Prnt,
            ast::DirectiveKw::Read => mir::BuiltinOp::Read,
            ast::DirectiveKw::Wrte => mir::BuiltinOp::Wrte,
            ast::DirectiveKw::New => mir::BuiltinOp::New,
            ast::DirectiveKw::Rsz => mir::BuiltinOp::Rsz,
            ast::DirectiveKw::Gro => mir::BuiltinOp::Gro,
            ast::DirectiveKw::Del => mir::BuiltinOp::Del,
        })
    }
}

impl Finalize for LiteralValue {
    type Output = Reach<Value>;

    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncInfo>,
        _calls: &mut BTreeMap<FunId, usize>,
        _source: &SourceMap,
        _file: FileId,
        _env: &mut StaticEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        Ok(Reachable(match self {
            Self::None => Value::None,
            Self::Nevr => return Ok(Unreachable),
            Self::Bool(x) => Value::Bool(x),
            Self::Byte(x) => Value::Byte(x),
            Self::Uint(x) => Value::Uint(x),
            Self::Sint(x) => Value::Sint(x),
            Self::Flpt(x) => Value::Flpt(x),
            Self::Char(x) => Value::Char(x),
            Self::Text(x) => Value::Text(x),
        }))
    }
}

impl<T: FinalPass> Finalize for ast::Literal<T> {
    type Output = Reach<Value>;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncInfo>,
        calls: &mut BTreeMap<FunId, usize>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        self.val
            .finalize(funcs, calls, source, file, env, diagnostics)
    }
}

impl<T: FinalPass> Finalize for ast::Sequence<T> {
    type Output = Reach<mir::Expr>;

    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncInfo>,
        _calls: &mut BTreeMap<FunId, usize>,
        _source: &SourceMap,
        _file: FileId,
        _env: &mut StaticEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            open: _,
            items,
            close: _,
        } = self;
        todo!("mir sequence")
    }
}

#[cfg(false)]
impl Finalize for ast::LinkedDecl {
    type Output = mir::Expr;

    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncInfo>,
        _calls: &mut BTreeMap<FunId, usize>,
        _source: &SourceMap,
        _file: FileId,
        env: &mut StaticEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self { ident: _, id } = self;
        // TODO: why is a declaration being accessed??
        Ok(mir::Expr::Access(
            env.get_var_id(id).expect("declaration should be a var ID"),
        ))
    }
}

#[cfg(false)]
impl Finalize for ast::LinkedVar {
    type Output = mir::Expr;

    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncInfo>,
        _calls: &mut BTreeMap<FunId, usize>,
        _source: &SourceMap,
        _file: FileId,
        env: &mut StaticEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self { span: _, id } = self;
        Ok(env
            .get_var_id(id)
            // HACK: are function pointers seriously literals??
            .map_or_else(
                || mir::Expr::Literal(Value::Func(env.get_fun_id(id))),
                mir::Expr::Access,
            ))
    }
}

#[derive(Default)]
enum IfStmtIntoIter<T: ast::HirPass> {
    #[default]
    None,
    More(ast::IfStmt<T>),
    /// Excluding `If` variant
    Last(ast::BlockExpr<T>),
}

impl<S: ast::HirPass> IfStmtIntoIter<S> {
    const fn new(stmt: ast::IfStmt<S>) -> Self {
        Self::More(stmt)
    }

    /// Will always return [`None`] if there are more cases remaining
    fn default_case(self) -> Option<ast::BlockExpr<S>> {
        if let Self::Last(x) = self {
            debug_assert!(
                !matches!(x, ast::BlockExpr::If(_)),
                "Last should not be an if statment"
            );
            Some(x)
        } else {
            None
        }
    }
}

impl<S: ast::HirPass> Iterator for IfStmtIntoIter<S> {
    type Item = (ast::Expr<S>, ast::BlockStmt<S>);

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        if matches!(self, Self::More(_)) {
            let Self::More(x) = std::mem::take(self) else {
                unreachable!("guarded by matches!()")
            };
            let ast::IfStmt {
                kw: _,
                pred,
                then,
                or,
            } = x;
            if let Some(ast::OrStmt { kw: _, body }) = or {
                *self = match body {
                    ast::BlockExpr::If(x) => Self::More(*x),
                    x => Self::Last(x),
                };
            } else {
                // already handled by `take`
            }
            Some((pred, then))
        } else {
            None
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        match self {
            Self::None | Self::Last(_) => (0, Some(0)),
            Self::More(_) => (1, None),
        }
    }
}

impl<T: FinalPass> Finalize for ast::IfStmt<T> {
    /// [`Unreachable`] if the predicate is.
    type Output = Reach<mir::Branch>;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncInfo>,
        calls: &mut BTreeMap<FunId, usize>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let mut cases = Vec::new();
        let mut iter = IfStmtIntoIter::new(self);
        for (pred, then) in iter.by_ref() {
            let case = mir::Case {
                pred: match pred.finalize(funcs, calls, source, file, env, diagnostics)? {
                    Unreachable => return Ok(Unreachable),
                    Reachable(x) => x,
                },
                // TODO: investigate further optimizations regarding unreachable
                then: then
                    .finalize(funcs, calls, source, file, env, diagnostics)?
                    .0,
            };
            cases.push(case);
        }
        if let Some(default) = iter.default_case() {
            cases.push(mir::Case {
                pred: mir::Expr::Literal(Value::Bool(true)),
                // TODO: investigate further optimizations regarding unreachable
                then: default
                    .finalize(funcs, calls, source, file, env, diagnostics)?
                    .map(|x| {
                        if let mir::BlockExpr::Block(block) = x {
                            block
                        } else {
                            mir::Block {
                                stmts: Box::default(),
                                out: Some(Box::new(mir::Expr::Block(Box::new(x)))),
                            }
                        }
                    })
                    .reachable()
                    .unwrap_or_default(),
            });
        }
        Ok(Reachable(mir::Branch::Cases(mir::Cases {
            cases: cases.into_boxed_slice(),
        })))
    }
}

/// The most complex finalization by far
pub mod pick;

impl<T: FinalPass> Finalize for ast::LoopBlock<T> {
    type Output = mir::Loop;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncInfo>,
        calls: &mut BTreeMap<FunId, usize>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            label,
            kw,
            kind,
            block,
        } = self;
        match kind {
            ast::LoopKind::Loop => {
                let label = label.map(
                    |ast::ScopeLabel {
                         label:
                             ast::Label {
                                 dot: _,
                                 name: _,
                                 id,
                             },
                         colon: _,
                     }| env.get_lbl_id(id),
                );
                block
                    .finalize(funcs, calls, source, file, env, diagnostics)
                    .map(|(block, _)| mir::Loop { label, block })
            }

            ast::LoopKind::Cord => todo!("desugar cord"),

            ast::LoopKind::Rep { pred } => todo!("desugar rep"),

            ast::LoopKind::For { bind, in_kw, iter } => todo!("desugar for"),
        }
    }
}

impl<T: FinalPass> Finalize for ast::GiveStmt<T> {
    /// [`Unreachable`] if the value is.
    type Output = Reach<mir::Give>;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncInfo>,
        calls: &mut BTreeMap<FunId, usize>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            kw: _,
            value,
            semi: _,
        } = self;
        value
            .map(|x| x.finalize(funcs, calls, source, file, env, diagnostics))
            .transpose()
            .map(|x| {
                match x {
                    Some(x) => x,
                    None => Reachable(mir::Expr::default()),
                }
                .map(|value| mir::Give { value })
            })
    }
}

impl<T: FinalPass> Finalize for ast::FailStmt<T> {
    /// [`Unreachable`] if the value is.
    type Output = Reach<mir::Fail>;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncInfo>,
        calls: &mut BTreeMap<FunId, usize>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let span = self.span().within_file(file);
        let Self {
            kw: _,
            value,
            semi: _,
        } = self;
        value
            .map(|x| x.finalize(funcs, calls, source, file, env, diagnostics))
            .transpose()
            .map(|x| {
                match x {
                    Some(x) => x,
                    None => Reachable(mir::Expr::default()),
                }
                .map(|value| {
                    let src = source
                        .lookup_macro_recursive(span)
                        .last()
                        .map(|last| *last.origin())
                        .or_else(|| source.lookup_origin(span))
                        .unwrap_or(span);
                    mir::Fail {
                        src: src.display_loc(source).to_string(),
                        value,
                    }
                })
            })
    }
}

impl<T: FinalPass> Finalize for ast::SkipStmt<T> {
    type Output = mir::Skip;

    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncInfo>,
        _calls: &mut BTreeMap<FunId, usize>,
        _source: &SourceMap,
        _file: FileId,
        env: &mut StaticEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            kw: _,
            kw_span: _,
            label,
            semi: _,
        } = self;
        Ok(mir::Skip {
            label: label.map(
                |ast::Label {
                     dot: _,
                     name: _,
                     id,
                 }| env.get_lbl_id(id),
            ),
        })
    }
}

impl<T: FinalPass> Finalize for ast::DoneStmt<T> {
    /// [`Unreachable`] if the value is.
    type Output = Reach<mir::Done>;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncInfo>,
        calls: &mut BTreeMap<FunId, usize>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            kw: _,
            label,
            value,
            semi: _,
        } = self;
        let label = label.map(
            |ast::Label {
                 dot: _,
                 name: _,
                 id,
             }| env.get_lbl_id(id),
        );
        value
            .map(|x| x.finalize(funcs, calls, source, file, env, diagnostics))
            .transpose()
            .map(|x| {
                match x {
                    Some(x) => x,
                    None => Reachable(mir::Expr::default()),
                }
                .map(|value| mir::Done { label, value })
            })
    }
}

impl<T: FinalPass> Finalize for ast::BlockStmt<T> {
    /// Boolean indicates whether [`Unreachable`] was encountered
    type Output = (mir::Block, bool);

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncInfo>,
        calls: &mut BTreeMap<FunId, usize>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            open: _,
            body,
            out,
            close: _,
        } = self;
        let (stmts, out, has_unreachable) = finalize_decls::<_, Vec<_>, _>(
            body,
            out.map(|x| *x),
            funcs,
            calls,
            source,
            file,
            env,
            diagnostics,
        )?;
        Ok((
            mir::Block {
                stmts: stmts.into_boxed_slice(),
                out: out.map(Box::new),
            },
            has_unreachable,
        ))
    }
}
