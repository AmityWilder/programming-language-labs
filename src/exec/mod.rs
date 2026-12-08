use crate::{
    exec::serde::{Deserialize, DeserializeExt as _, Serialize},
    lex::token::keyword::Keyword,
    types::{byte, fail, flpt, none, sint, text, uint},
};

pub mod builtin_op;
pub mod env;
pub mod fmt;
pub mod funcs;
pub mod mir;
pub mod serde;
// pub mod trace;

macro_rules! invalid_id {
    ($id:expr, $env:expr, $self:expr) => {
        panic!(
            "reference should be valid\
            \n   reference: {:?}\
            \n environment: {:#?}\
            \n   operation: {:?}",
            $id, $env, $self,
        )
    };
}
use invalid_id;

mod env_id {
    use crate::exec::{
        env::{DATA_MASK, HEAP_FLAG},
        serde::{Deserialize, Serialize},
    };

    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub struct EnvId(usize);

    impl Serialize for EnvId {
        fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
            self.0.serialize(stream)
        }
    }

    impl Deserialize for EnvId {
        fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
            usize::deserialize(stream).map(Self)
        }
    }

    impl EnvId {
        pub const fn new(id: usize, is_heap: bool) -> Option<Self> {
            if (id & HEAP_FLAG) == 0 {
                Some(Self::new_unchecked(id, is_heap))
            } else {
                None
            }
        }

        pub const fn new_unchecked(mut id: usize, is_heap: bool) -> Self {
            debug_assert!((id & HEAP_FLAG) == 0, "invalid base ID");
            if is_heap {
                id |= HEAP_FLAG;
            }
            Self(id)
        }

        pub const fn is_stack(self) -> bool {
            (self.0 & HEAP_FLAG) == 0
        }

        pub const fn is_heap(self) -> bool {
            !self.is_stack()
        }

        pub const fn data(self) -> usize {
            self.0 & DATA_MASK
        }

        pub const fn split(self) -> (usize, bool) {
            (self.data(), self.is_heap())
        }

        pub const fn checked_add(self, n: usize) -> Option<Self> {
            // TODO: optimize
            let was_heap = self.is_heap();
            if let Some(id) = self.0.checked_add(n)
                && let res = Self(id)
                && res.is_heap() == was_heap
            {
                Some(res)
            } else {
                None
            }
        }

        pub const fn checked_sub(self, n: usize) -> Option<Self> {
            // TODO: optimize
            let was_heap = self.is_heap();
            if let Some(id) = self.0.checked_sub(n)
                && let res = Self(id)
                && res.is_heap() == was_heap
            {
                Some(res)
            } else {
                None
            }
        }

        pub const fn offset_from(self, origin: Self) -> Option<usize> {
            let (Self(dest), Self(origin)) = (self, origin);
            if ((dest ^ origin) & HEAP_FLAG) == 0 {
                dest.checked_sub(origin)
            } else {
                None
            }
        }
    }

    impl std::iter::Step for EnvId {
        fn steps_between(start: &Self, end: &Self) -> (usize, Option<usize>) {
            end.offset_from(*start)
                .map_or((usize::MAX, None), |len| (len, Some(len)))
        }

        /// # Safety
        /// `start + count` must not overflow [`DATA_MASK`]
        unsafe fn forward_unchecked(start: Self, count: usize) -> Self {
            debug_assert!(
                start.checked_add(count).is_some(),
                "safety contract broken\
                \n start: {start:?}\
                \n count: {count}"
            );
            // SAFETY: caller must uphold safety contract
            Self(unsafe { start.0.unchecked_add(count) })
        }

        fn forward_checked(start: Self, count: usize) -> Option<Self> {
            start.checked_add(count)
        }

        fn forward_overflowing(start: Self, count: usize) -> (Self, bool) {
            if let Some(x) = start.checked_add(count) {
                (x, false)
            } else {
                (start, true)
            }
        }

        /// # Safety
        /// `start` must be at least `count`
        unsafe fn backward_unchecked(start: Self, count: usize) -> Self {
            debug_assert!(
                start.checked_sub(count).is_some(),
                "safety contract broken\
                \n start: {start:?}\
                \n count: {count}"
            );
            // SAFETY: caller must uphold safety contract
            Self(unsafe { start.0.unchecked_sub(count) })
        }

        fn backward_checked(start: Self, count: usize) -> Option<Self> {
            start.checked_sub(count)
        }

        fn backward_overflowing(start: Self, count: usize) -> (Self, bool) {
            if let Some(x) = start.checked_add(count) {
                (x, false)
            } else {
                (start, true)
            }
        }
    }

    impl std::fmt::Debug for EnvId {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            let (data, is_heap) = self.split();
            write!(
                f,
                "var[{}:{data:#X}]",
                if is_heap { "heap" } else { "stack" }
            )
        }
    }

    /// Should NEVER point to the heap!
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub struct EnvOffset(usize);

    impl Serialize for EnvOffset {
        fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
            self.0.serialize(stream)
        }
    }

    impl Deserialize for EnvOffset {
        fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
            usize::deserialize(stream).map(Self)
        }
    }

    impl EnvOffset {
        pub const fn new(id: usize) -> Option<Self> {
            if (id & HEAP_FLAG) == 0 {
                Some(Self(id))
            } else {
                None
            }
        }

        pub const fn new_unchecked(id: usize) -> Self {
            debug_assert!(
                (id & HEAP_FLAG) == 0,
                "EnvOffset should should not cross stack/heap boundary"
            );
            Self(id)
        }

        pub const fn into_id(self, origin: EnvId) -> Option<EnvId> {
            origin.checked_add(self.0)
        }
    }

    impl std::fmt::Debug for EnvOffset {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "var[sp+{:#X}]", self.0)
        }
    }
}
pub use env_id::{EnvId, EnvOffset};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct FunId(pub usize);

