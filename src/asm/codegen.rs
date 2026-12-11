use crate::{
    asm::{self, repr::Instruction},
    exec::mir,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum CodegenError {}

impl std::fmt::Display for CodegenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            _ => todo!(),
        }
    }
}

impl std::error::Error for CodegenError {}

pub fn generate(prgm: &mir::Program) -> Result<asm::Program, CodegenError> {
    let mut strpool = Vec::new();
    let mut code = Vec::new();
    prgm.generate(&mut strpool, &mut code)
        .map(|()| asm::Program { strpool, code })
}

trait GenBytecode {
    fn generate<T, U>(&self, strpool: &mut T, code: &mut U) -> Result<(), CodegenError>
    where
        T: ?Sized + std::io::Write,
        U: ?Sized + Extend<Instruction>;
}

impl GenBytecode for mir::Program {
    fn generate<T, U>(&self, strpool: &mut T, code: &mut U) -> Result<(), CodegenError>
    where
        T: ?Sized + std::io::Write,
        U: ?Sized + Extend<Instruction>,
    {
        let Self { funs, stmts } = self;
        for (id, fun) in funs {
            fun.generate(strpool, code)?;
        }
        for stmt in stmts {
            stmt.generate(strpool, code)?;
        }
        Ok(())
    }
}

impl GenBytecode for mir::Func {
    fn generate<T, U>(&self, strpool: &mut T, code: &mut U) -> Result<(), CodegenError>
    where
        T: ?Sized + std::io::Write,
        U: ?Sized + Extend<Instruction>,
    {
        let Self {
            #[cfg(feature = "runtime_fun_names")]
            name,

            params,
            body,
        } = self;
        // TODO: params
        body.generate(strpool, code)
    }
}

impl GenBytecode for mir::Block {
    fn generate<T, U>(&self, strpool: &mut T, code: &mut U) -> Result<(), CodegenError>
    where
        T: ?Sized + std::io::Write,
        U: ?Sized + Extend<Instruction>,
    {
        let Self { stmts, out } = self;
        for stmt in stmts {
            stmt.generate(strpool, code)?;
        }
        // TODO: assign out to something
        if let Some(out) = out {
            out.generate(strpool, code)?;
        }
        Ok(())
    }
}

impl GenBytecode for mir::Stmt {
    fn generate<T, U>(&self, strpool: &mut T, code: &mut U) -> Result<(), CodegenError>
    where
        T: ?Sized + std::io::Write,
        U: ?Sized + Extend<Instruction>,
    {
        match self {
            mir::Stmt::Expr(x) => x.generate(strpool, code),
            mir::Stmt::Loop(x) => x.generate(strpool, code),
            mir::Stmt::Dfer(x) => x.generate(strpool, code),
            mir::Stmt::Branch(x) => x.generate(strpool, code),
            mir::Stmt::Give(x) => x.generate(strpool, code),
            mir::Stmt::Fail(x) => x.generate(strpool, code),
            mir::Stmt::Skip(x) => x.generate(strpool, code),
            mir::Stmt::Done(x) => x.generate(strpool, code),
        }
    }
}

impl GenBytecode for mir::Expr {
    fn generate<T, U>(&self, strpool: &mut T, code: &mut U) -> Result<(), CodegenError>
    where
        T: ?Sized + std::io::Write,
        U: ?Sized + Extend<Instruction>,
    {
        match self {
            mir::Expr::Literal(x) => todo!(),
            mir::Expr::Access(x) => todo!(),
            mir::Expr::Operation(x) => x.generate(strpool, code),
            mir::Expr::Block(x) => x.generate(strpool, code),
        }
    }
}

impl GenBytecode for mir::Loop {
    fn generate<T, U>(&self, strpool: &mut T, code: &mut U) -> Result<(), CodegenError>
    where
        T: ?Sized + std::io::Write,
        U: ?Sized + Extend<Instruction>,
    {
        let Self { label, block } = self;
        // TODO: use the label
        block.generate(strpool, code)
    }
}

