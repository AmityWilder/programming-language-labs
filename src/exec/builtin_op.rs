use crate::{
    error::fail::Failure,
    exec::{
        ControlFlow, EnvId, Value, View,
        env::Environment,
        funcs::FuncTable,
        invalid_id,
        mir::Expr,
        serde::{Deserialize, DeserializeExt as _, Serialize},
    },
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

impl Serialize for BuiltinConversion {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        match self {
            Self::Bool => 0u8,
            Self::Byte => 1u8,
            Self::Uint => 2u8,
            Self::Sint => 3u8,
            Self::Flpt => 4u8,
            Self::Char => 5u8,
            Self::Text => 6u8,
        }
        .serialize(stream)
    }
}

impl Deserialize for BuiltinConversion {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        match u8::deserialize(stream)? {
            0u8 => Ok(Self::Bool),
            1u8 => Ok(Self::Byte),
            2u8 => Ok(Self::Uint),
            3u8 => Ok(Self::Sint),
            4u8 => Ok(Self::Flpt),
            5u8 => Ok(Self::Char),
            6u8 => Ok(Self::Text),
            x => Err(std::io::Error::other(format!(
                "unknown variant for BuiltinConversion: {x}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Hash)]
pub enum ErrorHandle {
    Empty,
    Error,
    Panic,
}

impl Serialize for ErrorHandle {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        match self {
            Self::Empty => 0u8,
            Self::Error => 1u8,
            Self::Panic => 2u8,
        }
        .serialize(stream)
    }
}

impl Deserialize for ErrorHandle {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        match u8::deserialize(stream)? {
            0u8 => Ok(Self::Empty),
            1u8 => Ok(Self::Error),
            2u8 => Ok(Self::Panic),
            x => Err(std::io::Error::other(format!(
                "unknown variant for ErrorHandle: {x}"
            ))),
        }
    }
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

impl Serialize for TransmuteTarget {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        match self {
            Self::None => 0u8,
            Self::Fail => 1u8,
            Self::Bool => 2u8,
            Self::Byte => 3u8,
            Self::Uint => 4u8,
            Self::Sint => 5u8,
            Self::Flpt => 6u8,
            Self::Char => 7u8,
            Self::Text => 8u8,
        }
        .serialize(stream)
    }
}

impl Deserialize for TransmuteTarget {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        match u8::deserialize(stream)? {
            0u8 => Ok(Self::None),
            1u8 => Ok(Self::Fail),
            2u8 => Ok(Self::Bool),
            3u8 => Ok(Self::Byte),
            4u8 => Ok(Self::Uint),
            5u8 => Ok(Self::Sint),
            6u8 => Ok(Self::Flpt),
            7u8 => Ok(Self::Char),
            8u8 => Ok(Self::Text),
            x => Err(std::io::Error::other(format!(
                "unknown variant for TransmuteTarget: {x}"
            ))),
        }
    }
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

    Call,
    Ref,

    // std-only
    __DbgHeap,
    __DbgStack,
    __DbgEnv,
    __Time,
}

impl Serialize for BuiltinOp {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        match self {
            Self::Convert(_, _) => 0u8,
            Self::Transmute(_) => 1u8,
            Self::Assign => 2u8,
            Self::AndAssign => 3u8,
            Self::OrAssign => 4u8,
            Self::XorAssign => 5u8,
            Self::NandAssign => 6u8,
            Self::NorAssign => 7u8,
            Self::XnorAssign => 8u8,
            Self::AddAssign => 9u8,
            Self::SubAssign => 10u8,
            Self::MulAssign => 11u8,
            Self::PowAssign => 12u8,
            Self::DivAssign => 13u8,
            Self::RemAssign => 14u8,
            Self::ShlAssign => 15u8,
            Self::ShrAssign => 16u8,
            Self::RotlAssign => 17u8,
            Self::RotrAssign => 18u8,
            Self::Inpt => 19u8,
            Self::Prnt => 20u8,
            Self::Read => 21u8,
            Self::Wrte => 22u8,
            Self::New => 23u8,
            Self::Rsz => 24u8,
            Self::Gro => 25u8,
            Self::Del => 26u8,
            Self::Szof => 27u8,
            Self::Exists => 28u8,
            Self::Index => 29u8,
            Self::Slice => 30u8,
            Self::Incr => 31u8,
            Self::Decr => 32u8,
            Self::Coalesce => 33u8,
            Self::Not => 34u8,
            Self::And => 35u8,
            Self::Or => 36u8,
            Self::Xor => 37u8,
            Self::Nand => 38u8,
            Self::Nor => 39u8,
            Self::Xnor => 40u8,
            Self::Eq => 41u8,
            Self::Ne => 42u8,
            Self::Lt => 43u8,
            Self::Gt => 44u8,
            Self::Le => 45u8,
            Self::Ge => 46u8,
            Self::Neg => 47u8,
            Self::Add => 48u8,
            Self::Sub => 49u8,
            Self::Mul => 50u8,
            Self::Div => 51u8,
            Self::Rem => 52u8,
            Self::Pow => 53u8,
            Self::Shl => 54u8,
            Self::Shr => 55u8,
            Self::Rotl => 56u8,
            Self::Rotr => 57u8,
            Self::Call => 58u8,
            Self::Ref => 59u8,
            Self::__DbgHeap => 60u8,
            Self::__DbgStack => 61u8,
            Self::__DbgEnv => 62u8,
            Self::__Time => 63u8,
        }
        .serialize(stream)?;
        match self {
            Self::Convert(target, err) => {
                target.serialize(stream)?;
                err.serialize(stream)
            }
            Self::Transmute(target) => target.serialize(stream),
            _ => Ok(()),
        }
    }
}

impl Deserialize for BuiltinOp {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(match stream.deserialize()? {
            0u8 => Self::Convert(stream.deserialize()?, stream.deserialize()?),
            1u8 => Self::Transmute(stream.deserialize()?),
            2u8 => Self::Assign,
            3u8 => Self::AndAssign,
            4u8 => Self::OrAssign,
            5u8 => Self::XorAssign,
            6u8 => Self::NandAssign,
            7u8 => Self::NorAssign,
            8u8 => Self::XnorAssign,
            9u8 => Self::AddAssign,
            10u8 => Self::SubAssign,
            11u8 => Self::MulAssign,
            12u8 => Self::PowAssign,
            13u8 => Self::DivAssign,
            14u8 => Self::RemAssign,
            15u8 => Self::ShlAssign,
            16u8 => Self::ShrAssign,
            17u8 => Self::RotlAssign,
            18u8 => Self::RotrAssign,
            19u8 => Self::Inpt,
            20u8 => Self::Prnt,
            21u8 => Self::Read,
            22u8 => Self::Wrte,
            23u8 => Self::New,
            24u8 => Self::Rsz,
            25u8 => Self::Gro,
            26u8 => Self::Del,
            27u8 => Self::Szof,
            28u8 => Self::Exists,
            29u8 => Self::Index,
            30u8 => Self::Slice,
            31u8 => Self::Incr,
            32u8 => Self::Decr,
            33u8 => Self::Coalesce,
            34u8 => Self::Not,
            35u8 => Self::And,
            36u8 => Self::Or,
            37u8 => Self::Xor,
            38u8 => Self::Nand,
            39u8 => Self::Nor,
            40u8 => Self::Xnor,
            41u8 => Self::Eq,
            42u8 => Self::Ne,
            43u8 => Self::Lt,
            44u8 => Self::Gt,
            45u8 => Self::Le,
            46u8 => Self::Ge,
            47u8 => Self::Neg,
            48u8 => Self::Add,
            49u8 => Self::Sub,
            50u8 => Self::Mul,
            51u8 => Self::Div,
            52u8 => Self::Rem,
            53u8 => Self::Pow,
            54u8 => Self::Shl,
            55u8 => Self::Shr,
            56u8 => Self::Rotl,
            57u8 => Self::Rotr,
            58u8 => Self::Call,
            59u8 => Self::Ref,
            60u8 => Self::__DbgHeap,
            61u8 => Self::__DbgStack,
            62u8 => Self::__DbgEnv,
            63u8 => Self::__Time,
            x => {
                return Err(std::io::Error::other(format!(
                    "unknown variant for BuiltinOp: {x}"
                )));
            }
        })
    }
}

