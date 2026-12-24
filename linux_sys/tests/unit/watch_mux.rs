//! Unit tests of the `InotifyMux` waker lifecycle.

use std::{
  borrow::Cow,
  cell::{Cell, RefCell},
  env, fs,
  future::Future,
  path::{Path, PathBuf},
  pin::{Pin, pin},
  process, ptr,
  rc::Rc,
  task::{Context, Poll, RawWaker, RawWakerVTable, Waker},
};

use hio_trait::{DirEvent, DirEventKind, IoResult, PathOwned, PathView, WatchFilter};
use libc::{IN_CREATE, IN_Q_OVERFLOW};

use super::{dir::*, mux::*, parse::*};

/// Scratch directory created for one watch and removed when the test returns.
struct TempDir(PathBuf);

impl TempDir {
  /// Creates an empty directory named after `tag` and the test process.
  fn new(tag: &str) -> Self {
    let dir = env::temp_dir().join(format!("hio-watch-mux-{}-{tag}", process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create the watched directory");
    Self(dir)
  }

  /// Path view of the directory bytes the watch registers.
  fn view(&self) -> PathView<'_> {
    PathView::new(self.0.as_os_str().as_encoded_bytes())
  }

  /// Path of a child file inside the directory.
  fn child(&self) -> PathBuf {
    self.0.join("created")
  }
}

impl Drop for TempDir {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}

/// Counter a test waker bumps on every wake.
type WakeCnt = Cell<usize>;

static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, wake, wake_by_ref, drop_none);

/// Builds a waker that increments `cnt` on every wake.
///
/// The waker borrows `cnt`, so the caller keeps the cell alive past every
/// handle.
fn count_waker(cnt: &WakeCnt) -> Waker {
  let data = ptr::from_ref(cnt).cast::<()>();
  // SAFETY: the vtable only casts the pointer back to the same `WakeCnt` and
  // never frees it.
  unsafe { Waker::from_raw(RawWaker::new(data, &VTABLE)) }
}

unsafe fn clone(data: *const ()) -> RawWaker {
  RawWaker::new(data, &VTABLE)
}

unsafe fn wake(data: *const ()) {
  // SAFETY: `count_waker` only builds handles over a live `WakeCnt`.
  let cnt = unsafe { &*data.cast::<WakeCnt>() };
  cnt.set(cnt.get() + 1);
}

unsafe fn wake_by_ref(data: *const ()) {
  // SAFETY: same as `wake`; the handle stays owned by the caller.
  unsafe { wake(data) }
}

unsafe fn drop_none(_data: *const ()) {}

/// Polls `fut` once with `waker`.
fn poll_once<F: Future>(fut: Pin<&mut F>, waker: &Waker) -> Poll<F::Output> {
  fut.poll(&mut Context::from_waker(waker))
}

/// Whether one watch still holds a parked wait registration.
///
/// `false` is the expected state of a cancelled or completed wait.
fn parked(watch: &LinuxDirWatch) -> bool {
  watch
    .mux
    .state
    .borrow()
    .watch_of
    .get(&watch.id)
    .is_some_and(|entry| !entry.wait.is_empty())
}

/// A cancelled wait must clear its waker and the poller handoff must reach the
/// surviving sibling instead of a dead one.
#[test]
fn cancelled_wait_clears_its_waker_and_poller_hands_off() {
  let mux = Rc::new(InotifyMux::open().expect("open the multiplexer"));
  let dir_a = TempDir::new("a");
  let dir_b = TempDir::new("b");
  let dir_c = TempDir::new("c");
  let _watch_a = mux
    .add_watch(dir_a.view(), WatchFilter::ALL)
    .expect("watch a");
  let watch_b = mux
    .add_watch(dir_b.view(), WatchFilter::ALL)
    .expect("watch b");
  let watch_c = mux
    .add_watch(dir_c.view(), WatchFilter::ALL)
    .expect("watch c");

  // Task A holds exclusive kernel-poll leadership, like a poller parked on the
  // shared descriptor.
  let poller = mux.try_claim_poller().expect("the first claim wins");

  let b_cnt = WakeCnt::new(0);
  let b_waker = count_waker(&b_cnt);
  let mut fut_b = Box::pin(watch_b.wait_ready());
  assert!(poll_once(fut_b.as_mut(), &b_waker).is_pending());
  assert!(parked(&watch_b), "the wait must register its waker");
  drop(fut_b);
  assert!(
    !parked(&watch_b),
    "cancelling the wait must clear its waker so the handoff cannot wake a dead task"
  );

  let c_cnt = WakeCnt::new(0);
  let c_waker = count_waker(&c_cnt);
  let mut fut_c = Box::pin(watch_c.wait_ready());
  assert!(poll_once(fut_c.as_mut(), &c_waker).is_pending());
  // Releasing leadership must reach the only live waiter.
  drop(poller);
  assert_eq!(
    c_cnt.get(),
    1,
    "the poller handoff must wake the live sibling"
  );
  assert!(
    matches!(poll_once(fut_c.as_mut(), &c_waker), Poll::Ready(Ok(()))),
    "the woken sibling must observe the opened leadership"
  );
  drop(fut_c);

  // The surviving watch drains the event its own directory produced.
  let child = dir_c.child();
  fs::write(&child, b"x").expect("create the child file");
  let mut out_li = Vec::new();
  let n = watch_c
    .drain_event_li(&mut out_li)
    .expect("the surviving watch must still receive events");
  assert!(n > 0, "the created file must be reported");
  assert!(
    out_li.iter().any(|ev| ev.kind == DirEventKind::Create
      && ev.name.as_bytes() == child.file_name().unwrap().as_encoded_bytes()),
    "the event must name the created file"
  );
}

/// Waker whose destructor closes the watched handle synchronously.
///
/// A replaced waker dropped while the state is borrowed would make that close
/// panic on `borrow_mut`, so this proves the replacement leaves the borrow.
struct Reenter {
  /// Watch the destructor closes, kept alive by the test.
  watch: *const LinuxDirWatch,
}

static REENTER_VTABLE: RawWakerVTable =
  RawWakerVTable::new(reenter_clone, noop_wake, noop_wake_by_ref, reenter_drop);

/// Builds a waker whose last handle closes `watch` when dropped.
fn reenter_waker(re: &Reenter) -> Waker {
  let data = ptr::from_ref(re).cast::<()>();
  // SAFETY: the vtable casts the pointer back to the same live `Reenter`.
  unsafe { Waker::from_raw(RawWaker::new(data, &REENTER_VTABLE)) }
}

