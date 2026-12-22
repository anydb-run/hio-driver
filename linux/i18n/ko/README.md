# hio_linux

hio 런타임의 Linux 백엔드로, `io_uring` 완료형 이벤트 루프와 `epoll` 준비형 이벤트 루프를 동시에 제공하며, 단일 코어 실행 루프에 대한 위상 탐지, 스레드 간 깨우기, 고정 파일 슬롯, TCP, 커널 TLS, UDP 배치 처리와 세그먼트 집계, Unix 도메인 소켓 및 파일 비동기 원시어를 제공합니다.

하나의 릴리스는 실행 환경에 따라 백엔드를 자동 선택합니다: 새 커널은 `io_uring`을 사용하고, 오래된 커널이나 제한된 컨테이너는 `epoll`로 폴백합니다. 두 루프는 동일한 공개 타입 세트를 공유하며, `LinuxDriver` 및 각 핸들은 컴파일 시점 백엔드의 열거형입니다. 프로토콜 계층은 실제 구현을 인식할 필요가 없습니다.

완료형 커널 요청은 반환되기 전까지 버퍼와 디스크립터 상태를 계속 보유하며, 일반 시스템 스레드는 어떤 링에도 속하지 않습니다. `hio_linux`은 링 인스턴스, 진행 중 슬롯 및 버퍼 풀을 단일 작업 코어에 고정하고, 스레드 간에 공유하는 것은 깨우기 핸들 `LinuxWake`뿐입니다. 깨우기는 공유 원자성 깨어남 플래그를 우선 사용하며, 동일 프로세스의 작업 코어는 메시지 링을 통해 완료 이벤트를 직접 전달할 수 있습니다.

## 핵심 특징

