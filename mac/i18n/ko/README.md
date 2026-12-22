# hio_mac

hio 런타임의 macOS 백엔드로, `kqueue`의 `kevent64` 인터페이스를 직접 기반으로 구현하며, 단일 코어 실행 루프에 토폴로지 및 서비스 품질 관리、크로스 스레드 웨이크업、소켓 레디 캐시、TCP、UDP、Unix 도메인 소켓 및 필요 시 시작하는 파일 풀을 제공합니다.

macOS에는 `eventfd`가 없으며, 소켓에 대한 비동기 제출도 지원하지 않습니다. `hio_mac`는 `kqueue` 디스크립터 하나에 루프를 태우고, 제출·수확·웨이크업 모두 동일 경로로 수렴합니다. 일반 파일은 `kqueue`로 구동할 수 없어 필요 시 시작하는 파일 풀 스레드에 넘깁니다.

## 핵심 특징

- 단일 기술자 이벤트 루프: 제출·수확·깨우기가 하나의 `kqueue`를 공유한다. 변경 사항은 128개 단위 배치로 커널에 전달하고 `EV_ERROR` 회신을 읽으며、이벤트 배치 상한도 128으로 동일하다.
- 엣지 트리거 레디: 최초 인수 시 `EVFILT_READ`와 `EVFILT_WRITE`(`EV_CLEAR`)를 스테이징하고, 다음 `submit_wait` 라운드에서 일괄 제출하여 등록합니다. 정상 상태의 송수신에서는 더 이상 변경을 제출하지 않습니다. 핸들 래퍼는 엔진의 `hio_reactor::Sock`를 공유하며, `Rc<SockReady>` 싱글코어 캐시에 직결되고, 핫패스에는 로크가 없습니다. 제출 성공 시 소비된 접두사 기준으로 `set_registered(true)`를 직접 기록하며, `udata` 디코딩이나 테이블 조회를 하지 않고, 페어 필터의 마킹 오버헤드는 변경 길이에 무관합니다. 소비된 접두사는 `change_head` 커서로 진행하고, 테일은 더 이상 이동하지 않습니다. 접두사가 페어 중간에서 단절되면 해당 페어는 보류 상태로 유지하고 소비 수만 차감합니다. 소켓 해제 시 해당 변경에만 톰스톤을 마킹하고 대응 보류 항목을 제거하며, 테일은 다음 제출 시 한 번에 컴팩트되고, 소켓마다 나머지 인덱스를 재순차화하지 않습니다.
- 파티션 지연 해제: 디스크립터가 빌로우된 루프에서 닫힐 때, 해제 항목은 소속 루프별로 그룹화하여 대기열에 배치합니다. 매 라운드에서 본 루프의 그룹만 가져가며, 다른 루프의 대기 해제 항목은 스캔에 참여하지 않고, 소멸한 루프의 그룹은 커널 완료 전에 본 스레드가 일괄 해제합니다.
- 기본 페이지 및 정렬 자동 조정: `getattrlistbulk`의 배치 버퍼는 `hio_buf::page_byte()`에 따라 위로 반올림됩니다; `F_PREALLOCATE` 구간은 `hio_buf::io_align()`(4 KiB 미만의 기본 페이지가 아닌 값)에 따라 바깥으로 반올림되며, 더 이상 4 KiB를 Apple Silicon의 페이지 크도로 간주하지 않습니다.
- 스레드 간 깨우기: `MacWake`가 공유 깨어 플래그와 등록된 `EVFILT_USER`를 보유한다. 대상 루프가 실행 중이면 플래그만 수정하고、대상이 휴면 상태이거나 곧 휴면으로 전환될 때에만 `NOTE_TRIGGER`로 커널에 진입한다.
- 서비스 품질 배치: `MacTopo`가 `hw.perflevel*`에서 성능 코어와 효율 코어를 파싱하고, 배치 시 `pthread` 서비스 품질 클래스를 설정하며 Mach 캐시 어피니티 힌트를 추가합니다. 이벤트 루프는 `QOS_CLASS_USER_INTERACTIVE`를, 차단 워커 스레드는 `background_worker_init`를 경유하여 `QOS_CLASS_UTILITY`를 사용할 수 있으며, 커널이 거부할 경우 상속된 클래스만 유지합니다. 디스크 풀의 워커 클래스는 `hio_fsblock`이 자체 탐지합니다.
- 선택 디스크 풀: `hio_fsblock::FsPool`은 첫 번째 파일 연작 시 시작되며, 워커 스레드는 `QOS_CLASS_USER_INITIATED`로 성능 코어에 상주하여 동기 버스트가 크로스 클러스터 웨이크 지연을 부담하는 것을 방지합니다. 코어와 워커 스레드는 128바이트 정렬된 단일 생산자 단일 소비자 링 두 개로 통신하며, 링 슬롯은 단일 캐시 라인으로 제한됩니다(`FsOp` ≤ 48바이트, `SubJob`과 `DoneJob` ≤ 64바이트). 유휴 `OpenPath`와 `IovSet` 박스는 풀에 돌려 재사용합니다.
- 동기 해체: `MacFile`과 `MacSock`의 `Drop`은 기본 `file_drop` / `sock_drop`을 통해 호출 스레드에서 디스크립터와 준비 상태 등록을 직접 해제하며, 태스크를 할당하지 않고 루프 실행에도 의존하지 않습니다.
- 직교 기능 슬라이스: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty`, `signal`이 각각 게이트 제어되며, 필요에 따라 해당 원시 연산이 도입됩니다.

## 기능 게이트

- 기본 빈 기능: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net`(`hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab` 함께 활성화): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `hio_reactor` 공유 준비 상태 테이블
- `tcp`(`net`, `hio_posix/tcp`, `hio_reactor/tcp` 함께 활성화): `TcpDriver` 구현, `connectx` 연결 생성, 벡터 송수신, `kevent64_s::data` 힌트에 따른 호스팅 수신 패킷
- `idle`(`tcp`, `hio_posix/idle`, `hio_slab/idle` 함께 활성화): `IdlePoll` — 유휴 상태 배치 리스닝에 사용되는 전용 일회용 `kqueue` 폴러
- `udp`(`net`, `hio_posix/udp`, `hio_reactor/udp` 함께 활성화): `UdpDriver` 구현, 일괄 송수신, ECN 송수신, 연결 소켓 목적지 검증
- `uds`(`net`, `hio_posix/uds`, `hio_reactor/uds` 함께 활성화): `UdsDriver`, `UdsHandlePassDriver`(`SCM_RIGHTS` 다중 핸들 원자적 전달)
- `fs`(`hio_fsblock`, `hio_posix/fs` 함께 활성화): `MacFile`, `hio_fsblock`의 `FsOp`/`FsPool`, 전체 비동기 파일과 `FsExtDriver`, `FsBulkDirDriver`(`getattrlistbulk`)
- `watch`(`hio_posix/fs`, `hio_fsblock` 및 `hio_slab` 함께 활성화): `WatchDriver`(`EVFILT_VNODE`/`EVFILT_PROC`/파이프)와 `MountWatchDriver`(`EVFILT_FS` + `getfsstat`); 디렉터리와 마운트 테이블 스캔은 모두 디스크 풀에서 실행
- `shm`(`hio_posix/shm` 함께 활성화): `ShmDriver`와 `MacShm`(`shm_open` + `mmap`)
- `proc`(`hio_posix/proc` 함께 활성화): `ProcSpawnDriver`(`posix_spawnp` 화이트리스트 상속, `Suspend`/`Resume`/`Kill`)
- `tty`(`hio_posix/tty` 함께 활성화): `TtyDriver`와 `MacRawGuard`
- `signal`(`hio_posix/signal`, `parking_lot`, `hio_slab` 함께 활성화): `SignalDriver`와 `MacSignal`(`EVFILT_SIGNAL`)

