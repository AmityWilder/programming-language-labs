use crate::exec::Value;
use std::range::Range;

type BlockSpan = crate::src_code::span::RelSpan<usize>;

pub struct Heap {
    pub data: Vec<Value>,
    /// Memory blocks on the heap that are no longer in use and may be recycled.
    /// Sorted by value and merge when continueous.
    freed: Vec<BlockSpan>,
}

impl std::fmt::Debug for Heap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use super::EnvId;
        let mut f = f.debug_map();
        let mut data = self.data.iter().enumerate();
        let mut freed = self.freed.iter().peekable();
        while let Some((i, x)) = data.next() {
            let (i, x) = if let Some(block) = freed.next_if(|block| block.start == i) {
                f.key_with(|f| f.write_str("freed")).value(&Range {
                    start: EnvId::new_unchecked(block.start, true),
                    end: EnvId::new_unchecked(block.end, true),
                });
                if let Some(item) = std::iter::once((i, x))
                    .chain(data.by_ref())
                    .find(|(i, _)| *i == block.end)
                {
                    item
                } else {
                    break;
                }
            } else {
                (i, x)
            };
            f.entry(&EnvId::new_unchecked(i, true), x);
        }
        // remaining
        for block in freed {
            f.key_with(|f| f.write_str("freed")).value(&Range {
                start: EnvId::new_unchecked(block.start, true),
                end: EnvId::new_unchecked(block.end, true),
            });
        }
        f.finish()
    }
}

impl Heap {
    pub const fn new() -> Self {
        Self {
            data: Vec::new(),
            freed: Vec::new(),
        }
    }