unsafe fn reenter_clone(data: *const ()) -> RawWaker {
  RawWaker::new(data, &REENTER_VTABLE)
}

unsafe fn noop_wake(_data: *const ()) {}

unsafe fn noop_wake_by_ref(_data: *const ()) {}

unsafe fn reenter_drop(data: *const ()) {
  // SAFETY: `reenter_waker` only builds handles over a live `Reenter`, whose
  // watch outlives every handle.
  let watch = unsafe { &*(*data.cast::<Reenter>()).watch };
  watch.close();
}

/// The waker one wait replaces must drop outside the state borrow.
#[test]
fn replaced_waker_drops_outside_the_state_borrow() {
  let mux = Rc::new(InotifyMux::open().expect("open the multiplexer"));
  let dir = TempDir::new("replace");
  let watch = mux.add_watch(dir.view(), WatchFilter::ALL).expect("watch");
  let poller = mux.try_claim_poller().expect("claim the poller");
  let re = Reenter {
    watch: &raw const watch,
  };

  let mut fut = Box::pin(watch.wait_ready());
  let first = reenter_waker(&re);
  assert!(poll_once(fut.as_mut(), &first).is_pending());
  assert!(
    !watch.is_closed(),
    "installing the first waker must not close the watch"
  );
  // The second poll replaces the parked reenter waker; its destructor runs
  // after the state borrow ends instead of panicking inside the replace.
  let _keep_first = first;
  assert!(poll_once(fut.as_mut(), Waker::noop()).is_pending());
  assert!(
    watch.is_closed(),
    "the replaced waker destructor must have closed the watch"
  );
  drop(fut);
  drop(poller);
  assert!(
    Path::new(&dir.0).exists(),
    "the directory outlives the watch"
  );
}

/// Appends one synthetic `inotify_event` record, padding `name` with NUL
/// bytes exactly as the kernel does.
fn push_event(buf: &mut Vec<u8>, wd: i32, mask: u32, name: &[u8]) {
  // The kernel reports no name bytes for a watch-level event, and pads a
  // child name with its NUL terminator to a four-byte boundary.
  let len = if name.is_empty() {
    0
  } else {
    (name.len() + 1).div_ceil(4) * 4
  };
  buf.extend_from_slice(&(wd as u32).to_ne_bytes());
  buf.extend_from_slice(&mask.to_ne_bytes());
  buf.extend_from_slice(&0u32.to_ne_bytes());
  buf.extend_from_slice(&(len as u32).to_ne_bytes());
  buf.extend_from_slice(name);
  buf.resize(buf.len() + len - name.len(), 0);
}

/// The record walker decodes overflow records and exposes raw name bytes.
#[test]
fn parse_inotify_overflow_and_raw_name() {
  let mut buf = Vec::new();
  push_event(&mut buf, -1, IN_Q_OVERFLOW, b"");
  let mut out_li = Vec::new();
  parse_inotify_each(&buf, |_wd, _mask, ev| out_li.extend(ev));
  assert_eq!(out_li.len(), 1);
  assert_eq!(out_li[0].kind, DirEventKind::Overflow);
  assert!(out_li[0].name.is_empty());

  let raw_name = b"raw_\xff\xfe";
  let mut buf = Vec::new();
  push_event(&mut buf, 1, IN_CREATE, raw_name);
  let mut out_li = Vec::new();
  parse_inotify_each(&buf, |_wd, _mask, ev| out_li.extend(ev));
  assert_eq!(out_li.len(), 1);
  assert_eq!(out_li[0].kind, DirEventKind::Create);
  assert_eq!(out_li[0].name.as_bytes(), raw_name);
}

/// Releasing the poller and then cancelling the notified wait before it resumes
/// must pass the offer to the next parked wait instead of stranding it.
#[test]
fn cancelled_receiver_passes_the_pollership_on() {
  let mux = Rc::new(InotifyMux::open().expect("open the multiplexer"));
  let dir_a = TempDir::new("offer-a");
  let dir_b = TempDir::new("offer-b");
  let dir_c = TempDir::new("offer-c");
  let _watch_a = mux
    .add_watch(dir_a.view(), WatchFilter::ALL)
    .expect("watch a");
  let watch_b = mux
    .add_watch(dir_b.view(), WatchFilter::ALL)
    .expect("watch b");
  let watch_c = mux
    .add_watch(dir_c.view(), WatchFilter::ALL)
    .expect("watch c");

  let poller = mux.try_claim_poller().expect("the first claim wins");
  let b_cnt = WakeCnt::new(0);
  let c_cnt = WakeCnt::new(0);
  let b_waker = count_waker(&b_cnt);
  let c_waker = count_waker(&c_cnt);
  let mut fut_b = Box::pin(watch_b.wait_ready());
  let mut fut_c = Box::pin(watch_c.wait_ready());
  assert!(poll_once(fut_b.as_mut(), &b_waker).is_pending());
  assert!(poll_once(fut_c.as_mut(), &c_waker).is_pending());
  assert!(
    parked(&watch_b) && parked(&watch_c),
    "both waits must register before the release"
  );

  // The release wakes exactly one parked wait and keeps the offer recorded
  // until that wait resumes.
  drop(poller);
  assert_eq!(
    b_cnt.get() + c_cnt.get(),
    1,
    "the released poller notifies one wait"
  );
  assert!(
    mux.state.borrow().poll_offer.is_some(),
    "the offer stays outstanding until its wait resumes"
  );
  let b_chosen = b_cnt.get() == 1;

  // Cancel the notified wait before it polls again: only the transfer can
  // reach the survivor, since it is neither in the kernel wait nor scheduled.
  let mut survivor = if b_chosen {
    drop(fut_b);
    fut_c
  } else {
    drop(fut_c);
    fut_b
  };
  let survivor_cnt = if b_chosen { &c_cnt } else { &b_cnt };
  let survivor_waker = if b_chosen {
    c_waker.clone()
  } else {
    b_waker.clone()
  };
  assert_eq!(
    survivor_cnt.get(),
    1,
    "cancelling the receiver must hand the pollership to the survivor"
  );

  // The woken survivor observes the open leadership and takes it.
  assert!(matches!(
    poll_once(survivor.as_mut(), &survivor_waker),
    Poll::Ready(Ok(()))
  ));
  let poller = mux
    .try_claim_poller()
    .expect("the survivor takes leadership");
  assert!(
    mux.state.borrow().poll_offer.is_none(),
    "claiming consumes the offer"
  );
  // Once the pollership is claimed, a late cancellation never hands off again.
  let wakes = survivor_cnt.get();
  drop(survivor);
  assert_eq!(
    survivor_cnt.get(),
    wakes,
    "a claimed pollership must not be handed off twice"
  );

  // The surviving watch drains the event of the directory it owns.
  let (survivor_watch, survivor_dir) = if b_chosen {
    (&watch_c, &dir_c)
  } else {
    (&watch_b, &dir_b)
  };
  let child = survivor_dir.child();
  fs::write(&child, b"x").expect("create the child file");
  let mut out_li = Vec::new();
  survivor_watch
    .pump_and_drain(&mut out_li)
    .expect("the survivor pumps the shared descriptor");
  assert!(
    out_li.iter().any(|ev| ev.kind == DirEventKind::Create
      && ev.name.as_bytes() == child.file_name().unwrap().as_encoded_bytes()),
    "the survivor must read the created file event"
  );
  drop(poller);
}

