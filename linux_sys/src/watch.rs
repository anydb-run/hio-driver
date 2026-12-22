#![cfg(all(target_os = "linux", feature = "watch"))]

//! Shared Linux watch primitives for the `io_uring` and `epoll` backends.
//!
//! The directory watcher is one non-blocking `inotify` descriptor drained on
//! demand by the owning event loop, so no background watcher thread exists.
//! Process termination rides on `pidfd`, and raw descriptor readiness is
//! expressed as a poll mask the completion or readiness loop can submit. The
//! module parses nothing on its own beyond the inotify stream: every wait is
//! driven by the caller's loop through [`crate::watch::LinuxDirWatch::fd_rc`]
//! or [`crate::watch::open_pidfd`].

use std::{
  borrow::Cow,
  cell::{Cell, OnceCell, RefCell},
  ffi::{CString, OsStr},
  future::{Future, poll_fn},
  mem::{self, MaybeUninit, size_of, zeroed},
  os::{
    fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
    unix::ffi::OsStrExt,
  },
  pin::pin,
  ptr,
  rc::Rc,
  slice,
  task::{Poll, Waker},
};

use hio_posix::err::{last_os_err, retry_eintr, retry_eintr_size, would_block};
use hio_slab::wait::{WaitId, WaitSet};
use hio_trait::{
  DirEvent, DirEventKind, ErrorKind, IoError, IoResult, PathOwned, PathView, ProcExitStatus,
  RawPollKind, RawPollReady, WatchFilter,
};
use ihash::{HashMap, HashMapExt};
use libc::{
  CLD_DUMPED, CLD_EXITED, CLD_KILLED, EINVAL, ESRCH, IN_ATTRIB, IN_CLOEXEC, IN_CREATE, IN_DELETE,
  IN_DELETE_SELF, IN_IGNORED, IN_MASK_ADD, IN_MODIFY, IN_MOVED_FROM, IN_MOVED_TO, IN_NONBLOCK,
  IN_Q_OVERFLOW, P_PIDFD, POLLERR, POLLHUP, POLLIN, POLLNVAL, POLLOUT, POLLPRI, POLLRDHUP,
  POLLRDNORM, POLLWRNORM, SYS_pidfd_open, WEXITED, WEXITSTATUS, WIFEXITED, WIFSIGNALED, WNOHANG,
  WTERMSIG, c_int, c_uint, c_void, id_t, inotify_add_watch, inotify_event, inotify_init1,
  inotify_rm_watch, pid_t, read, siginfo_t, syscall, waitid, waitpid,
};

/// Bytes one `inotify` read may fill; the kernel never splits one event across
/// two reads, so a small buffer only caps how many events one drain returns.
const READ_BUF_BYTE: usize = 4096;
/// Yield after routing at most 16 KiB of kernel records in one turn.
const READ_BUDGET: usize = 4;
/// Linux limits each event to one filename, so record caps also bound bytes.
const WATCH_CAP: usize = 1024;
const MUX_CAP: usize = 16 * WATCH_CAP;

/// Error reported for a wait status outside the defined `CLD_*` classes.
#[inline]
fn status_error() -> IoError {
  IoError::new(ErrorKind::InvalidData)
}

/// Maps a [`WatchFilter`] to the `inotify` masks it requests.
const fn filter_to_inotify(filter: WatchFilter) -> u32 {
  let mut mask = 0u32;
  if filter.contains_create() {
    mask |= IN_CREATE;
  }
  if filter.contains_write() {
    mask |= IN_MODIFY;
  }
  if filter.contains_remove() {
    mask |= IN_DELETE | IN_DELETE_SELF;
  }
  if filter.contains_rename() {
    mask |= IN_MOVED_FROM | IN_MOVED_TO;
  }
  if filter.contains_attrib() {
    mask |= IN_ATTRIB;
  }
  mask
}

