use crate::{error::CheckDiagnostics, util::OrAllErrsExt as _};

pub mod decls;
pub mod labels;
pub mod literals;
pub mod mods;
pub mod offsets;
pub mod refs;

pub trait Analyze<T, V> {
    type Output;

    fn analyze(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics>;
}

impl<T, V, A: Analyze<T, V>> Analyze<T, V> for Option<A> {
    type Output = Option<A::Output>;

    fn analyze(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        self.map(|x| x.analyze(visitor)).transpose()
    }
}

impl<T, V, A: Analyze<T, V>> Analyze<T, V> for Box<A> {
    type Output = Box<A::Output>;

    fn analyze(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        Box::try_map(self, |x| x.analyze(visitor))
    }
}

impl<T, V, A: Analyze<T, V>> Analyze<T, V> for Vec<A> {
    type Output = Vec<A::Output>;

    fn analyze(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        self.into_iter()
            .map(|x| x.analyze(visitor))
            .collect_or_acc_errs()
    }
}
