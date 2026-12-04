use crate::exec::{EnvId, Value};
use std::collections::VecDeque;

// TODO: push down automata

const HEAP_FLAG: usize = 1 << (usize::BITS - 1);
const DATA_MASK: usize = !HEAP_FLAG;

/// Runtime environment
pub struct Environment {
    memory: VecDeque<Value>,
    stack_len: usize,
    heap_len: usize,
    sp: usize,
}

impl std::fmt::Debug for Environment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Environment")
            .field_with("stack", |f| {
                f.debug_map()
                    .entries(self.stack().iter().enumerate().map(|(i, x)| (EnvId(i), x)))
                    .finish()
            })
            .field_with("heap", |f| {
                f.debug_map()
                    .entries(
                        self.heap()
                            .iter()
                            .rev()
                            .enumerate()
                            .map(|(i, x)| (EnvId(HEAP_FLAG | i), x)),
                    )
                    .finish()
            })
            .field("sp", &self.sp)
            .finish()
    }
}

impl Environment {
    pub const fn new() -> Self {
        Self {
            memory: VecDeque::new(),
            stack_len: 0,
            heap_len: 0,
            sp: 0,
        }
    }

    fn stack(&self) -> impl DoubleEndedIterator<Item = &Value> + ExactSizeIterator + Clone {
        let memory_len = self.memory.len();
        let stack_len = self.stack_len;
        debug_assert!(
            stack_len.checked_add(self.heap_len).expect(
                "stack_len + heap_len should be at most memory.len(), and thus fit in usize"
            ) <= memory_len
        );
        debug_assert!((stack_len & HEAP_FLAG) == 0, "heap overrun");
        assert!(stack_len <= memory_len);
        // SAFETY: `stack_len` is defined as the number of valid elements at the start of `memory`
        unsafe { self.memory[..stack_len].assume_init_ref() }
    }

    fn stack_mut(&mut self) -> &mut [Value] {
        let memory_len = self.memory.len();
        let stack_len = self.stack_len;
        debug_assert!(
            stack_len.checked_add(self.heap_len).expect(
                "stack_len + heap_len should be at most memory.len(), and thus fit in usize"
            ) <= memory_len
        );
        debug_assert!((stack_len & HEAP_FLAG) == 0, "heap overrun");
        assert!(stack_len <= memory_len);
        // SAFETY: `stack_len` is defined as the number of valid elements at the start of `memory`
        unsafe { self.memory.as_slices()[..stack_len].assume_init_mut() }
    }

    fn heap(&self) -> &[Value] {
        let memory_len = self.memory.len();
        let heap_len = self.heap_len;
        debug_assert!((heap_len & HEAP_FLAG) == 0, "heap overrun");
        assert!(heap_len <= memory_len);
        // SAFETY: `heap_len` is defined as the number of valid elements at the end of `memory`
        unsafe { self.memory[memory_len - heap_len..].assume_init_ref() }
    }

    fn heap_mut(&mut self) -> &mut [Value] {
        let memory_len = self.memory.len();
        let heap_len = self.heap_len;
        debug_assert!((heap_len & HEAP_FLAG) == 0, "heap overrun");
        assert!(heap_len <= memory_len);
        // SAFETY: `heap_len` is defined as the number of valid elements at the end of `memory`
        unsafe { self.memory[memory_len - heap_len..].assume_init_mut() }
    }

    /// Store the current position of the stack, so that a function can remember where to rewind to when it ends
    pub const fn stack_ptr(&mut self) -> usize {
        self.sp = self.stack_len;
        self.sp
    }

    /// Pop all variables off the stack until only IDs lower than `end` remain
    pub fn pop_stack_to(&mut self, end: usize) {
        debug_assert!(end <= self.sp);
        let stack_len = self.stack_len;
        assert!(end <= stack_len);
        unsafe { self.memory[end..stack_len].assume_init_drop() };
        self.stack_len = end;
        self.sp = end;
    }