/// Walks every valid `inotify_event` record in `buf`, invoking
/// `on_record(wd, raw_mask, Some(event))` for a routable change and
/// `on_record(wd, raw_mask, None)` for a watch the kernel removed itself.
///
/// `IN_IGNORED` arrives when a watch disappears without userspace asking, for
/// example when the watched directory is removed or its file system unmounted.
/// The kernel reuses the watch descriptor afterwards, so the caller must drop it
/// from every routing table: a stale mapping would route a later watch's events
/// to the old handle.
fn parse_inotify_each(buf: &[u8], mut on_record: impl FnMut(i32, u32, Option<DirEvent>)) {
  const EV_HDR: usize = size_of::<inotify_event>();
  let mut off = 0usize;
  while buf.len().saturating_sub(off) >= EV_HDR {
    // SAFETY: the length check above proves `EV_HDR` bytes are readable at
    // `off`, and `read_unaligned` accepts an unaligned record address.
    let ev = unsafe { ptr::read_unaligned(buf.as_ptr().add(off).cast::<inotify_event>()) };
    let name_start = off + EV_HDR;
    let Some(name_end) = name_start
      .checked_add(ev.len as usize)
      .filter(|&end| end <= buf.len())
    else {
      break;
    };
    if (ev.mask & IN_IGNORED) != 0 {
      on_record(ev.wd, ev.mask, None);
      off = name_end;
      continue;
    }
    let kind = if (ev.mask & IN_Q_OVERFLOW) != 0 {
      DirEventKind::Overflow
    } else if (ev.mask & IN_MOVED_FROM) != 0 {
      DirEventKind::RenameFrom
    } else if (ev.mask & IN_MOVED_TO) != 0 {
      DirEventKind::RenameTo
    } else if (ev.mask & IN_CREATE) != 0 {
      DirEventKind::Create
    } else if (ev.mask & IN_MODIFY) != 0 {
      DirEventKind::Write
    } else if (ev.mask & IN_ATTRIB) != 0 {
      DirEventKind::Attrib
    } else if (ev.mask & (IN_DELETE | IN_DELETE_SELF)) != 0 {
      DirEventKind::Remove
    } else {
      off = name_end;
      continue;
    };
    let name = if kind == DirEventKind::Overflow {
      PathOwned::default()
    } else {
      let raw_name = &buf[name_start..name_end];
      let end = raw_name
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(raw_name.len());
      PathOwned::from(OsStr::from_bytes(&raw_name[..end]))
    };
    on_record(ev.wd, ev.mask, Some(DirEvent { kind, name }));
    off = name_end;
  }
}

/// Per-watch slot inside an [`InotifyMux`].
struct WatchEntry {
  wd: i32,
  mask: u32,
  queue: Vec<DirEvent>,
  overflow: bool,
  wait: WaitSet,
}

impl WatchEntry {
  /// Coalesce loss into one rescan notice until the consumer drains it.
  fn enqueue(&mut self, event: Cow<'_, DirEvent>, queued: &mut usize, wake_li: &mut Vec<Waker>) {
    if self.overflow {
      return;
    }
    if event.kind == DirEventKind::Overflow || self.queue.len() == WATCH_CAP || *queued == MUX_CAP {
      *queued -= self.queue.len();
      self.queue = Vec::new();
      self.overflow = true;
    } else {
      self.queue.push(event.into_owned());
      *queued += 1;
    }
    self.wait.drain(wake_li);
  }
}

/// Shared state for every directory watch riding one `inotify` descriptor.
struct MuxState {
  next_id: u64,
  queued: usize,
  watch_of: HashMap<u64, WatchEntry>,
  wd_li: HashMap<i32, Vec<u64>>,
  poll_active: bool,
  /// Leadership was handed to a parked wait that has not resumed yet.
  ///
  /// Names the chosen watch and its registration. Only claiming the poller
  /// consumes it; any other exit of the named wait forwards it, so a ready
  /// signal from an unrelated wait can never clear it.
  poll_offer: Option<(u64, WaitId)>,
  /// Close notice of the watch currently owning the kernel wait.
  ///
  /// The active poller parks on the shared descriptor, so it has no entry in any
  /// [`WaitSet`] and a sibling sharing the same `wd` never reaches it. Naming
  /// exactly the polling handle here lets [`InotifyMux::remove_watch`] wake that
  /// one poller when its own handle closes, while closing a sibling leaves the
  /// registration untouched.
  poll_close: Option<(u64, Waker)>,
}

/// Removes one parked registration so a released pollership has a taker.
///
/// Records the watch and the registration it removed as the outstanding offer
/// until that wait claims the poller or forwards it, and returns its waker for
/// the caller to wake once the state borrow ends. Saving the handoff waker never
/// allocates.
fn take_one_waiter(state: &mut MuxState) -> Option<Waker> {
  for (&id, entry) in &mut state.watch_of {
    if let Some((wait, waker)) = entry.wait.take_one() {
      state.poll_offer = Some((id, wait));
      return Some(waker);
    }
  }
  state.poll_offer = None;
  None
}

/// Close notice a polling watch registers on its multiplexer.
///
/// [`InotifyMux::remove_watch`] takes the matching entry before waking anything,
/// so a cancelled or completed poll leaves no stale waker behind.
struct CloseNotice<'a> {
  /// Multiplexer owning the notice slot.
  mux: &'a InotifyMux,
  /// Watch whose close must wake the polling wait.
  id: u64,
}

