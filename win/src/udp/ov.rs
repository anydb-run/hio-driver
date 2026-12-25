//! Overlapped datagram operations and their pooled kernel state.

use std::{
  cell::RefCell,
  future::Future,
  mem::size_of,
  net::SocketAddr,
  pin::Pin,
  ptr,
  rc::Rc,
  task::{Context, Poll},
};

use hio_trait::{BufResult, IoBuf, IoResult, UdpPktMeta};
use windows_sys::Win32::{
  Foundation::HANDLE,
  Networking::WinSock::{
    IPPROTO_UDP, SOCKADDR, SOCKADDR_STORAGE, SOCKET, UDP_SEND_MSG_SIZE, WSABUF, WSAMSG, WSARecv,
    WSARecvFrom, WSASend, WSASendTo, send,
  },
};

use super::{
  batch::try_call,
  cmsg::{CTRL_BYTE_CNT, CTRL_WORD_CNT, decode_ctrl, put_u32_cmsg},
};
use crate::{
  iocp::{CancelTarget, OvState, WinDriver, submit_ov_state},
  net::{
    SockAddrBuf, WinSock, WsaRecvMsgFn, WsaSendMsgFn, await_sock_call, normalize_sock_err,
    recv_outcome, sock_outcome, trunc_err, trunc_len, wsa_last_error,
  },
  op_pool::{OpCell, OpPool},
  raw_guard::{IoBufOwner, guard_new, guard_restore},
};

/// Builds one `WSAMSG` header over a live entry table, destination and control
/// buffer.
///
/// The header stores only addresses, so every buffer it names must outlive the
/// call that reads it.
#[inline]
pub(super) fn wsamsg(
  buf: *mut WSABUF,
  buf_cnt: u32,
  name: *mut SOCKADDR,
  namelen: i32,
  ctrl: *mut u8,
  ctrl_len: u32,
) -> WSAMSG {
  WSAMSG {
    name,
    namelen,
    lpBuffers: buf,
    dwBufferCount: buf_cnt,
    Control: WSABUF {
      len: ctrl_len,
      buf: ctrl,
    },
    dwFlags: 0,
  }
}

thread_local! {
  /// Reusable cells for a pending datagram receive.
  ///
  /// `WSARecvMsg` keeps writing the source address and the ancillary buffer
  /// until the completion arrives, so the state must sit at one address from
  /// submission to completion; a pooled cell provides it without a per-datagram
  /// allocation.
  static RECV_POOL: Rc<RefCell<OpPool<RecvState>>> = Rc::new(RefCell::new(OpPool::new()));
  /// Reusable cells for a pending address-only datagram receive.
  static RECV_FROM_POOL: Rc<RefCell<OpPool<RecvFromState>>> =
    Rc::new(RefCell::new(OpPool::new()));
  /// Reusable cells for a pending datagram send.
  static SEND_POOL: Rc<RefCell<OpPool<SendState>>> = Rc::new(RefCell::new(OpPool::new()));
  /// Reusable cells for a pending coalesced datagram send.
  static SEND_MSG_POOL: Rc<RefCell<OpPool<SendMsgState>>> =
    Rc::new(RefCell::new(OpPool::new()));
}

/// Message state the kernel fills for one received datagram.
///
/// The value is moved into a pooled cell before any pointer is written into it,
/// so every address the kernel keeps points into one cell that never moves.
struct RecvState {
  /// Source address the kernel fills.
  name: SockAddrBuf,
  /// Single writable entry the header points at.
  iov: WSABUF,
  /// Ancillary data the kernel fills.
  ctrl: [u64; CTRL_WORD_CNT],
  /// Header `WSARecvMsg` reads and updates.
  msg: WSAMSG,
  /// Flags `WSARecvFrom` reads and updates.
  flag: u32,
  /// Byte count `WSARecvMsg` reports.
  got: u32,
  /// Whether [`RecvState::msg`] carries the ancillary buffer.
  with_ctrl: bool,
}

impl RecvState {
  /// Builds the state of one receive that offers `cap` writable bytes at `ptr`.
  fn new(ptr: *mut u8, cap: usize) -> Self {
    Self {
      name: SockAddrBuf::empty(),
      iov: WSABUF {
        len: cap.min(u32::MAX as usize) as u32,
        buf: ptr,
      },
      ctrl: [0; CTRL_WORD_CNT],
      msg: WSAMSG::default(),
      flag: 0,
      got: 0,
      with_ctrl: false,
    }
  }