    /// Create a new variable and assign it with the value
    pub fn insert(&mut self, id: EnvId, value: Value) -> &mut Value {
        if let Some(var) = self.get_mut(id) {
            // reuse
            *var = value;
            var
        } else {
            let total_len = self
                .heap_len
                .checked_add(self.stack_len)
                .expect("memory overrun");
            debug_assert!(total_len <= self.memory.len(), "heap overrun");
            if total_len == self.memory.len() {
                // need to grow
                let new_cap = self.memory.len().max(1).saturating_mul(2);
                let required_len = total_len
                    .checked_add(1)
                    .expect("cannot fit any more elements");
                assert!(new_cap >= required_len);
                self.memory.resize_with(new_cap, MaybeUninit::uninit);
                debug_assert_eq!(
                    self.memory.len(),
                    self.memory.capacity(),
                    "we want the middle to be unused, not the end"
                );
            }
            let id = id.0;
            if (id & HEAP_FLAG) == 0 {
                let stack_len = self.stack_len;
                let idx = id & DATA_MASK;
                assert!(idx <= stack_len);
                assert!(idx < self.memory.len());
                self.memory[idx];
            } else {
                let heap_len = self.heap_len;
                let heap = self.heap();
                let idx = heap.len() - (id & DATA_MASK);
                assert!(idx <= stack_len);
                heap.get(idx)
            }
        }
    }

    pub fn get(&self, id: EnvId) -> Option<&Value> {
        let id = id.0;
        if (id & HEAP_FLAG) == 0 {
            let idx = id & DATA_MASK;
            self.stack().get(idx)
        } else {
            let heap = self.heap();
            let idx = heap.len() - (id & DATA_MASK);
            heap.get(idx)
        }
    }

    pub fn get_mut(&mut self, id: EnvId) -> Option<&mut Value> {
        let id = id.0;
        if (id & HEAP_FLAG) == 0 {
            let idx = id & DATA_MASK;
            self.stack_mut().get_mut(idx)
        } else {
            let heap = self.heap_mut();
            let idx = heap.len() - (id & DATA_MASK);
            heap.get_mut(idx)
        }
    }

    /// Recursively dereferences until a non-[`Value::Var`] is found.
    ///
    /// If an ID is invalid, returns the invalid ID
    #[deprecated = "variables should not store other variables"]
    pub fn get_deref<'a>(&'a self, mut value: &'a Value) -> Result<&'a Value, EnvId> {
        #[cfg(debug_assertions)]
        let mut visited = std::collections::BTreeSet::new();

        while let &Value::Var(id) = value {
            #[cfg(debug_assertions)]
            debug_assert!(
                visited.insert(id),
                "cycle detected: visited {id:?} multiple times\n env: {self:#?}"
            );

            value = self.get(id).ok_or(id)?;
        }
        Ok(value)
    }

    /// Recursively dereferences until a non-[`Value::Var`] is found.
    ///
    /// If an ID is invalid, returns the invalid ID
    #[deprecated = "variables should not store other variables"]
    pub fn get_deref_mut(&mut self, id: EnvId) -> Result<&mut Value, EnvId> {
        #[cfg(debug_assertions)]
        let mut visited = std::collections::BTreeSet::new();

        let mut value = self.get_mut(id).ok_or(id)?;
        while let &mut Value::Var(id) = value {
            #[cfg(debug_assertions)]
            debug_assert!(
                visited.insert(id),
                "cycle detected: visited {id:?} multiple times\n env: {self:#?}"
            );

            value = self.get_mut(id).ok_or(id)?;
        }
        Ok(value)
    }

    /// Recursively dereferences until a non-[`Value::Var`] is found.
    ///
    /// If an ID is invalid, returns the invalid ID
    #[deprecated = "variables should not store other variables"]
    pub fn get_read(&mut self, value: Value) -> Result<Value, EnvId> {
        if matches!(value, Value::Var(_)) {
            self.get_deref(&value).cloned()
        } else {
            Ok(value)
        }
    }
}

/// Runtime sub-environment
pub struct Closure {
    data: Vec<Value>,
}

impl Closure {
    pub const fn new() -> Self {
        Self { data: Vec::new() }
    }
}