impl std::fmt::Debug for FunId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "func[{:#X}]", self.0)
    }
}

impl Serialize for FunId {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        self.0.serialize(stream)
    }
}

impl Deserialize for FunId {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        usize::deserialize(stream).map(Self)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct LblId(pub usize);

impl std::fmt::Debug for LblId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "lbl[{:#X}]", self.0)
    }
}

impl Serialize for LblId {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        self.0.serialize(stream)
    }
}

impl Deserialize for LblId {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        usize::deserialize(stream).map(Self)
    }
}

/// `U` is distinguished from `T` since `Ok` having its value converted
/// should not require the same from operations routing their output elsewhere.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ControlFlow<E, T, U = T> {
    /// Operation completed successfully, proceed.
    Ok(T),

    /// Operation failed, unwind to program exit or error handler.
    Err(E),

    /// End the current iteration of the loop described by `label` (or the current loop if `label` is [`None`]).
    Skip { label: Option<LblId> },

    /// Exit the loop described by `label` (or the current loop if `label` is [`None`]) and yeild `value` as the loop's output.
    Break { label: Option<LblId>, value: U },

    /// Exit the current function and yeild the inner value as the function's output.
    Return(U),
}

impl<E, T> ControlFlow<E, T> {
    /// Converts `self` into a result that can act as the return of a function.
    ///
    /// Asserts that [`Self::Skip`] and [`Self::Break`] are invalid and merges [`Self::Return`] into [`Ok`]
    #[inline]
    pub fn into_fun_result(self) -> Result<T, E> {
        match self {
            Self::Return(x) | Self::Ok(x) => Ok(x),
            Self::Err(e) => Err(e),

            Self::Skip { .. } | Self::Break { .. } => {
                unimplemented!(
                    "cannot `{}` outside a loop; should be guaranteed by static analysis",
                    match self {
                        Self::Skip { .. } => Keyword::Skip,
                        Self::Break { .. } => Keyword::Done,
                        _ => unreachable!(),
                    }
                )
            }
        }
    }
}

impl<E, T, U> ControlFlow<E, T, U> {
    /// Converts `self` into a result that can act as the output of a top-level statement.
    ///
    /// Asserts that [`Self::Skip`], [`Self::Break`] and [`Self::Return`] are invalid
    #[inline]
    pub fn into_result(self) -> Result<T, E> {
        match self {
            Self::Ok(x) => Ok(x),
            Self::Err(e) => Err(e),

            Self::Skip { .. } | Self::Break { .. } | Self::Return(_) => {
                unimplemented!(
                    "{}cannot `{}` outside a {}; should be guaranteed by static analysis",
                    match &self {
                        Self::Skip { label } | Self::Break { label, .. }
                            if let Some(label) = label =>
                            format!("while jumping to {label:?}: "),
                        Self::Return(_) => String::new(),
                        _ => unreachable!(),
                    },
                    match self {
                        Self::Skip { .. } => Keyword::Skip,
                        Self::Break { .. } => Keyword::Done,
                        Self::Return(_) => Keyword::Give,
                        _ => unreachable!(),
                    },
                    match self {
                        Self::Skip { .. } | Self::Break { .. } => "loop",
                        Self::Return(_) => "function",
                        _ => unreachable!(),
                    },
                )
            }
        }
    }

