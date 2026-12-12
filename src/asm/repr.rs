//! Inspired by, but not remotely adhering to, MIPS

use super::exec::{Registers, Stack};
use crate::{asm::exec::Address, types::fsize};

pub type Instruction = u32;

#[inline]
pub const fn fill(bits: u32) -> u32 {
    (1 << bits) - 1
}

#[inline]
pub const fn mask(bits: u32, offset: u32) -> u32 {
    fill(bits) << offset
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateOpError {
    InvalidFunct,
    InvalidImm,
    InvalidAddr,
    OpcodeMismatch,
    Alias,
}

impl std::fmt::Display for CreateOpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidFunct => {
                write!(f, "funct must be at most {} bits", RegOp::FUNCT_BITS)
            }
            Self::InvalidImm => {
                write!(f, "immediate must be at most {} bits", ImmOp::IMM_BITS)
            }
            Self::InvalidAddr => {
                write!(f, "jump address must be at most {} bits", JmpOp::ADDR_BITS)
            }
            Self::OpcodeMismatch => {
                write!(f, "invalid opcode for instruction type")
            }
            Self::Alias => {
                write!(
                    f,
                    "aliasing is not allowed between certain registers in the selected operation"
                )
            }
        }
    }
}

impl std::error::Error for CreateOpError {}

/// Register operation
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RegOp {
    /// Bitwise AND
    And = 1,
    /// Bitwise OR
    Or,
    /// Bitwise XOR
    Xor,
    /// Equality
    Eq,
    /// Less than
    Lt,
    /// Multiply and add signed
    MulAddS,
    /// Multiply and add unsigned
    MulAddU,
    /// Multiply and add float
    MulAddF,
    /// Multiply and subtract signed
    MulSubS,
    /// Multiply and subtract unsigned
    MulSubU,
    /// Multiply and subtract float
    MulSubF,
    /// Divide/Remainder
    DivRem,
    /// Divide float
    DivF,
    /// Shift left logical
    ShlL,
    /// Shift left arithmetic
    ShlA,
    /// Shift right logical
    ShrL,
    /// Shift right arithmetic
    ShrA,
    /// Rotate left logical
    RotlL,
    /// Rotate left arithmetic
    RotlA,
    /// Rotate right logical
    RotrL,
    /// Rotate right arithmetic
    RotrA,

    /// Jump to register
    Jr,
    /// Jump to register and link
    Jral,
}
impl RegOp {
    const MIN: u32 = Self::And as u32;
    const MAX: u32 = Self::Jral as u32;
}

impl RegOp {
    const FUNCT_OFFSET: u32 = 0;
    // currently arbitrary
    const FUNCT_BITS: u32 = 6;
    const FUNCT_MASK: u32 = mask(Self::FUNCT_BITS, Self::FUNCT_OFFSET);

    const RE_OFFSET: u32 = Self::RD_OFFSET - Self::RE_BITS;
    const RE_BITS: u32 = (Address::MAX as usize).bit_width();
    const RE_MASK: u32 = mask(Self::RE_BITS, Self::RE_OFFSET);

    const RD_OFFSET: u32 = Self::RT_OFFSET - Self::RD_BITS;
    const RD_BITS: u32 = (Address::MAX as usize).bit_width();
    const RD_MASK: u32 = mask(Self::RD_BITS, Self::RD_OFFSET);

    const RT_OFFSET: u32 = Self::RS_OFFSET - Self::RT_BITS;
    const RT_BITS: u32 = (Address::MAX as usize).bit_width();
    const RT_MASK: u32 = mask(Self::RT_BITS, Self::RT_OFFSET);

    const RS_OFFSET: u32 = OP_OFFSET - Self::RS_BITS;
    const RS_BITS: u32 = (Address::MAX as usize).bit_width();
    const RS_MASK: u32 = mask(Self::RS_BITS, Self::RS_OFFSET);

    pub const fn make(
        self,
        rd: Address,
        rs: Address,
        rt: Address,
        re: Address,
        funct: u32,
    ) -> Result<Instruction, CreateOpError> {
        if matches!(self, Self::DivRem) && rd == re {
            Err(CreateOpError::Alias)
        } else {
            if let Some(funct) = funct.shl_exact(Self::FUNCT_OFFSET)
                && (funct & const { !Self::FUNCT_MASK }) == 0
            {
                Ok(((self as u32) << OP_OFFSET)
                    | ((rd as u32) << Self::RD_OFFSET)
                    | ((rs as u32) << Self::RS_OFFSET)
                    | ((rt as u32) << Self::RT_OFFSET)
                    | ((re as u32) << Self::RE_OFFSET)
                    | funct)
            } else {
                Err(CreateOpError::InvalidAddr)
            }
        }
    }
}