  /// Points the message header at the buffers of this state.
  ///
  /// The state already lives in its pooled cell when this runs, so the
  /// addresses stored here stay valid until the completion.
  fn bind_msg(&mut self) {
    self.with_ctrl = true;
    self.msg = wsamsg(
      &raw mut self.iov,
      1,
      self.name.as_mut_ptr(),
      size_of::<SOCKADDR_STORAGE>() as i32,
      self.ctrl.as_mut_ptr().cast(),
      CTRL_BYTE_CNT as u32,
    );
  }

  /// Merges the flags of an inline completion into the completion flags.
  ///
  /// A message receive writes its flags into the header on an inline
  /// completion, while the overlapped result carries them otherwise.
  #[inline]
  fn recv_flags(&self, flags: u32) -> u32 {
    if self.with_ctrl {
      flags | self.msg.dwFlags
    } else {
      flags
    }
  }

  /// Decodes the source address and metadata the kernel reported.
  fn take_meta(&self, len: usize, truncated: bool) -> IoResult<(usize, UdpPktMeta)> {
    let name_len = if self.with_ctrl {
      self.msg.namelen
    } else {
      self.name.len()
    };
    let addr = SockAddrBuf::decode_raw(self.name.as_ptr(), name_len)?;
    let (gso_seg, ecn) = if self.with_ctrl {
      decode_ctrl(&self.msg)
    } else {
      (0, 0)
    };
    Ok((
      len,
      UdpPktMeta {
        addr,
        len,
        gso_seg,
        ecn,
        truncated,
      },
    ))
  }
}

/// Address-only state of one pending datagram receive.
///
/// The plain `WSARecvFrom` form of a caller that only needs the payload and
/// source address does not carry the ancillary buffer or the message header of
/// [`RecvState`].
struct RecvFromState {
  /// Source address the kernel fills.
  name: SockAddrBuf,
  /// Single writable entry the call reads.
  iov: WSABUF,
  /// Flags the call writes on an inline completion.
  flag: u32,
  /// Byte count the call reports.
  got: u32,
}

impl RecvFromState {
  /// Builds the state of one receive that offers `cap` writable bytes at `ptr`.
  fn new(ptr: *mut u8, cap: usize) -> Self {
    Self {
      name: SockAddrBuf::empty(),
      iov: WSABUF {
        len: cap.min(u32::MAX as usize) as u32,
        buf: ptr,
      },
      flag: 0,
      got: 0,
    }
  }
}

/// Future of a submitted datagram receive that reports the completion flags.
///
/// The flags of an asynchronously completed `WSARecvFrom` are read through
/// `WSAGetOverlappedResult` before the slot is released, because the kernel does
/// not write them back to the caller's `lpFlags` word on that path.
struct RecvFlagsFuture<'a, P: 'static> {
  /// Loop that owns the slot and the port.
  driver: &'a WinDriver,
  /// Socket the cancellation names.
  raw: SOCKET,
  /// Submission state and payload, or `None` once the outcome was handed back.
  inner: Option<(OvState, P)>,
}

impl<'a, P: 'static> RecvFlagsFuture<'a, P> {
  /// Wraps one submitted receive.
  #[inline]
  fn new(driver: &'a WinDriver, raw: SOCKET, state: OvState, payload: P) -> Self {
    Self {
      driver,
      raw,
      inner: Some((state, payload)),
    }
  }
}

// The future never pins its payload, so the whole value may move.
impl<P: 'static> Unpin for RecvFlagsFuture<'_, P> {}

impl<P: 'static> Future for RecvFlagsFuture<'_, P> {
  type Output = (IoResult<(usize, u32)>, P);

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let Some((state, payload)) = this.inner.take() else {
      panic!("a datagram receive future is not polled after it completed");
    };
    match state {
      OvState::Pending(key) => match this.driver.poll_slot_flags(key, cx, this.raw) {
        Poll::Ready(res) => Poll::Ready((res, payload)),
        Poll::Pending => {
          this.inner = Some((OvState::Pending(key), payload));
          Poll::Pending
        }
      },
      // An inline completion of a skip-completion socket carries its flags in
      // the pooled state, which the caller reads beside the payload.
      OvState::Ready(res) => Poll::Ready((res.map(|len| (len, 0)), payload)),
    }
  }
}

