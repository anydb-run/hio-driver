[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio 런타임의 Windows 백엔드로, MSVC 도구 체인을 대상으로 하며 완료 포트와 Windows 11 `IoRing`을 직접 기반으로 구현되어 단일 코어 실행 루프에 프로세서 그룹 토폴로지, 스레드 간 깨우기, TCP, UDP, Unix 도메인 소켓 및 파일 프리미티브를 제공합니다.

Windows의 완료 포트는 이벤트 유형을 구분하지 않으며, 한 번의 대기로 여러 완료 레코드를 동시에 수거할 수 있습니다. `hio_win`은 각 루프마다 동시 실행 수가 1인 프라이빗 포트를 생성하여 제출, 수거 및 깨우기를 동일한 스레드로 모읍니다. 논리 프로세서가 64개를 초과하면 선호도는 프로세서 그룹별로 인코딩됩니다. 파일 계층은 Windows 11에서 `IoRing`의 완료 이벤트를 `NtAssociateWaitCompletionPacket`을 통해 동일한 포트로 통합하며, 구형 커널과 지원되지 않는 작업은 Overlapped로 폴백합니다.

## 핵심 특징

- 다중 프로세서 그룹: `WinTopo`는 `GetLogicalProcessorInformationEx`로 프로세서 코어, NUMA 노드 및 그룹 선호도를 읽고, `GetProcessGroupAffinity`로 프로세스가 사용할 수 없는 프로세서를 필터링합니다. CPU 식별자는 `그룹 번호 << 6 | 그룹 내 비트`로 인코딩되며, 배치 시 `SetThreadGroupAffinity`를 호출합니다.
- 할당 없는 완료 슬롯: 각 진행 중 작업은 캐시 라인에 정렬된 64바이트 슬롯 하나를 차지하며, 앞의 32바이트는 64비트 `OVERLAPPED`를 정확히 덮습니다. 커널이 반환하는 주소가 곧 슬롯 주소입니다. 4KB 페이지 기준 주소 캐시가 주소를 다시 슬롯으로 해석하며, 외부 주소나 만료된 주소는 역참조하지 않고 바로 버립니다. `GetQueuedCompletionStatusEx` 한 번으로 최대 256개의 레코드를 수거합니다.
- 시스템 호출 없는 깨우기: `WinWake`는 실행, 알림됨, 유휴의 세 상태를 갖는 공유 플래그로 발신자와 대상 루프를 조율합니다. 대상 루프가 실행 중이거나 처리 대기 중인 알림이 이미 있으면 원자적 플래그만 변경하며, 대상이 유휴 상태에 들어간 경우에만 `PostQueuedCompletionStatus`로 깨우기 레코드를 게시합니다.
- 확장 포인터 지연 해석: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg`는 모두 주소 패밀리별로 각 루프에서 한 번씩 조회되고 결과가 캐시되며, 실패도 캐시됩니다. 초기화 시 `XP1_IFS_HANDLES`로 각 주소 패밀리를 probing하고, 지원되는 경우 `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS`와 `FILE_SKIP_SET_EVENT_ON_HANDLE`을 설정하여 동기 완료 시 레코드가 더 이상 게시되지 않게 합니다.
- 관리형 수신: `tcp_recv_managed`는 먼저 버퍼를 사용하지 않고 0바이트 `WSARecv`로 읽기 가능 상태를 기다립니다. 이어서 `FIONREAD`로 읽을 수 있는 바이트 수를 확인하고, 힌트에 따라 가장 근접한 크기 클래스를 빌린 후 한 번에 읽어 들입니다.
- UDP 세분화 및 병합: `UDP_SEND_MSG_SIZE`는 전송 측 세분화(USO)를 제공하며, 한 번에 최대 512개 세그먼트를 지원하고 IPv4 페이로드 상한은 65507바이트, IPv6는 65487바이트입니다. `UDP_RECV_MAX_COALESCED_SIZE`는 수신 측 병합(URO)을 활성화하며, `UDP_COALESCED_INFO`와 트래픽 클래스는 `WSAMSG` 제어 버퍼에서 경계 검증을 거쳐 디코딩됩니다. 소켓을 편입할 때 `SIO_UDP_CONNRESET`으로 ICMP 포트 도달 불가 오류 보고를 비활성화합니다.
- Unix 도메인 소켓: Windows 10부터 지원하는 `AF_UNIX` 스트림 소켓으로, 경로는 UTF-8로 인코딩되고 NUL로 종료되며 빈 경로, 추상 이름, 내부 NUL 및 과도하게 긴 경로는 거부됩니다. 클라이언트는 연결하기 전에 3바이트 빈 주소를 먼저 바인딩합니다. `WSAEADDRINUSE`가 발생하면 여전히 재분석 지점이고 probing 연결이 `WSAECONNREFUSED`를 반환하는 오래된 소켓 파일만 삭제합니다.
- 파일 및 디렉터리 프리미티브: Windows 11의 `IoRing`은 위치 지정 읽기/쓰기와 플러시를 담당하고, 추가 쓰기, 메타데이터 작업 및 구형 커널은 Overlapped를 사용합니다. 시간 초과 경로 열기, 길이 재설정, 디렉터리 열거 등 차단 호출은 처음 사용할 때 시작되는 단일 스레드 `FsOffload`에 맡깁니다. `TransmitFile`은 파일 구간을 소켓으로 보내며, 한 번의 상한은 0x7FFF_FFFE바이트입니다.

## 기능 게이팅

| 기능 이름 | 함께 활성화 | 추가 기능 |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| 기본 빈 기능 | 없음 | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | 없음 | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` 구현 |
| `tcp` | `net` | `TcpDriver` 구현, `AcceptEx`/`ConnectEx` 연결 설정, 벡터 송수신, 관리형 수신 |
| `udp` | `net` | `UdpDriver` 구현, 64패킷 배치 송수신, USO/URO, ECN |
| `uds` | `net` | `UdsDriver` 구현, `AF_UNIX` 경로 인코딩 및 오래된 경로 회수 |
| `fs` | 없음 | `WinFile`, `IoRingSummary`, `FsDriver` 구현, `IoRing` probing 및 `FsOffload` |
| `signal` | 없음 | `WinSignal`, `SignalDriver` 구현, `simulate_ctrl_event` |

`fs`와 `tcp`를 함께 활성화하면 `WinDriver`가 `SendFileDriver`를 추가로 구현하고 `send_file_handle`과 `send_file_raw`를 제공하여 `TransmitFile`로 파일에서 소켓으로의 전송을 수행합니다.

## 파일 구조

- `src/lib.rs`: 모듈 구성, 기능 게이팅 및 크레이트 루트의 공개 export.
- `src/error.rs`: `WinError` 및 `io::Error`로의 변환.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, 슬롯 테이블, 페이지 주소 캐시 및 완료 포트 수거.
- `src/topo.rs`: `WinTopo`, 프로세서 그룹 및 NUMA probing, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: 3상태 깨우기 플래그와 `PostQueuedCompletionStatus` 깨우기를 통해 `WinWake`를 구현합니다.
- `src/ioring.rs`: `IoRing` 동적 로딩, `IoRingBridge`, `IoRingSummary` 및 대기 완료 패킷 연결.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock 확장 캐시 및 주소 인코딩.
- `src/tcp.rs`: `TcpDriver` 구현, `AcceptEx`/`ConnectEx`, 벡터 송수신, 관리형 수신 및 `TransmitFile`.
- `src/udp.rs`: `UdpDriver` 구현, 배치 송수신, USO/URO 제어 메시지 및 패킷별 폴백.
- `src/uds.rs`: `UdsDriver` 구현, 로컬 주소 인코딩 및 오래된 경로 회수.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` 및 Overlapped 파일 프리미티브.
- `src/signal.rs`: 콘솔 이벤트 구독 및 `WinSignal`.
- `examples/wake_cancel.rs`: 스레드 간 깨우기, 보조 드레인, staged 제출 및 유휴 회수 데모.

## 사용법 및 인터페이스

다음은 `examples/wake_cancel.rs`에 해당하는 완전한 실행 가능 예제입니다:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one Windows loop.

#[cfg(target_os = "windows")]
use std::io;

#[cfg(target_os = "windows")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};
  use hio_win::{AuxDrain, WinClock, WinPlatform, WinTopo, mono_now_ns};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = WinPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Windows addresses at most 64 CPUs per processor group, so placement uses
    // the group-aware affinity the topology encoded into the CPU identifier.
    WinTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = WinPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = WinClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel record, so the sender keeps
    // ringing until one wake record was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake record must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // No operation is staged for the kernel, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation returns every slot and abandoned payload.
    driver.reclaim_idle();
    assert_eq!(driver.live_slot_cnt(), 0, "every slot must be released");
    assert_eq!(driver.orphan_cnt(), 0, "no abandoned future may remain");
    Ok(())
  }
}

#[cfg(target_os = "windows")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "windows"))]
fn main() {}
```

### 기본 드라이버와 스레드 간 깨우기

- `WinPlatform`은 `Platform`을 구현하며, `probe_topo`는 `WinTopo`를 반환하고 `new_driver`는 현재 스레드에 바인딩된 `Rc<WinDriver>`와 스레드 간 전달할 수 있는 `WinWake`를 생성합니다. `WinDriver::new`도 동등하게 사용할 수 있습니다.
- `WinDriver`는 `IoDriver`를 구현합니다. `flush_submit`은 보조 소스와 신호 전달을 먼저 드레인하고, `fs`가 활성화된 경우 링 큐도 플러시합니다. `submit_wait(None)`은 완료, 깨우기 또는 신호를 기다리고, `Some(d)`는 대기 시간을 제한하며, 대기 시간이 0이면 논블로킹 수거를 한 번만 수행합니다. `reclaim_idle`은 유휴 슬롯 페이지, 고아 페이로드 및 만료된 약한 훅을 회수합니다. 또한 `has_dirty_reclaim`, `raw_poll_handle` 및 `local_wake`를 제공합니다.
- `WinDriver`에는 `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` 및 `nop_with_buf`가 기본 제공되며, `net`을 활성화하면 `wsa_ext_query_cnt`도 제공합니다.
- `AuxDrain::drain`은 이번 라운드에서 처리한 항목 수를 반환합니다. `submit_wait`는 커널에 진입하기 전과 반환된 후에 등록된 소스를 각각 한 번씩 드레인하므로, 코어 스레드가 넣은 항목은 타이머를 기다릴 필요가 없고 다른 스레드가 넣은 항목은 깨우기와 함께 도착합니다.
- `WinWake`는 `RemoteWake`를 구현하며, `wake`는 임의의 스레드에서 호출할 수 있습니다. 핸들이 닫힌 후의 호출은 아무 작업도 수행하지 않습니다. 대상 루프가 실행 중이거나 처리 대기 중인 알림이 이미 있으면 공유 플래그만 변경하고, 대상이 유휴 상태일 때만 깨우기 레코드를 게시합니다. `post_cnt`는 실제로 커널에 진입한 게시 횟수를 집계합니다.

### 토폴로지 probing 및 클럭

- `WinTopo`는 `Topology`를 구현하여 프로세서 코어, NUMA 노드 및 프로세서 그룹을 읽고 프로세스가 사용할 수 있는 그룹으로 필터링하며, `allowed_cpu_li`를 노드, 물리 코어, 번호 순으로 정렬합니다. `pin_current`는 그룹 선호도로 현재 스레드를 바인딩하고, `pin_verify`는 그룹 번호와 마스크를 다시 읽어 검증합니다.
- `WinClock`은 `Clock`을 구현하며, `now_ns`와 `mono_now_ns` 모두 성능 카운터를 읽습니다. 주파수는 처음 조회할 때만 읽어 캐시하며, 환산에는 오버플로를 방지하기 위해 128비트 중간값을 사용합니다.
- `platform` 모듈은 Windows 빌드에만 존재하며, `IS_NATIVE`는 항상 참입니다.

### 공통 소켓 및 버퍼

`net` 기능을 활성화해야 합니다.

- `UnboundSock`은 아직 특정 루프에 귀속되지 않은 디스크립터를 래핑하고 `AsRawSocket`과 `AsSocket`을 구현합니다. `domain`과 `sock_type`으로 프로토콜 패밀리와 유형을 확인할 수 있으며, 값 단위로 스레드 간 이동할 수 있습니다.
- `WinSock`은 루프에 편입된 소켓으로, `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` 및 `is_bound`를 제공하고 `AsRawSocket`을 구현합니다. `tcp`를 활성화하면 `AsKtlsFd`도 구현합니다. 소멸 시 해당 핸들의 모든 진행 중 작업을 먼저 취소한 다음 디스크립터를 닫습니다.
- `WinBufPool`은 `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` 및 `mapped_byte_cnt`를 제공합니다. `WinManagedBuf`는 `len`, `cap`, `is_empty`, `class`, `as_slice`를 제공하고 `Deref<[u8]>`과 `AsRef<[u8]>`을 구현합니다.
- `WinDriver`는 `NetDriver`를 구현하여 `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` 및 `sock_close`를 제공합니다. 모든 소켓은 Overlapped 및 상속 불가 방식으로 열리고 논블로킹으로 설정됩니다. 편입 시 현재 루프의 포트에 바인딩되며, `SockCfg`에 따라 주소 재사용, `TCP_NODELAY`, 송수신 버퍼 및 `IPV6_V6ONLY`가 적용됩니다.

### TCP 전송

- `tcp` 기능을 활성화하면 `WinDriver`가 `TcpDriver`를 구현합니다: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` 및 `tcp_shutdown`.
- `tcp_accept_unbound`는 `AcceptEx`로 수락하며, 새 디스크립터는 포트 외부에서 열리므로 먼저 다른 코어로 이동한 후 편입할 수 있습니다. `tcp_connect`와 `tcp_connect_with`는 `ConnectEx`로 연결을 설정하며, 후자는 첫 패킷을 핸드셰이크와 함께 보냅니다.
- 벡터 송수신은 인라인 `WSABUF` 16개를 기준으로 하며 이를 초과하면 힙으로 이동합니다. `tcp_send_zc`는 `tcp_send`와 동일하며, Overlapped 전송 자체가 호출자 버퍼를 다시 복사하지 않습니다.
- `tcp_recv_managed`는 0바이트 `WSARecv`로 읽기 가능 상태를 기다리고, `FIONREAD`를 읽은 후 힌트에 따라 가장 작은 크기의 풀 블록을 빌립니다. 다른 reader가 데이터를 가져간 경우에는 풀 블록을 반환하고 다시 기다립니다.
- `fs`와 `tcp`를 함께 활성화하면 `WinDriver::send_file_handle`과 `SendFileDriver::send_file_raw`가 `TransmitFile`로 청크 단위 전송을 수행하며, 청크 하나의 상한은 0x7FFF_FFFE바이트입니다. 파일이 일찍 끝나면 전송된 바이트 수를 반환합니다.

### UDP 배치 처리 및 세분화

`udp` 기능을 활성화해야 합니다.

- `WinDriver`는 `UdpDriver`를 구현하며, 동기 구성(`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), 비동기 단일 패킷 및 배치 송수신(`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`)과 논블로킹 fast path(`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`)를 포함합니다.
- 배치 하나의 상한은 데이터그램 64개이며, 세분화 전송은 최대 512개 세그먼트를 지원합니다. `gso_max_seg`는 `UDP_SEND_MSG_SIZE`를 읽어 provider가 USO를 지원하는지 판단하고, 지원하면 전체 페이로드 예산을 반환하며 그렇지 않으면 1을 반환합니다. 세분화를 지원하지 않거나 한도를 초과했다는 오류가 발생하면 자동으로 패킷별 전송으로 폴백합니다.
- `set_gro`는 `UDP_RECV_MAX_COALESCED_SIZE`로 수신 병합을 켜거나 끕니다. 이를 사용할 수 없는 provider는 해당 설정을 무시합니다. 수신 메시지의 제어 버퍼는 길이와 오프셋에 따라 항목별로 검증되며, 잘렸거나 손상된 경우 디코딩을 중단합니다.
- `set_tos_ecn`은 IPv4에는 `IP_TOS`를, IPv6에는 `IPV6_TCLASS`를 씁니다. 수신 측은 `IP_RECVTOS` 또는 `IPV6_RECVTCLASS`에 첨부된 트래픽 클래스에서 하위 두 비트를 ECN 코드포인트로 사용합니다.
- 데이터그램 소켓은 편입 시 `SIO_UDP_CONNRESET = FALSE`로 설정하여 ICMP 포트 도달 불가가 이후 수신에서 `WSAECONNRESET`으로 나타나지 않도록 합니다. 동시에 `IP_RECVTOS`를 활성화하며, IPv6에서는 `IPV6_RECVTCLASS`와 `IP_RECVTOS`도 추가로 활성화합니다.