/// Two waits on one shared handle each register independently: cancelling
/// either leaves the survivor notified and the event is consumed exactly once.
fn two_waits_on_one_handle(shared_waker: bool, cancel_first: bool) {
  let tag = format!("multi-{}-{shared_waker}-{cancel_first}", process::id());
  let mux = Rc::new(InotifyMux::open().expect("open the multiplexer"));
  let dir_a = TempDir::new(&format!("{tag}-a"));
  let dir_b = TempDir::new(&format!("{tag}-b"));
  let _watch_a = mux
    .add_watch(dir_a.view(), WatchFilter::ALL)
    .expect("watch a");
  let watch_b = mux
    .add_watch(dir_b.view(), WatchFilter::ALL)
    .expect("watch b");

  // Another watch keeps the pollership, so both waits on `b` park.
  let poller = mux.try_claim_poller().expect("the first claim wins");
  let cnt1 = WakeCnt::new(0);
  let cnt2 = WakeCnt::new(0);
  let waker1 = count_waker(&cnt1);
  let waker2 = if shared_waker {
    waker1.clone()
  } else {
    count_waker(&cnt2)
  };
  let mut fut1 = Box::pin(watch_b.wait_ready());
  let mut fut2 = Box::pin(watch_b.wait_ready());
  assert!(poll_once(fut1.as_mut(), &waker1).is_pending());
  assert!(poll_once(fut2.as_mut(), &waker2).is_pending());
  assert!(parked(&watch_b), "the first wait must register");

  // Cancelling one registration must leave the other one parked.
  let mut survivor = if cancel_first {
    drop(fut1);
    fut2
  } else {
    drop(fut2);
    fut1
  };
  assert!(
    parked(&watch_b),
    "cancelling one wait must keep the sibling registration"
  );

  // Route an event to the shared handle through the active poller.
  let child = dir_b.child();
  fs::write(&child, b"x").expect("create the child file");
  let mut sink = Vec::new();
  _watch_a
    .pump_and_drain(&mut sink)
    .expect("pump the shared descriptor");
  // A shared waker always counts into `cnt1`; otherwise the survivor's future
  // decides which counter it owns.
  let survivor_cnt = if shared_waker || !cancel_first {
    &cnt1
  } else {
    &cnt2
  };
  assert_eq!(
    survivor_cnt.get(),
    1,
    "enqueueing must wake the surviving registration exactly once"
  );
  if !shared_waker {
    let cancelled_cnt = if cancel_first { &cnt1 } else { &cnt2 };
    assert_eq!(
      cancelled_cnt.get(),
      0,
      "a cancelled wait must never be woken"
    );
  }

  let survivor_waker = if cancel_first {
    waker2.clone()
  } else {
    waker1.clone()
  };
  assert!(matches!(
    poll_once(survivor.as_mut(), &survivor_waker),
    Poll::Ready(Ok(()))
  ));
  let mut out_li = Vec::new();
  assert!(
    watch_b
      .drain_event_li(&mut out_li)
      .expect("the survivor drains the event")
      > 0
  );
  assert!(
    out_li.iter().any(|ev| ev.kind == DirEventKind::Create
      && ev.name.as_bytes() == child.file_name().unwrap().as_encoded_bytes()),
    "the survivor must receive the routed event"
  );
  let mut again = Vec::new();
  assert_eq!(
    watch_b
      .drain_event_li(&mut again)
      .expect("the second drain succeeds"),
    0,
    "the event must be consumed exactly once"
  );
  drop(survivor);
  drop(poller);
}

/// Shared and distinct wakers, cancelling the first or the second wait: every
/// combination must notify the survivor and lose no event.
#[test]
fn same_handle_waits_cancel_independently() {
  for shared_waker in [false, true] {
    for cancel_first in [false, true] {
      two_waits_on_one_handle(shared_waker, cancel_first);
    }
  }
}