impl<P: 'static> Drop for RecvFlagsFuture<'_, P> {
  fn drop(&mut self) {
    let Some((OvState::Pending(key), payload)) = self.inner.take() else {
      return;
    };
    // The kernel may still reference the inline overlay and the payload, so
    // both travel to the completion that releases them.
    self
      .driver
      .abandon_slot(key, CancelTarget::Overlapped(self.raw as HANDLE), payload);
  }
}

/// Submits one overlapped receive and awaits its completion.
///
/// `fun` selects the message form: `Some` uses the provider's `WSARecvMsg` so
/// the ancillary data arrives with the datagram, while `None` uses the plain
/// `WSARecvFrom` and reads the completion flags without the ancillary buffer.
pub(super) async fn recv_overlapped<P: 'static>(
  driver: &WinDriver,
  sock: &WinSock,
  raw: SOCKET,
  dst: (*mut u8, usize),
  fun: Option<WsaRecvMsgFn>,
  owner: P,
) -> (IoResult<(usize, UdpPktMeta)>, P) {
  let (ptr, cap) = dst;
  // The kernel keeps writing the source address and the ancillary buffer until
  // the completion, so the state lives in a pooled cell whose address never
  // moves. The cell travels with the payload and returns once the kernel is
  // done, which also covers a cancelled receive.
  let cell = OpPool::lend(&RECV_POOL, RecvState::new(ptr, cap));
  let base = cell.ptr();
  let plain = fun.is_none();
  if !plain {
    // SAFETY: `base` addresses the pooled state, whose cell never moves while
    // the operation owns it.
    unsafe { (*base).bind_msg() };
  }
  let (key, ov) = driver.alloc_slot();
  // SAFETY: every pointer the call reads belongs to the pooled state or to the
  // storage its owner keeps alive, and `ov` is the inline overlay of the slot
  // just allocated. The cell travels with the payload, so a cancellation never
  // releases those pointers before the kernel is done.
  let res = unsafe {
    match fun {
      Some(fun) => fun(raw, &raw mut (*base).msg, &raw mut (*base).got, ov, None),
      None => WSARecvFrom(
        raw,
        &raw const (*base).iov,
        1,
        &raw mut (*base).got,
        &raw mut (*base).flag,
        (*base).name.as_mut_ptr(),
        (*base).name.len_mut(),
        ov,
        None,
      ),
    }
  };
  // SAFETY: `base` still addresses the live pooled state the call just filled.
  let outcome = sock_outcome(res, unsafe { (*base).got });
  // The completion flags of an asynchronous receive live only in the
  // overlapped result, so the flags-aware future reads them before the slot is
  // released.
  let skip = sock.skip_iocp_on_success();
  let state = submit_ov_state(driver, key, outcome.map_err(normalize_sock_err), skip);
  // Only an inline completion leaves its flags in the pooled state; a delayed
  // completion reports them through `WSAGetOverlappedResult`.
  let inline = matches!(state, OvState::Ready(_));
  let (res, (cell, owner)) = RecvFlagsFuture::new(driver, raw, state, (cell, owner)).await;
  // The completion already arrived, so the source address and the ancillary
  // bytes are settled and the cell can be read back before it returns.
  let out = match res {
    Ok((len, flags)) => {
      // An inline completion already wrote its flags into the pooled state.
      let flags = if inline { cell.get().flag } else { flags };
      let flags = cell.get().recv_flags(flags);
      recv_outcome(0, len as u32, cap, flags)
        .and_then(|(len, truncated)| cell.get().take_meta(len, truncated))
    }
    Err(err) if trunc_err(&err) => cell.get().take_meta(trunc_len(cell.get().got, cap), true),
    Err(err) => Err(normalize_sock_err(err)),
  };
  (out, owner)
}

/// Datagram receive form of a connected or address-carrying socket.
#[derive(Clone, Copy)]
enum RecvForm {
  /// `WSARecvFrom`, which also fills the source address.
  From,
  /// `WSARecv`, which omits the source address of a connected peer.
  Connected,
}