    /// Convert [`Self::Ok`] into [`Ok`] and anything else into [`Err`]
    #[inline]
    pub fn ok(self) -> Result<T, ControlFlow<E, !, U>> {
        match self {
            Self::Ok(x) => Ok(x),
            Self::Err(e) => Err(ControlFlow::Err(e)),
            Self::Skip { label } => Err(ControlFlow::Skip { label }),
            Self::Break { label, value } => Err(ControlFlow::Break { label, value }),
            Self::Return(x) => Err(ControlFlow::Return(x)),
        }
    }

    /// Convert the value of [`Self::Ok`].
    #[inline]
    pub fn map<F, O>(self, f: F) -> ControlFlow<E, O, U>
    where
        F: FnOnce(T) -> O,
    {
        match self {
            Self::Ok(x) => ControlFlow::Ok(f(x)),
            Self::Err(e) => ControlFlow::Err(e),
            Self::Skip { label } => ControlFlow::Skip { label },
            Self::Break { label, value } => ControlFlow::Break { label, value },
            Self::Return(x) => ControlFlow::Return(x),
        }
    }
}

impl<E, T, U> std::ops::Residual<T> for ControlFlow<E, !, U> {
    type TryType = ControlFlow<E, T, U>;
}

impl<E, T, U> From<Result<T, E>> for ControlFlow<E, T, U> {
    fn from(res: Result<T, E>) -> Self {
        match res {
            Ok(x) => Self::Ok(x),
            Err(e) => Self::Err(e),
        }
    }
}

impl<E, T, U> std::ops::FromResidual<ControlFlow<E, !, U>> for ControlFlow<E, T, U> {
    #[inline]
    fn from_residual(residual: ControlFlow<E, !, U>) -> Self {
        match residual {
            ControlFlow::Ok(_) => unreachable!(),
            ControlFlow::Err(e) => Self::Err(e),
            ControlFlow::Skip { label } => Self::Skip { label },
            ControlFlow::Break { label, value } => Self::Break { label, value },
            ControlFlow::Return(x) => Self::Return(x),
        }
    }
}

impl<E, T, U> std::ops::FromResidual<Result<!, E>> for ControlFlow<E, T, U> {
    #[inline]
    fn from_residual(residual: Result<!, E>) -> Self {
        Self::Err(residual.into_err())
    }
}

impl<E, T, U> std::ops::Try for ControlFlow<E, T, U> {
    type Output = T;
    type Residual = ControlFlow<E, !, U>;

    #[inline]
    fn from_output(output: Self::Output) -> Self {
        Self::Ok(output)
    }

    #[inline]
    fn branch(self) -> std::ops::ControlFlow<Self::Residual, Self::Output> {
        use std::ops::ControlFlow::{Break, Continue};
        match self {
            Self::Ok(x) => Continue(x),
            Self::Err(e) => Break(ControlFlow::Err(e)),
            Self::Skip { label } => Break(ControlFlow::Skip { label }),
            Self::Break { label, value } => Break(ControlFlow::Break { label, value }),
            Self::Return(x) => Break(ControlFlow::Return(x)),
        }
    }
}

impl<T: Default, U, E> Default for ControlFlow<E, T, U> {
    fn default() -> Self {
        Self::Ok(T::default())
    }
}

// TODO: make distinct types for literal vs runtime values

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct View {
    start: EnvId,
    count: usize,
}

impl Serialize for View {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        let Self { start, count } = self;
        start.serialize(stream)?;
        count.serialize(stream)
    }
}

impl Deserialize for View {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(Self {
            start: stream.deserialize()?,
            count: stream.deserialize()?,
        })
    }
}

