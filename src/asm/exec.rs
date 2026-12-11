use crate::asm::{
    Program,
    repr::{eval, fill},
};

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

    pub fn get_disjoint_mut<const N: usize>(
        &mut self,
        indices: [Address; N],
    ) -> Result<[&mut usize; N], std::slice::GetDisjointMutError> {
        self.0.get_disjoint_mut(indices.map(|x| x as usize))
    }

    /// # Safety
    /// See [`std::slice::get_disjoint_unchecked_mut`]
    pub unsafe fn get_disjoint_unchecked_mut<const N: usize>(
        &mut self,
        indices: [Address; N],
    ) -> [&mut usize; N] {
        // SAFETY: caller must uphold safety contract
        unsafe {
            self.0
                .get_disjoint_unchecked_mut(indices.map(|x| x as usize))
        }
    }
}

#[derive(Debug, Clone, Copy, Hash)]
#[derive_const(PartialEq, Eq, PartialOrd, Ord, Default)]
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
    // stored variables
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
        debug_assert_ne!(index, Address::Zero, "should not mutate zero");
        &mut self.0[index as usize]
    }
}

impl Address {
    pub const fn value(n: u8) -> Option<Self> {
        Some(match n {
            0 => Self::V0,
            1 => Self::V1,
            _ => return None,
        })
    }

    pub const fn argument(n: u8) -> Option<Self> {
        Some(match n {
            0 => Self::A0,
            1 => Self::A1,
            2 => Self::A2,
            3 => Self::A3,
            _ => return None,
        })
    }

    pub const fn temporary(n: u8) -> Option<Self> {
        Some(match n {
            0 => Self::T0,
            1 => Self::T1,
            2 => Self::T2,
            3 => Self::T3,
            4 => Self::T4,
            5 => Self::T5,
            6 => Self::T6,
            7 => Self::T7,
            8 => Self::T8,
            9 => Self::T9,
            _ => return None,
        })
    }

    pub const fn stored(n: u8) -> Option<Self> {
        Some(match n {
            0 => Self::S0,
            1 => Self::S1,
            2 => Self::S2,
            3 => Self::S3,
            4 => Self::S4,
            5 => Self::S5,
            6 => Self::S6,
            7 => Self::S7,
            8 => Self::S8,
            9 => Self::S9,
            _ => return None,
        })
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

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Runtime<'prgm> {
    prgm: &'prgm Program,
    registers: Registers,
    stack: Stack,
}

impl<'prgm> Runtime<'prgm> {
    pub const fn new(prgm: &'prgm Program, stack: Stack) -> Self {
        Self {
            prgm,
            registers: Registers::new(),
            stack,
        }
    }

    pub fn step(&mut self) {
        let is_jump = eval(
            self.prgm.code[self.registers[Address::Pc]],
            &mut self.registers,
            &mut self.stack,
        );
        if !is_jump {
            self.registers[Address::Pc] += 1; // counts in instructions, not bytes
        }
    }

    pub fn run(&mut self) {
        while self.registers[Address::Pc] < self.prgm.code.len() {
            self.step();
        }
    }

    pub const fn prgm(&self) -> &Program {
        &self.prgm
    }

    pub const fn registers(&self) -> &Registers {
        &self.registers
    }

    pub const fn stack(&self) -> &Stack {
        &self.stack
    }
}

#[cfg(test)]
mod tests {
    use super::{Address::*, *};
    use crate::asm::repr::ImmOp;

    #[test]
    fn test0() {
        let prgm = Program {
            strpool: Vec::new(),
            code: [
                ImmOp::OrI.make(T0, Zero, 624),
                ImmOp::OrI.make(T1, Zero, 152),
            ]
            .into_iter()
            .collect::<Result<Vec<_>, _>>()
            .expect("should be a valid program"),
        };

        let mut runtime = Runtime::new(&prgm, Stack::new());
        runtime.run(); // should succeed

        assert_eq!(runtime.registers()[T0], 624);
        assert_eq!(runtime.registers()[T1], 152);
    }
}
