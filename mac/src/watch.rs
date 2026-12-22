#![cfg(all(target_os = "macos", feature = "watch"))]

//! macOS `kevent64` directory, process exit and raw-descriptor watches ([`WatchDriver`]).
//!
//! Every watch shares the single `kqueue` file descriptor owned by [`MacDriver`]
//! (zero background watcher threads). Directory events via `EVFILT_VNODE` on
//! XNU signal directory-level dirtiness with no kernel-provided child filename,
//! so [`MacDirWatch`] emits directory-level dirty [`DirEvent`] values with an
//! empty `name`; the caller re-scans with
//! [`FsBulkDirDriver`](hio_trait::FsBulkDirDriver).

use std::{
  cell::{Cell, RefCell},
  future::poll_fn,
  io,
  os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
  rc::{Rc, Weak},
  task::{Poll, Waker},
};

#[cfg(feature = "net")]
use hio_posix::err::invalid_input;
use hio_posix::{
  err::{interrupted, last_os_err, retry_eintr},
  fs::path_to_cstring,
};
use hio_slab::{
  GenSlab, ReadyKey,
  wait::{WaitId, WaitSet},
};
use hio_trait::{
  DirEvent, DirEventKind, IoError, IoResult, PathOwned, PathView, ProcExitStatus, RawPollKind,
  RawPollReady, TXT_FOREIGN_WATCH, WatchDriver, WatchFilter, foreign_handle,
};
use libc::{
  ENOENT, ESRCH, EV_ADD, EV_CLEAR, EV_DELETE, EV_EOF, EV_ERROR, EV_ONESHOT, EV_UDATA_SPECIFIC,
  EVFILT_PROC, EVFILT_READ, EVFILT_VNODE, EVFILT_WRITE, NOTE_ATTRIB, NOTE_DELETE, NOTE_EXIT,
  NOTE_EXITSTATUS, NOTE_EXTEND, NOTE_RENAME, NOTE_WRITE, O_CLOEXEC, O_EVTONLY, WEXITSTATUS,
  WIFSIGNALED, WTERMSIG, c_int, kevent64_s, open, pid_t, waitpid,
};

use crate::kqueue::{DriverInner, EMPTY_EVENT, MacDriver, WATCH_UDATA_BIT, defer_watch_close};

/// Message returned when a raw-descriptor watch targets a socket of this loop.
#[cfg(feature = "net")]
const TXT_RAW_FD_OWNED: &str = "descriptor is already registered as a socket of this loop";

/// Maps `WatchFilter` bitmask to XNU `EVFILT_VNODE` note flags.
const fn filter_to_vnode_flag(filter: WatchFilter) -> u32 {
  let mut out = 0u32;
  if filter.contains_write() || filter.contains_create() || filter.contains_remove() {
    out |= NOTE_WRITE | NOTE_EXTEND | NOTE_DELETE;
  }
  if filter.contains_rename() {
    // XNU reports a renamed directory entry as `NOTE_WRITE` on the containing
    // directory; `NOTE_RENAME` only covers a rename of the watched vnode
    // itself. Subscribe both so a rename-only watch still sees entry renames.
    out |= NOTE_WRITE | NOTE_RENAME;
  }
  if filter.contains_attrib() {
    out |= NOTE_ATTRIB;
  }
  out
}

/// Decodes XNU `EVFILT_PROC` `NOTE_EXITSTATUS` payload (encoded like `waitpid`).
fn decode_proc_status(raw_data: i64) -> ProcExitStatus {
  let st = raw_data as c_int;
  if WIFSIGNALED(st) {
    ProcExitStatus::Signaled(WTERMSIG(st))
  } else {
    ProcExitStatus::Exited(WEXITSTATUS(st))
  }
}

