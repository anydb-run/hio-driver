# hio_fsblock

Peiriant ffeil rhwymo cyffredin i ôl-ennilltynnau paratoi hio, a ail-ddefir gan `epoll` Linux a `kqueue` macOS: pool disg gwreiddyn gwaith unigol sy'n cychwyn yn anfad, llawdal ffeil diogel canslo rhwng gwreiddynnau, a chyflwyniad cyffredin o `FsDriver` a `FsExtDriver`.

Ni all y dyluniad paratoi gyrru ffeiliau arferol yn uniongyrchol, felly mae pob alwad sy'n gallu rhwymo yn cael ei hanfon at y gwreiddyn gwaith y pool disg. Ar ôl i'r peiriant gael ei ganolbwyntio mewn un man, dim ond y cylch digwyddiadau a'r dabl paratoi y mae'r ddwy ôl-ennilltyn yn eu cadw, ac nid ydynt bellach yn cadw copi o god y system ffeil.

## Nodweddion Canol

- Cychwyn ar ôl pool disg: dim ond ar weithrediad ffeil cyntaf y mae `FsPool` yn creu'r unig thread gweithio; nid yw cylchoedd rhwydwaith pur yn cymryd threadau disg na chof cylch.
- Bwysgl gwrw: mae `FsPool` yn gweithredu `hio_trait::AuxDrain` (a ail-allanforir gan `hio_posix::aux`), ac mae cylch paratoi'n gwrw erthyglau wedi'u cwblhau cyn sleo.
- Slotiau cylch un linyn cwcio: mae'r craidd a'r gwreiddyn gwaith yn trosglwyddo tasgau trwy ddau gylch un cynhyrchydd/un defnyddiwr wedi'u alinio i 128 B; mae `FsOp`, `SubJob` a `DoneJob` i gyd wedi'u cyfyngu i un linyn cwcio.
- Llawdal diogel canslo: mae `BlockFile` yn rhannu'r disgrifiwr trwy `Rc<OwnedFd>`; pan gaiff y dyfodol ei wrthdroi, mae gweithrediadau sy'n mynd yn dal yn pinnio'r disgrifiwr, a dim ond y berchennoydd olaf sy'n cau'n ddarben.
- Rhennau sy'n aros ar y craidd sy'n eu beredu: mae rhennau wedi'u diddymoli'n cael eu haildeilio a'u rhyddhau gan gwrthgrym [hio_slab](https://docs.rs/hio_slab) wrth gwblhau neu ganslo; mae llwythau a chadwadau yn parhau yn y slot nesaf, ac yn dymro'r craidd a'u creu bob amser.
- Cytundeb ffeil unedig: mae `FsBlockHost` yn adeileddu'r cylch ôl-ennilltyn a'r pool disg; mae'r modiwl `op` yn gweithredu open/read/write/sync/alloc/advise/stat, gweithrediadau cyfeiriadur, darlliw gwasgar/ychwaneg, cluddi ystod beitlau, a gweithrediadau cysylltwyd yn gyffredinol.
- Semiwïg ysgrifennu atgyfneradu: mae ysgrifennu gwasgar ar lawdal atgyfneradu yn mynd drwy `writev`; ni chynhwysir `O_APPEND` gan `pwritev` ar XNU, ac ni chynhwysir yr argymhyn offset gan gynnwys presennol.
- Cyniadau platfform: mae gwahaniaethau Linux a Darwin fel `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` yn aros mewn cangaen `cfg` `hio_posix`; dim ond am drefnu a chyfnau bywyd llawdal yw'r pecyn hwn yn gyfrifol.

## Mewnfud Nodweddion

| Enw nodwedd     | Agor gyda | Gallu newydd                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Rhinoderen wag wrth le | Dim | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Nid yw targedau na-Unix yn cyfieithu unrhyw fodiwl; mae'r crate yn dal i adeiladu'n gyson, gan ganiatáu gwireddio trawsblan y goruchrif gyfan.

## Trefniant Ffeil

- `src/lib.rs`: Trefnu'r modiwlaidd a chonc platfform.
- `src/pool.rs`: Pool disg cychwyn anfad, dau gylch SPSC, cyflwyno, canslo, adfer a gwreiddyn gwaith.
- `src/file.rs`: Llawdal `BlockFile` sy'n rhannu disgrifiwr trwy ganslo rhwng gwreiddynnau.
- `src/op/`: gweithrediadau rhwngyffredinol `FsDriver`/`FsExtDriver` ar gyfer `FsBlockHost`, `file.rs` / `dir.rs`, yn ogystal â `impl_fsblock_file!`, `fs_driver_impl!` a `fs_ext_driver_impl!` mewn `macros.rs`.

## Defnydd a Rhyngwyneb

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Llawdal gollyngu lleiaf: cael ei wneud gan y pool disg i gwynnu'r cylch digwyddiadau presennol ar ôl cwblhau gweithrediad.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Mae crëu yn cychwyn y gwreiddyn gwaith; gweithrediadau ffeil diweddarach yn cael eu cyflwyno'n unedig i'r ddau gylch SPSC.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Pool Disg

Mae `FsPool::start` yn cychwyn yr unig thread gweithio; mae `submit` a `submit_batch` yn dychwelyd `FsFuture`, a thafli'r future i ffwrdd yn ei ganslo. Mae `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` a `worker_qos` yn datgelu cyflwr gweithredu'r system; mae `reclaim_idle` yn ailgymryd slotiau gwag.

### Llawdall Ffeil

`BlockFile::from_owned_fd` yn rhwydo disgrifiwr; mae `cloned_fd` yn rhoi `Rc<OwnedFd>` i bob gweithrediad sy'n mynd; mae `detach_fd` yn daderio'r disgrifiwr cyn cau; mae `belongs_to` yn gwerthuso a oes y llawdal yn perthyn i'r gyrrwr presennol.

### Gweithrediadau Cyrrwr

Mae `FsBlockHost` yn cyffredinnoli'r cylch cefnwed a'r poel disg; mae ffwythiannau rhwngyffredinol fel `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` mewn `hio_fsblock::op` yn cyflwyno caisiau i'r poel ac yn ad-dychwelyd gweithreddiant cyflawn o `FsDriver`/`FsExtDriver`. Mae `run_fd_blocking` yn caniatáu i gloci unwaith fynd i mewn i dhread gweithio wrth gadw `Rc<OwnedFd>`, ac mae `file_target` yn dilysu perchedigaeth yr llawesyn cyn derbyn y disgrifeydd.

Mae gweithrediadau sy'n dychwelyd `()` neu `bool` yn mynd trwy `run_blocking_unit_with` / `run_blocking_bool_with` (mae `run_fd_blocking_unit` / `run_fd_blocking_bool` yn eu heddio descriptor): dychwelir y canlyniad gyda'r eitem a gwblhawyd, heb neilltuo slot canlyniad ar wahân bellach.

Mae darllen a ysgrifennu gwasgaredig yn dadelfennu'r byffer yn uniongyrchol i ddalenni segmentau wedi'u poolio; mae trefniant y tabl segmentau yn gyson â `iovec` y kernel, ac nid yw fectorau sy'n gwneud yn fwy na maint cynhwysiad y llinellau bellach yn adeiladu tablau sliciau canolradd.
