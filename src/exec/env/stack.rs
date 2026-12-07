#[cfg(feature = "stack_frame_track")]
use crate::exec::FunId;
use crate::exec::{EnvId, Value};

pub struct Stack {
    pub data: Vec<Value>,
    pub ptr: usize,

    #[cfg(feature = "stack_frame_track")]
    /// The `sp` stored by different stack frames
    pub call_stack: Vec<(FunId, usize)>,
}

impl std::fmt::Debug for Stack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut f = f.debug_map();
        #[cfg(feature = "stack_frame_track")]
        let mut frames = self.call_stack.iter().copied().peekable();
        for (i, x) in self.data.iter().enumerate() {
            #[cfg(feature = "stack_frame_track")]
            if let Some((fun, sp)) = frames.next_if(|(_, sp)| *sp == i) {
                f.key_with(|f| write!(f, "sp={sp:#X}"));
                f.value_with(|f| write!(f, "--- {fun:?} ---"));
            }
            f.entry(&EnvId::new_unchecked(i, false), x);
        }
        f.finish()
    }
}

impl Stack {
    pub const fn new() -> Self {
        Self {
            data: Vec::new(),
            ptr: 0,

            #[cfg(feature = "stack_frame_track")]
            call_stack: Vec::new(),
        }
    }
}