impl BuiltinOp {
    fn assign(
        self,
        funs: &FuncTable,
        env: &mut Environment,
        var: EnvId,
        rest: &[Expr],
    ) -> ControlFlow<Failure, Value> {
        let [rhs] = rest else {
            unimplemented!("bad argcount")
        };
        let mut value = rhs.eval(funs, env)?;
        value = env
            .get_read(value)
            .unwrap_or_else(|id| invalid_id!(id, env, self));
        if cfg!(debug_assertions)
            && let Some(x) = env.get(var)
            && std::mem::discriminant(x) != std::mem::discriminant(&value)
            && !(matches!(x, Value::None | Value::Fail(_))
                || matches!(value, Value::None | Value::Fail(_)))
        {
            return ControlFlow::Err(Failure::Other(format!(
                "type mismatch: attempted to assign {value:?} to {var:?}, which is currently {x:?}"
            )));
        }
        env.assign(var, value);
        ControlFlow::Ok(Value::None)
    }

    fn op_assign(
        self,
        funs: &FuncTable,
        env: &mut Environment,
        var: EnvId,
        rest: &[Expr],
    ) -> ControlFlow<Failure, Value> {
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
        let [rhs] = rest else {
            unimplemented!("bad argcount")
        };
        let mut rhs = rhs.eval(funs, env)?;
        rhs = env
            .get_read(rhs)
            .unwrap_or_else(|id| invalid_id!(id, env, self));
        let var = env
            .get_deref_mut(var)
            .expect("cannot initialize with mutator; need something to mutate");
        // TODO: what if lhs shouldn't be evaluated multiple times
        // TODO: replace this with the individual operator methods once those are separated out
        let value = op.eval_trivial([var.clone(), rhs].to_vec())?;
        debug_assert!(
            !matches!(value, Value::Var(_)),
            "eval_trivial should not return a reference"
        );
        *var = value;
        ControlFlow::Ok(Value::None)
    }

