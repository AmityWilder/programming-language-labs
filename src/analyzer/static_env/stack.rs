//! Stack offsets, for dynamic function memory

use crate::analyzer::static_env::{ItemId, RelId};
use std::{
    collections::HashMap,
    range::{RangeFrom, RangeFromIter},
};

#[derive(Debug)]
pub struct StackEnvironment {
    decls: HashMap<ItemId, RelId>,
    global: RangeFromIter<usize>,
    layer: Vec<RangeFromIter<usize>>,
}

impl Default for StackEnvironment {
    fn default() -> Self {
        Self::new()
    }
}

impl StackEnvironment {
    pub fn new() -> Self {
        Self {
            decls: HashMap::new(),
            global: RangeFrom { start: 0 }.into_iter(),
            layer: Vec::new(),
        }
    }

    pub fn get_decl(&self, id: ItemId) -> Option<&RelId> {
        self.decls.get(&id)
    }

    pub fn get_mut_decl(&mut self, id: ItemId) -> Option<&mut RelId> {
        self.decls.get_mut(&id)
    }

    pub fn decl_item(&mut self, id: ItemId) {
        let rel = self
            .layer
            .last_mut()
            .unwrap_or(&mut self.global)
            .next()
            .expect("relative ID should be incapable of exceeding absolute ID");
        self.decls.insert(id, RelId(rel));
    }

    pub fn push_layer(&mut self) {
        self.layer.push(RangeFrom { start: 0 }.into_iter());
    }

    pub fn pop_layer(&mut self) {
        self.layer.pop();
    }
}