`fs`와 `tcp`를 동시에 활성화하면 `MacDriver`가 `SendFileHost`와 `SendFileDriver`를 추가로 구현하여 Darwin `sendfile`을 통해 파일 구간을 소켓으로 보냅니다.

## 파일 레이아웃

- `src/lib.rs`: 모듈 조직、기능 게이트 및 crate 루트 공개 내보내기.
- `src/tune.rs`: 플랫폼 무관한 순수 추론: 서비스 품질 클래스 매핑、대기 타임아웃의 틱 단위 올림、`io_align` 범위 올림 및 탐지 폴백, Darwin 외 호스트에서 유닛 테스트 가능.
- `src/topo.rs`: `MacTopo` 토폴로지 파싱 및 서비스 품질 배치、베이스 페이지 및 저전력 탐지、`MacClock`、`mono_now_ns`.
- `src/wake.rs`: 공유 깨어 플래그 및 `EVFILT_USER` 깨우기 구현 `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`와 `kevent64` 이벤트 루프, 공유 준비 상태 `ReactorInner`; 임시 목록은 `change_head` 커서와 묘비 표시를 사용해 소켓별 이동을 제거하고, `compact_dead_change`는 다음 제출 시 한 번에 압축하며, 해제 및 쓰기 관심 변경은 `hio_slab::DeferQueue`로 들어가고, 보조 드레인 등록은 `hio_posix::aux`를 재사용합니다.
- `src/watch.rs`: 디렉터리, 프로세스 종료 및 원시 디스크립터 감시를 위한 `WatchDriver` 구현; 슬롯 테이블은 `hio_slab::GenSlab`을 재사용하고, 감시 토큰은 상위 비트의 watch 표시를 유지하며, 닫힌 핸들은 `DeferQueue` 지연 큐로 들어갑니다.
- `src/net.rs`: `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、`ReactorHost` 구현 및 `NetDriver`/`NetStdDriver`의 공유 엔진 포워딩.
- `src/tcp.rs`: `TcpDriver` 전달, `connectx` 연결 설정, `SendFileHost` 구현(한 번의 `sendfile`, 상한은 `u64::MAX`) 및 `StreamVecHost`의 `writev` 분산 전송.
- `src/udp.rs`: `UdpDriver` 포워딩 및 `UdpBatchHost`의 `recvmsg_x`/`sendmsg_x` 배치 처리와 패킷별 폴백.
- `src/uds.rs`: `UdsDriver` 포워딩; Unix 도메인 주소、바인딩 및 구식 경로 회수는 공유 엔진과 `hio_posix::uds`에서 제공합니다.
- `src/fs.rs`: 불투명한 `MacFile` 핸들、`FsBlockHost` 바인딩、`FsDriver` 및 `SendFileDriver` 포워딩; `file_alloc`은 디스크 풀로 넘기기 전에 범위를 `io_align`으로 올림 처리하며, 디스크 풀 및 일반 파일 연작은 `hio_fsblock`에서, POSIX 파일 보조는 `hio_posix`에서 제공합니다.
- `src/fs_bulk.rs`: `FsBulkDirDriver`의 `getattrlistbulk` 일괄 스캔 및 볼륨 정보 읽기; 일괄 버퍼는 베이스 페이지로 올림 처리합니다.
- `src/fs_ext.rs`: `FsExtDriver`의 분산 읽기/쓰기, 범위 잠금, 링크 및 타임스탬프.
- `src/net_ext.rs`: `NetExtDriver`의 소켓 튜닝, 비소비 peek 및 분산 데이터그램.
- `src/uds_pass.rs`: `SCM_RIGHTS` 다중 핸들 전달 및 `MAX_PASS_FD`.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` 마운트 테이블 스냅샷 및 차이 병합(`hio_trait::diff_mount_li` 재사용, 남은 용량과 전체 용량 변화는 모두 재마운트로 계산하지 않음); 핸들 슬롯은 `hio_slab::GenSlab`을 재사용하고, 블록 크기, 전체 용량 및 사용 가능 용량은 `statfs`에서 직접 가져옵니다; 필터는 첫 스냅샷보다 먼저 등록되고, 스냅샷과 `pathconf`는 모두 디스크 풀에서 실행됩니다.
- `tests/unit/`의 `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs`, `tcp.rs`는 스테이징 커밋, 준비 테이블, 플랫폼 탐지, 신호 응답, 지연 해제 및 닫기 핸들의 목표 파싱을 커버합니다; `tests/net_ready.rs` 등 통합 테스트는 `tests/` 루트 디렉터리에 위치합니다.
- `examples/wake_cancel.rs`: 스레드 간 깨우기、보조 드레인、스테이징 제출 및 유휴 회수 데모.

