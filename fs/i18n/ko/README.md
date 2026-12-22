# hio_fs

hio의 비동기 파일 시스템 레이어입니다.

한 번의 열기, 한 쌍의 고정점 전송, 그리고 일련의 자유 오퍼레이션으로 스토리지 엔진이 디스크에 요구하는 모든 기능을 커버합니다: 오프셋 기반 읽기/쓰기, 3단계 영속화, 공간 예약, 캐시 힌트, 디렉터리 생성, 이름 변경 및 나열.

인터페이스 전체에 운영 체제 조건 컴파일이 없으며, 동일한 호출이 메모리 시뮬레이션은 물론 kqueue, io_uring, IOCP 백엔드를 모두 구동할 수 있습니다.

열기 옵션은 특정 드라이버에 바인딩되어 `File`을 직접 반환합니다. `File`은 고정점 임대(rent) 트레잇을 구현하므로, 범용 헬퍼는 구체적인 드라이버 타입을 명시할 필요가 없습니다.

`DirectBufWriter`는 임의 길이의 작은 슬라이스를 완전한 섹터로 조립하여 비버퍼링 방식으로 열린 파일에 기록합니다. `FileBufReader`와 `FileBufWriter`는 매번 버퍼 풀에서 한 블록만 빌리며, 핸들 사용이 중단되면 더 이상 버퍼를 차지하지 않습니다.

`send_file`는 파일과 소켓이 동일한 드라이버에 속할 때만 커널 전송을 시작하며, `send_file_fallback`은 sendfile이 없는 백엔드를 위해 풀링된 중계 전송을 제공합니다.

모든 경로 파라미터는 각자 독립적인 생명주기를 갖습니다. 짧은 생명주기의 로컬 경로는 어떤 운영에도 바로 전달할 수 있으며, 드라이버의 빌로우를 연장할 필요가 없습니다.

기본적으로 `std`가 활성화되며, `Path`/`OsString`의 편의 인터페이스와 `std::io::Error` 간 상호 변환을 제공합니다; 비활성화 시 `no_std + alloc`로 빌드하고, 경로는 `PathArg`를 통해 전달됩니다. `ext`는 확장 메타데이터, 범위 잠금, 분산/집결 I/O 및 링크 작업을 활성화하고, `watch`는 `FileWatch`를 활성화하며, 둘 다 `std`를 요구합니다.

## 성능 평가

${ ./bench.md }

## 핵심 특징

