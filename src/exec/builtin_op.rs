use crate::{
    error::fail::Failure,
    exec::{ControlFlow, EnvId, Value, env::Environment, funcs::FuncTable, invalid_id, mir::Expr},
    lex::token::{keyword::Keyword, punc::Punctuation},
    spec_ops::{BitRotate as _, BitShift as _},
    types::{byte, flpt, none, sint, uint},
};
use std::{ops::FromResidual as _, range::Range};

// Temporary dynamic type solution

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Hash)]
pub enum BuiltinConversion {
    Bool,
    Byte,
    Uint,
    Sint,
    Flpt,
    Char,
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Hash)]
pub enum ErrorHandle {
    Empty,
    Error,
    Panic,
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Hash)]
pub enum TransmuteTarget {
    None,
    Fail,
    Bool,
    Byte,
    Uint,
    Sint,
    Flpt,
    Char,
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Hash)]
pub enum BuiltinOp {
    Convert(BuiltinConversion, ErrorHandle),
    Transmute(TransmuteTarget),

    Assign,

    AndAssign,
    OrAssign,
    XorAssign,
    NandAssign,
    NorAssign,
    XnorAssign,
    AddAssign,
    SubAssign,
    MulAssign,
    PowAssign,
    DivAssign,
    RemAssign,
    ShlAssign,
    ShrAssign,
    RotlAssign,
    RotrAssign,

    Inpt,
    Prnt,
    Read,
    Wrte,

    New,
    Rsz,
    Gro,
    Del,

    Szof,
    Exists,
    /// TODO: how will other views be indexed?
    Index,
    Slice,
    Incr,
    Decr,
    Coalesce,
    Not,
    And,
    Or,
    Xor,
    Nand,
    Nor,
    Xnor,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    Neg,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Pow,
    Shl,
    Shr,
    Rotl,
    Rotr,
}

