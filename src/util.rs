type ResErr<I, E> = fn(<I as Iterator>::Item) -> Option<E>;

pub type ErrorIter<I, E> =
    std::iter::Chain<std::iter::Once<E>, std::iter::FilterMap<I, ResErr<I, E>>>;

#[inline]
pub fn drop_all(iter: impl IntoIterator) {
    iter.into_iter().for_each(drop);
}

#[derive(Default)]
pub struct DropAll;

impl<E> FromIterator<E> for DropAll {
    #[inline]
    fn from_iter<I: IntoIterator<Item = E>>(iter: I) -> Self {
        drop_all(iter);
        Self
    }
}

impl Extend<Self> for DropAll {
    fn extend<I: IntoIterator<Item = Self>>(&mut self, iter: I) {
        drop_all(iter);
    }
}

pub trait OrAllErrsExt<T, E>: Sized + IntoIterator<Item = Result<T, E>> {
    #[inline]
    fn ok_or_all_errs<F>(self, mut visit_ok: F) -> Result<(), ErrorIter<Self::IntoIter, E>>
    where
        F: FnMut(T),
    {
        let mut iter = self.into_iter();
        while let Some(res) = iter.next() {
            match res {
                Ok(x) => visit_ok(x),
                Err(e) => {
                    let f: ResErr<Self::IntoIter, E> = Result::err;
                    return Err(std::iter::once(e).chain(iter.filter_map(f)));
                }
            }
        }
        Ok(())
    }

    #[inline]
    fn ok_or_acc_errs<F, B>(self, visit_ok: F) -> Result<(), B>
    where
        F: FnMut(T),
        B: FromIterator<E>,
    {
        self.ok_or_all_errs(visit_ok).map_err(B::from_iter)
    }

    #[inline]
    fn collect_or_all_errs<A>(self) -> Result<A, ErrorIter<Self::IntoIter, E>>
    where
        A: Default + Extend<T>,
    {
        let iter = self.into_iter();
        let mut buf = A::default();
        let (lo, hi) = iter.size_hint();
        buf.extend_reserve(hi.unwrap_or(lo));
        iter.ok_or_all_errs(|x| buf.extend_one(x)).map(|()| buf)
    }

    #[inline]
    fn collect_or_acc_errs<A, B>(self) -> Result<A, B>
    where
        A: Default + Extend<T>,
        B: FromIterator<E>,
    {
        self.collect_or_all_errs().map_err(B::from_iter)
    }
}

impl<T, E, I: IntoIterator<Item = Result<T, E>>> OrAllErrsExt<T, E> for I {}

/// The `err_or_*` counterparts to the standard library's `ok_or_*` methods on [`Option`].
pub trait ErrOrExt<E> {
    fn err_or<T>(self, v: T) -> Result<T, E>;

    fn err_or_else<T, F>(self, v: F) -> Result<T, E>
    where
        F: FnOnce() -> T;
}

impl<E> ErrOrExt<E> for Option<E> {
    #[inline]
    fn err_or<T>(self, v: T) -> Result<T, E> {
        match self {
            Some(err) => Err(err),
            None => Ok(v),
        }
    }

    #[inline]
    fn err_or_else<T, F>(self, v: F) -> Result<T, E>
    where
        F: FnOnce() -> T,
    {
        match self {
            Some(err) => Err(err),
            None => Ok(v()),
        }
    }
}

pub trait TransposeErrExt<T, E> {
    fn transpose_err(self) -> Result<T, Option<E>>;
}

impl<T, E> TransposeErrExt<T, E> for Option<Result<T, E>> {
    #[inline]
    fn transpose_err(self) -> Result<T, Option<E>> {
        match self {
            Some(Ok(x)) => Ok(x),
            Some(Err(e)) => Err(Some(e)),
            None => Err(None),
        }
    }
}

pub trait InspectNone {
    fn inspect_none<F>(self, f: F) -> Self
    where
        F: FnOnce();
}

impl<T> InspectNone for Option<T> {
    fn inspect_none<F>(self, f: F) -> Self
    where
        F: FnOnce(),
    {
        if self.is_none() {
            f();
        }
        self
    }
}

pub trait InspectAlways: Sized {
    fn inspect_always(self, f: impl FnOnce(&Self)) -> Self {
        f(&self);
        self
    }
}

impl<T> InspectAlways for Option<T> {}
impl<T, E> InspectAlways for Result<T, E> {}

#[derive(Debug, Clone)]
pub struct Utf8Iter<'a> {
    bytes: &'a [u8],
}

impl<'a> Utf8Iter<'a> {
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }
}

impl<'a> Iterator for Utf8Iter<'a> {
    type Item = (&'a str, Result<(), &'a [u8]>);

    fn next(&mut self) -> Option<Self::Item> {
        (!self.bytes.is_empty()).then(|| {
            match std::str::from_utf8(self.bytes) {
                Ok(s) => {
                    self.bytes = self
                        .bytes
                        .split_off(0..)
                        .expect("0.. is always a valid range");
                    (s, Ok(()))
                }
                Err(e) => {
                    let valid = self
                        .bytes
                        .split_off(..e.valid_up_to())
                        .expect("valid_up_to should return a valid length");
                    // SAFETY: from_utf8 promises this length is valid
                    let valid = unsafe { std::str::from_utf8_unchecked(valid) };
                    let err = self
                        .bytes
                        .split_off(..e.error_len().unwrap_or(self.bytes.len()))
                        .expect("error_len should return a valid length (and len() certainly is)");
                    (valid, Err(err))
                }
            }
        })
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        // min: the entire remaining slice is entirely valid UTF-8;
        //      if the slice is empty, none at all
        // max: every byte is a one-byte-long error with no valid part
        let len = self.bytes.len();
        (len.min(1), Some(len))
    }
}

impl std::iter::FusedIterator for Utf8Iter<'_> {}