impl CloseNotice<'_> {
  /// Records `waker` as this handle's close notice.
  ///
  /// An unchanged waker needs no new registration; a replaced one leaves the
  /// state borrow before it drops, so a destructor that re-enters the mux never
  /// observes a borrowed state.
  fn arm(&self, waker: &Waker) {
    let stale = {
      let mut state = self.mux.state.borrow_mut();
      let stale = match state.poll_close.take() {
        Some((id, cur)) if id == self.id && !cur.will_wake(waker) => Some(cur),
        // The parked waker still wakes this task, so it stays untouched.
        Some((id, cur)) if id == self.id => {
          state.poll_close = Some((id, cur));
          return;
        }
        other => other.map(|(_, old)| old),
      };
      state.poll_close = Some((self.id, waker.clone()));
      stale
    };
    drop(stale);
  }
}

impl Drop for CloseNotice<'_> {
  fn drop(&mut self) {
    let stale = {
      let mut state = self.mux.state.borrow_mut();
      match &state.poll_close {
        Some((id, _)) if *id == self.id => state.poll_close.take(),
        _ => None,
      }
    };
    drop(stale);
  }
}

/// Single-poller token guarding exclusive kernel wait ownership on `inotify_fd`.
struct PollerGuard<'a> {
  mux: &'a InotifyMux,
}

impl Drop for PollerGuard<'_> {
  fn drop(&mut self) {
    let waker = {
      let mut state = self.mux.state.borrow_mut();
      state.poll_active = false;
      // Hand leadership to one parked waiter so canceling the active poller
      // never strands sibling watches. The offer stays recorded until that
      // waiter resumes, so an earlier cancellation can pass it on.
      take_one_waiter(&mut state)
    };
    // The waker leaves the borrow before it wakes, so a wake callback that
    // re-enters the mux never observes a borrowed state.
    if let Some(waker) = waker {
      waker.wake();
    }
  }
}

/// Withdraws the registration one parked wait wrote.
///
/// A cancelled wait must not leave its waker behind: [`PollerGuard::drop`] hands
/// poller leadership to one parked waker, and waking a cancelled task would
/// strand every live sibling watch. When the cancelled wait is the one that
/// received the offer but exits without claiming the pollership, the offer
/// passes to the next live waiter instead of being lost. Only the named
/// registration may transfer it, so an unrelated wait returning does not consume
/// the offer.
struct WatchWaitGuard<'a> {
  /// Multiplexer whose entry holds the registration.
  mux: &'a InotifyMux,
  /// Watch whose entry this wait parked on.
  id: u64,
  /// Registration this wait wrote, `None` while it never parked.
  wait: WaitId,
}

impl Drop for WatchWaitGuard<'_> {
  fn drop(&mut self) {
    if matches!(self.wait, WaitId::None) {
      return;
    }
    let (stale, waker) = {
      let mut state = self.mux.state.borrow_mut();
      let stale = state
        .watch_of
        .get_mut(&self.id)
        .and_then(|entry| entry.wait.remove(self.wait));
      // Only the wait the released poller notified carries an outstanding
      // offer, and only while nobody has claimed the pollership. Exiting
      // without claiming it hands the offer to the next live waiter.
      let waker = (state.poll_offer == Some((self.id, self.wait)) && !state.poll_active)
        .then(|| take_one_waiter(&mut state))
        .flatten();
      (stale, waker)
    };
    // Both the withdrawn and the forwarded wakers leave the borrow before they
    // drop or wake, so a destructor that re-enters the mux never observes a
    // borrowed state.
    drop(stale);
    if let Some(waker) = waker {
      waker.wake();
    }
  }
}

/// Single `inotify` descriptor multiplexed across all directory watches on one loop.
///
/// Linux enforces a small per-user `max_user_instances` limit (default 128).
/// Sharing one `inotify` instance per event loop avoids hitting that cap when
/// watching deep directory trees, while keeping one kernel poller active at a
/// time so `epoll` never sees duplicate `EEXIST` registrations.
pub struct InotifyMux {
  inotify_fd: Rc<OwnedFd>,
  state: RefCell<MuxState>,
}

/// Returns the shared `inotify` multiplexer of one loop, opening it on the
/// first watch and reusing it for the rest of the loop's life.
#[inline]
pub fn inotify_mux(cell: &OnceCell<Rc<InotifyMux>>) -> IoResult<&Rc<InotifyMux>> {
  if let Some(mux) = cell.get() {
    return Ok(mux);
  }
  let mux = Rc::new(InotifyMux::open()?);
  let _ = cell.set(mux);
  Ok(cell.get().expect("the inotify mux was just stored"))
}

