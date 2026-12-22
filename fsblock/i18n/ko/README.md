# hio_fsblock

hio 레디니스 기반 백엔드가 공유하는 블로킹 파일 엔진으로, Linux `epoll`과 macOS `kqueue`에서 재사용합니다: 지연 시작 단일 워커 스레드 디스크 풀, 스레드 간 취소 안전 파일 핸들, 그리고 `FsDriver`와 `FsExtDriver`의 범용 구현.

레디니스 루프는 일반 파일을 직접 구동할 수 없으므로, 모든 블로킹 가능성이 있는 호출은 디스크 풀의 워커 스레드로 위임합니다. 엔진을 한 곳에 집중하면 두 백엔드는 이벤트 루프와 레디니스 테이블만 유지하고, 파일 시스템 코드를 각각 따로 두지 않습니다.

## 핵심 특징

- 지연 초기화 디스크 풀: `FsPool`은 첫 파일 작업 시에만 단일 작업 스레드를 생성하므로, 순수 네트워크 루프만으로는 디스크 스레드와 링 버퍼 메모리를 점유하지 않습니다.
- 드레인 훅: `FsPool`이 `hio_trait::AuxDrain`(`hio_posix::aux`에서 재수출)을 구현하고, 레디 루프는 수면 전에 완료된 항목을 드레인한다.
- 단일 캐시 라인 링 슬롯: 코어와 워커 스레드는 128 B 정렬된 단일 생산자/단일 소비자(SPSC) 링 두 개를 통해 작업을 전달하며, `FsOp`, `SubJob`, `DoneJob`는 모두 단일 캐시 라인 안에 제한된다。
- 취소 안전 핸들: `BlockFile`은 `Rc<OwnedFd>`로 디스크립터를 공유하며, 핸들이 나중에 드롭되더라도 진행 중 작업은 디스크립터를 계속 고정하고, 마지막 소유자가 실제로 닫습니다.
- 버퍼는 소속 코어에 머문다: 분해된 버퍼는 [hio_slab](https://docs.rs/hio_slab) 복구 가드가 완료 또는 취소 시 재구성 및 해제합니다; 방기된 페이로드가 슬롯 옆에 대기하며, 항상 생성한 코어에서 해체됩니다.
- 통합 파일 계약: `FsBlockHost`가 백엔드 루프와 디스크 풀을 추상화하고, `op` 모듈이 범용으로 open/read/write/sync/alloc/advise/stat, 디렉터리 연산, 산개/집약 I/O, 바이트 범위 잠금, 링크 연산을 구현합니다.
- 추가 쓰기 의미: 추가 핸들의 산개 쓰기는 `writev`를 사용하므로, XNU에서 `pwritev`로 인해 `O_APPEND`가 제거되지 않으며, 오프셋 인수가 기존 내용을 덮어쓰지 않습니다.
- 플랫폼 차이 응집: `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` 등 Linux와 Darwin의 차이는 `hio_posix`의 `cfg` 분기에 유지되며, 본 크레이트는 스케줄링과 핸들 수명 주기만 담당한다。

## 기능 게이트

| 기능 이름 | 함께 활성화 | 새로운 기능                                                   |
| ---------- | -------- | -------------------------------------------------------------- |
| 기본 빈 트레이트 | 없음       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Unix 외 타겟에서는 어떠한 모듈도 컴파일되지 않으며, 크레이트는 정상적으로 빌드되어 전체 워크스페이스 슬라이스 검사를 용이하게 합니다.

## 파일 레이아웃

- `src/lib.rs`: 모듈 구성 및 플랫폼 게이트.
- `src/pool.rs`: 지연 시작 디스크 풀, 두 개의 SPSC 링, 제출, 취소, 회수 및 워커 스레드.
- `src/file.rs`: 취소 경계를 넘어 디스크립터를 공유하는 `BlockFile` 핸들.
- `src/op/`: `FsBlockHost`, `file.rs` / `dir.rs`의 제네릭 `FsDriver`/`FsExtDriver` 작업, 그리고 `macros.rs`의 `impl_fsblock_file!`, `fs_driver_impl!`, `fs_ext_driver_impl!`.

## 사용 및 인터페이스

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// 최소 깨우기 핸들: 디스크 풀이 연산을 완료한 후 소유 이벤트 루프를 깨우는 데 사용.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // 생성 시 워커 스레드를 시작; 이후 파일 연산은 모두 두 SPSC 링에 일괄 제출.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### 디스크 풀

`FsPool::start`는 단일 작업 스레드를 시작합니다. `submit`과 `submit_batch`는 `FsFuture`를 반환하며, future를 폐기하면 작업이 취소됩니다. `in_flight_cnt`、`live_slot_cnt`、`skipped_cancel_cnt`、`worker_qos`는 실행 상태를 노출하며, `reclaim_idle`은 유휴 슬롯을 회수합니다.

### 파일 핸들

`BlockFile::from_owned_fd`가 디스크립터를 래핑하고, `cloned_fd`는 진행 중 연산마다 `Rc<OwnedFd>` 하나를 보유하며, `detach_fd`는 닫기 전에 디스크립터를 분리합니다. `belongs_to`는 핸들이 현재 드라이버에 속하는지 판정합니다.

### 드라이버 연산

`FsBlockHost`는 백엔드 루프와 디스크 풀을 추상화한다. `hio_fsblock::op`의 `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` 등의 제네릭 함수가 요청을 풀에 제출하고 완전한 `FsDriver`/`FsExtDriver` 구현을 반환한다. `run_fd_blocking`은 클로저 하나가 `Rc<OwnedFd>`를 보유하면서 워커 스레드에 진입하도록 하고, `file_target`은 먼저 핸들 소유권을 검증한 뒤 디스크립터를 가져온다.

`()` 또는 `bool`을 반환하는 작업은 `run_blocking_unit_with` / `run_blocking_bool_with`（`run_fd_blocking_unit` / `run_fd_blocking_bool`은 해당 디스크립터 버전）를 사용합니다. 결과가 완료된 항목과 함께 반환되므로, 별도 결과 슬롯을 더 이상 할당하지 않습니다.

해시 기반 읽기/쓰기는 버퍼를 풀링된 세그먼트 테이블로 직접 분해합니다. 세그먼트 테이블 레이아웃은 커널의 `iovec`과 일치하며, 행 내용량을 초과하는 벡터도 더 이상 중간 슬라이스 테이블을 구성하지 않습니다.
