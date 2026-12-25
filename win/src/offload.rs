//! Lazily started blocking worker shared by the file and mount layers.
//!
//! Calls that can park for a redirector timeout, such as opening a path on a
//! network share, listing a directory or enumerating the volume table, run on
//! this worker instead of the event loop. A loop that only submits inline work
//! never starts it, and the first blocking call creates the thread the loop
//! later joins during shutdown.

#![expect(
  clippy::disallowed_methods,
  reason = "this module owns the one blocking worker that absorbs redirector timeouts"
)]

use core::{
  any::Any,
  hint,
  marker::PhantomData,
  mem::{self, replace},
  pin::Pin,
  sync::atomic::{AtomicBool, Ordering},
  task::{Context, Poll, Waker},
};
#[cfg(feature = "fs")]
use std::os::windows::io::{AsRawHandle, OwnedHandle};
use std::{
  cell::RefCell,
  future::Future,
  io,
  panic::{AssertUnwindSafe, catch_unwind},
  rc::{Rc, Weak},
  sync::Arc,
  thread::{self, JoinHandle},
};

use hio_queue::{RawQueue, SpscSeg, park::Doorbell};
use hio_trait::{AuxDrain, IoDriver, IoError, IoResult, RemoteWake};
#[cfg(feature = "fs")]
use windows_sys::Win32::Foundation::HANDLE;

use crate::{iocp::WinDriver, topo::apply_worker_qos, wake::WinWake};

/// Message returned when the offload worker no longer accepts a job.
const TXT_WORKER_STOPPED: &str = "offload worker stopped";

/// Message recorded when an offload job panicked.
const TXT_OFFLOAD_PANICKED: &str = "offload worker panicked";

/// Message returned when an offload result has an unexpected type.
const TXT_RESULT_MISMATCH: &str = "offload result type mismatch";

/// Raw handle value sent to the worker beside a job.
#[cfg(feature = "fs")]
pub(crate) struct OffloadHandle(HANDLE);

// SAFETY: the value only reaches the offload worker, and every job that carries
// it also travels with a payload holding the owning handle open until the job
// completes or its orphan drops.
#[cfg(feature = "fs")]
unsafe impl Send for OffloadHandle {}

#[cfg(feature = "fs")]
impl OffloadHandle {
  /// Raw handle value of `handle`'s owner.
  #[inline]
  pub(crate) fn new(handle: &Rc<OwnedHandle>) -> Self {
    Self(handle.as_raw_handle())
  }

  /// Raw handle value handed to the worker.
  #[inline]
  pub(crate) fn raw(self) -> HANDLE {
    self.0
  }
}

/// Result one offload job produced on the worker.
type JobOutcome = Result<Box<dyn Any + Send>, IoError>;

/// Worker-side body of one offload job.
type JobRun = Box<dyn FnOnce() -> JobOutcome + Send>;

/// One job handed to the offload worker.
struct OffloadJob {
  /// Slot the completion belongs to.
  id: usize,
  /// Work the worker runs.
  run: JobRun,
}

/// One finished job waiting for the loop to harvest it.
struct OffloadDone {
  /// Slot the completion belongs to.
  id: usize,
  /// Outcome the worker produced.
  outcome: JobOutcome,
}

/// Result and waker of one reserved slot.
struct Slot {
  /// Outcome once the job reported it.
  outcome: Option<JobOutcome>,
  /// Task waiting for the outcome.
  waker: Option<Waker>,
  /// Payload of a cancelled future, kept alive until its completion.
  orphan: Option<Box<dyn Any>>,
}

impl Slot {
  /// Creates a slot without an outcome or a waiter.
  #[inline]
  fn new() -> Self {
    Self {
      outcome: None,
      waker: None,
      orphan: None,
    }
  }
}

/// Loop-side state of the offload worker.
struct OffloadState {
  /// Slot of each identifier, empty while the identifier is free.
  slot_li: Vec<Option<Slot>>,
  /// Free identifiers ready for reuse.
  free_li: Vec<usize>,
  /// Slots currently owned by a caller.
  live_cnt: usize,
  /// Payloads waiting for a completion.
  orphan_cnt: usize,
  /// Waker list of the last harvest, reused by the next one.
  waker_buf: Vec<Waker>,
  /// Payload list of the last harvest, reused by the next one.
  release_buf: Vec<Box<dyn Any>>,
}

impl OffloadState {
  /// Creates the empty loop-side state.
  #[inline]
  fn new() -> Self {
    Self {
      slot_li: Vec::new(),
      free_li: Vec::new(),
      live_cnt: 0,
      orphan_cnt: 0,
      waker_buf: Vec::new(),
      release_buf: Vec::new(),
    }
  }