/// Payload of one live watch slot.
enum WatchKind {
  /// Directory watch state.
  Dir {
    pending_flag: u32,
    err: Option<c_int>,
    /// Parked waiters, each named by a stable wait token.
    wait: WaitSet,
  },
  /// Process-exit watch state.
  Proc {
    res: Option<Result<i64, c_int>>,
    waker: Option<Waker>,
  },
  /// Raw-descriptor watch state.
  Raw {
    ready: RawPollReady,
    done: bool,
    err: Option<c_int>,
    waker: Option<Waker>,
  },
}

/// Per-driver watch table routed from `kqueue` events matching [`WATCH_UDATA_BIT`].
///
/// Slots are dense and generation tagged: a token names its slot index and the
/// generation that slot held when the token was handed out, so a late kernel
/// event for a released interest can never revive the next registration at the
/// same index. The generation bookkeeping lives in [`GenSlab`]; this table only
/// adds the tag that keeps a watch token apart from a socket key.
pub(crate) struct WatchState {
  /// Live slots, keyed by the packed index and generation.
  slot_li: GenSlab<WatchKind>,
}

impl WatchState {
  /// Empty watch table that opens its first slot on demand.
  pub(crate) fn new() -> Self {
    Self {
      slot_li: GenSlab::new(),
    }
  }

  /// Whether any watch slot is currently registered.
  #[inline]
  pub(crate) fn is_empty(&self) -> bool {
    self.slot_li.is_empty()
  }

