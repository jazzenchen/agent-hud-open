//! The lock around the Backend. The collector takes it for every pass and
//! request, sometimes one straight after another for minutes. A plain mutex
//! lets the thread that just released it take it again before a waiting one
//! wakes, so a window's request or the product's worker could wait as long as
//! the collector stayed busy (a panel button answered nothing for over 10 s,
//! 2026-11-28). Here the collector takes its turn only when nobody waits.
//!
//! Nor does it take a turn the moment another holder lets go: the product's
//! worker reads every session's detail one after another after a launch, and
//! a Settings window opening asks several things in a row. With a turn of
//! the collector, seconds long while its data is cold, between each two of
//! them, the worker's first pass took minutes and Settings did not open
//! (2026-12-07). The collector waits `GRACE` after another holder lets go,
//! and never longer than `PATIENCE` in all.
use std::ops::{Deref, DerefMut};
use std::sync::{
    atomic::{AtomicU64, AtomicUsize, Ordering},
    LockResult, Mutex, MutexGuard, PoisonError,
};
use std::time::{Duration, Instant};

/// How long the collector leaves the lock to whoever just held it.
const GRACE: Duration = Duration::from_millis(150);
/// The longest the collector waits for its turn while nobody else holds it.
const PATIENCE: Duration = Duration::from_secs(5);

pub(crate) struct Fair<T> {
    inner: Mutex<T>,
    waiting: AtomicUsize,
    /// When someone other than the collector last let go, in milliseconds
    /// after `started`; 0 while nobody has.
    released: AtomicU64,
    started: Instant,
}

/// The lock held by someone other than the collector: letting go of it
/// starts the collector's grace.
pub(crate) struct Held<'a, T> {
    guard: MutexGuard<'a, T>,
    fair: &'a Fair<T>,
}
impl<T> Deref for Held<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.guard
    }
}
impl<T> DerefMut for Held<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.guard
    }
}
impl<T> Drop for Held<'_, T> {
    fn drop(&mut self) {
        let now = self.fair.now_ms().max(1);
        self.fair.released.store(now, Ordering::Release);
    }
}

impl<T> Fair<T> {
    pub(crate) fn new(value: T) -> Self {
        Self {
            inner: Mutex::new(value),
            waiting: AtomicUsize::new(0),
            released: AtomicU64::new(0),
            started: Instant::now(),
        }
    }
    fn now_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }
    fn held<'a>(&'a self, locked: LockResult<MutexGuard<'a, T>>) -> LockResult<Held<'a, T>> {
        match locked {
            Ok(guard) => Ok(Held { guard, fair: self }),
            Err(poisoned) => Err(PoisonError::new(Held {
                guard: poisoned.into_inner(),
                fair: self,
            })),
        }
    }
    /// Everyone but the collector.
    pub(crate) fn lock(&self) -> LockResult<Held<'_, T>> {
        self.waiting.fetch_add(1, Ordering::AcqRel);
        let guard = self.inner.lock();
        self.waiting.fetch_sub(1, Ordering::AcqRel);
        self.held(guard)
    }
    /// As `lock`, giving up when another holder kept it for all of `wait`.
    pub(crate) fn lock_within(&self, wait: Duration) -> Option<Held<'_, T>> {
        self.waiting.fetch_add(1, Ordering::AcqRel);
        let guard = crate::messages::lock_within(&self.inner, wait);
        self.waiting.fetch_sub(1, Ordering::AcqRel);
        guard.map(|guard| Held { guard, fair: self })
    }
    /// The collector: after everyone who is waiting, and after the grace of
    /// whoever let go last.
    pub(crate) fn lock_last(&self) -> LockResult<MutexGuard<'_, T>> {
        let asked = Instant::now();
        loop {
            loop {
                let released = self.released.load(Ordering::Acquire);
                let quiet = released == 0
                    || self.now_ms().saturating_sub(released) >= GRACE.as_millis() as u64;
                let waited = asked.elapsed() >= PATIENCE;
                if self.waiting.load(Ordering::Acquire) == 0 && (waited || quiet) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            let guard = self.inner.lock();
            // Someone who came while this was being taken goes first too.
            if self.waiting.load(Ordering::Acquire) == 0 {
                return guard;
            }
            drop(guard);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Fair;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc, PoisonError,
    };
    use std::time::{Duration, Instant};

    #[test]
    fn a_waiter_gets_in_between_two_turns_of_a_busy_collector() {
        let lock = Arc::new(Fair::new(0u32));
        let stop = Arc::new(AtomicBool::new(false));
        let (collector_lock, collector_stop) = (Arc::clone(&lock), Arc::clone(&stop));
        // Turn after turn with nothing between them, as a busy collector.
        let collector = std::thread::spawn(move || {
            while !collector_stop.load(Ordering::Acquire) {
                let mut turns = collector_lock
                    .lock_last()
                    .unwrap_or_else(PoisonError::into_inner);
                *turns += 1;
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        std::thread::sleep(Duration::from_millis(50));
        let mut longest = Duration::ZERO;
        let mut turns = 0;
        for _ in 0..20 {
            let asked = Instant::now();
            turns = *lock.lock().unwrap_or_else(PoisonError::into_inner);
            longest = longest.max(asked.elapsed());
        }
        assert!(turns > 0, "the collector had its turns before");
        // Once the asking stops, the collector takes its turns again.
        std::thread::sleep(Duration::from_millis(300));
        assert!(*lock.lock().unwrap_or_else(PoisonError::into_inner) > turns);
        stop.store(true, Ordering::Release);
        collector.join().unwrap();
        // One turn is 20 ms: each ask waits for at most the turn under way.
        assert!(longest < Duration::from_millis(200), "{longest:?}");
    }

    #[test]
    fn requests_one_after_another_go_before_the_collectors_next_turn() {
        let lock = Arc::new(Fair::new(Vec::<&str>::new()));
        let (collector_lock, began) = (Arc::clone(&lock), Arc::new(AtomicBool::new(false)));
        let collector_began = Arc::clone(&began);
        let asker_lock = Arc::clone(&lock);
        // Ten requests with a few milliseconds of work between them, as the
        // product's worker reads one session after another.
        let asker = std::thread::spawn(move || {
            for _ in 0..10 {
                asker_lock
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push("request");
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        std::thread::sleep(Duration::from_millis(2));
        let collector = std::thread::spawn(move || {
            collector_began.store(true, Ordering::Release);
            collector_lock
                .lock_last()
                .unwrap_or_else(PoisonError::into_inner)
                .push("collector");
        });
        asker.join().unwrap();
        collector.join().unwrap();
        assert!(began.load(Ordering::Acquire));
        let order = lock.lock().unwrap_or_else(PoisonError::into_inner).clone();
        assert_eq!(order.last(), Some(&"collector"), "{order:?}");
    }
}
