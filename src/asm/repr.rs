use super::exec::{Registers, Stack};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Instruction {
    #[default]
    Noop,
}

impl Instruction {
    pub fn eval(&self, registers: &mut Registers, stack: &mut Stack) {}
}
