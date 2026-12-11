use super::exec::{Registers, Stack};
use crate::asm::exec::Address;

pub type Instruction = u32;

#[inline]
pub const fn fill(bits: u32) -> u32 {
    (1 << bits) - 1
}

#[inline]
pub const fn mask(bits: u32, offset: u32) -> u32 {
    fill(bits) << offset
}

/// Register operation
struct RegOp;

impl RegOp {
    const FUNCT_OFFSET: u32 = 0;
    // currently arbitrary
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Opcode {
    #[default]
    Noop,

    // --- RegOps ---
    Copy,
    Not,
    And,
    Or,
    Xor,
    Eq,
    Lt,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Shl,
    Shr,
    Rotl,
    Rotr,

    // --- ImmOps ---
    AndI,
    OrI,
    XorI,
    EqI,
    LtI,
    AddI,
    SubI,
    MulI,

    // --- JmpOps ---
    Jmp,
}

impl Opcode {
    pub const MAX: u32 = Self::Jmp as u32;
}

impl Opcode {
    pub const OP_OFFSET: u32 = u32::BITS - Self::OP_BITS;
    pub const OP_BITS: u32 = Self::MAX.bit_width();
    pub const OP_MASK: u32 = mask(Self::OP_BITS, Self::OP_OFFSET);
}

pub fn eval(instruction: u32, registers: &mut Registers, stack: &mut Stack) {
    use Opcode::*;
    let op = match (instruction & Opcode::OP_MASK) >> Opcode::OP_OFFSET {
        // SAFETY: guarded by condition
        x @ ..=Opcode::MAX => unsafe { std::mem::transmute::<u8, Opcode>(x as u8) },
        _ => unimplemented!("reserved"),
    };
    match op {
        Noop => { /* do nothing */ }

        // RegOps
        Copy | Not | And | Or | Xor | Eq | Lt | Add | Sub | Mul | Div | Rem | Shl | Shr | Rotl
        | Rotr => {
            let (rs, rt, rd, shamt, funct) = (
                (instruction & RegOp::RS_MASK) >> RegOp::RS_OFFSET,
                (instruction & RegOp::RT_MASK) >> RegOp::RT_OFFSET,
                (instruction & RegOp::RD_MASK) >> RegOp::RD_OFFSET,
                (instruction & RegOp::SHAMT_MASK) >> RegOp::SHAMT_OFFSET,
                (instruction & RegOp::FUNCT_MASK) >> RegOp::FUNCT_OFFSET,
            );
            debug_assert!(rs <= Address::MAX, "RS_MASK should be Address-sized");
            debug_assert!(rt <= Address::MAX, "RT_MASK should be Address-sized");
            debug_assert!(rd <= Address::MAX, "RD_MASK should be Address-sized");
            let (rs, rt, rd) = (
                // SAFETY: rs has been masked to fit in Address, and every value that fits in Address::MAX is a valid Address
                unsafe { std::mem::transmute::<u8, Address>(rs as u8) },
                // SAFETY: rt has been masked to fit in Address, and every value that fits in Address::MAX is a valid Address
                unsafe { std::mem::transmute::<u8, Address>(rt as u8) },
                // SAFETY: rd has been masked to fit in Address, and every value that fits in Address::MAX is a valid Address
                unsafe { std::mem::transmute::<u8, Address>(rd as u8) },
            );
            let rs = registers[rs];
            let rt = registers[rt];
            registers[rd] = match op {
                Copy => todo!(),
                Not => todo!(),
                And => rs & rt,
                Or => rs | rt,
                Xor => rs ^ rt,
                Eq => (rs == rt).into(),
                Lt => (rs < rt).into(),
                Add => rs + rt,
                Sub => rs - rt,
                Mul => rs * rt,
                Div => rs / rt,
                Rem => rs % rt,
                Shl => todo!(),
                Shr => todo!(),
                Rotl => todo!(),
                Rotr => todo!(),
                _ => unreachable!("op is immutable and was one of these before"),
            };
        }

        // ImmOps
        AndI | OrI | XorI | EqI | LtI | AddI | SubI | MulI => {
            // TODO
            match op {
                AndI => todo!(),
                OrI => todo!(),
                XorI => todo!(),
                EqI => todo!(),
                LtI => todo!(),
                AddI => todo!(),
                SubI => todo!(),
                MulI => todo!(),
                _ => unreachable!("op is immutable and was one of these before"),
            };
        }

        // JmpOps
        Jmp => {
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
                Jmp => addr as usize,
                _ => unreachable!("op is immutable and was one of these before"),
            };
        }
    }
}
