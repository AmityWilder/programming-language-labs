#[cfg(feature = "stack_frame_track")]
use crate::exec::FunId;
use crate::exec::{EnvId, EnvOffset, Value};
use std::{collections::VecDeque, range::Range};

// TODO: push down automata

const HEAP_FLAG: usize = 1 << (usize::BITS - 1);
const DATA_MASK: usize = !HEAP_FLAG;

type BlockSpan = crate::src_code::span::RelSpan<usize>;

/// Runtime environment
pub struct Environment {
    /// Heap is at the front (backward), stack is at the back (forward)
    memory: VecDeque<Value>,
    /// Memory blocks on the heap that are no longer in use and may be recycled.
    /// Sorted by value and merge when continueous.
    freed: Vec<BlockSpan>,
    stack_len: usize,
    heap_len: usize,
    sp: usize,

    #[cfg(feature = "stack_frame_track")]
    /// The `sp` stored by different stack frames
    call_stack: Vec<(FunId, usize)>,
}

#[repr(transparent)]
pub struct StackDbg(Environment);

impl std::fmt::Debug for StackDbg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut f = f.debug_map();
        #[cfg(feature = "stack_frame_track")]
        let mut frames = self.0.call_stack.iter().copied().peekable();
        for (i, x) in self.0.stack().enumerate() {
            #[cfg(feature = "stack_frame_track")]
            if let Some((fun, sp)) = frames.next_if(|(_, sp)| *sp == i) {
                f.key_with(|f| write!(f, "sp={sp:#X}"));
                f.value_with(|f| write!(f, "--- {fun:?} ---"));
            }
            f.entry(&EnvId(i), x);
        }
        f.finish()
    }
}

pub struct HeapDbg(Environment);

impl std::fmt::Debug for HeapDbg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_map()
            .entries(
                self.0
                    .heap()
                    .enumerate()
                    .map(|(i, x)| (EnvId(HEAP_FLAG | i), x)),
            )
            .finish()
    }
}

impl std::fmt::Debug for Environment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut f = f.debug_struct("Environment");
        f.field("memory", &self.memory)
            .field("stack_len", &self.stack_len)
            .field("stack", self.stack_dbg())
            .field("freed", &self.freed)
            .field("heap_len", &self.heap_len)
            .field("heap", self.heap_dbg())
            .field("sp", &self.sp);
        #[cfg(feature = "stack_frame_track")]
        f.field("call_stack", &self.call_stack);
        f.finish()
    }
}

impl Environment {
    pub const fn new() -> Self {
        Self {
            memory: VecDeque::new(),
            freed: Vec::new(),
            stack_len: 0,
            heap_len: 0,
            sp: 0,

            #[cfg(feature = "stack_frame_track")]
            call_stack: Vec::new(),
        }
    }

