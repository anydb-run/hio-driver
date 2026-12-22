# hio_fsblock

`hio` gatavības režīma aizmugurējo kopīgs blokojošais failu dzinējs, kuru lieto Linux `epoll` un macOS `kqueue`: kavējoši uzsākts viena darba pavediena diska pulks, starppavedienu atcelšanas droši faila rokturi, kā arī `FsDriver` un `FsExtDriver` ģeneriskās implementācijas.

Gatavības cikls nevar tieši vadīt parastos failus, tāpēc visas iespējamās blokojošās izsaukšanas tiek uzticētas diska pulta darba pavedienam. Kad dzinējs ir koncentrēts vienā vietā, abi aizmugurējie atstāj tikai notikumu ciklu un gatavības tabulu, vairs katrs nesatur savus failu sistēmas kodus.

## Galvenās īpašības

- Slīgas diska resursu bāzes sākšana: `FsPool` vienīgo darba pavedienu izveido tikai pie pirmās faila operācijas; tīri tīkla cikli neaizņem ne diska pavedienus, ne cikla atmiņu.
- Izplūdes āmats: `FsPool` implementē `hio_trait::AuxDrain` (pār-eksportēts no `hio_posix::aux`), gatavības cikls pirms gulēšanas iztukšo pabeigtos vienumus.
- Viens kešatmiņas rindas gredzena slēdnis: kodols un darba pavediens ar diviem 128 B izlīdzinātiem vienas ražošanas/vienas patēriņa gredzeniem apmainās ar uzdevumiem, `FsOp`, `SubJob` un `DoneJob` visas tiek ierobežotas vienā kešatmiņas rindā.
- Atcelšanas droši rokturi: `BlockFile` koplieto deskriptoru ar `Rc<OwnedFd>`, notverošās darbības pat tad, ja rokturis tiks atmests, turpina turēt deskriptoru, un tikai pēdējais īpašnieks to patiešām aizver.
- Buferis paliek savā kodolā: sadalītos buferus [hio_slab](https://docs.rs/hio_slab) atjaunošanas sargs pabeigšanas vai atcelšanas laikā atjauno un atbrīvo; atmesta slodze nostājas pie vietas un vienmēr tiek destručēta tajā kodolā, kas to izveidoja.
- Vienots failu līgums: `FsBlockHost` abstrahē aizmugurējo ciklu un diska pulku, `op` modulis ģenēriski īsteno atvērt/lasīt/rakstīt/sinhronizēt/aloc/advise/stat, kataloga darbības, izklietotās lasīšanas/rakstīšanas darbības, baišu diapazona slēdzenes un saites darbības.
- Pievienošanas rakstīšanas semantika: pievienošanas roktura izklietotā rakstīšana iet caur `writev`, `O_APPEND` netiek atmests dēļ `pwritev` uz XNU, un pārbīdes parametrs neaizpārklāj jau esošo saturu.
- Platformas atšķirības tiek saturētas kopā: `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` un citas Linux un Darwin atšķirības paliek `hio_posix` `cfg` zaru iekšā; šis pakotnes uzdevums ir tikai laicīšana un rokturu dzīves cikls.

## Funkcionalitātes vārti

| Funkcionalitātes nosaukums | Līdzi ieslēgts | Pievienotās iespējas |
| ---------- | -------- | -------------------------------------------------------------- |
| Noklusējuma tukša iezīme | Nav       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Ne-Unix mērķos neviens modulis netiek kompilēts, crate joprojām var tikt parasti uzbūvēta, atvieglodama visu darba vietas šķēļu pārbaudi.

## Failu izkārtojums

- `src/lib.rs`: moduļu organizācija un platformas vārti.
- `src/pool.rs`: kavējoši uzsākts diska pulks, divi SPSC gredzeni, iesniegšana, atcelšana, atgūšana un darba pavediens.
- `src/file.rs`: `BlockFile` rokturis, kas starpatcelšanā koplieto deskriptoru.
- `src/op/`: `FsBlockHost`, ģenēriskas `FsDriver`/`FsExtDriver` darbības `file.rs` / `dir.rs`, kā arī `impl_fsblock_file!`, `fs_driver_impl!` un `fs_ext_driver_impl!` `macros.rs`.

## Lietošana un saskarne

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimālais modināšanas rokturis: pēc diska pulka pabeigtas darbības ar to tiek pamodināts piederošais notikumu cikls.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Konstrukcija uzreiz uzsāk darba pavedieni; sekojošās failu darbības tiek vienoti iesniegtas divos SPSC gredzenos.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Diska pulks

`FsPool::start` sāk vienīgo darba pavedienu; `submit` un `submit_batch` atgriež `FsFuture` — izmetot future, darbība tiek atcelta. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` un `worker_qos` atklāj darbības stāvokli, bet `reclaim_idle` atgūst brīvos slotus.

### Faila rokturi

`BlockFile::from_owned_fd` iepako deskriptoru, `cloned_fd` notverošās darbības katras tur vienu `Rc<OwnedFd>`, `detach_fd` pirms aizvēršanas noņem deskriptoru; `belongs_to` nosaka, vai rokturis pieder pašreizējam vadītājam.

### Vadītāja darbības

`FsBlockHost` abstrahē aizmuguresdaļas ciklu un diska poolu; `hio_fsblock::op` ģenēriskās funkcijas, piemēram, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir`, iesniedz pieprasījumus poolā un atgriež pilnīgas `FsDriver`/`FsExtDriver` implementācijas. `run_fd_blocking` ļauj slēgtajai funkcijai nonākt darbinieku potīšanā, turējot `Rc<OwnedFd>`, bet `file_target` vispirms pārbauda roktura piederību, tad saņem deskriptoru.

Darbības, kas atgriež `()` vai `bool`, izmanto `run_blocking_unit_with` / `run_blocking_bool_with` (to deskriptoru versijas ir `run_fd_blocking_unit` / `run_fd_blocking_bool`): rezultāts tiek atgriezts kopā ar pabeigto darbību, un atsevišķs rezultāta slots vairs netiek piešķirts.

Izklaidētā lasīšana un rakstīšana tieši sadala buferi resursu bāzes segmentu tabulā; segmentu tabulas izkārtojums atbilst kodola `iovec`, un vektoriem, kas pārsniedz rindas satura apjomu, vairs netiek veidota starpposma šķēlumu tabula.