impl InotifyMux {
  /// Opens one non-blocking, close-on-exec shared `inotify` instance.
  pub fn open() -> IoResult<Self> {
    let raw = retry_eintr(|| {
      // SAFETY: `inotify_init1` takes scalar flags only and returns a fresh fd.
      unsafe { inotify_init1(IN_NONBLOCK | IN_CLOEXEC) }
    })?;
    // SAFETY: `raw` is a newly created descriptor owned solely here.
    let inotify_fd = Rc::new(unsafe { OwnedFd::from_raw_fd(raw) });
    Ok(Self {
      inotify_fd,
      state: RefCell::new(MuxState {
        next_id: 1,
        queued: 0,
        watch_of: HashMap::new(),
        wd_li: HashMap::new(),
        poll_active: false,
        poll_offer: None,
        poll_close: None,
      }),
    })
  }

  /// Registers one directory watch on this shared `inotify` instance.
  pub fn add_watch(
    self: &Rc<Self>,
    path: PathView<'_>,
    filter: WatchFilter,
  ) -> IoResult<LinuxDirWatch> {
    let cpath = CString::new(path.as_bytes()).map_err(|_| IoError::new(ErrorKind::InvalidInput))?;
    let mask = filter_to_inotify(filter);
    // `IN_MASK_ADD` unions the mask into any existing watch on the same inode
    // instead of silently overwriting a sibling watch's events.
    // SAFETY: `cpath` is NUL-terminated and `inotify_fd` is live.
    let wd = unsafe {
      inotify_add_watch(
        self.inotify_fd.as_raw_fd(),
        cpath.as_ptr(),
        mask | IN_MASK_ADD,
      )
    };
    if wd < 0 {
      return Err(last_os_err());
    }
    let mut state = self.state.borrow_mut();
    let id = state.next_id;
    state.next_id = state.next_id.wrapping_add(1);
    state.watch_of.insert(
      id,
      WatchEntry {
        wd,
        mask,
        queue: Vec::new(),
        overflow: false,
        wait: WaitSet::new(),
      },
    );
    state.wd_li.entry(wd).or_default().push(id);
    Ok(LinuxDirWatch {
      mux: Rc::clone(self),
      id,
      closed: Cell::new(false),
    })
  }

  /// Shared `inotify` descriptor polled by the active leader watch.
  #[inline]
  fn fd_rc(&self) -> Rc<OwnedFd> {
    Rc::clone(&self.inotify_fd)
  }

  /// Raw shared `inotify` descriptor.
  ///
  /// The descriptor stays open for the life of the multiplexer, so a readiness
  /// loop may register it once and never unregister it.
  #[inline]
  pub fn raw_fd(&self) -> RawFd {
    self.inotify_fd.as_raw_fd()
  }

  /// True while a task currently holds exclusive kernel-poll ownership.
  #[inline]
  fn is_poll_active(&self) -> bool {
    self.state.borrow().poll_active
  }

