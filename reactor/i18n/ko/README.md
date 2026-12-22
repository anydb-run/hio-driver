# hio_reactor

hio의 준비형 백엔드가 공유하는 소켓 엔진으로, Linux `epoll`과 macOS `kqueue`를 재사용합니다: 단일 코어 준비 캐시, 세대별 준비 테이블, 스트림/데이터그램/Unix 도메인의 모든 작업, 그리고 호스팅 버퍼 풀의 반환 훅.

두 백엔드의 준비 대기, `EAGAIN` 재시도, 대량 메타데이터 디코딩 및 버퍼 임대 로직은 완전히 동일하며, 차이점은 등록 호출과 소수의 정책 상수에만 있습니다. 엔진을 한곳에 집중하면 백엔드는 이벤트 루프, 공개 핸들 유형, 플랫폼 시스템 호출만 유지합니다.

## 핵심 특징

- 단일 코어 준비 캐시: 각 소켓은 자체 캐시의 준비 비트와 웨이크업을 내장하며, 핫패스는 핸들을 직접 읽어 드라이버를 빌리거나 테이블을 조회하지 않습니다. 루프는 약한 슬롯만 유지하여 커널 이벤트를 핸들로 복원합니다.
- 분할 세대별 준비 테이블: 슬롯은 `READY_PER_SEG` 단위로 분할되어 할당되며, 세대가 증가하다가 회차(wrap)됩니다. 이를 통해 오래된 이벤트가 재사용된 슬롯에 매칭되는 것을 방지합니다. 끝부분의 유휴 세그먼트는 회수 라운드에서 잘리고, 중간 빈 세그먼트는 제자리에서 재사용되며, 활성 루프는 회수 타이머에 의해 깨워지지 않습니다.
- 정적 단일화(monomorphization) 연결: `ReactorHost`는 등록, 쓰기 준비 방어, 회수 훅 및 플랫폼 정책만 기술합니다. `Sock<H>`, `SockReadyTable` 등 공유 유형은 컴파일 시점에 각 백엔드에 대해 단일화되며, 동적 분배가 없습니다.
- 통합 프로토콜 구현: 스트림, 데이터그램, Unix 도메인, 확장 옵션 및 `SCM_RIGHTS` 디스크립터 전달은 모두 한 번만 작성합니다. 백엔드는 `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` 매크로를 참조하기만 하면 되며, 계약 포워딩은 컴파일 시점에 생성됩니다.
- 플랫폼 차이 응집: Linux의 필요 시 쓰기 준비, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC`와 Darwin의 상주 이중 필터, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev`는 모두 `ReactorHost` 상수와 `UdpBatchHost` / `StreamVecHost` / `SendFileHost` 훅으로 수렴됩니다. `SendFileHost`는 단일 호출 상한과 커널 호출 1회만 선언합니다.
- 호스팅 버퍼는 소속 코어에 잔류: 버퍼 풀은 약한 회수 훅(`hio_slab::WeakHookList`)만 등록하며, 실제 블록은 여전히 풀이 소유하고 이를 생성한 코어에서 회수됩니다. 유휴 연결은 읽기 버퍼를 차지하지 않습니다.
- 연결된 데이터그램: `udp_send_connected` / `try_send_connected`는 목적지 주소를 생략하고 `send`를 직접 호출하여 연결된 소켓에서 `EISCONN`을 방지합니다.
- 피어 캐시: 인수(adoptive)와 `udp_connect`가 연결된 데이터그램 소켓의 피어를 기록하며, 전송 시 이를 목적지 주소 검증에 사용하므로 매번 `getpeername`을 호출하지 않습니다. 연결 실패 시 커널을 다시 읽어 캐시가 실제 상태만을 반영하도록 합니다.
- 데이터그램 튜닝 집중 관리: `SockReady`는 Linux `UdpAux`의 GSO 탐지 상태를 저장합니다. `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` 및 `dont_frag_ok`는 `hio_posix::udp`와 `hio_posix::net`으로 전달되며, 두 백엔드는 동일한 소켓에 대해 일관된 결론을 도출합니다.
- 투기적 읽기 패스: 호스팅 수신 패킷은 캐시된 커널 읽기 준비가 여전히 유효할 때 먼저 읽기를 시도한 후 대기합니다. 읽기 창 전체를 채우고 남은 데이터는 다음 커널 이벤트를 기다릴 필요가 없습니다. 거부된 관심 변경은 여전히 먼저 오류를 보고합니다.

