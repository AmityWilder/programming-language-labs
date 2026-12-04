use crate::{
    analyzer::{
        scope::hir,
        static_env::{LabelId, StaticEnvironment, VarId},
    },
    error::{CheckDiagnostics, Diagnostic, DiagnosticKind, Severity},
    exec::{EnvOffset, FunId, LblId, Value, funcs::FuncTable, mir},
    lex::token::{Operator, keyword::Keyword, punc::OpSide},
    needs_review,
    src_code::{
        map::SourceMap,
        span::{FileId, Span},
    },
    util::OrAllErrsExt as _,
};
use std::collections::{BTreeMap, HashSet, VecDeque};

// TODO: this skips a lot of passes

#[expect(clippy::unused_self, reason = "will be used in the future")]
impl StaticEnvironment {
    fn get_env_id(&self, id: VarId) -> EnvOffset {
        EnvOffset(
            self.get_decl(id)
                .and_then(|(_, rel)| rel)
                .unwrap_or_else(|| panic!("expected a variable ID: {id:?}"))
                .get(),
        )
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
    env: &mut StaticEnvironment,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<mir::Program, CheckDiagnostics> {
    let units = hir.into_iter();
    let (lo, hi) = units.size_hint();
    let mut stmts = Vec::with_capacity(hi.unwrap_or(lo));
    let mut funcs = BTreeMap::new();
    for unit in units {
        let (unit_stmts, _) = finalize_decls::<_, Vec<_>>(
            unit.decls,
            None,
            &mut funcs,
            source,
            unit.file,
            env,
            diagnostics,
        )?;
        stmts.extend(unit_stmts);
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
    mut out: Option<hir::Expr<hir::FinalPass>>,
    funcs: &mut BTreeMap<FunId, FuncIntent>,
    source: &SourceMap,
    file: FileId,
    env: &mut StaticEnvironment,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<(A, Option<mir::Expr>), CheckDiagnostics>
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

                    do_first: {
                        let (stmts, out) = finalize_decls::<_, Vec<_>>(
                            decls,
                            out.take(),
                            funcs,
                            source,
                            file,
                            env,
                            diagnostics,
                        )?;
                        mir::Block {
                            stmts: stmts.into_boxed_slice(),
                            out: out.map(Box::new),
                        }
                    },
                }));
                break;
            }

            x => stmts.extend(x.finalize(funcs, source, file, env, diagnostics)?),
        }
    }
    Ok((
        stmts,
        out.map(|x| x.finalize(funcs, source, file, env, diagnostics))
            .transpose()?,
    ))
}

trait Finalize {
    type Output;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics>;
}

impl Finalize for hir::Decl<hir::FinalPass> {
    type Output = Vec<mir::Stmt>;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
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

impl Finalize for hir::DeclOn<hir::FinalPass> {
    type Output = Vec<mir::Stmt>;

    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncIntent>,
        _source: &SourceMap,
        _file: FileId,
        _env: &mut StaticEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        todo!()
    }
}

impl Finalize for hir::DeclFun<hir::FinalPass> {
    type Output = Vec<mir::Stmt>;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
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
        needs_review!(
            Ok(Vec::new()),
            "function bodies may contain globals or other definitions that need to be evaluated(?)",
        )
    }
}

impl Finalize for hir::DeclCat<hir::FinalPass> {
    type Output = Vec<mir::Stmt>;

    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncIntent>,
        _source: &SourceMap,
        _file: FileId,
        _env: &mut StaticEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        todo!("evaluate discriminants(?)")
    }
}