impl std::fmt::Debug for View {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        const OVERFLOW_ELIPSIS: usize = 4;
        let &Self { start, count } = self;
        f.write_str("view")?;
        let mut f = f.debug_list();
        if count <= OVERFLOW_ELIPSIS {
            f.entries((0..count).map(|i| start.checked_add(i).expect("invalid view length")));
        } else {
            f.entry(&start);
            f.entry(&start.checked_add(1).expect("invalid view length"));
            f.entry(&std::range::RangeFull);
            f.entry(&start.checked_add(count).expect("invalid view length"));
        }
        f.finish()
    }
}

#[derive(Clone, PartialEq, PartialOrd, Default)]
pub enum Value {
    #[default]
    None,
    Fail(fail),
    Bool(bool),
    Byte(byte),
    Uint(uint),
    Sint(sint),
    Flpt(flpt),
    Char(char),
    Text(text),
    Var(EnvId),
    Func(FunId),
    View(View),
}

impl Serialize for Value {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        (match self {
            Self::None => 0u8,
            Self::Fail(_) => 1u8,
            Self::Bool(_) => 2u8,
            Self::Byte(_) => 3u8,
            Self::Uint(_) => 4u8,
            Self::Sint(_) => 5u8,
            Self::Flpt(_) => 6u8,
            Self::Char(_) => 7u8,
            Self::Text(_) => 8u8,
            Self::Var(_) => 9u8,
            Self::Func(_) => 10u8,
            Self::View(_) => 11u8,
        })
        .serialize(stream)?;
        match self {
            Self::None => Ok(()),
            Self::Fail(_) => unimplemented!("cannot store a `fail` literal"),
            Self::Bool(x) => x.serialize(stream),
            Self::Byte(x) => x.serialize(stream),
            Self::Uint(x) => x.serialize(stream),
            Self::Sint(x) => x.serialize(stream),
            Self::Flpt(x) => x.serialize(stream),
            Self::Char(x) => x.serialize(stream),
            Self::Text(x) => x.serialize(stream),
            Self::Var(x) => x.serialize(stream),
            Self::Func(x) => x.serialize(stream),
            Self::View(x) => x.serialize(stream),
        }
    }
}

impl Deserialize for Value {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        let x = u8::deserialize(stream)?;
        match x {
            0u8 => Ok(Self::None),
            1u8 => unimplemented!("cannot load a `fail` literal"),
            2u8 => stream.deserialize().map(Self::Bool),
            3u8 => stream.deserialize().map(Self::Byte),
            4u8 => stream.deserialize().map(Self::Uint),
            5u8 => stream.deserialize().map(Self::Sint),
            6u8 => stream.deserialize().map(Self::Flpt),
            7u8 => stream.deserialize().map(Self::Char),
            8u8 => stream.deserialize().map(Self::Text),
            9u8 => stream.deserialize().map(Self::Var),
            10u8 => stream.deserialize().map(Self::Func),
            11u8 => stream.deserialize().map(Self::View),
            _ => Err(std::io::Error::other(format!(
                "unknown variant for Value: {x}"
            ))),
        }
    }
}

impl std::fmt::Debug for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::None => write!(f, "none"),
            Self::Fail(x) => write!(f, "fail({x:?})"),
            Self::Bool(x) => write!(f, "bool({x:?})"),
            Self::Byte(x) => write!(f, "byte({x:?})"),
            Self::Uint(x) => write!(f, "uint({x:?})"),
            Self::Sint(x) => write!(f, "sint({x:?})"),
            Self::Flpt(x) => write!(f, "flpt({x:?})"),
            Self::Char(x) => write!(f, "char({x:?})"),
            Self::Text(x) => write!(f, "text({x:?})"),
            Self::Var(id) => write!(f, "ref@({id:?})"),
            Self::Func(id) => write!(f, "fun@({id:?})"),
            Self::View(x) => x.fmt(f),
        }
    }
}