impl GenBytecode for mir::Operation {
    fn generate<T, U>(&self, strpool: &mut T, code: &mut U) -> Result<(), CodegenError>
    where
        T: ?Sized + std::io::Write,
        U: ?Sized + Extend<Instruction>,
    {
        let Self { what, args } = self;
        for arg in args {
            // TODO: assign args to argument registers or write them to the stack
            arg.generate(strpool, code)?;
        }
        match what {
            mir::Callable::Builtin(x) => todo!(),
            mir::Callable::UserDefined(x) => todo!(),
        }
    }
}

impl GenBytecode for mir::BlockExpr {
    fn generate<T, U>(&self, strpool: &mut T, code: &mut U) -> Result<(), CodegenError>
    where
        T: ?Sized + std::io::Write,
        U: ?Sized + Extend<Instruction>,
    {
        match self {
            mir::BlockExpr::Loop(x) => x.generate(strpool, code),
            mir::BlockExpr::Branch(x) => x.generate(strpool, code),
            mir::BlockExpr::Block(x) => x.generate(strpool, code),
        }
    }
}

impl GenBytecode for mir::Branch {
    fn generate<T, U>(&self, strpool: &mut T, code: &mut U) -> Result<(), CodegenError>
    where
        T: ?Sized + std::io::Write,
        U: ?Sized + Extend<Instruction>,
    {
        match self {
            mir::Branch::Cases(x) => x.generate(strpool, code),
            mir::Branch::Table(x) => x.generate(strpool, code),
        }
    }
}

impl GenBytecode for mir::Cases {
    fn generate<T, U>(&self, strpool: &mut T, code: &mut U) -> Result<(), CodegenError>
    where
        T: ?Sized + std::io::Write,
        U: ?Sized + Extend<Instruction>,
    {
        let Self { cases } = self;
        todo!()
    }
}

impl GenBytecode for mir::JumpTable {
    fn generate<T, U>(&self, strpool: &mut T, code: &mut U) -> Result<(), CodegenError>
    where
        T: ?Sized + std::io::Write,
        U: ?Sized + Extend<Instruction>,
    {
        let Self {
            expr,
            transformer,
            remap,
            default_var,
            thens,
        } = self;
        // TODO: write output to a temporary
        self.expr.generate(strpool, code)?;
        todo!()
    }
}

impl GenBytecode for mir::Dfer {
    fn generate<T, U>(&self, strpool: &mut T, code: &mut U) -> Result<(), CodegenError>
    where
        T: ?Sized + std::io::Write,
        U: ?Sized + Extend<Instruction>,
    {
        let Self {
            ret_param,
            do_first,
            on_pop,
        } = self;
        // TODO: insert code block that can be jumped to
        do_first.generate(strpool, code)?;
        // TODO: write output to ret_param
        on_pop.generate(strpool, code)?;
        todo!()
    }
}

impl GenBytecode for mir::Give {
    fn generate<T, U>(&self, strpool: &mut T, code: &mut U) -> Result<(), CodegenError>
    where
        T: ?Sized + std::io::Write,
        U: ?Sized + Extend<Instruction>,
    {
        let Self { value } = self;
        // TODO: assign value to return
        value.generate(strpool, code)?;
        // TODO: jump to dfer block and return
        todo!()
    }
}

impl GenBytecode for mir::Fail {
    fn generate<T, U>(&self, strpool: &mut T, code: &mut U) -> Result<(), CodegenError>
    where
        T: ?Sized + std::io::Write,
        U: ?Sized + Extend<Instruction>,
    {
        let Self { src, value } = self;
        // TODO: assign value to something
        value.generate(strpool, code)?;
        // TODO: jump to dfer block and return
        todo!()
    }
}

impl GenBytecode for mir::Done {
    fn generate<T, U>(&self, strpool: &mut T, code: &mut U) -> Result<(), CodegenError>
    where
        T: ?Sized + std::io::Write,
        U: ?Sized + Extend<Instruction>,
    {
        let Self { label, value } = self;
        // TODO: assign value to something
        value.generate(strpool, code)?;
        // TODO: jump to dfer block and break
        todo!()
    }
}

impl GenBytecode for mir::Skip {
    fn generate<T, U>(&self, strpool: &mut T, code: &mut U) -> Result<(), CodegenError>
    where
        T: ?Sized + std::io::Write,
        U: ?Sized + Extend<Instruction>,
    {
        let Self { label } = self;
        // TODO: jump to dfer block and continue
        todo!()
    }
}
