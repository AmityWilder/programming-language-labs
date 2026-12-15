use crate::types::{byte, flpt, sint, text, uint};

pub mod finalize;
#[cfg(false)]
pub mod scope;
pub mod static_env;
pub mod types;

#[derive(Debug, Clone, PartialEq, PartialOrd, Default)]
pub enum LiteralValue {
    #[default]
    None,
    Nevr,
    Bool(bool),
    Byte(byte),
    Uint(uint),
    Sint(sint),
    Flpt(flpt),
    Char(char),
    Text(text),
}
