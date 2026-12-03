use crate::exec::{EnvId, Value};

// TODO: push down automata

/// Runtime environment
pub struct Environment {
    stack: Vec<Value>,
    heap: Vec<Box<[Value]>>,
    sp: usize,
}

impl std::fmt::Debug for Environment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Environment")
            .field_with("stack", |f| {
                f.debug_map()
                    .entries(self.stack.iter().enumerate().map(|(i, x)| (EnvId(i), x)))
                    .finish()
            })
            .field("heap", &self.heap)
            .field("sp", &self.sp)
            .finish()
    }
}

impl Environment {
    pub const fn new() -> Self {
        Self {
            stack: Vec::new(),
            heap: Vec::new(),
            sp: 0,
        }
    }

    /// Store the current position of the stack, so that a function can remember where to rewind to when it ends
    pub const fn stack_ptr(&mut self) -> usize {
        self.sp = self.stack.len();
        self.sp
    }

    /// Pop all variables off the stack until only IDs lower than `end` remain
    pub fn pop_stack_to(&mut self, end: usize) {
        self.sp = end;
        self.stack.truncate(self.sp);
    }

    /// Create a new variable and assign it with the value
    pub fn insert(&mut self, id: EnvId, value: Value) -> &mut Value {
        let EnvId(id) = id;
        if let Some(var) = self.stack.get_mut(id) {
            *var = value;
            var
        } else {
            if id > self.stack.len() {
                self.stack.resize_with(id, Value::default);
            }
            self.stack.push_mut(value)
        }
    }

    pub fn get(&self, id: EnvId) -> Option<&Value> {
        self.stack.get(id.0)
    }

    pub fn get_mut(&mut self, id: EnvId) -> Option<&mut Value> {
        self.stack.get_mut(id.0)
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

    pub fn slice(&self, start: EnvId, count: usize) -> Option<&[Value]> {
        let start = start.0;
        let end = start + count;
        self.stack.get(start..end)
    }

    pub fn slice_mut(&mut self, start: EnvId, count: usize) -> Option<&mut [Value]> {
        let start = start.0;
        let end = start + count;
        self.stack.get_mut(start..end)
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