## 사용 및 인터페이스

아래 전체 실행 가능 예시는 [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs)에 해당합니다:

```rust
//! 단일 macOS 이벤트 루프에서의 크로스 스레드 웨이크업、보조 배기 및 스테이징 제출.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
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

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// 송신자 실행 허용 시간.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// 송신자 두 번 웨이크업 사이 간격.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// 데모 종료 대기 상한.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// 생산자 마다 웨이크업당 푸쉬 항목 수.
  const ITEM_CNT: usize = 3;

  /// 루프가 매 대기 전후에 배기하는 보조 출처.
  struct DrainHook {
    /// 생산자가 푸쉬했으나 루프가 아직 해제하지 않은 항목 수.
    pending: Arc<AtomicUsize>,
    /// 이 훅이 루프 생명주기에 해제한 항목 수.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// 데모 실행.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS는 스레드 ID를 고정할 수 없으므로, 배치 시 선택된 코어의 서비스 품질 클래스를 요청하고,
    // 그 옆에 Mach 캐시 어피니티 힌트를 추가합니다.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // 루프는 약 참조만 보유하며, 출처는 자체 생명주기를 관리합니다.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // 일반 OS 스레드는 루프를 보유하지 않으므로, 웨이크 카운트만 높이고,
    // 보조 배기에 작업을 푸시합니다.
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

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // 루프가 유휴로 리셋하기 전에 도착한 웨이크업은 다음 라운드를 커널 이벤트 없는
    // 논블로킹 스캔으로만 만들므로, 송신자는 실제 웨이크업 이벤트가 수확될 때까지 지속적으로 웨이크업합니다.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // 기본 빌드는 커널 변경을 스테이징하지 않으므로, 플러시는 아무것도 제출하지 않습니다.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // 유한 대기도 완료되지 않더라도 타이머 만료 시 반환합니다.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // 유휴 회수가 배기된 버스트가 남긴 버퍼를 해제합니다.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### 기본 드라이버와 스레드 간 깨우기

- `MacPlatform`은 `Platform`을 구현하며, `probe_topo`는 `MacTopo`를 반환하고, `new_driver`는 현재 스레드에 바인딩된 `Rc<MacDriver>`와 스레드 간 전달 가능한 `MacWake`를 생성하며, 현재 스레드를 `QOS_CLASS_USER_INTERACTIVE`로 설정하기 위한 최선을 다합니다. `MacDriver::new`는 동등하게 사용 가능하며; `new_with_tick`은 대기 틱을 직접 받습니다.
- `MacDriver`는 `IoDriver`를 구현하며, `flush_submit`、`submit_wait`、`reclaim_idle` 및 `local_wake`를 제공합니다. `submit_wait(None)`은 완료·웨이크업·시그널까지 대기하고, `Some(d)`은 대기 시간을 제한합니다; 틱 설치 후 nonzero 대기값은 해당 틱으로 올림 처리되며, 틱 미설치 또는 zero 대기는 원시 장을 유지하고, `i32::MAX`초를 초과하는 타임아웃은 절단됩니다.
- `MacDriver`는 `cfg`、`timer_tick_ns`、`kq_fd`、`wake_event_cnt`、`pending_change_cnt` 및 `register_aux_drain`을 추가로 제공합니다. `net` 활성화 시 `ready_live_cnt`、`ready_seg_cnt`를; `fs` 활성화 시 `fs_pool_started`와 `fs_pool`를 제공합니다.
- `AuxDrain::drain`은 현재 라운드에서 처리한 엔트리 수를 반환한다. `submit_wait`는 휴면 전과 반환 후 각각 등록된 소스를 한 번씩 드레인하므로、코어 스레드가 밀어넣은 엔트리는 타이머를 기다리지 않고、다른 스레드가 밀어넣은 엔트리는 깨우기와 함께 도착한다.
- `MacWake`는 `RemoteWake`를 구현하며、`wake`는 임의의 스레드에서 호출할 수 있다. 핸들 폐기 후 호출은 no-op이 되며、대상 루프가 실행 중이면 공유 플래그만 설정하고、대상이 유휴 상태일 때만 `EVFILT_USER`를 트리거한다.

### 토폴로지 탐색 및 클록

- `MacTopo`는 `Topology`를 구현하여 `hw.nperflevels` 및 `hw.perflevel{level}.logicalcpu`、`hw.perflevel{level}.physicalcpu`를 읽고、레벨 0을 성능 코어로、나머지를 효율 코어로 표시한다. 해당 트리가 없으면 `hw.logicalcpu`、`hw.ncpu` 및 `hw.physicalcpu`로 폴백한다.
- `pin_current`는 코어 유형에 따라 `QOS_CLASS_USER_INTERACTIVE` 또는 `QOS_CLASS_UTILITY`를 설정하고、`thread_affinity_policy`로 캐시 아피니티 태그를 적는다. `pin_verify`는 아피니티 정책을 읽고、커널이 쿼리를 지원하지 않으면 해당 스레드의 서비스 품질 힌트로 대체한다.
- `probe_page_byte`은 `hw.pagesize`를 우선 읽고, 실패 시 `hio_buf::page_byte()`로, 그 다음 4 KiB로 폴백합니다. `probe_low_power`은 `HIO_LOW_POWER`만 읽으며, 부재 또는 `0`이면 `false`이고, 탐지 실패로 바쁜 폴링이 잘못 활성화되지 않습니다.
- `profile_env`는 베이스 페이지、저전력 및 프리셋을 `ProfileEnv`로 조합합니다; macOS에는 NUMA와 cgroup이 없으므로, 두 항목은 비활성 상태로 유지됩니다.
- `background_worker_init`은 `hio_exec::BlockingCfg::with_worker_init`에 직접 전달할 수 있습니다. `MacDriver` 생성 시에도 동일한 프리미티브로 현재 스레드를 인터랙티브 클래스로 설정합니다. 둘 다 `pthread_set_qos_class_np`로 현재 스레드를 설정하며, 실패 시 상속된 클래스만 유지합니다.
- `MacClock`은 `Clock`을 구현하며、`now_ns`와 `mono_now_ns`는 모두 `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`를 읽는다. 이 클록은 commpage가 제공하며、샘플링은 시스템 콜에 진입하지 않고、프로세스 생명 주기 내내 단조성을 유지한다.
- `platform` 모듈은 macOS 빌드에서만 존재하며、`IS_NATIVE`는 항상 참이다.

### 하드웨어 적응 프로필

- 페이지 크기는 `hw.pagesize` 기준으로, `io_align`은 `max(4 KiB, page_byte)`입니다. Apple Silicon의 16 KiB 페이지는 직접 I/O 버퍼와 예약 범위를 동시에 제약합니다.
- 이벤트 루프는 기본적으로 호출자의 정확한 대기를 유지합니다. `new_with_tick`으로 nonzero 틱을 전달하면, 유한 타임아웃은 해당 틱으로 올림 처리되고, zero 타임아웃은 여전히 논블로킹 스캔 한 번만 수행합니다.
- P/E 코어는 `hw.perflevel*`로 판정하며, 부재 시 모두 성능 코어로 폴백합니다. 이벤트 루프는 인터랙티브 클래스를, 차단 스레드는 유틸리티 클래스를 설치할 수 있으며, 설정은 런타임 중 안전하게 실패할 수 있고, 이미 코어에 바인딩된 스레드는 그 코어 클래스를 유지합니다.
- 저전력은 스타터가 `HIO_LOW_POWER`로 선언합니다(비어있지 않고 `0`이 아니면 활성화). 설정 시 런타임은 `Interrupt`을 강제하고 NAPI를 끄며, macOS 백엔드는 배터리 상태를 자체 추측하지 않습니다.

### 일반 소켓 및 버퍼

`net` 특성 활성화 필요.

- `UnboundSock`는 아직 특정 루프에 귀속되지 않은 기술자를 래핑하며、`AsRawFd`와 `AsFd`를 구현하고、`domain`、`sock_type`으로 프로토콜 계열과 타입을 조회할 수 있으며、코어 간 값 전달로 이동할 수 있다.
- `MacSock`는 루프에 채택된 소켓으로、`raw_fd`、`domain`、`sock_type` 및 `AsRawFd`를 제공한다. 이 타입은 스레드 간 전달이 불가하며、해체 시 리디 슬롯을 반환한다.
- `MacBufPool`과 `MacManagedBuf`는 각각 `hio_buf::ManagedBufPool`과 `ManagedBuf`의 타입 별칭이며, 다른 백엔드와 동일한 구현을 공유합니다. 풀은 `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt`, `mapped_byte_cnt`를 제공하며, 버퍼는 `len`, `cap`, `is_empty`, `class`, `as_slice`를 제공하고 `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut`, `SetLen`을 구현합니다.
- `MacDriver`는 `NetDriver`를 구현하며 `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` 및 기본 `sock_drop`을 제공합니다. 새로 생성된 디스크립터는 모두 비차단, `FD_CLOEXEC`, `SO_NOSIGPIPE`로 설정되며 `SockCfg`에 따라 주소 재사용, `TCP_NODELAY`, 송수신 버퍼, `IPV6_V6ONLY`가 적용됩니다. 또한 `suspend_sock`과 `resume_sock`이 있어 유휴 정박 시에는 메인 루프의 필터만 제거하고 핸들과 준비 슬롯을 유지하며, 정박 해제 시에는 기존 위치에서 재연결하므로 새로 인수하거나 준비 상태를 할당하지 않습니다.
- 주소 인코딩은 `sin_len` 또는 `sin6_len`에 쓰며、디코딩 시 먼저 길이가 주소 계열과 해당 변체를 충분히 커버하는지 검증한 후 필드를 읽는다.

### TCP 전송 및 파일 전송

- `tcp` 특성을 활성화하면 `MacDriver`가 `TcpDriver`를 구현한다: `tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` 및 `tcp_shutdown`.
- `tcp_connect_with`는 `connectx`를 호출하여 첫 패킷을 SYN과 함께 전송합니다. 커널이 거부하면 해당 오류를 즉시 전파하며, 일반 `connect` 재시도를 거치지 않아 원본 원인이 덮어쓰여지지 않습니다. 비동기 연결 완료 후에는 `SO_ERROR`로 성공과 거부를 구분합니다.
- 벡터 송수신은 `readv`와 `writev`를 사용한다. 16개 이하의 `iovec`는 스택에、초과 시 힙으로 옮기며 `IOV_MAX`로 제한된다. `tcp_send_zc`는 Darwin에 제로 카피 경로가 없어 `tcp_send`와 동일하다.
- `tcp_recv_managed`는 리디 이벤트가 전달하는 바이트 힌트를 읽고、필요 시 `FIONREAD`와 `MSG_PEEK` 한 번으로 재확인한 후 힌트에 따라 최소 크기 풀 블록을 차용한다. 힌트가 빗나가면 풀 블록을 반환하고 다시 휴면한다.
- `fs`와 `tcp`를 동시에 활성화할 때 `MacDriver::send_file_fd`는 로우 디스크립터 진입점을 유지하고 내부적으로 공유 골격 `send_file_range`로 전달합니다. `SendFileDriver::send_file_raw`는 파일 핸들을 디스크립터로 파싱한 후 동일한 진입점을 사용합니다. 검증, 가쓰기 비트 회피 및 오류 분류는 hio_reactor에서 처리하며, 이 crate에서는 `sendfile`을 한 번만 호출합니다. 남은 양을 한 번에 전달하며(`SendFileHost::TRANSFER_MAX`는 `u64::MAX`), Darwin에서는 `EAGAIN` 또는 신호 중단 시에도 이미 전송된 바이트 수를 반환하고, 이 수를 해당 단계의 전달량으로 골격에 넘깁니다.
- 길이가 0인 경우 캡처 전에 `Ok(0)`을 반환합니다: `sendfile`은 이를 파일 끝까지 전송하는 것으로 해석합니다. 길이가 0보다 크면 오프셋이 `off_t` 상한을 초과할 경우 `InvalidInput`을 보고하고, 범위가 `off_t::MAX`에서 절단되며 음수 오프셋으로 롤오버되지 않습니다. 매 대기 후 대상 디스크립터를 다시 파싱하여 이미 닫힌 핸들은 커널 호출 전에 `EBADF`를 반환합니다.

### UDP 배치 처리 및 ECN

`udp` 특성 활성화 필요.

- `MacDriver`는 `UdpDriver`를 구현하며 동기 설정(`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), 비동기 단일 패킷 및 배치 송수신(`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), 비차단 패스트패스(`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`)를 포함합니다.
- 단일 배치의 상한은 배치 용량에 따라 결정됩니다. `recvmsg_x`와 `sendmsg_x`는 `dlsym(RTLD_DEFAULT, ...)`을 통해 해당 루프 스레드에서 처음 사용될 때 한 번 파싱하여 스레드 로컬에 캐시하므로 배치 진입점은 원자적 수량을 읽지 않습니다. 심볼이 누락되거나 `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`를 반환할 경우 패킷별로 `recvmsg`와 `sendmsg`로 회귀합니다. 디버그 빌드에서 `HIO_MAC_UDP_NO_MSG_X`를 설정하면 강제로 회귀 경로를 사용하며, 변수와 심볼은 루프 스레드당 한 번씩 함께 읽어옵니다.
- `udp_send_connected`와 `try_send_connected`는 연결된 소켓에서 목적지 주소를 생략하여 XNU가 명시적 주소로 `EISCONN` 오류를 거부하는 것을 방지합니다. `udp_recv_connected`와 `try_recv_connected`는 소스 주소를 생략하고 바이트 수만 반환하여 커널의 연결된 의미론과 일치합니다.
- `MsghdrX`는 XNU의 `struct msghdr_x`에 맞게 선언되며、컴파일 타임 어설션이 공개된 `msghdr`의 각 필드 오프셋과 전체 크기·정렬을 해당 구조체에 고정한다.
- 수신단은 `IP_RECVTOS` 또는 `IPV6_RECVTCLASS`로 패킷별 트래픽 클래스를 읽고、하위 2비트를 ECN 코드포인트로 사용한다. `set_tos_ecn`은 `IP_TOS`와 `IPV6_TCLASS`에 각각 쓴다.
- 커넥티드 소켓의 배치 전송은 `getpeername`으로 대쪽을 읽고 패킷별 비교하며、불일치 시 `EISCONN`을 보고하여 `sendmsg_x`가 커넥티드 패스트 패스에서 목적지를 묵살하는 것을 방지한다.
- `set_gro`는 요청은 수락하지만 병합은 수행하지 않고、`gso_max_seg`는 1을 반환한다. `udp_send_gso`는 각 세그먼트를 독립 데이터그램으로 배치 호출에 전달한다.

### Unix 도메인 소켓

`uds` 특성 활성화 필요.

- `MacDriver`는 `UdsDriver`를 구현하여 `uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send` 및 `uds_shutdown`을 제공한다.
- 경로는 비공백 파일 시스템 경로여야 한다: 첫 바이트가 NUL인 추상 이름은 거부되고、내부 NUL이나 경로를 끝 NUL 포함 `sun_path` 길이에 채우지 못하면 마찬가지로 오류를 낸다. 인코딩 시 `sun_len`을 쓰며、길이는 주소 계열、경로 및 끝 NUL을 커버한다.
- `uds_bind`가 `EADDRINUSE`를 만나면 먼저 데이터그램 프로브로 해당 경로에 연결한다: 소켓 파일이면서 `ECONNREFUSED`를 반환하는 오래된 항목만 삭제 후 재시도하고、활성 리스너、일반 파일、디렉터리 및 심볼릭 링크는 원 상태로 둔다.

### 핸들의 지연 해제

- 디렉터리 리스닝 및 마운트 리스닝 핸들은 루프 상태가 빌링 중일 때 소멸되면 슬롯과 디스크립터를 스레드 로컬 `hio_slab::DeferQueue` 지연 큐에 넘기고, 다음 `submit_wait`에서 닫습니다. 디스크립터는 `EV_DELETE`가 완료될 때까지 열린 상태로 유지하여 동일한 디스크립터 심볼을 재사용하는 새 리스닝이 삭제되는 것을 방지합니다.
- `MacSignal`은 루프 상태가 빌링 중일 때 소멸되면 슬롯과 세대 마커를 스레드 로컬 지연 큐에 추가하여 다음 `submit_wait`에서 슬롯 해제, `EV_DELETE`, 프로세스 수준 arm 카운트 감소를 완료합니다. 루프가 닫힐 때는 해당 루프에 남아 있는 큐 항목을 직접 폐기합니다. 종료 시 이미 일괄 해제되었기 때문입니다.
- 소켓 해제 큐가 비면 약 참조 다운그레이드와 소유자 비교를 건너뛰고, 유휴 라운드에서 이 부분의 오버헤드를 더 이상 부담하지 않습니다.
- `MacDirWatch`는 디렉터리 수준의 더티 이벤트만 생성합니다(`name`은 비어 있으며 힙 할당 0건). 호출 측에서 `FsBulkDirDriver`를 함께 사용하여 재스캔합니다. XNU의 `EVFILT_VNODE`는 하위 파일명을 제공하지 않으므로 핸들은 경로를 저장하지 않으며 스냅샷 상태도 포함하지 않습니다.
- 마운트 테이블의 `getfsstat`과 각 마운트 포인트의 `pathconf`는 모두 `MacDriver::fs_pool`에 위임됩니다. 네트워크 마운트 또는 절전 상태의 외부 볼륨에서 발생하는 블로킹 호출은 이벤트 루프 스레드를 막지 않습니다.
- 마운트 워치는 `mount_watch_open`에서 먼저 `EVFILT_FS`를 등록하며, 첫 `mount_watch_next`에서는 기준선만 구축합니다. 이후 매 라운드에서 먼저 `dirty`를 지우고 새 스냅샷을 가져와 차이 병합을 수행하며, 변경이 없으면 대기합니다. 스냅샷 중 도착한 알림은 다음 라운드에서 즉시 깨우며 무시되지 않습니다.
- 디렉터리 및 마운트 대기 슬롯은 `waker_gen`을 기록합니다: 동일한 태스크가 같은 리스너를 병렬로 대기할 때, 취소된 future는 자신이 작성한 인스톨만 제거하며 뒤따르는 대기 waker를 잘못 제거하지 않습니다. 새 waker를 설치할 때만 한 번 클론합니다.
- `dir_watch_close`와 `mount_watch_close`는 핸들의 소유자를 검증하며, 다른 `MacDriver`로 호출 시 `InvalidInput`을 반환합니다. 소비된 핸들은 여전히 해당 소유자 루프에서 소멸 시에 해제됩니다.

### 파일 조작 및 디스크 풀

`fs` 또는 `watch` 기능을 활성화해야 합니다. `watch`의 디렉터리 및 마운트 테이블 스캔은 동일한 디스크 풀을 재사용합니다.

- `MacFile`은 `raw_fd`、`AsRawFd` 및 `Debug`를 제공한다. 기술자는 `Rc<OwnedFd>`로 보관하며、진행 중 작업은 자체 클론을 보유한다. future 취소 후 핸들 폐기해도 마지막 보유자가 폐기할 때 닫힌다.
- `hio_fsblock::FsPool`은 `MacDriver::fs_pool`로 필요 시 시작됩니다. `submit`은 `FsFuture`를, `submit_batch`는 입력 순서대로 배열된 `Vec<FsFuture<R>>`를 반환하며, 출력은 모두 `(FsOutcome, R)`입니다. `live_slot_cnt`、`in_flight_cnt`、`skipped_cancel_cnt` 및 `worker_qos`는 관측에 사용됩니다.
- `FsOp`은 `nop`、`callback` 및 기술자와 버퍼의 생존을 호출자가 보장해야 하는 unsafe 생성자 `read_at`、`write_at`를 제공한다. future가 조기 폐기되면 링 슬롯 취소 플래그로 단락하며、포기된 페이로드가 슬롯 옆에 대기하고、코어 스레드가 완료 이벤트 드레인 시 해제한다.
- 코어와 워커 스레드 사이는 256슬롯 단일 프로듀서–싱글 컨슈머 링 두 개이며、두 인덱스는 각 128바이트 캐시 라인을 차지한다. 워커 스레드가 휴면 진입 전과 코어 스레드가 벨을 울리기 전 모두 `SeqCst` 펜스를 실행하여 ARM64에서 저장–불러오기 재순서로 깨우기가 유실되는 것을 방지한다. 워커 스레드는 작업 panic을 잡아 오류 완료를 게시하여 링 슬롯의 영구 유실을 방지한다.
- `MacDriver`는 `FsDriver`를 구현합니다: `file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、기본 `file_drop`, 그리고 `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`.
- Darwin에는 `O_DIRECT`가 없으며, `Cap::direct_io`가 true일 때 열기 시 `F_NOCACHE`로 해당 디스크립터의 통합 버퍼 캐시를 끄고, 해당 힌트를 거부하면 열기가 실패합니다. `no_cache`는 최선을 다해 캐시를 끕니다. 일반 읽기/쓰기는 각각 `pread`와 `pwrite`로 워커 스레드에 위임하며, 단일 길이는 `i32::MAX`를 초과하지 않습니다. `O_APPEND` 핸들은 XNU가 `pwrite`에서 append 의미를 유실하기 때문에 `write`로 대체합니다.
- `file_sync`의 `SyncMode::Data`와 `SyncMode::Barrier`는 `F_BARRIERFSYNC`를、`SyncMode::Full`은 `F_FULLFSYNC`를 사용하며、볼륨이 해당 명령을 지원하지 않으면 `fsync`로 폴백한다. `fs_sync_dir`는 `O_DIRECTORY`로 디렉터리를 연 후 `F_FULLFSYNC`를 실행한다.
- `file_alloc`은 먼저 `[off, off + len)`을 `io_align`으로 바깥쪽 올림 처리한 후, `F_PREALLOCATE`와 `F_PEOFPOSMODE`으로 목표 끝에 예약합니다. 먼저 연속성을 요구하다가 실패 시 연속성을 제거하고 재시도합니다. 올림 처리가 `i64::MAX`를 초과하면 원본 범위를 유지하고 범위 체크로 판정하며, 원래 범위를 벗어나던 요청은 무효 입력을 반환하고, 롤오버하지 않습니다.
- `F_NOCACHE`로 열린 디스크립터는 통합 캐시를 경유하지 않으므로, 읽기/쓰기 버퍼와 파일 범위는 `io_align` 경계에 위치해야 합니다. 버퍼 쪽은 `hio_buf::AlignedBuf`가 보장하고, `file_advise`는 `F_RDAHEAD`로 시퀀셜 프리리드를 전환하며, `Advise::DontNeed`는 즉시 반환합니다.

### 비-macOS 크로스 빌드

non-macOS 타깃에서는 드라이버、네트워크 및 파일 모듈을 컴파일하지 않으며, `platform` 모듈도 존재하지 않고, 크레이트는 빈 루트 모듈만 유지합니다. 상위 워크스페이스는 이를 통해 Linux、Windows 등 환경에서 크로스 플랫폼 빌드 및 검사를 완료할 수 있습니다.
