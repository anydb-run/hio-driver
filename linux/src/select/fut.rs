//! Futures the portable selector returns without wrapping them in a coroutine.
//!
//! An async trait method forwarding to one backend would make the compiler
//! build a second state machine around the backend future: one extra poll per
//! wakeup and up to `max(backend futures)` bytes of duplicate state. The
//! wrapper here instead dispatches once and polls the selected backend future
//! directly, so the returned value is the backend future plus one tag.

#[cfg(any(
  all(feature = "uring", feature = "poll"),
  all(
    feature = "poll",
    any(feature = "fs", feature = "tcp", feature = "uds", feature = "udp")
  )
))]
use std::{
  future::Future,
  pin::Pin,
  task::{Context, Poll},
};

/// Future of an operation of whichever backend the handle belongs to.
///
/// Exactly one variant is occupied, so the layout is the widest of the two
/// backend futures and an already resolved `T`, plus one dispatch tag.
#[cfg(all(feature = "uring", feature = "poll"))]
pub(super) struct BackendFut<A, B, T> {
  /// Selected backend future or the resolved result of a foreign handle.
  inner: Backend<A, B, T>,
}

/// Occupied variant of [`BackendFut`].
#[cfg(all(feature = "uring", feature = "poll"))]
enum Backend<A, B, T> {
  /// Operation of the `io_uring` backend.
  Uring(A),
  /// Operation of the `epoll` backend.
  Poll(B),
  /// Result already known for a handle of the other backend.
  ///
  /// The option is taken by the single `Ready` poll, so dropping a resolved
  /// future cannot free the returned value a second time; a poll after that
  /// completion panics instead of reading a moved-out value.
  #[cfg_attr(
    not(any(feature = "net", feature = "fs", feature = "watch")),
    expect(
      dead_code,
      reason = "only a handle-bearing build reports a foreign-handle result"
    )
  )]
  Ready(Option<T>),
}

#[cfg(all(feature = "uring", feature = "poll"))]
impl<A, B, T> BackendFut<A, B, T> {
  /// Future driven by the `io_uring` backend.
  #[inline]
  pub(super) fn uring(fut: A) -> Self {
    Self {
      inner: Backend::Uring(fut),
    }
  }

  /// Future driven by the `epoll` backend.
  #[inline]
  pub(super) fn poll(fut: B) -> Self {
    Self {
      inner: Backend::Poll(fut),
    }
  }

  /// Result reported without touching either backend.
  #[cfg(any(feature = "net", feature = "fs", feature = "watch"))]
  #[inline]
  pub(super) fn ready(val: T) -> Self {
    Self {
      inner: Backend::Ready(Some(val)),
    }
  }
}

#[cfg(all(feature = "uring", feature = "poll"))]
impl<A: Future<Output = T>, B: Future<Output = T>, T> Future for BackendFut<A, B, T> {
  type Output = T;

  #[inline]
  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> {
    // SAFETY: the wrapper stays pinned; the `Option` payload is taken, not the
    // enum variant.
    unsafe {
      let this = self.get_unchecked_mut();
      match &mut this.inner {
        Backend::Uring(fut) => Pin::new_unchecked(fut).poll(cx),
        Backend::Poll(fut) => Pin::new_unchecked(fut).poll(cx),
        Backend::Ready(val) => {
          Poll::Ready(val.take().expect("backend future polled after completion"))
        }
      }
    }
  }
}

/// Future that maps one completed output, used where the handle type differs.
#[cfg(all(
  feature = "poll",
  any(feature = "fs", feature = "tcp", feature = "uds", feature = "udp")
))]
pub(super) struct Mapped<F, M> {
  /// Backend future being driven.
  fut: F,
  /// Mapping applied once `fut` completes.
  map: Option<M>,
}

/// Wraps `fut` so its output passes through `map`.
#[cfg(all(
  feature = "poll",
  any(feature = "fs", feature = "tcp", feature = "uds", feature = "udp")
))]
#[inline]
pub(super) fn mapped<F: Future, M: FnOnce(F::Output) -> T, T>(fut: F, map: M) -> Mapped<F, M> {
  Mapped {
    fut,
    map: Some(map),
  }
}

#[cfg(all(
  feature = "poll",
  any(feature = "fs", feature = "tcp", feature = "uds", feature = "udp")
))]
impl<F: Future, M: FnOnce(F::Output) -> T, T> Future for Mapped<F, M> {
  type Output = T;

  #[inline]
  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> {
    // SAFETY: `fut` stays pinned; the mapping is taken, not the struct field.
    unsafe {
      let this = self.get_unchecked_mut();
      match Pin::new_unchecked(&mut this.fut).poll(cx) {
        Poll::Ready(val) => Poll::Ready((this
          .map
          .take()
          .expect("mapped future polled after completion"))(
          val
        )),
        Poll::Pending => Poll::Pending,
      }
    }
  }
}

#[cfg(all(test, any(feature = "net", feature = "fs", feature = "watch")))]
#[path = "../../tests/unit/fut.rs"]
mod tests;
