//! One scoped development-store cache. The caller reauthorizes, locks storage
//! and checks the actual owner-only file identity before accessing this cache.
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;
const CAPACITY: usize = 32;
const TTL: Duration = Duration::from_secs(1);
#[derive(Default)]
pub(super) struct Cache {
    stamp: Option<[u64; 7]>,
    entries: BTreeMap<String, (Instant, Zeroizing<String>)>,
}
impl Cache {
    pub fn clear(&mut self) {
        self.entries.clear();
        self.stamp = None;
    }
    pub fn observe(&mut self, stamp: Option<[u64; 7]>) {
        if stamp.is_none() || self.stamp != stamp {
            self.clear();
        }
        self.stamp = stamp;
        self.entries
            .retain(|_, (created, _)| created.elapsed() < TTL);
    }
    pub fn get(&mut self, name: &str) -> Option<String> {
        self.entries
            .get(name)
            .filter(|(created, _)| created.elapsed() < TTL)
            .map(|(_, value)| value.as_str().to_owned())
    }
    pub fn insert(&mut self, name: &str, value: &str) {
        if self.stamp.is_none() {
            return;
        }
        if self.entries.len() >= CAPACITY
            && !self.entries.contains_key(name)
            && let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, (created, _))| *created)
                .map(|(key, _)| key.clone())
        {
            self.entries.remove(&oldest);
        }
        self.entries.insert(
            name.to_owned(),
            (Instant::now(), Zeroizing::new(value.to_owned())),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retained_values_are_bounded_and_expired_values_are_unavailable() {
        let mut cache = Cache::default();
        cache.observe(Some([1; 7]));
        for n in 0..100 {
            cache.insert(&format!("handle-{n}"), "fixture");
        }
        assert_eq!(cache.entries.len(), CAPACITY);
        let (created, _) = cache.entries.get_mut("handle-99").unwrap();
        *created = Instant::now() - TTL;
        assert!(cache.get("handle-99").is_none());
        cache.observe(Some([2; 7]));
        assert!(cache.entries.is_empty());
        cache.insert("removed", "fixture");
        cache.observe(None);
        assert!(cache.get("removed").is_none());
    }
}