### Unix 도메인 소켓

`uds` 기능을 활성화해야 합니다.

- `WinDriver`는 `UdsDriver`를 구현하여 `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` 및 `uds_shutdown`을 제공합니다.
- 경로는 UTF-8로 인코딩할 수 있는 파일 시스템 경로여야 합니다. 빈 경로, 첫 바이트가 NUL인 추상 이름, 내부 NUL, 종단 NUL을 포함해 `sun_path`에 들어가지 않는 길이는 모두 거부됩니다.
- Windows에서는 `ConnectEx`의 대상 소켓에 로컬 주소가 먼저 있어야 하므로 클라이언트는 3바이트 빈 주소를 먼저 바인딩합니다. `AcceptEx`는 수락할 때마다 양쪽의 전체 주소 저장소와 문서에서 요구하는 여유 공간을 예약합니다.
- `uds_bind`는 `WSAEADDRINUSE`가 발생하면 해당 항목을 검사합니다. 여전히 재분석 지점이고 probing 연결이 `WSAECONNREFUSED`를 반환하는 소켓 파일만 삭제한 후 재시도하며, 활성 리스너, 일반 파일, 디렉터리 및 심볼릭 링크는 그대로 유지합니다.

### 파일 작업 및 제로 카피 전송

`fs` 기능을 활성화해야 합니다.