  /// Reserves one slot and reports its identifier.
  fn alloc(&mut self) -> usize {
    let id = match self.free_li.pop() {
      Some(id) => id,
      None => {
        self.slot_li.push(None);
        self.slot_li.len() - 1
      }
    };
    self.slot_li[id] = Some(Slot::new());
    self.live_cnt += 1;
    id
  }

  /// Returns `id` to the free list and reports whether it was live.
  fn release(&mut self, id: usize) -> bool {
    let Some(entry) = self.slot_li.get_mut(id) else {
      return false;
    };
    if entry.take().is_some() {
      self.live_cnt -= 1;
      self.free_li.push(id);
      return true;
    }
    false
  }

  /// Reports whether `id` still names a reserved slot.
  #[inline]
  fn is_live(&self, id: usize) -> bool {
    matches!(self.slot_li.get(id), Some(Some(_)))
  }

  /// Takes the outcome of `id` and releases the slot.
  fn take_outcome(&mut self, id: usize) -> Option<JobOutcome> {
    let outcome = self.slot_li.get_mut(id)?.as_mut()?.outcome.take()?;
    self.release(id);
    Some(outcome)
  }

  /// Parks `waker` until the outcome of `id` arrives.
  ///
  /// Returns the displaced waker so the caller releases it after the state
  /// borrow ends: a waker destructor is user code and may re-enter the driver.
  fn park_waker(&mut self, id: usize, waker: &Waker) -> Option<Waker> {
    let slot = self.slot_li.get_mut(id).and_then(Option::as_mut)?;
    match &slot.waker {
      // A repeated poll from the same task keeps the parked clone instead of
      // cloning and dropping one per turn.
      Some(cur) if cur.will_wake(waker) => None,
      _ => slot.waker.replace(waker.clone()),
    }
  }

  /// Settles the slot of a cancelled future in one borrow.
  ///
  /// A ready outcome releases the slot and comes back to the caller, which drops
  /// it outside the borrow. Otherwise the payload waits beside the slot until
  /// the completion drain releases it on this thread. The second return value is
  /// the waker the cancellation displaced, which the caller releases after the
  /// borrow ends.
  fn abandon<O: 'static>(&mut self, id: usize, owner: O) -> (Option<JobOutcome>, Option<Waker>) {
    let Some(slot) = self.slot_li.get_mut(id).and_then(Option::as_mut) else {
      return (None, None);
    };
    let (outcome, displaced, first_orphan) = match slot.outcome.take() {
      Some(outcome) => (Some(outcome), None, false),
      None => {
        let first_orphan = slot.orphan.is_none();
        slot.orphan = Some(Box::new(owner));
        // The cancelled future has no reader, so its waker leaves the slot
        // with this call instead of dropping inside the borrow.
        (None, slot.waker.take(), first_orphan)
      }
    };
    if outcome.is_some() {
      self.release(id);
    } else if first_orphan {
      self.orphan_cnt += 1;
    }
    (outcome, displaced)
  }

  /// Publishes one outcome to its slot.
  ///
  /// A slot whose future was cancelled has no reader, so it returns to the free
  /// list here and both the parked payload and the produced value leave through
  /// `release_li`, which the caller drops after the borrow ends.
  fn complete(
    &mut self,
    id: usize,
    outcome: JobOutcome,
    waker_li: &mut Vec<Waker>,
    release_li: &mut Vec<Box<dyn Any>>,
  ) -> bool {
    let Some(slot) = self.slot_li.get_mut(id).and_then(Option::as_mut) else {
      return false;
    };
    let orphan = match slot.orphan.take() {
      Some(orphan) => Some(orphan),
      None => {
        slot.outcome = Some(outcome);
        if let Some(waker) = slot.waker.take() {
          waker_li.push(waker);
        }
        return true;
      }
    };
    if let Some(orphan) = orphan {
      self.orphan_cnt -= 1;
      self.release(id);
      release_li.push(orphan);
      if let Ok(value) = outcome {
        release_li.push(value);
      }
    }
    true
  }
}

/// Unbounded lock-free job queue shared with the offload worker via `hio_queue`.
struct JobPipe {
  queue: SpscSeg<OffloadJob>,
  bell: Doorbell,
  closed: AtomicBool,
}

impl JobPipe {
  fn new() -> Self {
    Self {
      queue: SpscSeg::new(),
      bell: Doorbell::new(),
      closed: AtomicBool::new(false),
    }
  }

