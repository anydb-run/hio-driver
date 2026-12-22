# hio_linux_sys

hio 런타임의 Linux 전용 시스템 원시 기반으로, `io_uring` 완료형 백엔드와 `epoll` 준비형 백엔드가 공동 재사용: 토폴로지 탐지, 단조 시계, 커널 TLS, 디렉터리 일괄 스캔, 프로세스 파생, 익명 공유 메모리, 시그널 엔진, 그리고 `inotify`와 `pidfd` 기반의 파일 및 프로세스 모니터링.

두 Linux 백엔드의 완료 메커니즘은 다르지만, 아래 계층의 시스템 콜은 거의 동일하다. 이러한 원시들을 한 곳에 집중시키고, 백엔드는 이벤트 루프와 계약 바인딩만 유지하며, 커널 차이는 `cfg`와 특성 게이트로 표현한다.

## 핵심 특징

- 토폴로지 한 번에 읽기 완료: `probe_cpu_li`는 커널이 보고하는 afinity mask와 sysfs 속성만 읽으며, 컨테이너 cpuset과 `taskset` 제한이 자연스럽게 적용된다. 빅-리틀 코어, NUMA 노드, SMT 동일 코어 그룹을 함께 파싱하고, `LinuxTopo`와 `LinuxClock`이 `Topology`와 `Clock`을 직접 구현한다.
- 코어 바인딩과 시계 분리: `pin_current`는 afinity mask와 메모리 정책을 설정하고, `confine_current`는 스레드를 한 그룹의 CPU에 제한하되 스케줄링 탄력성을 유지하며, `pin_verify`는 현재 스레드가 목표 CPU에만 바인딩되어 있는지 재확인하고, `mono_now_ns`는 `CLOCK_MONOTONIC` 나노초를 읽는다.
- 커널 TLS를 커널 ABI에 그대로 매핑: `TlsCryptoInfo`와 세 가지 레코드 키 구조는 `linux/tls.h`에 따라 바이트 단위 배치하며, 크기와 정렬, 오프셋은 컴파일 타임 어설션으로 검증하고, 키 바이트는 소멸 시 volatile 쓰기 방식으로 0으로 지웁니다. `probe_kernel_tls`는 프로세스 내에서 탐지 결과를 한 번 캐시합니다. `install_ktls_stream`은 비스트림 핸들을 거부한 뒤 `install_ktls_key`로 이관하며, 성공 시 `TLS_TX_ZEROCOPY`(커널 `TLS_TX_ZEROCOPY_RO`, 5.19+)와 `TLS_RX_EXPECT_NO_PAD`(6.0+)를 최대한 활성화합니다. 구버전 커널에서 거부되어도 설치에는 영향을 주지 않습니다.
- 프로세스 수준 시그널 엔진: `sigaction` 핸들러는 무록 세대 카운터만 증분하고 등록된 웨이크업 디스크립터에 쓰며; `LinuxSignalState`는 세대로 전달을 대기 처리 비트에 래칭하고, `0 -> 1` 설치와 `1 -> 0` 복원은 하나의 프로세스 처리를 공유한다.
- 단일 패스 디렉터리 스캔: `read_dir_bulk`는 하나의 디렉터리 디스크립터에서 `getdents64`를 반복 호출하고, 각 항목은 동일 디스크립터의 `statx`로 메타데이터를 보충합니다. 구버전 커널에서는 `fstatat`으로 대체합니다. 배치 버퍼는 스레드 로컬에서 재사용하며, 최초 할당 시에만 할당하고 0으로 초기화합니다. `volume_info`는 `statfs`와 `FS_IOC_GETFLAGS`로 용량 및 대소문자 접힘 여부를 판단합니다.
- 레이스 없는 프로세스 파생: 경로 검색, 환경 병합, 인코딩, 상속 디스크립터 검증 및 표준 스트림 연결은 모두 `fork` 전에 완료; 자식은 비동기 시그널 안전 시스템 콜만 사용하고, `execve` 실패 시 close-on-exec 에러 파이프를 통해 전달하여 자식을 회수한다.
- 봉인된 익명 공유 메모리: `shm_create`는 `memfd_create`로 할당하고 `F_SEAL_SHRINK`로 봉인하여 `/dev/shm` 명명 충돌과 크래시 잔여를 방지; `shm_from_raw`는 소유권 인수 전에 디스크립터 유효성을 먼저 탐지한다.
- 단일 디스크립터 리스닝: `LinuxDirWatch`는 비차단 `inotify` 디스크립터 하나와 커널 watch 식별자 하나만 보유하며, 이벤트 이름은 원시 바이트로 파싱합니다. `open_pidfd`와 `reap_pidfd`는 `pidfd`로 하위 프로세스 종료 대기하며, 구형 커널에서는 `waitpid`로 대체합니다. 동일한 핸들에서 여러 대기 작업이 각각 등록되며, 취소 시에는 해당 등록만 철회합니다. 폴링 리더십 인계가 완료되지 않았을 경우, 등록된 토큰에 따라 다음 활성 대기자에게 전달합니다.

