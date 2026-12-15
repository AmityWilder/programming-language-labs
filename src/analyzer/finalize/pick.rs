use crate::{
    analyzer::{
        finalize::{
            Finalize, FuncInfo,
            Reach::{self, Reachable, Unreachable},
        },
        scope::hir::{self, LinkedLiteralValue as LitVal},
        static_env::StaticEnvironment,
    },
    error::{CheckDiagnostics, Diagnostic, DiagnosticKind},
    exec::{EnvOffset, FunId, mir},
    lex::token::keyword::Keyword,
    needs_review,
    src_code::{
        map::SourceMap,
        span::{FileId, RelSpan},
    },
    types::{byte, sint, uint},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    range::RangeInclusive,
};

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

impl Finalize for hir::PickExpr<hir::FinalPass> {
    /// [`Unreachable`] if the expression being matched is.
    type Output = Reach<mir::Branch>;

    // TODO: this is huge and extremely complex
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
            expr,
            open: _,
            arms,
            close: _,
        } = self;
        let expr = match expr.finalize(funcs, calls, source, file, env, diagnostics)? {
            Unreachable => return Ok(Unreachable),
            Reachable(x) => x,
        };
        let (pats, mut thens, default_param) =
            convert_arms(funcs, calls, source, file, env, diagnostics, arms)?;

        // CURRENT IMPLEMENTATION: all arms must be literals of the same type.
        // patterns are sorted and unique.

        let (pats, mut intermediate) = <(Vec<_>, Vec<_>)>::from_iter(pats); // unzip
        if !default_param.is_none() {
            let then_count = thens.len();
            debug_assert!(
                then_count > 0,
                "existence of `default_param` should imply at least 1 element in `thens`"
            );
            #[expect(clippy::arithmetic_side_effects, reason = "see assertion")]
            intermediate.push(then_count - 1);
        }

        let remap = remap(&mut thens, default_param, &pats, intermediate);

        #[cfg(all(debug_assertions, false))]
        println!("patterns: {pats:#?}");
        let transformer = transformer(pats);

        Ok(Reachable(mir::Branch::Table(mir::JumpTable {
            expr,
            transformer,
            remap,
            default_param,
            thens: thens.into_boxed_slice(),
        })))
    }
}

