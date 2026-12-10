use super::repr::Instruction;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Registers {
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
    /// Program counter
    pc: usize,
    /// Stack pointer
    sp: usize,
    /// Return address
    ra: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Address {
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
    Pc,
    Sp,
    Ra,
}

impl Registers {
    pub const fn new() -> Self {
        Self {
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
            pc: 0,
            sp: 0,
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
        let instruction = &self.prgm[self.registers.pc];
        instruction.eval(&mut self.registers, &mut self.stack);
    }
}