  /// Empty watch table whose first handout starts at `r#gen`.
  #[cfg(test)]
  fn with_gen(r#gen: u32) -> Self {
    Self {
      slot_li: GenSlab::with_gen(r#gen),
    }
  }

  /// Key encoded in a watch token, or `None` for a value that is not ours.
  #[inline]
  fn token_key(token: u64) -> Option<ReadyKey> {
    ((token & WATCH_UDATA_BIT) != 0).then(|| ReadyKey::decode(token & !WATCH_UDATA_BIT))
  }

  /// Reserves one free slot for `kind` and returns its tagged token.
  fn alloc(&mut self, kind: WatchKind) -> u64 {
    WATCH_UDATA_BIT | self.slot_li.insert(kind).encode()
  }

  /// Borrows the live slot named by `token`.
  fn get_mut(&mut self, token: u64) -> Option<&mut WatchKind> {
    self.slot_li.get_mut(Self::token_key(token)?)
  }

  /// Releases the live slot named by `token` and returns its payload.
  ///
  /// A token whose generation no longer matches names a released slot and is
  /// rejected without touching the current registration.
  fn remove(&mut self, token: u64) -> Option<WatchKind> {
    self.slot_li.remove(Self::token_key(token)?)
  }

  /// Records one kernel report and wakes the parked task.
  pub(crate) fn on_event(&mut self, ev: &kevent64_s, out_waker_li: &mut Vec<Waker>) {
    let Some(kind) = self.get_mut(ev.udata) else {
      return;
    };
    let is_err = (ev.flags & EV_ERROR) != 0 && ev.data != 0;
    let waker = match kind {
      WatchKind::Dir {
        pending_flag,
        err,
        wait,
      } => {
        if is_err {
          *err = Some(ev.data as c_int);
        } else {
          *pending_flag |= ev.fflags;
        }
        wait.drain(out_waker_li);
        None
      }
      WatchKind::Proc { res, waker } => {
        if res.is_none() {
          *res = Some(if is_err {
            Err(ev.data as c_int)
          } else {
            Ok(ev.data)
          });
        }
        waker.take()
      }
      WatchKind::Raw {
        ready,
        done,
        err,
        waker,
      } => {
        if is_err {
          *err = Some(ev.data as c_int);
          ready.err = true;
        } else {
          if ev.filter == EVFILT_READ {
            ready.readable = true;
          } else if ev.filter == EVFILT_WRITE {
            ready.writable = true;
          }
          if (ev.flags & EV_EOF) != 0 {
            ready.hup = true;
            if ev.fflags != 0 {
              ready.err = true;
            }
          }
        }
        *done = true;
        waker.take()
      }
    };
    if let Some(w) = waker {
      out_waker_li.push(w);
    }
  }
}

/// Moves every waker of a released watch payload into `out_li`.
fn kind_wakers(kind: WatchKind, out_li: &mut Vec<Waker>) {
  match kind {
    WatchKind::Dir { mut wait, .. } => wait.drain(out_li),
    WatchKind::Proc { waker, .. } | WatchKind::Raw { waker, .. } => {
      if let Some(waker) = waker {
        out_li.push(waker);
      }
    }
  }
}

/// Directory watch handle registered on one [`MacDriver`]'s `kqueue`.
pub struct MacDirWatch {
  dir_fd: Cell<Option<OwnedFd>>,
  closed: Cell<bool>,
  filter: WatchFilter,
  token: u64,
  driver: Weak<RefCell<DriverInner>>,
}

// One parked handle stays small: descriptor, two flags, the filter word, the
// slot token and the loop link, with no path or snapshot state to carry.
const _: () = assert!(size_of::<MacDirWatch>() <= 32);

impl MacDirWatch {
  /// Idempotently removes the kernel `EVFILT_VNODE` filter and closes the descriptor.
  fn close_inner(&self) {
    if self.closed.get() {
      return;
    }
    let Some(inner_rc) = self.driver.upgrade() else {
      self.closed.set(true);
      let _ = self.dir_fd.take();
      return;
    };
    let stale_li = match inner_rc.try_borrow_mut() {
      Ok(mut inner) => {
        self.closed.set(true);
        let mut li = Vec::new();
        if let Some(kind) = inner.watch.remove(self.token) {
          kind_wakers(kind, &mut li);
        }
        li
      }
      Err(_) => {
        // The loop is busy for the duration of one harvest or poll, so the
        // close is queued for its next turn instead of leaking the slot and
        // the descriptor.
        self.closed.set(true);
        defer_watch_close(&self.driver, self.token, self.dir_fd.take());
        return;
      }
    };
    // The `O_EVTONLY` descriptor carries the filter: XNU removes the knotes of
    // a descriptor when it closes, so dropping it removes the registration and
    // no `EV_DELETE` is issued.
    drop(self.dir_fd.take());
    drop(stale_li);
  }
}

/// Removes one queued watch slot and moves its parked wakers into `out_li`.
pub(super) fn apply_close(inner: &mut DriverInner, token: u64, out_li: &mut Vec<Waker>) {
  if let Some(kind) = inner.watch.remove(token) {
    kind_wakers(kind, out_li);
  }
}

impl Drop for MacDirWatch {
  fn drop(&mut self) {
    self.close_inner();
  }
}

/// Appends the directory-level event a vnode report names.
fn push_flag_event(watch: &MacDirWatch, flag: u32, out_li: &mut Vec<DirEvent>) -> usize {
  let before = out_li.len();
  if (flag & NOTE_DELETE) != 0 && watch.filter.contains_remove() {
    out_li.push(DirEvent {
      kind: DirEventKind::Remove,
      name: PathOwned::default(),
    });
  }
  if (flag & NOTE_RENAME) != 0 && watch.filter.contains_rename() {
    out_li.push(DirEvent {
      kind: DirEventKind::RenameTo,
      name: PathOwned::default(),
    });
  }
  if (flag & NOTE_ATTRIB) != 0 && watch.filter.contains_attrib() {
    out_li.push(DirEvent {
      kind: DirEventKind::Attrib,
      name: PathOwned::default(),
    });
  }
  if (flag & (NOTE_WRITE | NOTE_EXTEND)) != 0 {
    let wants_data = watch.filter.contains_write()
      || watch.filter.contains_create()
      || watch.filter.contains_remove();
    if wants_data {
      let kind = if (flag & NOTE_EXTEND) != 0 || watch.filter.contains_write() {
        DirEventKind::Write
      } else if watch.filter.contains_create() {
        DirEventKind::Create
      } else {
        DirEventKind::Remove
      };
      out_li.push(DirEvent {
        kind,
        name: PathOwned::default(),
      });
    } else if watch.filter.contains_rename() && (flag & NOTE_RENAME) == 0 {
      // A directory-level `NOTE_WRITE` is the only report of an entry rename,
      // so a rename-only watch maps it to one rescan hint. A `NOTE_RENAME`
      // report in the same batch already produced the hint above.
      out_li.push(DirEvent {
        kind: DirEventKind::RenameTo,
        name: PathOwned::default(),
      });
    }
  }
  if out_li.len() == before {
    out_li.push(DirEvent {
      kind: DirEventKind::Write,
      name: PathOwned::default(),
    });
  }
  out_li.len() - before
}

/// Clears the waker of a cancelled [`WatchDriver::dir_watch_next`] call.
struct DirWaitGuard<'a> {
  driver: &'a MacDriver,
  token: u64,
  /// Registration this future wrote, so a guard only clears its own; `None`
  /// while it never parked.
  wait: WaitId,
}

