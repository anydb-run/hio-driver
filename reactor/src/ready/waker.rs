//! Per-side parked-waker list.

use std::{ptr, task::Waker};

/// Waiters parked on one readiness side of a socket.
///
/// Two tasks may wait on the same side, for example concurrent accepts on one
/// listener or a split stream reader. The first waiter stays inline, so the
/// common single-waiter socket allocates nothing, and a second concurrent waiter
/// spills into the vector instead of overwriting the first and losing its wake.
#[derive(Default)]
pub(crate) struct WakerLi {
  /// Waker of the first parked task, stored without an allocation.
  first: Option<Waker>,
  /// Additional parked tasks; empty for the common single-waiter side.
  pub(super) rest_li: Vec<Waker>,
}

/// Whether two waker handles provably name one task.
///
/// Merging needs [`Waker::will_wake`], or an equal `data` payload under an
/// equal vtable pointer. The vtable guard keeps the payload meaningful: one
/// vtable gives `data` one interpretation, and under the executor's dedicated
/// poll vtable that interpretation is the task header. A bare `data` match
/// across different vtables proves nothing — a foreign executor may hand the
/// same static payload to unrelated tasks — so such handles never merge.
#[inline]
fn same_task(old: &Waker, waker: &Waker) -> bool {
  old.will_wake(waker) || (ptr::eq(old.vtable(), waker.vtable()) && old.data() == waker.data())
}

impl WakerLi {
  /// Registers `waker` unless this side already holds an entry for its task.
  ///
  /// Two handles merge only when they provably name one task: either
  /// [`Waker::will_wake`] says so, or both handles were built under the same
  /// vtable and carry the same `data` payload. The vtable guard is what keeps
  /// `data` meaningful. The workspace executor polls every task with its
  /// `TaskHdr` pointer under one dedicated vtable, so the re-polls of one task
  /// collapse onto one entry and a single wake reaches the task once. A waker
  /// from another executor may attach any meaning to `data` — `Waker::noop`
  /// shares one static payload across every caller — so a bare `data` match
  /// across different vtables would merge unrelated tasks and lose their
  /// wakes.
  ///
  /// A merged entry keeps the handle it already holds, so nothing is dropped
  /// inside the method: this runs under the `RefCell` borrow of the side's
  /// waiter list, and a waker destructor that synchronously polls the same
  /// socket would re-enter that borrow. Stored wakers leave only through
  /// [`WakerLi::take_all`], outside the borrow.
  pub(super) fn park(&mut self, waker: &Waker) {
    if self
      .first
      .iter_mut()
      .chain(self.rest_li.iter_mut())
      .any(|old| same_task(old, waker))
    {
      return;
    }
    match self.first {
      None => self.first = Some(waker.clone()),
      Some(_) => self.rest_li.push(waker.clone()),
    }
  }

  /// Moves every parked waker into `out`, leaving this side empty.
  pub(super) fn take_all(&mut self, out: &mut Vec<Waker>) {
    out.extend(self.first.take());
    out.append(&mut self.rest_li);
  }
}