- 듀얼 백엔드 자동 적응: `LinuxBackend`는 자동, `io_uring` 강제, `epoll` 강제로 구분합니다; 자동 모드는 탐지 결론을 프로세스 레벨 3상태 캐시(알 수 없음, 사용 가능, 사용 불가)에 저장합니다. 알 수 없을 때는 먼저 `io_uring_disabled`를 확인한 뒤 실제로 링을 생성하고, 성공하면 사용 가능, 기능 거부 시 사용 불가로 기록합니다; 사용 가능하면 직접 링을 생성하고, 런타임에 무효화되면 사용 불가로 변경 기록합니다; 사용 불가하면 바로 `epoll`로 전환합니다. 일시적 자원 부족은 폴백만 하고 캐시는 변경하지 않습니다.
- 실패 시 폴백: `io_uring_setup`이 `ENOSYS`、`EPERM`、`EACCES` 또는 `EINVAL`을 반환하면 영구적으로 사용할 수 없는 것으로 기록하고 `epoll`로 전환합니다. `io_uring_disabled=2`인 시스템은 탐지하지 않습니다. 일시적 부족 외의 나머지 오류는 그대로 전파하며 캐시하지 않습니다.
- 핸들의 백엔드 간 즉시 에러 보고: `epoll` 루프의 소켓 또는 파일을 `io_uring` 드라이버에 넘기면 `InvalidInput`을 반환하며, 해당 루프에 속하지 않는 디스크립터에는 접근하지 않습니다.
- 제로 랩핑 커널 인터페이스: 제출 큐 항목, 완료 큐 항목 및 공유 링 헤더를 커널 ABI 기준으로 바이트 단위로 매핑하고 컴파일 시 크기 및 오프셋 어설션으로 검증하며, 서드파티 랩핑 라이브러리를 경유하지 않습니다.
- 점진적 기능 협상: 링 초기화는 커널 버전 지원 수준에 따라 `EINVAL` 플래그로 폴백하고, opcode 탐지와 링 디스크립터 등록은 모두 최대한 활성화하며 부재 시 일반 경로로 후퇴합니다.
- 혼합 크로스-코어 웨이크업: `LinuxWake`는 웨이크 플래그, `eventfd` 및 대상 링 디스크립터를 보유하며, 대상 코어가 휴면 상태가 아니면 시스템 콜을 트리거하지 않고, 크로스-워커-코어에서는 `IORING_OP_MSG_RING` 제로 핸들 전달을 우선하고, 일반 스레드는 `eventfd`로 후퇴합니다.
- 비동기 취소 및 고아 수거: `OpFuture`가 인-플라이트 상태에서 폐기되면 버퍼 소유권을 슬롯 컨텍스트에 양도하고 비동기 취소를 큐에 추가하며, 커널 지연 반환 후 버퍼, 버퍼 링 대여 블록 또는 새 수신 디스크립터를 해제합니다.
- 단일 제출 대기: 웨이크 폴링과 스테이징 제출이 동일한 `submit_and_wait(1, ...)`를 통해 커널에 진입하므로, 대기 라운드가 제출을 위해 추가 시스템 호출을 수행하지 않는다.
- 임시 버퍼 재사용: 짧은 경로 오픈과 소형 scatter-gather는 드라이버 내 `ScratchPool`을 공유하며, 경로 버퍼와 `iovec` 테이블은 라운드마다 재사용되고 유휴 시점에 보존 상한에 따라 절제된 회수가 이루어진다.
- 단일 슬롯 탐색: 완료 이벤트가 `get_checked_mut`를 한 번 호출하여 세대 검증과 슬롯 취동을 동시에 수행하며, 방출되거나 만료된 완료는 직접 폐기되어 반복 테이블 조회가 발생하지 않는다.
- 동기 파기: `LinuxFile`과 `LinuxSock`가 단일코어 `Rc<OwnedFd>`를 공유하고, 인플라이트 연산이 각각 클론을 보유한다. `Drop`은 기본 `file_drop` / `sock_drop`을 경유하여 호출 스레드에서 취소 안전하게 릴리스하며, 태스를 큐에 넣지 않는다.
- 조건부 유휴 회수: `has_dirty_reclaim`는 slab에 회수 가능 페이지가 존재하거나, 회수 후크가 등록되어 있거나, 스테이징 버퍼가 보존 상한을 초과할 때만 true로 설정되어, 유휴 루프가 무한 대기하되 빈 돌림 없이 멈출 수 있다.
- 직교적 기능 슬라이스: `uring`, `poll` 및 `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch`는 각각 독립적으로 게이트 컴파일됩니다; 비-Linux 타깃은 빈 라이브러리로 컴파일되어 상위 워크스페이스가 크로스플랫폼 검사를 완료할 수 있습니다.
- 하드웨어 및 환경 탐지: 공유 토폴로지 탐지는 한 번의 순회 중 허용된 각 CPU의 `cpu_capacity`를 읽으며, 스냅샷은 최종 Perf/Eff 분류를 직접 제공한다(`/sys/devices/cpu_atom/cpus` 목록과 `cpu_capacity` 극값, 모두 정보가 없으면 Perf로 간주). `tune` 모듈은 현재 프로세스의 cgroup v2 `cpu.max`(또는 v1 `cpu,cpuacct` 마운트 하의 `cpu.cfs_quota_us`) 조상 체인을 따라 CPU 할당량을 판단하고, ACPI 플랫폼 단계 또는 배터리 상태로 저전력 모드를 판단한다. `ProfileEnv`는 `hio` 런타임 빌더가 조립하며 기본 페이지 크기 및 프리셋만 포함하고, 할당량·저전력·토폴로지 스냅샷은 `HardwareProfile`을 도출할 때 환산한다. `probe_eff_cpu_li`는 같은 탐지 절차 내에서 에너지 효율 코어 목록을 제공하며, `confine_eff_cpu`는 블로킹 워커를 해당 집합으로 제한하고, `bind_local_numa`는 첫 번째 허용 코어의 NUMA 노드에 `MPOL_PREFERRED`를 설정하며, 이미 토폴로지를 보유한 호출측은 `bind_local_numa_node`로 노드를 직접 지정하도록 한다. 커널 미지원, 권한 부족, 노드 범위 초과 시 `false`를 반환하되 실패하지 않는다.
- 공유 Linux 원시어: 위상, 시계, 신호 엔진, 배치 디렉토리 스캔, 프로세스 파생, 공유 메모리, 파일 감시 및 커널 TLS는 [hio_linux_sys](https://docs.rs/hio_linux_sys)에서 집중 구현하며, 본 crate는 계약 바인딩과 재수출만 수행합니다.

## 기능 게이트

- 기본 기능(`uring`·`poll`): 듀얼 백엔드 선택 가능
- `uring`(`hio_uring` 동시 활성화): `io_uring` 완결형 루프 및 `hio_uring` 원시 링 옵코드 상수
- `poll`(`hio_epoll` 동시 활성화): `epoll` 레디형 루프
- `net`(`hio_posix/net`·양쪽 백엔드 `net` 동시 활성화): 양쪽 백엔드 공유 `UnboundSock`·`LinuxSock`·`LinuxBufPool`·`LinuxManagedBuf`·`LinuxManagedBufRaw`; `io_uring` 고정 파일 슬롯 테이블
- `tcp`(`net`·`hio_posix/tcp`·양쪽 백엔드 `tcp` 동시 활성화): `TcpDriver`; `io_uring` 버퍼 링 위임 수신( `ENOBUFS` 재보충 포함) 및 `SEND_ZC`, `epoll` 레디 기반 송수신
- `ktls`(`hio_linux_sys/ktls` 동시 활성화): `SOL_TLS` / `TCP_ULP` 키 설치; `tcp`를 함께 활성화할 경우 `LinuxSock`가 `AsKtlsFd`를 구현하며, 본 기능 활성화 후 `ktls_supported`가 탐지 결과를 보고하고 `install_ktls`가 `install_ktls_stream`을 통해 송수신 키를 설치
- `udp`(`net`·`hio_posix/udp`·양쪽 백엔드 `udp` 동시 활성화): `UdpDriver`·일괄 송수신·`set_ttl` / `dont_frag_ok` 및 논블로킹 버스트 패스; `io_uring`에 GSO/GRO 세그먼트/아그리게이션 별도 제공
- `uds`(`net`·`hio_posix/uds`·양쪽 백엔드 `uds` 동시 활성화): `UdsDriver` 구현, `AF_UNIX` 경로 및 추상 소켓 비동기 연결·송수신
- `fs`(`hio_posix/fs`·`hio_linux_sys/fs`·양쪽 백엔드 `fs` 동시 활성화): `LinuxFile`·`FsDriver` 지정 위치 읽기/쓰기·`O_DIRECT`·`fsync`/`fdatasync`·사전 할당 및 디렉터리 관리
- `signal`(`hio_posix/signal`·`hio_linux_sys/signal`·양쪽 백엔드 `signal` 동시 활성화): `SignalDriver`·`LinuxSignal`; 양쪽 백엔드 공유 `sigaction` 핸들러 및 웨이크업 디스크립터 슬롯
- `shm`(`hio_linux_sys/shm`·양쪽 백엔드 `shm` 동시 활성화): `ShmDriver` 및 `LinuxShm`
- `proc`(`hio_linux_sys/proc`·양쪽 백엔드 `proc` 동시 활성화): `ProcSpawnDriver`·`proc_spawn` 및 `proc_kill`
- `tty`(`hio_posix/tty`·양쪽 백엔드 `tty` 동시 활성화): `TtyDriver` 및 `PosixRawGuard`
- `watch`(`hio_linux_sys/watch`·양쪽 백엔드 `watch` 동시 활성화): `WatchDriver`·디렉터리 모니터링·프로세스 종료 대기·원시 디스크립터 대기 및 `LinuxMountWatch` / `LinuxMountWatchHandle`

`uring` 또는 `poll` 중 적어도 하나가 필요하며, 없으면 Linux 타깃 컴파일 실패합니다. `fs`와 `tcp`를 동시 활성화하면 `LinuxDriver`가 추가적으로 `SendFileDriver`를 구현합니다: `io_uring`은 파이프 풀 `splice`를 사용하고, `epoll`은 `sendfile`을 사용합니다.

## 파일 레이아웃

본 crate는 백엔드 선택과 휴대형 핸들 레이어만 유지하며, 두 이벤트 루프의 구현은 각자 백엔드 crate에 있습니다.

- `src/lib.rs`: 모듈 조직, 기능 게이트 및 crate 루트 공개 내보내기.
- `src/tune.rs`: P/E 코어 타입 및 에너지 효율 코어 목록, cgroup CPU 쿼터, 저전력 상태 및 NUMA 로컬 바인딩 탐지.
- `src/select/mod.rs`: `LinuxBackend` 선택, 일회성 탐지, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` 및 각 핸들 열거형과의 계약 포워딩; `forward!`·`forward_pair!`·`forward_async_triple!` 등 선언적 매크로가 변형별로 포워딩 구현을 생성
- `src/select/cache.rs`: 프로세스 레벨 `io_uring` 가용성 3상태 캐시(미확인·가용·미가용), 각 워커 코어가 동일한 탐지 결과를 공유
- `src/select/fut.rs`: 백엔드별로 future를 직접 전달하고 코루틴으로 한 겹 감싸지 않아, 폴링 한 번과 중복 상태 머신을 생략한다.
- `src/select/net.rs`: 두 백엔드에서 공유하는 `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` 및 `LinuxSock`의 `AsKtlsFd` 키 설치.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: 각 드라이버 계약을 현재 백엔드에 따라 `io_uring` 또는 `epoll`로 포워딩.
- 토폴로지, 클럭, 시그널 엔진, 일괄 디렉터리 스캔, 프로세스 파생, 공유 메모리, 파일 리스닝 및 커널 TLS는 `hio_linux_sys`에서 구현하며, crate 루트는 `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` 및 kTLS 인터페이스만 재내보냅니다.
- `io_uring` 완료형 구현(커널 ABI, 링, 취소, 깨우기, 소켓, 버퍼 링 및 파일 원시어)은 [hio_uring](https://docs.rs/hio_uring)에 있습니다.
- `epoll` 준비형 구현은 [hio_epoll](https://docs.rs/hio_epoll)에 있습니다.
- `examples/wake_cancel.rs`: 크로스-스레드 웨이크업, 비동기 nop 및 타임아웃 버퍼 반환 데모.

## 사용 및 인터페이스

다음 완전 실행 가능한 예제는 `examples/wake_cancel.rs`에 해당합니다:

```rust
//! ! 단일 Linux 이벤트 루프에서의 혼합 깨우기, 비동기 NOP 및 초과 시간 버퍼 반환.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// io_uring 루프.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// 실행 데모.
  pub fn run() -> io::Result<()> {
    // 원시 NOP와 초과 시간 슬롯은 완료형 백엔드에만 존재합니다.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // 일반 시스템 스레드는 링을 보유하지 않으므로 이벤트 카운트만 증가시킬 수 있습니다.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // 비동기 NOP는 동일한 루프를 통해 완료됩니다.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // 타임아웃 시 버퍼를 유지하고, 만료 후 원래대로 반환합니다.
    let mut timeout = pin!(uring(&driver).timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### 백엔드 선택

- `LinuxBackend::Auto`는 기본적으로 자동 탐지: 환경 변수 `HIO_LINUX_BACKEND`을 우선하고, 그 다음 `/proc/sys/kernel/io_uring_disabled`를 읽으며, 마지막으로 실제 `io_uring_setup`을 한 번으로 검증합니다; 성공적으로 생성된 링은 즉시 사용하며, 탐지 링을 별도로 생성하지 않습니다.
- `HIO_LINUX_BACKEND`은 `auto`, `uring`, `io_uring`, `epoll` 및 `poll`을 수락하며, 기타 값은 `InvalidInput`을 반환합니다.
- `LinuxDriver::with_backend`로 백엔드를 명시적으로 강제할 수 있습니다; 컴파일되지 않은 백엔드를 요청하면 `Unsupported`를 반환합니다.
- `LinuxDriver::backend`는 실제로 사용된 `IoUring` 또는 `Epoll`을 반환합니다.
- `LinuxPlatform::new_driver`는 `LinuxDriver::new`와 동등하며, 자동 모드를 사용합니다.

### 기본 드라이버 및 크로스-코어 웨이크업

- `LinuxPlatform`은 `Platform`을 구현하며, `new_driver`를 통해 현재 스레드에 바인딩된 `Rc<LinuxDriver>`와 스레드 간 전달 가능한 `LinuxWake`를 생성합니다.
- `LinuxDriver`는 `IoDriver`(`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`)를 구현하며 `cfg`, `live_slot_cnt`, `as_uring`, `as_epoll`을 제공합니다. 완료형 메서드와 링 관측 메서드(`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`)는 구체적인 루프에 속하며, `as_uring()`으로 `UringDriver`를 가져온 후 호출합니다.
- `LinuxWake`는 `RemoteWake`를 구현하며, `wake`는 일반 스레드에 제공하고, `wake_from_core`는 호출 스레드가 드라이버를 보유 중이고 양쪽이 모두 `io_uring`일 때 메시지 링 직접 전달을 우선 사용하며, 그렇지 않으면 `eventfd`로 폴백합니다.

### 토폴로지 탐지 및 클록

- `LinuxTopo`은 `Topology`를 구현하며, 시스템 CPU, NUMA 노드, 하이퍼스레드 그룹 및 cpuset/cgroup 제한을 읽고 코어 어피니티 바인딩을 제공합니다.
- `LinuxClock`은 `Clock`을 구현하며, `mono_now_ns`는 단조 나노초 타임스탬프를 반환합니다.
- `platform::IS_NATIVE`는 현재 빌드가 Linux 플랫폼을 타겟으로 하는지 표시합니다.

### 일반 소켓 및 고정 파일 테이블

`net` 기능 활성화 필요.

- `UnboundSock`는 특정 이벤트 루프에 아직 바인딩되지 않은 기반 소켓 디스크립터를 캡슐화합니다(`AsRawFd` 및 `AsFd` 구현, `domain` / `sock_type`으로 프로토콜 패밀리 및 타입 확인), `sock_adopt`를 통해 대상 코어로 이관할 수 있습니다.
- `LinuxSock`는 `io_uring` 또는 `epoll` 변체로 구성되며, `raw_fd`, `domain`, `sock_type` 및 `detach_fd`를 제공합니다; `io_uring` 변체는 고정 파일 슬롯 인덱스 `fixed_idx`도 보유하며, 소유권 해체 시 슬롯을 자동으로 해제하고 디스크립터를 닫습니다.
- `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw`는 페이지 아레나 단위로 관리되는 수신 버퍼를 제공하며 `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`를 관측할 수 있습니다. 또한 `alloc`로 직접 한 블록을 임대할 수 있습니다(`IoResult` 반환). `tcp`를 함께 사용할 때 `io_uring` 변형에는 `pbuf_active`, `pbuf_inc`, `enobuf_cnt`가 추가로 있으며, 이 세 관측값은 `epoll` 풀에서는 `None`을 반환합니다(준비형 백엔드는 제공된 버퍼 링이 없음). 완료형 풀은 항상 구체적인 값을 반환합니다. `epoll` 변형은 커널의 바이트 힌트에 따라 필요 시 임대합니다.
- `LinuxDriver`의 두 백엔드 모두 `NetDriver`(`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, 기본 `sock_drop`)을 구현합니다; 고정 파일 테이블 관찰(`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`)은 `epoll`에서 0을 반환합니다.

### TCP 전송 및 커널 암호화

- `tcp` 기능 활성화 시, `LinuxDriver`은 `TcpDriver`를 구현하며 `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`(TFO 연결 지원), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` 및 `tcp_shutdown`를 포함합니다.
- `tcp`와 `ktls`를 동시에 활성화하면 `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` 상수와 `TlsCryptoInfo` 계열 구조체를 내보냅니다. `LinuxSock`의 `AsKtlsFd` 구현은 `ktls_supported`를 통해 `probe_kernel_tls`의 캐시 결과를 보고하며, `install_ktls`는 `install_ktls_stream`을 거쳐 비스트림 핸들을 거부한 후 송수신 키를 주입합니다.

### UDP 배치 처리 및 분할 집계

`udp` 기능 활성화 필요.

- `LinuxDriver`는 `UdpDriver`를 구현하며, 동기 설정(`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), 비동기 단일 패킷 및 일괄 송수신(`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), 그리고 비차단 빠른 경로(`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`)를 포함합니다.
- 단일 일괄 처리 상한은 일괄 처리 용량에 따라 결정되며, GSO 단일 패킷 페이로드 상한은 프로토콜 패밀이에 따라 IPv4 65507바이트 / 네이티브 IPv6 65487바이트로 수렴됩니다(`gso_max_seg` 프로브 실패 또는 하향 조정 시 1 반환). 커널이 `UDP_SEGMENT`를 지원하지 않거나 초과 오류가 발생하면 자동으로 분할하거나 `sendmmsg` 경로로 전환하여 전송합니다.

### Unix 도메인 소켓

`uds` 기능 활성화 필요.

- `LinuxDriver`은 `UdsDriver`를 구현하며, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` 및 `uds_shutdown`을 제공하고 경로 및 추상 네임스페이스 소켓을 지원합니다.

### 파일 연산 및 제로 카피 전송

- `fs` 기능 활성화 시 `LinuxFile`(`raw_fd` 및 `AsRawFd`)을 내보내며, `LinuxDriver`는 `FsDriver`를 구현합니다: `Cap::direct_io`가 true, `file_open`, `file_read_at`, `file_write_at`, `file_sync`(`io_uring`에서 `SyncMode::Data` 및 `SyncMode::Barrier`는 `IORING_FSYNC_DATASYNC` 경유, `epoll`에서 대응 `fdatasync`, `SyncMode::Full`은 `fsync` 경유), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, 기본 `file_drop` 및 `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `fs`와 `tcp`를 동시 활성화하면 `LinuxDriver`가 `SendFileDriver::send_file_raw`를 구현합니다: `io_uring`은 코어 내 페어링된 파이프를 캐시하고 `splice`를 통해 파일 범위를 스트리밍 소켓으로 비동기 이관하며, `epoll`은 `sendfile(2)`을 사용하여 동일한 제로コピー 송신을 수행합니다.
- `io_uring`은 고정 버퍼를 지원합니다: `register_buf_li`는 `IoSliceRaw` 목록으로 `IORING_REGISTER_BUFFERS`를 등록하고, `file_read_fixed_at` 및 `file_write_fixed_at`는 슬롯 인덱스로 `READ_FIXED` / `WRITE_FIXED`을 경유하여 전송마다 페이지 록 오버헤드를 제거합니다; `unregister_buf_li`는 해지하고, 드라이버 해체 시에도 링 닫기 전에 자동으로 해지합니다.
- `register_buf_li`는 `unsafe` 방법입니다: 등록 기간 동안 버퍼 주소와 길이가 유효해야 하며, 해제하거나 재할당할 수 없습니다. `epoll` 백엔드는 고정 버퍼 테이블이 없어 등록 시 `Unsupported`를 반환하고, 해지는 빈 작업입니다.

### 비-Linux 크로스 빌드

비-Linux 타깃에서는 드라이버, 네트워크 및 파일 타입을 내보내지 않으며, crate 본체가 빈 상태가 되어 상위 워크스페이스가 macOS, Windows 등 환경에서 크로스플랫폼 컴파일 및 검사를 완료할 수 있습니다.
