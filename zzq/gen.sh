# The real file, with its lock, threads, clock and oneshot replaced by the model's.
set -e
sed -e 's|^use std::sync::{Mutex, MutexGuard, PoisonError};|use crate::rt::sync::{Mutex, MutexGuard}; use std::sync::PoisonError;|' \
    -e 's|^use std::time::{Duration, Instant};|use std::time::Duration; use crate::shim::Instant;|' \
    -e 's|^use tokio::sync::oneshot;|use crate::shim::oneshot;|' \
    -e 's|std::thread::Builder|crate::shim::Builder|' \
    -e 's|use std::panic::{AssertUnwindSafe, catch_unwind};|use std::panic::AssertUnwindSafe; use crate::shim::caught as catch_unwind;|' \
    -e 's|state: Mutex::default(),|state: Mutex::new(State::default()),|' \
    -e '/^#\[cfg(test)\]/,$d' -e 's|^//!|//|' ../rullst-core/src/work_queue.rs > src/work_queue.rs
cat >> src/work_queue.rs <<'R'
impl WorkQueue { pub fn peek(&self) -> (usize, usize) { let s = self.lock(); (s.waiting.len(), s.threads) } }
R
# A copy with the classic mistake: the last look at the queue and the count of threads in two steps.
sed -e 's|            state.threads -= 1;|            drop(state); self.lock().threads -= 1;|' src/work_queue.rs > src/broken.rs
! cmp -s src/work_queue.rs src/broken.rs
grep -c 'crate::' src/work_queue.rs
