//! Operation futures driven by the completion rings.
//!
//! Each future owns its slot lifecycle. A future dropped while the descriptor is
//! still in a driver queue releases the slot at once; one dropped after the board
//! took the descriptor leaves an orphan slot that keeps every buffer the device
//! may still touch alive until the completion arrives.
//!
//! One [`BareFuture`] serves every operation shape. A [`BareKind`] supplies the
//! three things that differ: how the entry is submitted, how a completion turns
//! into the future's value, and what a cancelled slot keeps alive. Transfer
//! kinds dismantle their buffer with [`IoBufMut::into_raw_mut`] or
//! [`IoBuf::into_raw`] before the address reaches the descriptor. The owner
//! token is kept in a guard, so no reference over the device's memory is ever
//! formed after submission and a cancellation transfers the guard intact.

#[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
use alloc::boxed::Box;
#[cfg(feature = "fs")]
use core::marker::PhantomData;
use core::{
  any::Any,
  future::Future,
  marker::PhantomPinned,
  mem::replace,
  pin::Pin,
  task::{Context, Poll},
};

#[cfg(feature = "fs")]
use hio_trait::BufRawGuard;
#[cfg(feature = "fs")]
use hio_trait::{IoBuf, IoBufMut, SetLen};
use hio_trait::{IoError, IoResult};

#[cfg(feature = "fs")]
use crate::error::device_err;
use crate::{
  driver::{BareDriver, BareQueue, BareReq},
  error::BareError,
};

/// A deferred kind that cannot submit was constructed without a descriptor.
const TXT_NOT_STARTED: &str = "future polled before submission";
/// Polling a resolved future observes a token that already left it.
const TXT_POLLED_AFTER_DONE: &str = "future polled after completion";

/// Completion that turns one kernel result into a decoded value.
pub(crate) struct DecodeKind<T> {
  /// Decoder of the completion result and flag words.
  decode: fn(i32, u32) -> IoResult<T>,
  /// Heap owner the descriptor points at, kept until the completion lands.
  payload: Option<Box<dyn Any>>,
}

/// Completion that copies a fixed-size result out of the slot buffer.
#[cfg(feature = "fs")]
pub(crate) struct OutKind<T: Copy> {
  /// Heap owner the descriptor points at, kept until the completion lands.
  payload: Option<Box<dyn Any>>,
  /// Result type read from the slot buffer.
  _out: PhantomData<T>,
}

/// Progress of a transfer buffer.
///
/// `Done` makes a second poll after `Poll::Ready` harmless instead of observing
/// a token that already left the future.
#[cfg(feature = "fs")]
enum BareBufState<B: IoBuf> {
  /// Buffer still owned intact, before submission.
  Init(B),
  /// Buffer dismantled; the guard owns the allocation the device may touch.
  Raw(BufRawGuard<B>),
  /// Buffer returned to the caller.
  Done,
}

/// Transfer that reads into a caller buffer.
#[cfg(feature = "fs")]
pub(crate) struct ReadKind<B: IoBufMut> {
  /// Descriptor of the pending read.
  req: BareReq,
  /// Progress of the buffer.
  state: BareBufState<B>,
}

/// Transfer that writes a caller buffer.
#[cfg(feature = "fs")]
pub(crate) struct WriteKind<B: IoBuf> {
  /// Descriptor of the pending write.
  req: BareReq,
  /// Progress of the buffer.
  state: BareBufState<B>,
}

/// Operation-specific half of one completion future.
///
/// Every method runs on a future that is pinned and alive, so a kind may move
/// its own state out exactly once and restore a buffer it still owns. A method
/// that finds its state already taken is a double poll after completion and
/// panics instead of parking a future that can never be woken again.
pub(crate) trait BareKind {
  /// Value the future resolves to.
  type Output;

  /// Hands a deferred operation to the driver on the first poll.
  ///
  /// Only a transfer kind submits on its first poll; an eager kind already
  /// stored a key or a failure in its constructor.
  #[cfg(feature = "fs")]
  fn start(&mut self, _driver: &BareDriver) -> Result<u64, Self::Output> {
    panic!("{TXT_NOT_STARTED}")
  }

  /// Turns one landed completion into the future's value.
  fn finish(&mut self, driver: &BareDriver, key: u64, res: i32, flag: u32) -> Self::Output;

  /// Turns a submission failure into the future's value.
  fn fail(&mut self, _err: IoError) -> Self::Output {
    panic!("{TXT_NOT_STARTED}")
  }

  /// Turns a slot the driver no longer knows into the future's value.
  fn stale(&mut self, key: u64) -> Self::Output;

  /// Payload handed to the orphan slot when the future is dropped in flight.
  fn cancel_payload(&mut self) -> Option<Box<dyn Any>>;
}

