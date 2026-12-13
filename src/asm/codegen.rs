use crate::{
    asm::{
        self,
        repr::{Instruction, fsize_to_bits},
    },
    exec::{Value, mir},
};
use std::range::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CodegenError {
    StringPushFailed,
}

impl std::fmt::Display for CodegenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::StringPushFailed => write!(f, "failed to insert content into string pool"),
        }
    }
}

impl std::error::Error for CodegenError {}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
struct StrPool(Vec<u8>);

impl StrPool {
    pub const fn new() -> Self {
        Self(Vec::new())
    }
}

impl StrPool {
    fn push(&mut self, s: &[u8]) -> Option<Range<usize>> {
        // greedy; consider making more optimal
        let start;
        if let Some(x) = self.0.windows(s.len()).position(|x| x == s) {
            start = x;
        } else {
            self.0.try_reserve(s.len()).ok()?;
            start = self.0.len();
            self.0.extend_from_slice(s);
        }
        let range = Range {
            start,
            end: start.checked_add(s.len())?,
        };
        debug_assert_eq!(self.0.get(range), Some(s), "invalid range");
        Some(range)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum BytecodeValue {
    Immediate(u32),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
struct BytecodeChunk {
    pub output: Option<BytecodeValue>,
    pub code: Vec<Instruction>,
}

pub fn generate(prgm: &mir::Program) -> Result<asm::Program, CodegenError> {
    let mut strpool = StrPool::new();
    prgm.generate(&mut strpool).map(|x| asm::Program {
        strpool: strpool.0,
        code: x.code,
    })
}

trait GenBytecode {
    fn generate(&self, strpool: &mut StrPool) -> Result<BytecodeChunk, CodegenError>;
}

impl GenBytecode for mir::Program {
    fn generate(&self, strpool: &mut StrPool) -> Result<BytecodeChunk, CodegenError> {
        let Self { funs, stmts } = self;
        for (id, fun) in funs {
            fun.generate(strpool)?;
        }
        for stmt in stmts {
            stmt.generate(strpool)?;
        }
        Ok(todo!())
    }
}

impl GenBytecode for mir::Func {
    fn generate(&self, strpool: &mut StrPool) -> Result<BytecodeChunk, CodegenError> {
        let Self {
            #[cfg(feature = "runtime_fun_names")]
            name,

            params,
            body,
        } = self;
        // TODO: params
        body.generate(strpool)
    }
}

impl GenBytecode for mir::Block {
    fn generate(&self, strpool: &mut StrPool) -> Result<BytecodeChunk, CodegenError> {
        let Self { stmts, out } = self;
        for stmt in stmts {
            stmt.generate(strpool)?;
        }
        // TODO: assign out to something
        if let Some(out) = out {
            out.generate(strpool)?;
        }
        Ok(todo!())
    }
}

impl GenBytecode for mir::Stmt {
    fn generate(&self, strpool: &mut StrPool) -> Result<BytecodeChunk, CodegenError> {
        match self {
            mir::Stmt::Expr(x) => x.generate(strpool),
            mir::Stmt::Loop(x) => x.generate(strpool),
            mir::Stmt::Dfer(x) => x.generate(strpool),
            mir::Stmt::Branch(x) => x.generate(strpool),
            mir::Stmt::Give(x) => x.generate(strpool),
            mir::Stmt::Fail(x) => x.generate(strpool),
            mir::Stmt::Skip(x) => x.generate(strpool),
            mir::Stmt::Done(x) => x.generate(strpool),
        }
    }
}

impl GenBytecode for mir::Expr {
    fn generate(&self, strpool: &mut StrPool) -> Result<BytecodeChunk, CodegenError> {
        match self {
            mir::Expr::Literal(x) => match x {
                Value::Fail(_) | Value::Var(_) | Value::View(_) => {
                    unreachable!("not a constructable literal")
                }

                Value::None => todo!(), // TBD: how is None represented at runtime?

                Value::Bool(_)
                | Value::Byte(_)
                | Value::Uint(_)
                | Value::Sint(_)
                | Value::Flpt(_)
                | Value::Char(_) => Ok(BytecodeChunk {
                    output: Some(BytecodeValue::Immediate('infallible: {
                        match *x {
                            Value::Bool(x) => break 'infallible u32::from(x),
                            Value::Byte(x) => break 'infallible u32::from(x),
                            Value::Char(x) => break 'infallible x.to_u32(),
                            Value::Uint(x) => x,
                            Value::Sint(x) => x.cast_unsigned(),
                            Value::Flpt(x) => fsize_to_bits(x),
                            _ => unreachable!(),
                        }
                        .try_into()
                        .map_err(|_| -> CodegenError { todo!() })?
                    })),
                    code: Vec::new(),
                }),

                Value::Text(s) => {
                    // TODO: insert into string pool and then reference... somehow
                    todo!()
                }
                Value::Func(_) => todo!(),
            },
            mir::Expr::Access(_) => todo!(),
            mir::Expr::Operation(x) => x.generate(strpool),
            mir::Expr::Block(x) => x.generate(strpool),
        }
    }
}

impl GenBytecode for mir::Loop {
    fn generate(&self, strpool: &mut StrPool) -> Result<BytecodeChunk, CodegenError> {
        let Self { label, block } = self;
        // TODO: use the label
        block.generate(strpool)
    }
}

impl GenBytecode for mir::Operation {
    fn generate(&self, strpool: &mut StrPool) -> Result<BytecodeChunk, CodegenError> {
        let Self { what, args } = self;
        for arg in args {
            // TODO: assign args to argument registers or write them to the stack
            arg.generate(strpool)?;
        }
        match what {
            mir::Callable::Builtin(x) => todo!(),
            mir::Callable::UserDefined(x) => todo!(),
        }
    }
}

impl GenBytecode for mir::BlockExpr {
    fn generate(&self, strpool: &mut StrPool) -> Result<BytecodeChunk, CodegenError> {
        match self {
            mir::BlockExpr::Loop(x) => x.generate(strpool),
            mir::BlockExpr::Branch(x) => x.generate(strpool),
            mir::BlockExpr::Block(x) => x.generate(strpool),
        }
    }
}

impl GenBytecode for mir::Branch {
    fn generate(&self, strpool: &mut StrPool) -> Result<BytecodeChunk, CodegenError> {
        match self {
            mir::Branch::Cases(x) => x.generate(strpool),
            mir::Branch::Table(x) => x.generate(strpool),
        }
    }
}

impl GenBytecode for mir::Cases {
    fn generate(&self, strpool: &mut StrPool) -> Result<BytecodeChunk, CodegenError> {
        let Self { cases } = self;
        for case in cases {
            case.generate(strpool)?;
        }
        Ok(todo!())
    }
}

impl GenBytecode for mir::Case {
    fn generate(&self, strpool: &mut StrPool) -> Result<BytecodeChunk, CodegenError> {
        let Self { pred, then } = self;
        pred.generate(strpool)?;
        // TODO: make this conditional
        then.generate(strpool)
    }
}

impl GenBytecode for mir::JumpTable {
    fn generate(&self, strpool: &mut StrPool) -> Result<BytecodeChunk, CodegenError> {
        let Self {
            expr,
            transformer,
            remap,
            default_param: default_var,
            thens,
        } = self;
        // TODO: write output to a temporary
        self.expr.generate(strpool)?;
        todo!()
    }
}

impl GenBytecode for mir::Dfer {
    fn generate(&self, strpool: &mut StrPool) -> Result<BytecodeChunk, CodegenError> {
        let Self {
            ret_param,
            do_first,
            on_pop,
        } = self;
        // TODO: insert code block that can be jumped to
        do_first.generate(strpool)?;
        // TODO: write output to ret_param
        on_pop.generate(strpool)?;
        todo!()
    }
}

impl GenBytecode for mir::Give {
    fn generate(&self, strpool: &mut StrPool) -> Result<BytecodeChunk, CodegenError> {
        let Self { value } = self;
        // TODO: assign value to return
        value.generate(strpool)?;
        // TODO: jump to dfer block and return
        todo!()
    }
}

impl GenBytecode for mir::Fail {
    fn generate(&self, strpool: &mut StrPool) -> Result<BytecodeChunk, CodegenError> {
        let Self { src, value } = self;
        // TODO: assign value to something
        value.generate(strpool)?;
        // TODO: jump to dfer block and return
        todo!()
    }
}

impl GenBytecode for mir::Done {
    fn generate(&self, strpool: &mut StrPool) -> Result<BytecodeChunk, CodegenError> {
        let Self { label, value } = self;
        // TODO: assign value to something
        value.generate(strpool)?;
        // TODO: jump to dfer block and break
        todo!()
    }
}

impl GenBytecode for mir::Skip {
    fn generate(&self, strpool: &mut StrPool) -> Result<BytecodeChunk, CodegenError> {
        let Self { label } = self;
        // TODO: jump to dfer block and continue
        todo!()
    }
}
