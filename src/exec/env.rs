#[cfg(feature = "stack_frame_track")]
use crate::exec::FunId;
use crate::exec::{EnvId, EnvOffset, Value};
use std::range::Range;

// TODO: push down automata

const HEAP_FLAG: usize = 1 << (usize::BITS - 1);
const DATA_MASK: usize = !HEAP_FLAG;

type BlockSpan = crate::src_code::span::RelSpan<usize>;

/// Runtime environment
pub struct Environment {
    stack: Vec<Value>,
    sp: usize,
    heap: Vec<Value>,
    /// Memory blocks on the heap that are no longer in use and may be recycled.
    /// Sorted by value and merge when continueous.
    freed: Vec<BlockSpan>,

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
        f.field("stack", self.stack_dbg())
            .field("sp", &self.sp)
            .field("heap", self.heap_dbg())
            .field("freed", &self.freed);
        #[cfg(feature = "stack_frame_track")]
        f.field("call_stack", &self.call_stack);
        f.finish()
    }
}

impl Environment {
    pub const fn new() -> Self {
        Self {
            stack: Vec::new(),
            sp: 0,
            heap: Vec::new(),
            freed: Vec::new(),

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
        self.stack.iter()
    }

    fn stack_mut(&mut self) -> impl DoubleEndedIterator<Item = &mut Value> + ExactSizeIterator {
        self.stack.iter_mut()
    }

    fn heap(&self) -> impl DoubleEndedIterator<Item = &Value> + ExactSizeIterator + Clone {
        self.heap.iter()
    }

    fn heap_mut(&mut self) -> impl DoubleEndedIterator<Item = &mut Value> + ExactSizeIterator {
        self.heap.iter_mut()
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
        let old_stack_len = self.stack.len();
        self.sp = old_stack_len;

        #[cfg(feature = "stack_frame_track")]
        self.call_stack.push((id, self.sp));

        #[cfg(all(debug_assertions, false))]
        println!("pushing stack pointer: {old_sp:#X} -> {:#X}", self.sp);

        // ------ execute frame ------

        let res = f(self);
        debug_assert!(
            old_stack_len <= self.sp,
            "frame stack push/pop should be balanced"
        );

        // ------ pop stack frame ------

        let stack_len = self.stack.len();
        assert!(self.sp <= stack_len, "sp should be a position in the stack");
        self.stack.truncate(old_stack_len);
        #[cfg(all(debug_assertions, false))]
        println!("popping stack pointer: {:#X} -> {old_sp:#X}", self.sp);
        self.sp = old_sp;

        #[cfg(feature = "stack_frame_track")]
        self.call_stack.pop();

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
                    idx >= self.stack.len(),
                    "already tried to get_mut, so idx must not be within the heap"
                );
                self.stack.resize_with(idx, Value::default);
                self.stack.push(value);
            } else {
                // heap
                debug_assert!(
                    idx >= self.heap.len(),
                    "already tried to get_mut, so idx must not be within the heap"
                );
                self.heap.resize_with(idx, Value::default);
                self.heap.push(value);
            }
        }
        #[cfg(all(debug_assertions, false))]
        println!(" env: {self:#?}");
    }

    /// Identifies a block as freed without [absolving](Self::absolve) it.
    ///
    /// Returns the freed block, which may have merged with adjacent blocks.
    fn mark_freed(&mut self, block: Range<EnvId>) -> (usize, BlockSpan) {
        debug_assert!(
            (block.start.0 & HEAP_FLAG) != 0,
            "should not free stack memory"
        );
        debug_assert!(
            (block.end.0 & HEAP_FLAG) != 0,
            "should not free stack memory"
        );
        let seek = BlockSpan::from(Range {
            start: block.start.0 & DATA_MASK,
            end: block.end.0 & DATA_MASK,
        });
        let freed = &mut self.freed;
        match freed.binary_search_by(|probe| {
            if probe.start == seek.end || probe.end == seek.start {
                std::cmp::Ordering::Equal
            } else {
                assert!(!probe.overlaps(seek), "error: tried to double-free memory");
                probe.start.cmp(&seek.start)
            }
        }) {
            Ok(idx) => {
                #[expect(
                    clippy::indexing_slicing,
                    reason = "binary_search_by should return a valid index on Ok"
                )]
                if let Some(adj_idx) = idx.checked_sub(1)
                    && let Some(&adj) = freed.get(adj_idx)
                    && adj.is_joint(seek)
                {
                    let block = freed.remove(idx);
                    #[expect(
                        clippy::indexing_slicing,
                        reason = "just found this index in freed, and the removed element came later than it so it hasn't been invalidated"
                    )]
                    let adj = &mut freed[adj_idx];
                    *adj = adj.super_union(block);
                    debug_assert!(adj.overlaps(seek), "bad merge");
                    (adj_idx, *adj)
                } else if let Some(adj_idx) = idx.checked_add(1)
                    && let Some(&adj) = freed.get(adj_idx)
                    && seek.is_joint(adj)
                {
                    let adj = freed.remove(adj_idx);
                    #[expect(
                        clippy::indexing_slicing,
                        reason = "just found this index in freed, and the removed element came later than it so it hasn't been invalidated"
                    )]
                    let block = &mut freed[idx];
                    *block = block.super_union(adj);
                    debug_assert!(block.overlaps(seek), "bad merge");
                    (idx, *block)
                } else {
                    let block = &mut freed[idx];
                    *block = block.union(seek).expect("guarded by search condition");
                    (idx, *block)
                }
            }
            Err(idx) => (idx, *freed.insert_mut(idx, seek)),
        }
    }

    /// Pop trailing freed memory off the heap so that it doesn't need to be tracked in `freed` anymore
    fn absolve(&mut self) {
        debug_assert_eq!(
            self.freed
                .iter()
                .rev()
                .take_while(|block| block.end > self.heap.len())
                .next(),
            None,
            "freed blocks should be removed when absolved"
        );
        if let Some(last) = self.freed.pop_if(|block| block.end == self.heap.len()) {
            let new_end = last.start;
            debug_assert!(new_end <= last.end, "ranges should be ordered");
            self.heap.truncate(new_end);
        }
    }

    /// Split a freed block apart for reuse
    ///
    /// Warning: may insert into `freed` at `block_id`
    #[track_caller]
    fn recycle(&mut self, block_id: usize, part: BlockSpan) {
        let freed = &mut self.freed;
        debug_assert!(
            block_id < freed.len(),
            "caller should ensure block_id is a valid index in freed\
            \n    id: {block_id}\
            \n freed: ({} elements) {freed:?}",
            freed.len(),
        );
        #[expect(clippy::indexing_slicing, reason = "see assertion")]
        let block = &mut freed[block_id];
        if part.start == block.start {
            // truncate front
            block.start = part.end;
        } else if part.end == block.end {
            // truncate end
            block.end = part.start;
        } else {
            // split
            let start = std::mem::replace(&mut block.start, part.end);
            freed.insert(
                block_id,
                BlockSpan::from(Range {
                    start,
                    end: part.start,
                }),
            );
        }
    }

    // TODO: change Range to RangeInclusive. Range means a block can never include the highest ID
    pub fn alloc(&mut self, size: usize) -> Range<EnvId> {
        // prefer to recycle over resizing
        // find the smallest block that fulfills the request
        let res = if let Some((pos, &(mut block))) = self
            .freed
            .iter()
            .enumerate()
            .filter(|(_, block)| block.len() >= size)
            .min_by_key(|(_, block)| block.len())
        {
            let start = block.start;
            debug_assert!(start <= block.end, "ranges should be ordered");
            #[expect(
                clippy::arithmetic_side_effects,
                reason = "`size <= (block.end - block.start)` so `(block.start + size) <= block.end`, and `block.end` is valid"
            )]
            let end = start + size;
            block.start = end;
            self.recycle(pos, block);
            Range {
                start: EnvId(start),
                end: EnvId(end),
            }
        } else {
            let start = self.heap.len();
            let end = start
                .checked_add(size)
                .expect("error: overflow calculating allocation range");
            self.heap.resize_with(end, Value::default);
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

    pub fn realloc(&mut self, block: Range<EnvId>, new_size: usize) -> Range<EnvId> {
        let Range {
            start: EnvId(curr_start),
            end: EnvId(curr_end),
        } = block;
        debug_assert!(curr_start <= curr_end, "ranges should be ordered");
        #[expect(clippy::arithmetic_side_effects, reason = "curr_start <= curr_end")]
        let curr_size = curr_end - curr_start;
        match new_size.cmp(&curr_size) {
            std::cmp::Ordering::Greater => {
                #[expect(
                    clippy::arithmetic_side_effects,
                    reason = "just confirmed new_size > curr_size"
                )]
                let additional = new_size - curr_size;
                self.grow(block, additional)
            }

            std::cmp::Ordering::Less => self.shrink(block, new_size),

            // do nothing
            std::cmp::Ordering::Equal => block,
        }
    }

    pub fn shrink(&mut self, mut block: Range<EnvId>, new_size: usize) -> Range<EnvId> {
        // TODO: turn these into errors
        assert!(
            (block.start.0 & HEAP_FLAG) != 0,
            "error: tried to realloc stack memory"
        );
        assert!(
            (block.end.0 & HEAP_FLAG) != 0,
            "error: tried to realloc stack memory"
        );
        let Range {
            start: EnvId(curr_start),
            end: EnvId(curr_end),
        } = block;
        debug_assert!(curr_start <= curr_end, "ranges should be ordered");
        #[expect(clippy::arithmetic_side_effects, reason = "curr_start <= curr_end")]
        let curr_size = curr_end - curr_start;
        debug_assert!(new_size <= curr_size, "shrink should not grow");
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "just confirmed new_size <= curr_size, so curr_start + new_size is at most curr_end"
        )]
        let new_end = curr_start + new_size;
        self.mark_freed(Range {
            start: EnvId(new_end),
            end: EnvId(curr_end),
        });
        self.absolve();
        block.end.0 = new_end;
        block
    }

    pub fn grow(&mut self, mut block: Range<EnvId>, additional: usize) -> Range<EnvId> {
        // TODO: turn these into errors
        assert!(
            (block.start.0 & HEAP_FLAG) != 0,
            "error: tried to realloc stack memory"
        );
        assert!(
            (block.end.0 & HEAP_FLAG) != 0,
            "error: tried to realloc stack memory"
        );
        let Range {
            start: EnvId(curr_start),
            end: EnvId(curr_end),
        } = block;
        debug_assert!(curr_start <= curr_end, "ranges should be ordered");
        #[expect(clippy::arithmetic_side_effects, reason = "curr_start <= curr_end")]
        let curr_size = curr_end - curr_start;
        let new_len = curr_size
            .checked_add(additional)
            .expect("error: overflow calculating allocation size");
        let (pos, mut freed_block) = self.mark_freed(block);
        if freed_block.len() >= new_len {
            if let mut grown = freed_block
                .intersection(BlockSpan::from(Range {
                    start: curr_start,
                    end: !0,
                }))
                .expect("freed block should be a union involving the original block")
                && grown.len() >= new_len
            {
                #[expect(
                    clippy::arithmetic_side_effects,
                    reason = "just confirmed `grown.len() >= new_len`, so `grown.start + new_len` is at most `grown.end`"
                )]
                (grown.end = grown.start + new_len);
                // expand into adjacent, free block at tail (no copying!)
                self.recycle(pos, grown);
                Range {
                    start: EnvId(grown.start),
                    end: EnvId(grown.end),
                }
            } else {
                // expand into adjacent, free block at head (memmove to new front)
                #[expect(
                    clippy::arithmetic_side_effects,
                    reason = "confirmed `freed_block.len() >= new_len`, so `freed_block.start + new_len` is at most `freed_block.end`"
                )]
                (freed_block.end = freed_block.start + new_len);
                self.recycle(pos, freed_block);
                debug_assert!(freed_block.start < block.start.0, "should be moving left");
                #[expect(clippy::arithmetic_side_effects, reason = "see assertion")]
                let offset = block.start.0 - freed_block.start;
                // possibly overlapping
                // TODO: find out if Rust has a memmove im not seeing
                for i in freed_block.0 {
                    // TODO: figure out safety
                    self.stack[i] = std::mem::take(&mut self.stack[i + offset]);
                }
                Range {
                    start: EnvId(freed_block.start),
                    end: EnvId(freed_block.end),
                }
            }
        } else if block.end.0 == self.heap.len() {
            // simply grow the heap (no copying!)
            let new_end = curr_start
                .checked_add(new_len)
                .expect("error: overflow calculating allocation range");
            self.recycle(
                pos,
                BlockSpan::from(Range {
                    start: curr_start,
                    end: new_end,
                }),
            );
            self.heap.resize_with(new_end, Value::default);
            block.end.0 = new_end;
            block
        } else {
            // move to a new block
            let new_block = self.alloc(new_len);
            let [dst, src] = self
                .heap
                .get_disjoint_mut([
                    Range {
                        start: new_block.start.0,
                        end: new_block.end.0,
                    },
                    Range {
                        start: curr_start,
                        end: curr_end,
                    },
                ])
                .expect(
                    "if an available block was overlapping the current allocation, \
                    it should have been handled by an earlier case",
                );
            for (dst, src) in std::iter::zip(dst, src) {
                *dst = std::mem::take(src);
            }
            self.absolve();
            new_block
        }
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
        self.mark_freed(block);
        self.absolve();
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