fn remap<T: Default>(
    thens: &mut Vec<T>,
    default_param: mir::DefaultVar<EnvOffset>,
    pats: &[hir::PickPatternValue<hir::FinalPass>],
    mut intermediate: Vec<usize>,
) -> Option<mir::JumpRemap> {
    if cfg!(debug_assertions) {
        debug_assert_eq!(
            intermediate.len(),
            pats.len().strict_add(usize::from(!default_param.is_none())),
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
    if !intermediate.is_sorted()
        && !matches!(
            pats.iter().next(),
            Some(hir::PickPatternValue::Literal(hir::LinkedLiteral {
                span: _,
                val: LitVal::Text(_)
            }))
        )
    {
        // put `thens` in order according to intermediate,
        // so that the intermediates can be sorted and match the same routing
        *thens = intermediate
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
    let is_identity = intermediate.array_windows::<2>().all(|&[a, b]| a < b);
    (!is_identity).then(|| mir::JumpRemap::build(intermediate))
}

fn range_len<T: std::iter::Step>(range: RangeInclusive<T>) -> usize {
    let (_, n) = T::steps_between(&range.start, &range.last);
    n.and_then(|n| n.checked_add(1))
        .unwrap_or_else(|| todo!("error: range exceeds limit"))
}

fn transformer(
    pats: impl IntoIterator<Item = hir::PickPatternValue<hir::FinalPass>>,
) -> mir::JumpLookup {
    let mut pats = pats.into_iter().peekable();
    // determine the type of the pattern
    let first = pats
        .peek()
        .expect("no patterns; should be caught by parser");
    match first {
        hir::PickPatternValue::Literal(x) => match &x.val {
            LitVal::None => mir::JumpLookup::None,

            LitVal::Bool(_) => {
                // TODO: exhaustiveness requires type checking
                todo!("bool jump table - need to check if every case is covered")
            }

            LitVal::Byte(_) => mir::JumpLookup::Bytes(mir::JumpClusters::<byte>::new(
                pats.map(|x| match x {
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
                range_len,
            )),

            LitVal::Uint(_) => mir::JumpLookup::Uints(mir::JumpClusters::<uint>::new(
                pats.map(|x| match x {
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
                range_len,
            )),

            LitVal::Sint(_) => mir::JumpLookup::Sints(mir::JumpClusters::<sint>::new(
                pats.map(|x| match x {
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
                range_len,
            )),

            LitVal::Char(_) => mir::JumpLookup::Chars(mir::JumpClusters::<u32>::new(
                pats.map(|x| match x {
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
                range_len,
            )),

            LitVal::Text(_) => mir::JumpLookup::Strings(mir::TextJumpTable::new(
                &pats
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

            LitVal::Nevr => unimplemented!(
                "cannot use `{}` as a `{}` pattern; should have been filtered out by convert_arms",
                Keyword::Nevr,
                Keyword::Pick
            ),
        },

        hir::PickPatternValue::Constant(_) => todo!("non-literal jump table"),
    }
}

type PatternVec = Vec<(hir::PickPatternValue<hir::FinalPass>, usize)>;

fn convert_arms(
    funcs: &mut BTreeMap<FunId, FuncInfo>,
    calls: &mut BTreeMap<FunId, usize>,
    source: &SourceMap,
    file: FileId,
    env: &mut StaticEnvironment,
    diagnostics: &mut Vec<Diagnostic>,
    arms: impl IntoIterator<Item = hir::PickArm<hir::FinalPass>>,
) -> Result<(PatternVec, Vec<mir::BlockExpr>, mir::DefaultVar<EnvOffset>), CheckDiagnostics> {
    let mut pats: PatternVec = Vec::new();
    let mut thens: Vec<mir::BlockExpr> = Vec::new();
    let mut default_arm: Option<((RelSpan, Option<hir::LinkedDecl>), mir::BlockExpr)> = None;
    let mut has_nevr_pat = false;
    for arm in arms {
        let hir::PickArm { pat, expr } = arm;
        let expr = match expr.finalize(funcs, calls, source, file, env, diagnostics)? {
            Unreachable => needs_review!(continue, "pick arm promises to be unreachable"),
            Reachable(x) => x,
        };
        match pat {
            hir::PickPattern::Values(hir::OrPattern { options }) => {
                let id = thens.len(); // the position of the to-be-pushed `then`; not a valid index yet!
                let mut kept_any = false;
                for option in options {
                    if let hir::PickPatternValue::Literal(hir::LinkedLiteral {
                        val: LitVal::Nevr,
                        span,
                    }) = option
                    {
                        use crate::lex::token::{
                            keyword::Keyword::{Nevr, None, Pick},
                            punc::Punctuation::{Convert, Or},
                        };
                        diagnostics.push(Diagnostic::new(
                            span.within_file(file),
                            DiagnosticKind::Other {
                                severity: crate::error::Severity::Error,
                                category: crate::error::DiagnosticCategory::StaticAnalysis,
                                msg: format!("`{Nevr}` cannot be used as a `{Pick}` pattern"),
                                inline: Some("\"must be unreachable to reach this\" is a contradiction"),
                                refs: Vec::new(),
                                help: Some(format!("check if you meant to match against something else.\n\
                                    if you are using this to match against a `{Nevr}` or-type to test if a conversion succeeded, consider changing the or-type to `{None}` instead.\n\
                                    `expr {Convert} type {Or} {Nevr}` promises not to reach the `{Nevr}` case, so trying to match against the \"unreachable\" case makes no sense;\n\
                                    the non-`{Nevr}` case is exhaustive on its own.")),
                            },
                        ));
                        has_nevr_pat = true;
                    } else if pattern_part(file, diagnostics, &mut pats, id, option) {
                        kept_any = true;
                    }
                }
                // now `id` is valid
                if kept_any {
                    thens.push(expr);
                }
            }

            hir::PickPattern::Default { kw, bind } => {
                if let Some((existing, _)) = &default_arm {
                    // in this case, the pick arm IS the declaration, so this will be the location of the pick pattern
                    let span = bind.map_or_else(
                        || kw.within_file(file),
                        |id| {
                            env.get_decl(id.id)
                                .expect("passes should not provide an invalid decl ID")
                                .0
                                .decl
                        },
                    );
                    let prev = existing.1.map_or_else(
                        // NOTE: assumes pick pattern arms cannot inhabit multiple files
                        || existing.0.within_file(file),
                        |id| {
                            env.get_decl(id.id)
                                .expect("passes should not provide an invalid decl ID")
                                .0
                                .decl
                        },
                    );
                    diagnostics.push(Diagnostic::new(
                        span,
                        DiagnosticKind::UnreachablePattern { prev },
                    ));
                } else {
                    default_arm = Some(((kw, bind), expr));
                }
            }
        }
    }
    if has_nevr_pat {
        return Err(CheckDiagnostics);
    }
    let default_param = if let Some(((_, param), then)) = default_arm {
        thens.push(then);
        if let Some(param) = param {
            let id = env
                .get_var_id(param.id)
                .expect("default parameter should be a var ID");
            mir::DefaultVar::Some(id)
        } else {
            mir::DefaultVar::NoVar
        }
    } else {
        mir::DefaultVar::None
    };
    Ok((pats, thens, default_param))
}

/// Returns `true` if kept
fn pattern_part(
    file: FileId,
    diagnostics: &mut Vec<Diagnostic>,
    pats: &mut PatternVec,
    id: usize,
    option: hir::PickPatternValue<hir::FinalPass>,
) -> bool {
    match &option {
        hir::PickPatternValue::Constant(_) => todo!("non-literal pick"),

        hir::PickPatternValue::Literal(seek) => {
            // build a sorted vec (can't use a `BTree` because it isn't realistic to have an `Ord` implementation for these)
            match pats.binary_search_by(|(probe, _)| pat_ord(probe, seek)) {
                // already in the list
                Ok(i) => {
                    #[expect(
                        clippy::indexing_slicing,
                        reason = "binary_search_by should give valid indices on Ok"
                    )]
                    let existing = &pats[i];
                    let span = match option {
                        hir::PickPatternValue::Literal(x) => x.span.within_file(file),
                        hir::PickPatternValue::Constant(_) => {
                            todo!("non-literal jump table")
                        }
                    };
                    let prev = match &existing.0 {
                        hir::PickPatternValue::Literal(x) => x.span.within_file(file),
                        hir::PickPatternValue::Constant(_) => {
                            todo!("non-literal jump table")
                        }
                    };
                    diagnostics.push(Diagnostic::new(
                        span,
                        DiagnosticKind::UnreachablePattern { prev },
                    ));
                    false
                }

                // not in the list
                Err(idx) => {
                    pats.insert(idx, (option, id));
                    true
                }
            }
        }
    }
}

fn pat_ord(
    probe: &hir::PickPatternValue<hir::FinalPass>,
    seek: &hir::LinkedLiteral,
) -> std::cmp::Ordering {
    match probe {
        hir::PickPatternValue::Constant(_) => todo!("non-literal pick"),

        hir::PickPatternValue::Literal(probe) => {
            match (&probe.val, &seek.val) {
                (a @ LitVal::None, b) | (a, b @ LitVal::None) => {
                    needs_review!(
                        matches!(a, LitVal::None)
                            .cmp(&matches!(b, LitVal::None))
                            // reverse ording because `none` should always be first
                            .reverse(),
                        "is this actually useful? we negate the `!!` elsewhere..."
                    )
                }

                (LitVal::Nevr, _) | (_, LitVal::Nevr) => {
                    unreachable!("should be caught by ealier step")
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
    }
}
