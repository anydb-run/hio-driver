# hio_fsblock

Injini ya faili ya kukata tamaa inayoshirikiwa kati ya makanda za mzunguko wa matukio ya hio, inayotumia upya `epoll` ya Linux na `kqueue` ya macOS: sanduku ya disk ya uzi mmoja wa kazi inayoshauriwa kwa lazima, mishono ya faili ya salama dhidi ya ukaguzi kati ya uzi, na uteunzaji wa jumla wa `FsDriver` na `FsExtDriver`.

Mzunguko wa matukio hauwezi kufanya kazi moja kwa moja na faili za kawaida, kwa hivyo vipiga vyote vinavyoweza kukata tamaa vinatolewa kwa uzi wa kazi wa sanduku ya disk. Baada ya injini kukiwa mahali pamoja, makanda mbili zinabakia mzunguko wa matukio na orodha ya tayari tu, hazibaki na nakala ya mfumo wa faili kila moja.

## Sifa Kuu

- Kuanzisha polepole kambi ya diski: `FsPool` huunda thread pekee ya kazi tu wakati wa opereshani ya kwanza ya faili; mzunguko wa mtandao pekee huchezi thread za diski wala kumbukumbu ya mzunguko.
- Kikapu cha kuondosha: `FsPool` inafanyia `hio_trait::AuxDrain` (iliyosambuliwa upya na `hio_posix::aux`), mzunguko wa utayari hufungaisha vitu vilivyokamilika kabla ya kulala.
- Sehemu ya mduara ya mstari mmoja wa kumbukumbu: kiini na uzi wa kazi hujituma kazi kupitia mduara mawili 128 B yanayolinganishwa ya mtengenezaji mmoja/mtumiaji mmoja; `FsOp`, `SubJob` na `DoneJob` zote zimepanga ndani ya mstari mmoja wa kumbukumbu.
- Mishono salama dhidi ya ukaguzi: `BlockFile` husafirisha descriptor kupitia `Rc<OwnedFd>`; wakati future inapopotezwa, vitendo vilivyoenda bado vinamwongoza descriptor, na mwenyeji wa mwisho ndiye anayefunga kwa hakika.
- Kumbukumbu zinasalia kwenye kiini chao: kumbukumbu zilizotenga zinaelezwa upya na [hio_slab](https://docs.rs/hio_slab) kupitia ngao wakati wa kukamilika au kughairi, na kuziweka huru; mizigo iliyoachwa inashikiliwa karibu na sehemu yake, na daima hufutwa kwenye kiini chasiliza.
- Mkataba wa faili ya umoja: `FsBlockHost` huchambua mzunguko wa makanda na sanduku ya disk; sehemu ya `op` inauteunza kwa njia ya jumla open/read/write/sync/alloc/advise/stat, vitendo vya direktori, kusoma na kuandika kwa kutawanyisha, maloki ya sehemu ya baibiti na vitendo vya muunganiko.
- Maana ya kuandika kwa kuongeza: kuandika kwa kutawanyisha kwa mshono wa kuongeza hutumia `writev`; `O_APPEND` haiitachilwi kwa sababu ya `pwritev` kwenye XNU, na parameter ya ofsi haijaze upya maudhui yaliyopo.
- Tofauti za jukwaa zimehifadhiwa: tofauti kama `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` kati ya Linux na Darwin zinasalia katika tawi la `cfg` la `hio_posix`; hundi hii inahusisha usafirishaji na maisha ya mishono tu.

## Kinenacho cha Sifa

| Jina la Sifa     | Inavyoanishwa | Uwezo Mpya                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Sifa ya chaguo-msingi isiyo na kitu | Hakuna | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Matokeo ya si-Unix hayajengii sehemu yoyote; crate bado inaweza kujengwa kwa kawaida, kwa ajili ya ukaguzi wa eneo lote.

## Mpangilio wa Faili

- `src/lib.rs`: mpangilio wa sehemu na kinenacho cha jukwaa.
- `src/pool.rs`: sanduku ya disk inayoshauriwa kwa lazima, mduara mawili ya SPSC, kutuma, kughairi, kukusanya na uzi wa kazi.
- `src/file.rs`: mshono wa `BlockFile` unaosafirisha descriptor inayoshirikiwa kati ya ughairi.
- `src/op/`: `FsBlockHost`, vitendo vya jumla vya `FsDriver`/`FsExtDriver` katika `file.rs` / `dir.rs`, pamoja na `impl_fsblock_file!`, `fs_driver_impl!` na `fs_ext_driver_impl!` katika `macros.rs`.

## Matumizi na Kifungo

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Mshono mdogo wa kulisikiza: sanduku ya disk imekamilisha vitendo, hutumiwa kulisikiza mzunguko wa matukio unaomwamini.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Kutengwa kunaanza uzi wa kazi; vitendo vya faili vya baadaye hutumwa kwa njia moja kwenye mduara mawili ya SPSC.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Sanduku ya Disk

`FsPool::start` huanzisha thread pekee ya kazi; `submit` na `submit_batch` hurudisha `FsFuture`, na kupuuza future kunafuta. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` na `worker_qos` hufichua hali ya uendeshaji, huku `reclaim_idle` ikirejesha slot zisizotumika.

### Mishono ya Faili

`BlockFile::from_owned_fd` inafunga descriptor; `cloned_fd` vitendo vilivyoenda kila vina `Rc<OwnedFd>` moja; `detach_fd` inatoa descriptor kabla ya kufunga; `belongs_to` inahukumu ikiwa mshono unatumika kwa driva wa sasa.

### Vitendo vya Driva

`FsBlockHost` inafuataa mzunguko wa nyuma na pwani ya disk; kazi za jumla kama `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` katika `hio_fsblock::op` hutiwa maombi kwenye pwani, na kurudisha utendaji kamili wa `FsDriver`/`FsExtDriver`. `run_fd_blocking` inaruhusu kufunga kazi ya mzunguko ingine kuingia kwenye upeleka wa mtu mkuu kukiwa na `Rc<OwnedFd>`, `file_target` kwanza huhakiki mwenyeke wa mfumo kabla ya kuchukua maelezo.

Opereshani zinazorudisha `()` au `bool` hutumia `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` ni toleo zake la descriptor): matokeo hurudishwa pamoja na kipengele kilichokamilika, bila kutenga slot ya matokeo tena.

Uandikaji na usomaji wa hashi huvunja buffer moja kwa moja katika jedwali la vipande lililopangwa; mpangilio wa jedwali hilo unalingana na `iovec` ya kernel, na vekta zinazozidi uwezo wa maudhui hazitengenezi tena jedwali la vipande vya kati.
