use crate::asm::repr::{Instruction, eval, fill};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Registers([usize; Address::MAX as usize]);

const impl Default for Registers {
    fn default() -> Self {
        Self::new()
    }
}

impl Registers {
    pub const fn new() -> Self {
        Self([0; _])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Address {
    #[default]
    Zero,
    // expression/function results
    V0,
    V1,
    // arguments
    A0,
    A1,
    A2,
    A3,
    // temporaries
    T0,
    T1,
    T2,
    T3,
    T4,
    T5,
    T6,
    T7,
    T8,
    T9,
    // variables
    S0,
    S1,
    S2,
    S3,
    S4,
    S5,
    S6,
    S7,
    S8,
    S9,
    /// Program counter
    Pc,
    /// Global pointer
    Gp,
    /// Stack pointer
    Sp,
    /// Frame pointer
    Fp,
    /// Return address
    Ra,
}

impl Address {
    pub const MAX: u32 = Self::Ra as u32;
}
const _: () = {
    assert!(
        Address::MAX as u32 == fill(Address::MAX.bit_width()),
        "every value that fits in an address's size should be a valid address"
    );
};

impl std::ops::Index<Address> for Registers {
    type Output = usize;

    fn index(&self, index: Address) -> &Self::Output {
        &self.0[index as usize]
    }
}

impl std::ops::IndexMut<Address> for Registers {
    fn index_mut(&mut self, index: Address) -> &mut Self::Output {
        &mut self.0[index as usize]
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Stack {
    data: Vec<u8>,
}

impl Stack {
    pub const fn new() -> Self {
        Self { data: Vec::new() }
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            data: Vec::with_capacity(capacity),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Runtime<'rom> {
    prgm: &'rom [Instruction],
    registers: Registers,
    stack: Stack,
}

impl<'rom> Runtime<'rom> {
    pub const fn new(prgm: &'rom [Instruction], stack: Stack) -> Self {
        Self {
            prgm,
            registers: Registers::new(),
            stack,
        }
    }

    pub fn step(&mut self) {
        eval(
            self.prgm[self.registers[Address::Pc]],
            &mut self.registers,
            &mut self.stack,
        );
        self.registers[Address::Pc] += 1; // counts in instructions, not bytes
    }
}