impl Drop for DirWaitGuard<'_> {
  fn drop(&mut self) {
    if matches!(self.wait, WaitId::None) {
      return;
    }
    let mut stale: Option<Waker> = None;
    if let Ok(mut inner) = self.driver.inner().try_borrow_mut()
      && let Some(WatchKind::Dir { wait, .. }) = inner.watch.get_mut(self.token)
    {
      stale = wait.remove(self.wait);
    }
    drop(stale);
  }
}

struct ProcWaitGuard<'a> {
  driver: &'a MacDriver,
  token: u64,
  pid: u32,
  done: bool,
}

impl Drop for ProcWaitGuard<'_> {
  fn drop(&mut self) {
    let mut stale_li = Vec::new();
    let mut already_delivered = false;
    match self.driver.inner().try_borrow_mut() {
      Ok(mut inner) => {
        if let Some(kind) = inner.watch.remove(self.token) {
          match kind {
            WatchKind::Proc { res, waker } => {
              if let Some(waker) = waker {
                stale_li.push(waker);
              }
              already_delivered = res.is_some();
            }
            other => kind_wakers(other, &mut stale_li),
          }
        }
      }
      Err(_) => {
        // The loop is busy for the duration of one harvest or poll, so the slot
        // removal waits for its next turn: `WatchState` has no idle reclaim,
        // and a slot skipped here would leak for the loop's whole life.
        defer_watch_close(&Rc::downgrade(self.driver.inner()), self.token, None);
      }
    }
    drop(stale_li);
    if !self.done && !already_delivered {
      let ev = kevent64_s {
        ident: u64::from(self.pid),
        filter: EVFILT_PROC,
        flags: EV_DELETE | EV_UDATA_SPECIFIC,
        fflags: 0,
        data: 0,
        udata: self.token,
        ext: [0, 0],
      };
      let _ = self.driver.submit_change_sync(&[ev]);
    }
  }
}

struct RawWaitGuard<'a> {
  driver: &'a MacDriver,
  token: u64,
  handle: RawFd,
  need_del_read: bool,
  need_del_write: bool,
}

