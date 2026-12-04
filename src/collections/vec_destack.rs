//! UNDER CONSTRUCTION

#![cfg(predicate)]

use std::{
    alloc::{Allocator, Global, Layout},
    ptr::NonNull,
};

/// Double-ended stack with an implementation heavily inspired by [`Vec`]
pub struct VecStackHeap<T, A: Allocator = Global> {
    data: NonNull<T>,
    cap: usize,
    allocator: A,
    head_len: usize,
    tail_len: usize,
}

impl<T: std::fmt::Debug, A: Allocator> std::fmt::Debug for VecStackHeap<T, A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VecStackHeap")
            .field("head", &self.head())
            .field("tail", &self.tail())
            .finish()
    }
}

impl<T> Default for VecStackHeap<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T, A: Allocator> Drop for VecStackHeap<T, A> {
    fn drop(&mut self) {
        todo!()
    }
}

impl<T, A: Allocator> VecStackHeap<T, A> {
    pub fn new_in(allocator: A) -> Self {
        Self {
            data: NonNull::dangling(),
            cap: 0,
            allocator,
            head_len: 0,
            tail_len: 0,
        }
    }

    pub fn with_capacity_in(cap: usize, allocator: A) -> Self {
        Self {
            data: allocator
                .allocate(Layout::array::<T>(cap).expect("layout error"))
                .expect("allocation error")
                .cast::<T>(),
            cap,
            allocator,
            head_len: 0,
            tail_len: 0,
        }
    }

    fn grow(&mut self) {
        todo!()
    }

    pub fn push_head(&mut self, value: T) {
        _ = self.push_head_mut(value);
    }

    #[must_use = "if you don't need a reference to the value, use `push_head` instead"]
    pub fn push_head_mut(&mut self, value: T) -> &mut T {
        let head_len = self.head_len;
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "the sum of head_len and tail_len should never exceed cap, thus fitting into a usize"
        )]
        if self.head_len + self.tail_len == self.cap {
            self.grow();
        }
        let head_end = unsafe { self.data.as_ptr().add(self.head_len) };
        unsafe {
            head_end.write(value);
        }
        self.head_len = head_len + 1;
        // SAFETY: Just wrote to this pointer, and the reference will live for as long as the exclusive borrow to `self`
        unsafe { &mut *head_end }
    }

    pub fn head(&self) -> &[T] {
        assert!(self.cap >= self.head_len);
        // SAFETY: `head_len` is defined as the number of elements at the start of `T` which are valid
        unsafe { self.data.cast_slice(self.head_len).as_ref() }
    }

    pub fn tail(&self) -> &[T] {
        assert!(self.cap >= self.tail_len);
        // SAFETY: `tail_len` is defined as the number of elements at the end of `T` which are valid
        unsafe {
            self.data
                .add(self.cap - self.tail_len)
                .cast_slice(self.tail_len)
                .as_ref()
        }
    }
}

impl<T> VecStackHeap<T> {
    pub fn new() -> Self {
        Self::new_in(Global)
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self::with_capacity_in(capacity, Global)
    }
}