impl BuiltinOp {
    pub fn eval(
        self,
        funs: &FuncTable,
        env: &mut Environment,
        args: &[Expr],
    ) -> ControlFlow<Failure, Value> {
        #[cfg(all(debug_assertions, false))]
        println!(
            "{}:{} BuiltinOp::eval({self:?}, {args:?})",
            file!(),
            line!()
        );
        ControlFlow::Ok(match self {
            // mutate reference
            Self::Assign
            | Self::AndAssign
            | Self::OrAssign
            | Self::XorAssign
            | Self::NandAssign
            | Self::NorAssign
            | Self::XnorAssign
            | Self::AddAssign
            | Self::SubAssign
            | Self::MulAssign
            | Self::PowAssign
            | Self::DivAssign
            | Self::RemAssign
            | Self::ShlAssign
            | Self::ShrAssign
            | Self::RotlAssign
            | Self::RotrAssign
            | Self::Incr
            | Self::Decr => {
                let [dst, rest @ ..] = args else {
                    unimplemented!("missing assignment target")
                };
                // TODO: change this to eval_var() when the static analyzer can determine types statically
                let Some(var) = dst.eval(funs, env)?.var() else {
                    return ControlFlow::Err(Failure::ImmutableAssignment);
                };
                match self {
                    // binary
                    Self::Assign => {
                        let [x] = rest else {
                            unimplemented!("bad argcount")
                        };
                        let mut value = x.eval(funs, env)?;
                        value = env
                            .get_read(value)
                            .unwrap_or_else(|id| invalid_id!(id, env, self));
                        env.assign(var, value);
                        Value::None
                    }

                    Self::AndAssign
                    | Self::OrAssign
                    | Self::XorAssign
                    | Self::NandAssign
                    | Self::NorAssign
                    | Self::XnorAssign
                    | Self::AddAssign
                    | Self::SubAssign
                    | Self::MulAssign
                    | Self::PowAssign
                    | Self::DivAssign
                    | Self::RemAssign
                    | Self::ShlAssign
                    | Self::ShrAssign
                    | Self::RotlAssign
                    | Self::RotrAssign => {
                        let op = match self {
                            Self::AndAssign => Self::And,
                            Self::OrAssign => Self::Or,
                            Self::XorAssign => Self::Xor,
                            Self::NandAssign => Self::Nand,
                            Self::NorAssign => Self::Nor,
                            Self::XnorAssign => Self::Xnor,
                            Self::AddAssign => Self::Add,
                            Self::SubAssign => Self::Sub,
                            Self::MulAssign => Self::Mul,
                            Self::PowAssign => Self::Pow,
                            Self::DivAssign => Self::Div,
                            Self::RemAssign => Self::Rem,
                            Self::ShlAssign => Self::Shl,
                            Self::ShrAssign => Self::Shr,
                            Self::RotlAssign => Self::Rotl,
                            Self::RotrAssign => Self::Rotr,
                            _ => unreachable!(),
                        };
                        let value = op.eval(funs, env, args)?; // TODO: what if lhs shouldn't be evaluated multiple times
                        let var = env
                            .get_deref_mut(var)
                            .expect("cannot initialize with mutator; need something to mutate");
                        *var = value;
                        Value::None
                    }

                    // unary
                    Self::Incr | Self::Decr => {
                        debug_assert_eq!(rest, [], "should be unary");
                        let var = env
                            .get_deref_mut(var)
                            .expect("cannot initialize with mutator; need something to mutate");
                        match (self, var) {
                            (_, Value::Var(_)) => unreachable!(),

                            // base case - when an iterator is finished, it may switch out with None which should never iterate
                            (Self::Incr | Self::Decr, Value::None) => Value::None,

                            // increment
                            (Self::Incr, var @ &mut Value::Byte(n)) => std::mem::replace(
                                var,
                                n.checked_add(1).map_or(Value::None, Value::Byte),
                            ),
                            (Self::Incr, var @ &mut Value::Uint(n)) => std::mem::replace(
                                var,
                                n.checked_add(1).map_or(Value::None, Value::Uint),
                            ),
                            (Self::Incr, var @ &mut Value::Sint(n)) => std::mem::replace(
                                var,
                                n.checked_add(1).map_or(Value::None, Value::Sint),
                            ),
                            (Self::Incr, Value::Text(s)) => {
                                if s.is_empty() {
                                    Value::None
                                } else {
                                    Value::Char(s.remove(0))
                                }
                            }
                            (Self::Incr, var @ &mut Value::View { start, count }) => {
                                if let Some(count) = count.checked_sub(1) {
                                    *var = Value::View {
                                        start: EnvId(start.0 + 1),
                                        count,
                                    };
                                    Value::Var(start)
                                } else {
                                    // already len 0
                                    Value::None
                                }
                            }
                            (Self::Incr, x) => todo!("error: unsupported: {x:?}++"),

                            // decrement
                            (Self::Decr, var @ &mut Value::Byte(n)) => std::mem::replace(
                                var,
                                n.checked_sub(1).map_or(Value::None, Value::Byte),
                            ),
                            (Self::Decr, var @ &mut Value::Uint(n)) => std::mem::replace(
                                var,
                                n.checked_sub(1).map_or(Value::None, Value::Uint),
                            ),
                            (Self::Decr, var @ &mut Value::Sint(n)) => std::mem::replace(
                                var,
                                n.checked_sub(1).map_or(Value::None, Value::Sint),
                            ),
                            (Self::Decr, Value::Text(s)) => {
                                // TBD: is it intuitive for `--` to be `next_back`?
                                if let Some(ch) = s.pop() {
                                    Value::Char(ch)
                                } else {
                                    Value::None
                                }
                            }
                            (Self::Decr, var @ &mut Value::View { start, count }) => {
                                if let Some(count) = count.checked_sub(1) {
                                    // count after subtraction is the index of the final item
                                    let end = EnvId(start.0 + count);
                                    *var = Value::View { start, count };
                                    Value::Var(end)
                                } else {
                                    // already len 0
                                    Value::None
                                }
                            }
                            (Self::Decr, x) => todo!("error: unsupported: {x:?}--"),

                            _ => unreachable!("guarded by Incr | Decr"),
                        }
                    }

                    _ => unreachable!("guarded by outer match arm"),
                }
            }

            // short circuiting
            Self::And | Self::Or | Self::Nand | Self::Nor => {
                assert_eq!(args.len(), 2, "should be binary");
                let mut args = args.iter().map(|arg| {
                    let val = arg.eval(funs, env)?;
                    ControlFlow::Ok(
                        env.get_read(val)
                            .unwrap_or_else(|id| invalid_id!(id, env, self)),
                    )
                });
                match args.next().expect("should have at least two arguments")? {
                    Value::Bool(a) => {
                        let res = match self {
                            Self::And | Self::Nand => {
                                a && match args
                                    .next()
                                    .expect("should have at least two arguments")?
                                {
                                    Value::Bool(b) => b,
                                    actual => panic!(
                                        "expected bool, found {actual:?}; should be guaranteed by static analysis"
                                    ),
                                }
                            }
                            Self::Or | Self::Nor => {
                                a || match args
                                    .next()
                                    .expect("should have at least two arguments")?
                                {
                                    Value::Bool(b) => b,
                                    actual => panic!(
                                        "expected bool, found {actual:?}; should be guaranteed by static analysis"
                                    ),
                                }
                            }
                            _ => unreachable!(),
                        };
                        let is_neg = matches!(self, Self::Nand | Self::Nor);
                        Value::Bool(res ^ is_neg)
                    }

                    // non-short circuiting
                    a @ (Value::Byte(_) | Value::Uint(_) | Value::Sint(_)) => {
                        let b = args.next().expect("should have at least two arguments")?;
                        match a {
                            Value::Byte(a) => match b {
                                Value::Byte(b) => Value::Byte(match self {
                                    Self::And => a & b,
                                    Self::Nand => !(a & b),
                                    Self::Or => a | b,
                                    Self::Nor => !(a | b),
                                    _ => unreachable!(),
                                }),
                                actual => panic!(
                                    "expected byte, found {actual:?}; should be guaranteed by static analysis"
                                ),
                            },
                            Value::Uint(a) => match b {
                                Value::Uint(b) => Value::Uint(match self {
                                    Self::And => a & b,
                                    Self::Nand => !(a & b),
                                    Self::Or => a | b,
                                    Self::Nor => !(a | b),
                                    _ => unreachable!(),
                                }),
                                actual => panic!(
                                    "expected uint, found {actual:?}; should be guaranteed by static analysis"
                                ),
                            },
                            Value::Sint(a) => match b {
                                Value::Sint(b) => Value::Sint(match self {
                                    Self::And => a & b,
                                    Self::Nand => !(a & b),
                                    Self::Or => a | b,
                                    Self::Nor => !(a | b),
                                    _ => unreachable!(),
                                }),
                                actual => panic!(
                                    "expected sint, found {actual:?}; should be guaranteed by static analysis"
                                ),
                            },
                            _ => unreachable!(),
                        }
                    }

                    a => todo!(
                        "error: incompatible: {a:?} {} _",
                        match self {
                            Self::And => Punctuation::And,
                            Self::Or => Punctuation::Or,
                            Self::Nand => Punctuation::Nand,
                            Self::Nor => Punctuation::Nor,
                            _ => unreachable!(),
                        }
                    ),
                }
            }

            _ => {
                // TODO: collecting is expensive, replace with fixed size
                let args = match args
                    .iter()
                    .map(|x| {
                        x.eval(funs, env).ok().map(|val| {
                            env.get_read(val)
                                .unwrap_or_else(|id| invalid_id!(id, env, self))
                        })
                    })
                    .collect::<Result<Vec<Value>, ControlFlow<Failure, !, Value>>>()
                {
                    Ok(list) => list,
                    Err(res) => return ControlFlow::from_residual(res),
                };
                match self {
                    Self::Assign
                    | Self::AndAssign
                    | Self::OrAssign
                    | Self::XorAssign
                    | Self::NandAssign
                    | Self::NorAssign
                    | Self::XnorAssign
                    | Self::AddAssign
                    | Self::SubAssign
                    | Self::MulAssign
                    | Self::PowAssign
                    | Self::DivAssign
                    | Self::RemAssign
                    | Self::ShlAssign
                    | Self::ShrAssign
                    | Self::RotlAssign
                    | Self::RotrAssign
                    | Self::Incr
                    | Self::Decr
                    | Self::And
                    | Self::Or
                    | Self::Nand
                    | Self::Nor => {
                        unreachable!()
                    }

                    Self::Convert(target, err_handle) => {
                        use BuiltinConversion::*;
                        let [x] = <[_; 1]>::try_from(args).expect("bad argcount");
                        'infallible: {
                            let res = match (x, target) {
                                // identity
                                // TODO: make this a warning in static analysis
                                (x @ Value::Bool(_), Bool)
                                | (x @ Value::Byte(_), Byte)
                                | (x @ Value::Uint(_), Uint)
                                | (x @ Value::Sint(_), Sint)
                                | (x @ Value::Flpt(_), Flpt)
                                | (x @ Value::Char(_), Char)
                                | (x @ Value::Text(_), Text) => break 'infallible x,

                                // default
                                (Value::None, _) => {
                                    break 'infallible match target {
                                        Bool => Value::Bool(Default::default()),
                                        Byte => Value::Byte(Default::default()),
                                        Uint => Value::Uint(Default::default()),
                                        Sint => Value::Sint(Default::default()),
                                        Flpt => Value::Flpt(Default::default()),
                                        Char => Value::Char(Default::default()),
                                        Text => Value::Text(Default::default()),
                                    };
                                }

                                // stringify
                                (x, Text) => {
                                    break 'infallible Value::Text(match x {
                                        Value::None => Keyword::None.as_str().to_owned(),
                                        Value::Fail(e) => e.to_string(),
                                        Value::Bool(x) => {
                                            if x { Keyword::True } else { Keyword::Fals }
                                                .as_str()
                                                .to_owned()
                                        }
                                        Value::Byte(x) => x.to_string(),
                                        Value::Uint(x) => x.to_string(),
                                        Value::Sint(x) => x.to_string(),
                                        Value::Flpt(x) => x.to_string(),
                                        Value::Char(x) => {
                                            x.encode_utf8(&mut [0; char::MAX_LEN_UTF8]).to_owned()
                                        }

                                        Value::View { .. } => todo!("stringify view"),
                                        Value::Text(_) => unreachable!("identity"),
                                        Value::Var(_) => {
                                            unimplemented!("should have been unraveled")
                                        }
                                    });
                                }

                                // parse
                                (Value::Text(s), target) => match target {
                                    Bool => {
                                        s.parse().map(Value::Bool).map_err(|_| Failure::ParseBool)
                                    }
                                    Byte => {
                                        s.parse().map(Value::Byte).map_err(|_| Failure::ParseInt)
                                    }
                                    Uint => {
                                        s.parse().map(Value::Uint).map_err(|_| Failure::ParseInt)
                                    }
                                    Sint => {
                                        s.parse().map(Value::Sint).map_err(|_| Failure::ParseInt)
                                    }
                                    Flpt => {
                                        s.parse().map(Value::Flpt).map_err(|_| Failure::ParseFlt)
                                    }
                                    Char => {
                                        s.parse().map(Value::Char).map_err(|_| Failure::ParseChar)
                                    }
                                    Text => unreachable!("identity"),
                                },

                                (Value::Fail(e), _) => Err(e),

                                (Value::Bool(x), Byte) => {
                                    break 'infallible Value::Byte(x.into());
                                }
                                (Value::Bool(x), Uint) => {
                                    break 'infallible Value::Uint(x.into());
                                }
                                (Value::Bool(x), Sint) => {
                                    break 'infallible Value::Sint(x.into());
                                }
                                (Value::Bool(x), Flpt) => {
                                    break 'infallible Value::Flpt(x.into());
                                }

                                (Value::Byte(x), Bool) => x
                                    .try_into()
                                    .map(Value::Bool)
                                    .map_err(|_| Failure::TryFromInt),
                                (Value::Byte(x), Uint) => {
                                    break 'infallible Value::Uint(x.into());
                                }
                                (Value::Byte(x), Sint) => {
                                    break 'infallible Value::Sint(x.into());
                                }
                                (Value::Byte(x), Flpt) => {
                                    break 'infallible Value::Flpt(x.into());
                                }
                                (Value::Byte(x), Char) => {
                                    break 'infallible Value::Char(x.into());
                                }

                                (Value::Uint(x), Bool) => match x {
                                    0 => Ok(Value::Bool(false)),
                                    1 => Ok(Value::Bool(true)),
                                    _ => Err(Failure::TryFromInt),
                                },
                                (Value::Uint(x), Byte) => x
                                    .try_into()
                                    .map(Value::Byte)
                                    .map_err(|_| Failure::TryFromInt),
                                (Value::Uint(x), Sint) => x
                                    .try_into()
                                    .map(Value::Sint)
                                    .map_err(|_| Failure::TryFromInt),
                                (Value::Uint(x), Flpt) => {
                                    // TODO: truncation? loss of precision?
                                    break 'infallible Value::Flpt(x as flpt);
                                }
                                (Value::Uint(x), Char) => x
                                    .try_into()
                                    .ok()
                                    .and_then(char::from_u32)
                                    .map(Value::Char)
                                    .ok_or(Failure::TryFromInt),

                                (Value::Sint(x), Bool) => match x {
                                    0 => Ok(Value::Bool(false)),
                                    1 => Ok(Value::Bool(true)),
                                    _ => Err(Failure::TryFromInt),
                                },
                                (Value::Sint(x), Byte) => x
                                    .try_into()
                                    .map(Value::Byte)
                                    .map_err(|_| Failure::TryFromInt),
                                (Value::Sint(x), Uint) => x
                                    .try_into()
                                    .map(Value::Uint)
                                    .map_err(|_| Failure::TryFromInt),
                                (Value::Sint(x), Flpt) => x
                                    .try_into()
                                    .map(Value::Uint)
                                    .map_err(|_| Failure::TryFromInt),

                                (Value::Flpt(x), Uint) => {
                                    // TODO: truncation? loss of precision?
                                    break 'infallible Value::Uint(x as uint);
                                }
                                (Value::Flpt(x), Sint) => {
                                    // TODO: truncation? loss of precision?
                                    break 'infallible Value::Sint(x as sint);
                                }

                                (Value::Char(x), Byte) => x
                                    .try_into()
                                    .map(Value::Byte)
                                    // TODO: give this a distinct error(?)
                                    .map_err(|_| Failure::TryFromInt),
                                (Value::Char(x), Uint) => x
                                    .to_u32()
                                    .try_into()
                                    .map(Value::Uint)
                                    // TODO: give this a distinct error(?)
                                    .map_err(|_| Failure::TryFromInt),

                                (a @ (Value::Bool(_) | Value::Sint(_)), b @ Char)
                                | (a @ Value::Flpt(_), b @ (Bool | Byte | Char))
                                | (a @ Value::Char(_), b @ (Bool | Sint | Flpt)) => {
                                    unimplemented!(
                                        "no builtin conversion `{} -:> {}`; should be caught by static analysis",
                                        match a {
                                            Value::None => "none",
                                            Value::Fail(_) => "fail",
                                            Value::Bool(_) => "bool",
                                            Value::Byte(_) => "byte",
                                            Value::Uint(_) => "uint",
                                            Value::Sint(_) => "sint",
                                            Value::Flpt(_) => "flpt",
                                            Value::Char(_) => "char",
                                            Value::Text(_) => "text",
                                            Value::Var(_) => "var",
                                            Value::View { .. } => "view",
                                        },
                                        match b {
                                            Bool => "bool",
                                            Byte => "byte",
                                            Uint => "uint",
                                            Sint => "sint",
                                            Flpt => "flpt",
                                            Char => "char",
                                            Text => "text",
                                        },
                                    )
                                }

                                (Value::View { .. }, _) => todo!("view conversion"),

                                (Value::Var(_), _) => {
                                    unimplemented!("should have been unraveled")
                                }
                            };
                            match res {
                                Ok(x) => x,
                                Err(e) => match err_handle {
                                    ErrorHandle::Empty => Value::None,
                                    ErrorHandle::Error => Value::Fail(e),
                                    ErrorHandle::Panic => {
                                        use crate::highlight::style::{
                                            Color, Style, StyleWrapper as _,
                                        };
                                        let style =
                                            Style::new().foreground(Color::BrightRed).bold(true);
                                        println!(
                                            "\n\n{}error{}: conversion promised to be infallible, but failed at runtime",
                                            style.begin(),
                                            style.end()
                                        );
                                        std::process::exit(1)
                                    }
                                },
                            }
                        }
                    }

                    Self::Transmute(target) => {
                        // TODO: make this more generalized
                        use TransmuteTarget::{Bool, Byte, Char, Fail, Flpt, Sint, Text, Uint};
                        let [x] = <[_; 1]>::try_from(args).expect("bad argcount");
                        // TODO: this should be guaranteed by static analysis
                        let value_size = match &x {
                            Value::None => std::mem::size_of::<none>(),
                            Value::Fail(x) => std::mem::size_of_val(x),
                            Value::Bool(_) => std::mem::size_of::<bool>(),
                            Value::Byte(_) => std::mem::size_of::<byte>(),
                            Value::Uint(_) => std::mem::size_of::<uint>(),
                            Value::Sint(_) => std::mem::size_of::<sint>(),
                            Value::Flpt(_) => std::mem::size_of::<flpt>(),
                            Value::Char(_) => std::mem::size_of::<char>(),
                            Value::Text(x) => std::mem::size_of_val(x),
                            Value::Var(_) => {
                                unreachable!("should have been unraveled")
                            }
                            Value::View { .. } => todo!("view size"), // TODO
                        };
                        let target_size = match target {
                            TransmuteTarget::None => Some(std::mem::size_of::<none>()),
                            Bool => Some(std::mem::size_of::<bool>()),
                            Byte => Some(std::mem::size_of::<byte>()),
                            Uint => Some(std::mem::size_of::<uint>()),
                            Sint => Some(std::mem::size_of::<sint>()),
                            Flpt => Some(std::mem::size_of::<flpt>()),
                            Char => Some(std::mem::size_of::<char>()),
                            Fail | Text => None,
                        };
                        #[expect(
                            clippy::redundant_else,
                            reason = "the todo!() will be replaced with a value"
                        )]
                        if target_size.is_some_and(|x| value_size == x) {
                            todo!("transmutation")
                        } else {
                            let value_type = match &x {
                                Value::None => "none",
                                Value::Fail(_) => "fail",
                                Value::Bool(_) => "bool",
                                Value::Byte(_) => "byte",
                                Value::Uint(_) => "uint",
                                Value::Sint(_) => "sint",
                                Value::Flpt(_) => "flpt",
                                Value::Char(_) => "char",
                                Value::Text(_) => "text",
                                Value::View { .. } => "view",
                                Value::Var(_) => unreachable!("should have been unraveled"),
                            };
                            let target_type = match target {
                                TransmuteTarget::None => "none",
                                Fail => "fail",
                                Bool => "bool",
                                Byte => "byte",
                                Uint => "uint",
                                Sint => "sint",
                                Flpt => "flpt",
                                Char => "char",
                                Text => "text",
                            };
                            todo!(
                                "error: incompatible layout: {value_type} is {value_size} byte{} but {target_type} is {}",
                                if value_size == 1 { "" } else { "s" },
                                if let Some(n) = target_size {
                                    format!("{n} byte{}", if n == 1 { "" } else { "s" })
                                } else {
                                    "dynamically-sized".to_owned()
                                }
                            )
                        }
                    }

                    Self::Inpt => {
                        let mut buf = String::new();
                        if std::io::stdin().read_line(&mut buf).is_err() {
                            return ControlFlow::Err(Failure::FailedRead);
                        }
                        crate::pop_trailing_newline(&mut buf);
                        Value::Text(buf)
                    }

                    Self::Prnt => {
                        if args.is_empty() {
                            use std::io::Write as _;
                            // flush
                            if std::io::stdout().flush().is_err() {
                                return ControlFlow::Err(Failure::FailedWrite);
                            }
                        } else {
                            use std::fmt::Write as _;
                            let mut buf = String::new();
                            for arg in args {
                                match arg {
                                    // TBD: should `none` output "none" or an empty string?
                                    Value::None => _ = write!(buf, "{}", Keyword::None),
                                    Value::Fail(e) => _ = write!(buf, "{e}"),
                                    Value::Bool(x) => {
                                        _ = write!(
                                            buf,
                                            "{}",
                                            if x { Keyword::True } else { Keyword::Fals }
                                        );
                                    }
                                    Value::Byte(x) => _ = write!(buf, "{x}"),
                                    Value::Uint(x) => _ = write!(buf, "{x}"),
                                    Value::Sint(x) => _ = write!(buf, "{x}"),
                                    Value::Flpt(x) => _ = write!(buf, "{x}"),
                                    Value::Char(x) => buf.push(x),
                                    Value::Text(x) => buf.push_str(&x),

                                    Value::Var(_) => unimplemented!("should have been unraveled"),

                                    Value::View { start, count } => {
                                        let arr = Range {
                                            start: start.0,
                                            end: start
                                                .0
                                                .checked_add(count)
                                                .expect("malformed view"),
                                        };
                                        // TBD: what if the view represents a user-defined type?
                                        for id in arr.into_iter().map(EnvId) {
                                            // TODO: why does the mutable version accept EnvId but not the immutable version??
                                            let val = env
                                                .get_deref_mut(id)
                                                .cloned()
                                                .unwrap_or_else(|id| invalid_id!(id, env, self));
                                            match val {
                                                // TBD: what if the view is a byte array that forms valid UTF-8 in aggregate, but not per-byte?
                                                Value::Byte(_) => todo!("print bytestring"),
                                                Value::Char(x) => buf.push(x),
                                                Value::Text(x) => buf.push_str(&x),
                                                x => todo!("non-textlike view print: {x:?}"),
                                            }
                                        }
                                    }
                                }
                            }
                            if buf.ends_with(['\n', '\r']) {
                                crate::pop_trailing_newline(&mut buf);
                                println!("{buf}");
                            } else {
                                print!("{buf}");
                            }
                        }
                        Value::None
                    }

                    Self::Read => {
                        let [Value::Text(path)] = <[_; 1]>::try_from(args).expect("bad argcount")
                        else {
                            unimplemented!("should be guaranteed by static analysis");
                        };
                        match std::fs::read_to_string(path.as_str()) {
                            Ok(s) => Value::Text(s),
                            Err(_) => Value::Fail(Failure::FailedRead),
                        }
                    }

                    Self::Wrte => {
                        let [Value::Text(path), data] =
                            <[_; 2]>::try_from(args).expect("bad argcount")
                        else {
                            unimplemented!("should be guaranteed by static analysis");
                        };
                        let data = match data {
                            // TBD: should the failure have to be converted to text instead?
                            Value::Fail(e) => e.to_string(),
                            Value::Byte(x) => x.to_string(),
                            Value::Uint(x) => x.to_string(),
                            Value::Sint(x) => x.to_string(),
                            Value::Flpt(x) => x.to_string(),
                            Value::Char(x) => {
                                x.encode_utf8(&mut [0; char::MAX_LEN_UTF8]).to_owned()
                            }
                            Value::Text(s) => s,
                            Value::View { .. } => todo!("write bytes to file"),
                            _ => unimplemented!("should be guaranteed by static analysis"),
                        };
                        if std::fs::write(path.as_str(), data).is_err() {
                            Value::Fail(Failure::FailedWrite)
                        } else {
                            Value::None
                        }
                    }

                    Self::New => {
                        let [Value::Uint(count)] = <[_; 1]>::try_from(args).expect("bad argcount")
                        else {
                            unimplemented!("should be guaranteed by static analysis");
                        };
                        let Range { start, end } = env.alloc(count);
                        if cfg!(debug_assertions) {
                            debug_assert!(start <= end, "range should ordered");
                            #[expect(clippy::arithmetic_side_effects)]
                            let len = end.0 - start.0;
                            debug_assert_eq!(len, count, "allocation should be the requested size");
                        }
                        Value::View { start, count }
                    }

                    Self::Rsz | Self::Gro => {
                        let [Value::View { start, count }, Value::Uint(new_count)] =
                            <[_; 2]>::try_from(args).expect("bad argcount")
                        else {
                            unimplemented!("should be guaranteed by static analysis");
                        };
                        let Range { start, end } = env.realloc(
                            Range {
                                end: EnvId(start.0.checked_add(count).expect("malformed view")),
                                start,
                            },
                            match self {
                                Self::Rsz => new_count,
                                Self::Gro => {
                                    // new_count is additional
                                    count.checked_add(new_count).ok_or(Failure::OutOfMemory)?
                                }
                                _ => unreachable!(),
                            },
                        );
                        // HACK: copied from Self::New
                        if cfg!(debug_assertions) {
                            debug_assert!(start <= end, "range should ordered");
                            #[expect(clippy::arithmetic_side_effects)]
                            let len = end.0 - start.0;
                            debug_assert_eq!(len, count, "allocation should be the requested size");
                        }
                        Value::View { start, count }
                    }

                    Self::Del => {
                        let [Value::View { start, count }] =
                            <[_; 1]>::try_from(args).expect("bad argcount")
                        else {
                            unimplemented!("should be guaranteed by static analysis");
                        };
                        env.dealloc(Range {
                            end: EnvId(start.0.checked_add(count).expect("malformed view")),
                            start,
                        });
                        Value::None
                    }

                    Self::Index => {
                        let [arr, idx] = <[_; 2]>::try_from(args).expect("bad argcount");
                        match (arr, idx) {
                            (Value::Text(s), Value::Uint(i)) => {
                                if let Some(ch) = s.chars().nth(i) {
                                    Value::Char(ch)
                                } else {
                                    return ControlFlow::Err(Failure::OutOfBounds {
                                        len: s.chars().count(),
                                        idx: i,
                                    });
                                }
                            }

                            (Value::View { start, count }, Value::Uint(i)) => {
                                if i < count {
                                    assert!(start.0.checked_add(count).is_some(), "malformed view");
                                    #[expect(
                                        clippy::arithmetic_side_effects,
                                        reason = "`i <= count` and `start + count` is valid, so `start + i` must be"
                                    )]
                                    Value::Var(EnvId(start.0 + i))
                                } else {
                                    return ControlFlow::Err(Failure::OutOfBounds {
                                        len: count,
                                        idx: i,
                                    });
                                }
                            }

                            (Value::Var(_), _) => unimplemented!("should have been unraveled"),

                            (arr, idx) => todo!(
                                "error: incompatible: {arr:?}[{idx:?}]{}",
                                if matches!(idx, Value::Uint(_)) {
                                    ""
                                } else {
                                    "\n remember: only uint can be used for indexing"
                                }
                            ),
                        }
                    }

                    // what index type?
                    Self::Slice => todo!("exec Slice"),

                    Self::Coalesce => {
                        let [x] = <[_; 1]>::try_from(args).expect("bad argcount");
                        if matches!(x, Value::None | Value::Fail(_)) {
                            return ControlFlow::Return(x);
                        }
                        x
                    }

                    Self::Szof => {
                        let [x] = <[_; 1]>::try_from(args).expect("bad argcount");
                        Value::Uint(match x {
                            Value::None => 0,
                            Value::Char(ch) => ch.len_utf8(),
                            Value::Text(s) => s.len(),
                            Value::Var(_) => todo!("reference size"),
                            Value::View { start: _, count } => count,

                            x => todo!(
                                "error: incompatible: szof {x:?}\n non-viewlike types should have their sizes baked in as literals by static analysis"
                            ),
                        })
                    }
                    Self::Xor => {
                        let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                        match (a, b) {
                            (Value::Bool(a), Value::Bool(b)) => Value::Bool(a ^ b),
                            (Value::Byte(a), Value::Byte(b)) => Value::Byte(a ^ b),
                            (Value::Uint(a), Value::Uint(b)) => Value::Uint(a ^ b),
                            (Value::Sint(a), Value::Sint(b)) => Value::Sint(a ^ b),

                            (a, b) => todo!("error: incompatible: {a:?} ^ {b:?}"),
                        }
                    }
                    Self::Xnor => {
                        let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                        match (a, b) {
                            (Value::Bool(a), Value::Bool(b)) => Value::Bool(!(a ^ b)),
                            (Value::Byte(a), Value::Byte(b)) => Value::Byte(!(a ^ b)),
                            (Value::Uint(a), Value::Uint(b)) => Value::Uint(!(a ^ b)),
                            (Value::Sint(a), Value::Sint(b)) => Value::Sint(!(a ^ b)),

                            (a, b) => todo!("error: incompatible: {a:?} !^ {b:?}"),
                        }
                    }
                    Self::Not => {
                        let [x] = <[_; 1]>::try_from(args).expect("bad argcount");
                        match x {
                            Value::Bool(x) => Value::Bool(!x),
                            Value::Byte(x) => Value::Byte(!x),
                            Value::Uint(x) => Value::Uint(!x),
                            Value::Sint(x) => Value::Sint(!x),

                            _ => todo!("error: unsupported"),
                        }
                    }
                    Self::Exists => {
                        let [x] = <[_; 1]>::try_from(args).expect("bad argcount");
                        Value::Bool(match x {
                            Value::None | Value::Fail(_) => false,

                            Value::Bool(_) | Value::Byte(_) | Value::Uint(_) | Value::Sint(_) => {
                                true
                            }

                            Value::Flpt(x) => !x.is_nan(),
                            Value::Char(x) => x != '\0',
                            Value::Text(x) => !x.is_empty(),

                            Value::Var(_) => todo!(),
                            Value::View { .. } => todo!(),
                        })
                    }
                    Self::Add => {
                        let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                        match (a, b) {
                            (Value::Byte(a), Value::Byte(b)) => {
                                a.checked_add(b).map_or(Value::None, Value::Byte)
                            }
                            (Value::Uint(a), Value::Uint(b)) => {
                                a.checked_add(b).map_or(Value::None, Value::Uint)
                            }
                            (Value::Sint(a), Value::Sint(b)) => {
                                a.checked_add(b).map_or(Value::None, Value::Sint)
                            }
                            (Value::Flpt(a), Value::Flpt(b)) => Value::Flpt(a + b),

                            (Value::Text(a), Value::None) => Value::Text(format!("{a}none")),
                            (Value::Text(a), Value::Bool(b)) => Value::Text(format!("{a}{b}")),
                            (Value::Text(a), Value::Byte(b)) => Value::Text(format!("{a}{b}")),
                            (Value::Text(a), Value::Uint(b)) => Value::Text(format!("{a}{b}")),
                            (Value::Text(a), Value::Sint(b)) => Value::Text(format!("{a}{b}")),
                            (Value::Text(a), Value::Flpt(b)) => Value::Text(format!("{a}{b}")),
                            (Value::Text(a), Value::Char(b)) => Value::Text(format!("{a}{b}")),

                            (Value::None, Value::Text(b)) => Value::Text(format!("none{b}")),
                            (Value::Bool(a), Value::Text(b)) => Value::Text(format!("{a}{b}")),
                            (Value::Byte(a), Value::Text(b)) => Value::Text(format!("{a}{b}")),
                            (Value::Uint(a), Value::Text(b)) => Value::Text(format!("{a}{b}")),
                            (Value::Sint(a), Value::Text(b)) => Value::Text(format!("{a}{b}")),
                            (Value::Flpt(a), Value::Text(b)) => Value::Text(format!("{a}{b}")),
                            (Value::Char(a), Value::Text(b)) => Value::Text(format!("{a}{b}")),

                            (Value::Text(a), Value::Text(b)) => Value::Text(format!("{a}{b}")),

                            (a, b) => todo!("error: incompatible: {a:?} + {b:?}"),
                        }
                    }
                    Self::Sub => {
                        let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                        match (a, b) {
                            (Value::Byte(a), Value::Byte(b)) => {
                                a.checked_sub(b).map_or(Value::None, Value::Byte)
                            }
                            (Value::Uint(a), Value::Uint(b)) => {
                                a.checked_sub(b).map_or(Value::None, Value::Uint)
                            }
                            (Value::Sint(a), Value::Sint(b)) => {
                                a.checked_sub(b).map_or(Value::None, Value::Sint)
                            }
                            (Value::Flpt(a), Value::Flpt(b)) => Value::Flpt(a - b),

                            (a, b) => todo!("error: incompatible: {a:?} - {b:?}"),
                        }
                    }
                    Self::Neg => {
                        let [x] = <[_; 1]>::try_from(args).expect("bad argcount");
                        match x {
                            Value::Sint(x) => x.checked_neg().map_or(Value::None, Value::Sint),
                            Value::Flpt(x) => Value::Flpt(-x),

                            x => todo!("error: unsupported: -{x:?}"),
                        }
                    }
                    Self::Mul => {
                        let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                        match (a, b) {
                            (Value::Byte(a), Value::Byte(b)) => {
                                a.checked_mul(b).map_or(Value::None, Value::Byte)
                            }
                            (Value::Uint(a), Value::Uint(b)) => {
                                a.checked_mul(b).map_or(Value::None, Value::Uint)
                            }
                            (Value::Sint(a), Value::Sint(b)) => {
                                a.checked_mul(b).map_or(Value::None, Value::Sint)
                            }
                            (Value::Flpt(a), Value::Flpt(b)) => Value::Flpt(a * b),

                            (a, b) => todo!("error: incompatible: {a:?} * {b:?}"),
                        }
                    }
                    Self::Pow => {
                        let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                        match (a, b) {
                            (Value::Byte(a), Value::Byte(b)) => Value::Byte(a.pow(b.into())),
                            (Value::Uint(a), Value::Uint(b)) => {
                                b.try_into().map_or(Value::None, |b| Value::Uint(a.pow(b)))
                            }
                            (Value::Sint(a), Value::Uint(b)) => {
                                b.try_into().map_or(Value::None, |b| Value::Sint(a.pow(b)))
                            }
                            (Value::Flpt(a), Value::Flpt(b)) => Value::Flpt(a.powf(b)),

                            (a, b) => todo!("error: incompatible: {a:?} ** {b:?}"),
                        }
                    }
                    Self::Div => {
                        let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                        match (a, b) {
                            (Value::Byte(a), Value::Byte(b)) => {
                                Value::Byte(a.checked_div(b).ok_or(Failure::DivByZero)?)
                            }
                            (Value::Uint(a), Value::Uint(b)) => {
                                Value::Uint(a.checked_div(b).ok_or(Failure::DivByZero)?)
                            }
                            (Value::Sint(a), Value::Sint(b)) => {
                                Value::Sint(a.checked_div(b).ok_or(Failure::DivByZero)?)
                            }
                            (Value::Flpt(a), Value::Flpt(b)) => Value::Flpt(a / b),

                            (a, b) => todo!("error: incompatible: {a:?} / {b:?}"),
                        }
                    }
                    Self::Rem => {
                        let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                        match (a, b) {
                            (Value::Byte(a), Value::Byte(b)) => {
                                Value::Byte(a.checked_rem(b).ok_or(Failure::DivByZero)?)
                            }
                            (Value::Uint(a), Value::Uint(b)) => {
                                Value::Uint(a.checked_rem(b).ok_or(Failure::DivByZero)?)
                            }
                            (Value::Sint(a), Value::Sint(b)) => {
                                Value::Sint(a.checked_rem(b).ok_or(Failure::DivByZero)?)
                            }
                            (Value::Flpt(a), Value::Flpt(b)) => Value::Flpt(a % b),

                            (a, b) => todo!("error: incompatible: {a:?} % {b:?}"),
                        }
                    }

                    Self::Shl => {
                        let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                        match (a, b) {
                            (Value::Byte(a), Value::Byte(b)) => Value::Byte(a.bshl(b)),
                            (Value::Byte(a), Value::Uint(b)) => Value::Byte(a.bshl(b)),
                            (Value::Byte(a), Value::Sint(b)) => Value::Byte(a.bshl(b)),

                            (Value::Uint(a), Value::Byte(b)) => Value::Uint(a.bshl(b)),
                            (Value::Uint(a), Value::Uint(b)) => Value::Uint(a.bshl(b)),
                            (Value::Uint(a), Value::Sint(b)) => Value::Uint(a.bshl(b)),

                            (Value::Sint(a), Value::Byte(b)) => Value::Sint(a.bshl(b)),
                            (Value::Sint(a), Value::Uint(b)) => Value::Sint(a.bshl(b)),
                            (Value::Sint(a), Value::Sint(b)) => Value::Sint(a.bshl(b)),

                            (a, b) => todo!("error: incompatible: {a:?} << {b:?}"),
                        }
                    }
                    Self::Shr => {
                        let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                        match (a, b) {
                            (Value::Byte(a), Value::Byte(b)) => Value::Byte(a.bshr(b)),
                            (Value::Byte(a), Value::Uint(b)) => Value::Byte(a.bshr(b)),
                            (Value::Byte(a), Value::Sint(b)) => Value::Byte(a.bshr(b)),

                            (Value::Uint(a), Value::Byte(b)) => Value::Uint(a.bshr(b)),
                            (Value::Uint(a), Value::Uint(b)) => Value::Uint(a.bshr(b)),
                            (Value::Uint(a), Value::Sint(b)) => Value::Uint(a.bshr(b)),

                            (Value::Sint(a), Value::Byte(b)) => Value::Sint(a.bshr(b)),
                            (Value::Sint(a), Value::Uint(b)) => Value::Sint(a.bshr(b)),
                            (Value::Sint(a), Value::Sint(b)) => Value::Sint(a.bshr(b)),

                            (a, b) => todo!("error: incompatible: {a:?} >> {b:?}"),
                        }
                    }
                    Self::Rotl => {
                        let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                        match (a, b) {
                            (Value::Byte(a), Value::Byte(b)) => Value::Byte(a.rotl(b)),
                            (Value::Byte(a), Value::Uint(b)) => Value::Byte(a.rotl(b)),
                            (Value::Byte(a), Value::Sint(b)) => Value::Byte(a.rotl(b)),

                            (Value::Uint(a), Value::Byte(b)) => Value::Uint(a.rotl(b)),
                            (Value::Uint(a), Value::Uint(b)) => Value::Uint(a.rotl(b)),
                            (Value::Uint(a), Value::Sint(b)) => Value::Uint(a.rotl(b)),

                            (Value::Sint(a), Value::Byte(b)) => Value::Sint(a.rotl(b)),
                            (Value::Sint(a), Value::Uint(b)) => Value::Sint(a.rotl(b)),
                            (Value::Sint(a), Value::Sint(b)) => Value::Sint(a.rotl(b)),

                            (a, b) => todo!("error: incompatible: {a:?} [<<] {b:?}"),
                        }
                    }
                    Self::Rotr => {
                        let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                        match (a, b) {
                            (Value::Byte(a), Value::Byte(b)) => Value::Byte(a.rotr(b)),
                            (Value::Byte(a), Value::Uint(b)) => Value::Byte(a.rotr(b)),
                            (Value::Byte(a), Value::Sint(b)) => Value::Byte(a.rotr(b)),

                            (Value::Uint(a), Value::Byte(b)) => Value::Uint(a.rotr(b)),
                            (Value::Uint(a), Value::Uint(b)) => Value::Uint(a.rotr(b)),
                            (Value::Uint(a), Value::Sint(b)) => Value::Uint(a.rotr(b)),

                            (Value::Sint(a), Value::Byte(b)) => Value::Sint(a.rotr(b)),
                            (Value::Sint(a), Value::Uint(b)) => Value::Sint(a.rotr(b)),
                            (Value::Sint(a), Value::Sint(b)) => Value::Sint(a.rotr(b)),

                            (a, b) => todo!("error: incompatible: {a:?} [>>] {b:?}"),
                        }
                    }

                    Self::Eq => {
                        let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                        Value::Bool(match (a, b) {
                            (Value::None, Value::None) => todo!("none equality"),
                            (Value::Fail(_), Value::Fail(_)) => todo!("failure equality"),
                            (Value::Bool(a), Value::Bool(b)) => a == b,
                            (Value::Byte(a), Value::Byte(b)) => a == b,
                            (Value::Uint(a), Value::Uint(b)) => a == b,
                            (Value::Sint(a), Value::Sint(b)) => a == b,
                            (Value::Flpt(a), Value::Flpt(b)) => a == b,
                            (Value::Char(a), Value::Char(b)) => a == b,
                            (Value::Text(a), Value::Text(b)) => a == b,

                            (a, b) => todo!("error: incompatible: {a:?} == {b:?}"),
                        })
                    }
                    Self::Ne => {
                        let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                        Value::Bool(match (a, b) {
                            (Value::None, Value::None) => todo!("none equality"),
                            (Value::Fail(_), Value::Fail(_)) => todo!("failure equality"),
                            (Value::Bool(a), Value::Bool(b)) => a != b,
                            (Value::Byte(a), Value::Byte(b)) => a != b,
                            (Value::Uint(a), Value::Uint(b)) => a != b,
                            (Value::Sint(a), Value::Sint(b)) => a != b,
                            (Value::Flpt(a), Value::Flpt(b)) => a != b,
                            (Value::Char(a), Value::Char(b)) => a != b,
                            (Value::Text(a), Value::Text(b)) => a != b,

                            (a, b) => todo!("error: incompatible: {a:?} != {b:?}"),
                        })
                    }

                    Self::Lt => {
                        let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                        Value::Bool(match (a, b) {
                            (Value::Byte(a), Value::Byte(b)) => a < b,
                            (Value::Uint(a), Value::Uint(b)) => a < b,
                            (Value::Sint(a), Value::Sint(b)) => a < b,
                            (Value::Flpt(a), Value::Flpt(b)) => a < b,
                            (Value::Char(a), Value::Char(b)) => a < b,
                            (Value::Text(a), Value::Text(b)) => a < b,

                            (a, b) => todo!("error: incompatible: {a:?} < {b:?}"),
                        })
                    }
                    Self::Gt => {
                        let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                        Value::Bool(match (a, b) {
                            (Value::Byte(a), Value::Byte(b)) => a > b,
                            (Value::Uint(a), Value::Uint(b)) => a > b,
                            (Value::Sint(a), Value::Sint(b)) => a > b,
                            (Value::Flpt(a), Value::Flpt(b)) => a > b,
                            (Value::Char(a), Value::Char(b)) => a > b,
                            (Value::Text(a), Value::Text(b)) => a > b,

                            (a, b) => todo!("error: incompatible: {a:?} > {b:?}"),
                        })
                    }
                    Self::Le => {
                        let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                        Value::Bool(match (a, b) {
                            (Value::Byte(a), Value::Byte(b)) => a <= b,
                            (Value::Uint(a), Value::Uint(b)) => a <= b,
                            (Value::Sint(a), Value::Sint(b)) => a <= b,
                            (Value::Flpt(a), Value::Flpt(b)) => a <= b,
                            (Value::Char(a), Value::Char(b)) => a <= b,
                            (Value::Text(a), Value::Text(b)) => a <= b,

                            (a, b) => todo!("error: incompatible: {a:?} <= {b:?}"),
                        })
                    }
                    Self::Ge => {
                        let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                        Value::Bool(match (a, b) {
                            (Value::Byte(a), Value::Byte(b)) => a >= b,
                            (Value::Uint(a), Value::Uint(b)) => a >= b,
                            (Value::Sint(a), Value::Sint(b)) => a >= b,
                            (Value::Flpt(a), Value::Flpt(b)) => a >= b,
                            (Value::Char(a), Value::Char(b)) => a >= b,
                            (Value::Text(a), Value::Text(b)) => a >= b,

                            (a, b) => todo!("error: incompatible: {a:?} >= {b:?}"),
                        })
                    }
                }
            }
        })
    }
}
