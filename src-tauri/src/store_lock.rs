//! The store's mutex, timed in development builds (audit P1, plan H5).
//!
//! `AppState.store` is one mutex held during hashing, file work and subprocesses.
//! Before moving that work out of the lock, debug builds measure how long callers
//! wait for it: a wait over `SLOW` prints the waiting call site, the call site that
//! acquired the lock before it, and the wait. Release builds lock directly.
//! Call sites are source locations only; no data from the store is printed.
use std::sync::{LockResult, Mutex, MutexGuard};
#[cfg(debug_assertions)]
use std::{
    panic::Location,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

/// A wait worth reporting: about two frames of a 60 Hz UI.
#[cfg(debug_assertions)]
const SLOW: Duration = Duration::from_millis(30);

pub struct TimedMutex<T> {
    inner: Mutex<T>,
    #[cfg(debug_assertions)]
    stats: Stats,
}

#[cfg(debug_assertions)]
#[derive(Default)]
struct Stats {
    /// Where the current (or last) holder acquired the lock.
    holder: Mutex<Option<&'static Location<'static>>>,
    contended: AtomicU64,
    slow: AtomicU64,
    max_micros: AtomicU64,
}

/// Counts since launch, for the development log.
#[cfg(debug_assertions)]
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub contended: u64,
    pub slow: u64,
    pub max_micros: u64,
}

impl<T> TimedMutex<T> {
    pub fn new(value: T) -> Self {
        Self {
            inner: Mutex::new(value),
            #[cfg(debug_assertions)]
            stats: Stats::default(),
        }
    }

    #[cfg(not(debug_assertions))]
    #[inline]
    pub fn lock(&self) -> LockResult<MutexGuard<'_, T>> {
        self.inner.lock()
    }

    #[cfg(debug_assertions)]
    #[track_caller]
    pub fn lock(&self) -> LockResult<MutexGuard<'_, T>> {
        let caller = Location::caller();
        let result = match self.inner.try_lock() {
            Ok(guard) => Ok(guard),
            Err(std::sync::TryLockError::Poisoned(poisoned)) => Err(poisoned),
            Err(std::sync::TryLockError::WouldBlock) => {
                let holder = *self.stats.holder.lock().unwrap_or_else(|e| e.into_inner());
                let started = Instant::now();
                let result = self.inner.lock();
                self.record(started.elapsed(), caller, holder);
                result
            }
        };
        *self.stats.holder.lock().unwrap_or_else(|e| e.into_inner()) = Some(caller);
        result
    }

    #[cfg(debug_assertions)]
    fn record(
        &self,
        waited: Duration,
        caller: &'static Location<'static>,
        holder: Option<&'static Location<'static>>,
    ) {
        let stats = &self.stats;
        stats.contended.fetch_add(1, Ordering::Relaxed);
        let micros = u64::try_from(waited.as_micros()).unwrap_or(u64::MAX);
        stats.max_micros.fetch_max(micros, Ordering::Relaxed);
        if waited >= SLOW {
            let slow = stats.slow.fetch_add(1, Ordering::Relaxed) + 1;
            eprintln!(
                "[store lock] {caller} waited {} ms for the lock taken at {} ({slow} slow waits, longest {} ms)",
                waited.as_millis(),
                holder.map_or_else(|| "an unknown site".to_owned(), ToString::to_string),
                stats.max_micros.load(Ordering::Relaxed) / 1000,
            );
        }
    }

    #[cfg(debug_assertions)]
    pub fn summary(&self) -> Summary {
        Summary {
            contended: self.stats.contended.load(Ordering::Relaxed),
            slow: self.stats.slow.load(Ordering::Relaxed),
            max_micros: self.stats.max_micros.load(Ordering::Relaxed),
        }
    }
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn uncontended_locks_record_nothing() {
        let lock = TimedMutex::new(1);
        *lock.lock().unwrap() += 1;
        assert_eq!(*lock.lock().unwrap(), 2);
        assert_eq!(lock.summary(), Summary::default());
    }

    #[test]
    fn a_long_wait_is_counted_and_bounded_to_one_record() {
        let lock = Arc::new(TimedMutex::new(0));
        let guard = lock.lock().unwrap();
        let waiter = {
            let lock = Arc::clone(&lock);
            std::thread::spawn(move || *lock.lock().unwrap() += 1)
        };
        // The waiter is blocked behind this guard for at least `SLOW`.
        std::thread::sleep(SLOW + Duration::from_millis(20));
        drop(guard);
        waiter.join().unwrap();
        let summary = lock.summary();
        assert_eq!(summary.contended, 1);
        assert_eq!(summary.slow, 1);
        assert!(summary.max_micros >= SLOW.as_micros() as u64);
        assert_eq!(*lock.lock().unwrap(), 1);
    }

    #[test]
    fn a_poisoned_lock_is_still_reported_as_poisoned() {
        let lock = Arc::new(TimedMutex::new(0));
        let poisoner = Arc::clone(&lock);
        let _ = std::thread::spawn(move || {
            let _guard = poisoner.lock().unwrap();
            panic!("poison");
        })
        .join();
        assert!(lock.lock().is_err());
    }
}

#[cfg(all(test, debug_assertions))]
#[test]
#[ignore = "manual 64 MiB contention measurement"]
fn measure_snapshot_contention() {
    let path = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    std::fs::File::create_new(&path)
        .unwrap()
        .set_len(64 * 1024 * 1024)
        .unwrap();
    let store = TimedMutex::new(md_store::Store::open(":memory:").unwrap());
    std::thread::scope(|scope| {
        let guard = store.lock().unwrap();
        let reader = scope.spawn(|| store.lock().unwrap().settings().unwrap());
        md_os::offline::hash(&path).unwrap();
        drop(guard);
        reader.join().unwrap();
    });
    eprintln!("64 MiB snapshot held under lock: {:?}", store.summary());
    let separate = TimedMutex::new(md_store::Store::open(":memory:").unwrap());
    std::thread::scope(|scope| {
        let reader = scope.spawn(|| separate.lock().unwrap().settings().unwrap());
        md_os::offline::hash(&path).unwrap();
        reader.join().unwrap();
    });
    eprintln!("64 MiB snapshot outside lock: {:?}", separate.summary());
    std::fs::remove_file(path).unwrap();
}