## 기능 게이트

- 기본 비어 있음: `ReactorInner`(네트워크 부분을 포함하지 않을 때 비어 있는 상태)
- `net`(`hio_posix/net`, `hio_buf`, `hio_slab`, `libc` 동시 활성화 포함): `ReactorHost`, `Sock`, `UnboundSock`, 준비 테이블, 스트림 송수신 및 확장 옵션
- `tcp`(`net`, `hio_posix/tcp`, `hio_posix/fs` 동시 활성화 포함): TCP 바인딩/리스닝/연결, 호스팅 수신, 해시 송수신, `StreamVecHost` 및 파일 전송 스켈레톤 `send_file_range`
- `udp`(`net`, `hio_posix/udp` 동시 활성화 포함): 데이터그램 송수신, 대량 윈도우, ECN, GSO(Linux; macOS는 동등한 노오프), `UdpBatchHost`
- `uds`(`net`, `hio_posix/uds` 동시 활성화 포함): Unix 도메인 바인딩/연결/리스닝 및 `SCM_RIGHTS` 디스크립터 전달

비 Unix 대상은 어떤 모듈도 컴파일하지 않으며, 크레이트는 여전히 정상적으로 빌드되어 전체 워크스페이스 슬라이스 검사가 가능합니다.

## 파일 레이아웃

- `src/lib.rs`: 모듈 구성 및 플랫폼 게이트.
- `src/host.rs`: `ReactorHost` 계약 및 `ReactorInner` 공유 상태.
- `src/ready.rs`: `SockReady` 캐시(Linux GSO 탐지 상태 및 데이터그램 피어 캐시 포함), `ReadyEvent` 디코딩 및 `SockReadyTable` 세대별 테이블.
- `src/net.rs`: `Sock`, `UnboundSock`, 소켓 열기/인수/닫기, 준비 대기 및 호스팅 버퍼 풀, 피어 캐시 접근.
- `src/op.rs`: 모든 소켓 작업이 공유하는 준비 재시도 루프(준비 비트 → 시스템 호출 → `EINTR` 재시도 / `EAGAIN` 대기).
- `src/send_file.rs`: `SendFileHost` 훅 및 `send_file_range`. 파일 구간 검증, 쓰기 가능 비트 백오프, 짧은 전송 누적, 파일 끝 판단 및 오류 분류가 모두 이 한곳에 집중되어 있습니다.
- `src/tcp.rs`: 스트림 작업 및 `StreamVecHost` 해시 전송 훅.
- `src/udp.rs`: 데이터그램 대량 테이블, ECN 디코딩, GSO 윈도우, 연결된 전송 및 `UdpBatchHost` 훅.
- `src/uds.rs`: Unix 도메인 스트림 작업.
- `src/net_ext.rs`: 확장 소켓 옵션, 비소비형 스니핑 및 해시 데이터그램.
- `src/uds_pass.rs`: `SCM_RIGHTS` 디스크립터 전달.
- `tests/unit/ready.rs`: 준비 캐시 및 세대별 슬롯 테이블의 단위 테스트; `tests/ready.rs`, `tests/udp.rs` 및 `tests/tcp_vec.rs`는 공개 경로를 커버합니다.

## 사용 및 인터페이스

다음 예제는 `net` 기능이 활성화되어야 합니다:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // 루프에 아직 소속되지 않은 소켓을 열어, 스레드 간 이동 후 대상 코어에서 채택한다.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### 소켓 핸들

