//! Inspired by, but not remotely adhering to, MIPS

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
pub struct RegOp;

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

    const RS_OFFSET: u32 = Opcode::OP_OFFSET - Self::RS_BITS;
    const RS_BITS: u32 = (Address::MAX as usize).bit_width();
    const RS_MASK: u32 = mask(Self::RS_BITS, Self::RS_OFFSET);

    pub const fn new(
        op: Opcode,
        rd: Address,
        rs: Address,
        rt: Address,
        re: Address,
        funct: u32,
    ) -> Result<Instruction, CreateOpError> {
        if matches!(
            op,
            Self::Copy
                | Self::Not
                | Self::And
                | Self::Or
                | Self::Xor
                | Self::Eq
                | Self::Lt
                | Self::MulAddS
                | Self::MulAddU
                | Self::MulSubS
                | Self::MulSubU
                | Self::DivRem
                | Self::ShlL
                | Self::ShlA
                | Self::ShrL
                | Self::ShrA
                | Self::RotlL
                | Self::RotlA
                | Self::RotrL
                | Self::RotrA
        ) {
            if matches!(op, Self::DivRem) && rd == re {
                Err(CreateOpError::Alias)
            } else {
                if let Some(funct) = funct.shl_exact(Self::FUNCT_OFFSET)
                    && (funct & const { !Self::FUNCT_MASK }) == 0
                {
                    Ok(((op as u32) << Opcode::OP_OFFSET)
                        | ((rd as u32) << Self::RD_OFFSET)
                        | ((rs as u32) << Self::RS_OFFSET)
                        | ((rt as u32) << Self::RT_OFFSET)
                        | ((re as u32) << Self::RE_OFFSET)
                        | funct)
                } else {
                    Err(CreateOpError::InvalidAddr)
                }
            }
        } else {
            Err(CreateOpError::OpcodeMismatch)
        }
    }

    pub const Copy: Opcode = Opcode::Copy;
    pub const Not: Opcode = Opcode::Not;
    pub const And: Opcode = Opcode::And;
    pub const Or: Opcode = Opcode::Or;
    pub const Xor: Opcode = Opcode::Xor;
    pub const Eq: Opcode = Opcode::Eq;
    pub const Lt: Opcode = Opcode::Lt;
    pub const MulAddS: Opcode = Opcode::MulAddS;
    pub const MulAddU: Opcode = Opcode::MulAddU;
    pub const MulSubS: Opcode = Opcode::MulSubS;
    pub const MulSubU: Opcode = Opcode::MulSubU;
    pub const DivRem: Opcode = Opcode::DivRem;
    pub const ShlL: Opcode = Opcode::ShlL;
    pub const ShlA: Opcode = Opcode::ShlA;
    pub const ShrL: Opcode = Opcode::ShrL;
    pub const ShrA: Opcode = Opcode::ShrA;
    pub const RotlL: Opcode = Opcode::RotlL;
    pub const RotlA: Opcode = Opcode::RotlA;
    pub const RotrL: Opcode = Opcode::RotrL;
    pub const RotrA: Opcode = Opcode::RotrA;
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
    assert!(
        RegOp::RS_MASK & Opcode::OP_MASK == 0,
        "masks should not overlap"
    );
    const FULL_MASK: u32 = RegOp::FUNCT_MASK
        | RegOp::RE_MASK
        | RegOp::RD_MASK
        | RegOp::RT_MASK
        | RegOp::RS_MASK
        | Opcode::OP_MASK;
    assert!(FULL_MASK == u32::MAX, "should use all bits");
};

/// Immediate operation
pub struct ImmOp;

impl ImmOp {
    const IMM_OFFSET: u32 = 0;
    const IMM_BITS: u32 = Self::RS_OFFSET;
    const IMM_MASK: u32 = mask(Self::IMM_BITS, Self::IMM_OFFSET);

    const RS_OFFSET: u32 = Self::RD_OFFSET - Self::RS_BITS;
    const RS_BITS: u32 = (Address::MAX as usize).bit_width();
    const RS_MASK: u32 = mask(Self::RS_BITS, Self::RS_OFFSET);

    const RD_OFFSET: u32 = Opcode::OP_OFFSET - Self::RD_BITS;
    const RD_BITS: u32 = (Address::MAX as usize).bit_width();
    const RD_MASK: u32 = mask(Self::RD_BITS, Self::RD_OFFSET);

    pub const fn new(
        op: Opcode,
        rd: Address,
        rs: Address,
        imm: u32,
    ) -> Result<Instruction, CreateOpError> {
        if matches!(
            op,
            Self::AndI
                | Self::OrI
                | Self::XorI
                | Self::LtI
                | Self::AddSI
                | Self::AddUI
                | Self::SubSI
                | Self::SubUI
                | Self::Lw
                | Self::Sw
                | Self::LuI
                | Self::Beq
                | Self::Bez
                | Self::Bne
                | Self::Bnz
        ) {
            if let Some(imm) = imm.shl_exact(Self::IMM_OFFSET)
                && (imm & const { !Self::IMM_MASK }) == 0
            {
                Ok(((op as u32) << Opcode::OP_OFFSET)
                    | ((rd as u32) << Self::RD_OFFSET)
                    | ((rs as u32) << Self::RS_OFFSET)
                    | imm)
            } else {
                Err(CreateOpError::InvalidAddr)
            }
        } else {
            Err(CreateOpError::OpcodeMismatch)
        }
    }

