# hio_epoll

hio 런타임의 Linux 레디 기반 백엔드입니다. 단일 `epoll` 설명자로 단일 코어 이벤트 루프를 구동하며, 스레드 간 깨우기, 토폴로지와 시계, 소켓 레디 관리, TCP, UDP, Unix 도메인 소켓, 파일 조작, 신호 감시 및 `sendfile` 전송을 제공합니다.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md)를 직접 사용할 수 있으며, 자동 모드에서 커널이 `io_uring`을 지원하지 않거나(예: 5.1 미만) 컨테이너 권한이 제한된 경우에도 이 crate로 폴백합니다. 두 방식은 동일한 공개 타입과 [hio_trait](https://docs.rs/hio_trait) 드라이버 계약을 공유하므로 상위 계층 프로토콜은 실제 백엔드를 인지할 필요가 없습니다.

`epoll`은 일반 파일을 구동할 수 없으므로, 디스크 관련 호출은 필요 시점에 시작되는 공유 디스크 풀 스레드에 위임하고, 완료 이벤트는 깨우기를 통해 이벤트 루프로 돌아옵니다.

## 핵심 특징

- 단일 설명자 이벤트 루프: `epoll_create1`으로 루프를 생성하고, `epoll_pwait2`로 나노초 타임아웃을 설정해 레디를 수집합니다(구버전 커널에서는 밀리초 위로 반올림한 `epoll_wait`로 폴백). 한 라운드에 최대 128개 이벤트, 유휴 회수 후 32개 슬롯을 보존합니다.
- 에지 트리거: 소켓을 수용할 때 `EPOLLIN | EPOLLET | EPOLLRDHUP` 읽기 관심을 한 번 등록하며, 읽기 측 에지는 실제 상태 전환만 보고합니다. `EPOLLET`은 이벤트 비트가 아닌 등록 항목 단위로 적용되므로, 쓰기 관심 `EPOLLOUT` 역시 에지 트리거입니다. 작성자가 처음 블로킹될 때 동일한 등록에 병합되어 상주하며, 이후 쓰기가 `EAGAIN`에 부딪힐 때마다 커널이 새로운 쓰기 가능 에지를 보고합니다. 정상 상태에서의 쓰기 블로킹은 더 이상 `EPOLL_CTL_MOD`를 생성하지 않습니다. 각 소켓은 커널에 등록된 관심 모드를 기록하여 최초 설정 시에만 등록을 변경합니다. 수정 실패 시 캐시된 준비 비트를 초기화하고 오류를 다음 대기 시로 전달하며, 절대 준비 상태로 간주하지 않습니다.
- 읽기 측 레디 캐시 게이팅: 한 번의 읽기가 버퍼 용량보다 짧으면 소켓이 비웠음을 증명하므로 즉시 `RD_READY` / `RD_ASSUMED`를 해제하고, 다음 수신은 `epoll_pwait2`에서 정지합니다. 전체 윈도우를 읽으면 캐시 비트를 유지하고, 엣지 트리거 커널은 동일한 읽기 가능 상태를 반복 보고하지 않으므로 캐시 비트가 다음 수신을 커널로 직접 진입시켜 영구 정지를 방지합니다. 0바이트 결과(원격측 반쪽 닫기)도 캐시 비트를 유지하고, 이후 읽기는 계속 0을 반환합니다. 모듈 문서에 이 "`EAGAIN`까지 비우기 또는 전체 윈도우 유지" 불변식을 명시합니다.
- 준비 캐시 및 세대 검증: 핸들 래퍼는 엔진의 [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) `Sock`을 공유하며 `Rc<SockReady>`를 직접 보유합니다. 핫 패스에서 캐시 비트를 읽어 드라이버 빌 또는 테이블 조회를 피하고, `SockReadyTable`은 각 슬롯의 `ReadyKey` 세대를 검증하여 지연된 커널 이벤트가 이미 해제되었거나 재사용된 슬롯에 영향을 미치지 못하도록 합니다.
- 반쪽 닫기와 만료 오류 격리: `EPOLLRDHUP`을 `RD_EOF`로 기록하며, 이는 원격측이 쓰기 측을 닫았음을 나타내지 쓰기 대기자를 깨우지 않습니다. `WouldBlock`을 만나면 캐시 비트와 만료된 `RD_ERR`를 해제하고, 여전히 존재하는 오류는 다음 `EPOLLERR`에서 보고합니다.
- 신호 미발송: `send` 경로에 일관되게 `MSG_NOSIGNAL`을 붙여 원격측 리셋을 오류로 반환하고 `SIGPIPE`를 발생시키지 않습니다.
- 소켓 바쁜 폴링: `DriverCfg.net_busy_poll_us`가 0이 아닌 경우, 인양 소켓(`sock_from_std_tcp` / `sock_from_std_udp` 포함)에 일괄적으로 `SO_BUSY_POLL`을 설정하고, 호출 스레드가 현재 위치한 코어를 기준으로 `SO_INCOMING_CPU`를 설정하여 네트워크 스택이 해당 소켓의 수신 소프트 인터럽트를 같은 코어에 유지하도록 합니다. 커널이 옵션 중 하나라도 지원하지 않거나 거부하면 기본 인터럽트 경로를 유지하며, 인양은 성공합니다.
- 스레드 간 깨우기: `EpollWake`는 `eventfd`와 공유 `AwakeFlag`로 구성됩니다. 대상 루프가 실행 중이면 플래그만 설정하고, 대상이 곧 수면할 때만 카운터를 작성합니다. 루프 종료 후의 깨우기는 무작업(노옵)입니다.
- 클린 라운드 제로 빌: 신호 방어 상태는 `EpollDriver`에 캐시되며, 감시가 없으면 해당 라운드 전체에서 신호 상태 빌을 건너뜁니다. 4개의 스레드 로컬 지연 해제 큐는 먼저 비어 있는지를 확인하고, 비어 있으면 약한 참조 다운그레이드도 큐 빌도 수행하지 않습니다.
- 세대 슬롯 테이블 재사용: 디렉터리 / 프로세스 / 원시 설명자 감시와 마운트 감시의 슬롯은 [hio_slab](https://docs.rs/hio_slab)의 `GenSlab`으로 관리하며, 인덱스와 세대로 O(1) 위치 파악이 가능하고, 늦게 도착한 커널 이벤트가 해체되거나 재사용된 슬롯에 맞지 못합니다.
- 공유 리스닝 상주 등록: 드라이버 자체의 디렉터리 감시는 하나의 `inotify` 디스크립터를 공유하며, 최초 사용 시 한 번 등록한 후 이후에는 원샷 관심을 재장전만 하고 대기 종료 후 커널 등록을 추가하거나 제거하지 않습니다. 외부 `LinuxDirWatch`는 매 대기 시마다 독립 슬롯으로 자체 디스크립터를 등록하며, 닫히면 디스크립터와 함께 해제되고 병행되는 여러 경로는 각자 waker를 가집니다. 지연 해제 큐는 디스크립터 소유권을 함께 전달하므로, 지연된 언등록이 동일한 번호를 재사용한 새 등록을 잘못 삭제하지 않습니다.
- 공유 기반 재사용: [hio_posix](https://docs.rs/hio_posix)는 파일 스레드 풀과 소켓 보조를 제공하고, [hio_linux_sys](https://docs.rs/hio_linux_sys)는 토폴로지, 시계, 신호 엔진, 일괄 디렉터리 스캔, 프로세스 파생, 공유 메모리, 파일 감시 및 원시 설명자 폴링을 제공하여, 두 Linux 백엔드가 동일한 구현을 공유합니다.
- 커널 내 제로 카피: `fs`와 `tcp`를 동시에 활성화하면 `SendFileHost`를 구현하여 `libc::sendfile`로 파일 구간을 스트리밍 소켓에 전송합니다. 한 번의 전송 상한은 해당 후크의 `TRANSFER_MAX`(1 MiB)로 정해집니다. 각 블록 호출 전 캐시의 쓰기 가능 비트를 확인하고 준비되지 않았을 때만 블로킹하며, 전송 버퍼가 가득 차면 다음 쓰기 준비 시에 전송을 이어서 진행합니다.
- 동기 파괴: `EpollSock`의 `Drop`은 호출 스레드에서 취소 안전하게 관심을 해지하고 슬롯을 반환하며 설명자를 닫고 정지한 태스크를 깨웁니다. `EpollFile`은 `Rc<OwnedFd>`로 설명자를 공유하고, 진행 중인 각 연산은 각자 클론을 보유하며 마지막 보유자가 닫습니다. 상층은 기본 `sock_drop` / `file_drop`으로 핸들을 직접 폐기하고, 해제는 태스크를 분배하지 않습니다.
- 직교적 기능 분할: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch`를 각각 게이트로 제어하고 필요에 따라 해당 프리미티브를 도입하며, Linux가 아닌 대상에서도 컴파일할 수 있습니다.

## 기능 게이팅

- 기본 비활성화 기능: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net`(`hio_posix/net`, `hio_reactor/net`, `hio_buf` 동시 활성화 포함): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, 소켓 준비 상태 및 `NetDriver` / `NetStdDriver`
- `tcp`(`net`, `hio_posix/tcp`, `hio_reactor/tcp` 동시 활성화 포함): `TcpDriver` 구현, 벡터 송수신, 적응형 크기 클래스별 블록 임대를 통한 관리형 수신 패킷 처리
- `udp`(`net`, `hio_posix/udp`, `hio_reactor/udp` 동시 활성화 포함): `UdpDriver` 구현, 일괄 송수신, ECN 송수신 및 분할 전송
- `uds`(`net`, `hio_posix/uds`, `hio_reactor/uds` 동시 활성화 포함): `UdsDriver` 구현, 경로 및 추상 네임스페이스 소켓
- `fs`(`hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` 동시 활성화 포함): `EpollFile`, `FsDriver`, `FsExtDriver` 및 [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs) 엔진 공유
- `ktls`(`hio_linux_sys/ktls` 동시 활성화 포함): `tcp`와 함께 활성화 시 `EpollSock`이 `AsKtlsFd`를 구현하고, `ktls_supported`가 탐지 결과를 보고하며, `install_ktls`는 `install_ktls_stream`을 통해 송수신 키를 설치합니다.
- `signal`(`hio_posix/signal`, `hio_linux_sys/signal` 동시 활성화 포함): `SignalDriver`, 신호 핸들은 hio_linux_sys의 `LinuxSignal`입니다.
- `shm`(`hio_linux_sys/shm` 동시 활성화 포함): `ShmDriver` 및 `EpollShm`
- `proc`(`hio_linux_sys/proc` 동시 활성화 포함): `ProcSpawnDriver`, `proc_spawn` 및 `proc_kill`
- `tty`(`hio_posix/tty` 동시 활성화 포함): `TtyDriver` 및 `EpollRawGuard`
- `watch`(`hio_linux_sys/watch` 동시 활성화 포함): `WatchDriver`, 디렉터리 감시, 프로세스 종료 대기, 원시 디스크립터 대기 및 마운트 테이블 감시 `EpollMountWatch`

`fs`와 `tcp`를 동시에 활성화하면 `EpollDriver`가 추가로 `SendFileHost`와 `SendFileDriver`를 구현합니다.

## 파일 레이아웃

- `src/lib.rs`: 모듈 구성, 기능 게이팅 및 crate 루트 공개 내보내기.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` 이벤트 루프, 공유 준비 상태 `ReactorInner`, 보조 드레인 및 `hio_slab::DeferQueue` 지연 큐(쓰기 이벤트 관심 변경, 소켓/리스너 해제).
- `src/wake.rs`: `eventfd`와 `AwakeFlag`로 구성된 `EpollWake`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` 구현, `NetDriver` / `NetStdDriver`의 공유 엔진 전환, 및 읽기 측 레디 캐시 게이팅(`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` 전환 및 `StreamVecHost`의 `MSG_NOSIGNAL` 스캐터 전송.
- `src/udp.rs`: `UdpDriver` 전환 및 `UdpBatchHost`의 패킷 단위 폴백.
- `src/uds.rs`: `UdsDriver` 전환; 경로와 추상 네임스페이스는 공유 엔진이 인코딩합니다.
- `src/fs.rs`: 불투명 `EpollFile` 핸들, `FsBlockHost` 바인딩 및 `FsDriver` 전환; 일반 연산은 `hio_fsblock::op`이 제공합니다.
- `src/fs_ext.rs`: `FsExtDriver`, 분산-집합 읽기/쓰기, 구간 잠금, 링크 및 타임스탬프.
- `src/fs_bulk.rs`: hio_linux_sys의 일괄 디렉터리 스캔과 볼륨 정보 조회를 디스크 풀에 위임합니다.
- `src/signal.rs`: `SignalDriver`, hio_linux_sys의 프로세스 수준 신호 등록부에 연결합니다.
- `src/watch.rs`: `WatchDriver` 및 `GenSlab` 기반 토큰 슬롯 테이블; 디렉터리, 프로세스 종료 및 원시 설명자 대기.
- `src/mount.rs`: 마운트 테이블 리스너 `EpollMountWatch` 및 `GenSlab` 기반 마운트 슬롯 테이블; 동일 리스너에서 다중 대기 항목 각각에 `hio_slab::wait::WaitSet` 1개씩 등록되며, 취소 시에는 해당 항목만 제거되고, 이벤트가 도달하면 모든 생존 대기 항목을 깨운다.
- `src/proc.rs`: `ProcSpawnDriver`, hio_linux_sys의 프로세스 파생 구현에 바인딩합니다.
- `src/shm.rs`: `ShmDriver` 및 `EpollShm`.
- `src/splice.rs`: `SendFileHost` 구현, 한 번의 상한 1 MiB 및 단일 `libc::sendfile` 호출; `SendFileDriver`는 공유 골격 `send_file_range`로 전달하며, 재시도 및 백오프는 hio_reactor에서 처리합니다.
- `src/net_ext.rs`: `NetExtDriver`의 소켓 튜닝과 네이티브 핸들 내보내기.
- `src/uds_pass.rs`: 다중 설명자 전달, `MAX_PASS_FD` 및 송수신 보조는 공유 엔진에서 제공합니다.
- `src/tty.rs`: 터미널 원시 모드와 크기 읽기/쓰기.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` 및 `epoll.rs`가 준비 상태 게이팅, 슬롯 테이블 및 지연 큐를 다루며, 통합 테스트는 `tests/` 루트 디렉터리에 있습니다.
- 토폴로지와 시계는 hio_linux_sys에서 제공하며, 이 crate에서는 재내보내기를 하지 않습니다.

## 사용 및 인터페이스

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // 다른 스레드에서 EpollWake를 클론한 후 wake를 호출할 수 있습니다.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### 기본 드라이버 및 스레드 간 깨우기

- `EpollPlatform`은 `Platform`을 구현합니다: `probe_topo`는 hio_linux_sys의 `LinuxTopo`를 반환하고, `new_driver`는 현재 스레드에 바인딩된 `Rc<EpollDriver>`와 스레드 간 클론 가능한 `EpollWake`를 생성합니다. `EpollDriver::new`는 프라이빗이며, 생성은 이 입구를 통해서만 수행됩니다.
- `EpollDriver`는 `IoDriver`을 구현합니다: `flush_submit`(레디 모델에는 제출 큐가 없어 이번 라운드에 잠정 저장된 신호 전달 수를 반환), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle`(`epoll` 설명자 반환) 및 `local_wake`.
- `EpollDriver::cfg()`가 적용 중인 `DriverCfg`를 반환: 생성 전에 파라미터를 검증하고, `SqPoll`·`IoPoll`·`napi`를 인터럽트 대기 방식으로 정규화하며, 소켓 비번 폴링 예산과 `setup_tier`는 그대로 유지; `register_aux_drain`은 약참조 보조 드레인 훅을 등록; `fs`를 활성화하면 `fs_pool_started`와 `fs_pool`이 각각 해당 루프의 디스크 풀을 보고하고 시작.
- `EpollWake`는 `RemoteWake`를 구현하며, `wake`는 임의의 스레드에서 호출할 수 있습니다. 핸들은 `new_driver`에서 생성되고, 클론은 동일한 `eventfd`를 공유합니다. 루프 종료 후 호출은 무작업(노옵)이 됩니다.
- `hio_posix::aux::AuxDrain::drain`은 이번 라운드에 처리한 항목 수를 반환합니다. `submit_wait`는 수면 전과 반환 후 각각 한 번씩 등록된 출처를 드레인하며, 핵심 스레드가 푸시한 항목은 타이머를 대기하지 않아도 됩니다.

### 토폴로지와 시계

- hio_linux_sys의 `LinuxTopo`는 `Topology`를 구현하여, 사용이 허용된 로직 CPU를 읽으며 `pin_current`, `pin_verify` 코어 바인딩을 제공합니다.
- hio_linux_sys의 `LinuxClock`은 `Clock`을 구현하며, `now_ns`는 모노토닉 시계를 읽습니다. `mono_now_ns`는 동일한 시계의 나노초 타임스탬프를 반환합니다.
- `platform::IS_NATIVE`는 현재 빌드가 Linux 플랫폼 대상인지 명시합니다.

### 소켓 및 버퍼

`net` 기능 활성화가 필요합니다.

- `UnboundSock`는 아직 특정 루프에 속하지 않은 설명자를 래핑하며, `AsRawFd`와 `AsFd`를 구현하고, `domain`, `sock_type`으로 프로토콜 패밀리와 타입을 조회할 수 있으며, 값 기반 전송으로 대상 코어로 이동합니다.
- `EpollSock`는 루프에 인양된 소켓으로, `raw_fd`, `domain`, `sock_type` 및 `AsRawFd`를 제공합니다. 이 타입은 스레드 간 이동이 불가능하며, 폐기 후 `raw_fd`는 `-1`을 반환합니다.
- `EpollBufPool`과 `EpollManagedBuf`는 [hio_buf](https://docs.rs/hio_buf)의 `ManagedBufPool`과 `ManagedBuf` 타입 별칭으로, 다른 백엔드와 동일한 구현을 공유합니다.
- `EpollDriver`는 `NetDriver`를 구현합니다: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` 및 기본 `sock_drop`. 추가로 `NetStdDriver`를 구현하여 `sock_from_std_tcp`와 `sock_from_std_udp`를 제공합니다.
- 신규 설명자는 일괄 비블로킹과 `FD_CLOEXEC`로 설정하고, `SockCfg`에 따라 주소 재사용, 송수신 버퍼, `IPV6_V6ONLY` 등 옵션을 적용합니다.

### TCP 및 파일 전송

`tcp` 기능 활성화가 필요합니다.

- `EpollDriver`는 `TcpDriver`를 구현합니다: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` 및 `tcp_shutdown`.
- `tcp_connect_with`는 먼저 일반 연결을 완료한 후 첫 패킷을 전송합니다. 비동기 연결은 가쓰 레디를 신호로 삼고, `SO_ERROR`로 성공과 거부를 구분합니다.
- `tcp_recv_managed`는 커널이 전달한 읽기 레디만 수용하며, 소켓당 3비트 적응형 크기 클래스(K1/K2/K4/K16/K64, 초기 K4)로 풀 블록을 임대합니다. 블록 용량을 가득 읽으면 한 단계 상향, 연속 단편 읽기 시 한 단계 하향, `EAGAIN`은 등급 유지. 핫패스에서는 더 이상 `FIONREAD`를 호출하지 않고, `MSG_PEEK`로 오래된 엣지를 재확인할 필요도 없습니다. `FIONREAD`는 `NetExtDriver::sock_fionread` 공개 기능 조회 인터페이스로만 유지합니다.
- 벡터 수신은 `readv`를 사용하고, 벡터 전송은 `MSG_NOSIGNAL`이 포함된 `sendmsg`를 사용합니다. 16개 이하 `iovec`는 스택에 배치하고, 초과 시 힙으로 이동하며 `UIO_MAXIOV`로 제한됩니다. `tcp_send_zc`는 `epoll`에 제로 카피 경로가 없어 `tcp_send`와 동일합니다.
- `fs`와 `tcp`를 동시에 활성화할 때, `SendFileDriver::send_file_raw`는 파일 구간을 공유 스켈레톤인 `send_file_range`에 위임하며, 검증·쓰기 가능 비트 회피·오류 분류는 모두 hio_reactor에서 처리하고, 이 crate에서는 `sendfile`을 한 번만 호출합니다. 길이가 0인 경우 클리핑 전에 `Ok(0)`을 반환하며, `sendfile`은 이를 파일 끝까지 전송으로 해석합니다. 길이는 `i64`로 표현 가능한 구간으로 절단되고, 오프셋 초과 오류는 길이가 0보다 클 때만 발생합니다.
- `ktls`를 활성화하면 `EpollSock`의 `AsKtlsFd` 구현이 `ktls_supported`로 `probe_kernel_tls`의 캐시 결과를 보고하고, `install_ktls`가 `install_ktls_stream`을 통해 비스트림 핸들을 거부한 뒤 송수신 키를 설치; `EpollDriver`의 기능 비트 `ktls`는 `all(tcp, ktls)`와 같으며, 비활성 시 false.

### UDP 전송

`udp` 기능 활성화가 필요합니다.

- `EpollDriver`는 `UdpDriver`를 구현합니다. 동기 구성: `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; 비동기 송수신: `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; 논블로킹 고속 경로: `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- 한 배치의 상한은 배치 용량에 의해 결정됩니다. 배치 송수신 시 우선 `recvmmsg`·`sendmmsg` 한 번으로 전체 배치를 처리하며, 커널이 미구현인 경우 패킷별 `recvmsg`·`sendmsg`로 폴백합니다.
- `set_gro`는 `UDP_GRO`를 설정합니다. `gso_max_seg`는 한 번의 시험 설정으로 `UDP_SEGMENT` 지원을 탐지하고, 주소족에 따라 페이로드 상한을 반환합니다(IPv4 65507, IPv6 65487). 탐지 실패 또는 리셋 실패 시 1을 반환합니다. `udp_send_gso`는 분할된 세그먼트를 `UDP_SEGMENT`가 포함된 `sendmsg` 한 번에 병합하며, 세그먼트 수는 분할 용량에 의해 제한됩니다.
- 연결된 소켓의 대상 주소는 인양과 `udp_connect`가 캐시한 원격측으로 검증하고, 일괄 전송 시 매 배치마다 `getpeername`을 호출하지 않습니다. 대상 주소가 일치하지 않으면 여전히 `EISCONN`으로 거부합니다.

### Unix 도메인 소켓

`uds` 기능 활성화가 필요합니다.

- `EpollDriver`는 `UdsDriver`를 구현합니다: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` 및 `uds_shutdown`. 파일시스템 경로와 첫 바이트가 NUL인 추상 이름을 지원합니다.
- `uds_bind`가 `EADDRINUSE`를 만나면 먼저 경로를 탐지합니다. 소켓 파일이 여전히 존재하고 연결을 거부하는 잔류 항목만이 삭제 후 재시도되며, 활성 리스너와 일반 파일은 그대로 유지됩니다.

### 파일 조작

`fs` 기능 활성화가 필요합니다.

- `EpollFile`은 `raw_fd`, `AsRawFd` 및 `Debug`를 제공합니다. 폐기 후 `raw_fd`는 `-1`을 반환합니다.
- `EpollDriver`는 `FsDriver`를 구현합니다: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, 기본 `file_drop`, 및 `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open`은 `O_DIRECT`와 캐시 폐기 힌트를 지원합니다. 지정된 읽기/쓰기는 `pread`/`pwrite`를 사용하여 공유 파일 커서를 이동하지 않으며, `file_sync`의 `SyncMode::Data`와 `Barrier`는 `fdatasync`를, `Full`은 `fsync`를 따릅니다.
- `EpollDriver`는 `FsExtDriver`를 구현합니다: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` 및 `fs_set_time`.

### 신호

`signal` 기능 활성화가 필요합니다.

- `EpollDriver`는 `SignalDriver`를 구현하며, `Cap::signal`은 `POSIX_SUPPORTED`이고, `signal_open`, `signal_next` 및 `signal_close`를 제공합니다. 신호 핸들은 `hio_linux_sys::signal::LinuxSignal`이며, `io_uring` 백엔드와 동일한 프로세스 수준 신호 등록 및 처리기를 공유합니다.
- 방어 상태는 드라이버에 캐시되며, `signal_open`은 참으로 설정하고, `signal_close`와 루프 종료 시 실제 상태로 갱신합니다. 감시가 없는 라운드는 신호 상태 빌을 수행하지 않습니다.

### 크로스플랫폼 빌드

비 Linux 대상에서 crate 본문은 빈 상태이며, 드라이버, 네트워크, 파일 및 신호 타입이 존재하지 않습니다. 상층 워크스페이스는 이에 따라 macOS, Windows 등 환경에서 크로스플랫폼 컴파일과 체크를 완료할 수 있습니다.
