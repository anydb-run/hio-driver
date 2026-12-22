# hio_fsblock

La komuna blokaj dosieraj moviloj de la pretaj dorsvojaj backendoj de hio, reuzitaj per Linux `epoll` kaj macOS `kqueue`: lence komencita unu-laborfadena diskpoo, tra-fadena forigo-sekuraj dosieraj pozoj, kaj la ĝenerala implemento de `FsDriver` kaj `FsExtDriver`.

La pret-ciklo ne povas rekte antaŭenigi ordinarajn dosierojn, do ĉiuj eble blokantaj vokiĝoj estas transdonitaj al la laborfadenaro de la diskpoo. Post ol la movilo estis kongruita en unu loko, la du backendoj tenas nur la event-ciklon kaj la pret-tabulon, kaj ne plu gardas propran dosiersistem-kodon.

## Esencaj trajtoj

- Malfrua startigo de la diskpuro: `FsPool` kreas la unikan laboran fadenon nur ĉe la unua dosieroperacio; pura retciklo ne okupas diskajn fadenojn nek ringmemoron.
- Drain-hoko: `FsPool` implementas `hio_trait::AuxDrain` (re-eksportita de `hio_posix::aux`); la preta-ciklo drenas finitajn elementojn antaŭ eniri dormon.
- Unu-kaŝmemorlinia ringŝelo: la kerno kaj la laborfadenaro interŝanĝas taskojn per du 128-B-aliniecaj unu-produkto/unu-konsumanto-ringo; `FsOp`, `SubJob` kaj `DoneJob` ĉiuj estas limigitaj ene de unu kaŝmemorlinio.
- Forigo-sekuraj pozoj: `BlockFile` dividis la deskriptoron per `Rc<OwnedFd>`; ankoraŭ en-voja operacoj fiksas la deskriptoron eĉ post forigo, kaj nur la lasta posedanto vere fermas ĝin.
- Buferoj restas en la apartenanta kerno: malkomponitaj buferoj estas restarigitaj kaj liberigitaj de la ripara gardanto de [hio_slab](https://docs.rs/hio_slab) je fino aŭ forigo; forlasita ŝarĝo ŝirmantas apud la ŝelo kaj ĉiam malkonstruiĝas en la kerno, kiu ĝin kreis.
- Kongrua dosiera kontrakto: `FsBlockHost` abstrahas la dorsvojan ciklon kaj la diskpoo; la `op`-modulo per ĝeneraj funkcioj implementas open/read/write/sync/alloc/advise/stat, direktoriajn operaciojn, dispa legado/skribo, bajt-intervalan ŝlosadon kaj ligil-operaciojn.
- Aldon-skriva semantiko: la dispa skribo de aldonaj pozoj iras tra `writev`; `O_APPEND` ne estas forigita pro `pwritev` sur XNU, kaj la deplia parametro ne kovras ekzistantan enhavon.
- Platformaj diferencoj kongruaj: la Linux- kaj Darwin-diferencoj rilate `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` kaj aliaj restas en la `cfg`-branĉoj de `hio_posix`; ĉi tiu pako respondas nur por ŝarĝado kaj pozvivo.

## Trajta pordo

| Trajno      | Konsekva malfermo | Nova kapablo                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Defaŭta malplena trajo | Nula       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Ne-Unix-celoj ne kompilas iun ajn modulon; la crate tamen restas normal-e konstruebla, faciligante tutan laborzon-ĉerposon.

## Dosier-dispozicio

- `src/lib.rs`: modulaj agordo kaj platforma pordo.
- `src/pool.rs`: lence komencita diskpoo, du SPSC-ringo, sendado, forigo, rekuperado kaj laborfadenaro.
- `src/file.rs`: la `BlockFile`-pozo kun trans-foriga komuna deskriptoro.
- `src/op/`: la ĝenerikaj `FsDriver`/`FsExtDriver`-operacioj de `FsBlockHost`, `file.rs` / `dir.rs`, kaj en `macros.rs` la `impl_fsblock_file!`, `fs_driver_impl!` kaj `fs_ext_driver_impl!`.

## Uzado kaj interfaĉo

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimuma weka pozo: post finado de operacioj la diskpoo uzas ĝin por veki la apartenan event-ciklon.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // La konstruo mem komencas la laborfadenon; sekvantaj dosieraj operacioj estas unue senditaj al la du SPSC-ringo.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Diskpoo

`FsPool::start` startigas la unikan laboran fadenon; `submit` kaj `submit_batch` redonas `FsFuture`, kaj forĵeti la estontecon nuligas ĝin. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` kaj `worker_qos` malkaŝas la funkciadostatustik, kaj `reclaim_idle` reakiras la senaktivajn fendojn.

### Dosieraj pozoj

`BlockFile::from_owned_fd` enpakas la deskriptoron; `cloned_fd` donas al ĉiu en-voja operaco unu `Rc<OwnedFd>`; `detach_fd` forprenas la deskriptoron antaŭ fermado; `belongs_to` kontrolas ĉu la pozo apartenas al la nuna movilo.

### Movilaj operacioj

`FsBlockHost` abstraktas la fono-ciklon kaj la disk-pulejon; la ĝenerikaj funkcioj kiel `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` en `hio_fsblock::op` sendas petojn al la pulejo kaj redonas plenajn `FsDriver`/`FsExtDriver`-implementojn. `run_fd_blocking` enigas fermiton en laboran tereton dum teni `Rc<OwnedFd>`; `file_target` unue kontrolas la apartenon de la manipulo kaj poste prenas la priskribilon.

Operacioj, kiuj redonas `()` aŭ `bool`, uzas `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` estas iliaj priskribiversionoj): la rezulto revenas kune kun la finita ero, kaj rezultfendo ne plu estas aparte asignata.

Disa legado kaj skribo rekte disigas la buferon en la puitigitan segmentotablon; la aranĝo de la segmentotablo kongruas kun la kerna `iovec`, kaj vektoroj superantaj la linejkapaciton ne plu konstruas interan tranĉotabelon.
