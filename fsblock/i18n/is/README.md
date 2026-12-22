# hio_fsblock

Blokuð skráareining sem klárfærslu-bakendur hio deila, endurnotuð úr Linux `epoll` og macOS `kqueue`: diskapól með einum vinnuþráði sem hleypur í lag, hættaöryggilegir skráartalsmál milli þráða og almenn geymsla fyrir `FsDriver` og `FsExtDriver`.

Klárfærsluhringur getur ekki beint knúið venjulegar skrár, þess vegna eru allir mögulega blokuðu hagnir sendir til vinnuþráðar diskapólins. Þegar einingin var miðlægð í einu stað, halda báðir bakendur aðeins atburðahringi og klárafærslutölum, ekki lengur eigin skráarkerfiskóða.

## Kjarnaeiginleikar

- Tregbyrjun diskasafns: `FsPool` býr til einn vinnuþráð er að fyrsta skráarviðskiptið fer fram; hreinn netrás notar hvorki diskþræði né minni hringrásarinnar.
- Tæmiskrammi: `FsPool` framkvæmir `hio_trait::AuxDrain` (endurútfært af `hio_posix::aux`), reiðubundna hringurinn tæmir lokunarefni áður en hann svefnar.
- Einn geymslulínuslóð: kjarni og vinnuþráður skiptast á verkefnum með tvo 128 B samstillta einn-framleiðanda/einn-neytanda hringi, `FsOp`, `SubJob` og `DoneJob` eru öll takmörkuð í eina geymslulínu.
- Hættaöryggileg talsmál: `BlockFile` deilar lýsara með `Rc<OwnedFd>`, aðgerðir í gangi festa lýsara jafnvel ef skráin er fjarlægð, og sá síðasti eigandi lokað í raun.
- Geymsla hjá sínum kjarna: sundurliðin geymsla er endurheimt og frelsuð af [hio_slab](https://docs.rs/hio_slab) gæslu við upplýstu eða höfnun; fyrirgefinn álag stoppar við slóðina og er alltaf eytt á þeim kjarna sem skapaði hana.
- Samræmdur skráarsamningur: `FsBlockHost` algildir bakenda-hring og diskapól, `op` eining framkvæmir með algildri geymslu open/read/write/sync/alloc/advise/stat, skráasafnaaðgerðir, dreifið les/rit, bítbilalok og tengilslóðir.
- Aðsetningsritskilur: dreifið rit með aðsetningartalsmáli notar `writev`, `O_APPEND` fellur ekki úr `pwritev` á XNU, og hliðrunarstök ofurskrifa ekki til staðar verið efni.
- Væntumunur samansafnaður: Linux- og Darwin-munir eins og `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` o.s.frv. hleiddar í `cfg` greinirnar í `hio_posix`; þessi paki ber eingöngu ábyrgð á skipulagi og líftíma talsmála.

## Eiginleikahliðar

| Eiginleikalögn | Virkjar með | Nýjar getur                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Sjálfvirkur tómur eiginleiki | Engin | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Ó-Unix markmið eigur engin eining, crate byggist samt eðlilega, auðveldar slíkkvarmu skrun yfir allt vinnusvæði.

## Skráaskipulag

- `src/lib.rs`: skipulag eininga og platformshliðar.
- `src/pool.rs`: diskapól sem hleypur í lag, tveir SPSC hringir, innsending, höfnun, endurnotkun og vinnuþráður.
- `src/file.rs`: `BlockFile` talsmál með lýsara deildum milli höfnaða.
- `src/op/`: algegn `FsDriver`/`FsExtDriver` aðgerðir í `file.rs` / `dir.rs` fyrir `FsBlockHost`, auk `impl_fsblock_file!`, `fs_driver_impl!` og `fs_ext_driver_impl!` í `macros.rs`.

## Notkun og mótum

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Lágmarks vekjartalsmál: diskapól notar þetta til að vekja sinn atburðahring eftir að aðgerð er lokið.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Uppbygging hleypur vinnuþráð; seinni skráraaðgerðir eru allar sendar til tveggja SPSC hringja.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Diskapól

`FsPool::start` ræður einn vinnuþráðinn; `submit` og `submit_batch` skila `FsFuture`, og með því að hætta við future hættir maður aðgerðinni. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` og `worker_qos` gefa innsýn í rekstrarstöðu, en `reclaim_idle` endurheimtir lausar sessir.

### Skráartalsmál

`BlockFile::from_owned_fd` pakkir lýsara, `cloned_fd` hver aðgerð í gangi heldur eitt `Rc<OwnedFd>`, `detach_fd` hendir lýsara áður en loka; `belongs_to` metur hvort talsmálið tilheyrir núverandi drif.

### Drafraðgerðir

`FsBlockHost` útfærir bakvikshring og diskapóls; algegn fall í `hio_fsblock::op` eins og `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` senda beiðnir í pól og skila fullkomnum `FsDriver`/`FsExtDriver` framkvæmdum. `run_fd_blocking` leyfir klúsu að fara í vinnumöndur meðan hún heldur `Rc<OwnedFd>`, `file_target` staðfestir fyrst eiginleika merkjans áður en hún tekur lýsaran.

Aðgerðir sem skila `()` eða `bool` ganga í gegnum `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` eru lýsingamerkaútgáfurnar af þeim): niðurstaðan fylgir því verkefni sem lýkur og engin sérstök niðurstaðusessa er lengur úthlutað.

Skiptilegur lestur og samlagð skrift skiptir buffert beint í safnaða köflaskrá; uppbygging köflaskrárinnar er eins og `iovec` í kjarnanum, og vigrar sem fara út fyrir innihaldsþröskuld röðunarinnar mynda heldur ekki lengur milliskrá með skurðum.