impl Drop for RawWaitGuard<'_> {
  fn drop(&mut self) {
    let mut stale_li = Vec::new();
    match self.driver.inner().try_borrow_mut() {
      Ok(mut inner) => {
        if let Some(kind) = inner.watch.remove(self.token) {
          match kind {
            WatchKind::Raw {
              ready,
              done,
              err,
              waker,
            } => {
              if let Some(waker) = waker {
                stale_li.push(waker);
              }
              if done && err.is_none() {
                if ready.readable {
                  self.need_del_read = false;
                }
                if ready.writable {
                  self.need_del_write = false;
                }
              }
            }
            other => kind_wakers(other, &mut stale_li),
          }
        }
      }
      Err(_) => {
        // The loop is busy for the duration of one harvest or poll, so the slot
        // removal waits for its next turn: `WatchState` has no idle reclaim,
        // and a slot skipped here would leak for the loop's whole life.
        defer_watch_close(&Rc::downgrade(self.driver.inner()), self.token, None);
      }
    }
    drop(stale_li);
    let mut del_li = [EMPTY_EVENT; 2];
    let mut del_cnt = 0;
    if self.need_del_read {
      del_li[del_cnt] = kevent64_s {
        ident: self.handle as u64,
        filter: EVFILT_READ,
        flags: EV_DELETE | EV_UDATA_SPECIFIC,
        fflags: 0,
        data: 0,
        udata: self.token,
        ext: [0, 0],
      };
      del_cnt += 1;
    }
    if self.need_del_write {
      del_li[del_cnt] = kevent64_s {
        ident: self.handle as u64,
        filter: EVFILT_WRITE,
        flags: EV_DELETE | EV_UDATA_SPECIFIC,
        fflags: 0,
        data: 0,
        udata: self.token,
        ext: [0, 0],
      };
      del_cnt += 1;
    }
    if del_cnt != 0 {
      let _ = self.driver.submit_change_sync(&del_li[..del_cnt]);
    }
  }
}

impl WatchDriver for MacDriver {
  type DirWatch = MacDirWatch;
  type WatchRawHandle = RawFd;

  fn dir_watch_open(&self, path: PathView<'_>, filter: WatchFilter) -> IoResult<Self::DirWatch> {
    if filter.is_empty() {
      return Err(IoError::invalid_input(
        "dir watch filter selects no event class",
      ));
    }
    let cpath = path_to_cstring(path.as_path())?;
    let fd = retry_eintr(|| {
      // SAFETY: `cpath` owns a valid NUL-terminated buffer for `open`.
      unsafe { open(cpath.as_ptr(), O_EVTONLY | O_CLOEXEC) }
    })?;
    // SAFETY: `fd` is a fresh `O_EVTONLY` descriptor returned by `open`.
    let dir_fd = unsafe { OwnedFd::from_raw_fd(fd) };
    let raw_fd = dir_fd.as_raw_fd();

    let token = self.inner().borrow_mut().watch.alloc(WatchKind::Dir {
      pending_flag: 0,
      err: None,
      wait: WaitSet::new(),
    });
    let ev = kevent64_s {
      ident: raw_fd as u64,
      filter: EVFILT_VNODE,
      flags: EV_ADD | EV_CLEAR,
      fflags: filter_to_vnode_flag(filter),
      data: 0,
      udata: token,
      ext: [0, 0],
    };
    if let Err(err) = self.submit_change_sync(&[ev]) {
      let removed = self.inner().borrow_mut().watch.remove(token);
      drop(removed);
      return Err(err);
    }

    Ok(MacDirWatch {
      dir_fd: Cell::new(Some(dir_fd)),
      closed: Cell::new(false),
      filter,
      token,
      driver: Rc::downgrade(self.inner()),
    })
  }