impl<T> BareKind for DecodeKind<T> {
  type Output = IoResult<T>;

  #[inline]
  fn finish(&mut self, _driver: &BareDriver, _key: u64, res: i32, flag: u32) -> IoResult<T> {
    // The completion proves the board no longer reads the payload.
    self.payload = None;
    (self.decode)(res, flag)
  }

  #[inline]
  fn fail(&mut self, err: IoError) -> IoResult<T> {
    self.payload = None;
    Err(err)
  }

  #[inline]
  fn stale(&mut self, key: u64) -> IoResult<T> {
    self.payload = None;
    Err(BareError::StaleKey(key).into())
  }

  #[inline]
  fn cancel_payload(&mut self) -> Option<Box<dyn Any>> {
    self.payload.take()
  }
}

#[cfg(feature = "fs")]
impl<T: Copy> BareKind for OutKind<T> {
  type Output = IoResult<T>;

  #[inline]
  fn finish(&mut self, driver: &BareDriver, key: u64, res: i32, _flag: u32) -> IoResult<T> {
    let out = if res < 0 {
      Err(device_err(res))
    } else {
      driver
        .read_out::<T>(key)
        .ok_or_else(|| BareError::StaleKey(key).into())
    };
    self.payload = None;
    out
  }

  #[inline]
  fn fail(&mut self, err: IoError) -> IoResult<T> {
    self.payload = None;
    Err(err)
  }

  #[inline]
  fn stale(&mut self, key: u64) -> IoResult<T> {
    self.payload = None;
    Err(BareError::StaleKey(key).into())
  }

  #[inline]
  fn cancel_payload(&mut self) -> Option<Box<dyn Any>> {
    self.payload.take()
  }
}

#[cfg(feature = "fs")]
impl<B: IoBufMut> BareKind for ReadKind<B> {
  type Output = (IoResult<usize>, B);

  fn start(&mut self, driver: &BareDriver) -> Result<u64, Self::Output> {
    let BareBufState::Init(buf) = replace(&mut self.state, BareBufState::Done) else {
      panic!("{TXT_POLLED_AFTER_DONE}");
    };
    let (raw, head, cap) = buf.into_raw_mut();
    // SAFETY: `raw` is the token of the split call above and is un-restored.
    let guard = unsafe { BufRawGuard::<B>::new(raw) };
    let Ok(len) = u32::try_from(cap) else {
      // SAFETY: `guard` owns the token from the split call above and this is its
      // only restore.
      let buf = unsafe { guard.into_buf() };
      return Err((Err(IoError::from(BareError::FieldOverflow)), buf));
    };
    self.req.addr = head as u64;
    self.req.len = len;
    self.state = BareBufState::Raw(guard);
    match driver.submit(BareQueue::Blk, self.req) {
      Ok(key) => Ok(key),
      Err(err) => {
        let BareBufState::Raw(guard) = replace(&mut self.state, BareBufState::Done) else {
          panic!("{TXT_POLLED_AFTER_DONE}");
        };
        // SAFETY: the token was never restored, and the driver rejected the
        // descriptor so the device never saw the buffer.
        let buf = unsafe { guard.into_buf() };
        Err((Err(err), buf))
      }
    }
  }

  fn finish(&mut self, _driver: &BareDriver, _key: u64, res: i32, _flag: u32) -> Self::Output {
    let BareBufState::Raw(guard) = replace(&mut self.state, BareBufState::Done) else {
      panic!("{TXT_POLLED_AFTER_DONE}");
    };
    // SAFETY: the completion proves the device finished with the token, and the
    // guard owns its only un-restored copy.
    let mut buf = unsafe { guard.into_buf() };
    if res < 0 {
      return (Err(device_err(res)), buf);
    }
    let len = res as usize;
    // SAFETY: the device contract guarantees a successful read completion
    // writes and reports no more than the descriptor's registered `len` (equal
    // to `buf_cap`), so every byte below `len` is initialized.
    unsafe { SetLen::set_len(&mut buf, len) };
    (Ok(len), buf)
  }

  fn stale(&mut self, key: u64) -> Self::Output {
    let BareBufState::Raw(guard) = replace(&mut self.state, BareBufState::Done) else {
      panic!("{TXT_POLLED_AFTER_DONE}");
    };
    // SAFETY: the guard owns the only un-restored token of this buffer.
    let buf = unsafe { guard.into_buf() };
    (Err(BareError::StaleKey(key).into()), buf)
  }

  fn cancel_payload(&mut self) -> Option<Box<dyn Any>> {
    let BareBufState::Raw(guard) = replace(&mut self.state, BareBufState::Done) else {
      return None;
    };
    // The owner token is boxed only when the slot becomes an orphan; a
    // cancellation while the descriptor is still queued leaves it unboxed.
    Some(Box::new(guard))
  }
}

