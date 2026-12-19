//! Bảng gõ tắt (Macro / Snippet Dictionary).

use std::collections::HashMap;

#[derive(Clone, Default)]
pub struct MacroTable {
    entries: HashMap<String, String>,
}

impl MacroTable {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    pub fn insert(&mut self, trigger: impl Into<String>, expansion: impl Into<String>) {
        self.entries
            .insert(trigger.into().to_lowercase(), expansion.into());
    }

    pub fn remove(&mut self, trigger: &str) -> Option<String> {
        self.entries.remove(&trigger.to_lowercase())
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn resolve(&self, word: &str) -> Option<&str> {
        self.entries.get(&word.to_lowercase()).map(String::as_str)
    }
}