  /// Claims exclusive kernel-poll ownership when no other task holds it.
  fn try_claim_poller(&self) -> Option<PollerGuard<'_>> {
    let mut state = self.state.borrow_mut();
    if state.poll_active {
      return None;
    }
    state.poll_active = true;
    // Taking the pollership consumes any offer left by a released leader.
    state.poll_offer = None;
    Some(PollerGuard { mux: self })
  }

  /// Returns true when the budget expired before reaching EAGAIN.
  fn pump_nonblocking(&self) -> IoResult<bool> {
    let mut waker_li: Vec<Waker> = Vec::new();
    let mut buf = [const { MaybeUninit::<u8>::uninit() }; READ_BUF_BYTE];
    let mut budget = READ_BUDGET;
    while budget != 0 {
      let n = match retry_eintr_size(|| {
        // SAFETY: `buf` owns writable stack memory and `inotify_fd` stays open.
        unsafe {
          read(
            self.inotify_fd.as_raw_fd(),
            buf.as_mut_ptr().cast::<c_void>(),
            READ_BUF_BYTE,
          )
        }
      }) {
        Ok(n) => n,
        Err(err) if would_block(&err) => break,
        Err(err) => {
          for w in waker_li {
            w.wake();
          }
          return Err(err);
        }
      };
      if n == 0 {
        break;
      }
      budget -= 1;
      let mut state = self.state.borrow_mut();
      let MuxState {
        watch_of,
        wd_li,
        queued,
        ..
      } = &mut *state;
      // SAFETY: `read` initialized the `n` bytes it reported.
      let bytes = unsafe { slice::from_raw_parts(buf.as_ptr().cast::<u8>(), n) };
      parse_inotify_each(bytes, |wd, raw_mask, ev| {
        let Some(ev) = ev else {
          // The kernel removed this watch on its own: every handle sharing the
          // descriptor is closed and its waiter released. Dropping the routing
          // entry also stops a reused descriptor number from reaching the old
          // handles.
          let Some(id_li) = wd_li.remove(&wd) else {
            return;
          };
          for id in id_li {
            if let Some(mut entry) = watch_of.remove(&id) {
              *queued -= entry.queue.len();
              entry.wait.drain(&mut waker_li);
            }
          }
          return;
        };
        if ev.kind == DirEventKind::Overflow {
          for entry in watch_of.values_mut() {
            entry.enqueue(Cow::Borrowed(&ev), queued, &mut waker_li);
          }
          return;
        }
        if let Some((last, rest)) = wd_li.get(&wd).and_then(|li| li.split_last()) {
          let mut route = |id: &u64, event: Cow<'_, DirEvent>| {
            if let Some(entry) = watch_of.get_mut(id)
              && raw_mask & entry.mask != 0
            {
              entry.enqueue(event, queued, &mut waker_li);
            }
          };
          for id in rest {
            route(id, Cow::Borrowed(&ev));
          }
          route(last, Cow::Owned(ev));
        }
      });
    }
    for w in waker_li {
      w.wake();
    }
    Ok(budget == 0)
  }

  /// Removes a closed watch, calling `inotify_rm_watch` when no sibling shares `wd`.
  fn remove_watch(&self, id: u64) {
    let mut wake_li = Vec::new();
    let (wd, close) = {
      let mut state = self.state.borrow_mut();
      let Some(mut entry) = state.watch_of.remove(&id) else {
        return;
      };
      state.queued -= entry.queue.len();
      let last = if let Some(id_li) = state.wd_li.get_mut(&entry.wd) {
        id_li.retain(|&cur| cur != id);
        if id_li.is_empty() {
          state.wd_li.remove(&entry.wd);
          true
        } else {
          false
        }
      } else {
        false
      };
      entry.wait.drain(&mut wake_li);
      // Only the polling handle's own notice matches: closing a sibling on the
      // same `wd` must not interrupt the active wait.
      let close = match &state.poll_close {
        Some((cur, _)) if *cur == id => state.poll_close.take(),
        _ => None,
      };
      (last.then_some(entry.wd), close)
    };
    if let Some(wd) = wd
      && wd >= 0
    {
      // Unregister the kernel watch before any waker runs: a wake callback that
      // reopens this path must not have its fresh watch deleted by this close.
      // SAFETY: `wd` was registered on `inotify_fd` and has no remaining sibling watches.
      unsafe { inotify_rm_watch(self.inotify_fd.as_raw_fd(), wd) };
    }
    for waker in wake_li {
      waker.wake();
    }
    // The woken poller checks its closed state, so it is woken last, after the
    // kernel cleanup above.
    if let Some((_, waker)) = close {
      waker.wake();
    }
  }
}

/// Directory watch registered on one shared [`InotifyMux`].
pub struct LinuxDirWatch {
  mux: Rc<InotifyMux>,
  id: u64,
  closed: Cell<bool>,
}

impl LinuxDirWatch {
  /// Opens a standalone directory watch backed by its own `inotify` instance.
  pub fn open(path: PathView<'_>, filter: WatchFilter) -> IoResult<Self> {
    let mux = Rc::new(InotifyMux::open()?);
    mux.add_watch(path, filter)
  }

  /// Owning shared `inotify` multiplexer.
  #[inline]
  fn mux(&self) -> &Rc<InotifyMux> {
    &self.mux
  }

  /// Descriptor polled when this watch holds leadership.
  #[inline]
  pub fn fd_rc(&self) -> Rc<OwnedFd> {
    self.mux.fd_rc()
  }

  /// Whether this watch is registered on `mux`.
  ///
  /// A loop that owns one multiplexer registers it once, so it must tell its
  /// own watches apart from a standalone one opened outside it: the latter
  /// needs a registration that follows the watch's own lifetime.
  #[inline]
  pub fn shares_mux(&self, mux: &InotifyMux) -> bool {
    Rc::as_ptr(&self.mux) == ptr::from_ref(mux)
  }

  /// Raw descriptor of the underlying `inotify` instance.
  #[inline]
  pub fn raw_fd(&self) -> RawFd {
    self.mux.raw_fd()
  }

  /// Whether the watch was closed, either by its owner or by the kernel.
  ///
  /// A watch the kernel removed itself (`IN_IGNORED`) no longer routes events,
  /// so it reports closed even though this handle never called [`Self::close`].
  #[inline]
  pub fn is_closed(&self) -> bool {
    self.closed.get() || !self.mux.state.borrow().watch_of.contains_key(&self.id)
  }

