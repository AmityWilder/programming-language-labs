use crate::exec::{
    FunId,
    mir::Func,
    serde::{Deserialize, DeserializeExt as _, Serialize},
};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct FuncTable {
    // TODO: compress IDs and make this a `Box<[Func]>`
    fns: HashMap<FunId, Func>,
}

impl Serialize for FuncTable {
    fn serialize<W: std::io::Write>(&self, stream: &mut W) -> std::io::Result<()> {
        let Self { fns } = self;
        fns.serialize(stream)
    }
}

impl Deserialize for FuncTable {
    fn deserialize<R: std::io::Read>(stream: &mut R) -> std::io::Result<Self> {
        Ok(Self {
            fns: stream.deserialize()?,
        })
    }
}

impl std::ops::Index<FunId> for FuncTable {
    type Output = Func;

    #[track_caller]
    fn index(&self, index: FunId) -> &Self::Output {
        #[expect(clippy::indexing_slicing, reason = "caller responsibility")]
        &self.fns[&index]
    }
}

impl FromIterator<(FunId, Func)> for FuncTable {
    fn from_iter<I: IntoIterator<Item = (FunId, Func)>>(iter: I) -> Self {
        Self {
            fns: FromIterator::from_iter(iter),
        }
    }
}

impl<'a> IntoIterator for &'a FuncTable {
    type Item = (&'a FunId, &'a Func);
    type IntoIter = std::collections::hash_map::Iter<'a, FunId, Func>;

    fn into_iter(self) -> Self::IntoIter {
        self.fns.iter()
    }
}
