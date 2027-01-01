//! Memory-budgeted O(1) LRU cache for parsed SCS 3D assets (models, materials, textures).

use std::collections::HashMap;
use std::sync::Arc;

/// Snapshot of [`LruAssetCache`] usage and eviction metrics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AssetCacheStats {
    pub entries: usize,
    pub current_bytes: usize,
    pub budget_bytes: usize,
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
}

impl AssetCacheStats {
    /// Returns the cache hit ratio in `0.0..=1.0` (`0.0` when no lookups have occurred).
    pub fn hit_rate(&self) -> f64 {
        let total = self.hits.saturating_add(self.misses);
        if total == 0 {
            0.0
        } else {
            self.hits as f64 / total as f64
        }
    }
}

struct Node<V> {
    key: String,
    value: Arc<V>,
    byte_size: usize,
    prev: Option<usize>,
    next: Option<usize>,
}

/// Memory-budgeted O(1) Least-Recently-Used cache storing shared `Arc<V>` assets.
///
/// When an entry is evicted or removed, the cache immediately drops its `Arc<V>` reference
/// so that unreferenced meshes or textures release their RAM deterministically.
pub struct LruAssetCache<V> {
    budget_bytes: usize,
    current_bytes: usize,
    hits: u64,
    misses: u64,
    evictions: u64,
    index: HashMap<String, usize>,
    nodes: Vec<Option<Node<V>>>,
    free_slots: Vec<usize>,
    head: Option<usize>, // Most recently used
    tail: Option<usize>, // Least recently used
}

impl<V> LruAssetCache<V> {
    /// Creates an empty LRU cache with the specified byte budget.
    pub fn new(budget_bytes: usize) -> Self {
        Self {
            budget_bytes,
            current_bytes: 0,
            hits: 0,
            misses: 0,
            evictions: 0,
            index: HashMap::new(),
            nodes: Vec::new(),
            free_slots: Vec::new(),
            head: None,
            tail: None,
        }
    }

    /// Configured maximum memory budget in bytes.
    pub fn budget_bytes(&self) -> usize {
        self.budget_bytes
    }

    /// Updates the memory budget and immediately evicts least-recently-used entries if needed.
    pub fn set_budget_bytes(&mut self, budget_bytes: usize) -> usize {
        self.budget_bytes = budget_bytes;
        self.evict_to_budget()
    }

    /// Current tracked memory footprint in bytes.
    pub fn current_bytes(&self) -> usize {
        self.current_bytes
    }

    /// Number of cached entries.
    pub fn len(&self) -> usize {
        self.index.len()
    }

    /// Returns `true` if no entries are cached.
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    /// Total cache hits recorded since creation.
    pub fn hits(&self) -> u64 {
        self.hits
    }

    /// Total cache misses recorded since creation.
    pub fn misses(&self) -> u64 {
        self.misses
    }

    /// Total entries evicted to stay within `budget_bytes`.
    pub fn evictions(&self) -> u64 {
        self.evictions
    }

    /// Returns a point-in-time snapshot of cache statistics.
    pub fn stats(&self) -> AssetCacheStats {
        AssetCacheStats {
            entries: self.index.len(),
            current_bytes: self.current_bytes,
            budget_bytes: self.budget_bytes,
            hits: self.hits,
            misses: self.misses,
            evictions: self.evictions,
        }
    }

    /// Checks whether `key` is present without modifying LRU order or hit/miss counters.
    pub fn contains_key(&self, key: &str) -> bool {
        self.index.contains_key(key)
    }

    /// Looks up `key`, promoting it to most-recently-used on hit.
    pub fn get(&mut self, key: &str) -> Option<Arc<V>> {
        let Some(&slot) = self.index.get(key) else {
            self.misses = self.misses.saturating_add(1);
            return None;
        };

        self.hits = self.hits.saturating_add(1);
        self.move_to_front(slot);
        self.nodes
            .get(slot)
            .and_then(|n| n.as_ref())
            .map(|n| Arc::clone(&n.value))
    }

    /// Inserts or replaces an asset with its estimated memory footprint, then enforces `budget_bytes`.
    ///
    /// Returns the previous `Arc<V>` if `key` already existed.
    pub fn insert(
        &mut self,
        key: impl Into<String>,
        value: Arc<V>,
        byte_size: usize,
    ) -> Option<Arc<V>> {
        let key = key.into();
        let previous = self.remove(&key);

        // If a single asset exceeds the total budget, do not retain it in the cache.
        if byte_size > self.budget_bytes {
            self.evictions = self.evictions.saturating_add(1);
            return previous;
        }

        let slot = self.alloc_slot(Node {
            key: key.clone(),
            value,
            byte_size,
            prev: None,
            next: None,
        });
        self.index.insert(key, slot);
        self.attach_front(slot);
        self.current_bytes = self.current_bytes.saturating_add(byte_size);
        self.evict_to_budget();

        previous
    }

    /// Removes `key` from the cache and returns its `Arc<V>` if it was present.
    pub fn remove(&mut self, key: &str) -> Option<Arc<V>> {
        let slot = self.index.remove(key)?;
        self.detach(slot);
        let node = self.free_slot(slot)?;
        self.current_bytes = self.current_bytes.saturating_sub(node.byte_size);
        Some(node.value)
    }

    /// Clears all cached entries and drops their `Arc<V>` references immediately.
    pub fn clear(&mut self) {
        self.index.clear();
        self.nodes.clear();
        self.free_slots.clear();
        self.head = None;
        self.tail = None;
        self.current_bytes = 0;
    }