/// A, B, C and D on distinct directories: releasing A offers the pollership to
/// one of B/C, while D resumes on an already queued event. Neither D's queued
/// event nor an unrelated empty-queue resume may consume the offer, and
/// cancelling the selected wait must forward it to the last live waiter.
#[test]
fn unrelated_ready_keeps_the_offer_until_claim() {
  let mux = Rc::new(InotifyMux::open().expect("open the multiplexer"));
  let dir_a = TempDir::new("offer3-a");
  let dir_b = TempDir::new("offer3-b");
  let dir_c = TempDir::new("offer3-c");
  let dir_d = TempDir::new("offer3-d");
  let dir_e = TempDir::new("offer3-e");
  let watch_a = mux
    .add_watch(dir_a.view(), WatchFilter::ALL)
    .expect("watch a");
  let watch_b = mux
    .add_watch(dir_b.view(), WatchFilter::ALL)
    .expect("watch b");
  let watch_c = mux
    .add_watch(dir_c.view(), WatchFilter::ALL)
    .expect("watch c");
  let watch_d = mux
    .add_watch(dir_d.view(), WatchFilter::ALL)
    .expect("watch d");
  let watch_e = mux
    .add_watch(dir_e.view(), WatchFilter::ALL)
    .expect("watch e");
  let watch_li = [&watch_b, &watch_c, &watch_e];
  let dir_li = [&dir_b, &dir_c, &dir_e];

  let poller = mux.try_claim_poller().expect("the first claim wins");
  let cnt = [WakeCnt::new(0), WakeCnt::new(0), WakeCnt::new(0)];
  let waker_li = [
    count_waker(&cnt[0]),
    count_waker(&cnt[1]),
    count_waker(&cnt[2]),
  ];
  let mut futs = [
    watch_b.wait_ready(),
    watch_c.wait_ready(),
    watch_e.wait_ready(),
  ]
  .map(|fut| Some(Box::pin(fut)));
  for i in 0..3 {
    assert!(poll_once(futs[i].as_mut().unwrap().as_mut(), &waker_li[i]).is_pending());
  }
  let d_cnt = WakeCnt::new(0);
  let d_waker = count_waker(&d_cnt);
  let mut fut_d = Some(Box::pin(watch_d.wait_ready()));
  assert!(poll_once(fut_d.as_mut().unwrap().as_mut(), &d_waker).is_pending());

  // The active poller reads D's queued event, taking D's registration and
  // waking it though the handoff does not select it.
  fs::write(dir_d.child(), b"x").expect("create the child in d");
  let mut out_a = Vec::new();
  watch_a
    .pump_and_drain(&mut out_a)
    .expect("pump the shared descriptor");
  assert_eq!(d_cnt.get(), 1, "the enqueue must wake D");
  assert!(cnt.iter().all(|cnt| cnt.get() == 0));

  // Releasing the poller offers leadership to exactly one of B/C/E.
  drop(poller);
  assert_eq!(cnt.iter().map(WakeCnt::get).sum::<usize>(), 1);
  let chosen = (0..3)
    .find(|&i| cnt[i].get() == 1)
    .expect("one wait receives the offer");
  let offer = mux.state.borrow().poll_offer;
  assert_eq!(
    offer.map(|(id, _)| id),
    Some(watch_li[chosen].id),
    "the offer names the selected watch"
  );

  // D resumes on its queued event and returns without taking over.
  assert!(matches!(
    poll_once(fut_d.as_mut().unwrap().as_mut(), &d_waker),
    Poll::Ready(Ok(()))
  ));
  let mut out_d = Vec::new();
  assert!(
    watch_d.drain_queued_li(&mut out_d).expect("drain d") > 0,
    "D must drain its queued events"
  );
  drop(fut_d);
  assert_eq!(
    mux.state.borrow().poll_offer,
    offer,
    "an unrelated queued event must not consume the offer"
  );

  // An unrelated wait with an empty queue resumes on the open leadership and
  // returns without claiming; the offer must survive that too.
  let unrelated = (0..3)
    .find(|&i| i != chosen)
    .expect("an unrelated empty-queue wait");
  assert!(matches!(
    poll_once(
      futs[unrelated].as_mut().unwrap().as_mut(),
      &waker_li[unrelated]
    ),
    Poll::Ready(Ok(()))
  ));
  drop(futs[unrelated].take());
  assert_eq!(
    mux.state.borrow().poll_offer,
    offer,
    "returning an unrelated wait must not consume the offer"
  );
  assert_eq!(cnt[unrelated].get(), 0);

  // Cancelling the selected wait before it takes over forwards the offer.
  let survivor = (0..3)
    .find(|&i| i != chosen && i != unrelated)
    .expect("a live survivor");
  drop(futs[chosen].take());
  assert_eq!(
    cnt[survivor].get(),
    1,
    "the survivor is woken exactly once by the forwarded offer"
  );

  // The survivor resumes on the forwarded offer and takes the pollership.
  assert!(matches!(
    poll_once(
      futs[survivor].as_mut().unwrap().as_mut(),
      &waker_li[survivor]
    ),
    Poll::Ready(Ok(()))
  ));
  let poller = mux
    .try_claim_poller()
    .expect("the survivor takes leadership");
  assert!(mux.state.borrow().poll_offer.is_none());
  assert_eq!(
    cnt[survivor].get(),
    1,
    "taking the pollership adds no extra wake"
  );

  // The surviving watch reads its own directory event.
  let child = dir_li[survivor].child();
  fs::write(&child, b"y").expect("create the survivor child");
  let mut out_li = Vec::new();
  watch_li[survivor]
    .pump_and_drain(&mut out_li)
    .expect("pump the survivor");
  assert!(
    out_li.iter().any(|ev| ev.kind == DirEventKind::Create
      && ev.name.as_bytes() == child.file_name().unwrap().as_encoded_bytes()),
    "the survivor must read the created file event"
  );
  drop(futs[survivor].take());
  drop(poller);
}

/// The selected wait holding the guard across its pollership claim must not
/// wake a parked sibling.
#[test]
fn normal_takeover_wakes_nobody_extra() {
  let mux = Rc::new(InotifyMux::open().expect("open the multiplexer"));
  let dir_a = TempDir::new("takeover-a");
  let dir_b = TempDir::new("takeover-b");
  let dir_c = TempDir::new("takeover-c");
  let _watch_a = mux
    .add_watch(dir_a.view(), WatchFilter::ALL)
    .expect("watch a");
  let watch_b = mux
    .add_watch(dir_b.view(), WatchFilter::ALL)
    .expect("watch b");
  let watch_c = mux
    .add_watch(dir_c.view(), WatchFilter::ALL)
    .expect("watch c");
  let watch_li = [&watch_b, &watch_c];

  let poller = mux.try_claim_poller().expect("the first claim wins");
  let cnt = [WakeCnt::new(0), WakeCnt::new(0)];
  let waker_li = [count_waker(&cnt[0]), count_waker(&cnt[1])];
  let mut futs =
    [watch_b.wait_ready_guard(), watch_c.wait_ready_guard()].map(|fut| Some(Box::pin(fut)));
  for i in 0..2 {
    assert!(poll_once(futs[i].as_mut().unwrap().as_mut(), &waker_li[i]).is_pending());
  }

  drop(poller);
  let chosen = (0..2)
    .find(|&i| cnt[i].get() == 1)
    .expect("one wait receives the offer");
  let other = 1 - chosen;
  assert_eq!(
    watch_li[chosen].id,
    mux.state.borrow().poll_offer.unwrap().0
  );

  // The selected wait resumes while still holding its registration guard.
  let mut chosen_fut = futs[chosen].take().expect("the selected future");
  let Poll::Ready(Ok(guard)) = poll_once(chosen_fut.as_mut(), &waker_li[chosen]) else {
    panic!("the selected wait must resume ready");
  };
  // Claiming consumes the offer, so dropping the guard afterwards has nothing
  // to forward and must not wake the sibling.
  let poller = mux.try_claim_poller().expect("the selected wait claims");
  assert!(mux.state.borrow().poll_offer.is_none());
  drop(guard);
  assert_eq!(
    cnt[other].get(),
    0,
    "a claimed pollership must not wake a sibling"
  );
  assert_eq!(cnt[chosen].get(), 1);
  drop(chosen_fut);
  drop(poller);
}

