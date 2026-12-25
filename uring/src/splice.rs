#![cfg(all(target_os = "linux", feature = "fs", feature = "tcp"))]

//! Linux `io_uring` splice between a file and a socket.
//!
//! One send-file call moves the requested range through a cached pipe pair with
//! two kernel entries per chunk: file to pipe, then pipe to socket. No byte of
//! the payload reaches user space. A socket whose send buffer fills turns the
//! pipe-to-socket step into a writability wait followed by a retry, so a slow
//! receiver slows the transfer down instead of failing it.
//!
//! The pipe pair travels inside the owner token of whichever splice is in
//! flight. A dropped future therefore never returns a pipe the kernel still
//! reads from or writes to: the pair stays with the request until its completion
//! and is then closed, and only a clean, fully drained pair goes back to the
//! pool for the next transfer.

use std::{
  cell::RefCell,
  future::Future,
  io,
  mem::MaybeUninit,
  os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
  rc::Rc,
};

use hio_posix::{
  MAX_RW_LEN,
  err::last_os_err,
  fs::{TXT_STREAM_ONLY, clamp_send_range},
};
use hio_slab::SlotKey;
use hio_trait::{IoError, IoResult, SendFileDriver, SockType};

use crate::{
  cancel::{CTX_BYTE_CNT, OpFuture, UringOp, res_len, res_ok},
  net::SharedFd,
  uring::{
    DriverInner, UringDriver,
    abi::{SpliceSpec, Sqe, op_code},
  },
};

/// Pipe pairs kept for reuse after a completed transfer.
const PIPE_POOL_MAX: usize = 2;

/// Largest range moved by one splice step.
const SPLICE_CHUNK: u64 = 65_536;

/// Message returned when the socket accepts no byte of a drained pipe.
const TXT_WRITE_ZERO: &str = "splice wrote no byte of the piped range";

/// Non-pipe descriptor kept alive while an in-flight splice runs.
enum SpliceGuard {
  /// File side shared with the file handle.
  File { _fd: Rc<OwnedFd> },
  /// Socket side shared through the driver slot table.
  Sock { _fd: SharedFd },
}

/// One splice entry with the pipe pair that keeps both endpoints alive.
struct SpliceOp {
  /// Input descriptor, a file or the pipe's read end.
  fd_in: RawFd,
  /// Input offset, or `-1` to use the descriptor position.
  off_in: i64,
  /// Output descriptor, the pipe's write end or the socket.
  fd_out: RawFd,
  /// Output offset, or `-1` for a pipe or stream.
  off_out: i64,
  /// Bytes this step may move.
  len: u32,
  /// `SPLICE_F_*` behaviour flags.
  flag: u32,
  /// Fixed-table index of the socket, when it owns one.
  fixed_idx: Option<u32>,
  /// Pipe pair the kernel touches while this entry runs.
  pipe: (OwnedFd, OwnedFd),
  /// Shared descriptor of the non-pipe side, so a dropped handle never closes
  /// it under an in-flight entry.
  guard: SpliceGuard,
}

impl UringOp for SpliceOp {
  type Raw = ((OwnedFd, OwnedFd), SpliceGuard);
  type Output = (IoResult<usize>, (OwnedFd, OwnedFd));

  #[inline]
  fn kind(&self) -> u8 {
    op_code::OP_SPLICE
  }

  fn submit_in(
    self,
    _driver: &Rc<RefCell<DriverInner>>,
    _inner: &mut DriverInner,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let Self {
      fd_in,
      off_in,
      fd_out,
      off_out,
      len,
      flag,
      fixed_idx,
      pipe,
      guard,
    } = self;
    // A fixed index replaces the output descriptor; the input descriptor stays
    // raw, because `SPLICE_F_FD_IN_FIXED` is not set.
    let sqe = Sqe::prep_splice(
      SpliceSpec {
        fd_in,
        off_in,
        fd_out,
        off_out,
        len,
        splice_flag: flag,
      },
      key.encode(),
    )
    .with_maybe_fixed(fixed_idx);
    (sqe, (pipe, guard))
  }

  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> Self::Output {
    let (pipe, guard) = raw;
    // The completion proves the kernel finished with the non-pipe descriptor.
    drop(guard);
    (res_len(res), pipe)
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    (Err(err), self.pipe)
  }
}