#[cfg(feature = "fs")]
impl<B: IoBuf> BareKind for WriteKind<B> {
  type Output = (IoResult<usize>, B);

  fn start(&mut self, driver: &BareDriver) -> Result<u64, Self::Output> {
    let BareBufState::Init(buf) = replace(&mut self.state, BareBufState::Done) else {
      panic!("{TXT_POLLED_AFTER_DONE}");
    };
    let (raw, head, len) = buf.into_raw();
    // SAFETY: `raw` is the token of the split call above and is un-restored.
    let guard = unsafe { BufRawGuard::<B>::new(raw) };
    let Ok(len) = u32::try_from(len) else {
      // SAFETY: `guard` owns the token from the split call above and this is its
      // only restore.
      let buf = unsafe { guard.into_buf() };
      return Err((Err(IoError::from(BareError::FieldOverflow)), buf));
    };
    self.req.addr = head as u64;
    self.req.len = len;
    self.state = BareBufState::Raw(guard);
    match driver.submit(BareQueue::Blk, self.req) {
      Ok(key) => Ok(key),
      Err(err) => {
        let BareBufState::Raw(guard) = replace(&mut self.state, BareBufState::Done) else {
          panic!("{TXT_POLLED_AFTER_DONE}");
        };
        // SAFETY: the token was never restored, and the driver rejected the
        // descriptor so the device never saw the buffer.
        let buf = unsafe { guard.into_buf() };
        Err((Err(err), buf))
      }
    }
  }

  fn finish(&mut self, _driver: &BareDriver, _key: u64, res: i32, _flag: u32) -> Self::Output {
    let BareBufState::Raw(guard) = replace(&mut self.state, BareBufState::Done) else {
      panic!("{TXT_POLLED_AFTER_DONE}");
    };
    // SAFETY: the completion proves the device finished with the token, and the
    // guard owns its only un-restored copy.
    let buf = unsafe { guard.into_buf() };
    let out = if res < 0 {
      Err(device_err(res))
    } else {
      Ok(res as usize)
    };
    (out, buf)
  }

  fn stale(&mut self, key: u64) -> Self::Output {
    let BareBufState::Raw(guard) = replace(&mut self.state, BareBufState::Done) else {
      panic!("{TXT_POLLED_AFTER_DONE}");
    };
    // SAFETY: the guard owns the only un-restored token of this buffer.
    let buf = unsafe { guard.into_buf() };
    (Err(BareError::StaleKey(key).into()), buf)
  }

  fn cancel_payload(&mut self) -> Option<Box<dyn Any>> {
    let BareBufState::Raw(guard) = replace(&mut self.state, BareBufState::Done) else {
      return None;
    };
    // The owner token is boxed only when the slot becomes an orphan; a
    // cancellation while the descriptor is still queued leaves it unboxed.
    Some(Box::new(guard))
  }
}

/// Progress of one completion future.
enum BareSlot {
  /// Deferred kind whose submission has not happened yet.
  #[cfg(feature = "fs")]
  Init,
  /// Entry handed to the ring; the slot will carry the completion.
  Submitted(u64),
  /// Submission failed before the entry reached the ring.
  Failed(IoError),
  /// Resolved.
  Done,
}

/// Future backed by one driver slot.
///
/// The pinned projection is what lets a transfer kind register the address of
/// its caller buffer: the buffer is dismantled only after the future is pinned,
/// and every later poll touches the owner token instead of the allocation.
pub(crate) struct BareFuture<'a, K: BareKind> {
  /// Driver the operation is submitted to.
  driver: &'a BareDriver,
  /// Current progress.
  slot: BareSlot,
  /// Operation-specific submission, completion and cancellation behavior.
  kind: K,
  /// Keeps the future from being moved after a buffer address is registered.
  _pin: PhantomPinned,
}

impl<'a, K: BareKind> BareFuture<'a, K> {
  /// Builds a future whose operation already reached the driver.
  #[inline]
  fn eager(driver: &'a BareDriver, queue: BareQueue, req: BareReq, kind: K) -> Self {
    let slot = match driver.submit(queue, req) {
      Ok(key) => BareSlot::Submitted(key),
      Err(err) => BareSlot::Failed(err),
    };
    Self {
      driver,
      slot,
      kind,
      _pin: PhantomPinned,
    }
  }

  /// Builds a future whose operation submits on its first poll.
  #[cfg(feature = "fs")]
  #[inline]
  fn deferred(driver: &'a BareDriver, kind: K) -> Self {
    Self {
      driver,
      slot: BareSlot::Init,
      kind,
      _pin: PhantomPinned,
    }
  }
}