- `WinFile`은 `AsRawHandle`과 `Debug`를 구현합니다. 핸들은 `Rc<OwnedHandle>`로 저장되며 각 진행 중 작업이 자체 클론을 보유하므로, future를 취소하고 값을 버린 후에도 마지막 소유자가 핸들을 닫습니다.
- `WinDriver`는 `FsDriver`를 구현합니다: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` 및 `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at`과 `file_write_at`은 사용 가능한 경우 `IoRing`에 제출하고, 추가 쓰기와 지원되지 않는 파일 핸들은 Overlapped를 사용합니다. `file_sync`는 링 플러시를 우선 사용하고 실패하면 `FsOffload`에 맡깁니다. `file_set_len`과 `file_alloc`은 `SetFileInformationByHandle`의 `FileEndOfFileInfo`와 `FileAllocationInfo`로 수행되며, 후자는 예약을 확대하기만 하고 축소하지는 않습니다. `file_advise`는 데이터를 변경하지 않고 바로 성공을 반환합니다.
- `overlapped_read_at`과 `overlapped_write_at`은 완료 포트 경로를 강제로 사용하므로 링을 지원하는 커널에서도 폴백 분기를 고정해 검증할 수 있습니다. `fs_offload_pending_cnt`와 `fs_offload_orphan_cnt`는 미완료 작업과 취소되었지만 아직 수거되지 않은 작업을 관찰합니다.
- `FsOffload`는 첫 차단 파일 호출 시 시작되어 단일 스레드로 열기, 동기화, 길이 변경, 사전 할당, 메타데이터 및 디렉터리 작업을 수행합니다. 작업은 채널을 통해 전달되고, 완료 결과와 깨우기 한 번이 루프로 반환됩니다. 루프가 종료되면 채널을 먼저 닫은 다음 스레드가 끝나기를 기다립니다.
- `ioring_info`는 `Option<IoRingSummary>`를 반환하며, 여기서 `version`, `sq_size`, `cq_size` 및 `can_read`, `can_write`, `can_flush`, `can_cancel`이 현재 링을 설명합니다. `ioring_sentinel_cnt`와 `ioring_cqe_cnt`는 깨우기 레코드와 완료 항목을 집계합니다. 링을 사용할 수 없으면 모든 작업이 Overlapped 폴백을 유지합니다.

### 콘솔 신호

`signal` 기능을 활성화해야 합니다.

- `WinSignal`은 콘솔 이벤트 구독 핸들이며, `WinDriver`는 `SignalDriver`를 구현합니다. `signal_supported`는 `SignalSet::SHUTDOWN`을 반환하여 인터럽트, 종료, 닫기, 로그오프 및 시스템 종료를 포함합니다(`CTRL_CLOSE_EVENT`는 `SignalKind::Close`로 매핑되며, `SignalKind::Hangup`은 Unix에서만 제공되므로 여기서는 지원되지 않음을 반환합니다). `signal_open`은 요청된 집합을 검증하고 `signal_next`는 다음 전달을 기다립니다. 핸들은 소속 루프만 약하게 참조하므로 루프가 소멸된 후의 호출은 오류를 반환합니다. 다른 루프의 드라이버를 통해 이 핸들을 사용하면 거부되며, `signal_close`는 구독을 멱등적으로 해제합니다. 새 핸들을 열기 전에 과거 전달분을 수거하므로 이벤트는 새 핸들에 재생되지 않습니다.

### 비Windows 교차 빌드

비Windows 대상에서는 드라이버, 네트워크, 파일 및 신호 모듈을 컴파일하지 않고 `WinError`와 `From<WinError> for io::Error`만 export하며, `platform` 모듈도 존재하지 않습니다. 따라서 상위 워크스페이스는 Linux, macOS 등의 환경에서 크로스 플랫폼 컴파일과 검사를 완료할 수 있습니다.
