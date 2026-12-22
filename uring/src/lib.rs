//! Linux `io_uring` completion backend for hio.
//!
//! The crate owns one ring per core thread and every operation it submits:
//! sockets with a sparse fixed-descriptor table, managed buffer pools, files
//! with fixed-buffer and bulk directory transfers, splice, zero-copy TCP, UDP
//! segmentation and coalescing, Unix-domain descriptors, signals, processes,
//! shared memory, terminals, directory watches and mount watches.
//!
//! The dual-backend selector lives in `hio_linux`; this crate exposes the ring
//! driver and its handle types, so that selector can forward to the completion
//! loop without carrying any kernel ABI code of its own.

/// Native-platform gate for the backend implementation.
#[cfg(target_os = "linux")]
pub mod platform {
  /// True when this build targets linux.
  pub const IS_NATIVE: bool = true;
}

#[cfg(target_os = "linux")]
use hio_linux_sys::topo::LinuxTopo;
#[cfg(target_os = "linux")]
use hio_trait::{DriverCfg, DriverPair, IoResult, Platform, Topology};

/// `io_uring` event-loop platform.
#[cfg(target_os = "linux")]
pub struct UringPlatform;

#[cfg(target_os = "linux")]
impl Platform for UringPlatform {
  type Topo = LinuxTopo;
  type Wake = UringWake;
  type Driver = UringDriver;

  fn probe_topo() -> IoResult<Self::Topo> {
    LinuxTopo::probe()
  }

  fn new_driver(cfg: &DriverCfg) -> IoResult<DriverPair<Self::Driver>> {
    UringDriver::new(cfg)
  }
}

#[cfg(all(target_os = "linux", any(feature = "tcp", feature = "uds")))]
mod accept;
#[cfg(target_os = "linux")]
mod cancel;
#[cfg(target_os = "linux")]
mod uring;
#[cfg(target_os = "linux")]
mod wake;

#[cfg(all(target_os = "linux", feature = "watch"))]
mod mount;
#[cfg(all(target_os = "linux", feature = "watch"))]
mod watch;

#[cfg(all(target_os = "linux", any(feature = "net", feature = "fs")))]
mod fixedfd;
#[cfg(all(target_os = "linux", feature = "net"))]
mod net;
#[cfg(all(target_os = "linux", feature = "net"))]
mod net_ext;
#[cfg(all(
  target_os = "linux",
  feature = "net",
  any(feature = "tcp", feature = "uds")
))]
mod stream;

#[cfg(all(target_os = "linux", feature = "proc"))]
mod proc;
#[cfg(all(target_os = "linux", feature = "shm"))]
mod shm;
#[cfg(all(target_os = "linux", feature = "signal"))]
mod signal;
#[cfg(all(target_os = "linux", feature = "tty"))]
mod tty;

#[cfg(all(target_os = "linux", feature = "tcp"))]
mod bufring;
#[cfg(all(target_os = "linux", any(feature = "tcp", feature = "uds")))]
mod multishot;
#[cfg(all(target_os = "linux", feature = "tcp"))]
mod recvm;
#[cfg(all(target_os = "linux", feature = "tcp"))]
mod tcp;
#[cfg(all(target_os = "linux", feature = "tcp"))]
mod tcp_zc;

#[cfg(all(target_os = "linux", any(feature = "tcp", feature = "uds")))]
mod waiter;

#[cfg(all(target_os = "linux", feature = "udp"))]
mod udp;
#[cfg(all(target_os = "linux", feature = "uds"))]
mod uds;
#[cfg(all(target_os = "linux", feature = "uds"))]
mod uds_pass;

#[cfg(all(target_os = "linux", feature = "fs"))]
mod fs;
#[cfg(all(target_os = "linux", feature = "fs"))]
mod fs_bulk;
#[cfg(all(target_os = "linux", feature = "fs"))]
mod fs_ext;
// `net_ext` keeps its own slice bound, so the scratch pool stays out of a
// net-only build where every item would be dead.
#[cfg(all(target_os = "linux", any(feature = "tcp", feature = "fs")))]
mod scratch;
#[cfg(all(target_os = "linux", any(feature = "fs", feature = "tcp")))]
mod vecio;

#[cfg(all(target_os = "linux", feature = "fs", feature = "tcp"))]
mod splice;

#[cfg(all(target_os = "linux", feature = "fs"))]
pub use fs::UringFile;
#[cfg(all(target_os = "linux", feature = "watch"))]
pub use mount::UringMountWatch;
#[cfg(all(target_os = "linux", feature = "net"))]
pub use net::{UringBufPool, UringManagedBuf, UringSock, UringUnboundSock};
#[cfg(target_os = "linux")]
pub use uring::{UringDriver, op_code, teardown_leak_cnt};
#[cfg(target_os = "linux")]
pub use wake::UringWake;
