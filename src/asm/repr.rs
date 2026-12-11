use super::exec::{Registers, Stack};
use crate::asm::exec::Address;

pub type Instruction = u32;

#[inline]
const fn mask(bits: u32, offset: u32) -> u32 {
    ((1 << bits) - 1) << offset
}

/// Register operation
struct RegOp;

impl RegOp {
    const FUNCT_OFFSET: u32 = 0;
    const FUNCT_BITS: u32 = 6;
    const FUNCT_MASK: u32 = mask(Self::FUNCT_BITS, Self::FUNCT_OFFSET);

    const SHAMT_OFFSET: u32 = Self::FUNCT_OFFSET + Self::FUNCT_BITS;
    // subtracting 1 because shifting the full number of bits will always completely empty the integer
    // or rotate it back to where it started, which is equivalent to rotating by 0
    const SHAMT_BITS: u32 = (usize::BITS - 1).bit_width();
    const SHAMT_MASK: u32 = mask(Self::SHAMT_BITS, Self::SHAMT_OFFSET);

    const RD_OFFSET: u32 = Self::SHAMT_OFFSET + Self::SHAMT_BITS;
    const RD_BITS: u32 = (Address::MAX as usize).bit_width();
    const RD_MASK: u32 = mask(Self::RD_BITS, Self::RD_OFFSET);

    const RT_OFFSET: u32 = Self::RD_OFFSET + Self::RD_BITS;
    const RT_BITS: u32 = (Address::MAX as usize).bit_width();
    const RT_MASK: u32 = mask(Self::RT_BITS, Self::RT_OFFSET);

    const RS_OFFSET: u32 = Self::RT_OFFSET + Self::RT_BITS;
    const RS_BITS: u32 = (Address::MAX as usize).bit_width();
    const RS_MASK: u32 = mask(Self::RS_BITS, Self::RS_OFFSET);
}

const _: () = {
    assert!(
        RegOp::FUNCT_MASK & RegOp::SHAMT_MASK == 0,
        "masks should not overlap"
    );
    assert!(
        RegOp::SHAMT_MASK & RegOp::RD_MASK == 0,
        "masks should not overlap"
    );
    assert!(
        RegOp::RD_MASK & RegOp::RT_MASK == 0,
        "masks should not overlap"
    );
    assert!(
        RegOp::RT_MASK & RegOp::RS_MASK == 0,
        "masks should not overlap"
    );
    assert!(
        RegOp::RS_MASK & Opcode::OP_MASK == 0,
        "masks should not overlap"
    );
    const FULL_MASK: u32 = RegOp::FUNCT_MASK
        | RegOp::SHAMT_MASK
        | RegOp::RD_MASK
        | RegOp::RT_MASK
        | RegOp::RS_MASK
        | Opcode::OP_MASK;
    assert!(FULL_MASK == u32::MAX, "should use all bits");
};

/// Immediate operation
struct ImmOp;

impl ImmOp {
    const IMM_OFFSET: u32 = 0;
    const IMM_BITS: u32 = Self::RT_OFFSET;
    const IMM_MASK: u32 = mask(Self::IMM_BITS, Self::IMM_OFFSET);

    const RT_OFFSET: u32 = RegOp::RT_OFFSET;
    const RT_BITS: u32 = (Address::MAX as usize).bit_width();
    const RT_MASK: u32 = mask(Self::RT_BITS, Self::RT_OFFSET);

    const RS_OFFSET: u32 = RegOp::RS_OFFSET;
    const RS_BITS: u32 = (Address::MAX as usize).bit_width();
    const RS_MASK: u32 = mask(Self::RS_BITS, Self::RS_OFFSET);
}

const _: () = {
    assert!(
        ImmOp::IMM_MASK & ImmOp::RT_MASK == 0,
        "masks should not overlap"
    );
    assert!(
        ImmOp::RT_MASK & ImmOp::RS_MASK == 0,
        "masks should not overlap"
    );
    assert!(
        ImmOp::RS_MASK & Opcode::OP_MASK == 0,
        "masks should not overlap"
    );
    const FULL_MASK: u32 = ImmOp::IMM_MASK | ImmOp::RT_MASK | ImmOp::RS_MASK | Opcode::OP_MASK;
    assert!(FULL_MASK == u32::MAX, "should use all bits");
};

/// Jump operation
struct JmpOp;

impl JmpOp {
    const ADDR_OFFSET: u32 = 0;
    const ADDR_BITS: u32 = u32::BITS - Opcode::OP_BITS;
    const ADDR_MASK: u32 = mask(Self::ADDR_BITS, Self::ADDR_OFFSET);
}

pub struct Opcode;

impl Opcode {
    pub const OP_OFFSET: u32 = u32::BITS - Self::OP_BITS;
    pub const OP_BITS: u32 = Self::MAX.bit_width();
    pub const OP_MASK: u32 = mask(Self::OP_BITS, Self::OP_OFFSET);

    pub const Noop: u8 = 0;

    // --- RegOps ---
    pub const Copy: u8 = Self::Noop + 1;
    pub const Not: u8 = Self::Copy + 1;
    pub const And: u8 = Self::Not + 1;
    pub const Or: u8 = Self::And + 1;
    pub const Xor: u8 = Self::Or + 1;
    pub const Eq: u8 = Self::Xor + 1;
    pub const Lt: u8 = Self::Eq + 1;
    pub const Add: u8 = Self::Lt + 1;
    pub const Sub: u8 = Self::Add + 1;
    pub const Mul: u8 = Self::Sub + 1;
    pub const Div: u8 = Self::Mul + 1;
    pub const Rem: u8 = Self::Div + 1;
    pub const Shl: u8 = Self::Rem + 1;
    pub const Shr: u8 = Self::Shl + 1;
    pub const Rotl: u8 = Self::Shr + 1;
    pub const Rotr: u8 = Self::Rotl + 1;
    // --- ImmOps ---
    pub const AddI: u8 = Self::Rotr + 1;
    // --- JmpOps ---
    pub const Jmp: u8 = Self::AddI + 1;