  #[inline]
  fn push(&self, job: OffloadJob) {
    // SAFETY: the loop side is the sole producer of this pipe.
    unsafe { self.queue.push(job) };
    self.bell.ring();
  }

  /// Pops the next job; only the offload worker consumes this pipe.
  #[inline]
  fn pop(&self) -> Option<OffloadJob> {
    // SAFETY: the worker thread is the sole consumer of `queue`.
    unsafe { self.queue.try_pop() }
  }

  fn close(&self) {
    self.closed.store(true, Ordering::Release);
    self.bell.ring();
  }

  fn pop_wait(&self) -> Option<OffloadJob> {
    loop {
      if let Some(job) = self.pop() {
        return Some(job);
      }
      if self.closed.load(Ordering::Acquire) {
        return self.pop();
      }
      self.bell.arm();
      if let Some(job) = self.pop() {
        self.bell.disarm();
        return Some(job);
      }
      if self.closed.load(Ordering::Acquire) {
        self.bell.disarm();
        return self.pop();
      }
      self.bell.wait_if_armed();
      self.bell.disarm();
    }
  }
}

impl WinDriver {
  /// Offload worker of this loop, when one was ever created.
  pub(crate) fn find_offload(&self) -> Option<Rc<Offload>> {
    self.inner().borrow().offload.clone()
  }

  /// Offload worker of this loop, created on first use.
  pub(crate) fn offload(&self) -> IoResult<Rc<Offload>> {
    if let Some(offload) = self.find_offload() {
      return Ok(offload);
    }
    let wake = self.local_wake();
    let offload = Offload::new(wake);
    self.register_aux_drain(Rc::downgrade(&offload) as Weak<dyn AuxDrain>);
    self.inner().borrow_mut().offload = Some(offload.clone());
    Ok(offload)
  }
}

/// Lazily started single-thread worker that runs blocking file calls.
///
/// The loop owns every slot and every payload; the worker only receives a boxed
/// closure and returns its outcome through lock-free `hio_queue::SpscSeg`
/// queues, so no standard mutex or channel sits on the path. The worker thread
/// itself is created on the first job that really has to leave the loop, so an
/// inline open or a loop that only submits inline work never starts one.
pub(crate) struct Offload {
  /// Jobs the loop hands to the worker.
  job_pipe: Option<Arc<JobPipe>>,
  /// Outcomes the worker reports back to the loop.
  done_rx: Arc<SpscSeg<OffloadDone>>,
  /// Slots and payloads owned by the loop.
  state: RefCell<OffloadState>,
  /// Worker thread, created on demand and joined before the state is released.
  worker: RefCell<Option<JoinHandle<()>>>,
  /// Wake handle the worker rings after a job and the spawn path needs.
  wake: WinWake,
}

impl Offload {
  /// Creates the loop-side handle without starting the worker.
  pub(crate) fn new(wake: WinWake) -> Rc<Self> {
    Rc::new(Self {
      job_pipe: Some(Arc::new(JobPipe::new())),
      done_rx: Arc::new(SpscSeg::<OffloadDone>::new()),
      state: RefCell::new(OffloadState::new()),
      worker: RefCell::new(None),
      wake,
    })
  }

  /// Starts the worker thread when the handle owns none yet.
  fn ensure_worker(&self) -> IoResult<()> {
    let mut worker = self.worker.borrow_mut();
    if worker.is_some() {
      return Ok(());
    }
    let Some(pipe) = self.job_pipe.as_ref() else {
      return Err(offload_stopped());
    };
    let job_pipe = Arc::clone(pipe);
    let done_tx = Arc::clone(&self.done_rx);
    let wake = self.wake.clone();
    let spawned = thread::Builder::new()
      .name("hio-win-fs".into())
      .spawn(move || {
        // The worker asks the process policy at spawn time: a loop that trades
        // execution speed for power, or a process that opted into EcoQoS, gets
        // a worker off the performance cores.
        let _ = apply_worker_qos();
        worker_loop(&job_pipe, &done_tx, &wake);
      })?;
    *worker = Some(spawned);
    Ok(())
  }

  /// Hands one job to the worker and returns its future.
  fn run<O: 'static, T: Send + 'static>(
    self: &Rc<Self>,
    owner: O,
    f: impl FnOnce() -> IoResult<T> + Send + 'static,
  ) -> OffloadFuture<T, O> {
    let id = self.state.borrow_mut().alloc();
    let run: JobRun = Box::new(move || f().map(|value| Box::new(value) as Box<dyn Any + Send>));
    let post_err = match self.send(OffloadJob { id, run }) {
      Ok(()) => None,
      Err(err) => {
        // The worker is already gone; the slot never reached it, so it returns
        // now and the first poll reports the failure.
        self.state.borrow_mut().release(id);
        Some(err)
      }
    };
    OffloadFuture::new(self, id, owner, post_err)
  }