/// Submits one overlapped datagram receive and awaits its completion.
///
/// Both forms share the pooled state, the slot submission and the flags
/// collection; only the system call differs. The flags of an inline completion
/// are read from the pooled state and a delayed completion uses the overlapped
/// result, so neither form loses `MSG_TRUNC`.
async fn recv_form_overlapped<P: 'static>(
  driver: &WinDriver,
  sock: &WinSock,
  raw: SOCKET,
  dst: (*mut u8, usize),
  owner: P,
  form: RecvForm,
) -> (IoResult<(usize, u32)>, OpCell<RecvFromState>, P) {
  let (ptr, cap) = dst;
  let cell = OpPool::lend(&RECV_FROM_POOL, RecvFromState::new(ptr, cap));
  let base = cell.ptr();
  let (key, ov) = driver.alloc_slot();
  // SAFETY: every pointer the call reads belongs to the pooled state or to the
  // storage its owner keeps alive, and `ov` is the inline overlay of the slot
  // just allocated. The cell travels with the payload, so a cancellation never
  // releases those pointers before the kernel is done.
  let res = unsafe {
    match form {
      RecvForm::From => WSARecvFrom(
        raw,
        &raw const (*base).iov,
        1,
        &raw mut (*base).got,
        &raw mut (*base).flag,
        (*base).name.as_mut_ptr(),
        (*base).name.len_mut(),
        ov,
        None,
      ),
      RecvForm::Connected => WSARecv(
        raw,
        &raw const (*base).iov,
        1,
        &raw mut (*base).got,
        &raw mut (*base).flag,
        ov,
        None,
      ),
    }
  };
  // SAFETY: `base` still addresses the live pooled state the call just filled.
  let outcome = sock_outcome(res, unsafe { (*base).got });
  let skip = sock.skip_iocp_on_success();
  let state = submit_ov_state(driver, key, outcome.map_err(normalize_sock_err), skip);
  // Only an inline completion leaves its flags in the pooled state.
  let inline = matches!(state, OvState::Ready(_));
  let (res, (cell, owner)) = RecvFlagsFuture::new(driver, raw, state, (cell, owner)).await;
  let res = res.map(|(len, flags)| (len, if inline { cell.get().flag } else { flags }));
  (res, cell, owner)
}

/// Submits one address-carrying overlapped receive.
///
/// A caller that discards the metadata of `udp_recv_from` only needs the source
/// address, so it never pays for the ancillary buffer or the message header.
pub(super) async fn recv_from_overlapped<P: 'static>(
  driver: &WinDriver,
  sock: &WinSock,
  raw: SOCKET,
  dst: (*mut u8, usize),
  owner: P,
) -> (IoResult<(usize, SocketAddr)>, P) {
  let (_ptr, cap) = dst;
  let (res, cell, owner) =
    recv_form_overlapped(driver, sock, raw, dst, owner, RecvForm::From).await;
  let out = match res {
    Ok((len, flags)) => recv_outcome(0, len as u32, cap, flags)
      .and_then(|(len, _)| cell.get().name.to_addr().map(|addr| (len, addr))),
    Err(err) if trunc_err(&err) => cell
      .get()
      .name
      .to_addr()
      .map(|addr| (trunc_len(cell.get().got, cap), addr)),
    Err(err) => Err(normalize_sock_err(err)),
  };
  (out, owner)
}

/// Submits one connected overlapped receive.
///
/// A connected socket has already filtered every sender that is not the peer,
/// so the completion omits both the source address and the message header and
/// reports only the payload length.
pub(super) async fn recv_connected_overlapped<P: 'static>(
  driver: &WinDriver,
  sock: &WinSock,
  raw: SOCKET,
  dst: (*mut u8, usize),
  owner: P,
) -> (IoResult<usize>, P) {
  let (_ptr, cap) = dst;
  let (res, cell, owner) =
    recv_form_overlapped(driver, sock, raw, dst, owner, RecvForm::Connected).await;
  let out = match res {
    Ok((len, flags)) => recv_outcome(0, len as u32, cap, flags).map(|(len, _)| len),
    Err(err) if trunc_err(&err) => Ok(trunc_len(cell.get().got, cap)),
    Err(err) => Err(normalize_sock_err(err)),
  };
  (out, owner)
}

/// Message state the kernel reads for one sent datagram.
struct SendState {
  /// Destination address the call reads.
  addr: SockAddrBuf,
  /// Single readable entry the call reads.
  iov: WSABUF,
  /// Byte count the call reports.
  got: u32,
}

/// One datagram window the kernel sends.
pub(super) struct SendWindow {
  /// Destination address.
  pub(super) addr: SocketAddr,
  /// Readable data.
  pub(super) ptr: *const u8,
  /// Readable length.
  pub(super) len: u32,
  /// Segment size, when the window travels coalesced.
  pub(super) seg: Option<u16>,
}

/// One window of an owned send buffer, before its base address is known.
pub(super) struct WindowRange {
  /// Destination address.
  pub(super) addr: SocketAddr,
  /// Offset of the window inside the buffer.
  pub(super) off: usize,
  /// Length of the window.
  pub(super) len: usize,
  /// Segment size, when the window travels coalesced.
  pub(super) seg: Option<u16>,
}

