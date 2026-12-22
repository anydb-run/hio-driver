//! Teardown of the blocking disk pool.

#![cfg(all(unix, not(miri)))]

use core::{
  pin::pin,
  sync::atomic::{AtomicBool, Ordering},
  task::{Context, Waker},
};
use std::{
  cell::Cell,
  rc::Rc,
  sync::{Arc, Mutex, PoisonError},
  thread,
  time::{Duration, Instant},
};

use hio_fsblock::{__cap_iov_lens, FsPool, detached_worker_cnt};
use hio_trait::{IoResult, RemoteWake};

/// Serializes the tests that observe the process-wide detach counter.
///
/// [`detached_worker_cnt`] counts workers across the whole process, so any test
/// that measures a delta must not run beside another test that detaches a
/// worker. Every test touching that counter takes this lock, which keeps a
/// future test from masking the increment this one expects.
#[expect(
  clippy::disallowed_types,
  reason = "a test-only lock serializes the process-wide detach counter, never library code"
)]
static DETACH_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn iov_cap_shortens_the_segment_crossing_the_limit() {
  let lens: Vec<usize> = (0..10).map(|idx| 1000 + idx).collect();
  // The cap lands inside the second segment: it ends at exactly the limit and
  // the table drops every later entry.
  assert_eq!(__cap_iov_lens(&lens, 1500), vec![1000, 500]);
  // A table already below the cap keeps every segment untouched.
  assert_eq!(__cap_iov_lens(&lens[..2], 1 << 20), vec![1000, 1001]);
}

/// Wake handle of a pool that no loop drives.
#[derive(Clone, Copy)]
struct NopWake;

impl RemoteWake for NopWake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

/// Owner that reports its release, standing in for a descriptor or a buffer.
struct DropProbe(Rc<Cell<bool>>);

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.0.set(true);
  }
}

/// Blocks until `flag` is set, so a stuck worker fails the test instead of
/// hanging it.
fn wait_flag(flag: &AtomicBool) {
  let deadline = Instant::now() + Duration::from_secs(10);
  while !flag.load(Ordering::Acquire) {
    assert!(Instant::now() < deadline, "the disk worker did not start");
    thread::sleep(Duration::from_millis(1));
  }
}

#[test]
fn detach_leaks_the_payload_a_running_job_still_uses() {
  // Hold the serialization lock for the whole measurement so no concurrent test
  // can move the process-wide detach counter.
  let _guard = DETACH_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
  let pool = FsPool::start(NopWake, "hio-fsblock-detach-test").expect("start pool");
  let started = Arc::new(AtomicBool::new(false));
  let release = Arc::new(AtomicBool::new(false));
  let dropped = Rc::new(Cell::new(false));
  let worker_started = Arc::clone(&started);
  let worker_release = Arc::clone(&release);
  {
    let fut = pool.run_blocking_with(DropProbe(Rc::clone(&dropped)), move || {
      worker_started.store(true, Ordering::Release);
      // Hold the worker inside the call past the teardown wait.
      while !worker_release.load(Ordering::Acquire) {
        thread::sleep(Duration::from_millis(1));
      }
      Ok(7u32)
    });
    let mut fut = pin!(fut);
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_pending(), "the task blocks");
    wait_flag(&started);
  }
  // The future dropped above and parked its slot owner beside the cancelled
  // slot, which the worker is now using for this very job.
  let detached_before = detached_worker_cnt();
  // The worker is still inside the closure, so teardown can only detach it.
  drop(pool);
  assert_eq!(
    detached_worker_cnt(),
    detached_before + 1,
    "teardown must detach exactly the worker stuck in a blocking call"
  );
  // Releasing the payload here would free the result slot the detached worker
  // writes and the descriptor or buffer it reads.
  assert!(!dropped.get(), "the cancelled payload must stay alive");
  release.store(true, Ordering::Release);
  thread::sleep(Duration::from_millis(20));
  assert!(
    !dropped.get(),
    "the leaked payload outlives the detached call"
  );
}

#[test]
fn idle_open_buffers_are_released_while_a_job_is_live() {
  let pool = FsPool::start(NopWake, "hio-fsblock-reclaim-test").expect("start pool");
  // A live slot and two recycled boxes: the boxes are not addressed by slot
  // index, so an idle pass must release them even though a job is in flight.
  let key = pool.__seed_idle_reclaim();
  assert!(
    pool.has_dirty_reclaim(),
    "recycled buffers are reclaimable state"
  );
  pool.reclaim_idle(0);
  let (path_empty, iov_empty) = pool.__idle_pools_empty();
  assert!(
    path_empty,
    "an idle path box must not wait for the last job"
  );
  assert!(
    iov_empty,
    "an idle iovec table must not wait for the last job"
  );
  assert!(pool.__free_slot(key));
  // The live slot alone was active work, so the drained pool now reports
  // clean and the one idle page goes back to the allocator.
  pool.reclaim_idle(u64::MAX / 2);
  assert!(
    !pool.has_dirty_reclaim(),
    "a drained pool must not arm the reclaim deadline"
  );
}