  /// Runs `f` on the worker while `owner` keeps its resources alive.
  #[cfg(feature = "fs")]
  pub(crate) async fn run_blocking_with<O: 'static, T: Send + 'static>(
    self: &Rc<Self>,
    owner: O,
    f: impl FnOnce() -> IoResult<T> + Send + 'static,
  ) -> (IoResult<T>, O) {
    self.run(owner, f).await
  }

  /// Runs `f` on the worker and awaits its result.
  pub(crate) async fn run_blocking<T: Send + 'static>(
    self: &Rc<Self>,
    f: impl FnOnce() -> IoResult<T> + Send + 'static,
  ) -> IoResult<T> {
    self.run((), f).await.0
  }

  /// Sends one job to the worker, starting it when this is the first job.
  #[inline]
  fn send(&self, job: OffloadJob) -> IoResult<()> {
    let Some(pipe) = self.job_pipe.as_ref() else {
      return Err(offload_stopped());
    };
    if pipe.closed.load(Ordering::Acquire) {
      return Err(offload_stopped());
    }
    self.ensure_worker()?;
    pipe.push(job);
    Ok(())
  }

  /// Slots a caller still owns.
  #[cfg(feature = "test-support")]
  #[inline]
  #[cfg(feature = "fs")]
  pub(crate) fn pending_cnt(&self) -> usize {
    self.state.borrow().live_cnt
  }

  /// Payloads of cancelled futures still waiting for their completion.
  #[cfg(feature = "test-support")]
  #[inline]
  #[cfg(feature = "fs")]
  pub(crate) fn orphan_cnt(&self) -> usize {
    self.state.borrow().orphan_cnt
  }
}

impl Drop for Offload {
  fn drop(&mut self) {
    // Closing the job pipe wakes the worker so it finishes any queued job and
    // exits; the join then runs on this thread before any slot is released.
    if let Some(pipe) = self.job_pipe.take() {
      pipe.close();
    }
    if let Some(worker) = self.worker.get_mut().take() {
      let _ = worker.join();
    }
  }
}

impl AuxDrain for Offload {
  fn drain(&self) -> usize {
    // Payloads and wakers leave the state borrow before they are touched: a
    // payload destructor may call back into the driver. Every list comes out of
    // the state instead of being allocated per drain, so a turn that harvests
    // nothing moves a few empty vectors and a busy loop reuses the capacity it
    // already grew.
    let (mut release_li, mut waker_li, done_cnt) = {
      let mut state = self.state.borrow_mut();
      let mut release_li = mem::take(&mut state.release_buf);
      let mut waker_li = mem::take(&mut state.waker_buf);
      let mut done_cnt = 0;
      // SAFETY: `Offload::drain_done` is the sole consumer of `done_rx`.
      while let Some(done) = unsafe { self.done_rx.try_pop() } {
        done_cnt +=
          usize::from(state.complete(done.id, done.outcome, &mut waker_li, &mut release_li));
      }
      (release_li, waker_li, done_cnt)
    };
    // Dropping the list releases every payload, which may re-enter the driver.
    release_li.clear();
    // An empty harvest wakes nothing, so an idle turn costs one empty loop.
    for waker in waker_li.drain(..) {
      waker.wake();
    }
    // A destructor or waker may have drained re-entrantly and installed its own
    // buffers, so an emptied slot is the only one this turn refills.
    let mut state = self.state.borrow_mut();
    if state.release_buf.capacity() == 0 {
      state.release_buf = release_li;
    }
    if state.waker_buf.capacity() == 0 {
      state.waker_buf = waker_li;
    }
    done_cnt
  }
}

/// Error reported when the offload worker no longer accepts a job.
#[inline]
fn offload_stopped() -> IoError {
  IoError::from(io::Error::other(TXT_WORKER_STOPPED))
}

/// Polls the job queue this many times before the worker parks.
///
/// A caller that opens one file and immediately issues another hands the second
/// job over within a few hundred nanoseconds, so a short spin keeps the worker
/// from arming and disarming its doorbell once per job.
const JOB_SPIN_CNT: u32 = 64;

/// Takes a queued job, spinning briefly so a burst never parks the worker
/// between two submissions.
fn spin_job(job_pipe: &JobPipe) -> Option<OffloadJob> {
  for _ in 0..JOB_SPIN_CNT {
    if let Some(job) = job_pipe.pop() {
      return Some(job);
    }
    if job_pipe.closed.load(Ordering::Acquire) {
      return job_pipe.pop();
    }
    hint::spin_loop();
  }
  None
}