- 드라이버가 곧 컨텍스트: `OpenOpt::new(driver)`가 드라이버를 기억하고, `open`이 `File`을 직접 반환합니다. `File`은 `AsyncReadAtRent`, `AsyncWriteAtRent`, `AsDriverFile`을 모두 구현하여, 오프셋 기반 읽기는 커서를 이동시키지 않으며, 여러 리더가 동일한 핸들을 공유할 수 있습니다.
- 3단계 동기화: `sync_data`는 데이터만 플러시하고, `sync_barrier`는 메타데이터까지 디스크에 기록하며, `sync_all`은 디바이스 쓰기 캐시 너머까지 실행합니다(macOS에서는 `F_FULLFSYNC`).
- 섹터 자동 조립: `DirectBufWriter`는 내부에 섹터 정렬 버퍼 하나를 보유하며, 한 섹터가 가득 채워지면 즉시 디스크에 기록하고, `flush` 시 `FlushMode`에 따라 마지막 블록을 채웁니다 — 제로 패딩 또는 원 섹터를 다시 읽어 뒷부분 바이트를 보존합니다. 핫 패스에 힙 할당이 없습니다.
- 풀링 스트리밍 읽기/쓰기: `FileBufReader`와 `FileBufWriter`가 [BufPool](https://docs.rs/hio_buf)에서 필요할 때 블록을 대여하고, 비우면 즉시 반납하며, 유휴 핸들은 메모리를 차지하지 않습니다.
- 교차 의존성 없는 제로 카피: `send_file`은 `SendFileDriver`, `AsDriverFile`, `AsDriverSock`만 제약하며, 파일과 소켓이 동일한 드라이버에서 온 것을 먼저 검증한 뒤 백엔드에 `sendfile`, `SPLICE`, `TransmitFile`을 트리거하게 합니다. 이 패키지는 어떤 네트워크 프로토콜 패키지도 의존하지 않습니다.
- 핸들의 선형 소유권: `close`는 핸들을 소비하고 드라이버가 비동기적으로 닫기를 마칠 때까지 기다립니다. 소멸 시에는 `file_drop`을 통해 호출 스레드에서 핸들을 동기적으로 해제하며, 할당이 전혀 없고 실행기에도 의존하지 않습니다.

## 파일 레이아웃

- `src/error.rs`: `FsError`의 `Io`, `InvalidSectorSize`, `DriverMismatch` 분기, `Result` 별칭 및 `std::io::Error`로의 변환.
- `src/opt.rs`: `OpenOpt` 체이닝 빌더. 읽기/쓰기, 생성, 독점 생성, 잘라내기, 추가, 직기입, 캐싱 비활성화, 권한 비트를 커버합니다.
- `src/file.rs`: `File`의 열기, 고정점 전송, 필(read)과 드레인(write), 동기화, 잘라내기, 예약, 힌트, 메타데이터, 닫기.
- `src/op.rs`: 파일 전체 읽기/쓰기와 디렉터리 관리 자유 함수. 드라이버와 경로를 인수로 받습니다.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` 및 `DEFAULT_MAX_INFLIGHT_COST`, I/O 유형별로 인플라이트 바이트를 제한합니다.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` 및 `FileBufWriter`, 공유되는 중단 재시도 및 스테이징 루프.
- `src/ext.rs`: `ext` 기능의 확장 작업으로, 타임스탬프, inode, 범위 잠금 및 하드 링크, 심볼릭 링크를 포함합니다.
- `src/watch.rs`: `watch` 기능의 `FileWatch`, 디렉터리 감시를 단일 파일 이름으로 한정합니다.
- `src/send_file.rs`: `send_file`과 `send_file_fallback`.
- `examples/fs_direct.rs`: 비버퍼링으로 홀수 크기의 조각을 기록한 뒤 풀링 리더로 읽어 검증하는 완전한 데모.

## 사용 및 인터페이스

다음 완전한 실행 가능 예시는 `examples/fs_direct.rs`에 해당합니다:

```rust
//! 섹터 정렬 작성기를 통해 홀수 길이의 조각을 비버퍼화 파일에 쓴 후, 풀링 판독기로 다시 읽습니다.
//!
//! 시뮬레이션 백엔드는 예시 전체를 메모리에 저장하므로, 실제 디스크립터 없이 어떤 환경에서나 실행할 수 있습니다. 각 future는
//! 아래 작은 루프에 의해 구동되며, 실행기 crate가 필요하지 않습니다.

use std::{
  future::Future,
  io,
  path::Path,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_buf::BufPool;
use hio_fs::{DirectBufWriter, File, FileBufReader, FlushMode, OpenOpt, read as read_all};
use hio_mock::MockDriver;
use hio_trait::DriverCfg;

/// 작성기에 전달하는 조각 크기는 모두 섹터 정렬이 아닙니다.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// 예시에서 쓰는 디렉터리.
const DIR: &str = "/demo";

/// 루프 단계 사이에 `fut`를 폴링하여 완료될 때까지 구동합니다.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    driver.tick();
  }
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  // 백엔드가 지원을 선언하기 전까지, 시뮬레이션 백엔드는 비버퍼화 오픈을 거부합니다.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // 임의 길이의 조각이 스트리밍으로 정합 섹터로 조립됩니다.
  let chunk_li: Vec<Vec<u8>> = CHUNK_LEN_LI
    .iter()
    .enumerate()
    .map(|(idx, &len)| vec![idx as u8 + 1; len])
    .collect();
  let file = block_on(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(true)
      .open(&path),
  )?;
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ZeroPad);
  // 마지막 섹터의 영 패딩을 논리적 길이로 자릅니다.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // 풀 블록 하나를 통해 한 번에 읽어 정확히 해당 바이트를 얻습니다.
  let expect: Vec<u8> = chunk_li.concat();
  let file = block_on(&driver, File::open(Rc::clone(&driver), &path))?;
  let mut reader = FileBufReader::new(file, Rc::new(BufPool::new()));
  let mut got = vec![0u8; expect.len()];
  block_on(&driver, reader.read_exact(&mut got))?;
  block_on(&driver, reader.close())?;

  assert_eq!(got, expect, "the pooled reader must reproduce the payload");
  let stored = block_on(&driver, read_all(&driver, &path))?;
  println!("read {} bytes back through the pooled reader", got.len());
  println!("stored length on the file is {}", stored.len());
  Ok(())
}
```

## 인터페이스

### 열기

`OpenOpt`의 각 메서드는 빌더를 소비하고 반환하며, `open`이 빌더를 빌려 열기를 완료합니다. `direct(true)`는 백엔드에서 네이티브 비버퍼링 전송을 활성화하는 것을 요구합니다. 디바이스가 이를 충족하지 못하면 열기가 즉시 실패하며, 조용히 페이지 캐시로 되돌아가지 않습니다. 호출측의 폴백 분기는 항상 도달 가능합니다.

```rust
let file = OpenOpt::new(driver)
  .read(true)
  .write(true)
  .create_new(true)
  .direct(true)
  .mode(0o640)
  .open("payload.bin")
  .await?;
```

`raw_opt`는 기반의 `hio_trait::OpenOpt`를, `driver`는 바인딩된 드라이버를 가져옵니다.

### 고정점 전송과 스토리지 관리

`File::read_at`과 `write_at`은 각각 한 번의 전송을 수행하며, 실제 바이트 수와 버퍼를 반환합니다. `read_exact_at`과 `write_all_at`은 내부 루프에서 동작하며, 매번 처리되지 않은 한 구간만 동일 버퍼의 뷰로 전달하고 전 과정에서 바이트를 복사하지 않습니다. `readv_at`과 `writev_at`은 드라이버가 `FsExtDriver`를 구현하도록 요구하며, 분산/집결 버퍼를 수락하고 `&self`로 호출됩니다. `read_to_end(off, prealloc_max)`는 지정된 오프셋부터 파일 끝까지 읽습니다.

`sync_data`, `sync_barrier`, `sync_all`은 세 가지 수준의 영속성에 대응합니다. `set_len`은 파일을 자르거나 확장하고, `allocate`는 파일을 늘리지 않고 공간을 예약하며, `advise`는 액세스 패턴에 대한 힌트를 제공하고, `stat`는 메타데이터를 읽으며, `close`는 핸들을 소비하고 해제될 때까지 기다립니다. 소멸 시에는 `file_drop`을 통해 핸들을 동기적으로 반환하며, 두 경로 모두 디스크립터 누수가 없습니다.

`File::open`은 읽기 전용으로 열고, `File::create`는 쓰기 및 잘라내기를 하며, `File::from_raw`는 백엔드가 이미 연 핸들을 인수합니다.

### I/O 스케줄링

`IoSched`는 `IoClass`와 `IoOpKind`에 따라 인플라이트 바이트를 제한하며, 예산을 초과한 요청은 먼저 보류되고, 완료된 I/O가 할당량을 반환한 후에야 처리됩니다.

- `new(max_inflight_cost)`과 `with_default`로 스케줄러를 생성하며, `DEFAULT_MAX_INFLIGHT_COST`는 4 MiB입니다.
- `acquire`는 `IoPermitFut`를 반환하며, `IoPermit`을 얻으면 바로 작업을 시작할 수 있습니다.
- `read_at`, `write_at`, `readv_at`, `writev_at`는 허용 범위 내에서 해당 고정 위치 전송을 실행하며, 네 가지 모두 `&File<D>`만 받습니다. 동일한 핸들에서 서로 다른 오프셋의 읽기/쓰기는 병렬로 수행할 수 있습니다. `readv_at`와 `writev_at`는 `FsExtDriver`도 필요합니다.
- `set_share`, `share`, `set_class_cfg`로 각 I/O 카테고리의 배분 및 비용 매수를 조정합니다.

### 확장 작업

`ext`를 활성화하면 `hio_fs::ext`가 `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` 및 `unsafe fn from_raw`를 제공합니다. 범위 잠금 및 링크 작업은 `FsExtDriver`를 요구합니다.

`watch`를 활성화하면 `FileWatch::open`은 드라이버, 경로 및 `WatchFilter`를 수신하고, `next`는 호출 측이 제공한 `Vec<DirEvent>`에 디렉터리 이벤트를 기록하며, `close`는 감시를 해제합니다.

### 섹터 쓰기

`DirectBufWriter::new`는 4KB 섹터를 사용하며, `with_sector`는 4KB 이상인 2의 거듭제곱을 허용합니다. 유효하지 않은 값은 `FsError::InvalidSectorSize`를 반환합니다.

`write`는 임의 길이의 슬라이스를 받아, 한 섹터가 가득 차면 즉시 디스크에 기록합니다. `flush`는 마지막 블록을 채우며, 이후에도 계속 쓸 수 있습니다. `close`는 채우고, 필요한 경우 쓰인 길이로 잘라낸 뒤 닫습니다. 쓰기 실패 시 해당 섹터는 내부에 임시로 남아 있으며, 다음 `write`나 `flush`가 먼저 재시도하므로 호출측은 다시 제출할 필요가 없습니다.

`flush_mode`로 보정 방식을 선택합니다. `FlushMode::ZeroPad`는 제로 패딩만 수행하고, `FlushMode::ReadModifyWrite`는 원래 섹터를 먼저 읽어서 논리적 끝 이후에 이미 저장된 바이트를 보존합니다. `sync_on_flush`는 모든 플래시 쓰기가 디바이스 쓰기 캐시를 거치도록 합니다. `exact_len`은 파일 길이를 논리적 쓰기 길도와 동일하게 설정하며, 제로 패딩 모드에서만 유효합니다 — 읽기-수정-쓰기는 원래 섹터 테일의 보존을 위해 존재합니다.

### 풀링 스트리밍 읽기/쓰기

`FileBufReader::new`는 64KB 블록을 사용하며, `with_class`로 `SizeClass`를 지정합니다. `fill_buf`는 현재 윈도우를 빌리고, `consume`은 앞부분을 반납하며, `read`와 `read_exact`는 호출측 슬라이스에 직접 복사합니다. 윈도우가 비면 즉시 버퍼를 반납하고, `release_idle`는 아직 읽지 않은 윈도우도 버퍼 풀에 반납하며 파일 오프셋을 읽지 않은 바이트 위치로 되돌립니다. 다음 읽기 시 다시 가져오게 됩니다.

`FileBufWriter::new`와 `with_class` 사용법은 동일합니다. `write_all`은 바이트를 풀 블록에 임시 저장하고, 가득 차면 즉시 커밋합니다. `flush`는 남은 바이트를 커밋하고 버퍼를 반납합니다. 짧은 읽기는 멈춘 오프셋에서 이어서 읽고, `Interrupted`는 내부에서 재시도하며, 버퍼 블록이 다시 빌려지는 일은 없습니다.

비버퍼링 파일은 `DirectBufWriter`와 조합하세요: 풀링 작성자는 `flush` 시 섹터 한 개에 미치지 않는 길이를 커밋할 수 있습니다.

### 제로 카피 파일 전송

`send_file`은 `AsDriverFile`과 `AsDriverSock`을 받아, 둘이 동일한 드라이버에 속하는지 검증한 후 요청된 길이가 도달하거나 파일 끝에 닿을 때까지 루프로 커널 전송을 시작하고, 실제 전송된 바이트 수를 반환합니다.

`send_file_fallback`은 `AsyncWriteRent`만 지원하는 전송을 위해 제공됩니다: 64KB 단위로 버퍼 풀에서 블록을 빌려 읽고, 읽어 즉시 쓰며, 각 커밋 후 블록을 반납합니다. 각 읽기의 가용 범위는 요청 구간으로 축소되고, 드라이버는 구간 바깥으로 읽지 않습니다.

### 자유 오퍼레이션

`read`는 파일 전체를 읽고, `write`는 파일 전체를 덮어쓰며, `metadata`는 경로 메타데이터를 읽습니다. `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir`, `read_dir`은 동일한 이름의 디렉터리 작업을 수행하고, `list_file_li`는 디렉터리 내 일반 파일 이름만 반환합니다.

## 성능 평가 상세

${ ./bench/detail.md }
