//! Serialization/Deserialization traits

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque},
    range::{Range, RangeInclusive},
};

pub trait Serialize {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()>;
}

pub trait Deserialize: Sized {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self>;
}

pub trait DeserializeExt {
    fn deserialize<T: Deserialize>(&mut self) -> std::io::Result<T>;
}

impl<R: std::io::Read> DeserializeExt for R {
    fn deserialize<T: Deserialize>(&mut self) -> std::io::Result<T> {
        T::deserialize(self)
    }
}

macro_rules! serde_int {
    ($Type:ty) => {
        impl Serialize for $Type {
            fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
                stream.write_all(&self.to_le_bytes())
            }
        }
        impl Deserialize for $Type {
            fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
                let mut bytes = [0; std::mem::size_of::<Self>()];
                stream.read_exact(&mut bytes)?;
                Ok(Self::from_le_bytes(bytes))
            }
        }
    };
}

serde_int!(u8);
serde_int!(u16);
serde_int!(u32);
serde_int!(u64);
serde_int!(u128);
serde_int!(i8);
serde_int!(i16);
serde_int!(i32);
serde_int!(i64);
serde_int!(i128);
// serde_int!(f16);
serde_int!(f32);
serde_int!(f64);
// serde_int!(f128);

impl Serialize for usize {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        u64::try_from(*self)
            .map_err(std::io::Error::other)?
            .serialize(stream)
    }
}

impl Deserialize for usize {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Self::try_from(u64::deserialize(stream)?).map_err(std::io::Error::other)
    }
}

impl Serialize for isize {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        i64::try_from(*self)
            .map_err(std::io::Error::other)?
            .serialize(stream)
    }
}

impl Deserialize for isize {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Self::try_from(i64::deserialize(stream)?).map_err(std::io::Error::other)
    }
}

impl Serialize for bool {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        u8::from(*self).serialize(stream)
    }
}

impl Deserialize for bool {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        match u8::deserialize(stream)? {
            0 => Ok(false),
            1 => Ok(true),
            x => Err(std::io::Error::other(format!("expected 0 | 1, got {x}"))),
        }
    }
}

impl Serialize for char {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        self.to_u32().serialize(stream)
    }
}

impl Deserialize for char {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Self::from_u32(u32::deserialize(stream)?)
            .ok_or_else(|| std::io::Error::other("invalid UTF8".to_owned()))
    }
}

impl<T: Serialize> Serialize for Range<T> {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        let Self { start, end } = self;
        start.serialize(stream)?;
        end.serialize(stream)
    }
}

impl<T: Deserialize> Deserialize for Range<T> {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(Self {
            start: stream.deserialize()?,
            end: stream.deserialize()?,
        })
    }
}

impl<T: Serialize> Serialize for RangeInclusive<T> {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        let Self { start, last } = self;
        start.serialize(stream)?;
        last.serialize(stream)
    }
}

impl<T: Deserialize> Deserialize for RangeInclusive<T> {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(Self {
            start: stream.deserialize()?,
            last: stream.deserialize()?,
        })
    }
}

impl<T: Serialize> Serialize for [T] {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        self.len().serialize(stream)?;
        self.iter().try_for_each(|item| item.serialize(stream))
    }
}

impl<T: Deserialize> Deserialize for Vec<T> {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        let len = usize::deserialize(stream)?;
        (0..len).map(|_| T::deserialize(stream)).collect()
    }
}

impl<T: Deserialize> Deserialize for Box<[T]> {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        let len = usize::deserialize(stream)?;
        (0..len).map(|_| T::deserialize(stream)).collect()
    }
}

impl<T: ?Sized + Serialize> Serialize for Box<T> {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        self.as_ref().serialize(stream)
    }
}

impl<T: Deserialize> Deserialize for Box<T>
where
    T: Into<Self>,
{
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        T::deserialize(stream).map(T::into)
    }
}

impl Serialize for String {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        self.len().serialize(stream)?;
        stream.write_all(self.as_bytes())
    }
}

impl Deserialize for String {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        let len = usize::deserialize(stream)?;
        let mut buf = vec![0u8; len];
        stream.read_exact(&mut buf)?;
        String::from_utf8(buf).map_err(std::io::Error::other)
    }
}

impl<T: Serialize> Serialize for VecDeque<T> {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        self.len().serialize(stream)?;
        self.iter().try_for_each(|item| item.serialize(stream))
    }
}

impl<T: Deserialize> Deserialize for VecDeque<T> {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        let len = usize::deserialize(stream)?;
        (0..len).map(|_| T::deserialize(stream)).collect()
    }
}

impl<K: Serialize, V: Serialize> Serialize for HashMap<K, V> {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        self.len().serialize(stream)?;
        for (key, val) in self {
            key.serialize(stream)?;
            val.serialize(stream)?;
        }
        Ok(())
    }
}

impl<K: Deserialize, V: Deserialize> Deserialize for HashMap<K, V>
where
    Self: FromIterator<(K, V)>,
{
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        let len = usize::deserialize(stream)?;
        (0..len)
            .map(|_| Ok((K::deserialize(stream)?, V::deserialize(stream)?)))
            .collect()
    }
}

impl<K: Serialize, V: Serialize> Serialize for BTreeMap<K, V> {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        self.len().serialize(stream)?;
        for (key, val) in self {
            key.serialize(stream)?;
            val.serialize(stream)?;
        }
        Ok(())
    }
}

impl<K: Deserialize, V: Deserialize> Deserialize for BTreeMap<K, V>
where
    Self: FromIterator<(K, V)>,
{
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        let len = usize::deserialize(stream)?;
        (0..len)
            .map(|_| Ok((K::deserialize(stream)?, V::deserialize(stream)?)))
            .collect()
    }
}

impl<T: Serialize> Serialize for HashSet<T> {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        self.len().serialize(stream)?;
        self.iter().try_for_each(|item| item.serialize(stream))
    }
}

impl<T: Deserialize> Deserialize for HashSet<T>
where
    Self: FromIterator<T>,
{
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        let len = usize::deserialize(stream)?;
        (0..len).map(|_| T::deserialize(stream)).collect()
    }
}

impl<T: Serialize> Serialize for BTreeSet<T> {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        self.len().serialize(stream)?;
        self.iter().try_for_each(|item| item.serialize(stream))
    }
}

impl<T: Deserialize> Deserialize for BTreeSet<T>
where
    Self: FromIterator<T>,
{
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        let len = usize::deserialize(stream)?;
        (0..len).map(|_| T::deserialize(stream)).collect()
    }
}

impl<T: Serialize> Serialize for Option<T> {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        self.is_some().serialize(stream)?;
        if let Some(x) = self {
            x.serialize(stream)?;
        }
        Ok(())
    }
}

impl<T: Deserialize> Deserialize for Option<T> {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        bool::deserialize(stream)?
            .then(|| T::deserialize(stream))
            .transpose()
    }
}