/// Future that turns one completion into a decoded value.
pub(crate) type BareDecodeFuture<'a, T> = BareFuture<'a, DecodeKind<T>>;

impl<'a, T> BareFuture<'a, DecodeKind<T>> {
  /// Submits one decoded operation and keeps `payload` alive while it runs.
  pub(crate) fn new(
    driver: &'a BareDriver,
    queue: BareQueue,
    req: BareReq,
    decode: fn(i32, u32) -> IoResult<T>,
    payload: Option<Box<dyn Any>>,
  ) -> Self {
    Self::eager(driver, queue, req, DecodeKind { decode, payload })
  }
}

/// Future that copies a fixed-size result out of the slot buffer.
#[cfg(feature = "fs")]
pub(crate) type BareOutFuture<'a, T> = BareFuture<'a, OutKind<T>>;

#[cfg(feature = "fs")]
impl<'a, T: Copy> BareFuture<'a, OutKind<T>> {
  /// Submits one fixed-size output operation and keeps `payload` alive.
  pub(crate) fn new(
    driver: &'a BareDriver,
    queue: BareQueue,
    req: BareReq,
    payload: Option<Box<dyn Any>>,
  ) -> Self {
    Self::eager(
      driver,
      queue,
      req,
      OutKind {
        payload,
        _out: PhantomData,
      },
    )
  }
}

/// Future that reads into a caller buffer.
#[cfg(feature = "fs")]
pub(crate) type BareReadFuture<'a, B> = BareFuture<'a, ReadKind<B>>;

#[cfg(feature = "fs")]
impl<'a, B: IoBufMut> BareFuture<'a, ReadKind<B>> {
  /// Builds a read that submits on its first poll.
  pub(crate) fn new(driver: &'a BareDriver, req: BareReq, buf: B) -> Self {
    Self::deferred(
      driver,
      ReadKind {
        req,
        state: BareBufState::Init(buf),
      },
    )
  }
}

/// Future that writes a caller buffer.
#[cfg(feature = "fs")]
pub(crate) type BareWriteFuture<'a, B> = BareFuture<'a, WriteKind<B>>;

#[cfg(feature = "fs")]
impl<'a, B: IoBuf> BareFuture<'a, WriteKind<B>> {
  /// Builds a write that submits on its first poll.
  pub(crate) fn new(driver: &'a BareDriver, req: BareReq, buf: B) -> Self {
    Self::deferred(
      driver,
      WriteKind {
        req,
        state: BareBufState::Init(buf),
      },
    )
  }
}

impl<K: BareKind> Future for BareFuture<'_, K> {
  type Output = K::Output;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    // SAFETY: a transfer kind dismantles its buffer only before the address
    // reaches the descriptor, and every later poll touches the owner token
    // instead of the allocation, so no pinned field is ever moved after
    // submission.
    let this = unsafe { self.get_unchecked_mut() };
    let key = match replace(&mut this.slot, BareSlot::Done) {
      BareSlot::Failed(err) => {
        return Poll::Ready(this.kind.fail(err));
      }
      #[cfg(feature = "fs")]
      BareSlot::Init => match this.kind.start(this.driver) {
        Ok(key) => {
          this.slot = BareSlot::Submitted(key);
          key
        }
        Err(out) => return Poll::Ready(out),
      },
      BareSlot::Submitted(key) => {
        this.slot = BareSlot::Submitted(key);
        key
      }
      // A second poll after completion must not touch taken state.
      BareSlot::Done => panic!("{TXT_POLLED_AFTER_DONE}"),
    };
    let (poll, displaced) = this.driver.poll_slot(key, cx.waker());
    // The slot borrow ended with the call above; the displaced waker may
    // re-enter this driver, so it only drops once the table is free again.
    drop(displaced);
    match poll {
      Poll::Pending => Poll::Pending,
      Poll::Ready(Some((res, flag))) => {
        // A fixed-size output reads the result buffer the slot still owns, so
        // the kind finishes before the slot is released.
        let out = this.kind.finish(this.driver, key, res, flag);
        this.driver.release_slot(key);
        this.slot = BareSlot::Done;
        Poll::Ready(out)
      }
      Poll::Ready(None) => {
        this.slot = BareSlot::Done;
        Poll::Ready(this.kind.stale(key))
      }
    }
  }
}

impl<K: BareKind> Drop for BareFuture<'_, K> {
  fn drop(&mut self) {
    let BareSlot::Submitted(key) = replace(&mut self.slot, BareSlot::Done) else {
      return;
    };
    // Build the owner token lazily: `cancel_slot` only calls `make` when the
    // descriptor already left the driver queues, so a queued cancellation stays
    // allocation-free.
    let kind = &mut self.kind;
    self.driver.cancel_slot(key, move || kind.cancel_payload());
  }
}
