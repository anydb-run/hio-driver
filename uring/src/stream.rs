//! Stream send, receive, listen and shutdown shared by the TCP and Unix seats.
//!
//! Both drivers submit the same completion entries over an adopted socket, so
//! the target resolution and the owner token stay in one place; each driver
//! only differs in how it names and adopts the socket itself.

use std::future::Future;

use hio_posix::err::last_os_err;
use hio_trait::{BufResult, IoBuf, IoBufMut, IoResult, Shutdown};

use crate::{
  cancel::OpFuture,
  net::{RecvOp, SendOp, ShutdownOp, UringSock, shutdown_how},
  uring::UringDriver,
};

impl UringDriver {
  /// Starts listening on `sock` with `backlog` pending connections.
  pub(crate) fn listen_sock(&self, sock: &UringSock, backlog: i32) -> IoResult<()> {
    let (fd, _) = self.sock_target(sock)?;
    // SAFETY: `fd` is a live socket descriptor this loop owns.
    let res = unsafe { libc::listen(fd, backlog) };
    if res < 0 { Err(last_os_err()) } else { Ok(()) }
  }

  /// Submits one receive of `buf` on `sock`.
  pub(crate) fn sock_recv<'a, B: IoBufMut>(
    &'a self,
    sock: &'a UringSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.sock_target_slot(sock);
    async move {
      let (fd_slot, raw_fd, fixed_idx) = match target {
        Ok(pair) => pair,
        Err(err) => return (Err(err), buf),
      };
      OpFuture::new(
        &self.inner,
        RecvOp {
          fd_slot,
          raw_fd,
          fixed_idx,
          buf,
        },
      )
      .await
    }
  }

  /// Submits one send of `buf` on `sock`.
  pub(crate) fn sock_send<'a, B: IoBuf>(
    &'a self,
    sock: &'a UringSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.sock_target_slot(sock);
    async move {
      let (fd_slot, raw_fd, fixed_idx) = match target {
        Ok(pair) => pair,
        Err(err) => return (Err(err), buf),
      };
      OpFuture::new(
        &self.inner,
        SendOp {
          fd_slot,
          raw_fd,
          fixed_idx,
          buf,
        },
      )
      .await
    }
  }

  /// Half-closes `sock` in the direction `how` names.
  pub(crate) fn sock_shutdown<'a>(
    &'a self,
    sock: &'a UringSock,
    how: Shutdown,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    let target = self.sock_target_rc(sock);
    let how = shutdown_how(how);
    async move {
      let (fd, fixed_idx) = target?;
      OpFuture::new(&self.inner, ShutdownOp { fd, fixed_idx, how }).await
    }
  }
}