    fn iterate(
        self,
        env: &mut Environment,
        var: EnvId,
        rest: &[Expr],
    ) -> ControlFlow<Failure, Value> {
        debug_assert_eq!(rest, [], "should be unary");
        let var = env
            .get_deref_mut(var)
            .expect("cannot initialize with mutator; need something to mutate");
        ControlFlow::Ok(match (self, var) {
            (_, Value::Var(_)) => unreachable!(),

            // base case - when an iterator is finished, it may switch out with None which should never iterate
            (Self::Incr | Self::Decr, Value::None) => Value::None,

            // increment
            (Self::Incr, var @ &mut Value::Byte(n)) => {
                std::mem::replace(var, n.checked_add(1).map_or(Value::None, Value::Byte))
            }
            (Self::Incr, var @ &mut Value::Uint(n)) => {
                std::mem::replace(var, n.checked_add(1).map_or(Value::None, Value::Uint))
            }
            (Self::Incr, var @ &mut Value::Sint(n)) => {
                std::mem::replace(var, n.checked_add(1).map_or(Value::None, Value::Sint))
            }
            (Self::Incr, Value::Text(s)) => {
                if s.is_empty() {
                    Value::None
                } else {
                    Value::Char(s.remove(0))
                }
            }
            (Self::Incr, Value::View(View { start, count })) => {
                if let Some(n) = count.checked_sub(1) {
                    let res = Value::Var(*start);
                    *start = start.checked_add(1).expect("overflow"); // TODO: change this to an error
                    *count = n;
                    res
                } else {
                    // already len 0
                    Value::None
                }
            }
            (Self::Incr, x) => unimplemented!("unsupported: {x:?}++"),

            // decrement
            (Self::Decr, var @ &mut Value::Byte(n)) => {
                std::mem::replace(var, n.checked_sub(1).map_or(Value::None, Value::Byte))
            }
            (Self::Decr, var @ &mut Value::Uint(n)) => {
                std::mem::replace(var, n.checked_sub(1).map_or(Value::None, Value::Uint))
            }
            (Self::Decr, var @ &mut Value::Sint(n)) => {
                std::mem::replace(var, n.checked_sub(1).map_or(Value::None, Value::Sint))
            }
            (Self::Decr, Value::Text(s)) => {
                // TBD: is it intuitive for `--` to be `next_back`?
                if let Some(ch) = s.pop() {
                    Value::Char(ch)
                } else {
                    Value::None
                }
            }
            (Self::Decr, Value::View(View { start, count })) => {
                if let Some(n) = count.checked_sub(1) {
                    // count after subtraction is the index of the final item
                    let end = start.checked_add(n).expect("overflow"); // TODO: change this to an error
                    *count = n;
                    Value::Var(end)
                } else {
                    // already len 0
                    Value::None
                }
            }
            (Self::Decr, x) => unimplemented!("unsupported: {x:?}--"),

            _ => unreachable!("guarded by Incr | Decr"),
        })
    }