/// Submits one overlapped `WSASendTo` and awaits its completion.
pub(super) async fn send_overlapped<P: 'static>(
  driver: &WinDriver,
  sock: &WinSock,
  raw: SOCKET,
  win: SendWindow,
  owner: P,
) -> (IoResult<usize>, P) {
  // The kernel reads the destination and the entry table until the completion,
  // so the state lives in a pooled cell instead of a per-datagram box.
  let cell = OpPool::lend(
    &SEND_POOL,
    SendState {
      addr: SockAddrBuf::from_addr(win.addr),
      iov: WSABUF {
        len: win.len,
        buf: win.ptr.cast_mut(),
      },
      got: 0,
    },
  );
  let base = cell.ptr();
  let (key, ov) = driver.alloc_slot();
  // SAFETY: `iov` names `len` readable bytes kept alive by the owner, `addr`
  // holds the destination with its exact length, and `ov` is the inline overlay
  // of the slot just allocated. The byte count lives in the pooled cell, so a
  // cancelled call never writes into its frame.
  let res = unsafe {
    WSASendTo(
      raw,
      &raw const (*base).iov,
      1,
      &raw mut (*base).got,
      0,
      (*base).addr.as_ptr(),
      (*base).addr.len(),
      ov,
      None,
    )
  };
  // SAFETY: `base` still addresses the live pooled state the call filled.
  let sent = unsafe { (*base).got };
  let (res, (cell, owner)) =
    await_sock_call(driver, sock, key, sock_outcome(res, sent), (cell, owner)).await;
  drop(cell);
  (res, owner)
}

/// Submits one overlapped `WSASend` on a socket already fixed to its peer.
///
/// The destination of [`send_overlapped`] is omitted: a connected datagram
/// socket rejects an explicit address with `WSAEISCONN` on some providers, and
/// the plain send is the cheaper form anyway.
pub(super) async fn send_connected_overlapped<P: 'static>(
  driver: &WinDriver,
  sock: &WinSock,
  raw: SOCKET,
  ptr: *const u8,
  len: u32,
  owner: P,
) -> (IoResult<usize>, P) {
  // The kernel reads the entry until the completion, so the state lives in a
  // pooled cell; its address buffer stays empty because no destination is sent.
  let cell = OpPool::lend(
    &SEND_POOL,
    SendState {
      addr: SockAddrBuf::empty(),
      iov: WSABUF {
        len,
        buf: ptr.cast_mut(),
      },
      got: 0,
    },
  );
  let base = cell.ptr();
  let (key, ov) = driver.alloc_slot();
  // SAFETY: `iov` names `len` readable bytes kept alive by the owner, and `ov`
  // is the inline overlay of the slot just allocated. The byte count lives in
  // the pooled cell, so a cancelled call never writes into its frame.
  let res = unsafe {
    WSASend(
      raw,
      &raw const (*base).iov,
      1,
      &raw mut (*base).got,
      0,
      ov,
      None,
    )
  };
  // SAFETY: `base` still addresses the live pooled state the call filled.
  let sent = unsafe { (*base).got };
  let (res, (cell, owner)) =
    await_sock_call(driver, sock, key, sock_outcome(res, sent), (cell, owner)).await;
  drop(cell);
  (res, owner)
}

/// Sends one datagram without a destination on a connected socket.
pub(super) fn send_connected_raw(
  raw: SOCKET,
  ptr: *const u8,
  len: usize,
) -> Option<IoResult<usize>> {
  let len = len.min(i32::MAX as usize) as i32;
  try_call(|| {
    // SAFETY: `ptr` names `len` readable bytes owned by the caller and `raw` is
    // a live connected datagram socket this loop owns.
    let res = unsafe { send(raw, ptr, len, 0) };
    if res < 0 {
      Err(wsa_last_error())
    } else {
      Ok(res as usize)
    }
  })
}

/// Message state the kernel reads for one coalesced datagram.
struct SendMsgState {
  /// Destination address the header reads.
  addr: SockAddrBuf,
  /// Single readable entry the header reads.
  iov: WSABUF,
  /// Ancillary data carrying the segment size, when the send coalesces.
  ctrl: [u64; CTRL_WORD_CNT],
  /// Header `WSASendMsg` reads.
  msg: WSAMSG,
  /// Byte count the call reports.
  got: u32,
}