    pub const AndI: Opcode = Opcode::AndI;
    pub const OrI: Opcode = Opcode::OrI;
    pub const XorI: Opcode = Opcode::XorI;
    pub const LtI: Opcode = Opcode::LtI;
    pub const AddSI: Opcode = Opcode::AddSI;
    pub const AddUI: Opcode = Opcode::AddUI;
    pub const SubSI: Opcode = Opcode::SubSI;
    pub const SubUI: Opcode = Opcode::SubUI;
    pub const Lw: Opcode = Opcode::Lw;
    pub const Sw: Opcode = Opcode::Sw;
    pub const LuI: Opcode = Opcode::LuI;
    pub const Beq: Opcode = Opcode::Beq;
    pub const Bez: Opcode = Opcode::Bez;
    pub const Bne: Opcode = Opcode::Bne;
    pub const Bnz: Opcode = Opcode::Bnz;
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
    assert!(
        ImmOp::RD_MASK & Opcode::OP_MASK == 0,
        "masks should not overlap"
    );
    const FULL_MASK: u32 = ImmOp::IMM_MASK | ImmOp::RS_MASK | ImmOp::RD_MASK | Opcode::OP_MASK;
    assert!(FULL_MASK == u32::MAX, "should use all bits");
};

/// Jump operation
pub struct JmpOp;

impl JmpOp {
    const ADDR_OFFSET: u32 = 0;
    const ADDR_BITS: u32 = u32::BITS - Opcode::OP_BITS;
    const ADDR_MASK: u32 = mask(Self::ADDR_BITS, Self::ADDR_OFFSET);

    pub const fn new(op: Opcode, addr: u32) -> Result<Instruction, CreateOpError> {
        if matches!(op, Self::Jmp | Self::Jal) {
            if let Some(addr) = addr.shl_exact(Self::ADDR_OFFSET)
                && (addr & const { !Self::ADDR_MASK }) == 0
            {
                Ok(((op as u32) << Opcode::OP_OFFSET) | addr)
            } else {
                Err(CreateOpError::InvalidAddr)
            }
        } else {
            Err(CreateOpError::OpcodeMismatch)
        }
    }

    pub const Jmp: Opcode = Opcode::Jmp;
    pub const Jal: Opcode = Opcode::Jal;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Opcode {
    /// No operation
    #[default]
    Noop,

    // --- RegOps ---
    /// Copy (TODO: this only uses one argument though?)
    Copy,
    /// Bitwise negate (TODO: this only uses one argument though?)
    Not,
    /// Bitwise AND
    And,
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
    /// Multiply and subtract signed
    MulSubS,
    /// Multiply and subtract unsigned
    MulSubU,
    /// Divide/Remainder
    DivRem,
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

    // --- ImmOps ---
    /// Bitwise AND immediate
    AndI,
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

    // --- JmpOps ---
    /// Unconditional jump
    Jmp,
    /// Jump and link
    Jal,
}

impl Opcode {
    pub const MAX: u32 = Self::Jal as u32;
}

impl Opcode {
    pub const OP_OFFSET: u32 = u32::BITS - Self::OP_BITS;
    pub const OP_BITS: u32 = Self::MAX.bit_width();
    pub const OP_MASK: u32 = mask(Self::OP_BITS, Self::OP_OFFSET);

    #[inline(always)]
    pub const fn noop() -> Instruction {
        0
    }

    pub const fn reg(
        self,
        rd: Address,
        rs: Address,
        rt: Address,
        re: Address,
        funct: u32,
    ) -> Result<Instruction, CreateOpError> {
        RegOp::new(self, rd, rs, rt, re, funct)
    }

    pub const fn imm(
        self,
        rd: Address,
        rs: Address,
        imm: u32,
    ) -> Result<Instruction, CreateOpError> {
        ImmOp::new(self, rd, rs, imm)
    }