    fn eval_mutate(
        self,
        funs: &FuncTable,
        env: &mut Environment,
        args: &[Expr],
    ) -> ControlFlow<Failure, Value> {
        let [dst, rest @ ..] = args else {
            unimplemented!("missing assignment target")
        };
        let Value::Var(var) = dst.eval(funs, env)? else {
            return ControlFlow::Err(Failure::ImmutableAssignment);
        };
        // invalid ID just means we're assigning it for the first time here
        let var = env.get_var(var).unwrap_or_else(std::convert::identity);
        match self {
            // unary
            Self::Incr | Self::Decr => self.iterate(env, var, rest),

            // binary
            Self::Assign => self.assign(funs, env, var, rest),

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
            | Self::RotrAssign => self.op_assign(funs, env, var, rest),

            _ => unreachable!("guarded by outer match arm"),
        }
    }

    fn eval_short_circuit(
        self,
        funs: &FuncTable,
        env: &mut Environment,
        args: &[Expr],
    ) -> ControlFlow<Failure, Value> {
        assert_eq!(args.len(), 2, "should be binary");
        let mut args = args.iter().map(|arg| {
            let val = arg.eval(funs, env)?;
            ControlFlow::Ok(
                env.get_read(val)
                    .unwrap_or_else(|id| invalid_id!(id, env, self)),
            )
        });
        ControlFlow::Ok(
            match args.next().expect("should have at least two arguments")? {
                Value::Bool(a) => {
                    let res = match self {
                        Self::And | Self::Nand => {
                            a && match args.next().expect("should have at least two arguments")? {
                                Value::Bool(b) => b,
                                actual => panic!(
                                    "expected bool, found {actual:?}; should be guaranteed by static analysis"
                                ),
                            }
                        }
                        Self::Or | Self::Nor => {
                            a || match args.next().expect("should have at least two arguments")? {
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

                a => unimplemented!(
                    "incompatible: {a:?} {} _",
                    match self {
                        Self::And => Punctuation::And,
                        Self::Or => Punctuation::Or,
                        Self::Nand => Punctuation::Nand,
                        Self::Nor => Punctuation::Nor,
                        _ => unreachable!(),
                    }
                ),
            },
        )
    }

    fn convert(self, args: Vec<Value>) -> ControlFlow<Failure, Value> {
        use BuiltinConversion::*;
        let Self::Convert(target, err_handle) = self else {
            unreachable!();
        };
        let [x] = <[_; 1]>::try_from(args).expect("bad argcount");
        ControlFlow::Ok('infallible: {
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
                        Value::Bool(x) => if x { Keyword::True } else { Keyword::Fals }
                            .as_str()
                            .to_owned(),
                        Value::Byte(x) => x.to_string(),
                        Value::Uint(x) => x.to_string(),
                        Value::Sint(x) => x.to_string(),
                        Value::Flpt(x) => x.to_string(),
                        Value::Char(x) => x.encode_utf8(&mut [0; char::MAX_LEN_UTF8]).to_owned(),

                        Value::View { .. } => todo!("stringify view"),
                        Value::Text(_) => unreachable!("identity"),
                        Value::Var(_) => {
                            unimplemented!("should have been unraveled")
                        }
                        Value::Func(id) => format!("{id:?}"),
                    });
                }

                // parse
                (Value::Text(s), target) => match target {
                    Bool => s.parse().map(Value::Bool).map_err(|_| Failure::ParseBool),
                    Byte => s.parse().map(Value::Byte).map_err(|_| Failure::ParseInt),
                    Uint => s.parse().map(Value::Uint).map_err(|_| Failure::ParseInt),
                    Sint => s.parse().map(Value::Sint).map_err(|_| Failure::ParseInt),
                    Flpt => s.parse().map(Value::Flpt).map_err(|_| Failure::ParseFlt),
                    Char => s.parse().map(Value::Char).map_err(|_| Failure::ParseChar),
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
                            Value::Func(_) => "func",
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
                (Value::Func(_), _) => todo!("func conversion"),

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
                        use crate::highlight::style::{Color, Style, StyleWrapper as _};
                        let style = Style::new().foreground(Color::BrightRed).bold(true);
                        println!(
                            "\n\n{}error{}: conversion promised to be infallible, but failed at runtime",
                            style.begin(),
                            style.end()
                        );
                        std::process::exit(1)
                    }
                },
            }
        })
    }

    fn transmute(self, args: Vec<Value>) -> ControlFlow<Failure, Value> {
        // TODO: make this more generalized
        use TransmuteTarget::{Bool, Byte, Char, Fail, Flpt, Sint, Text, Uint};
        let Self::Transmute(target) = self else {
            unreachable!()
        };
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
            Value::Func(_) => {
                todo!("transmute func")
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
                Value::Func(_) => "func",
                Value::Var(_) => "var",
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

    fn eval_trivial(self, args: Vec<Value>) -> ControlFlow<Failure, Value> {
        ControlFlow::Ok(match self {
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
                    Value::View(View { start: _, count }) => count,

                    x => unimplemented!(
                        "incompatible: szof {x:?}\n non-viewlike types should have their sizes baked in as literals by static analysis"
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

                    (a, b) => unimplemented!("incompatible: {a:?} ^ {b:?}"),
                }
            }
            Self::Xnor => {
                let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                match (a, b) {
                    (Value::Bool(a), Value::Bool(b)) => Value::Bool(!(a ^ b)),
                    (Value::Byte(a), Value::Byte(b)) => Value::Byte(!(a ^ b)),
                    (Value::Uint(a), Value::Uint(b)) => Value::Uint(!(a ^ b)),
                    (Value::Sint(a), Value::Sint(b)) => Value::Sint(!(a ^ b)),

                    (a, b) => unimplemented!("incompatible: {a:?} !^ {b:?}"),
                }
            }
            Self::Not => {
                let [x] = <[_; 1]>::try_from(args).expect("bad argcount");
                match x {
                    Value::Bool(x) => Value::Bool(!x),
                    Value::Byte(x) => Value::Byte(!x),
                    Value::Uint(x) => Value::Uint(!x),
                    Value::Sint(x) => Value::Sint(!x),

                    _ => unimplemented!("unsupported"),
                }
            }
            Self::Exists => {
                let [x] = <[_; 1]>::try_from(args).expect("bad argcount");
                Value::Bool(match x {
                    Value::None | Value::Fail(_) => false,

                    Value::Bool(_)
                    | Value::Byte(_)
                    | Value::Uint(_)
                    | Value::Sint(_)
                    | Value::Func(_)
                    | Value::View { .. } => true,

                    Value::Flpt(x) => !x.is_nan(),
                    Value::Char(x) => x != '\0',
                    Value::Text(x) => !x.is_empty(),

                    Value::Var(_) => unreachable!("should have been unraveled"),
                })
            }
            Self::Add => {
                let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                match (a, b) {
                    (Value::Byte(a), Value::Byte(b)) => a
                        .checked_add(b)
                        .map_or(Value::Fail(Failure::IntOverflow), Value::Byte),
                    (Value::Uint(a), Value::Uint(b)) => a
                        .checked_add(b)
                        .map_or(Value::Fail(Failure::IntOverflow), Value::Uint),
                    (Value::Sint(a), Value::Sint(b)) => a
                        .checked_add(b)
                        .map_or(Value::Fail(Failure::IntOverflow), Value::Sint),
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

                    (a, b) => unimplemented!("incompatible: {a:?} + {b:?}"),
                }
            }
            Self::Sub => {
                let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                match (a, b) {
                    (Value::Byte(a), Value::Byte(b)) => a
                        .checked_sub(b)
                        .map_or(Value::Fail(Failure::IntOverflow), Value::Byte),
                    (Value::Uint(a), Value::Uint(b)) => a
                        .checked_sub(b)
                        .map_or(Value::Fail(Failure::IntOverflow), Value::Uint),
                    (Value::Sint(a), Value::Sint(b)) => a
                        .checked_sub(b)
                        .map_or(Value::Fail(Failure::IntOverflow), Value::Sint),
                    (Value::Flpt(a), Value::Flpt(b)) => Value::Flpt(a - b),

                    (a, b) => unimplemented!("incompatible: {a:?} - {b:?}"),
                }
            }
            Self::Neg => {
                let [x] = <[_; 1]>::try_from(args).expect("bad argcount");
                match x {
                    Value::Sint(x) => x
                        .checked_neg()
                        .map_or(Value::Fail(Failure::IntOverflow), Value::Sint),
                    Value::Flpt(x) => Value::Flpt(-x),

                    x => unimplemented!("unsupported: -{x:?}"),
                }
            }
            Self::Mul => {
                let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                match (a, b) {
                    (Value::Byte(a), Value::Byte(b)) => a
                        .checked_mul(b)
                        .map_or(Value::Fail(Failure::IntOverflow), Value::Byte),
                    (Value::Uint(a), Value::Uint(b)) => a
                        .checked_mul(b)
                        .map_or(Value::Fail(Failure::IntOverflow), Value::Uint),
                    (Value::Sint(a), Value::Sint(b)) => a
                        .checked_mul(b)
                        .map_or(Value::Fail(Failure::IntOverflow), Value::Sint),
                    (Value::Flpt(a), Value::Flpt(b)) => Value::Flpt(a * b),

                    (a, b) => unimplemented!("incompatible: {a:?} * {b:?}"),
                }
            }
            Self::Pow => {
                let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                match (a, b) {
                    (Value::Byte(a), Value::Byte(b)) => Value::Byte(a.pow(b.into())),
                    (Value::Uint(a), Value::Uint(b)) => b
                        .try_into()
                        .map_or(Value::Fail(Failure::IntOverflow), |b| Value::Uint(a.pow(b))),
                    (Value::Sint(a), Value::Uint(b)) => b
                        .try_into()
                        .map_or(Value::Fail(Failure::IntOverflow), |b| Value::Sint(a.pow(b))),
                    (Value::Flpt(a), Value::Flpt(b)) => Value::Flpt(a.powf(b)),

                    (a, b) => unimplemented!("incompatible: {a:?} ** {b:?}"),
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

                    (a, b) => unimplemented!("incompatible: {a:?} / {b:?}"),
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

                    (a, b) => unimplemented!("incompatible: {a:?} % {b:?}"),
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

                    (a, b) => unimplemented!("incompatible: {a:?} << {b:?}"),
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

                    (a, b) => unimplemented!("incompatible: {a:?} >> {b:?}"),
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

                    (a, b) => unimplemented!("incompatible: {a:?} [<<] {b:?}"),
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

                    (a, b) => unimplemented!("incompatible: {a:?} [>>] {b:?}"),
                }
            }

            Self::Eq => {
                let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                Value::Bool(match (a, b) {
                    (Value::None, other) | (other, Value::None) => matches!(other, Value::None),
                    (Value::Bool(a), Value::Bool(b)) => a == b,
                    (Value::Byte(a), Value::Byte(b)) => a == b,
                    (Value::Uint(a), Value::Uint(b)) => a == b,
                    (Value::Sint(a), Value::Sint(b)) => a == b,
                    (Value::Flpt(a), Value::Flpt(b)) => a == b,
                    (Value::Char(a), Value::Char(b)) => a == b,
                    (Value::Text(a), Value::Text(b)) => a == b,

                    (a, b) => unimplemented!("incompatible: {a:?} == {b:?}"),
                })
            }
            Self::Ne => {
                let [a, b] = <[_; 2]>::try_from(args).expect("bad argcount");
                Value::Bool(match (a, b) {
                    (Value::None, other) | (other, Value::None) => !matches!(other, Value::None),
                    (Value::Bool(a), Value::Bool(b)) => a != b,
                    (Value::Byte(a), Value::Byte(b)) => a != b,
                    (Value::Uint(a), Value::Uint(b)) => a != b,
                    (Value::Sint(a), Value::Sint(b)) => a != b,
                    (Value::Flpt(a), Value::Flpt(b)) => a != b,
                    (Value::Char(a), Value::Char(b)) => a != b,
                    (Value::Text(a), Value::Text(b)) => a != b,

                    (a, b) => unimplemented!("incompatible: {a:?} != {b:?}"),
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

                    (a, b) => unimplemented!("incompatible: {a:?} < {b:?}"),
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

                    (a, b) => unimplemented!("incompatible: {a:?} > {b:?}"),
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

                    (a, b) => unimplemented!("incompatible: {a:?} <= {b:?}"),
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

                    (a, b) => unimplemented!("incompatible: {a:?} >= {b:?}"),
                })
            }

            _ => unimplemented!("non-trivial: {self:?}"),
        })
    }

    fn eval_basic_inner(
        self,
        env: &mut Environment,
        args: Vec<Value>,
    ) -> ControlFlow<Failure, Value> {
        ControlFlow::Ok(match self {
            Self::Convert(_, _) => return self.convert(args),

            Self::Transmute(_) => return self.transmute(args),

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
                            Value::Func(id) => _ = write!(buf, "{id:?}"),

                            Value::View(View { start, count }) => {
                                let arr = Range {
                                    start,
                                    end: start.checked_add(count).expect("malformed view"),
                                };
                                // TBD: what if the view represents a user-defined type?
                                for id in arr {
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

                            Value::Var(_) => unimplemented!("should have been unraveled"),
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
                let [Value::Text(path)] = <[_; 1]>::try_from(args).expect("bad argcount") else {
                    unimplemented!("should be guaranteed by static analysis");
                };
                match std::fs::read_to_string(path.as_str()) {
                    Ok(s) => Value::Text(s),
                    Err(_) => Value::Fail(Failure::FailedRead),
                }
            }

            Self::Wrte => {
                let [Value::Text(path), data] = <[_; 2]>::try_from(args).expect("bad argcount")
                else {
                    unimplemented!("should be guaranteed by static analysis");
                };
                let data = match data {
                    Value::None => todo!("write none to file"),
                    // TBD: should the failure have to be converted to text instead?
                    Value::Fail(e) => e.to_string(),
                    Value::Bool(x) => if x { Keyword::True } else { Keyword::Fals }
                        .as_str()
                        .to_owned(),
                    Value::Byte(x) => x.to_string(),
                    Value::Uint(x) => x.to_string(),
                    Value::Sint(x) => x.to_string(),
                    Value::Flpt(x) => x.to_string(),
                    Value::Char(x) => x.encode_utf8(&mut [0; char::MAX_LEN_UTF8]).to_owned(),
                    Value::Text(s) => s,
                    Value::Func(id) => format!("{id:?}"),
                    Value::Var(_) => unimplemented!("should have been unraveled"),
                    Value::View { .. } => todo!("write bytes to file"),
                };
                if std::fs::write(path.as_str(), data).is_err() {
                    Value::Fail(Failure::FailedWrite)
                } else {
                    Value::None
                }
            }

            Self::New => {
                let [Value::Uint(count)] = <[_; 1]>::try_from(args).expect("bad argcount") else {
                    unimplemented!("should be guaranteed by static analysis");
                };
                let Range { start, end } = env.alloc(count);
                if cfg!(debug_assertions) {
                    debug_assert!(start <= end, "range should ordered");
                    let len = end
                        .offset_from(start)
                        .expect("allocated range should be valid");
                    debug_assert_eq!(len, count, "allocation should be the requested size");
                }
                Value::View(View { start, count })
            }

            Self::Rsz => {
                let [Value::View(View { start, count }), Value::Uint(new_count)] =
                    <[_; 2]>::try_from(args).expect("bad argcount")
                else {
                    unimplemented!("should be guaranteed by static analysis");
                };
                let Range { start, end } = env.realloc(
                    // TODO: extract this into a method
                    Range {
                        start,
                        end: start.checked_add(count).expect("malformed view"),
                    },
                    new_count,
                );
                // HACK: copied from Self::New
                if cfg!(debug_assertions) {
                    debug_assert!(start <= end, "range should ordered");
                    let len = end
                        .offset_from(start)
                        .expect("allocated range should be valid");
                    debug_assert_eq!(len, new_count, "allocation should be the requested size");
                }
                Value::View(View {
                    start,
                    count: new_count,
                })
            }

            Self::Gro => {
                // HACK: this is mostly copied from Self::Rsz
                let [Value::View(View { start, count }), Value::Uint(additional)] =
                    <[_; 2]>::try_from(args).expect("bad argcount")
                else {
                    unimplemented!("should be guaranteed by static analysis");
                };
                // TBD: should this have a more specific error?
                let new_count = count.checked_add(additional).ok_or(Failure::OutOfMemory)?;
                let Range { start, end } = env.grow(
                    // TODO: extract this into a method
                    Range {
                        start,
                        end: start.checked_add(count).expect("malformed view"),
                    },
                    additional,
                );
                // HACK: copied from Self::New
                if cfg!(debug_assertions) {
                    debug_assert!(start <= end, "range should ordered");
                    let len = end
                        .offset_from(start)
                        .expect("allocated range should be valid");
                    debug_assert_eq!(len, new_count, "allocation should be the requested size");
                }
                Value::View(View {
                    start,
                    count: new_count,
                })
            }

            Self::Del => {
                let [Value::View(View { start, count })] =
                    <[_; 1]>::try_from(args).expect("bad argcount")
                else {
                    unimplemented!("should be guaranteed by static analysis");
                };
                env.dealloc(Range {
                    end: start.checked_add(count).expect("malformed view"),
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

                    (Value::View(View { start, count }), Value::Uint(i)) => {
                        if i < count {
                            assert!(start.checked_add(count).is_some(), "malformed view");
                            Value::Var(start.checked_add(i).expect(
                                "`i < count` and `start + count` is valid, so `start + i` must be",
                            ))
                        } else {
                            return ControlFlow::Err(Failure::OutOfBounds { len: count, idx: i });
                        }
                    }

                    (Value::Var(_), _) => unimplemented!("should have been unraveled"),

                    (arr, idx) => unimplemented!(
                        "incompatible: {arr:?}[{idx:?}]{}",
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

            Self::__DbgEnv => {
                println!("{env:#?}");
                Value::None
            }
            Self::__DbgStack => {
                env.debug_stack();
                Value::None
            }
            Self::__DbgHeap => {
                env.debug_heap();
                Value::None
            }
            Self::__Time => {
                let now = std::time::UNIX_EPOCH
                    .elapsed()
                    .expect("are you a time traveller")
                    .as_millis();
                Value::Uint(now.try_into().map_err(|_| Failure::TryFromInt)?)
            }

            Self::Coalesce
            | Self::Szof
            | Self::Xor
            | Self::Xnor
            | Self::Not
            | Self::Exists
            | Self::Add
            | Self::Sub
            | Self::Neg
            | Self::Mul
            | Self::Pow
            | Self::Div
            | Self::Rem
            | Self::Shl
            | Self::Shr
            | Self::Rotl
            | Self::Rotr
            | Self::Eq
            | Self::Ne
            | Self::Lt
            | Self::Gt
            | Self::Le
            | Self::Ge => return self.eval_trivial(args),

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
            | Self::Nor
            | Self::Call
            | Self::Ref => {
                unreachable!()
            }
        })
    }

    fn eval_basic(
        self,
        funs: &FuncTable,
        env: &mut Environment,
        args: &[Expr],
    ) -> ControlFlow<Failure, Value> {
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
        self.eval_basic_inner(env, args)
    }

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
        match self {
            // TBD: is user-defined even necessary if this is an option?
            Self::Call => {
                let [fun, args @ ..] = args else {
                    panic!("bad argcount: expected >=1, found {}", args.len())
                };
                let fun = fun.eval(funs, env)?;
                let Value::Func(id) = env
                    .get_read(fun)
                    .unwrap_or_else(|id| invalid_id!(id, env, self))
                else {
                    panic!("tried to call un-callable; should be guaranteed by static analysis");
                };
                funs[id]
                    .eval(
                        #[cfg(feature = "stack_frame_track")]
                        id,
                        funs,
                        env,
                        args,
                    )
                    .into()
            }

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
            | Self::Decr
            | Self::Ref => self.eval_mutate(funs, env, args),

            // short circuiting
            Self::And | Self::Or | Self::Nand | Self::Nor => {
                self.eval_short_circuit(funs, env, args)
            }

            _ => self.eval_basic(funs, env, args),
        }
    }
}