/// The selected wait that resumes on a queued event without claiming must still
/// forward the offer to the next live waiter.
#[test]
fn selected_wait_with_queued_event_forwards_the_offer() {
  let mux = Rc::new(InotifyMux::open().expect("open the multiplexer"));
  let dir_a = TempDir::new("selected-a");
  let dir_b = TempDir::new("selected-b");
  let dir_c = TempDir::new("selected-c");
  let _watch_a = mux
    .add_watch(dir_a.view(), WatchFilter::ALL)
    .expect("watch a");
  let watch_b = mux
    .add_watch(dir_b.view(), WatchFilter::ALL)
    .expect("watch b");
  let watch_c = mux
    .add_watch(dir_c.view(), WatchFilter::ALL)
    .expect("watch c");
  let watch_li = [&watch_b, &watch_c];

  let poller = mux.try_claim_poller().expect("the first claim wins");
  let cnt = [WakeCnt::new(0), WakeCnt::new(0)];
  let waker_li = [count_waker(&cnt[0]), count_waker(&cnt[1])];
  let mut futs = [watch_b.wait_ready(), watch_c.wait_ready()].map(|fut| Some(Box::pin(fut)));
  for i in 0..2 {
    assert!(poll_once(futs[i].as_mut().unwrap().as_mut(), &waker_li[i]).is_pending());
  }

  drop(poller);
  let chosen = (0..2)
    .find(|&i| cnt[i].get() == 1)
    .expect("one wait receives the offer");
  let other = 1 - chosen;

  // Simulate an event queued for the selected wait after the offer was made.
  let mut wake_li = Vec::new();
  {
    let mut state = mux.state.borrow_mut();
    let MuxState {
      watch_of, queued, ..
    } = &mut *state;
    let entry = watch_of
      .get_mut(&watch_li[chosen].id)
      .expect("the selected entry");
    entry.enqueue(
      Cow::Owned(DirEvent {
        kind: DirEventKind::Create,
        name: PathOwned::default(),
      }),
      queued,
      &mut wake_li,
    );
  }
  assert!(
    wake_li.is_empty(),
    "the selected registration was already taken by the offer"
  );

  // The selected wait returns on its event without claiming, so the offer must
  // continue to the last live waiter.
  assert!(matches!(
    poll_once(futs[chosen].as_mut().unwrap().as_mut(), &waker_li[chosen]),
    Poll::Ready(Ok(()))
  ));
  assert_eq!(
    cnt[other].get(),
    1,
    "an unclaimed offer must reach the next live waiter"
  );
  let mut out_li = Vec::new();
  assert!(
    watch_li[chosen]
      .drain_queued_li(&mut out_li)
      .expect("the selected wait drains its event")
      > 0
  );
  drop(futs[chosen].take());

  assert!(matches!(
    poll_once(futs[other].as_mut().unwrap().as_mut(), &waker_li[other]),
    Poll::Ready(Ok(()))
  ));
  let poller = mux.try_claim_poller().expect("the next waiter claims");
  assert!(mux.state.borrow().poll_offer.is_none());
  drop(futs[other].take());
  drop(poller);
}

/// Future that stays pending and records its own cancellation.
struct NeverReady<'a> {
  /// Set once the future is dropped.
  dropped: &'a Cell<bool>,
}

impl Future for NeverReady<'_> {
  type Output = IoResult<()>;

  fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<IoResult<()>> {
    Poll::Pending
  }
}

impl Drop for NeverReady<'_> {
  fn drop(&mut self) {
    self.dropped.set(true);
  }
}

/// Closing the handle parked in the kernel wait must wake it so the in-flight
/// wait returns closed, and the sibling parked on the same path must take over.
#[test]
fn active_poller_close_wakes_and_hands_off() {
  let mux = Rc::new(InotifyMux::open().expect("open the multiplexer"));
  let dir = TempDir::new("active-close");
  let watch_a = mux
    .add_watch(dir.view(), WatchFilter::ALL)
    .expect("watch a");
  let watch_b = mux
    .add_watch(dir.view(), WatchFilter::ALL)
    .expect("watch b");
  let dropped_a = Cell::new(false);
  let dropped_b = Cell::new(false);

  let a_cnt = WakeCnt::new(0);
  let a_waker = count_waker(&a_cnt);
  let mut out_a = Vec::new();
  let mut drive_a = pin!(drive_dir_watch(&watch_a, &mut out_a, || NeverReady {
    dropped: &dropped_a,
  }));
  assert!(poll_once(drive_a.as_mut(), &a_waker).is_pending());
  assert!(mux.state.borrow().poll_active, "A must own the kernel wait");
  assert_eq!(
    mux.state.borrow().poll_close.as_ref().map(|(id, _)| *id),
    Some(watch_a.id),
    "the parked poller must register its close notice"
  );

  let b_cnt = WakeCnt::new(0);
  let b_waker = count_waker(&b_cnt);
  let mut out_b = Vec::new();
  let mut drive_b = Box::pin(drive_dir_watch(&watch_b, &mut out_b, || NeverReady {
    dropped: &dropped_b,
  }));
  assert!(poll_once(drive_b.as_mut(), &b_waker).is_pending());
  assert!(parked(&watch_b), "B must park on the wait list");
  assert_eq!(a_cnt.get(), 0);

  // Closing the active handle wakes it without any directory event.
  watch_a.close();
  assert_eq!(
    a_cnt.get(),
    1,
    "the close notice must wake the parked poller"
  );
  assert!(matches!(
    poll_once(drive_a.as_mut(), &a_waker),
    Poll::Ready(Err(err)) if err.is_closed()
  ));
  assert!(dropped_a.get(), "the readable future must be cancelled");
  assert!(!mux.state.borrow().poll_active);
  assert!(mux.state.borrow().poll_close.is_none());
  assert_eq!(b_cnt.get(), 1, "the released pollership must wake B");
  assert!(!watch_b.is_closed(), "a sibling on the same wd stays open");

  // B takes the pollership and receives a later event.
  let child = dir.child();
  fs::write(&child, b"x").expect("create the child file");
  assert!(matches!(
    poll_once(drive_b.as_mut(), &b_waker),
    Poll::Ready(Ok(n)) if n > 0
  ));
  drop(drive_b);
  assert!(
    out_b.iter().any(|ev| ev.kind == DirEventKind::Create
      && ev.name.as_bytes() == child.file_name().unwrap().as_encoded_bytes()),
    "B must read the created file event"
  );
}

