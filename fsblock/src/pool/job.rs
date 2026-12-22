use super::*;

/// Path buffer parked in the idle pool of the core.
///
/// The wrapper keeps the idle list a vector of pointers; storing the inline
/// table by value would move 256 bytes through every take and return.
pub(crate) struct IdlePath(pub(super) Box<OpenPath>);

/// Segment table parked in the idle pool of the core.
pub(crate) struct IdleIov(pub(super) Box<IovSet>);

/// Buffer a finished operation hands back to the core for reuse.
pub(super) enum RecycleBox {
  /// Inline path buffer of an open.
  Path(Box<OpenPath>),
  /// Segment table of a scatter/gather transfer.
  Iov(Box<IovSet>),
}

/// One job waiting in the submission ring.
pub(super) struct SubJob {
  /// Slot the completion belongs to.
  pub(super) key: SlotKey,
  /// Ring slot whose cancel flag guards this job.
  pub(super) ring_id: u8,
  /// Operation the worker runs.
  pub(super) op: FsOp,
}

/// One completion waiting in the completion ring.
pub(super) struct DoneJob {
  /// Slot the completion belongs to.
  pub(super) key: SlotKey,
  /// Ring slot to hand back once the core drained this entry.
  pub(super) ring_id: u8,
  /// Result the core stores for the future.
  pub(super) outcome: FsOutcome,
  /// Buffer the worker wants back in the idle pools, `None` when it was
  /// dropped on a cancelled or panicked path.
  pub(super) recycle: Option<RecycleBox>,
}

// Every ring entry must stay inside one cache line: a slot copy at enqueue and
// dequeue is otherwise the dominant cost of a synchronous file burst.
const _: () = assert!(size_of::<FsOp>() <= 48);
const _: () = assert!(size_of::<SubJob>() <= 64);
const _: () = assert!(size_of::<DoneJob>() <= 64);

/// One job that could not get a ring slot and waits for one.
pub(super) struct StagedJob {
  /// Slot allocated when the job was accepted.
  pub(super) key: SlotKey,
  /// Operation the worker will run.
  pub(super) op: FsOp,
}

/// State shared by the core and the disk worker.
pub(super) struct PoolShared {
  /// Jobs pushed by the core.
  pub(super) sub_ring: SpscRing<SubJob>,
  /// Completions pushed by the worker.
  pub(super) done_ring: SpscRing<DoneJob>,
  /// Cancel flag of each ring slot.
  pub(super) cancel_li: [AtomicBool; RING_CAP],
  /// Set when the pool is being dropped.
  pub(super) shutdown: AtomicBool,
  /// Whether a completion already requested a wake the core has not drained
  /// yet, so later completions of the same batch skip the wake syscall.
  pub(super) wake_armed: AtomicBool,
  /// Set by the worker just before it returns, so teardown blocks on this
  /// epoch instead of polling `JoinHandle::is_finished`.
  pub(super) exit_bell: AtomicU32,
  /// Doorbell the worker parks on and the core rings.
  pub(super) doorbell: Doorbell,
  /// Jobs short-circuited by their cancel flag.
  pub(super) skipped_cancel_cnt: AtomicU64,
  /// Quality-of-service class the worker reported, zero before it starts.
  pub(super) worker_qos: AtomicU32,
  /// Wake handle of the owning loop.
  pub(super) wake: Box<dyn WakeSignal>,
}

/// Main-core state of one pool.
pub(super) struct PoolState {
  /// Slots and pages of the accepted operations.
  pub(super) slab: PagedSlab,
  /// Outcome of each slot index, filled by the completion drain.
  pub(super) outcome_li: Vec<Option<FsOutcome>>,
  /// Ring slot of each slot index, empty while the job is still staged.
  pub(super) slot_ring_li: Vec<Option<u8>>,
  /// Bit set per free ring slot.
  pub(super) ring_free: [u64; RING_WORD_CNT],
  /// Jobs holding a ring slot or staged inline open completion.
  pub(super) in_flight_cnt: usize,
  /// Jobs waiting for a ring slot.
  pub(super) staging_li: VecDeque<StagedJob>,
  /// Inline open outcomes staged for the next turn's drain.
  pub(super) inline_ready_li: VecDeque<(SlotKey, FsOutcome)>,
  /// Abandoned payload of each slot index, dropped by the completion drain.
  pub(super) orphan_li: Vec<Option<Box<dyn Any>>>,
  /// Wakers collected by the completion drain.
  pub(super) waker_buf: Vec<Waker>,
  /// Idle path buffers returned by finished opens.
  pub(super) path_pool_li: Vec<IdlePath>,
  /// Idle segment tables returned by finished scatter/gather transfers.
  pub(super) iov_pool_li: Vec<IdleIov>,
  /// Whether fast worker opens armed core-thread inline opens.
  pub(super) open_inline_armed: bool,
  /// Whether consecutive slow inline opens retired the inline path.
  pub(super) open_inline_off: bool,
  /// Consecutive slow inline open count.
  pub(super) open_slow_streak: u8,
}

impl PoolState {
  /// Creates the empty core state.
  pub(super) fn new() -> Self {
    Self {
      slab: PagedSlab::with_min_keep_page(0),
      outcome_li: Vec::new(),
      slot_ring_li: Vec::new(),
      ring_free: [u64::MAX; RING_WORD_CNT],
      in_flight_cnt: 0,
      staging_li: VecDeque::new(),
      inline_ready_li: VecDeque::new(),
      orphan_li: Vec::new(),
      waker_buf: Vec::new(),
      path_pool_li: Vec::new(),
      iov_pool_li: Vec::new(),
      open_inline_armed: false,
      open_inline_off: false,
      open_slow_streak: 0,
    }
  }
}
