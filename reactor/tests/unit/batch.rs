//! Datagram batch metadata decode cases.

use std::{io::ErrorKind, mem::MaybeUninit};

use hio_posix::net::SockAddrBuf;
use hio_trait::IoSliceMutRaw;

use crate::udp::{META_ZERO, batch::decode_recv_meta, msg::empty_msg};

#[test]
fn decode_meta_rejects_zero_address_length() {
  let mut meta_li = [META_ZERO];
  let hdr_li = [empty_msg()];
  let mut sa_li = [MaybeUninit::new(SockAddrBuf::uninit())];
  let slice_li = [IoSliceMutRaw::EMPTY];
  let err = decode_recv_meta(&mut meta_li, &hdr_li, &mut sa_li, &slice_li, 1)
    .expect_err("zero address length must fail");
  assert_eq!(err.kind(), ErrorKind::InvalidData);
}