/// Closing a non-polling sibling that shares the `wd` must leave the active
/// poller's kernel wait and close notice untouched.
#[test]
fn closing_an_inactive_sibling_keeps_the_poller() {
  let mux = Rc::new(InotifyMux::open().expect("open the multiplexer"));
  let dir = TempDir::new("sibling-close");
  let watch_a = mux
    .add_watch(dir.view(), WatchFilter::ALL)
    .expect("watch a");
  let watch_b = mux
    .add_watch(dir.view(), WatchFilter::ALL)
    .expect("watch b");
  let dropped = Cell::new(false);
  let a_cnt = WakeCnt::new(0);
  let a_waker = count_waker(&a_cnt);
  let mut out_a = Vec::new();
  let mut drive_a = Box::pin(drive_dir_watch(&watch_a, &mut out_a, || NeverReady {
    dropped: &dropped,
  }));
  assert!(poll_once(drive_a.as_mut(), &a_waker).is_pending());

  watch_b.close();
  assert_eq!(
    a_cnt.get(),
    0,
    "closing a non-polling sibling must not wake the poller"
  );
  assert!(!watch_a.is_closed());
  assert_eq!(
    mux.state.borrow().poll_close.as_ref().map(|(id, _)| *id),
    Some(watch_a.id),
    "the poller keeps its close notice"
  );
  assert!(poll_once(drive_a.as_mut(), &a_waker).is_pending());

  // The kernel watch survives, so A still reads an event of the shared path.
  let child = dir.child();
  fs::write(&child, b"x").expect("create the child file");
  let mut out = Vec::new();
  watch_a
    .pump_and_drain(&mut out)
    .expect("pump the shared descriptor");
  assert!(
    out.iter().any(|ev| ev.kind == DirEventKind::Create
      && ev.name.as_bytes() == child.file_name().unwrap().as_encoded_bytes()),
    "the active poller must still receive events"
  );

  drop(drive_a);
  assert!(mux.state.borrow().poll_close.is_none());
}

/// Watch reopened from inside a close-notice wake callback.
struct Reopen {
  /// Multiplexer the callback re-registers on.
  mux: Rc<InotifyMux>,
  /// Path the callback reopens.
  path: PathBuf,
  /// Reopened handle, kept alive by the test.
  slot: RefCell<Option<LinuxDirWatch>>,
}

static REOPEN_VTABLE: RawWakerVTable =
  RawWakerVTable::new(reopen_clone, reopen_wake, reopen_wake, drop_none);

/// Builds a waker that reopens `re.path` when woken.
fn reopen_waker(re: &Reopen) -> Waker {
  let data = ptr::from_ref(re).cast::<()>();
  // SAFETY: the vtable casts the pointer back to the same live `Reopen`.
  unsafe { Waker::from_raw(RawWaker::new(data, &REOPEN_VTABLE)) }
}

unsafe fn reopen_clone(data: *const ()) -> RawWaker {
  RawWaker::new(data, &REOPEN_VTABLE)
}

/// Re-registers the watched path synchronously, as a wake callback may.
unsafe fn reopen_wake(data: *const ()) {
  // SAFETY: `reopen_waker` only builds handles over a live `Reopen`, whose slot
  // the test keeps alive.
  let re = unsafe { &*data.cast::<Reopen>() };
  if re.slot.borrow().is_some() {
    return;
  }
  let watch = re
    .mux
    .add_watch(
      PathView::new(re.path.as_os_str().as_encoded_bytes()),
      WatchFilter::ALL,
    )
    .expect("reopen the watched path");
  *re.slot.borrow_mut() = Some(watch);
}

/// The kernel unregister must precede the close wake: a callback that reopens
/// the same path must keep its fresh watch.
#[test]
fn wake_callback_reopens_the_same_path() {
  let mux = Rc::new(InotifyMux::open().expect("open the multiplexer"));
  let dir_a = TempDir::new("reopen-a");
  let dir_b = TempDir::new("reopen-b");
  let watch_a = mux
    .add_watch(dir_a.view(), WatchFilter::ALL)
    .expect("watch a");
  let watch_b = mux
    .add_watch(dir_b.view(), WatchFilter::ALL)
    .expect("watch b");
  // A holds the pollership so B parks instead of polling the descriptor.
  let poller = mux.try_claim_poller().expect("the first claim wins");
  let re = Reopen {
    mux: Rc::clone(&mux),
    path: dir_b.0.clone(),
    slot: RefCell::new(None),
  };
  let b_waker = reopen_waker(&re);
  let mut fut_b = pin!(watch_b.wait_ready());
  assert!(poll_once(fut_b.as_mut(), &b_waker).is_pending());
  assert!(parked(&watch_b));

  // Closing B wakes the reopen waker synchronously; the kernel unregister ran
  // first, so the fresh watch survives the close.
  watch_b.close();
  let reopened = re.slot.borrow();
  let watch_c = reopened
    .as_ref()
    .expect("the wake callback must reopen the path");
  assert!(
    !watch_c.is_closed(),
    "the reopened watch must stay registered"
  );
  drop(reopened);
  assert!(matches!(
    poll_once(fut_b.as_mut(), &b_waker),
    Poll::Ready(Err(err)) if err.is_closed()
  ));

  drop(poller);

  let child = dir_b.child();
  fs::write(&child, b"x").expect("create the child file");
  let mut out = Vec::new();
  watch_a
    .pump_and_drain(&mut out)
    .expect("pump the shared descriptor");
  let reopened = re.slot.borrow();
  let mut out_c = Vec::new();
  reopened
    .as_ref()
    .expect("the reopened watch")
    .drain_queued_li(&mut out_c)
    .expect("drain the reopened watch");
  assert!(
    out_c.iter().any(|ev| ev.kind == DirEventKind::Create
      && ev.name.as_bytes() == child.file_name().unwrap().as_encoded_bytes()),
    "the reopened watch must receive the created file"
  );
  assert!(!reopened.as_ref().unwrap().is_closed());
}