    /// Identifies a block as freed without [absolving](Self::absolve) it.
    ///
    /// Returns the freed block, which may have merged with adjacent blocks.
    fn mark_freed(&mut self, block: Range<usize>) -> (usize, BlockSpan) {
        let seek = BlockSpan::from(block);
        let freed = &mut self.freed;
        match freed.binary_search_by(|probe| {
            debug_assert!(probe.start <= probe.end, "range should be ordered");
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
                    debug_assert!(adj.start <= adj.end, "range should be ordered");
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
                    debug_assert!(block.start <= block.end, "range should be ordered");
                    debug_assert!(block.overlaps(seek), "bad merge");
                    (idx, *block)
                } else {
                    let block = &mut freed[idx];
                    *block = block.union(seek).expect("guarded by search condition");
                    debug_assert!(block.start <= block.end, "range should be ordered");
                    debug_assert!(block.overlaps(seek), "bad merge");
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
                .take_while(|block| block.end > self.data.len())
                .next(),
            None,
            "freed blocks should be removed when absolved"
        );
        if let Some(last) = self.freed.pop_if(|block| block.end == self.data.len()) {
            let new_end = last.start;
            debug_assert!(new_end <= last.end, "ranges should be ordered");
            self.data.truncate(new_end);
        }
        debug_assert_eq!(
            self.freed
                .iter()
                .rfind(|block| block.end == self.data.len()),
            None,
            "merging should ensure only one block needs to be absolved"
        );
    }

    /// Split a freed block apart for reuse
    ///
    /// Warning: may insert or remove within `freed` at `block_id`
    #[track_caller]
    fn recycle(&mut self, block_id: usize, part: BlockSpan) {
        debug_assert!(part.start <= part.end, "range should be ordered");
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
        let part = part
            .intersection(*block)
            .expect("cannot recycle a non-intesecting part of a block");
        if part == *block {
            // entirely reuse
            freed.remove(block_id);
        } else if part.start == block.start {
            // truncate front (pop end)
            block.start = part.end;
            debug_assert!(block.start <= block.end, "range should be ordered");
            if block.is_empty() {
                freed.remove(block_id);
            }
        } else if part.end == block.end {
            // truncate end (pop front)
            block.end = part.start;
            debug_assert!(block.start <= block.end, "range should be ordered");
            if block.is_empty() {
                freed.remove(block_id);
            }
        } else {
            // split (pop middle)
            let start = std::mem::replace(&mut block.start, part.end);
            let partner = BlockSpan::from(Range {
                start,
                end: part.start,
            });
            debug_assert!(partner.start <= partner.end, "range should be ordered");
            match (partner.is_empty(), block.is_empty()) {
                // absorbed
                (true, true) => _ = freed.remove(block_id),
                // wrong side
                (false, true) => *block = partner,
                // split
                (false, false) => freed.insert(block_id, partner),
                // already finished
                (true, false) => {}
            }
        }
    }

    // TODO: change Range to RangeInclusive. Range means a block can never include the highest ID
    pub fn alloc(&mut self, size: usize) -> Range<usize> {
        // prefer to recycle over resizing
        // find the smallest block that fulfills the request
        let res = if let Some((pos, &(mut block))) = self
            .freed
            .iter()
            .enumerate()
            .filter(|(_, block)| block.len() >= size)
            .min_by_key(|(_, block)| block.len())
        {
            let end = block.end;
            debug_assert!(block.start <= end, "ranges should be ordered");
            #[expect(
                clippy::arithmetic_side_effects,
                reason = "`size <= (block.end - block.start)` so `(block.end - size) >= block.start`, and `block.start` is valid"
            )]
            let start = end - size;
            block.start = start;
            self.recycle(pos, block);
            Range { start, end }
        } else {
            let start = self.data.len();
            let end = start
                .checked_add(size)
                .expect("error: overflow calculating allocation range");
            self.data.resize_with(end, Value::default);
            Range { start, end }
        };
        #[cfg(all(debug_assertions, false))]
        println!("request granted: {res:#?}");
        #[cfg(all(debug_assertions, false))]
        println!("{self:#?}");
        res
    }

    pub fn realloc(&mut self, block: Range<usize>, new_size: usize) -> Range<usize> {
        let Range {
            start: curr_start,
            end: curr_end,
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

    pub fn shrink(&mut self, mut block: Range<usize>, new_size: usize) -> Range<usize> {
        let Range {
            start: curr_start,
            end: curr_end,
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
            start: new_end,
            end: curr_end,
        });
        self.absolve();
        block.end = new_end;
        block
    }

    pub fn grow(&mut self, mut block: Range<usize>, additional: usize) -> Range<usize> {
        let Range {
            start: curr_start,
            end: curr_end,
        } = block;
        debug_assert!(curr_start <= curr_end, "ranges should be ordered");
        #[expect(clippy::arithmetic_side_effects, reason = "curr_start <= curr_end")]
        let curr_size = curr_end - curr_start;
        let new_len = curr_size
            .checked_add(additional)
            .expect("error: overflow calculating allocation size");
        let (pos, freed_block) = self.mark_freed(block);
        #[cfg(all(debug_assertions, false))]
        println!("freed: {freed_block:?}");
        if freed_block.len() >= new_len {
            #[cfg(all(debug_assertions, false))]
            println!("growing within adjacent space");
            if let mut grown = freed_block
                .intersection(BlockSpan::from(Range {
                    start: curr_start,
                    end: !0,
                }))
                .expect("freed block should be a union involving the original block")
                && grown.len() >= new_len
            {
                #[cfg(all(debug_assertions, false))]
                println!("pinned growth");
                #[expect(
                    clippy::arithmetic_side_effects,
                    reason = "just confirmed `grown.len() >= new_len`, so `grown.start + new_len` is at most `grown.end`"
                )]
                (grown.end = grown.start + new_len);
                // expand into adjacent, free block at tail (no copying!)
                self.recycle(pos, grown);
                *grown
            } else {
                #[cfg(all(debug_assertions, false))]
                println!("shifting headward");
                // expand into adjacent, free block at head (memmove to new front)
                let new_start = freed_block.start;
                let new_block = BlockSpan::from(Range {
                    start: new_start,
                    #[expect(
                        clippy::arithmetic_side_effects,
                        reason = "confirmed `freed_block.len() >= new_len`, so `freed_block.start + new_len` is at most `freed_block.end`"
                    )]
                    end: new_start + new_len,
                });
                self.recycle(pos, new_block);
                debug_assert!(new_block.start < block.start, "should be moving left");
                #[expect(clippy::arithmetic_side_effects, reason = "see assertion")]
                let offset = block.start - new_block.start;
                // possibly overlapping
                // TODO: find out if Rust has a memmove im not seeing
                for i in block {
                    // TODO: figure out safety
                    self.data[i - offset] = std::mem::take(&mut self.data[i]);
                }
                *new_block
            }
        } else if block.end == self.data.len() {
            #[cfg(all(debug_assertions, false))]
            println!("pinned growth of heap");
            // simply grow the heap (no copying!)
            let new_end = curr_start
                .checked_add(new_len)
                .expect("error: overflow calculating allocation range");
            block.end = new_end;
            self.recycle(pos, block.into());
            self.data.resize_with(new_end, Value::default);
            block
        } else {
            #[cfg(all(debug_assertions, false))]
            println!("transfer to new block");
            // move to a new block
            let new_block = self.alloc(new_len);
            let dst_range = Range {
                start: new_block.start,
                end: new_block.end,
            };
            let src_range = Range {
                start: curr_start,
                end: curr_end,
            };
            let [dst, src] = self
                .data
                .get_disjoint_mut([dst_range, src_range])
                .unwrap_or_else(|e| {
                    use std::slice::GetDisjointMutError::*;
                    match e {
                        IndexOutOfBounds => unreachable!(
                            "???\
                            \n       err: {e}\
                            \n dst_range: {dst_range:?}\
                            \n src_range: {src_range:?}"
                        ),
                        OverlappingIndices => panic!(
                            "if an available block was overlapping the current allocation, \
                            it should have been handled by an earlier case\
                            \n       err: {e}\
                            \n dst_range: {dst_range:?}\
                            \n src_range: {src_range:?}"
                        ),
                    }
                });
            for (dst, src) in std::iter::zip(dst, src) {
                *dst = std::mem::take(src);
            }
            self.absolve();
            new_block
        }
    }

    pub fn dealloc(&mut self, block: Range<usize>) {
        self.mark_freed(block);
        self.absolve();
    }
}
