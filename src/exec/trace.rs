#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Frame {
    pub file: &'static str,
    pub line: u32,
    pub debug: String,
}

#[derive(Debug, Default)]
pub struct Tracelog {
    stack: Vec<Frame>,
}

impl std::fmt::Display for Tracelog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut f = f.debug_list();
        for Frame { file, line, debug } in &self.stack {
            f.entry_with(|f| write!(f, "{file}:{line} {debug}"));
        }
        f.finish()
    }
}

impl Tracelog {
    pub fn push(&mut self, item: Frame) {
        self.stack.push(item);
    }

    pub fn pop(&mut self) {
        self.stack.pop();
    }
}

/// Pushes to the tracelog; remember to pop!
macro_rules! log {
    ($trace:expr, $($arg:tt)+) => {
        $trace.push($crate::exec::trace::Frame {
            file: file!(),
            line: line!(),
            debug: format_args!($($arg)+),
        });
    };
}
// pub(crate) use log;