/// Runs one job on the worker and reports its outcome.
fn worker_loop(job_pipe: &JobPipe, done_tx: &SpscSeg<OffloadDone>, wake: &WinWake) {
  loop {
    let job = match spin_job(job_pipe) {
      Some(job) => Some(job),
      None => job_pipe.pop_wait(),
    };
    let Some(job) = job else {
      return;
    };
    // A panicking operation must still report a completion, otherwise its slot
    // and payload would never be released.
    let outcome = match catch_unwind(AssertUnwindSafe(job.run)) {
      Ok(outcome) => outcome,
      Err(_) => Err(IoError::from(io::Error::other(TXT_OFFLOAD_PANICKED))),
    };
    // SAFETY: this worker is the sole producer of the done queue.
    unsafe {
      done_tx.push(OffloadDone {
        id: job.id,
        outcome,
      });
    }
    let _ = wake.wake();
  }
}

/// Future of one offload job.
///
/// The payload travels with the future and, when the future is dropped before
/// the completion, with the orphan entry that the loop releases afterwards, so
/// a file handle or path the job needs stays alive across a cancellation.
#[must_use = "dropping the future leaves the job running to completion"]
/// Progress of one [`OffloadFuture`].
enum OffloadState<O> {
  /// Posting the job failed up front; the first poll hands the error and payload back.
  PostErr { err: IoError, owner: O },
  /// Job queued on the worker; the future holds the payload until completion.
  Pending(O),
  /// Resolved; the future must not be polled again.
  Done,
}

struct OffloadFuture<T: 'static, O: 'static> {
  /// Worker the slot belongs to.
  offload: Rc<Offload>,
  /// Identifier of the reserved slot.
  id: usize,
  /// State-machine progress and caller payload.
  state: OffloadState<O>,
  /// Result type rebuilt from the type-erased outcome.
  _result: PhantomData<fn() -> T>,
}

impl<T: 'static, O: 'static> OffloadFuture<T, O> {
  /// Wraps one reserved slot.
  #[inline]
  fn new(offload: &Rc<Offload>, id: usize, owner: O, post_err: Option<IoError>) -> Self {
    let state = match post_err {
      Some(err) => OffloadState::PostErr { err, owner },
      None => OffloadState::Pending(owner),
    };
    Self {
      offload: Rc::clone(offload),
      id,
      state,
      _result: PhantomData,
    }
  }
}

// The future never pins its payload, so the whole value may move even after it
// was pinned.
impl<T: 'static, O: 'static> Unpin for OffloadFuture<T, O> {}

impl<T: 'static, O: 'static> Future for OffloadFuture<T, O> {
  type Output = (IoResult<T>, O);

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let owner = match replace(&mut this.state, OffloadState::Done) {
      OffloadState::PostErr { err, owner } => return Poll::Ready((Err(err), owner)),
      OffloadState::Pending(owner) => owner,
      OffloadState::Done => panic!("an offload future is not polled after it completed"),
    };
    let (outcome, displaced) = {
      let mut state = this.offload.state.borrow_mut();
      match state.take_outcome(this.id) {
        Some(outcome) => (Some(outcome), None),
        None if state.is_live(this.id) => (None, state.park_waker(this.id, cx.waker())),
        None => (
          Some(Err(IoError::from(io::Error::other(TXT_WORKER_STOPPED)))),
          None,
        ),
      }
    };
    // The replaced waker is user code, so it leaves the state borrow first.
    drop(displaced);
    let Some(outcome) = outcome else {
      this.state = OffloadState::Pending(owner);
      return Poll::Pending;
    };
    let result = outcome.and_then(|value| {
      value
        .downcast::<T>()
        .map(|boxed| *boxed)
        .map_err(|_| IoError::from(io::Error::other(TXT_RESULT_MISMATCH)))
    });
    Poll::Ready((result, owner))
  }
}

impl<T: 'static, O: 'static> Drop for OffloadFuture<T, O> {
  fn drop(&mut self) {
    let OffloadState::Pending(owner) = replace(&mut self.state, OffloadState::Done) else {
      return;
    };
    // One borrow settles the slot: a ready outcome releases it here, while a
    // job still on the worker parks the payload until its completion drain.
    let (arrived, displaced) = self.offload.state.borrow_mut().abandon(self.id, owner);
    // Both leave the borrow before they are touched: a replaced waker and a
    // ready outcome are user code and may re-enter the driver.
    drop(displaced);
    drop(arrived);
  }
}