  async fn dir_watch_next(
    &self,
    watch: &Self::DirWatch,
    out_li: &mut Vec<DirEvent>,
  ) -> IoResult<usize> {
    if watch.closed.get() {
      return Err(IoError::closed());
    }
    let Some(owner) = watch.driver.upgrade() else {
      return Err(IoError::closed());
    };
    if !Rc::ptr_eq(&owner, self.inner()) {
      return Err(foreign_handle(TXT_FOREIGN_WATCH));
    }
    drop(owner);
    let mut wait_guard = DirWaitGuard {
      driver: self,
      token: watch.token,
      wait: WaitId::None,
    };
    let flag = poll_fn(|cx| {
      if watch.closed.get() {
        return Poll::Ready(Err(IoError::closed()));
      }
      let (res, stale) = {
        let mut inner = self.inner().borrow_mut();
        let Some(WatchKind::Dir {
          pending_flag,
          err,
          wait,
        }) = inner.watch.get_mut(watch.token)
        else {
          return Poll::Ready(Err(IoError::closed()));
        };
        if let Some(code) = err.take() {
          return Poll::Ready(Err(IoError::from(io::Error::from_raw_os_error(code))));
        }
        if *pending_flag != 0 {
          let flag = *pending_flag;
          *pending_flag = 0;
          return Poll::Ready(Ok(flag));
        }
        // Refresh only this wait's registration; a changed waker leaves the
        // old one for a drop after the driver borrow ends, and two waits never
        // overwrite each other.
        let (id, stale) = wait.park(wait_guard.wait, cx.waker());
        wait_guard.wait = id;
        (Poll::Pending, stale)
      };
      drop(stale);
      res
    })
    .await?;
    drop(wait_guard);

    Ok(push_flag_event(watch, flag, out_li))
  }

  fn dir_watch_close(&self, watch: Self::DirWatch) -> IoResult<()> {
    // A handle opened by another loop keeps its slot and kernel filter there;
    // rejecting the close before it is marked leaves the owner to release them.
    if !watch.closed.get()
      && watch
        .driver
        .upgrade()
        .is_some_and(|owner| !Rc::ptr_eq(&owner, self.inner()))
    {
      return Err(foreign_handle(TXT_FOREIGN_WATCH));
    }
    watch.close_inner();
    drop(watch);
    Ok(())
  }

  async fn proc_wait_exit(&self, pid: u32) -> IoResult<ProcExitStatus> {
    if pid == 0 || pid_t::try_from(pid).is_err() {
      return Err(IoError::invalid_input("invalid process id"));
    }
    let token = self.inner().borrow_mut().watch.alloc(WatchKind::Proc {
      res: None,
      waker: None,
    });
    let mut guard = ProcWaitGuard {
      driver: self,
      token,
      pid,
      done: false,
    };
    let ev = kevent64_s {
      ident: u64::from(pid),
      filter: EVFILT_PROC,
      flags: EV_ADD | EV_ONESHOT | EV_UDATA_SPECIFIC,
      fflags: NOTE_EXIT | NOTE_EXITSTATUS,
      data: 0,
      udata: token,
      ext: [0, 0],
    };
    if let Err(err) = self.submit_change_sync(&[ev]) {
      if err.raw_os_error() != Some(ESRCH) {
        guard.done = true;
        return Err(err);
      }
      // XNU rejects an `EVFILT_PROC` registration with `ESRCH` as soon as the
      // child starts exiting, while `waitpid` only returns it once the process
      // is a reapable zombie. Block on the loop's disk pool until the exit
      // transition finishes, keeping the event loop free.
      let status = self
        .fs_pool()?
        .run_blocking(move || {
          let mut st: c_int = 0;
          loop {
            // SAFETY: `st` points to a local writable `c_int`.
            let waited = unsafe { waitpid(pid as pid_t, &raw mut st, 0) };
            if waited == pid as pid_t {
              return Ok(decode_proc_status(i64::from(st)));
            }
            if waited < 0 {
              let err = last_os_err();
              if !interrupted(&err) {
                return Err(err);
              }
            }
          }
        })
        .await?;
      guard.done = true;
      return Ok(status);
    }

    let raw_res = poll_fn(|cx| {
      let (poll, stale_waker) = {
        let mut inner = self.inner().borrow_mut();
        let Some(WatchKind::Proc { res, waker }) = inner.watch.get_mut(token) else {
          return Poll::Ready(Err(IoError::from(io::Error::from_raw_os_error(ENOENT))));
        };
        if let Some(outcome) = res.take() {
          guard.done = true;
          return Poll::Ready(outcome.map_err(|code| io::Error::from_raw_os_error(code).into()));
        }
        (Poll::Pending, waker.replace(cx.waker().clone()))
      };
      drop(stale_waker);
      poll
    })
    .await?;

    Ok(decode_proc_status(raw_res))
  }