## 특성 게이트

| 특성명    | 함께 활성화         | 추가 기능                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| 기본 빈 기능 | 없음              | `eventfd`(`new_event_fd` / `signal_event_fd` / `drain_event_fd`) 및 `topo` 모듈(토폴로지, 코어 바인딩, `parse_cpu_list`, 단조 클럭) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | 없음               | `ktls` 모듈: `SOL_TLS`, `TCP_ULP`, `TLS_*` 상수, 레코드 키 구조, `probe_kernel_tls`, `install_ktls_stream` 및 `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` 및 재수출된 `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

Linux가 아닌 대상에서는 어떤 모듈도 컴파일하지 않지만, crate는 정상적으로 빌드되어 전체 워크스페이스 슬라이스 검사를 용이하게 합니다.

## 파일 레이아웃

- `src/lib.rs`: 모듈 조직과 특성 게이트.
- `src/topo.rs`: 어피니티 마스크, sysfs 성능/효율 코어 및 NUMA 파싱, 코어 바인딩, 단일 패스 제로 할당 `parse_cpu_list`, 현재 CPU, `LinuxTopo`, `LinuxClock` 및 `mono_now_ns`.
- `src/eventfd.rs`: 두 Linux 백엔드가 공용으로 사용하는 웨이크업 카운터 생성 및 배수.
- `src/volume.rs`: 볼륨 블록 기하 및 대소문자 폴딩 탐지, 일괄 디렉터리 스캔과 마운트 스냅샷이 공용으로 사용.
- `src/ktls.rs`: 커널 TLS 상수, 레코드 키 구조체, `probe_kernel_tls`, `install_ktls_stream` 및 `install_ktls_key`(`ktls` 기능).
- `src/signal.rs`: `sigaction` 핸들러, 웨이크업 디스크립터 슬롯, 프로세스 수준 레지스트리 및 시그널 핸들(`signal` 특성).
- `src/fs_bulk.rs`: `getdents64` 일괄 스캔 및 `statx` 메타데이터(`fs` 특성).
- `src/proc.rs`: 레이스 없는 `fork`/`execve` 파생, 디스크립터 화이트리스트 및 시그널 전달(`proc` 특성).
- `src/shm.rs`: `memfd` 봉인 공유 메모리의 할당, 가져오기 및 매핑(`shm` 특성).
- `src/watch.rs`: `inotify` 디렉터리 감시, `pidfd` 프로세스 종료 대기 및 raw 디스크립터 폴링 마스크(`watch` 기능); `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd`는 두 Linux 백엔드에 유일하게 남은 대기 흐름 차이를 한데 모읍니다.
- `src/mount.rs`: `/proc/self/mountinfo` 스냅샷, 정렬된 차이 계산 및 `LinuxMountWatch` 마운트 리스닝(`watch` 기능).

## 사용과 인터페이스

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // 커널 afinity mask가 허용하는 로직 코어만 반환하며, 컨테이너 cpuset과 taskset이 자연스럽게 적용된다.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // 현재 스레드를 바인딩하고, 재읽기 검증.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // 단조 나노초 시계, 기원 임의, 동일 시계 읽기 값과만 비교 가능.
  let _now = mono_now_ns();
  Ok(())
}
```

### 토폴로지와 시계

`probe_cpu_li`는 허용되는 로직 코어를 반환; `LinuxTopo`와 `LinuxClock`은 각각 `Topology`와 `Clock`을 구현. `pin_current`로 스레드 바인딩, `confine_current`로 스레드를 한 그룹의 코어에 제한하되 스케줄링 탄력성 유지, `pin_verify`로 재읽기 검증.

### 커널 TLS

`TlsCryptoInfo`와 송수신 레코드 키는 `linux/tls.h`에 따라 배치되며, `probe_kernel_tls`는 탐지 결과를 한 번 캐시하고, `install_ktls_stream`은 먼저 스트림 핸들을 검증한 뒤 `install_ktls_key`를 통해 소켓에 키를 설치합니다.

### 디렉터리 및 프로세스 모니터링

`LinuxDirWatch::open`은 `inotify` 리스닝을 생성하고, `drain_event_li`는 원시 바이트로 이벤트를 파싱합니다. `open_pidfd`와 `reap_pidfd`는 하위 프로세스 종료 대기하며, 구형 커널에서는 `waitpid`로 대체합니다. 공유 디스크립터를 폴링 중이던 핸들이 닫히면 깨어남 신호를 받고 닫힘 상태를 반환합니다. 커널 리스닝 해제는 모든 깨어남 콜백보다 먼저 실행되며, 콜백에서 동일한 경로의 리스닝을 다시 열면 유효하게 유지됩니다.

### 공유 메모리

`shm_create`는 `memfd_create`로 할당하고 `F_SEAL_SHRINK`로 봉인하며, `shm_from_raw`는 디스크립터 인수 전에 먼저 유효성을 검증한다.
