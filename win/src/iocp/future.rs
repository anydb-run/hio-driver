//! No-op futures of the completion loop.

use super::*;

/// Future of one posted no-op that returns the payload on completion.
///
/// Dropping the future before the completion is harvested abandons the slot:
/// the inline overlay stays with the kernel, and only the payload is carried to
/// the harvest that releases it.
pub(super) struct NopBufFuture<'a, B: 'static> {
  /// Loop that owns the slot and the port.
  pub(super) driver: &'a WinDriver,
  /// Slot still awaiting its completion; `None` once the future finished.
  pub(super) slot: Option<SlotKey>,
  /// Payload returned on completion; `None` once it was handed back.
  pub(super) buf: Option<B>,
  /// Failure to post the record, reported by the first poll.
  pub(super) post_err: Option<IoError>,
}

// The future never pins the payload, a payload that is moved out is never used
// again, so the whole future may move even after it was pinned.
impl<B: 'static> Unpin for NopBufFuture<'_, B> {}

impl<B: 'static> Future for NopBufFuture<'_, B> {
  type Output = (IoResult<()>, B);

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    if let Some(err) = this.post_err.take() {
      let buf = this
        .buf
        .take()
        .expect("the no-op payload is handed back exactly once");
      return Poll::Ready((Err(err), buf));
    }
    let key = this
      .slot
      .expect("a no-op future is not polled after it completed");
    match this.driver.poll_slot(key, cx) {
      Poll::Ready(res) => {
        this.slot = None;
        let buf = this
          .buf
          .take()
          .expect("the no-op payload is handed back exactly once");
        Poll::Ready((res.map(|_| ()), buf))
      }
      Poll::Pending => Poll::Pending,
    }
  }
}

impl<B: 'static> Drop for NopBufFuture<'_, B> {
  fn drop(&mut self) {
    let Some(key) = self.slot.take() else {
      return;
    };
    let Some(buf) = self.buf.take() else {
      return;
    };
    // The kernel may still reference the inline overlay, so the context stays
    // untouched and only the payload travels to the completion.
    self.driver.abandon_slot(key, CancelTarget::None, buf);
  }
}

/// Future of one posted no-op that reports only the outcome.
pub(super) struct NopFuture<F>(pub(super) F);

impl<F> Future for NopFuture<F>
where
  F: Future<Output = (IoResult<()>, ())> + Unpin,
{
  type Output = IoResult<()>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    match Pin::new(&mut this.0).poll(cx) {
      Poll::Ready((res, ())) => Poll::Ready(res),
      Poll::Pending => Poll::Pending,
    }
  }
}