    pub const fn jmp(self, addr: u32) -> Result<Instruction, CreateOpError> {
        JmpOp::new(self, addr)
    }
}

/// Returns true if the operation was a jump
pub fn eval(instruction: u32, registers: &mut Registers, stack: &mut Stack) -> bool {
    let op = match (instruction & Opcode::OP_MASK) >> Opcode::OP_OFFSET {
        // SAFETY: guarded by match pattern - Opcode variants start at 0, end at max, and are contiguous
        x @ ..=Opcode::MAX => unsafe { std::mem::transmute::<u8, Opcode>(x as u8) },
        _ => unimplemented!("reserved"),
    };
    match op {
        Opcode::Noop => { /* do nothing */ }

        // RegOps
        Opcode::Copy
        | Opcode::Not
        | Opcode::And
        | Opcode::Or
        | Opcode::Xor
        | Opcode::Eq
        | Opcode::Lt
        | Opcode::MulAddS
        | Opcode::MulAddU
        | Opcode::MulSubS
        | Opcode::MulSubU
        | Opcode::DivRem
        | Opcode::ShlL
        | Opcode::ShlA
        | Opcode::ShrL
        | Opcode::ShrA
        | Opcode::RotlL
        | Opcode::RotlA
        | Opcode::RotrL
        | Opcode::RotrA
        | Opcode::Jr
        | Opcode::Jral => {
            let (rd, rs, rt, re, funct) = (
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
                Opcode::Copy => todo!(),
                Opcode::Not => todo!(),
                Opcode::And => rs & rt,
                Opcode::Or => rs | rt,
                Opcode::Xor => rs ^ rt,
                Opcode::Eq => (rs == rt).into(),
                Opcode::Lt => (rs < rt).into(),
                Opcode::MulAddS => {
                    let re = registers[re];
                    (rs.cast_signed() * rt.cast_signed() + re.cast_signed()).cast_unsigned()
                }
                Opcode::MulAddU => rs * rt + registers[re],
                Opcode::MulSubS => {
                    let re = registers[re];
                    (rs.cast_signed() * rt.cast_signed() - re.cast_signed()).cast_unsigned()
                }
                Opcode::MulSubU => rs * rt - registers[re],
                Opcode::DivRem => {
                    let [rd, re] = registers
                        .get_disjoint_mut([rd, re])
                        .expect("analyzer should deny register aliasing in this operation");
                    (*rd, *re) = (rs / rt, rs % rt);
                    return false;
                }
                Opcode::ShlL => rs << rt,
                Opcode::ShlA => (rs.cast_signed() << rt).cast_unsigned(),
                Opcode::ShrL => rs >> rt,
                Opcode::ShrA => (rs.cast_signed() >> rt).cast_unsigned(),
                Opcode::RotlL => rs.rotate_left(rt as u32),
                Opcode::RotlA => rs.cast_signed().rotate_left(rt as u32).cast_unsigned(),
                Opcode::RotrL => rs.rotate_right(rt as u32),
                Opcode::RotrA => rs.cast_signed().rotate_right(rt as u32).cast_unsigned(),

                Opcode::Jr => {
                    todo!();
                    return true;
                }
                Opcode::Jral => {
                    todo!();
                    return true;
                }

                _ => unreachable!("op ({op:?}) is immutable and was one of these before"),
            };
        }

        // ImmOps
        Opcode::AndI
        | Opcode::OrI
        | Opcode::XorI
        | Opcode::LtI
        | Opcode::AddSI
        | Opcode::AddUI
        | Opcode::SubSI
        | Opcode::SubUI
        | Opcode::Lw
        | Opcode::Sw
        | Opcode::LuI
        | Opcode::Beq
        | Opcode::Bez
        | Opcode::Bne
        | Opcode::Bnz => {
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
                Opcode::AndI => rs & imm,
                Opcode::OrI => rs | imm,
                Opcode::XorI => rs ^ imm,
                Opcode::LtI => (rs < imm).into(),
                Opcode::AddSI => (rs.cast_signed() + (imm).cast_signed()).cast_unsigned(),
                Opcode::AddUI => rs + imm,
                Opcode::SubSI => (rs.cast_signed() - (imm).cast_signed()).cast_unsigned(),
                Opcode::SubUI => rs - imm,

                Opcode::Lw => todo!(),
                Opcode::Sw => todo!(),
                Opcode::LuI => todo!(),

                Opcode::Beq => {
                    let rt = registers[rd];
                    let should_jump = rs == rt;
                    if should_jump {
                        registers[Address::Pc] =
                            registers[Address::Pc] & IMM_UPPER_MASK as usize | imm;
                    }
                    return should_jump;
                }
                Opcode::Bez => {
                    let should_jump = rs == 0;
                    if should_jump {
                        registers[Address::Pc] =
                            registers[Address::Pc] & IMM_UPPER_MASK as usize | imm;
                    }
                    return should_jump;
                }
                Opcode::Bne => {
                    let rt = registers[rd];
                    let should_jump = rs != rt;
                    if should_jump {
                        registers[Address::Pc] =
                            registers[Address::Pc] & IMM_UPPER_MASK as usize | imm;
                    }
                    return should_jump;
                }
                Opcode::Bnz => {
                    let should_jump = rs != 0;
                    if should_jump {
                        registers[Address::Pc] =
                            registers[Address::Pc] & IMM_UPPER_MASK as usize | imm;
                    }
                    return should_jump;
                }

                _ => unreachable!("op ({op:?}) is immutable and was one of these before"),
            };
        }

        // JmpOps
        Opcode::Jmp | Opcode::Jal => {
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
                Opcode::Jmp => addr as usize,
                Opcode::Jal => {
                    registers[Address::Ra] = registers[Address::Pc] + 1;
                    addr as usize
                }

                _ => unreachable!("op ({op:?}) is immutable and was one of these before"),
            };
            return true;
        }
    }
    false
}