  /// Drains only events already routed to this handle without reading `inotify_fd`.
  fn drain_queued_li(&self, out_li: &mut Vec<DirEvent>) -> IoResult<usize> {
    if self.closed.get() {
      return Err(IoError::closed());
    }
    let before = out_li.len();
    let mut state = self.mux.state.borrow_mut();
    let Some(entry) = state.watch_of.get_mut(&self.id) else {
      // The kernel removed the watch, so the handle is dead: reporting `EBADF`
      // keeps a drained-then-retried loop from spinning on an empty queue.
      return Err(IoError::closed());
    };
    if mem::take(&mut entry.overflow) {
      out_li.push(DirEvent {
        kind: DirEventKind::Overflow,
        name: PathOwned::default(),
      });
    } else {
      let queue = mem::take(&mut entry.queue);
      state.queued -= queue.len();
      out_li.extend(queue);
    }
    Ok(out_li.len() - before)
  }

  /// Pumps `inotify_fd` (when called by the active poller or when idle) and drains
  /// queued events routed to this handle.
  fn pump_and_drain(&self, out_li: &mut Vec<DirEvent>) -> IoResult<usize> {
    if self.closed.get() {
      return Err(IoError::closed());
    }
    self.mux.pump_nonblocking()?;
    self.drain_queued_li(out_li)
  }

  /// Drains queued events routed to this handle into `out_li`, reporting how many arrived.
  pub fn drain_event_li(&self, out_li: &mut Vec<DirEvent>) -> IoResult<usize> {
    let n = self.drain_queued_li(out_li)?;
    if n > 0 || self.mux.is_poll_active() {
      return Ok(n);
    }
    self.pump_and_drain(out_li)
  }

  /// Parks until an event reaches this handle, it closes, or poller leadership
  /// opens, releasing the registration before returning.
  ///
  /// A caller that may take the pollership should use the internal
  /// `Self::wait_ready_guard` instead, so the registration outlives the ready
  /// signal until the poller is actually claimed.
  pub async fn wait_ready(&self) -> IoResult<()> {
    drop(self.wait_ready_guard().await?);
    Ok(())
  }

  /// Parks until an event reaches this handle, it closes, or poller leadership
  /// opens, returning the registration guard.
  ///
  /// The caller keeps the guard until it claims the pollership or returns. That
  /// keeps the outstanding offer named by this wait, so an offer received but
  /// not taken over is forwarded when the guard drops.
  async fn wait_ready_guard(&self) -> IoResult<WatchWaitGuard<'_>> {
    let mut guard = WatchWaitGuard {
      mux: &self.mux,
      id: self.id,
      wait: WaitId::None,
    };
    poll_fn(|cx| {
      if self.closed.get() {
        return Poll::Ready(Err(IoError::closed()));
      }
      let (ready, stale) = {
        let mut state = self.mux.state.borrow_mut();
        let poll_active = state.poll_active;
        let Some(entry) = state.watch_of.get_mut(&self.id) else {
          return Poll::Ready(Err(IoError::closed()));
        };
        let ready = entry.overflow || !entry.queue.is_empty() || !poll_active;
        if ready {
          (true, None)
        } else {
          // Refresh only this wait's registration; two waits on one entry never
          // overwrite each other, and a changed waker is left for a drop after
          // the mux borrow ends.
          let (id, stale) = entry.wait.park(guard.wait, cx.waker());
          guard.wait = id;
          (false, stale)
        }
      };
      // The replaced waker leaves the borrow before it drops, so a destructor
      // that re-enters the mux never observes a borrowed state.
      drop(stale);
      if ready {
        Poll::Ready(Ok(()))
      } else {
        Poll::Pending
      }
    })
    .await?;
    Ok(guard)
  }

  /// Parks on `poll_readable` until it reports readiness or this handle closes.
  ///
  /// The active poller owns the kernel wait instead of a [`WaitSet`]
  /// registration, so it records a close notice that [`InotifyMux::remove_watch`]
  /// wakes when this very handle closes. Both exits drop the readable future,
  /// and its close notice, before the caller releases the pollership.
  async fn poll_until_closed<F, Fut>(&self, poll_readable: &mut F) -> IoResult<()>
  where
    F: FnMut() -> Fut,
    Fut: Future<Output = IoResult<()>>,
  {
    let notice = CloseNotice {
      mux: &self.mux,
      id: self.id,
    };
    let mut readable = pin!(poll_readable());
    poll_fn(|cx| {
      if self.is_closed() {
        return Poll::Ready(Err(IoError::closed()));
      }
      // A new task waker must replace the parked one; an unchanged waker needs
      // no new registration.
      notice.arm(cx.waker());
      readable.as_mut().poll(cx)
    })
    .await
  }

  /// Removes the kernel watch (if last on its `wd`) and marks the handle closed.
  pub fn close(&self) {
    if self.closed.replace(true) {
      return;
    }
    self.mux.remove_watch(self.id);
  }
}