/// Cancelling several selected receivers in a row forwards the offer to the
/// next live waiter each time, and the last waiter takes the pollership.
#[test]
fn consecutive_cancellations_forward_the_offer() {
  let mux = Rc::new(InotifyMux::open().expect("open the multiplexer"));
  let dir_b = TempDir::new("chain-b");
  let dir_c = TempDir::new("chain-c");
  let dir_d = TempDir::new("chain-d");
  let watch_li = [
    mux
      .add_watch(dir_b.view(), WatchFilter::ALL)
      .expect("watch b"),
    mux
      .add_watch(dir_c.view(), WatchFilter::ALL)
      .expect("watch c"),
    mux
      .add_watch(dir_d.view(), WatchFilter::ALL)
      .expect("watch d"),
  ];

  let poller = mux.try_claim_poller().expect("the first claim wins");
  let cnt = [WakeCnt::new(0), WakeCnt::new(0), WakeCnt::new(0)];
  let waker_li = [
    count_waker(&cnt[0]),
    count_waker(&cnt[1]),
    count_waker(&cnt[2]),
  ];
  let mut futs = watch_li
    .each_ref()
    .map(|watch| Some(Box::pin(watch.wait_ready())));
  for i in 0..3 {
    assert!(poll_once(futs[i].as_mut().unwrap().as_mut(), &waker_li[i]).is_pending());
  }

  drop(poller);
  let first = (0..3)
    .find(|&i| cnt[i].get() == 1)
    .expect("one waiter receives the offer");
  assert_eq!(
    mux.state.borrow().poll_offer.map(|(id, _)| id),
    Some(watch_li[first].id)
  );

  // Each selected receiver exits without claiming, so the offer moves on.
  drop(futs[first].take());
  let second = (0..3)
    .find(|&i| i != first && cnt[i].get() == 1)
    .expect("the forwarded offer reaches one survivor");
  assert_eq!(
    mux.state.borrow().poll_offer.map(|(id, _)| id),
    Some(watch_li[second].id)
  );
  drop(futs[second].take());
  let last = (0..3)
    .find(|&i| i != first && i != second)
    .expect("the last live waiter");
  assert_eq!(cnt[last].get(), 1, "the last waiter is woken exactly once");
  assert_eq!(
    mux.state.borrow().poll_offer.map(|(id, _)| id),
    Some(watch_li[last].id)
  );
  // The last waiter takes the pollership; a late cancellation hands off nothing.
  assert!(matches!(
    poll_once(futs[last].as_mut().unwrap().as_mut(), &waker_li[last]),
    Poll::Ready(Ok(()))
  ));
  let poller = mux.try_claim_poller().expect("the last waiter claims");
  assert!(mux.state.borrow().poll_offer.is_none());
  assert_eq!(cnt[last].get(), 1, "claiming adds no extra wake");
  drop(futs[last].take());
  assert_eq!(cnt[last].get(), 1);
  drop(poller);
}

/// Allocation probe: only the measuring thread counts, so the parallel tests of
/// this binary never move the number.
mod alloc_probe {
  use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    sync::atomic::{AtomicUsize, Ordering},
  };

  thread_local! {
    /// Whether this thread's allocations are being measured.
    static COUNTING: Cell<bool> = const { Cell::new(false) };
  }

  #[expect(
    clippy::disallowed_types,
    reason = "a process-global allocator counter needs one atomic"
  )]
  static ALLOC_CNT: AtomicUsize = AtomicUsize::new(0);

  struct Counting;

  // SAFETY: every method forwards to `System` with the caller's layout unchanged.
  unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
      if COUNTING.try_with(Cell::get).unwrap_or(false) {
        ALLOC_CNT.fetch_add(1, Ordering::Relaxed);
      }
      // SAFETY: the caller upholds the `GlobalAlloc` contract.
      unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
      // SAFETY: the caller upholds the `GlobalAlloc` contract.
      unsafe { System.dealloc(ptr, layout) }
    }
  }

  #[global_allocator]
  static ALLOC: Counting = Counting;

  /// Runs `f` and returns the allocations the calling thread made inside it.
  pub fn probe(f: impl FnOnce()) -> usize {
    let before = ALLOC_CNT.load(Ordering::Relaxed);
    COUNTING.with(|flag| flag.set(true));
    f();
    COUNTING.with(|flag| flag.set(false));
    ALLOC_CNT.load(Ordering::Relaxed) - before
  }
}

/// Releasing the pollership and cancelling the selected receiver each wake one
/// waiter without allocating.
#[test]
fn pollership_handoff_allocates_nothing() {
  let mux = Rc::new(InotifyMux::open().expect("open the multiplexer"));
  let dir_a = TempDir::new("alloc-a");
  let dir_b = TempDir::new("alloc-b");
  let dir_c = TempDir::new("alloc-c");
  let _watch_a = mux
    .add_watch(dir_a.view(), WatchFilter::ALL)
    .expect("watch a");
  let watch_b = mux
    .add_watch(dir_b.view(), WatchFilter::ALL)
    .expect("watch b");
  let watch_c = mux
    .add_watch(dir_c.view(), WatchFilter::ALL)
    .expect("watch c");

  let poller = mux.try_claim_poller().expect("the first claim wins");
  let b_cnt = WakeCnt::new(0);
  let c_cnt = WakeCnt::new(0);
  let b_waker = count_waker(&b_cnt);
  let c_waker = count_waker(&c_cnt);
  let mut fut_b = Box::pin(watch_b.wait_ready());
  let mut fut_c = Box::pin(watch_c.wait_ready());
  assert!(poll_once(fut_b.as_mut(), &b_waker).is_pending());
  assert!(poll_once(fut_c.as_mut(), &c_waker).is_pending());
  assert!(parked(&watch_b) && parked(&watch_c));

  let allocs = alloc_probe::probe(|| drop(poller));
  assert_eq!(allocs, 0, "releasing the pollership must not allocate");
  assert_eq!(
    b_cnt.get() + c_cnt.get(),
    1,
    "one waiter receives the offer"
  );
  let b_chosen = b_cnt.get() == 1;

  // Cancelling the selected receiver forwards the offer, again without an
  // allocation; the surviving future is dropped later, outside the measurement.
  let (mut survivor, survivor_cnt) = if b_chosen {
    let allocs = alloc_probe::probe(|| drop(fut_b));
    assert_eq!(allocs, 0, "forwarding the offer must not allocate");
    (fut_c, &c_cnt)
  } else {
    let allocs = alloc_probe::probe(|| drop(fut_c));
    assert_eq!(allocs, 0, "forwarding the offer must not allocate");
    (fut_b, &b_cnt)
  };
  assert_eq!(
    survivor_cnt.get(),
    1,
    "the survivor is woken exactly once by the forwarded offer"
  );
  let survivor_waker = if b_chosen {
    c_waker.clone()
  } else {
    b_waker.clone()
  };

  assert!(matches!(
    poll_once(survivor.as_mut(), &survivor_waker),
    Poll::Ready(Ok(()))
  ));
  let poller = mux.try_claim_poller().expect("the survivor claims");
  assert!(mux.state.borrow().poll_offer.is_none());
  assert_eq!(survivor_cnt.get(), 1);
  drop(survivor);
  drop(poller);
}

