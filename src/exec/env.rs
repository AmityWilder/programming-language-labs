#[cfg(feature = "stack_frame_track")]
use crate::exec::FunId;
use crate::exec::{EnvId, EnvOffset, Value};
use std::range::Range;

// TODO: push down automata

mod heap;
mod stack;

const HEAP_FLAG: usize = 1 << (usize::BITS - 1);
const DATA_MASK: usize = !HEAP_FLAG;

/// Runtime environment
#[derive(Debug)]
pub struct Environment {
    stack: stack::Stack,
    heap: heap::Heap,
}

impl Environment {
    pub const fn new() -> Self {
        Self {
            stack: stack::Stack::new(),
            heap: heap::Heap::new(),
        }
    }

    /// Returns [`None`] on stack overflow
    pub fn rel_to_abs(&self, rel: EnvOffset) -> Option<EnvId> {
        let sp = self.stack.ptr;
        if let Some(id) = sp.checked_add(rel.0) {
            let id = EnvId(id);
            if cfg!(feature = "debug_var_offsets") {
                print!("{rel:?} + sp={sp:#X} -> {id:?} (");
                if let Some(val) = self.get(id) {
                    print!("{val:?}");
                } else {
                    print!("uninitialized");
                }
                println!(")");
            }
            Some(id)
        } else {
            None
        }
    }

    pub fn debug_stack(&self) {
        println!("stack: {:#?}", self.stack);
    }

    pub fn debug_heap(&self) {
        println!("heap: {:#?}", self.heap);
    }

    fn stack(&self) -> impl DoubleEndedIterator<Item = &Value> + ExactSizeIterator + Clone {
        self.stack.data.iter()
    }

    fn stack_mut(&mut self) -> impl DoubleEndedIterator<Item = &mut Value> + ExactSizeIterator {
        self.stack.data.iter_mut()
    }

    fn heap(&self) -> impl DoubleEndedIterator<Item = &Value> + ExactSizeIterator + Clone {
        self.heap.data.iter()
    }

    fn heap_mut(&mut self) -> impl DoubleEndedIterator<Item = &mut Value> + ExactSizeIterator {
        self.heap.data.iter_mut()
    }

