use crate::{
    analyzer::{
        scope::hir,
        static_env::{LabelId, VarId, scope::ScopeEnvironment},
    },
    error::{CheckDiagnostics, Diagnostic, DiagnosticKind, Severity, inline::CodeRef},
    exec::{EnvId, FunId, LblId, Value, funcs::FuncTable, mir},
    lex::token::{Operator, keyword::Keyword, punc::OpSide},
    src_code::{
        map::SourceMap,
        span::{FileId, Span},
    },
    types::{byte, sint, uint},
    util::OrAllErrsExt as _,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet, VecDeque},
    range::RangeInclusive,
};

// TODO: this skips a lot of passes

#[expect(clippy::unused_self, reason = "will be used in the future")]
impl ScopeEnvironment {
    const fn get_env_id(&self, id: VarId) -> EnvId {
        EnvId(id.get())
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
enum FuncIntent {
    Expecting(HashSet<Span>),
    Defined(mir::Func),
}

impl Default for FuncIntent {
    fn default() -> Self {
        Self::Expecting(HashSet::new())
    }
}

pub fn finalize(
    hir: Vec<hir::HirUnit<hir::FinalPass>>,
    source: &SourceMap,
    env: &mut ScopeEnvironment,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<mir::Program, CheckDiagnostics> {
    let units = hir.into_iter();
    let (lo, hi) = units.size_hint();
    let mut stmts = Vec::with_capacity(hi.unwrap_or(lo));
    let mut funcs = BTreeMap::new();
    for unit in units {
        stmts.extend(finalize_decls::<_, Vec<_>>(
            unit.decls,
            &mut funcs,
            source,
            unit.file,
            env,
            diagnostics,
        )?);
    }
    // TODO: compress IDs (would require rearranging them in all instances in the code :c)
    Ok(mir::Program {
        funs: funcs
            .into_iter()
            .map(|(id, def)| match def {
                FuncIntent::Expecting(calls) => {
                    for span in calls {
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
                FuncIntent::Defined(def) => Ok((id, def)),
            })
            .collect_or_acc_errs::<Vec<_>, _>()
            .map(FuncTable::from_iter)?,
        stmts: stmts.into_boxed_slice(),
    })
}

fn finalize_decls<I, A>(
    decls: I,
    funcs: &mut BTreeMap<FunId, FuncIntent>,
    source: &SourceMap,
    file: FileId,
    env: &mut ScopeEnvironment,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<A, CheckDiagnostics>
where
    I: IntoIterator<Item = hir::Decl<hir::FinalPass>>,
    A: Default + Extend<mir::Stmt>,
{
    let mut stmts = A::default();
    let mut decls = decls.into_iter();
    let (lo, hi) = decls.size_hint();
    stmts.extend_reserve(hi.unwrap_or(lo));
    while let Some(decl) = decls.next() {
        match decl {
            hir::Decl::Dfer(hir::DeclDfer { param, on_pop }) => {
                stmts.extend_one(mir::Stmt::Dfer(mir::Dfer {
                    ret_param: param.map(|x| env.get_env_id(x.var.0)),

                    on_pop: on_pop.finalize(funcs, source, file, env, diagnostics)?,

                    do_first: mir::Block {
                        stmts: finalize_decls::<_, Vec<_>>(
                            decls,
                            funcs,
                            source,
                            file,
                            env,
                            diagnostics,
                        )?
                        .into_boxed_slice(),
                        out: None,
                    },
                }));
                break;
            }

            x => stmts.extend(x.finalize(funcs, source, file, env, diagnostics)?),
        }
    }
    Ok(stmts)
}

impl hir::Decl<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Vec<mir::Stmt>, CheckDiagnostics> {
        match self {
            hir::Decl::Mod(_) | hir::Decl::Rec(_) => Ok(Vec::new()),

            hir::Decl::On(x) => x.finalize(funcs, source, file, env, diagnostics),
            hir::Decl::Cat(x) => x.finalize(funcs, source, file, env, diagnostics),
            hir::Decl::Fun(x) => x.finalize(funcs, source, file, env, diagnostics),

            hir::Decl::Uni(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(|x| Vec::from_iter(x.map(mir::Stmt::Expr))),
            hir::Decl::Let(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(|x| Vec::from_iter(x.map(mir::Stmt::Expr))),
            hir::Decl::Pvt(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(|x| Vec::from_iter(x.map(mir::Stmt::Expr))),

            hir::Decl::Dfer(_) => unimplemented!("should be handled by caller"),

            hir::Decl::Stmt(hir::Stmt::Block(x)) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(|x| x.stmts.to_vec()),

            hir::Decl::Stmt(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(|x| vec![x]),
        }
    }
}

impl hir::DeclOn<hir::FinalPass> {
    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncIntent>,
        _source: &SourceMap,
        _file: FileId,
        _env: &mut ScopeEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Vec<mir::Stmt>, CheckDiagnostics> {
        todo!()
    }
}

impl hir::DeclFun<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Vec<mir::Stmt>, CheckDiagnostics> {
        // TODO: everything else
        let Self {
            id: hir::LinkedDecl(id),
            generics,
            self_param,
            params,
            ret,
            iff,
            body,
        } = self;
        if let Some(body) = body {
            let id = env.get_fun_id(id);
            let body = body.finalize(funcs, source, file, env, diagnostics)?;
            funcs.insert(
                id,
                FuncIntent::Defined(mir::Func {
                    params: self_param
                        .map(|x| x.id)
                        .into_iter()
                        .chain(params.iter().map(|x| x.id))
                        .map(|id| env.get_env_id(id.0))
                        .collect(),
                    body,
                }),
            );
        } else {
            // abstract decl doesnt get inserted
        }
        // TODO: function bodies may contain globals or other definitions that need to be evaluated(?)
        Ok(Vec::new())
    }
}

impl hir::DeclCat<hir::FinalPass> {
    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncIntent>,
        _source: &SourceMap,
        _file: FileId,
        _env: &mut ScopeEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Vec<mir::Stmt>, CheckDiagnostics> {
        // TODO: evaluate discriminants(?)
        todo!()
    }
}

impl hir::DeclUni<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Option<mir::Expr>, CheckDiagnostics> {
        self.init
            .map(|x| {
                Ok(mir::Expr::Operation(mir::Operation {
                    what: mir::Callable::Builtin(mir::BuiltinOp::Assign),
                    args: Box::from([
                        self.id.finalize(funcs, source, file, env, diagnostics)?,
                        x.finalize(funcs, source, file, env, diagnostics)?,
                    ]),
                }))
            })
            .transpose()
    }
}

impl hir::DeclLet<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Option<mir::Expr>, CheckDiagnostics> {
        self.init
            .map(|x| {
                Ok(mir::Expr::Operation(mir::Operation {
                    what: mir::Callable::Builtin(mir::BuiltinOp::Assign),
                    args: Box::from([
                        self.id.finalize(funcs, source, file, env, diagnostics)?,
                        x.finalize(funcs, source, file, env, diagnostics)?,
                    ]),
                }))
            })
            .transpose()
    }
}

impl hir::DeclPvt<hir::FinalPass> {
    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncIntent>,
        _source: &SourceMap,
        _file: FileId,
        _env: &mut ScopeEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Option<mir::Expr>, CheckDiagnostics> {
        // may be converted to an immutable `uni` if large
        Ok(None)
    }
}

impl hir::Stmt<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Stmt, CheckDiagnostics> {
        match self {
            Self::Expr(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(mir::Stmt::Expr),

            Self::If(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(mir::Stmt::Branch),
            Self::Pick(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(mir::Stmt::Branch),

            Self::Loop(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(mir::Stmt::Loop),
            Self::Cord(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(mir::Stmt::Loop),
            Self::Rep(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(mir::Stmt::Loop),
            Self::For(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(mir::Stmt::Loop),

            Self::Give(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(mir::Stmt::Give),
            Self::Fail(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(mir::Stmt::Fail),
            Self::Done(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(mir::Stmt::Done),
            Self::Skip(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(mir::Stmt::Skip),

            Self::Block(_) => unimplemented!("should be handled by caller"),
        }
    }
}

impl hir::ExprStmt<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Expr, CheckDiagnostics> {
        let Self(expr) = self;
        // TODO: output none if followed by a semicolon
        expr.finalize(funcs, source, file, env, diagnostics)
    }
}

impl hir::Expr<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Expr, CheckDiagnostics> {
        match self {
            hir::Expr::Block(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(|x| mir::Expr::Block(Box::new(x))),

            hir::Expr::Binary(x) => x.finalize(funcs, source, file, env, diagnostics),
            hir::Expr::Conversion(x) => x.finalize(funcs, source, file, env, diagnostics),
            hir::Expr::Unary(x) => x.finalize(funcs, source, file, env, diagnostics),
            hir::Expr::Index(x) => x.finalize(funcs, source, file, env, diagnostics),
            hir::Expr::Call(x) => x.finalize(funcs, source, file, env, diagnostics),
            hir::Expr::Literal(x) => x.finalize(funcs, source, file, env, diagnostics),
            hir::Expr::Sequence(x) => x.finalize(funcs, source, file, env, diagnostics),
            hir::Expr::Variable(x) => x.finalize(funcs, source, file, env, diagnostics),

            hir::Expr::Directive(x) => {
                diagnostics.push(Diagnostic::new(
                    x.span.within_file(file),
                    DiagnosticKind::Other {
                        severity: Severity::Info,
                        category: crate::error::DiagnosticCategory::StaticAnalysis,
                        msg: format!(
                            "directives are builtin functions. this may look like a value, but it is equivalent to `{}()`",
                            match x.kind {
                                hir::DirectiveKind::Inpt => Keyword::Inpt,
                                hir::DirectiveKind::Prnt => Keyword::Prnt,
                                hir::DirectiveKind::Read => Keyword::Read,
                                hir::DirectiveKind::Wrte => Keyword::Wrte,
                            },
                        ),
                        inline: Some("possibly unclear evaluation"),
                        refs: Vec::new(),
                        help: None,
                    },
                ));
                Ok(mir::Expr::Operation(mir::Operation {
                    what: mir::Callable::Builtin(x.finalize(
                        funcs,
                        source,
                        file,
                        env,
                        diagnostics,
                    )?),
                    args: Box::default(),
                }))
            }
        }
    }
}

impl hir::BlockExpr<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::BlockExpr, CheckDiagnostics> {
        match self {
            Self::If(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(mir::BlockExpr::Branch),
            Self::Pick(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(mir::BlockExpr::Branch),

            Self::Loop(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(mir::BlockExpr::Loop),
            Self::Cord(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(mir::BlockExpr::Loop),
            Self::Rep(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(mir::BlockExpr::Loop),
            Self::For(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(mir::BlockExpr::Loop),

            Self::Block(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(mir::BlockExpr::Block),
        }
    }
}

impl hir::Binary<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Expr, CheckDiagnostics> {
        use crate::lex::token::Operator;
        let Self { op, lhs, rhs } = self;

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

            _ => todo!("not a binary operator"),
        });

        let lhs = lhs.finalize(funcs, source, file, env, diagnostics)?;
        let rhs = rhs.finalize(funcs, source, file, env, diagnostics)?;
        let args = Box::from([lhs, rhs]);

        Ok(mir::Expr::Operation(mir::Operation { what, args }))
    }
}

impl hir::Conversion<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Expr, CheckDiagnostics> {
        use crate::{
            exec::builtin_op::{BuiltinConversion, ErrorHandle, TransmuteTarget},
            lex::token::Operator,
        };
        let Self { op, value, target } = self;

        let what = mir::Callable::Builtin(match op {
            Operator::Convert => match target {
                // TODO: check
                x @ (hir::TypeExpr::Primitive(_)
                | hir::TypeExpr::Fallible(hir::FallType {
                    then_ty: hir::TypeExpr::Primitive(_),
                    ty: _,
                })) => {
                    let (t, or) = match x {
                        hir::TypeExpr::Primitive(t) => (t, None),

                        hir::TypeExpr::Fallible(hir::FallType {
                            then_ty: hir::TypeExpr::Primitive(t),
                            ty,
                        }) => (t, Some(ty)),

                        _ => unreachable!(),
                    };
                    let target = match t {
                        hir::PrimitiveType::None => todo!("error: cannot convert to `none`"),
                        hir::PrimitiveType::Nevr => todo!("error: cannot convert to `nevr`"),
                        hir::PrimitiveType::Fail => todo!("error: cannot convert to `fail`"),
                        hir::PrimitiveType::Bool => BuiltinConversion::Bool,
                        hir::PrimitiveType::Byte => BuiltinConversion::Byte,
                        hir::PrimitiveType::Uint => BuiltinConversion::Uint,
                        hir::PrimitiveType::Sint => BuiltinConversion::Sint,
                        hir::PrimitiveType::Flpt => BuiltinConversion::Flpt,
                        hir::PrimitiveType::Char => BuiltinConversion::Char,
                        hir::PrimitiveType::Text => BuiltinConversion::Text,
                    };

                    mir::BuiltinOp::Convert(
                        target,
                        or.map_or(
                            // TODO: static analysis should error if this isn't explicit
                            ErrorHandle::Panic,
                            |t| match t {
                                hir::OrType::None => ErrorHandle::Empty,
                                hir::OrType::Fail => ErrorHandle::Error,
                                hir::OrType::Nevr => ErrorHandle::Panic,
                            },
                        ),
                    )
                }
                hir::TypeExpr::Instance(_) => todo!("conversion to Instance"),
                hir::TypeExpr::Fallible(_) => todo!("conversion to non-primitive Fallible"),
                hir::TypeExpr::Ref(_) => todo!("conversion to Ref"),
                hir::TypeExpr::View(_) => todo!("conversion to View"),
                hir::TypeExpr::Assoc(_) => todo!("conversion to Assoc"),
                hir::TypeExpr::FunPtr(_) => todo!("conversion to FunPtr"),
                hir::TypeExpr::Opaque(_) => todo!("conversion to Opaque"),
            },

            Operator::Transmute => mir::BuiltinOp::Transmute(match target {
                hir::TypeExpr::Primitive(t) => match t {
                    hir::PrimitiveType::None => TransmuteTarget::None,
                    hir::PrimitiveType::Nevr => todo!("error: cannot convert to `nevr`"),
                    hir::PrimitiveType::Fail => TransmuteTarget::Fail,
                    hir::PrimitiveType::Bool => TransmuteTarget::Bool,
                    hir::PrimitiveType::Byte => TransmuteTarget::Byte,
                    hir::PrimitiveType::Uint => TransmuteTarget::Uint,
                    hir::PrimitiveType::Sint => TransmuteTarget::Sint,
                    hir::PrimitiveType::Flpt => TransmuteTarget::Flpt,
                    hir::PrimitiveType::Char => TransmuteTarget::Char,
                    hir::PrimitiveType::Text => TransmuteTarget::Text,
                },
                hir::TypeExpr::Instance(_) => todo!("transmutation to Instance"),
                hir::TypeExpr::Fallible(_) => todo!("transmutation to Fallible"),
                hir::TypeExpr::Ref(_) => todo!("transmutation to Ref"),
                hir::TypeExpr::View(_) => todo!("transmutation to View"),
                hir::TypeExpr::Assoc(_) => todo!("transmutation to Assoc"),
                hir::TypeExpr::FunPtr(_) => todo!("transmutation to FunPtr"),
                hir::TypeExpr::Opaque(_) => todo!("transmutation to Opaque"),
            }),

            _ => todo!("not a conversion operator"),
        });

        let value = value.finalize(funcs, source, file, env, diagnostics)?;
        // TODO
        // let target = target.finalize(funcs, source, file, env, diagnostics)?;
        let args = Box::from([value]);

        Ok(mir::Expr::Operation(mir::Operation { what, args }))
    }
}

impl hir::Unary<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Expr, CheckDiagnostics> {
        use crate::lex::token::Operator;
        let Self {
            op,
            operand,
            side: _,
        } = self;
        let operand = operand.finalize(funcs, source, file, env, diagnostics)?;
        let args = Box::from([operand]);

        let what = mir::Callable::Builtin(match op {
            Operator::Not => mir::BuiltinOp::Not,
            Operator::Exists => mir::BuiltinOp::Exists,
            Operator::Incr => mir::BuiltinOp::Incr,
            Operator::Neg => mir::BuiltinOp::Neg,
            Operator::Decr => mir::BuiltinOp::Decr,
            Operator::Coalesce => todo!("mir Coalesce operator"),
            Operator::Ref => todo!("mir Ref operator"),
            Operator::Dot => todo!("mir Dot operator"),
            Operator::Szof => mir::BuiltinOp::Szof,

            _ => todo!("not a unary operator"),
        });

        Ok(mir::Expr::Operation(mir::Operation { what, args }))
    }
}

impl hir::Subscript<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Expr, CheckDiagnostics> {
        let Self { arr, idx } = self;
        Ok(mir::Expr::Operation(mir::Operation {
            what: mir::Callable::Builtin(mir::BuiltinOp::Index),
            args: Box::from([
                arr.finalize(funcs, source, file, env, diagnostics)?,
                idx.finalize(funcs, source, file, env, diagnostics)?,
            ]),
        }))
    }
}

impl hir::FnCall<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Expr, CheckDiagnostics> {
        let Self { fun, args } = self;
        let what = match fun {
            hir::Expr::Block(_)
            | hir::Expr::Binary(_)
            | hir::Expr::Conversion(_)
            | hir::Expr::Unary(_)
            | hir::Expr::Index(_)
            | hir::Expr::Call(_) => todo!("indirect call"),

            hir::Expr::Directive(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(mir::Callable::Builtin)?,

            hir::Expr::Variable(hir::LinkedVar { span, id }) => {
                let id = env.get_fun_id(id);
                // insert [`None`] into the table (but don't overwrite if there is already something)
                // to indicate intent to call, so we can error if it is never defined
                if let FuncIntent::Expecting(uses) = funcs.entry(id).or_default() {
                    uses.insert(span.within_file(file));
                }
                mir::Callable::UserDefined(id)
            }

            hir::Expr::Literal(_) => todo!("error: can't call literal"),
            hir::Expr::Sequence(_) => todo!("error: can't call array"),
        };
        Ok(mir::Expr::Operation(mir::Operation {
            what,
            args: args
                .into_iter()
                .map(|x| x.finalize(funcs, source, file, env, diagnostics))
                .collect::<Result<_, _>>()?,
        }))
    }
}

impl hir::Directive {
    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncIntent>,
        _source: &SourceMap,
        _file: FileId,
        _env: &mut ScopeEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::BuiltinOp, CheckDiagnostics> {
        let Self { span: _, kind } = self;
        Ok(match kind {
            hir::DirectiveKind::Inpt => mir::BuiltinOp::Inpt,
            hir::DirectiveKind::Prnt => mir::BuiltinOp::Prnt,
            hir::DirectiveKind::Read => mir::BuiltinOp::Read,
            hir::DirectiveKind::Wrte => mir::BuiltinOp::Wrte,
        })
    }
}

impl hir::LinkedLiteralValue {
    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncIntent>,
        _source: &SourceMap,
        _file: FileId,
        _env: &mut ScopeEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Expr, CheckDiagnostics> {
        Ok(mir::Expr::Literal(match self {
            Self::None => Value::None,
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

impl hir::LinkedLiteral {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Expr, CheckDiagnostics> {
        self.val.finalize(funcs, source, file, env, diagnostics)
    }
}

impl hir::Sequence<hir::FinalPass> {
    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncIntent>,
        _source: &SourceMap,
        _file: FileId,
        _env: &mut ScopeEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Expr, CheckDiagnostics> {
        let Self { items } = self;
        todo!("mir sequence")
    }
}

impl hir::LinkedDecl {
    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncIntent>,
        _source: &SourceMap,
        _file: FileId,
        env: &mut ScopeEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Expr, CheckDiagnostics> {
        let Self(id) = self;
        Ok(mir::Expr::Access(env.get_env_id(id)))
    }
}

impl hir::LinkedVar {
    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncIntent>,
        _source: &SourceMap,
        _file: FileId,
        env: &mut ScopeEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Expr, CheckDiagnostics> {
        let Self { span: _, id } = self;
        Ok(mir::Expr::Access(env.get_env_id(id)))
    }
}

#[derive(Default)]
enum IfStmtIntoIter<S: hir::HirPass> {
    #[default]
    None,
    More(hir::IfStmt<S>),
    Last(hir::BlockStmt<S>),
}

impl<S: hir::HirPass> IfStmtIntoIter<S> {
    const fn new(stmt: hir::IfStmt<S>) -> Self {
        Self::More(stmt)
    }

    /// Will always return [`None`] if there are more cases remaining
    fn default_case(self) -> Option<hir::BlockStmt<S>> {
        if let Self::Last(x) = self {
            Some(x)
        } else {
            None
        }
    }
}

impl<S: hir::HirPass> Iterator for IfStmtIntoIter<S> {
    type Item = (hir::Expr<S>, hir::BlockStmt<S>);

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        if matches!(self, Self::More(_)) {
            let Self::More(x) = std::mem::take(self) else {
                unreachable!("guarded by matches!()")
            };
            let hir::IfStmt { pred, then, or } = x;
            if let Some(or) = or {
                *self = match *or {
                    hir::OrStmt::More(x) => Self::More(x),
                    hir::OrStmt::Last(x) => Self::Last(x),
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

impl hir::IfStmt<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Branch, CheckDiagnostics> {
        let mut cases = Vec::new();
        let mut iter = IfStmtIntoIter::new(self);
        for (pred, then) in iter.by_ref() {
            let case = mir::Case {
                pred: pred.finalize(funcs, source, file, env, diagnostics)?,
                then: then.finalize(funcs, source, file, env, diagnostics)?,
            };
            cases.push(case);
        }
        if let Some(default) = iter.default_case() {
            cases.push(mir::Case {
                pred: mir::Expr::Literal(Value::Bool(true)),
                then: default.finalize(funcs, source, file, env, diagnostics)?,
            });
        }
        Ok(mir::Branch::Cases(mir::Cases {
            cases: cases.into_boxed_slice(),
        }))
    }
}

impl hir::PickExpr<hir::FinalPass> {
    // TODO: this is huge and extremely complex
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Branch, CheckDiagnostics> {
        use hir::LinkedLiteralValue as LitVal;
        let Self { expr, arms } = self;
        let expr = expr.finalize(funcs, source, file, env, diagnostics)?;
        // the `usize` is index into `thens`
        let mut pats: Vec<(hir::PickPatternValue<hir::FinalPass>, usize)> = Vec::new();
        let mut thens: Vec<mir::Block> = Vec::new();
        let mut default_arm: Option<(hir::LinkedDecl, mir::Block)> = None;
        // simultaneously sorts, flattens, and deduplicates patterns
        for arm in arms {
            let hir::PickArm { pat, expr } = arm;
            let expr = expr.finalize(funcs, source, file, env, diagnostics)?;
            match pat {
                hir::PickPattern::Values(hir::OrPattern { options }) => {
                    let id = thens.len(); // the position of the to-be-pushed `then`; not a valid index yet!
                    let mut kept_any = false;
                    for option in options {
                        match &option {
                            hir::PickPatternValue::Constant(_) => todo!("non-literal pick"),

                            hir::PickPatternValue::Literal(seek) => {
                                // build a sorted vec (can't use a `BTree` because it isn't realistic to have an `Ord` implementation for these)
                                match pats.binary_search_by(|(probe, _)| match probe {
                                    hir::PickPatternValue::Constant(_) => todo!("non-literal pick"),

                                    hir::PickPatternValue::Literal(probe) => {
                                        match (&probe.val, &seek.val) {
                                            (a @ LitVal::None, b) | (a, b @ LitVal::None) => {
                                                matches!(a, LitVal::None)
                                                    .cmp(&matches!(b, LitVal::None))
                                                    // reverse ording because `none` should always be first
                                                    // TODO: is this actually useful? we negate the `!!` elsewhere...
                                                    .reverse()
                                            }

                                            (LitVal::Bool(a), LitVal::Bool(b)) => a.cmp(b),
                                            (LitVal::Byte(a), LitVal::Byte(b)) => a.cmp(b),
                                            (LitVal::Uint(a), LitVal::Uint(b)) => a.cmp(b),
                                            (LitVal::Sint(a), LitVal::Sint(b)) => a.cmp(b),
                                            (LitVal::Char(a), LitVal::Char(b)) => a.cmp(b),
                                            (LitVal::Text(a), LitVal::Text(b)) => a.cmp(b),

                                            (LitVal::Flpt(_), _) | (_, LitVal::Flpt(_)) => {
                                                unimplemented!("cannot jump with floats")
                                            }

                                            (
                                                LitVal::Bool(_)
                                                | LitVal::Byte(_)
                                                | LitVal::Uint(_)
                                                | LitVal::Sint(_)
                                                | LitVal::Char(_)
                                                | LitVal::Text(_),
                                                _,
                                            ) => todo!("multi-type jump table"),
                                        }
                                    }
                                }) {
                                    // already in the list
                                    Ok(i) => {
                                        #[expect(
                                            clippy::indexing_slicing,
                                            reason = "binary_search_by should give valid indices on Ok"
                                        )]
                                        let existing = &pats[i];
                                        let span = match option {
                                            hir::PickPatternValue::Literal(x) => {
                                                x.span.within_file(file)
                                            }
                                            hir::PickPatternValue::Constant(_) => {
                                                todo!("non-literal jump table")
                                            }
                                        };
                                        let prev_span = match &existing.0 {
                                            hir::PickPatternValue::Literal(x) => {
                                                x.span.within_file(file)
                                            }
                                            hir::PickPatternValue::Constant(_) => {
                                                todo!("non-literal jump table")
                                            }
                                        };
                                        diagnostics.push(Diagnostic::new(
                                            span,
                                            DiagnosticKind::Other {
                                                severity: Severity::Warning,
                                                category: crate::error::DiagnosticCategory::StaticAnalysis,
                                                msg: "unreachable pattern".to_owned(),
                                                inline: Some("no value can reach this"),
                                                refs: [CodeRef::new(Severity::Info, prev_span, "already covered by this pattern")].to_vec(),
                                                help: Some("consider removing this arm, changing its pattern, or rearranging the arm if it is a subset of another arm".to_owned()),
                                            },
                                        ));
                                    }

                                    // not in the list
                                    Err(idx) => {
                                        pats.insert(idx, (option, id));
                                        kept_any = true;
                                    }
                                }
                            }
                        }
                    }
                    // now `id` is valid
                    if kept_any {
                        thens.push(expr);
                    }
                }

                hir::PickPattern::Default(pat) => {
                    if let Some((existing, _)) = &default_arm {
                        // in this case, the pick arm IS the declaration, so this will be the location of the pick pattern
                        let span = env
                            .get_decl(pat.0)
                            .expect("passes should not provide an invalid decl ID")
                            .decl;
                        let prev_span = env
                            .get_decl(existing.0)
                            .expect("passes should not provide an invalid decl ID")
                            .decl;
                        diagnostics.push(Diagnostic::new(
                            span,
                            DiagnosticKind::Other {
                                severity: Severity::Warning,
                                category: crate::error::DiagnosticCategory::StaticAnalysis,
                                msg: "unreachable pattern".to_owned(),
                                inline: Some("no value can reach this"),
                                refs: [CodeRef::new(Severity::Info, prev_span, "already covered by this pattern")].to_vec(),
                                help: Some("consider removing this arm, changing its pattern, or rearranging the arm if it is a subset of another arm".to_owned()),
                            },
                        ));
                    } else {
                        default_arm = Some((pat, expr));
                    }
                }
            }
        }
        // default is always last
        let default_param = default_arm.map(|(param, then)| {
            thens.push(then);
            env.get_env_id(param.0)
        });

        // CURRENT IMPLEMENTATION: all arms must be literals of the same type.
        // patterns are sorted and unique.

        #[expect(clippy::items_after_statements, reason = "big fn + only relevant here")]
        trait StepSize: Sized {
            const ONE: Self;
        }
        macro_rules! impl_unstep {
            ($($Type:ty),* $(,)?) => {$(
                impl StepSize for $Type {
                    const ONE: Self = 1;
                }
            )*};
        }
        impl_unstep!(
            u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize,
        );
        fn is_adjacent<T>(a: &T, b: &T) -> bool
        where
            T: Copy
                + StepSize
                + std::ops::Sub<Output: PartialEq<T>>
                // #[cfg(debug_assertions)]
                + std::fmt::Display
                + PartialOrd,
        {
            debug_assert!(
                a < b,
                "`pats` should be sorted and deduped, which implies no element should be >= the element that follows it\
                \n  left: {a}\
                \n right: {b}"
            );
            #[expect(
                clippy::arithmetic_side_effects,
                reason = "for integers `a` and `b`: `a < b` implies `a <= b - 1`, so since `a` exists, `b - 1` exists."
            )]
            (*b - T::ONE == *a)
        }

        let (pats, mut intermediate) = <(Vec<_>, Vec<_>)>::from_iter(pats); // unzip
        if default_param.is_some() {
            let then_count = thens.len();
            debug_assert!(
                then_count > 0,
                "existence of `default_param` should imply at least 1 element in `thens`"
            );
            #[expect(clippy::arithmetic_side_effects, reason = "see assertion")]
            intermediate.push(then_count - 1);
        }

        if cfg!(debug_assertions) {
            debug_assert_eq!(
                intermediate.len(),
                pats.len().strict_add(usize::from(default_param.is_some())),
                "remap should have as many inputs as patterns\
                \n intermediate: {intermediate:?}"
            );
            if let Some(max) = intermediate.iter().copied().max() {
                if cfg!(debug_assertions) {
                    debug_assert_eq!(
                        max.checked_add(1).expect("should be an index in `thens`, so adding 1 would make it the length of `thens`"),
                        thens.len(),
                        "remap should have as many outputs as thens\
                        \n intermediate: {intermediate:?}"
                    );
                }
                for i in 0..max {
                    debug_assert!(
                        intermediate.contains(&i),
                        "should not contain gaps; every case should be reachable. unreachable: {i}"
                    );
                }
            }
        }

        // arrange the ouputs in the same order as the inputs
        if !intermediate.is_sorted() {
            // all that's needed to make it an identity is for it to be sorted
            thens = intermediate
                .iter()
                .map(|&i| {
                    #[expect(
                        clippy::indexing_slicing,
                        reason = "intermediate should have as many outputs as thens"
                    )]
                    std::mem::take(&mut thens[i])
                })
                .collect();
            intermediate.sort_unstable();
        }

        // because there are no gaps, proving the list is sorted and unique is enough to prove it is an identity.
        // we just sorted `intermediate`, so now we only need to prove the elements are unique.
        let remap = if intermediate.array_windows::<2>().any(|&[a, b]| a == b) {
            // non-unique
            Some(mir::JumpRemap::build(&intermediate))
        } else {
            // unique - remap is identity
            None
        };

        #[cfg(all(debug_assertions, false))]
        println!("patterns: {pats:#?}");
        let transformer = match pats
            .first() // determine the type of the pattern
            .expect("no patterns; should be caught by parser")
        {
            hir::PickPatternValue::Literal(x) => match &x.val {
                LitVal::None => mir::JumpLookup::None,

                LitVal::Bool(_) => {
                    todo!("bool jump table - need to check if every case is covered")
                }

                LitVal::Byte(_) => mir::JumpLookup::Bytes(mir::JumpClusters::<byte>::new(
                    pats.into_iter()
                        .map(|x| match x {
                            hir::PickPatternValue::Literal(x) => {
                                if let LitVal::Byte(x) = x.val {
                                    x
                                } else {
                                    todo!("multi-type jump table")
                                }
                            }
                            hir::PickPatternValue::Constant(_) => todo!("non-literal jump table"),
                        })
                        .collect::<Vec<byte>>()
                        .as_slice(),
                    is_adjacent,
                    |range| {
                        debug_assert!(range.last >= range.start, "ranges should be ordered");
                        #[expect(
                            clippy::arithmetic_side_effects,
                            reason = "`a >= b` guarantees `a - b` will not underflow"
                        )]
                        let n = usize::from(range.last - range.start);
                        n + 1 // came from an integer smaller than usize, so the successor guaranteed to fit
                    },
                )),

                LitVal::Uint(_) => mir::JumpLookup::Uints(mir::JumpClusters::<uint>::new(
                    pats.into_iter()
                        .map(|x| match x {
                            hir::PickPatternValue::Literal(x) => {
                                if let LitVal::Uint(x) = x.val {
                                    x
                                } else {
                                    todo!("multi-type jump table")
                                }
                            }
                            hir::PickPatternValue::Constant(_) => todo!("non-literal jump table"),
                        })
                        .collect::<Vec<uint>>()
                        .as_slice(),
                    is_adjacent,
                    |range| {
                        debug_assert!(range.last >= range.start, "ranges should be ordered");
                        #[expect(
                            clippy::arithmetic_side_effects,
                            reason = "`a >= b` guarantees `a - b` will not underflow"
                        )]
                        let n = range.last - range.start;
                        n.checked_add(1).expect("range covers every integer") // TODO: make this a diagnostic or convert it to a tautology or something
                    },
                )),

                LitVal::Sint(_) => mir::JumpLookup::Sints(mir::JumpClusters::<sint>::new(
                    pats.into_iter()
                        .map(|x| match x {
                            hir::PickPatternValue::Literal(x) => {
                                if let LitVal::Sint(x) = x.val {
                                    x
                                } else {
                                    todo!("multi-type jump table")
                                }
                            }
                            hir::PickPatternValue::Constant(_) => todo!("non-literal jump table"),
                        })
                        .collect::<Vec<sint>>()
                        .as_slice(),
                    is_adjacent,
                    |range| {
                        debug_assert!(range.last >= range.start, "ranges should be ordered");
                        // TODO: make this a diagnostic or convert it to a tautology or something
                        assert_ne!(
                            range,
                            RangeInclusive {
                                start: sint::MIN,
                                last: sint::MAX
                            },
                            "range covers every integer"
                        );
                        #[expect(
                            clippy::arithmetic_side_effects,
                            reason = "`a >= b` guarantees `a - b` will not underflow"
                        )]
                        let n = usize::try_from(range.last - range.start).expect("");
                        n.checked_add(1).expect("range covers every integer") // TODO: make this a diagnostic or convert it to a tautology or something
                    },
                )),

                LitVal::Char(_) => mir::JumpLookup::Chars(mir::JumpClusters::<u32>::new(
                    pats.into_iter()
                        .map(|x| match x {
                            hir::PickPatternValue::Literal(x) => {
                                if let LitVal::Char(x) = x.val {
                                    x.to_u32()
                                } else {
                                    todo!("multi-type jump table")
                                }
                            }
                            hir::PickPatternValue::Constant(_) => todo!("non-literal jump table"),
                        })
                        .collect::<Vec<u32>>()
                        .as_slice(),
                    is_adjacent,
                    // if you can't tell what this is doing: it's `range.len()` (`RangeInclusive` doesn't have a `len` method)
                    |range| {
                        debug_assert!(range.last >= range.start, "ranges should be ordered");
                        #[expect(
                            clippy::arithmetic_side_effects,
                            reason = "`a >= b` guarantees `a - b` will not underflow"
                        )]
                        let diff = range.last - range.start;
                        cfg_select! {
                            target_pointer_width = "16" => usize::try_from(diff)
                                .expect("too bad")
                                .checked_add(1)
                                .expect("darn"),

                            target_pointer_width = "32" => {
                                const {
                                    assert!(
                                        usize::BITS >= u32::BITS,
                                        "should have covered every case in which u32 is larger than usize",
                                    );
                                    assert!(
                                        usize::try_from(u32::MAX).is_ok(),
                                        "u32 -:> usize should be infallible for >=32-bit usize",
                                    );
                                }
                                #[expect(
                                    clippy::as_conversions,
                                    reason = "u32 can convert to usize without truncation if usize is at least 32 bits"
                                )]
                                let n = (diff as usize);
                                n.checked_add(1).expect("range covers every integer") // TODO: make this a diagnostic or convert it to a tautology or something
                            }

                            _ => {
                                const {
                                    assert!(
                                        usize::BITS > u32::BITS,
                                        "should have covered every case in which u32 is larger than usize",
                                    );
                                    assert!(
                                        usize::try_from(u32::MAX).is_ok(),
                                        "u32 -:> usize should be infallible for >=32-bit usize",
                                    );
                                }
                                #[expect(
                                    clippy::as_conversions,
                                    reason = "u32 can convert to usize without truncation if usize is at least 32 bits"
                                )]
                                let n = diff as usize;
                                n + 1 // came from an integer smaller than usize, so the successor guaranteed to fit
                            }
                        }
                    },
                )),

                LitVal::Text(_) => mir::JumpLookup::Strings(mir::TextJumpTable::new(
                    &pats
                        .into_iter()
                        .map(|x| match x {
                            hir::PickPatternValue::Literal(x) => {
                                if let LitVal::Text(x) = x.val {
                                    x
                                } else {
                                    todo!("multi-type jump table")
                                }
                            }
                            hir::PickPatternValue::Constant(_) => todo!("non-literal jump table"),
                        })
                        .collect::<BTreeSet<_>>(),
                )),

                LitVal::Flpt(_) => unimplemented!("cannot jump with floats"),
            },

            hir::PickPatternValue::Constant(_) => todo!("non-literal jump table"),
        };

        Ok(mir::Branch::Table(mir::JumpTable {
            expr,
            transformer,
            remap,
            default_var: default_param,
            thens: thens.into_boxed_slice(),
        }))
    }
}

impl hir::LoopStmt<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Loop, CheckDiagnostics> {
        let Self { label, body } = self;
        let label = label.map(|hir::LinkedLabel(id)| env.get_lbl_id(id));
        body.finalize(funcs, source, file, env, diagnostics)
            .map(|block| mir::Loop { label, block })
    }
}

impl hir::CordStmt<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Loop, CheckDiagnostics> {
        let Self { label, mut body } = self;
        body.decls
            .push_back(hir::Decl::Stmt(hir::Stmt::Done(hir::DoneStmt {
                // only escape this loop
                label: None,
                // TBD: should this output the previous statement value?
                expr: None,
            })));
        hir::LoopStmt { label, body }.finalize(funcs, source, file, env, diagnostics)
    }
}

impl hir::RepStmt<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Loop, CheckDiagnostics> {
        let Self {
            label,
            pred,
            mut body,
        } = self;
        body.decls
            .push_front(hir::Decl::Stmt(hir::Stmt::If(hir::IfStmt {
                pred: hir::Expr::Unary(Box::new(hir::Unary {
                    op: Operator::Not,
                    operand: pred,
                    side: OpSide::Prefix,
                })),
                then: hir::BlockStmt {
                    decls: VecDeque::from([hir::Decl::Stmt(hir::Stmt::Done(hir::DoneStmt {
                        // only escape this loop
                        label: None,
                        expr: None,
                    }))]),
                    out: None, // TODO: is this correct?
                },
                or: None,
            })));
        hir::LoopStmt { label, body }.finalize(funcs, source, file, env, diagnostics)
    }
}

impl hir::ForStmt<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Loop, CheckDiagnostics> {
        let Self {
            label,
            var: hir::BindingPattern { var },
            iter,
            mut body,
        } = self;
        // cant be `rep` because `rep` would put the predicate before everything the for loop inserts
        body.decls
            .push_front(hir::Decl::Stmt(hir::Stmt::If(hir::IfStmt {
                pred: hir::Expr::Unary(Box::new(hir::Unary {
                    op: Operator::Not,
                    operand: hir::Expr::Unary(Box::new(hir::Unary {
                        op: Operator::Exists,
                        operand: hir::Expr::Variable({
                            let id = var.0;
                            hir::LinkedVar {
                                span: env
                                    .get_decl(id)
                                    .expect("earlier pass should have declared")
                                    .decl
                                    .rel,
                                id,
                            }
                        }),
                        side: OpSide::Prefix,
                    })),
                    side: OpSide::Prefix,
                })),
                then: hir::BlockStmt {
                    decls: VecDeque::from([hir::Decl::Stmt(hir::Stmt::Done(hir::DoneStmt {
                        // only escape this loop
                        label: None,
                        expr: None,
                    }))]),
                    out: None, // TODO: is this correct?
                },
                or: None,
            })));
        body.decls.push_front(hir::Decl::Let(hir::DeclLet {
            id: var,
            ty: None,
            init: Some(hir::Expr::Unary(Box::new(hir::Unary {
                op: Operator::Incr,
                operand: iter,
                side: OpSide::Postfix,
            }))),
        }));
        hir::LoopStmt { label, body }.finalize(funcs, source, file, env, diagnostics)
    }
}

impl hir::GiveStmt<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Give, CheckDiagnostics> {
        Ok(mir::Give {
            value: self
                .expr
                .map(|x| x.finalize(funcs, source, file, env, diagnostics))
                .transpose()?
                .unwrap_or_default(),
        })
    }
}