  /// Waits for `kind` readiness on a raw non-socket `handle`.
  ///
  /// The handle must not target a descriptor this loop already registered as a
  /// socket: the reactor owns that descriptor's readiness lifecycle (staged
  /// arming, park and resume), so a second waiter would race those transitions.
  /// Such a descriptor is rejected with `InvalidInput`.
  ///
  /// Each wait registers its own `EV_UDATA_SPECIFIC` knote, so concurrent waits
  /// on one handle match the kernel by their slot token instead of by
  /// `(ident, filter)`.
  async fn raw_fd_wait(
    &self,
    handle: Self::WatchRawHandle,
    kind: RawPollKind,
  ) -> IoResult<RawPollReady> {
    if handle < 0 {
      return Err(IoError::closed());
    }
    // `kevent64` reports `EBADF` itself, so no extra `fcntl` probe is needed.
    let want_read = matches!(kind, RawPollKind::Read | RawPollKind::ReadWrite);
    let want_write = matches!(kind, RawPollKind::Write | RawPollKind::ReadWrite);
    let token = {
      let mut inner = self.inner().borrow_mut();
      // A descriptor this loop adopted as a socket is owned by the reactor;
      // a raw waiter would race its arming and release, so it is refused.
      #[cfg(feature = "net")]
      if inner.sock_key_by_fd.contains_key(&handle) {
        return Err(invalid_input(TXT_RAW_FD_OWNED));
      }
      inner.watch.alloc(WatchKind::Raw {
        ready: RawPollReady::default(),
        done: false,
        err: None,
        waker: None,
      })
    };
    let mut guard = RawWaitGuard {
      driver: self,
      token,
      handle,
      need_del_read: want_read,
      need_del_write: want_write,
    };
    let mut change_li = [EMPTY_EVENT; 2];
    let mut change_cnt = 0;
    if want_read {
      change_li[change_cnt] = kevent64_s {
        ident: handle as u64,
        filter: EVFILT_READ,
        flags: EV_ADD | EV_CLEAR | EV_ONESHOT | EV_UDATA_SPECIFIC,
        fflags: 0,
        data: 0,
        udata: token,
        ext: [0, 0],
      };
      change_cnt += 1;
    }
    if want_write {
      change_li[change_cnt] = kevent64_s {
        ident: handle as u64,
        filter: EVFILT_WRITE,
        flags: EV_ADD | EV_CLEAR | EV_ONESHOT | EV_UDATA_SPECIFIC,
        fflags: 0,
        data: 0,
        udata: token,
        ext: [0, 0],
      };
      change_cnt += 1;
    }
    self.submit_change_sync(&change_li[..change_cnt])?;

    let out = poll_fn(|cx| {
      let (poll, stale_waker) = {
        let mut inner = self.inner().borrow_mut();
        let Some(WatchKind::Raw {
          ready,
          done,
          err,
          waker,
        }) = inner.watch.get_mut(token)
        else {
          return Poll::Ready(Err(IoError::closed()));
        };
        if *done {
          if let Some(code) = err.take() {
            return Poll::Ready(Err(IoError::from(io::Error::from_raw_os_error(code))));
          }
          if ready.readable {
            guard.need_del_read = false;
          }
          if ready.writable {
            guard.need_del_write = false;
          }
          return Poll::Ready(Ok(*ready));
        }
        (Poll::Pending, waker.replace(cx.waker().clone()))
      };
      drop(stale_waker);
      poll
    })
    .await?;

    // Clean up any sibling filter (e.g. `ReadWrite` satisfied on only one side).
    drop(guard);
    Ok(out)
  }
}

#[cfg(test)]
#[path = "../tests/unit/watch.rs"]
pub(crate) mod test;