impl From<none> for Value {
    fn from((): none) -> Self {
        Self::None
    }
}
impl From<fail> for Value {
    fn from(value: fail) -> Self {
        Self::Fail(value)
    }
}
impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}
impl From<byte> for Value {
    fn from(value: byte) -> Self {
        Self::Byte(value)
    }
}
impl From<uint> for Value {
    fn from(value: uint) -> Self {
        Self::Uint(value)
    }
}
impl From<sint> for Value {
    fn from(value: sint) -> Self {
        Self::Sint(value)
    }
}
impl From<flpt> for Value {
    fn from(value: flpt) -> Self {
        Self::Flpt(value)
    }
}
impl From<char> for Value {
    fn from(value: char) -> Self {
        Self::Char(value)
    }
}
impl From<text> for Value {
    fn from(value: text) -> Self {
        Self::Text(value)
    }
}
impl From<FunId> for Value {
    fn from(value: FunId) -> Self {
        Self::Func(value)
    }
}
impl From<EnvId> for Value {
    fn from(value: EnvId) -> Self {
        Self::Var(value)
    }
}
impl From<View> for Value {
    fn from(value: View) -> Self {
        Self::View(value)
    }
}

#[derive(Debug)]
pub struct TypeMismatchError;

impl std::fmt::Display for TypeMismatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "type mismatch")
    }
}

impl std::error::Error for TypeMismatchError {}

impl TryFrom<Value> for none {
    type Error = TypeMismatchError;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        value.none().ok_or(TypeMismatchError)
    }
}
impl TryFrom<Value> for fail {
    type Error = TypeMismatchError;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        value.fail().ok_or(TypeMismatchError)
    }
}
impl TryFrom<Value> for bool {
    type Error = TypeMismatchError;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        value.bool().ok_or(TypeMismatchError)
    }
}
impl TryFrom<Value> for byte {
    type Error = TypeMismatchError;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        value.byte().ok_or(TypeMismatchError)
    }
}
impl TryFrom<Value> for uint {
    type Error = TypeMismatchError;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        value.uint().ok_or(TypeMismatchError)
    }
}
impl TryFrom<Value> for sint {
    type Error = TypeMismatchError;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        value.sint().ok_or(TypeMismatchError)
    }
}
impl TryFrom<Value> for flpt {
    type Error = TypeMismatchError;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        value.flpt().ok_or(TypeMismatchError)
    }
}
impl TryFrom<Value> for char {
    type Error = TypeMismatchError;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        value.char().ok_or(TypeMismatchError)
    }
}
impl TryFrom<Value> for text {
    type Error = TypeMismatchError;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        value.text().ok_or(TypeMismatchError)
    }
}
impl TryFrom<Value> for FunId {
    type Error = TypeMismatchError;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        value.func().ok_or(TypeMismatchError)
    }
}
impl TryFrom<Value> for EnvId {
    type Error = TypeMismatchError;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        value.var().ok_or(TypeMismatchError)
    }
}
impl TryFrom<Value> for View {
    type Error = TypeMismatchError;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        value.view().ok_or(TypeMismatchError)
    }
}

impl Value {
    pub fn none(self) -> Option<none> {
        if let Value::None = self {
            Some(())
        } else {
            None
        }
    }

    pub fn fail(self) -> Option<fail> {
        if let Self::Fail(x) = self {
            Some(x)
        } else {
            None
        }
    }

    pub fn bool(self) -> Option<bool> {
        if let Self::Bool(x) = self {
            Some(x)
        } else {
            None
        }
    }

    pub fn byte(self) -> Option<byte> {
        if let Self::Byte(x) = self {
            Some(x)
        } else {
            None
        }
    }

    pub fn uint(self) -> Option<uint> {
        if let Self::Uint(x) = self {
            Some(x)
        } else {
            None
        }
    }

    pub fn sint(self) -> Option<sint> {
        if let Self::Sint(x) = self {
            Some(x)
        } else {
            None
        }
    }

    pub fn flpt(self) -> Option<flpt> {
        if let Self::Flpt(x) = self {
            Some(x)
        } else {
            None
        }
    }

    pub fn char(self) -> Option<char> {
        if let Self::Char(x) = self {
            Some(x)
        } else {
            None
        }
    }

    pub fn text(self) -> Option<text> {
        if let Self::Text(x) = self {
            Some(x)
        } else {
            None
        }
    }

    pub fn var(self) -> Option<EnvId> {
        if let Self::Var(x) = self {
            Some(x)
        } else {
            None
        }
    }

    pub fn func(self) -> Option<FunId> {
        if let Self::Func(x) = self {
            Some(x)
        } else {
            None
        }
    }

    pub fn view(self) -> Option<View> {
        if let Self::View(x) = self {
            Some(x)
        } else {
            None
        }
    }
}