`UnboundSock`은 아직 등록되지 않은 디스크립터를 나타내며 스레드 간 이동이 가능하다. `sock_adopt`은 대상 코어에서 채택하고, `sock_from_std_tcp`와 `sock_from_std_udp`는 표준 라이브러리 핸들을 인수한다. `Sock<H>`는 단 하나의 코어에만 속하며, `ready`는 자체 내장 레디 캐시를 반환하고, `belongs_to`는 소속 여부를 검증한다.

### 레디 테이블

`SockReadyTable`은 세그먼트 슬롯과 코드로 핸들을 저장하며, `ReadyKey`는 커널 이벤트 키를 인코딩한다. `SockReady`는 읽기/쓰기 레디, EOF, 에러 비트를 캐시하고, 핫패스에서는 핸들을 직접 읽어 드라이버를 빌로우하지 않는다.

### 파일 전송

`tcp` 기능 활성화가 필요하다. `send_file_range`는 파일 범위를 스트리밍 소켓으로 전송하며, 블록당 커널 호출 한 번, 페이로드가 사용자 공간으로 경유하지 않는다:

- 핸들 소속 및 폐기 검사는 모든 대기보다 먼저 수행된다: 핸들이 이 루프에 속하지 않거나 디스크립터가 이미 폐기된 경우 즉시 오류를 반환한다.
- 스트리밍 소켓만 허용하며, 데이터그램 핸들은 `InvalidInput`을 반환한다.
- 길이가 0인 경우 클램프 이전에 `Ok(0)`을 반환한다: `sendfile`은 길이가 0인 것을 파일 끝까지 전송으로 해석하므로 커널에 위임할 수 없으며, 따라서 오프셋이 범위를 벗어나더라도 길이가 0이면 오류를 내지 않는다.
- 길이는 커널의 signed 오프셋이 표현 가능한 잔여 범위로 클램프하며, 오프셋이 해당 범위를 벗어나면 오류를 내고, 클램프 후 0이 되면 역시 `Ok(0)`을 반환한다.
- 매 라운드에서 먼저 캐시의 쓰기 가능 비트를 확인하고, 준비되지 않은 경우에만 쓰기 레디를 대기한다. 허위 깨우기는 실패가 예정된 커널 호출을 유발하지 않는다.
- 각 블록은 `off + 전송된량`에서부터 계산하며, 길이는 `SendFileHost::TRANSFER_MAX`를 초과하지 않는다. 매 라운드 대기 후 대상 디스크립터를 재해석하여, 폐기된 핸들이 구식 디스크립터를 커널에 넘기지 않는다.
- 먼저 현재 스텝의 진전량을 누적한 뒤 파일 끝 여부를 판정한다: 호출은 성공했으나 진전량이 0인 경우, 전송된 양으로 종료한다.
- `EINTR`은 즉시 재시도하고, `WouldBlock`은 쓰기 가능 비트를 클리어한 뒤 다음 라운드로 정지하며, 그 밖의 오류는 상위로 전파한다.
- 백엔드는 `SendFileHost::TRANSFER_MAX`와 `send_file_step`만 제공한다: 전자는 단일 블록 상한이고, 후자는 커널 호출 결과와 진전된 바이트 수를 반환한다. 신호 인터럽트도 그대로 보고하며, 오류 분류는 골격에서 통합 처리한다.

### 백엔드 연동

`ReactorHost`는 등록, 쓰기 레디 감시, 회수 훅, 플랫폼 전략만 기술한다. `ReactorInner`는 공유 상태와 weak 회수 훅을 보관한다. 각 백엔드가 `ReactorHost`를 구현하면, 스트림·데이터그램·Unix 도메인 연산은 이 crate에서 모노모르피제이션을 통해 생성된다.

`tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!`은 `*Driver`의 포워딩 구현을 생성하며, 백엔드는 공개 핸들, 플랫폼 시스템 콜, 소수의 훅만 유지한다. 채택 시 디스크립터 튜닝은 `ReactorHost::tune_adopted`가 담당하며, 기본값은 변경하지 않는다. Unix 도메인 및 파일시스템 계약은 `uds_driver_impl!`과 `hio_fsblock::fs_driver_impl!`이 생성한다.