    pub const MAX: u8 = Self::Jmp;
}

pub fn eval(instruction: u32, registers: &mut Registers, stack: &mut Stack) {
    const NOOP: u32 = (Opcode::Noop as u32) << Opcode::OP_OFFSET;
    const COPY: u32 = (Opcode::Copy as u32) << Opcode::OP_OFFSET;
    const NOT: u32 = (Opcode::Not as u32) << Opcode::OP_OFFSET;
    const AND: u32 = (Opcode::And as u32) << Opcode::OP_OFFSET;
    const OR: u32 = (Opcode::Or as u32) << Opcode::OP_OFFSET;
    const XOR: u32 = (Opcode::Xor as u32) << Opcode::OP_OFFSET;
    const EQ: u32 = (Opcode::Eq as u32) << Opcode::OP_OFFSET;
    const LT: u32 = (Opcode::Lt as u32) << Opcode::OP_OFFSET;
    const ADD: u32 = (Opcode::Add as u32) << Opcode::OP_OFFSET;
    const SUB: u32 = (Opcode::Sub as u32) << Opcode::OP_OFFSET;
    const MUL: u32 = (Opcode::Mul as u32) << Opcode::OP_OFFSET;
    const DIV: u32 = (Opcode::Div as u32) << Opcode::OP_OFFSET;
    const REM: u32 = (Opcode::Rem as u32) << Opcode::OP_OFFSET;
    const SHL: u32 = (Opcode::Shl as u32) << Opcode::OP_OFFSET;
    const SHR: u32 = (Opcode::Shr as u32) << Opcode::OP_OFFSET;
    const ROTL: u32 = (Opcode::Rotl as u32) << Opcode::OP_OFFSET;
    const ROTR: u32 = (Opcode::Rotr as u32) << Opcode::OP_OFFSET;
    const ADD_I: u32 = (Opcode::AddI as u32) << Opcode::OP_OFFSET;
    const JMP: u32 = (Opcode::Jmp as u32) << Opcode::OP_OFFSET;
    let op = instruction & Opcode::OP_MASK;
    match instruction & Opcode::OP_MASK {
        NOOP => { /* do nothing */ }
        ..COPY => unreachable!("guarded by mask"),

        // RegOps
        op @ (COPY | NOT | AND | OR | XOR | EQ | LT | ADD | SUB | MUL | DIV | REM | SHL | SHR
        | ROTL | ROTR) => {
            let (rs, rt, rd, shamt, funct) = (
                ((instruction & RegOp::RS_MASK) >> RegOp::RS_OFFSET) as u8,
                ((instruction & RegOp::RT_MASK) >> RegOp::RT_OFFSET) as u8,
                ((instruction & RegOp::RD_MASK) >> RegOp::RD_OFFSET) as u8,
                ((instruction & RegOp::SHAMT_MASK) >> RegOp::SHAMT_OFFSET) as u8,
                ((instruction & RegOp::FUNCT_MASK) >> RegOp::FUNCT_OFFSET) as u8,
            );
            debug_assert!(rs <= Address::MAX, "RS_MASK should be Address-sized");
            debug_assert!(rt <= Address::MAX, "RT_MASK should be Address-sized");
            debug_assert!(rd <= Address::MAX, "RD_MASK should be Address-sized");
            let (rs, rt, rd) = (
                // SAFETY: rs has been masked to fit in Address, and every value that fits in Address::MAX is a valid Address
                unsafe { std::mem::transmute::<u8, Address>(rs) },
                // SAFETY: rt has been masked to fit in Address, and every value that fits in Address::MAX is a valid Address
                unsafe { std::mem::transmute::<u8, Address>(rt) },
                // SAFETY: rd has been masked to fit in Address, and every value that fits in Address::MAX is a valid Address
                unsafe { std::mem::transmute::<u8, Address>(rd) },
            );
            let rs = registers[rs];
            let rt = registers[rt];
            registers[rd] = match op {
                COPY => todo!(),
                NOT => todo!(),
                AND => rs & rt,
                OR => rs | rt,
                XOR => rs ^ rt,
                EQ => (rs == rt).into(),
                LT => (rs < rt).into(),
                ADD => rs + rt,
                SUB => rs - rt,
                MUL => rs * rt,
                DIV => rs / rt,
                REM => rs % rt,
                SHL => todo!(),
                SHR => todo!(),
                ROTL => todo!(),
                ROTR => todo!(),
                _ => unreachable!("op is immutable and was one of these before"),
            };
        }

        // ImmOps
        op @ (ADD_I) => {
            // TODO
            match op {
                ADD_I => todo!(),
                _ => unreachable!("op is immutable and was one of these before"),
            };
        }

        // JmpOps
        op @ (JMP) => {
            const {
                assert!(
                    JmpOp::ADDR_OFFSET == 0,
                    "the following code assumes this for optimization"
                );
            }
            const ADDR_UPPER_MASK: u32 = !JmpOp::ADDR_MASK;
            let addr =
                registers[Address::Pc] as u32 & ADDR_UPPER_MASK | instruction & JmpOp::ADDR_MASK;
            registers[Address::Pc] = match op {
                JMP => addr as usize,
                _ => unreachable!("op is immutable and was one of these before"),
            };
        }

        _ => unimplemented!("reserved"),
    }
}
