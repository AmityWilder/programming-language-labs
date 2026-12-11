use crate::asm::repr::{Instruction, eval};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Registers {
    #[expect(unused)]
    _zero: usize,
    // expression/function results
    v0: usize,
    v1: usize,
    // arguments
    a0: usize,
    a1: usize,
    a2: usize,
    a3: usize,
    // temporaries
    t0: usize,
    t1: usize,
    t2: usize,
    t3: usize,
    t4: usize,
    t5: usize,
    t6: usize,
    t7: usize,
    t8: usize,
    t9: usize,
    // variables
    s0: usize,
    s1: usize,
    s2: usize,
    s3: usize,
    s4: usize,
    s5: usize,
    s6: usize,
    s7: usize,
    s8: usize,
    s9: usize,
    /// Program counter
    pc: usize,
    /// Stack pointer
    sp: usize,
    /// Global pointer
    gp: usize,
    /// Frame pointer
    fp: usize,
    /// Return address
    ra: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Address {
    #[default]
    Zero,
    V0,
    V1,
    A0,
    A1,
    A2,
    A3,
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
    Pc,
    Gp,
    Sp,
    Fp,
    Ra,
}

impl Address {
    pub const MAX: Self = Self::Ra;
}
const _: () = {
    assert!(
        Address::MAX as u32 == (1 << (Address::MAX as u32).bit_width()) - 1,
        "every value that fits in an address's size should be a valid address"
    );
};

impl std::ops::Index<Address> for Registers {
    type Output = usize;

    fn index(&self, index: Address) -> &Self::Output {
        match index {
            Address::Zero => const { &0 },
            Address::V0 => &self.v0,
            Address::V1 => &self.v1,
            Address::A0 => &self.a0,
            Address::A1 => &self.a1,
            Address::A2 => &self.a2,
            Address::A3 => &self.a3,
            Address::T0 => &self.t0,
            Address::T1 => &self.t1,
            Address::T2 => &self.t2,
            Address::T3 => &self.t3,
            Address::T4 => &self.t4,
            Address::T5 => &self.t5,
            Address::T6 => &self.t6,
            Address::T7 => &self.t7,
            Address::T8 => &self.t8,
            Address::T9 => &self.t9,
            Address::S0 => &self.s0,
            Address::S1 => &self.s1,
            Address::S2 => &self.s2,
            Address::S3 => &self.s3,
            Address::S4 => &self.s4,
            Address::S5 => &self.s5,
            Address::S6 => &self.s6,
            Address::S7 => &self.s7,
            Address::S8 => &self.s8,
            Address::S9 => &self.s9,
            Address::Pc => &self.pc,
            Address::Gp => &self.gp,
            Address::Sp => &self.sp,
            Address::Fp => &self.fp,
            Address::Ra => &self.ra,
        }
    }
}

impl std::ops::IndexMut<Address> for Registers {
    fn index_mut(&mut self, index: Address) -> &mut Self::Output {
        match index {
            Address::Zero => panic!("cannot mutate `zero` register"),
            Address::V0 => &mut self.v0,
            Address::V1 => &mut self.v1,
            Address::A0 => &mut self.a0,
            Address::A1 => &mut self.a1,
            Address::A2 => &mut self.a2,
            Address::A3 => &mut self.a3,
            Address::T0 => &mut self.t0,
            Address::T1 => &mut self.t1,
            Address::T2 => &mut self.t2,
            Address::T3 => &mut self.t3,
            Address::T4 => &mut self.t4,
            Address::T5 => &mut self.t5,
            Address::T6 => &mut self.t6,
            Address::T7 => &mut self.t7,
            Address::T8 => &mut self.t8,
            Address::T9 => &mut self.t9,
            Address::S0 => &mut self.s0,
            Address::S1 => &mut self.s1,
            Address::S2 => &mut self.s2,
            Address::S3 => &mut self.s3,
            Address::S4 => &mut self.s4,
            Address::S5 => &mut self.s5,
            Address::S6 => &mut self.s6,
            Address::S7 => &mut self.s7,
            Address::S8 => &mut self.s8,
            Address::S9 => &mut self.s9,
            Address::Pc => &mut self.pc,
            Address::Gp => &mut self.gp,
            Address::Sp => &mut self.sp,
            Address::Fp => &mut self.fp,
            Address::Ra => &mut self.ra,
        }
    }
}

impl Registers {
    pub const fn new() -> Self {
        Self {
            _zero: 0,
            v0: 0,
            v1: 0,
            a0: 0,
            a1: 0,
            a2: 0,
            a3: 0,
            t0: 0,
            t1: 0,
            t2: 0,
            t3: 0,
            t4: 0,
            t5: 0,
            t6: 0,
            t7: 0,
            t8: 0,
            t9: 0,
            s0: 0,
            s1: 0,
            s2: 0,
            s3: 0,
            s4: 0,
            s5: 0,
            s6: 0,
            s7: 0,
            s8: 0,
            s9: 0,
            pc: 0,
            gp: 0,
            sp: 0,
            fp: 0,
            ra: 0,
        }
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
            self.prgm[self.registers.pc],
            &mut self.registers,
            &mut self.stack,
        );
        self.registers.pc += 1; // counts in instructions, not bytes
    }
}
