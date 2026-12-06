use crate::{exec::EnvId, needs_review};
use std::num::NonZero;

/// Runtime error - essentially an exception
#[derive(Debug, Clone, PartialEq, PartialOrd, Hash)]
pub enum Failure {
    ParseBool,
    ParseInt,
    ParseFlt,
    ParseChar,
    TryFromInt,
    Utf8Error,
    OutOfBounds {
        len: usize,
        idx: usize,
    },
    InvalidPtr(EnvId),
    DivByZero,
    UnhandledOrNone,
    UnhandledOrNevr,
    FailedRead,
    FailedWrite,
    StackOverflow,
    OutOfMemory,

    #[deprecated = "should be guarded by static analysis"]
    Uninitialized,
    #[deprecated = "should be guarded by static analysis"]
    ImmutableAssignment,

    /// User-generated error
    Other(String),
}

impl From<std::str::ParseBoolError> for Failure {
    fn from(_: std::str::ParseBoolError) -> Self {
        Self::ParseBool
    }
}
impl From<std::num::ParseIntError> for Failure {
    fn from(_value: std::num::ParseIntError) -> Self {
        needs_review!(Self::ParseInt, "match against more specific errors")
    }
}
impl From<std::num::ParseFloatError> for Failure {
    fn from(_value: std::num::ParseFloatError) -> Self {
        needs_review!(Self::ParseFlt, "match against more specific errors")
    }
}
impl From<std::char::ParseCharError> for Failure {
    fn from(_value: std::char::ParseCharError) -> Self {
        needs_review!(Self::ParseChar, "match against more specific errors")
    }
}
impl From<std::num::TryFromIntError> for Failure {
    fn from(_value: std::num::TryFromIntError) -> Self {
        needs_review!(Self::TryFromInt, "match against more specific errors")
    }
}
impl From<std::str::Utf8Error> for Failure {
    fn from(_value: std::str::Utf8Error) -> Self {
        needs_review!(Self::Utf8Error, "match against more specific errors")
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ParseBool => write!(f, "could not parse boolean"),
            Self::ParseInt => write!(f, "could not parse integer"),
            Self::ParseFlt => write!(f, "could not parse float"),
            Self::ParseChar => write!(f, "could not parse chararcter"),
            Self::TryFromInt => write!(f, "could not convert integer"),
            Self::Utf8Error => write!(f, "string contains invalid UTF-8"),
            Self::OutOfBounds { len, idx } => {
                write!(
                    f,
                    "attempted to access a location outside the bounds of an array\
                    \n length: {len}\
                    \n  index: {idx}",
                )?;
                if len == idx {
                    write!(f, "\n   note: if an array has a length of {len}, ")?;
                    if let Some(len) = NonZero::new(*len) {
                        write!(f, "the maximum valid index is {}", len.get() - 1)
                    } else {
                        write!(f, "it is empty and cannot be indexed")
                    }
                } else {
                    Ok(())
                }
            }
            Self::InvalidPtr(id) => write!(
                f,
                "attempted to access a location outside the bounds of available memory\
                \n pointer: {id:?}"
            ),
            Self::DivByZero => write!(f, "tried to divide by zero"),
            Self::UnhandledOrNone => write!(f, "tried to perform an operation with none"),
            Self::UnhandledOrNevr => write!(f, "tried to perform an operation with nevr"),
            Self::FailedRead => write!(f, "failed to read input"),
            Self::FailedWrite => write!(f, "failed to write output"),
            Self::StackOverflow => write!(f, "stack overflow"),
            Self::OutOfMemory => write!(f, "heap out of memory"),

            Self::Uninitialized => write!(f, "attempted to read uninitialized memory"),
            Self::ImmutableAssignment => write!(f, "cannot assign to immutable"),

            Self::Other(e) => {
                if cfg!(debug_assertions) {
                    // one time, I was searching all over for where the an error was coming from in Batscript language.
                    // turns out it was coming from a `fail` statement in the Batscript program that I had forgotten about.
                    write!(f, "user-defined: {e}")
                } else {
                    e.fmt(f)
                }
            }
        }
    }
}

impl std::error::Error for Failure {}