/// Wait for a socket to accept more bytes after a splice step found its send
/// buffer full.
///
/// Both endpoints of the transfer are non-blocking, so a pipe-to-socket step
/// reports `EAGAIN` while the receiver applies backpressure. The pair holding
/// the unread bytes rides inside the owner token of this wait: a cancelled wait
/// still closes that dirty pair when its completion lands instead of pooling it.
struct PollOutOp {
  /// Socket descriptor, or its registered index when `fixed_idx` is set.
  fd: RawFd,
  /// Fixed-table index of the socket, when it owns one.
  fixed_idx: Option<u32>,
  /// Pipe pair whose bytes wait for room in the send buffer.
  pipe: (OwnedFd, OwnedFd),
  /// Shared socket descriptor, kept open until the poll completes.
  guard: SharedFd,
}

impl UringOp for PollOutOp {
  type Raw = ((OwnedFd, OwnedFd), SharedFd);
  type Output = (IoResult<()>, (OwnedFd, OwnedFd));

  #[inline]
  fn kind(&self) -> u8 {
    op_code::OP_POLL_ADD
  }

  fn submit_in(
    self,
    _driver: &Rc<RefCell<DriverInner>>,
    _inner: &mut DriverInner,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let Self {
      fd,
      fixed_idx,
      pipe,
      guard,
    } = self;
    // A level poll completes once the send buffer has room, which is exactly
    // the condition the retried splice step needs.
    let sqe =
      Sqe::prep_poll_add(fd, libc::POLLOUT as u32, key.encode()).with_maybe_fixed(fixed_idx);
    (sqe, (pipe, guard))
  }

  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> Self::Output {
    let (pipe, guard) = raw;
    // The completion proves the kernel finished with the socket descriptor.
    drop(guard);
    // A poll reports the readiness mask on success; any non-negative value
    // means the socket may accept bytes again.
    (res_ok(res), pipe)
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    (Err(err), self.pipe)
  }
}

impl UringDriver {
  /// Takes a cached pipe pair, or creates one with both ends non-blocking and
  /// close-on-exec.
  fn take_pipe(&self) -> IoResult<(OwnedFd, OwnedFd)> {
    if let Some(pipe) = self.inner.borrow_mut().splice_pipe_li.pop() {
      return Ok(pipe);
    }
    let mut fd_li = [0; 2];
    // SAFETY: `fd_li` addresses two writable `c_int` slots, and a successful
    // call returns two fresh descriptors that no other owner holds.
    let res = unsafe { libc::pipe2(fd_li.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) };
    if res < 0 {
      return Err(last_os_err());
    }
    // SAFETY: the call above created both descriptors, and each one is owned
    // exactly once by the values below.
    let pipe = unsafe {
      (
        OwnedFd::from_raw_fd(fd_li[0]),
        OwnedFd::from_raw_fd(fd_li[1]),
      )
    };
    Ok(pipe)
  }

  /// Returns a clean pipe pair to the pool, or closes it when the pool is full.
  fn put_pipe(&self, pipe: (OwnedFd, OwnedFd)) {
    let mut pipe = Some(pipe);
    {
      let mut inner = self.inner.borrow_mut();
      if inner.splice_pipe_li.len() < PIPE_POOL_MAX
        && let Some(pipe) = pipe.take()
      {
        inner.splice_pipe_li.push(pipe);
      }
    }
    // A pair the pool did not take closes after the borrow ends, so the release
    // never runs inside a borrowed driver.
    drop(pipe);
  }
}