#[test]
fn overflow_coalesces_until_drain_and_releases_capacity() {
  let mux = Rc::new(InotifyMux::open().expect("open mux"));
  let dir = TempDir::new("overflow");
  let watch = mux.add_watch(dir.view(), WatchFilter::ALL).expect("watch");
  let ev = DirEvent {
    kind: DirEventKind::Create,
    name: PathOwned::default(),
  };
  let mut out = Vec::new();
  {
    let mut st = mux.state.borrow_mut();
    let MuxState {
      watch_of, queued, ..
    } = &mut *st;
    let entry = watch_of.get_mut(&watch.id).expect("entry");
    for _ in 0..WATCH_CAP + 2 {
      entry.enqueue(Cow::Borrowed(&ev), queued, &mut Vec::new());
    }
    assert_eq!(*queued, 0);
    assert!(entry.queue.is_empty());
  }
  assert_eq!(watch.drain_queued_li(&mut out).expect("notice"), 1);
  assert_eq!(out[0].kind, DirEventKind::Overflow);
  assert_eq!(watch.drain_queued_li(&mut out).expect("empty"), 0);
  fs::write(dir.child(), b"x").expect("new event");
  assert!(watch.drain_event_li(&mut out).expect("resume") > 0);
  assert_eq!(out[1].kind, DirEventKind::Create);
  assert_eq!(mux.state.borrow().queued, 0);
}

#[test]
fn shared_capacity_is_released_when_a_watch_closes() {
  let mux = Rc::new(InotifyMux::open().expect("open mux"));
  let dir = TempDir::new("shared-cap");
  let mut watch_li: Vec<_> = (0..=MUX_CAP / WATCH_CAP)
    .map(|_| mux.add_watch(dir.view(), WatchFilter::ALL).expect("watch"))
    .collect();
  let ev = DirEvent {
    kind: DirEventKind::Create,
    name: PathOwned::default(),
  };
  let last = watch_li.pop().expect("overflow watch");
  {
    let mut state = mux.state.borrow_mut();
    let MuxState {
      watch_of, queued, ..
    } = &mut *state;
    for watch in &watch_li {
      let entry = watch_of.get_mut(&watch.id).expect("watch entry");
      for _ in 0..WATCH_CAP {
        entry.enqueue(Cow::Borrowed(&ev), queued, &mut Vec::new());
      }
    }
    let entry = watch_of.get_mut(&last.id).expect("last entry");
    entry.enqueue(Cow::Owned(ev), queued, &mut Vec::new());
    assert_eq!(*queued, MUX_CAP);
  }
  let mut out = Vec::new();
  assert_eq!(last.drain_queued_li(&mut out).expect("notice"), 1);
  assert_eq!(out[0].kind, DirEventKind::Overflow);
  drop(watch_li);
  assert_eq!(mux.state.borrow().queued, 0);
}

#[test]
fn shared_wd_swap_remove_preserves_wd_pos_and_routes_until_last_close() {
  let mux = Rc::new(InotifyMux::open().expect("open mux"));
  let dir = TempDir::new("swap-remove-wd");
  let mut watch_li: Vec<_> = (0..8)
    .map(|_| mux.add_watch(dir.view(), WatchFilter::ALL).expect("watch"))
    .collect();
  let wd = mux
    .state
    .borrow()
    .watch_of
    .get(&watch_li[0].id)
    .expect("first entry")
    .wd;

  let assert_wd_invariants = |expected_len: usize| {
    let state = mux.state.borrow();
    if expected_len == 0 {
      assert!(!state.wd_li.contains_key(&wd));
      assert!(state.watch_of.is_empty());
      return;
    }
    let id_li = state.wd_li.get(&wd).expect("wd routing list");
    assert_eq!(id_li.len(), expected_len);
    for (pos, &id) in id_li.iter().enumerate() {
      let entry = state.watch_of.get(&id).expect("watch entry");
      assert_eq!(entry.wd, wd);
      assert_eq!(entry.wd_pos, pos);
    }
  };

  assert_wd_invariants(8);

  // Close from front, middle, and back to exercise swap_remove with and without moves.
  watch_li.remove(0).close();
  assert_wd_invariants(7);
  watch_li.remove(2).close();
  assert_wd_invariants(6);
  watch_li.pop().expect("last").close();
  assert_wd_invariants(5);

  // Remaining siblings on the same wd must continue receiving events.
  let child = dir.child();
  fs::write(&child, b"ok").expect("create child file");
  let mut out = Vec::new();
  watch_li[0]
    .pump_and_drain(&mut out)
    .expect("drain survivor");
  assert!(
    out.iter().any(|ev| ev.kind == DirEventKind::Create),
    "surviving sibling must still receive events after partial close"
  );
  for watch in &watch_li[1..] {
    let mut sibling_out = Vec::new();
    watch
      .drain_queued_li(&mut sibling_out)
      .expect("drain remaining sibling");
    assert!(
      sibling_out.iter().any(|ev| ev.kind == DirEventKind::Create),
      "all surviving siblings must stay routed"
    );
  }

  // Close all remaining watches and verify the wd entry is completely reclaimed.
  while let Some(w) = watch_li.pop() {
    w.close();
  }
  assert_wd_invariants(0);
}