impl Drop for LinuxDirWatch {
  fn drop(&mut self) {
    self.close();
  }
}

/// Shared driver loop for `dir_watch_next` over an [`InotifyMux`].
pub async fn drive_dir_watch<F, Fut>(
  watch: &LinuxDirWatch,
  out_li: &mut Vec<DirEvent>,
  mut poll_readable: F,
) -> IoResult<usize>
where
  F: FnMut() -> Fut,
  Fut: Future<Output = IoResult<()>>,
{
  // Registration held while leadership is open, until this call actually
  // claims the poller or returns. Dropping it unclaimed forwards an outstanding
  // offer, so a ready signal that never takes over cannot strand a sibling.
  let mut wait_guard = None;
  loop {
    // Take the held registration out so it stays live until this turn either
    // claims the poller or returns.
    let held = wait_guard.take();
    let n = watch.drain_queued_li(out_li)?;
    if n != 0 {
      return Ok(n);
    }
    if watch.is_closed() {
      return Err(IoError::closed());
    }
    if let Some(poller) = watch.mux().try_claim_poller() {
      // Claiming consumed the offer, so the registration has nothing to hand on.
      drop(held);
      // Only the poller holding `poll_active = true` may read `inotify_fd`, so
      // sibling watches never drain the fd out from under `poll_readable().await`.
      if watch.mux.pump_nonblocking()? {
        // The descriptor may still be readable. Yield once, then retry without
        // waiting for another edge. Keep the queue intact across cancellation.
        let mut yielded = false;
        poll_fn(|cx| {
          if mem::replace(&mut yielded, true) {
            Poll::Ready(())
          } else {
            cx.waker().wake_by_ref();
            Poll::Pending
          }
        })
        .await;
      } else {
        let n = watch.drain_queued_li(out_li)?;
        if n != 0 {
          return Ok(n);
        }
        watch.poll_until_closed(&mut poll_readable).await?;
      }
      drop(poller);
    } else {
      // Leadership is held elsewhere, so the previous registration cannot claim
      // it and leaves before this turn parks again.
      drop(held);
      wait_guard = Some(watch.wait_ready_guard().await?);
    }
  }
}

/// Waits for `pid` to exit, reaping its status.
///
/// `poll_fd` parks on the `pidfd` until it reports readiness. The ring loop
/// submits a poll operation that holds its own reference, so a cancelled wait
/// keeps the descriptor open until that request completes; the epoll loop
/// unregisters the descriptor before the wait future releases it.
pub async fn wait_proc_exit<F, Fut>(pid: u32, mut poll_fd: F) -> IoResult<ProcExitStatus>
where
  F: FnMut(Rc<OwnedFd>) -> Fut,
  Fut: Future<Output = IoResult<u32>>,
{
  let fd = match open_pidfd(pid) {
    Ok(fd) => Rc::new(fd),
    Err(err) => {
      if err.raw_os_error() == Some(ESRCH)
        && let Some(status) = try_reap_pid(pid)?
      {
        return Ok(status);
      }
      return Err(err);
    }
  };
  loop {
    if let Some(status) = reap_pidfd(fd.as_raw_fd(), pid)? {
      return Ok(status);
    }
    poll_fd(Rc::clone(&fd)).await?;
  }
}

/// Waits once on `handle` for `kind` and decodes the readiness report.
///
/// `poll_mask` submits the wait for a poll mask and reports the mask the kernel
/// returned. Both Linux loops report the same poll bit values, so one decoder
/// serves the `epoll` and `io_uring` paths.
pub async fn wait_raw_fd<F, Fut>(
  handle: RawFd,
  kind: RawPollKind,
  poll_mask: F,
) -> IoResult<RawPollReady>
where
  F: FnOnce(u32) -> Fut,
  Fut: Future<Output = IoResult<u32>>,
{
  if handle < 0 {
    return Err(IoError::closed());
  }
  let revent_mask = poll_mask(raw_poll_mask(kind)).await?;
  Ok(decode_poll_ready(revent_mask))
}