    /// Evicts least-recently-used entries until `current_bytes <= budget_bytes`.
    ///
    /// Returns the number of evicted entries.
    pub fn evict_to_budget(&mut self) -> usize {
        let mut evicted = 0usize;
        while self.current_bytes > self.budget_bytes {
            let Some(lru_slot) = self.tail else {
                self.current_bytes = 0;
                break;
            };
            self.detach(lru_slot);
            if let Some(node) = self.free_slot(lru_slot) {
                self.index.remove(&node.key);
                self.current_bytes = self.current_bytes.saturating_sub(node.byte_size);
                self.evictions = self.evictions.saturating_add(1);
                evicted += 1;
                // `node` (and its `Arc<V>`) is dropped right here.
                drop(node);
            }
        }
        evicted
    }

    fn alloc_slot(&mut self, node: Node<V>) -> usize {
        if let Some(slot) = self.free_slots.pop() {
            if let Some(entry) = self.nodes.get_mut(slot) {
                *entry = Some(node);
                return slot;
            }
        }
        let slot = self.nodes.len();
        self.nodes.push(Some(node));
        slot
    }

    fn free_slot(&mut self, slot: usize) -> Option<Node<V>> {
        let node = self.nodes.get_mut(slot)?.take();
        self.free_slots.push(slot);
        node
    }

    fn attach_front(&mut self, slot: usize) {
        let old_head = self.head;
        if let Some(Some(node)) = self.nodes.get_mut(slot) {
            node.prev = None;
            node.next = old_head;
        }
        if let Some(head_idx) = old_head {
            if let Some(Some(head_node)) = self.nodes.get_mut(head_idx) {
                head_node.prev = Some(slot);
            }
        } else {
            self.tail = Some(slot);
        }
        self.head = Some(slot);
    }

    fn detach(&mut self, slot: usize) {
        let (prev, next) = match self.nodes.get(slot).and_then(|n| n.as_ref()) {
            Some(node) => (node.prev, node.next),
            None => return,
        };

        if let Some(prev_idx) = prev {
            if let Some(Some(prev_node)) = self.nodes.get_mut(prev_idx) {
                prev_node.next = next;
            }
        } else {
            self.head = next;
        }

        if let Some(next_idx) = next {
            if let Some(Some(next_node)) = self.nodes.get_mut(next_idx) {
                next_node.prev = prev;
            }
        } else {
            self.tail = prev;
        }

        if let Some(Some(node)) = self.nodes.get_mut(slot) {
            node.prev = None;
            node.next = None;
        }
    }

    fn move_to_front(&mut self, slot: usize) {
        if self.head == Some(slot) {
            return;
        }
        self.detach(slot);
        self.attach_front(slot);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct DropCounter {
        drops: Arc<AtomicUsize>,
    }

    impl Drop for DropCounter {
        fn drop(&mut self) {
            self.drops.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn evicts_least_recently_used_and_drops_arc() {
        let drops = Arc::new(AtomicUsize::new(0));
        let mut cache = LruAssetCache::new(100);

        cache.insert(
            "a",
            Arc::new(DropCounter {
                drops: Arc::clone(&drops),
            }),
            40,
        );
        cache.insert(
            "b",
            Arc::new(DropCounter {
                drops: Arc::clone(&drops),
            }),
            40,
        );
        assert_eq!(cache.current_bytes(), 80);

        // Touch "a" so "b" becomes LRU.
        assert!(cache.get("a").is_some());
        assert!(cache.get("missing").is_none());

        // Inserting "c" (40 bytes) exceeds 100 -> "b" must be evicted and dropped.
        cache.insert(
            "c",
            Arc::new(DropCounter {
                drops: Arc::clone(&drops),
            }),
            40,
        );

        assert!(!cache.contains_key("b"));
        assert!(cache.contains_key("a"));
        assert!(cache.contains_key("c"));
        assert_eq!(cache.current_bytes(), 80);
        assert_eq!(drops.load(Ordering::SeqCst), 1);

        let stats = cache.stats();
        assert_eq!(stats.entries, 2);
        assert_eq!(stats.hits, 1);
        assert_eq!(stats.misses, 1);
        assert_eq!(stats.evictions, 1);
        assert!((stats.hit_rate() - 0.5).abs() < 1e-6);

        cache.clear();
        assert_eq!(cache.len(), 0);
        assert_eq!(cache.current_bytes(), 0);
        assert_eq!(drops.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn handles_replace_remove_and_budget_shrink() {
        let mut cache: LruAssetCache<Vec<u8>> = LruAssetCache::new(128);
        cache.insert("k1", Arc::new(vec![1; 64]), 64);
        cache.insert("k2", Arc::new(vec![2; 64]), 64);
        assert_eq!(cache.current_bytes(), 128);

        let prev = cache.insert("k1", Arc::new(vec![3; 32]), 32);
        assert!(prev.is_some());
        assert_eq!(cache.current_bytes(), 96);

        // Shrinking budget to 40 evicts "k2" (LRU), leaving "k1" (32 bytes).
        let evicted = cache.set_budget_bytes(40);
        assert_eq!(evicted, 1);
        assert!(cache.contains_key("k1"));
        assert!(!cache.contains_key("k2"));
        assert_eq!(cache.current_bytes(), 32);

        let removed = cache.remove("k1");
        assert!(removed.is_some());
        assert!(cache.is_empty());
        assert_eq!(cache.current_bytes(), 0);
    }

    #[test]
    fn oversized_entry_is_not_retained() {
        let mut cache: LruAssetCache<u8> = LruAssetCache::new(50);
        cache.insert("huge", Arc::new(1), 200);
        assert!(cache.is_empty());
        assert_eq!(cache.current_bytes(), 0);
        assert_eq!(cache.evictions(), 1);
    }
}
