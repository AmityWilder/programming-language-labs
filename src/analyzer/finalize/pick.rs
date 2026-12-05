use crate::{
    analyzer::{
        finalize::Reach::{self, Reachable, Unreachable},
        scope::hir,
        static_env::StaticEnvironment,
    },
    error::{CheckDiagnostics, Diagnostic, DiagnosticKind, Severity, inline::CodeRef},
    exec::{FunId, mir},
    lex::token::keyword::Keyword,
    needs_review,
    src_code::{map::SourceMap, span::FileId},
    types::{byte, sint, uint},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    range::RangeInclusive,
};

impl super::Finalize for hir::PickExpr<hir::FinalPass> {
    /// [`Unreachable`] if the expression being matched is.
    type Output = Reach<mir::Branch>;

    // TODO: this is huge and extremely complex
    fn finalize(
        self,
        funcs: &mut BTreeMap<FunId, super::FuncIntent>,
        source: &SourceMap,
        file: FileId,
        env: &mut StaticEnvironment,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Self::Output, CheckDiagnostics> {
        use hir::LinkedLiteralValue as LitVal;
        let Self { expr, arms } = self;
        let expr = match expr.finalize(funcs, source, file, env, diagnostics)? {
            Unreachable => return Ok(Unreachable),
            Reachable(x) => x,
        };
        // the `usize` is index into `thens`
        let mut pats: Vec<(hir::PickPatternValue<hir::FinalPass>, usize)> = Vec::new();
        let mut thens: Vec<mir::Block> = Vec::new();
        let mut default_arm: Option<(hir::LinkedDecl, mir::Block)> = None;
        // simultaneously sorts, flattens, and deduplicates patterns
        for arm in arms {
            let hir::PickArm { pat, expr } = arm;
            let (expr, _) = expr.finalize(funcs, source, file, env, diagnostics)?;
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
                                                needs_review!(
                                                    matches!(a, LitVal::None)
                                                        .cmp(&matches!(b, LitVal::None))
                                                        // reverse ording because `none` should always be first
                                                        .reverse(),
                                                    "is this actually useful? we negate the `!!` elsewhere..."
                                                )
                                            }

                                            (LitVal::Nevr, _) | (_, LitVal::Nevr) => todo!("error: cannot use `{}` as a `{}` pattern", Keyword::Nevr, Keyword::Pick),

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
                            .0
                            .decl;
                        let prev_span = env
                            .get_decl(existing.0)
                            .expect("passes should not provide an invalid decl ID")
                            .0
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
                        needs_review!(
                            n.checked_add(1).expect("range covers every integer"),
                            "make this a diagnostic or convert it to a tautology or something",
                        )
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

                LitVal::Nevr => unimplemented!(
                    "cannot use `{}` as a `{}` pattern",
                    Keyword::Nevr,
                    Keyword::Pick
                ),
            },

            hir::PickPatternValue::Constant(_) => todo!("non-literal jump table"),
        };

        Ok(Reachable(mir::Branch::Table(mir::JumpTable {
            expr,
            transformer,
            remap,
            default_var: default_param,
            thens: thens.into_boxed_slice(),
        })))
    }
}