/// Opens a `pidfd` that becomes readable when `pid` exits.
///
/// Passing `0` for the flags always sets `O_CLOEXEC` and works from Linux 5.3
/// (and 4.9 backports) without requiring the Linux 5.10 `PIDFD_NONBLOCK` flag:
/// reaping always uses `WNOHANG` and waiting for readiness goes through
/// `epoll` or `io_uring`. Kernels older than 5.3 report `ENOSYS`, which surfaces
/// as `ErrorKind::Unsupported`; an already-reaped process reports `ESRCH`.
pub fn open_pidfd(pid: u32) -> IoResult<OwnedFd> {
  if pid == 0 || pid_t::try_from(pid).is_err() {
    return Err(IoError::new(ErrorKind::InvalidInput));
  }
  // SAFETY: `pidfd_open` takes scalar arguments only; a successful call returns
  // a fresh descriptor that no other owner holds.
  let raw = unsafe { syscall(SYS_pidfd_open, pid as c_int, 0 as c_uint) };
  if raw < 0 {
    return Err(last_os_err());
  }
  // SAFETY: the kernel descriptor number fits the `int` return type it is
  // reported through.
  let raw = raw as c_int;
  // SAFETY: `raw` is a fresh descriptor and this value is its only owner.
  Ok(unsafe { OwnedFd::from_raw_fd(raw) })
}

/// Reaps the child behind `pidfd` without blocking, reporting `None` while it
/// still runs.
///
/// `pid` identifies the same child, so a kernel that lacks `waitid(P_PIDFD)`
/// can fall back to `waitpid`.
pub fn reap_pidfd(pidfd: RawFd, pid: u32) -> IoResult<Option<ProcExitStatus>> {
  let mut info: siginfo_t = {
    // SAFETY: every field of `siginfo_t` is plain data, so an all-zero value is
    // a valid initialized record for `waitid` to fill.
    unsafe { zeroed() }
  };
  if let Err(err) = retry_eintr(|| {
    // SAFETY: `info` is a writable record and `pidfd` is a live descriptor for
    // the whole call.
    unsafe { waitid(P_PIDFD, pidfd as id_t, &raw mut info, WEXITED | WNOHANG) }
  }) {
    if err.raw_os_error() == Some(EINVAL) {
      // Kernels such as Linux 5.3 or 4.9 backports can provide
      // `pidfd_open`/`pidfd_poll` without `waitid(P_PIDFD)`, reporting
      // `EINVAL`; reap the child through `waitpid` instead.
      return try_reap_pid(pid);
    }
    return Err(err);
  }
  // SAFETY: `waitid` filled `info` before succeeding, and the child class
  // fields are valid for every completed `waitid` call.
  let exited_pid = unsafe { info.si_pid() };
  if exited_pid == 0 {
    return Ok(None);
  }
  // SAFETY: the same completed wait filled the exit-status union.
  let status = unsafe { info.si_status() };
  match info.si_code {
    CLD_EXITED => Ok(Some(ProcExitStatus::Exited(status))),
    CLD_KILLED | CLD_DUMPED => Ok(Some(ProcExitStatus::Signaled(status))),
    _ => Err(status_error()),
  }
}

/// Reaps `pid` through `waitpid` when a `pidfd` cannot be opened.
///
/// This closes the transient window where the child exit lands before the
/// watch registers.
pub fn try_reap_pid(pid: u32) -> IoResult<Option<ProcExitStatus>> {
  if pid == 0 || pid_t::try_from(pid).is_err() {
    return Err(IoError::new(ErrorKind::InvalidInput));
  }
  let mut status: c_int = 0;
  let res = retry_eintr(|| {
    // SAFETY: `status` is a writable local and `pid` is a valid positive id.
    unsafe { waitpid(pid as pid_t, &raw mut status, WNOHANG) }
  })?;
  if res == 0 {
    return Ok(None);
  }
  if res != pid as pid_t {
    return Err(status_error());
  }
  if WIFEXITED(status) {
    Ok(Some(ProcExitStatus::Exited(WEXITSTATUS(status))))
  } else if WIFSIGNALED(status) {
    Ok(Some(ProcExitStatus::Signaled(WTERMSIG(status))))
  } else {
    Err(status_error())
  }
}

/// Translates a readiness direction into the poll mask a kernel wait uses.
#[inline]
pub fn raw_poll_mask(kind: RawPollKind) -> u32 {
  match kind {
    RawPollKind::Read => POLLIN as u32,
    RawPollKind::Write => POLLOUT as u32,
    RawPollKind::ReadWrite => (POLLIN | POLLOUT) as u32,
  }
}

/// Decodes the readiness flags of one poll result.
#[inline]
pub fn decode_poll_ready(revent_mask: u32) -> RawPollReady {
  RawPollReady {
    readable: (revent_mask & (POLLIN as u32 | POLLRDNORM as u32 | POLLPRI as u32)) != 0,
    writable: (revent_mask & (POLLOUT as u32 | POLLWRNORM as u32)) != 0,
    hup: (revent_mask & (POLLHUP as u32 | POLLRDHUP as u32)) != 0,
    err: (revent_mask & (POLLERR as u32 | POLLNVAL as u32)) != 0,
  }
}

#[cfg(test)]
#[path = "../tests/unit/watch_mux.rs"]
mod test;