    /// Returns [`None`] on stack overflow
    pub fn rel_to_abs(&self, rel: EnvOffset) -> Option<EnvId> {
        let sp = self.sp;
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

    fn stack(&self) -> impl DoubleEndedIterator<Item = &Value> + ExactSizeIterator + Clone {
        let len = self.memory.len();
        let stack_len = self.stack_len;
        debug_assert!(
            stack_len <= self.memory.len(),
            "stack should be a subset of memory\
            \n     stack_len: {stack_len}\
            \n memory.len(): {}\
            \n       memory: {:?}",
            self.memory.len(),
            self.memory,
        );
        #[expect(clippy::arithmetic_side_effects, reason = "see assertion")]
        let start = len - stack_len;
        self.memory.range(start..)
    }

    fn stack_mut(&mut self) -> impl DoubleEndedIterator<Item = &mut Value> + ExactSizeIterator {
        let len = self.memory.len();
        let stack_len = self.stack_len;
        debug_assert!(
            stack_len <= self.memory.len(),
            "stack should be a subset of memory\
            \n     stack_len: {stack_len}\
            \n memory.len(): {}\
            \n       memory: {:?}",
            self.memory.len(),
            self.memory,
        );
        #[expect(clippy::arithmetic_side_effects, reason = "see assertion")]
        let start = len - stack_len;
        self.memory.range_mut(start..)
    }

    fn heap(&self) -> impl DoubleEndedIterator<Item = &Value> + ExactSizeIterator + Clone {
        let heap_len = self.heap_len;
        debug_assert!(
            heap_len <= self.memory.len(),
            "heap should be a subset of memory\
            \n     heap_len: {heap_len}\
            \n memory.len(): {}\
            \n       memory: {:?}",
            self.memory.len(),
            self.memory,
        );
        self.memory.range(..heap_len).rev()
    }

    fn heap_mut(&mut self) -> impl DoubleEndedIterator<Item = &mut Value> + ExactSizeIterator {
        let heap_len = self.heap_len;
        debug_assert!(
            heap_len <= self.memory.len(),
            "heap should be a subset of memory\
            \n     heap_len: {heap_len}\
            \n memory.len(): {}\
            \n       memory: {:?}",
            self.memory.len(),
            self.memory,
        );
        self.memory.range_mut(..heap_len).rev()
    }

    pub const fn stack_dbg(&self) -> &StackDbg {
        // SAFETY: StackDbg is a transparent wrapper for Environment
        unsafe { std::mem::transmute::<&Environment, &StackDbg>(self) }
    }

    pub const fn heap_dbg(&self) -> &HeapDbg {
        // SAFETY: HeapDbg is a transparent wrapper for Environment
        unsafe { std::mem::transmute::<&Environment, &HeapDbg>(self) }
    }

    /// Pushes a new stack frame that will pop when the closure returns
    pub fn with_frame<R, F>(&mut self, #[cfg(feature = "stack_frame_track")] id: FunId, f: F) -> R
    where
        F: FnOnce(&mut Self) -> R,
    {
        // ------ push stack frame ------

        let old_sp = self.sp;
        let new_sp = self.stack_len;
        self.sp = new_sp;

        #[cfg(feature = "stack_frame_track")]
        self.call_stack.push((id, self.sp));

        #[cfg(all(debug_assertions, false))]
        println!("pushing stack pointer: {old_sp:#X} -> {:#X}", self.sp);

        // ------ execute frame ------

        let res = f(self);
        debug_assert!(new_sp <= self.sp, "frame stack push/pop should be balanced");

        // ------ pop stack frame ------

        let stack_len = self.stack_len;
        let heap_len = self.heap_len;
        assert!(self.sp <= stack_len, "sp should be a position in the stack");
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "heap and stack should be subsets of memory, and `new_sp` is a subset of the stack, \
                so adding them together should be at most memory.len(), which is a valid usize"
        )]
        self.memory.truncate_to_range(..heap_len + new_sp);
        self.stack_len = new_sp;
        #[cfg(all(debug_assertions, false))]
        println!("popping stack pointer: {:#X} -> {old_sp:#X}", self.sp);
        self.sp = old_sp;

        #[cfg(feature = "stack_frame_track")]
        self.call_stack.pop();

        // ------ frame output ------

        res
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
                self.memory
                    .extend(std::iter::repeat_n(Value::default(), idx));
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

    // TODO: change Range to RangeInclusive. Range means a block can never include the highest ID
    pub fn alloc(&mut self, size: usize) -> Range<EnvId> {
        // prefer to recycle over resizing
        // find the smallest block that fulfills the request
        let res = if let Some(block) = self
            .freed
            .iter_mut()
            .filter(|block| block.len() >= size)
            .min_by_key(|block| block.len())
        {
            let start = block.start;
            debug_assert!(start <= block.end, "ranges should be ordered");
            #[expect(
                clippy::arithmetic_side_effects,
                reason = "`size <= (block.end - block.start)` so `(block.start + size) <= block.end`, and `block.end` is valid"
            )]
            let end = start + size;
            block.start = end;
            Range {
                start: EnvId(start),
                end: EnvId(end),
            }
        } else {
            let heap_len = self.heap_len;
            debug_assert!(
                heap_len <= self.memory.len(),
                "heap should be a subset of memory\
                \n     heap_len: {heap_len}\
                \n memory.len(): {}",
                self.memory.len(),
            );
            debug_assert!(
                heap_len + self.stack_len <= self.memory.len(),
                "heap + stack should be a subset of memory\
                \n     heap_len: {heap_len}\
                \n    stack_len: {}\
                \n          sum: {}\
                \n memory.len(): {}",
                self.stack_len,
                heap_len + self.stack_len,
                self.memory.len(),
            );
            let start = heap_len;
            self.memory
                .extend_front(std::iter::repeat_n(Value::None, size));
            #[expect(
                clippy::arithmetic_side_effects,
                reason = "the heap is a subset of memory, and we just extended memory with `size` additional elements, \
                so clearly heap + size fits in a usize"
            )]
            let end = start + size;
            self.heap_len = end;
            Range {
                start: EnvId(start | HEAP_FLAG),
                end: EnvId(end | HEAP_FLAG),
            }
        };
        #[cfg(all(debug_assertions, false))]
        println!("request granted: {res:#?}");
        #[cfg(all(debug_assertions, false))]
        println!("{self:#?}");
        res
    }

    pub fn realloc(&mut self, block: Range<EnvId>, _new_size: usize) -> Range<EnvId> {
        // TODO: turn these into errors
        assert!(
            (block.start.0 & HEAP_FLAG) != 0,
            "error: tried to realloc stack memory"
        );
        assert!(
            (block.end.0 & HEAP_FLAG) != 0,
            "error: tried to realloc stack memory"
        );
        todo!("realloc")
    }

    pub fn dealloc(&mut self, block: Range<EnvId>) {
        // TODO: turn these into errors
        assert!(
            (block.start.0 & HEAP_FLAG) != 0,
            "error: tried to free stack memory"
        );
        assert!(
            (block.end.0 & HEAP_FLAG) != 0,
            "error: tried to free stack memory"
        );
        let seek = BlockSpan::from(Range {
            start: block.start.0 & DATA_MASK,
            end: block.end.0 & DATA_MASK,
        });
        match self.freed.binary_search_by(|probe| {
            if probe.start == seek.end || probe.end == seek.start {
                std::cmp::Ordering::Equal
            } else {
                assert!(!probe.overlaps(seek), "error: tried to double-free memory");
                probe.start.cmp(&seek.start)
            }
        }) {
            Ok(idx) => {
                // TODO: what if this block joins two freed blocks?
                #[expect(
                    clippy::indexing_slicing,
                    reason = "binary_search_by should return a valid index on Ok"
                )]
                let block = &mut self.freed[idx];
                *block = block.union(seek).expect("guarded by search condition");
            }
            Err(idx) => {
                self.freed.insert(idx, seek);
            }
        }
        debug_assert_eq!(
            self.freed.iter().find(|block| block.end > self.heap_len),
            None,
            "freed blocks should be removed when absolved"
        );
        // absolve
        // TODO: change this to `if` once freed blocks union perfectly
        while let Some(last) = self.freed.pop_if(|block| block.end == self.heap_len) {
            let new_end = last.start;
            debug_assert!(new_end <= last.end, "ranges should be ordered");
            #[expect(
                clippy::arithmetic_side_effects,
                reason = "stack and heaps are subsets of memory, and new_end is at most the size of the heap"
            )]
            self.memory.truncate_to_range(self.stack_len + new_end..);
            self.heap_len = new_end;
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

/// Runtime sub-environment
pub struct Closure {
    data: Vec<Value>,
}

impl Closure {
    pub const fn new() -> Self {
        Self { data: Vec::new() }
    }
}