/// Submits one overlapped `WSASendMsg` and awaits its completion.
async fn send_msg_overlapped<P: 'static>(
  driver: &WinDriver,
  sock: &WinSock,
  raw: SOCKET,
  fun: WsaSendMsgFn,
  win: SendWindow,
  owner: P,
) -> (IoResult<usize>, P) {
  // The header keeps naming the destination, entry and ancillary buffers until
  // the completion, so the state lives in a pooled cell.
  let cell = OpPool::lend(
    &SEND_MSG_POOL,
    SendMsgState {
      addr: SockAddrBuf::from_addr(win.addr),
      iov: WSABUF {
        len: win.len,
        buf: win.ptr.cast_mut(),
      },
      ctrl: [0; CTRL_WORD_CNT],
      msg: WSAMSG::default(),
      got: 0,
    },
  );
  let base = cell.ptr();
  let ctrl_len = match win.seg {
    Some(seg_size) => {
      // SAFETY: `base` addresses the pooled state, whose cell never moves, so
      // the control buffer it names stays writable until the completion.
      unsafe {
        put_u32_cmsg(
          &mut (*base).ctrl,
          IPPROTO_UDP,
          UDP_SEND_MSG_SIZE,
          u32::from(seg_size),
        )
      }
    }
    None => 0,
  };
  // SAFETY: `base` still addresses the live pooled state, so every pointer the
  // header stores stays valid until the completion.
  unsafe {
    (*base).msg = wsamsg(
      &raw mut (*base).iov,
      1,
      (*base).addr.as_ptr().cast_mut(),
      (*base).addr.len(),
      if ctrl_len == 0 {
        ptr::null_mut()
      } else {
        (*base).ctrl.as_mut_ptr().cast()
      },
      ctrl_len as u32,
    );
  }
  let (key, ov) = driver.alloc_slot();
  // SAFETY: the header names one readable window kept alive by the owner and
  // one control buffer of the pooled state, and `ov` is the inline overlay of
  // the slot just allocated. The byte count lives in the pooled cell, so a
  // cancelled call never writes into its frame.
  let res = unsafe {
    fun(
      raw,
      &raw const (*base).msg,
      0,
      &raw mut (*base).got,
      ov,
      None,
    )
  };
  // SAFETY: `base` still addresses the live pooled state the call filled.
  let sent = unsafe { (*base).got };
  let (res, (cell, owner)) =
    await_sock_call(driver, sock, key, sock_outcome(res, sent), (cell, owner)).await;
  drop(cell);
  (res, owner)
}

/// Sends one window of `buf` as a plain datagram.
pub(super) async fn send_window<B: IoBuf>(
  driver: &WinDriver,
  sock: &WinSock,
  raw: SOCKET,
  buf: B,
  range: WindowRange,
) -> BufResult<usize, B> {
  let (raw_buf, ptr, _total) = buf.into_raw();
  let guard = guard_new::<IoBufOwner<B>>(raw_buf);
  // SAFETY: `off + len` never exceeds the initialized prefix, which every
  // caller guarantees through the window geometry.
  let data = unsafe { ptr.add(range.off) };
  let win = SendWindow {
    addr: range.addr,
    ptr: data,
    len: range.len.min(u32::MAX as usize) as u32,
    seg: None,
  };
  let (res, owner) = send_overlapped(driver, sock, raw, win, guard).await;
  (res, guard_restore::<IoBufOwner<B>>(owner))
}

/// Sends one window of `buf` through `WSASendMsg`, optionally coalesced.
pub(super) async fn send_msg_window<B: IoBuf>(
  driver: &WinDriver,
  sock: &WinSock,
  raw: SOCKET,
  fun: WsaSendMsgFn,
  buf: B,
  range: WindowRange,
) -> BufResult<usize, B> {
  let (raw_buf, ptr, _total) = buf.into_raw();
  let guard = guard_new::<IoBufOwner<B>>(raw_buf);
  // SAFETY: `off + len` never exceeds the initialized prefix, which every
  // caller guarantees through the window geometry.
  let data = unsafe { ptr.add(range.off) };
  let win = SendWindow {
    addr: range.addr,
    ptr: data,
    len: range.len.min(u32::MAX as usize) as u32,
    seg: range.seg,
  };
  let (res, owner) = send_msg_overlapped(driver, sock, raw, fun, win, guard).await;
  (res, guard_restore::<IoBufOwner<B>>(owner))
}
