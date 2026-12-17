//! Per-key single-flight construction without keeping driver objects alive.
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};

pub(super) struct WeakCache<T> {
    entries: Mutex<HashMap<String, Arc<Mutex<Weak<T>>>>>,
}

impl<T> WeakCache<T> {
    pub(super) fn new() -> Self { Self { entries: Mutex::new(HashMap::new()) } }

    pub(super) fn get_or_try_insert<E>(&self, key: &str, make: impl FnOnce() -> Result<T, E>) -> Result<Arc<T>, E> {
        let slot = {
            let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
            if entries.len() >= 4096 {
                // Never remove an entry another builder is about to lock.
                entries.retain(|_, slot| Arc::strong_count(slot) > 1
                    || slot.try_lock().map_or(true, |value| value.strong_count() > 0));
            }
            entries.entry(key.to_owned()).or_insert_with(|| Arc::new(Mutex::new(Weak::new()))).clone()
        };
        let mut value = slot.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(value) = value.upgrade() { return Ok(value); }
        let made = Arc::new(make()?);
        *value = Arc::downgrade(&made);
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn simultaneous_builders_share_one_value_and_expired_values_reload() {
        let cache = WeakCache::new();
        let calls = AtomicUsize::new(0);
        let values = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..8).map(|_| scope.spawn(|| cache.get_or_try_insert("same", || {
                calls.fetch_add(1, Ordering::SeqCst);
                Ok::<_, ()>(42)
            }).unwrap())).collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect::<Vec<_>>()
        });
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(values.iter().all(|v| Arc::ptr_eq(v, &values[0])));
        let weak = Arc::downgrade(&values[0]);
        drop(values);
        assert!(weak.upgrade().is_none());
        assert_eq!(*cache.get_or_try_insert("same", || Ok::<_, ()>(43)).unwrap(), 43);
    }

    #[test]
    fn failed_creation_is_retryable_and_distinct_keys_do_not_alias() {
        let cache = WeakCache::new();
        assert!(cache.get_or_try_insert("a", || Err::<usize, _>(())).is_err());
        let a = cache.get_or_try_insert("a", || Ok::<_, ()>(1)).unwrap();
        let b = cache.get_or_try_insert("b", || Ok::<_, ()>(2)).unwrap();
        assert!(!Arc::ptr_eq(&a, &b));
    }
}
