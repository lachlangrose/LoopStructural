//! Thread pools for the fault kernel.
//!
//! The crate keeps no global pool. A `PoolSet` is a value that an owner holds (for example an
//! `Engine`). Code that runs inside a pool of an owner uses this pool. Code that runs outside
//! any pool makes a pool for the one call.

use std::sync::{Arc, Mutex};

/// The thread pools of one owner, one for each thread count.
///
/// Two owners never share a pool.
#[derive(Debug, Default)]
pub struct PoolSet {
    pools: Mutex<Vec<(usize, Arc<rayon::ThreadPool>)>>,
}

impl PoolSet {
    /// Make an empty set.
    pub const fn new() -> Self {
        PoolSet {
            pools: Mutex::new(Vec::new()),
        }
    }

    /// Return the pool for `threads` threads. Zero means all cores.
    /// The set keeps one pool for each thread count.
    pub fn get(
        &self,
        threads: usize,
    ) -> Result<Arc<rayon::ThreadPool>, rayon::ThreadPoolBuildError> {
        let mut pools = self.pools.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, p)) = pools.iter().find(|(n, _)| *n == threads) {
            return Ok(p.clone());
        }
        let pool = Arc::new(
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()?,
        );
        pools.push((threads, pool.clone()));
        Ok(pool)
    }

    /// Run `f` in the pool for `threads` threads. If the pool cannot be made, run `f` here.
    pub fn install<R: Send>(&self, threads: usize, f: impl FnOnce() -> R + Send) -> R {
        match self.get(threads) {
            Ok(pool) => pool.install(f),
            Err(_) => f(),
        }
    }
}

/// Run `f` so that the parallel iterators in it use a pool.
///
/// If the caller already runs in a pool (for example the pool of an `Engine`), `f` uses this
/// pool and `threads` is not used. Otherwise the function makes a pool of `threads` threads
/// (zero means all cores) for this one call. If this fails, `f` runs here.
pub fn scoped<R: Send>(threads: usize, f: impl FnOnce() -> R + Send) -> R {
    if rayon::current_thread_index().is_some() {
        return f();
    }
    match rayon::ThreadPoolBuilder::new().num_threads(threads).build() {
        Ok(pool) => pool.install(f),
        Err(_) => f(),
    }
}
