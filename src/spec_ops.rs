//! Special operations

#![expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "truncation is desired"
)]

/// If `bits` exceeds the size that fits in a [`u32`], it DEFINITELY exceeds the bounds of self
/// (we don't have a `u4294967295` type)
pub trait BitShift<By> {
    fn bshl(self, bits: By) -> Self;
    fn bshr(self, bits: By) -> Self;
}

macro_rules! define_shift_as {
    ($($Type:ty: $By:ty => $As:ty),* $(,)?) => {$(
        impl BitShift<$By> for $Type {
            #[inline]
            fn bshl(self, bits: $By) -> Self {
                self.bshl(bits as $As)
            }

            #[inline]
            fn bshr(self, bits: $By) -> Self {
                self.bshr(bits as $As)
            }
        }
    )*};
}

impl<T: BitShift<u32>> BitShift<i32> for T {
    #[inline]
    fn bshl(self, bits: i32) -> Self {
        if let Ok(bits) = u32::try_from(bits) {
            self.bshl(bits)
        } else {
            self.bshr(bits.unsigned_abs())
        }
    }

    #[inline]
    fn bshr(self, bits: i32) -> Self {
        if let Ok(bits) = u32::try_from(bits) {
            self.bshr(bits)
        } else {
            self.bshl(bits.unsigned_abs())
        }
    }
}

impl BitShift<u32> for u8 {
    #[inline]
    fn bshl(self, bits: u32) -> Self {
        self.unbounded_shl(bits)
    }

    #[inline]
    fn bshr(self, bits: u32) -> Self {
        self.unbounded_shr(bits)
    }
}

impl BitShift<u32> for usize {
    #[inline]
    fn bshl(self, bits: u32) -> Self {
        self.unbounded_shl(bits)
    }

    #[inline]
    fn bshr(self, bits: u32) -> Self {
        self.unbounded_shr(bits)
    }
}

impl BitShift<u32> for isize {
    #[inline]
    fn bshl(self, bits: u32) -> Self {
        self.unbounded_shl(bits)
    }

    #[inline]
    fn bshr(self, bits: u32) -> Self {
        self.unbounded_shr(bits)
    }
}

define_shift_as! {
    u8: u8    => u32,
    u8: u16   => u32,
    u8: u64   => u32,
    u8: u128  => u32,
    u8: usize => u32,

    u8: i8    => i32,
    u8: i16   => i32,
    u8: i64   => i32,
    u8: i128  => i32,
    u8: isize => i32,

    usize: u8    => u32,
    usize: u16   => u32,
    usize: u64   => u32,
    usize: u128  => u32,
    usize: usize => u32,

    usize: i8    => i32,
    usize: i16   => i32,
    usize: i64   => i32,
    usize: i128  => i32,
    usize: isize => i32,

    isize: u8    => u32,
    isize: u16   => u32,
    isize: u64   => u32,
    isize: u128  => u32,
    isize: usize => u32,

    isize: i8    => i32,
    isize: i16   => i32,
    isize: i64   => i32,
    isize: i128  => i32,
    isize: isize => i32,
}

/// Lemma 1: `2^n` is a multiple of `2^h` for every integer `h` where `0<=h<=n`
///
/// Proof of Lemma 1:
/// Let `P(n)` be the statement "`2^n` is a multiple of `2^h` for every integer `h` where `0<=h<=n`".
/// Base case: `P(0)`: `2^0 = 1`. 1 is a multiple of 1.
/// Induction step: Assume `P(0), ..., P(k)` are all true for some integer `k` such that `k>=0`.
/// We will prove that `P(k+1)` is true.
/// Observe: `2^(k+1) = 2 * 2^k`.
///
/// Theorem 1: Let `n` and `k` be non-negative integers. If `k<=n`, then any bit rotation of `n` bits
/// on a bitstring with `k` bits can be performed with `k` bits.
///
/// Proof:
///
pub trait BitRotate<By> {
    fn rotl(self, bits: By) -> Self;
    fn rotr(self, bits: By) -> Self;
}

macro_rules! define_rotate_as {
    ($($Type:ty: $By:ty => $As:ty),* $(,)?) => {$(
        impl BitRotate<$By> for $Type {
            #[inline]
            fn rotl(self, bits: $By) -> Self {
                self.rotl(bits as $As)
            }

            #[inline]
            fn rotr(self, bits: $By) -> Self {
                self.rotr(bits as $As)
            }
        }
    )*};
}

impl<T: BitRotate<u32>> BitRotate<i32> for T {
    #[inline]
    fn rotl(self, bits: i32) -> Self {
        if let Ok(bits) = u32::try_from(bits) {
            self.rotl(bits)
        } else {
            self.rotr(bits.unsigned_abs())
        }
    }

    #[inline]
    fn rotr(self, bits: i32) -> Self {
        if let Ok(bits) = u32::try_from(bits) {
            self.rotr(bits)
        } else {
            self.rotl(bits.unsigned_abs())
        }
    }
}

impl BitRotate<u32> for u8 {
    #[inline]
    fn rotl(self, bits: u32) -> Self {
        self.rotate_left(bits)
    }

    #[inline]
    fn rotr(self, bits: u32) -> Self {
        self.rotate_right(bits)
    }
}

impl BitRotate<u32> for usize {
    #[inline]
    fn rotl(self, bits: u32) -> Self {
        self.rotate_left(bits)
    }

    #[inline]
    fn rotr(self, bits: u32) -> Self {
        self.rotate_right(bits)
    }
}

impl BitRotate<u32> for isize {
    #[inline]
    fn rotl(self, bits: u32) -> Self {
        self.rotate_left(bits)
    }

    #[inline]
    fn rotr(self, bits: u32) -> Self {
        self.rotate_right(bits)
    }
}

define_rotate_as! {
    u8: u8    => u32,
    u8: u16   => u32,
    u8: u64   => u32,
    u8: u128  => u32,
    u8: usize => u32,

    u8: i8    => i32,
    u8: i16   => i32,
    u8: i64   => i32,
    u8: i128  => i32,
    u8: isize => i32,

    usize: u8    => u32,
    usize: u16   => u32,
    usize: u64   => u32,
    usize: u128  => u32,
    usize: usize => u32,

    usize: i8    => i32,
    usize: i16   => i32,
    usize: i64   => i32,
    usize: i128  => i32,
    usize: isize => i32,

    isize: u8    => u32,
    isize: u16   => u32,
    isize: u64   => u32,
    isize: u128  => u32,
    isize: usize => u32,

    isize: i8    => i32,
    isize: i16   => i32,
    isize: i64   => i32,
    isize: i128  => i32,
    isize: isize => i32,
}