    /// Pushes a new stack frame that will pop when the closure returns
    pub fn with_frame<R, F>(&mut self, #[cfg(feature = "stack_frame_track")] id: FunId, f: F) -> R
    where
        F: FnOnce(&mut Self) -> R,
    {
        // ------ push stack frame ------

        let old_sp = self.stack.ptr;
        let old_stack_len = self.stack.data.len();
        self.stack.ptr = old_stack_len;

        #[cfg(feature = "stack_frame_track")]
        self.stack.call_stack.push((id, self.stack.ptr));

        #[cfg(all(debug_assertions, false))]
        println!(
            "pushing stack pointer: {old_sp:#X} -> {:#X}",
            self.stack.ptr
        );

        // ------ execute frame ------

        let res = f(self);
        debug_assert!(
            old_stack_len <= self.stack.ptr,
            "frame stack push/pop should be balanced"
        );

        // ------ pop stack frame ------

        let stack_len = self.stack.data.len();
        assert!(
            self.stack.ptr <= stack_len,
            "sp should be a position in the stack"
        );
        self.stack.data.truncate(old_stack_len);
        #[cfg(all(debug_assertions, false))]
        println!(
            "popping stack pointer: {:#X} -> {old_sp:#X}",
            self.stack.ptr
        );
        self.stack.ptr = old_sp;

        #[cfg(feature = "stack_frame_track")]
        self.stack.call_stack.pop();

        // ------ frame output ------

        res
    }

    /// Create a new variable and assign it with the value
    pub fn assign(&mut self, id: EnvId, value: Value) {
        #[cfg(all(debug_assertions, false))]
        println!("assigning {id:?} with {value:?}\n env: {self:#?}");
        if let Some(var) = self.get_mut(id) {
            // reassign
            #[cfg(all(debug_assertions, false))]
            println!("reassigning");
            *var = value;
        } else {
            // create new
            #[cfg(all(debug_assertions, false))]
            println!("inserting");
            let id = id.0;
            let idx = id & DATA_MASK;
            if (id & HEAP_FLAG) == 0 {
                // stack
                debug_assert!(
                    idx >= self.stack.data.len(),
                    "already tried to get_mut, so idx must not be within the heap"
                );
                self.stack.data.resize_with(idx, Value::default);
                self.stack.data.push(value);
            } else {
                // heap
                debug_assert!(
                    idx >= self.heap.data.len(),
                    "already tried to get_mut, so idx must not be within the heap"
                );
                self.heap.data.resize_with(idx, Value::default);
                self.heap.data.push(value);
            }
        }
        #[cfg(all(debug_assertions, false))]
        println!(" env: {self:#?}");
    }

    pub fn alloc(&mut self, size: usize) -> Range<EnvId> {
        let Range { start, end } = self.heap.alloc(size);
        Range {
            start: EnvId(start | HEAP_FLAG),
            end: EnvId(end | HEAP_FLAG),
        }
    }

    pub fn realloc(&mut self, block: Range<EnvId>, new_size: usize) -> Range<EnvId> {
        let Range { start, end } = block;
        debug_assert!((start.0 & HEAP_FLAG) != 0, "should not free stack memory");
        debug_assert!((end.0 & HEAP_FLAG) != 0, "should not free stack memory");
        let block = Range {
            start: start.0 & DATA_MASK,
            end: end.0 & DATA_MASK,
        };
        let Range { start, end } = self.heap.realloc(block, new_size);
        Range {
            start: EnvId(start | HEAP_FLAG),
            end: EnvId(end | HEAP_FLAG),
        }
    }

    pub fn shrink(&mut self, block: Range<EnvId>, new_size: usize) -> Range<EnvId> {
        let Range { start, end } = block;
        debug_assert!((start.0 & HEAP_FLAG) != 0, "should not free stack memory");
        debug_assert!((end.0 & HEAP_FLAG) != 0, "should not free stack memory");
        let block = Range {
            start: start.0 & DATA_MASK,
            end: end.0 & DATA_MASK,
        };
        let Range { start, end } = self.heap.shrink(block, new_size);
        Range {
            start: EnvId(start | HEAP_FLAG),
            end: EnvId(end | HEAP_FLAG),
        }
    }

    pub fn grow(&mut self, block: Range<EnvId>, additional: usize) -> Range<EnvId> {
        let Range { start, end } = block;
        debug_assert!((start.0 & HEAP_FLAG) != 0, "should not free stack memory");
        debug_assert!((end.0 & HEAP_FLAG) != 0, "should not free stack memory");
        let block = Range {
            start: start.0 & DATA_MASK,
            end: end.0 & DATA_MASK,
        };
        let Range { start, end } = self.heap.grow(block, additional);
        Range {
            start: EnvId(start | HEAP_FLAG),
            end: EnvId(end | HEAP_FLAG),
        }
    }

    pub fn dealloc(&mut self, block: Range<EnvId>) {
        let Range { start, end } = block;
        debug_assert!((start.0 & HEAP_FLAG) != 0, "should not free stack memory");
        debug_assert!((end.0 & HEAP_FLAG) != 0, "should not free stack memory");
        let block = Range {
            start: start.0 & DATA_MASK,
            end: end.0 & DATA_MASK,
        };
        self.heap.dealloc(block);
    }

    pub fn get(&self, id: EnvId) -> Option<&Value> {
        let id = id.0;
        let idx = id & DATA_MASK;
        if (id & HEAP_FLAG) == 0 {
            // stack
            self.stack().nth(idx)
        } else {
            // heap
            self.heap().nth(idx)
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
            self.heap_mut().nth(idx)
        }
    }

    /// Recursively dereferences until a non-[`Value::Var`] is found.
    ///
    /// If an ID is invalid, returns the invalid ID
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
    pub fn get_read(&mut self, value: Value) -> Result<Value, EnvId> {
        if matches!(value, Value::Var(_)) {
            self.get_deref(&value).cloned()
        } else {
            Ok(value)
        }
    }
}
