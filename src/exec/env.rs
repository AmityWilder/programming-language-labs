use crate::exec::{EnvId, Value};
use std::collections::VecDeque;

// TODO: push down automata

const HEAP_FLAG: usize = 1 << (usize::BITS - 1);
const DATA_MASK: usize = !HEAP_FLAG;

/// Runtime environment
pub struct Environment {
    /// Heap is at the front (backward), stack is at the back (forward)
    memory: VecDeque<Value>,
    stack_len: usize,
    heap_len: usize,
    sp: usize,
}

impl std::fmt::Debug for Environment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Environment")
            .field("memory", &self.memory)
            .field("stack_len", &self.stack_len)
            .field_with("stack", |f| {
                f.debug_map()
                    .entries(self.stack().enumerate().map(|(i, x)| (EnvId(i), x)))
                    .finish()
            })
            .field("heap_len", &self.heap_len)
            .field_with("heap", |f| {
                f.debug_map()
                    .entries(
                        self.heap()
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
        let len = self.memory.len();
        let stack_len = self.stack_len;
        debug_assert!(stack_len <= len, "stack should be a subset of memory");
        #[expect(clippy::arithmetic_side_effects, reason = "see assertion")]
        let start = len - stack_len;
        self.memory.range(start..)
    }

    fn stack_mut(&mut self) -> impl DoubleEndedIterator<Item = &mut Value> + ExactSizeIterator {
        let len = self.memory.len();
        let stack_len = self.stack_len;
        debug_assert!(stack_len <= len, "stack should be a subset of memory");
        #[expect(clippy::arithmetic_side_effects, reason = "see assertion")]
        let start = len - stack_len;
        self.memory.range_mut(start..)
    }

    fn heap(&self) -> impl DoubleEndedIterator<Item = &Value> + ExactSizeIterator + Clone {
        let heap_len = self.heap_len;
        debug_assert!(
            heap_len <= self.memory.len(),
            "heap should be a subset of memory"
        );
        self.memory.range(..heap_len).rev()
    }

    fn heap_mut(&mut self) -> impl DoubleEndedIterator<Item = &mut Value> + ExactSizeIterator {
        let heap_len = self.heap_len;
        debug_assert!(
            heap_len <= self.memory.len(),
            "heap should be a subset of memory"
        );
        self.memory.range_mut(..heap_len).rev()
    }

    /// Store the current position of the stack, so that a function can remember where to rewind to when it ends
    pub const fn stack_ptr(&mut self) -> usize {
        self.sp = self.stack_len;
        self.sp
    }

    /// Pop all variables off the stack until only IDs lower than `end` remain
    pub fn pop_stack_to(&mut self, end: usize) {
        debug_assert!(end <= self.sp, "should not pop forward");
        let stack_len = self.stack_len;
        let heap_len = self.heap_len;
        assert!(self.sp <= stack_len, "sp should be a position in the stack");
        self.memory.truncate_to_range(..heap_len + end);
        self.stack_len = end;
        self.sp = end;
    }

    pub fn assign(&mut self, id: EnvId, value: Value) {
        _ = self.assign_mut(id, value);
    }

    /// Create a new variable and assign it with the value
    #[must_use = "use `Environment::assign` if not using the return"]
    pub fn assign_mut(&mut self, id: EnvId, value: Value) -> &mut Value {
        if let Some(var) = self.get_mut(id) {
            // reassign
            *var = value;
            var
        } else {
            let id = id.0;
            let idx = id & DATA_MASK;
            if (id & HEAP_FLAG) == 0 {
                // stack
                debug_assert!(
                    idx >= self.stack_len,
                    "already tried to get_mut, so idx must not be within the heap"
                );
                self.stack_len = idx.checked_add(1).expect("cannot grow stack");
                self.memory.resize_with(idx, Value::default);
                self.memory.push_back_mut(value)
            } else {
                // heap
                debug_assert!(
                    idx >= self.heap_len,
                    "already tried to get_mut, so idx must not be within the heap"
                );
                self.heap_len = idx.checked_add(1).expect("cannot grow heap");
                #[expect(clippy::arithmetic_side_effects, reason = "see assertion")]
                let additional = idx - self.heap_len;
                // no `resize_front` :c
                self.memory
                    .extend_front(std::iter::repeat_n(Value::default(), additional));
                self.memory.push_back_mut(value)
            }
        }
    }

    pub fn get(&self, id: EnvId) -> Option<&Value> {
        let id = id.0;
        let idx = id & DATA_MASK;
        if (id & HEAP_FLAG) == 0 {
            // stack
            self.stack().nth(idx)
        } else {
            // heap
            let mut heap = self.heap();
            let heap_len = heap.len();
            heap.nth(heap_len.checked_sub(idx)?)
        }
    }

    pub fn get_mut(&mut self, id: EnvId) -> Option<&mut Value> {
        let id = id.0;
        let idx = id & DATA_MASK;
        if (id & HEAP_FLAG) == 0 {
            // stack
            self.stack_mut().nth(idx)
        } else {
            // heap
            let mut heap = self.heap_mut();
            let heap_len = heap.len();
            heap.nth(heap_len.checked_sub(idx)?)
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