impl hir::FailStmt<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Fail, CheckDiagnostics> {
        Ok(mir::Fail {
            value: self
                .expr
                .map(|x| x.finalize(funcs, source, file, env, diagnostics))
                .transpose()?
                .unwrap_or_default(),
        })
    }
}

impl hir::SkipStmt<hir::FinalPass> {
    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncIntent>,
        _source: &SourceMap,
        _file: FileId,
        env: &mut ScopeEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Skip, CheckDiagnostics> {
        let Self { label } = self;
        Ok(mir::Skip {
            label: label.map(|hir::LinkedLabel(id)| env.get_lbl_id(id)),
        })
    }
}

impl hir::DoneStmt<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Done, CheckDiagnostics> {
        let Self { label, expr } = self;
        Ok(mir::Done {
            label: label.map(|hir::LinkedLabel(id)| env.get_lbl_id(id)),
            value: expr
                .map(|x| x.finalize(funcs, source, file, env, diagnostics))
                .transpose()?
                .unwrap_or_default(),
        })
    }
}

impl hir::BlockStmt<hir::FinalPass> {
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut ScopeEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<mir::Block, CheckDiagnostics> {
        let Self { decls, out } = self;
        Ok(mir::Block {
            stmts: finalize_decls::<_, Vec<_>>(decls, funcs, source, file, env, diagnostics)?
                .into_boxed_slice(),
            out: out
                .map(|x| x.finalize(funcs, source, file, env, diagnostics))
                .transpose()?
                .map(Box::new),
        })
    }
}
