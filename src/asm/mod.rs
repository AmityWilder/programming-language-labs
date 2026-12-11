//! Bytecode runtime

pub mod codegen;
pub mod exec;
pub mod repr;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Program {
    pub strpool: Vec<u8>,
    pub code: Vec<repr::Instruction>,
}
