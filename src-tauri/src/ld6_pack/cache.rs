use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

pub(super) struct BlockCache {
    entries: HashMap<u32, Arc<Vec<u8>>>,
    order: VecDeque<u32>,
    capacity: usize,
}

impl BlockCache {
    pub(super) fn new(capacity: usize) -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
            capacity: capacity.max(1),
        }
    }

    pub(super) fn get(&mut self, block_id: u32) -> Option<Arc<Vec<u8>>> {
        let value = self.entries.get(&block_id).cloned()?;
        if let Some(position) = self.order.iter().position(|item| *item == block_id) {
            self.order.remove(position);
        }
        self.order.push_back(block_id);
        Some(value)
    }

    pub(super) fn insert(&mut self, block_id: u32, value: Arc<Vec<u8>>) {
        self.entries.insert(block_id, value);
        if let Some(position) = self.order.iter().position(|item| *item == block_id) {
            self.order.remove(position);
        }
        self.order.push_back(block_id);
        while self.entries.len() > self.capacity {
            if let Some(oldest) = self.order.pop_front() {
                self.entries.remove(&oldest);
            }
        }
    }
}