impl SendFileDriver for UringDriver {
  fn send_file_raw<'a>(
    &'a self,
    file: &'a Self::File,
    sock: &'a Self::Sock,
    off: u64,
    len: u64,
  ) -> impl Future<Output = IoResult<u64>> + use<'a> {
    let file_fd = self.file_target(file);
    let sock_target = self.sock_target_rc(sock);
    async move {
      let (file_fd, _file_fixed_idx) = file_fd?;
      let (sock_fd, sock_fixed_idx) = sock_target?;
      // A datagram destination has no stream position to advance, so the
      // transfer is rejected before any entry reaches the ring.
      if sock.sock_type() != SockType::Stream {
        return Err(IoError::invalid_input(TXT_STREAM_ONLY));
      }
      // An offset beyond the signed kernel field cannot name a byte, so the
      // range stops there instead of wrapping into a negative position.
      let len = clamp_send_range(off, len)?;
      if len == 0 {
        return Ok(0);
      }
      let mut pipe = self.take_pipe()?;
      let mut total = 0u64;
      let mut cur_off = off;
      let mut rem = len;
      while rem > 0 {
        let want = rem.min(SPLICE_CHUNK) as u32;
        let (pipe_r, pipe_w) = pipe;
        // Step A moves the next file range into the pipe. The write end must be
        // a pipe, so the kernel takes it as the output and the file offset is
        // explicit; `-1` on the pipe side uses its current position.
        let (res, back) = OpFuture::new(
          &self.inner,
          SpliceOp {
            fd_in: file_fd.as_raw_fd(),
            off_in: cur_off as i64,
            fd_out: pipe_w.as_raw_fd(),
            off_out: -1,
            len: want,
            flag: libc::SPLICE_F_MOVE,
            fixed_idx: None,
            pipe: (pipe_r, pipe_w),
            guard: SpliceGuard::File {
              _fd: Rc::clone(&file_fd),
            },
          },
        )
        .await;
        pipe = back;
        let moved = match res {
          Ok(moved) => moved,
          // The pair may already hold bytes the caller will never read, so it
          // closes with this failure instead of returning to the pool.
          Err(err) => return Err(err),
        };
        if moved == 0 {
          // The file ended early; a fully drained pair is clean and reusable.
          self.put_pipe(pipe);
          return Ok(total);
        }
        let mut in_pipe = moved;
        while in_pipe > 0 {
          let (pipe_r, pipe_w) = pipe;
          // Step B drains the pipe into the socket; a stream socket has no
          // output offset, so that side is `-1` as well.
          let (res, back) = OpFuture::new(
            &self.inner,
            SpliceOp {
              fd_in: pipe_r.as_raw_fd(),
              off_in: -1,
              fd_out: sock_fd.as_raw_fd(),
              off_out: -1,
              len: in_pipe.min(MAX_RW_LEN) as u32,
              flag: libc::SPLICE_F_MOVE,
              fixed_idx: sock_fixed_idx,
              pipe: (pipe_r, pipe_w),
              guard: SpliceGuard::Sock {
                _fd: sock_fd.clone(),
              },
            },
          )
          .await;
          pipe = back;
          let wrote = match res {
            Ok(0) => {
              return Err(IoError::from(io::Error::new(
                io::ErrorKind::WriteZero,
                TXT_WRITE_ZERO,
              )));
            }
            Ok(wrote) => wrote,
            // The socket send buffer is full, which is ordinary backpressure
            // rather than a failure: wait for room and retry the same range.
            Err(err) if err.kind() == io::ErrorKind::WouldBlock => {
              let (poll_res, back) = OpFuture::new(
                &self.inner,
                PollOutOp {
                  fd: sock_fd.as_raw_fd(),
                  fixed_idx: sock_fixed_idx,
                  pipe,
                  guard: sock_fd.clone(),
                },
              )
              .await;
              match poll_res {
                Ok(()) => {
                  pipe = back;
                  continue;
                }
                // The pair still holds bytes nobody will read, so it closes
                // with this failure instead of returning to the pool.
                Err(err) => {
                  drop(back);
                  return Err(err);
                }
              }
            }
            // Bytes still sit in the pipe, so the pair is dropped rather than
            // pooled with unread data.
            Err(err) => return Err(err),
          };
          in_pipe -= wrote;
          total += wrote as u64;
          cur_off += wrote as u64;
          rem -= wrote as u64;
        }
      }
      self.put_pipe(pipe);
      Ok(total)
    }
  }
}
