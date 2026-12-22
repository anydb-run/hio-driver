# hio_posix

hio 런타임의 POSIX 공용 기반. Linux와 macOS 백엔드가 공유하는 범용 Unix 기능을 포함한다: 시스템 콜 재시도, 소켓 주소 및 옵션, Unix 도메인 소켓, 파일 시스템 호출, 시그널 매핑. Linux 전용 토폴로지 탐지, 시그널 엔진, 배치 디렉터리 스캔, 프로세스 파생 및 파일 감시는 [hio_linux_sys](https://docs.rs/hio_linux_sys)에서 제공하며, 공유 메모리 매핑과 자식 프로세스 환경 인코딩의 이식 가능한 부분은 이 모듈에 두고, 블로킹 파일 풀과 범용 파일 계약은 [hio_fsblock](https://docs.rs/hio_fsblock)에서 제공한다.

두 시스템 백엔드의 리디 루프는 다르지만, 저레벨 시스템 콜은 거의 동일하다. 이 코드들을 한 곳에 모아 백엔드는 각자의 완료 메커니즘만 유지하고, 커널 적응의 차이는 `cfg` 분기로 집중 표현한다.

## 핵심 특징

- 소켓 주소를 한 번에 인코딩: `SockAddrBuf`는 Linux의 고정 길이 주소와 Darwin의 `sin_len` 접두사를 동시에 지원하여, bind, connect, accept 및 이름 조회에 공용으로 사용한다.
- 중복 Unix 도메인 소켓 인스턴스 제거: `SockAddrUn`, `bind_fd`, `reclaim_stale`이 파일 경로, Linux 추상 네임스페이스 및 잔류 소켓 탐지를 통합 처리합니다.
- 통합 시그널 매핑: POSIX 시그널 번호와 `SignalKind` 간 변환은 한 곳만 유지한다. Linux의 `sigaction` 핸들러, 웨이크업 디스크립터 슬롯 및 프로세스 레벨 레지스트리는 hio_linux_sys가 담당하며, macOS `kqueue`는 자체 설치 및 전달 메커니즘을 유지한다.
- 이식 가능한 공유 메모리: `PosixShm`이 `MAP_SHARED` 매핑, 백업 객체 길이 검증, 디스크립터 인수 및 방출을 통합하고, 생성 방식은 각 백엔드가 제공한다.
- 자식 프로세스 기반: `encode_env_pair` / `build_envp`가 fork 또는 `posix_spawn` 전에 환경 인코딩을 완료하고, `proc_kill`이 표준 시그널 전달을 통합한다.
- 약한 훅 등록표: `AuxList`는 [hio_slab](https://docs.rs/hio_slab)의 `WeakHookList`로 약한 훅을 저장하며, 매 라운드마다 생존 훅을 `Rc`로 승격하여 호출자에게 전달합니다. 콜백은 빌로우가 종료된 후 실행되며 재진입 루프를 지원합니다. 종료된 훅은 동일한 비우기 작업과 함께 제거됩니다.

## 피처 게이트

- 기본 빈 기능: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, 정수 소켓 옵션, `configure_fd`, `apply_sock_cfg`, `iov_dst`; `net_ext`의 keepalive, linger, 브로드캐스트, TTL, 멀티캐스트, `sock_fionread`, 배치 상한 및 보조 데이터 지원
- `tcp`(`net` 포함 활성화): `connect_in_progress` / `take_sock_error`(`uds`와 공유)
- `udp`(`net` 포함 활성화): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux에는 추가로 `UdpAux`, `set_gro` 및 `GSO_OFF` / `GSO_STUCK` 상태
- `uds`(`net` 포함 활성화): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `uds_pass`의 `CmsgPassBuf`(`MAX_PASS_FD` 상한은 `hio_trait` 계약에 정의됨) 및 `SCM_RIGHTS` 제어 메시지 인코딩/디코딩·검증 지원; `extract_pass_fd_into`는 임시 `Vec` 없이 호출자의 디스크립터 목록에 직접 추가
- `fs`: POSIX 열기/동기화/사전할당/권고/범위락/링크 지원
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

비 Unix 타깃은 어떤 모듈도 컴파일하지 않으며, crate는 정상적으로 빌드되어 워크스페이스 전체 슬라이스 검사가 용이하다.

## 파일 레이아웃

- `src/lib.rs`: 모듈 조직 및 피처 게이트.
- `src/err.rs`: 오류 캡처, 시그널 인터러프트 재시도 및 무효 파라미터 구성.
- `src/aux.rs`: 보조 완료 훅 레지스트리 `AuxList`(내부에 `hio_slab::WeakHookList` 사용) 및 웨이크업 리스트 수거.
- `src/guard.rs`: 원시 디스크립터 유틸리티 `check_raw_fd` 및 `set_cloexec`.
- `src/net.rs`: 소켓 주소, 이름 조회, 정수 옵션, 구성 적용 및 송수신 크기 등급.
- `src/net_ext.rs`: keepalive, linger, 브로드캐스트, TTL, 멀티캐스트, `sock_fionread`, 배치 상한 및 보조 데이터 디코딩.
- `src/udp.rs`: Linux 데이터그램의 GSO/GRO 탐지 상태 `UdpAux` 및 `set_gro`.
- `src/uds.rs`: Unix 도메인 소켓 주소, 열기, 바인딩 및 잔여 파일 수거.
- `src/uds_pass.rs`: `SCM_RIGHTS` 디스크립터 전달, `CmsgPassBuf` 제어 버퍼, 검증 및 제어 메시지 인코딩/디코딩 지원.
- `src/fs.rs`: POSIX 파일 및 디렉터리 시스템 콜 유틸리티.
- `src/signal.rs`: POSIX 시그널 번호와 시그널 종류 매핑. 각 백엔드와 hio_linux_sys에서 공유 사용.
- `src/shm.rs`: `MAP_SHARED` 매핑 및 공유 메모리 디스크립터 인수.
- `src/proc.rs`: 자식 프로세스 환경 인코딩 및 시그널 전달.
- `src/tty.rs`: 터미널 정보 조회 및 원시 모드 가드.

## 사용 및 인터페이스

다음 예제는 `net` 피처를 활성화해야 한다:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // IPv4와 IPv6 주소를 한 번에 인코딩하여, bind, connect, accept가 동일한 버퍼를 공유.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // 시스템 콜이 시그널로 인터럽트되면 재시도하고, 기타 오류는 그대로 반환.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // 폐쇄된 디스크립터를 거부하여 -1을 커널에 넘기는 것을 방지.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### 소켓 주소

`SockAddrBuf`는 Linux의 고정 길이 주소와 Darwin의 `sin_len` 접두사를 모두 수용합니다. `from_addr`, `as_ptr`, `addr_len`, `to_addr`가 bind, connect, accept 및 이름 조회를 커버합니다. 주소 저장은 필요 시 초기화: `from_addr`은 활성 변형만 쓰고, `to_addr`은 길이에 따라 이미 쓴 접두사만 읽으며, 전송 경로에서 더 이상 저장 끝부분을 비우지 않습니다.

### 소켓 튜닝

`net` 모듈은 주소 인코딩 및 정수 옵션의 기본 함수를 제공합니다. `net_ext`는 이를 기반으로 keepalive, linger, 브로드캐스트, TTL, IPv4 멀티캐스트, `sock_fionread`, `sock_peer`를 구현합니다. `apply_sock_cfg`는 `SockCfg`를 디스크립터에 적용하고, `connect_in_progress`와 `take_sock_error`는 비동기 연결을 처리합니다. `udp`를 활성화하면 `set_sock_tos` / `set_sock_ttl`이 추가되며, 주소 패밀리별 IPv4 또는 IPv6 필드를 작성합니다.

### 데이터그램 오프로드

`UdpAux`는 각 Linux 데이터그램 소켓의 `UDP_SEGMENT` 탐지 상태를 캐시합니다: `GSO_OFF`는 커널이 거부하거나 비활성화됨을, `GSO_STUCK`은 중립 리셋 실패로 커널이 이후 탐지 세그먼트 길이에 따라 분할함을 의미합니다. 두 상태 모두 비활성으로 간주하며, `gso_max_seg`는 각각 1과 `GSO_PROBE_SEG`를 반환합니다. `set_gro`는 수신 측 병합을 온/오프하고, 커널이 해당 옵션을 구현하지 않으면 기존 동작을 유지합니다.

### 시스템 콜 재시도

`retry_eintr`은 `EINTR` 반환 시 클로저를 재실행하고, `retry_eintr_size`는 `isize`를 반환하는 시스템 콜을 처리한다. 기타 오류는 즉시 `IoError`로 반환되며, `interrupted`와 `would_block`은 재시도와 리디 상태를 구별하는 데 사용된다.

### 디스크립터 유틸리티

`check_raw_fd`는 커널에 전달 전에 폐쇄된 디스크립터를 거부하고, `set_cloexec`는 디스크립터를 close-on-exec으로 마킹한다.

### 디스크립터 전달

`uds_pass` 모듈은 `SCM_RIGHTS` 디스크립터 전달을 캡슐화합니다: `CmsgPassBuf`는 워드 정렬 제어 버퍼를 제공하며, 단일 메시지는 계약의 `MAX_PASS_FD`까지의 디스크립터를 전달할 수 있습니다. `validate_send_pass`와 `validate_recv_pass`는 시스템 콜 진입 전 페이로드 길이, 핸들 목록, 수신 용량을 검증합니다. `fill_pass_cmsg`는 `SCM_RIGHTS` 메시지를 `CmsgPassBuf`에 작성하며 2차 경계 검사를 하지 않고, `extract_pass_fd_li`는 디스크립터를 추출하고 비-Linux 플랫폼에서 `FD_CLOEXEC`을 설정합니다. `MSG_CTRUNC` 단축 또는 비동기 취소(`close_pass_fd_li`) 시 O(1) 공간, 제로 힙 할당으로 설치된 디스크립터를 닫습니다.

### 약한 훅 레지스트리

`AuxList`는 `Weak<dyn AuxDrain>`으로 비우기 후크를 등록하며, `register`로 추가하고, `take_live`로 활성 후크를 업그레이드하며, `give_back`으로 반환하고, `reclaim_idle`로 용량에 따라 이미 소멸된 항목을 제거하며, `has_idle_capacity`로 이벤트 루프가 비우기 필요 여부를 판단하게 하고, `wake_li`로 빌림이 끝난 후 콜백을 실행합니다.