impl Finalize for hir::DeclUni<hir::FinalPass> {
    type Output = Option<mir::Expr>;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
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

impl Finalize for hir::DeclLet<hir::FinalPass> {
    type Output = Option<mir::Expr>;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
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

impl Finalize for hir::DeclPvt<hir::FinalPass> {
    type Output = Option<mir::Expr>;

    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncIntent>,
        _source: &SourceMap,
        _file: FileId,
        _env: &mut StaticEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        // may be converted to an immutable `uni` if large
        Ok(None)
    }
}

impl Finalize for hir::Stmt<hir::FinalPass> {
    type Output = mir::Stmt;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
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

impl Finalize for hir::ExprStmt<hir::FinalPass> {
    type Output = mir::Expr;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self(expr) = self;
        expr.finalize(funcs, source, file, env, diagnostics)
    }
}

impl Finalize for hir::Expr<hir::FinalPass> {
    type Output = mir::Expr;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        match self {
            hir::Expr::Block(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(|x| mir::Expr::Block(Box::new(x))),

            hir::Expr::Binary(x) => x.finalize(funcs, source, file, env, diagnostics),
            hir::Expr::Conversion(x) => x.finalize(funcs, source, file, env, diagnostics),
            hir::Expr::Unary(x) => x.finalize(funcs, source, file, env, diagnostics),
            hir::Expr::Index(x) => x.finalize(funcs, source, file, env, diagnostics),
            hir::Expr::Call(x) => x.finalize(funcs, source, file, env, diagnostics),
            hir::Expr::Literal(x) => x
                .finalize(funcs, source, file, env, diagnostics)
                .map(mir::Expr::Literal),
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

impl Finalize for hir::BlockExpr<hir::FinalPass> {
    type Output = mir::BlockExpr;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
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

impl Finalize for hir::Binary<hir::FinalPass> {
    type Output = mir::Expr;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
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

impl Finalize for hir::Conversion<hir::FinalPass> {
    type Output = mir::Expr;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        use crate::{
            exec::builtin_op::{BuiltinConversion, ErrorHandle, TransmuteTarget},
            lex::token::Operator,
        };
        let Self { op, value, target } = self;

        let what = mir::Callable::Builtin(match op {
            Operator::Convert => match target {
                x @ (hir::TypeExpr::Primitive(_)
                | hir::TypeExpr::Fallible(hir::FallType {
                    then_ty: hir::TypeExpr::Primitive(_),
                    ty: _,
                })) => {
                    needs_review!((), "check"); // ???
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
                        needs_review!(
                            or.map_or(ErrorHandle::Panic, |t| match t {
                                hir::OrType::None => ErrorHandle::Empty,
                                hir::OrType::Fail => ErrorHandle::Error,
                                hir::OrType::Nevr => ErrorHandle::Panic,
                            },),
                            "static analysis should error if this isn't explicit"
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
        let args = Box::from([value]);

        Ok(mir::Expr::Operation(mir::Operation { what, args }))
    }
}

impl Finalize for hir::Unary<hir::FinalPass> {
    type Output = mir::Expr;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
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

impl Finalize for hir::Subscript<hir::FinalPass> {
    type Output = mir::Expr;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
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

impl Finalize for hir::FnCall<hir::FinalPass> {
    type Output = mir::Expr;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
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

impl Finalize for hir::Directive {
    type Output = mir::BuiltinOp;

    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncIntent>,
        _source: &SourceMap,
        _file: FileId,
        _env: &mut StaticEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self { span: _, kind } = self;
        Ok(match kind {
            hir::DirectiveKind::Inpt => mir::BuiltinOp::Inpt,
            hir::DirectiveKind::Prnt => mir::BuiltinOp::Prnt,
            hir::DirectiveKind::Read => mir::BuiltinOp::Read,
            hir::DirectiveKind::Wrte => mir::BuiltinOp::Wrte,
        })
    }
}

impl Finalize for hir::LinkedLiteralValue {
    type Output = Value;

    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncIntent>,
        _source: &SourceMap,
        _file: FileId,
        _env: &mut StaticEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        Ok(match self {
            Self::None => Value::None,
            Self::Bool(x) => Value::Bool(x),
            Self::Byte(x) => Value::Byte(x),
            Self::Uint(x) => Value::Uint(x),
            Self::Sint(x) => Value::Sint(x),
            Self::Flpt(x) => Value::Flpt(x),
            Self::Char(x) => Value::Char(x),
            Self::Text(x) => Value::Text(x),
        })
    }
}

impl Finalize for hir::LinkedLiteral {
    type Output = Value;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        self.val.finalize(funcs, source, file, env, diagnostics)
    }
}

impl Finalize for hir::Sequence<hir::FinalPass> {
    type Output = mir::Expr;

    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncIntent>,
        _source: &SourceMap,
        _file: FileId,
        _env: &mut StaticEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self { items } = self;
        todo!("mir sequence")
    }
}

impl Finalize for hir::LinkedDecl {
    type Output = mir::Expr;

    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncIntent>,
        _source: &SourceMap,
        _file: FileId,
        env: &mut StaticEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self(id) = self;
        Ok(mir::Expr::Access(env.get_env_id(id)))
    }
}

impl Finalize for hir::LinkedVar {
    type Output = mir::Expr;

    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncIntent>,
        _source: &SourceMap,
        _file: FileId,
        env: &mut StaticEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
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

impl Finalize for hir::IfStmt<hir::FinalPass> {
    type Output = mir::Branch;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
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

/// The most complex finalization by far
pub mod pick;

impl Finalize for hir::LoopStmt<hir::FinalPass> {
    type Output = mir::Loop;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self { label, body } = self;
        let label = label.map(|hir::LinkedLabel(id)| env.get_lbl_id(id));
        body.finalize(funcs, source, file, env, diagnostics)
            .map(|block| mir::Loop { label, block })
    }
}

impl Finalize for hir::CordStmt<hir::FinalPass> {
    type Output = mir::Loop;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self { label, mut body } = self;
        let expr = body.out.take().map(|x| *x);
        body.decls.push_back(
            // done;
            hir::Decl::Stmt(hir::Stmt::Done(hir::DoneStmt {
                // only escape this loop
                label: None,
                expr,
            })),
        );
        hir::LoopStmt { label, body }.finalize(funcs, source, file, env, diagnostics)
    }
}

impl Finalize for hir::RepStmt<hir::FinalPass> {
    type Output = mir::Loop;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            label,
            pred,
            mut body,
        } = self;
        body.decls.push_front(
            // if !pred { done; }
            hir::Decl::Stmt(hir::Stmt::If(hir::IfStmt {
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
                    out: None,
                },
                or: None,
            })),
        );
        hir::LoopStmt { label, body }.finalize(funcs, source, file, env, diagnostics)
    }
}

impl Finalize for hir::ForStmt<hir::FinalPass> {
    type Output = mir::Loop;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self {
            label,
            var: hir::BindingPattern { var },
            iter,
            mut body,
        } = self;
        // cant be `rep` because `rep` would put the predicate before everything the for loop inserts
        body.decls.prepend([
            // let var = iter++;
            hir::Decl::Let(hir::DeclLet {
                id: var,
                ty: None,
                init: Some(hir::Expr::Unary(Box::new(hir::Unary {
                    op: Operator::Incr,
                    operand: iter,
                    side: OpSide::Postfix,
                }))),
            }),
            // if !(!!var) { done; }
            hir::Decl::Stmt(hir::Stmt::If(hir::IfStmt {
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
                                    .0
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
                    out: None,
                },
                or: None,
            })),
        ]);
        hir::LoopStmt { label, body }.finalize(funcs, source, file, env, diagnostics)
    }
}

impl Finalize for hir::GiveStmt<hir::FinalPass> {
    type Output = mir::Give;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        Ok(mir::Give {
            value: self
                .expr
                .map(|x| x.finalize(funcs, source, file, env, diagnostics))
                .transpose()?
                .unwrap_or_default(),
        })
    }
}

impl Finalize for hir::FailStmt<hir::FinalPass> {
    type Output = mir::Fail;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        Ok(mir::Fail {
            value: self
                .expr
                .map(|x| x.finalize(funcs, source, file, env, diagnostics))
                .transpose()?
                .unwrap_or_default(),
        })
    }
}

impl Finalize for hir::SkipStmt<hir::FinalPass> {
    type Output = mir::Skip;

    fn finalize(
        self,
        _funcs: &mut BTreeMap<FunId, FuncIntent>,
        _source: &SourceMap,
        _file: FileId,
        env: &mut StaticEnvironment,
        _diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self { label } = self;
        Ok(mir::Skip {
            label: label.map(|hir::LinkedLabel(id)| env.get_lbl_id(id)),
        })
    }
}

impl Finalize for hir::DoneStmt<hir::FinalPass> {
    type Output = mir::Done;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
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

impl Finalize for hir::BlockStmt<hir::FinalPass> {
    type Output = mir::Block;

    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        let Self { decls, out } = self;
        let (stmts, out) = finalize_decls::<_, Vec<_>>(
            decls,
            out.map(|x| *x),
            funcs,
            source,
            file,
            env,
            diagnostics,
        )?;
        Ok(mir::Block {
            stmts: stmts.into_boxed_slice(),
            out: out.map(Box::new),
        })
    }
}