const _: () = {
    assert!(
        RegOp::FUNCT_MASK & RegOp::RE_MASK == 0,
        "masks should not overlap"
    );
    assert!(
        RegOp::RE_MASK & RegOp::RD_MASK == 0,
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
    assert!(RegOp::RS_MASK & OP_MASK == 0, "masks should not overlap");
    const FULL_MASK: u32 = RegOp::FUNCT_MASK
        | RegOp::RE_MASK
        | RegOp::RD_MASK
        | RegOp::RT_MASK
        | RegOp::RS_MASK
        | OP_MASK;
    assert!(FULL_MASK == u32::MAX, "should use all bits");
};

/// Immediate operation
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ImmOp {
    /// Bitwise AND immediate
    AndI = RegOp::MAX as isize + 1,
    /// Bitwise OR immediate
    OrI,
    /// Bitwise XOR immediate
    XorI,
    /// Less than immediate
    LtI,
    /// Add signed immediate
    AddSI,
    /// Add unsigned immediate
    AddUI,
    /// Subtract signed immediate
    SubSI,
    /// Subtract unsigned immediate
    SubUI,

    /// Load word
    Lw,
    /// Store word
    Sw,
    /// Load upper immediate
    LuI,

    /// Branch if equal
    Beq,
    /// Branch if zero
    Bez,
    /// Branch if not equal
    Bne,
    /// Branch if non-zero
    Bnz,
}
impl ImmOp {
    const MIN: u32 = Self::AndI as u32;
    const MAX: u32 = Self::Bnz as u32;
}

impl ImmOp {
    const IMM_OFFSET: u32 = 0;
    const IMM_BITS: u32 = Self::RS_OFFSET;
    const IMM_MASK: u32 = mask(Self::IMM_BITS, Self::IMM_OFFSET);

    const RS_OFFSET: u32 = Self::RD_OFFSET - Self::RS_BITS;
    const RS_BITS: u32 = (Address::MAX as usize).bit_width();
    const RS_MASK: u32 = mask(Self::RS_BITS, Self::RS_OFFSET);

    const RD_OFFSET: u32 = OP_OFFSET - Self::RD_BITS;
    const RD_BITS: u32 = (Address::MAX as usize).bit_width();
    const RD_MASK: u32 = mask(Self::RD_BITS, Self::RD_OFFSET);

    pub const fn make(
        self,
        rd: Address,
        rs: Address,
        imm: u32,
    ) -> Result<Instruction, CreateOpError> {
        if let Some(imm) = imm.shl_exact(Self::IMM_OFFSET)
            && (imm & const { !Self::IMM_MASK }) == 0
        {
            Ok(((self as u32) << OP_OFFSET)
                | ((rd as u32) << Self::RD_OFFSET)
                | ((rs as u32) << Self::RS_OFFSET)
                | imm)
        } else {
            Err(CreateOpError::InvalidAddr)
        }
    }
}

const _: () = {
    assert!(
        ImmOp::IMM_MASK & ImmOp::RS_MASK == 0,
        "masks should not overlap"
    );
    assert!(
        ImmOp::RS_MASK & ImmOp::RD_MASK == 0,
        "masks should not overlap"
    );
    assert!(ImmOp::RD_MASK & OP_MASK == 0, "masks should not overlap");
    const FULL_MASK: u32 = ImmOp::IMM_MASK | ImmOp::RS_MASK | ImmOp::RD_MASK | OP_MASK;
    assert!(FULL_MASK == u32::MAX, "should use all bits");
};

/// Jump operation
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JmpOp {
    /// Unconditional jump
    Jmp = ImmOp::MAX as isize + 1,
    /// Jump and link
    Jal,
}
impl JmpOp {
    const MIN: u32 = Self::Jmp as u32;
    const MAX: u32 = Self::Jal as u32;
}

impl JmpOp {
    const ADDR_OFFSET: u32 = 0;
    const ADDR_BITS: u32 = u32::BITS - OP_BITS;
    const ADDR_MASK: u32 = mask(Self::ADDR_BITS, Self::ADDR_OFFSET);

    pub const fn make(self, addr: u32) -> Result<Instruction, CreateOpError> {
        if let Some(addr) = addr.shl_exact(Self::ADDR_OFFSET)
            && (addr & const { !Self::ADDR_MASK }) == 0
        {
            Ok(((self as u32) << OP_OFFSET) | addr)
        } else {
            Err(CreateOpError::InvalidAddr)
        }
    }
}

pub const OP_OFFSET: u32 = u32::BITS - OP_BITS;
pub const OP_BITS: u32 = (JmpOp::MAX as u32).bit_width();
pub const OP_MASK: u32 = mask(OP_BITS, OP_OFFSET);

#[inline(always)]
pub const fn noop() -> Instruction {
    0
}

#[inline]
pub const fn fsize_to_bits(x: fsize) -> usize {
    x.to_bits() as usize
}

#[inline]
pub const fn fsize_from_bits(x: usize) -> fsize {
    #[expect(clippy::as_underscore)]
    fsize::from_bits(x as _)
}

/// Returns true if the operation was a jump
pub fn eval(instruction: u32, registers: &mut Registers, stack: &mut Stack) -> bool {
    match (instruction & OP_MASK) >> OP_OFFSET {
        0 => { /* noop: do nothing */ }

        // RegOps
        op @ (RegOp::MIN..=RegOp::MAX) => {
            // SAFETY: guarded by match pattern
            let op = unsafe { std::mem::transmute::<u8, RegOp>(op as u8) };
            let (rd, rs, rt, re, _funct) = (
                (instruction & RegOp::RD_MASK) >> RegOp::RD_OFFSET,
                (instruction & RegOp::RS_MASK) >> RegOp::RS_OFFSET,
                (instruction & RegOp::RT_MASK) >> RegOp::RT_OFFSET,
                (instruction & RegOp::RE_MASK) >> RegOp::RE_OFFSET,
                (instruction & RegOp::FUNCT_MASK) >> RegOp::FUNCT_OFFSET,
            );
            debug_assert!(rd <= Address::MAX, "RD_MASK should be Address-sized");
            debug_assert!(rs <= Address::MAX, "RS_MASK should be Address-sized");
            debug_assert!(rt <= Address::MAX, "RT_MASK should be Address-sized");
            debug_assert!(re <= Address::MAX, "RE_MASK should be Address-sized");
            let (rd, rs, rt, re) = (
                // SAFETY: rd has been masked to fit in Address, and every value that fits in Address::MAX is a valid Address
                unsafe { std::mem::transmute::<u8, Address>(rd as u8) },
                // SAFETY: rs has been masked to fit in Address, and every value that fits in Address::MAX is a valid Address
                unsafe { std::mem::transmute::<u8, Address>(rs as u8) },
                // SAFETY: rt has been masked to fit in Address, and every value that fits in Address::MAX is a valid Address
                unsafe { std::mem::transmute::<u8, Address>(rt as u8) },
                // SAFETY: rt has been masked to fit in Address, and every value that fits in Address::MAX is a valid Address
                unsafe { std::mem::transmute::<u8, Address>(re as u8) },
            );
            let rs = registers[rs];
            let rt = registers[rt];
            registers[rd] = match op {
                RegOp::And => rs & rt,
                RegOp::Or => rs | rt,
                RegOp::Xor => rs ^ rt,
                RegOp::Eq => (rs == rt).into(),
                RegOp::Lt => (rs < rt).into(),
                RegOp::MulAddS => {
                    let re = registers[re];
                    (rs.cast_signed() * rt.cast_signed() + re.cast_signed()).cast_unsigned()
                }
                RegOp::MulAddU => rs * rt + registers[re],
                RegOp::MulAddF => {
                    let rs = fsize_from_bits(rs);
                    let rt = fsize_from_bits(rt);
                    let re = fsize_from_bits(registers[re]);
                    fsize_to_bits(rs.mul_add_relaxed(rt, re))
                }
                RegOp::MulSubS => {
                    let re = registers[re];
                    (rs.cast_signed() * rt.cast_signed() - re.cast_signed()).cast_unsigned()
                }
                RegOp::MulSubU => rs * rt - registers[re],
                RegOp::MulSubF => {
                    let rs = fsize_from_bits(rs);
                    let rt = fsize_from_bits(rt);
                    let re = fsize_from_bits(registers[re]);
                    fsize_to_bits(rs.mul_add_relaxed(rt, -re))
                }
                RegOp::DivRem => {
                    let [rd, re] = registers
                        .get_disjoint_mut([rd, re])
                        .expect("analyzer should deny register aliasing in this operation");
                    (*rd, *re) = (rs / rt, rs % rt);
                    return false;
                }
                RegOp::DivF => {
                    let rs = fsize_from_bits(rs);
                    let rt = fsize_from_bits(rt);
                    fsize_to_bits(rs / rt)
                }
                RegOp::ShlL => rs.unbounded_shl(rt as u32),
                RegOp::ShlA => (rs.cast_signed().unbounded_shl(rt as u32)).cast_unsigned(),
                RegOp::ShrL => rs.unbounded_shr(rt as u32),
                RegOp::ShrA => (rs.cast_signed().unbounded_shr(rt as u32)).cast_unsigned(),
                RegOp::RotlL => rs.rotate_left(rt as u32),
                RegOp::RotlA => rs.cast_signed().rotate_left(rt as u32).cast_unsigned(),
                RegOp::RotrL => rs.rotate_right(rt as u32),
                RegOp::RotrA => rs.cast_signed().rotate_right(rt as u32).cast_unsigned(),

                RegOp::Jr => {
                    todo!();
                    return true;
                }
                RegOp::Jral => {
                    todo!();
                    return true;
                }
            };
        }

        // ImmOps
        op @ (ImmOp::MIN..=ImmOp::MAX) => {
            // SAFETY: guarded by match pattern
            let op = unsafe { std::mem::transmute::<u8, ImmOp>(op as u8) };
            const IMM_UPPER_MASK: u32 = !ImmOp::IMM_MASK;
            let (rd, rs, imm) = (
                (instruction & ImmOp::RD_MASK) >> ImmOp::RD_OFFSET,
                (instruction & ImmOp::RS_MASK) >> ImmOp::RS_OFFSET,
                (instruction & ImmOp::IMM_MASK) >> ImmOp::IMM_OFFSET,
            );
            debug_assert!(rd <= Address::MAX, "RD_MASK should be Address-sized");
            debug_assert!(rs <= Address::MAX, "RS_MASK should be Address-sized");
            let (rd, rs) = (
                // SAFETY: rt has been masked to fit in Address, and every value that fits in Address::MAX is a valid Address
                unsafe { std::mem::transmute::<u8, Address>(rd as u8) },
                // SAFETY: rs has been masked to fit in Address, and every value that fits in Address::MAX is a valid Address
                unsafe { std::mem::transmute::<u8, Address>(rs as u8) },
            );
            let imm = imm as usize;
            let rs = registers[rs];
            registers[rd] = match op {
                ImmOp::AndI => rs & imm,
                ImmOp::OrI => rs | imm,
                ImmOp::XorI => rs ^ imm,
                ImmOp::LtI => (rs < imm).into(),
                ImmOp::AddSI => (rs.cast_signed() + (imm).cast_signed()).cast_unsigned(),
                ImmOp::AddUI => rs + imm,
                ImmOp::SubSI => (rs.cast_signed() - (imm).cast_signed()).cast_unsigned(),
                ImmOp::SubUI => rs - imm,

                ImmOp::Lw => todo!(),
                ImmOp::Sw => todo!(),
                ImmOp::LuI => todo!(),

                ImmOp::Beq => {
                    let rt = registers[rd];
                    let should_jump = rs == rt;
                    if should_jump {
                        registers[Address::Pc] =
                            registers[Address::Pc] & IMM_UPPER_MASK as usize | imm;
                    }
                    return should_jump;
                }
                ImmOp::Bez => {
                    let should_jump = rs == 0;
                    if should_jump {
                        registers[Address::Pc] =
                            registers[Address::Pc] & IMM_UPPER_MASK as usize | imm;
                    }
                    return should_jump;
                }
                ImmOp::Bne => {
                    let rt = registers[rd];
                    let should_jump = rs != rt;
                    if should_jump {
                        registers[Address::Pc] =
                            registers[Address::Pc] & IMM_UPPER_MASK as usize | imm;
                    }
                    return should_jump;
                }
                ImmOp::Bnz => {
                    let should_jump = rs != 0;
                    if should_jump {
                        registers[Address::Pc] =
                            registers[Address::Pc] & IMM_UPPER_MASK as usize | imm;
                    }
                    return should_jump;
                }
            };
        }

        // JmpOps
        op @ (JmpOp::MIN..=JmpOp::MAX) => {
            // SAFETY: guarded by match pattern
            let op = unsafe { std::mem::transmute::<u8, JmpOp>(op as u8) };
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
                JmpOp::Jmp => addr as usize,
                JmpOp::Jal => {
                    registers[Address::Ra] = registers[Address::Pc] + 1;
                    addr as usize
                }
            };
            return true;
        }

        _ => unimplemented!("reserved"),
    }
    false
}
