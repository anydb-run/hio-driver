# hio_fsblock

hio paruoštumo tipo galinių programų bendrasis blokacinis failų variklis, naudojamas Linux `epoll` ir macOS `kqueue`: languojančiai paleidžiamas vienos darbuotojo gijos diskų baseinas, tarp gijų atšaukimo saugūs failų rankenėlės ir `FsDriver` bei `FsExtDriver` bendrasis įgyvendinimas.

Paruoštumo ciklas negali tiesiogiai valdyti paprastų failų, todėl visi potencialiai blokuojantys kvietimai perduodami diskų baseino darbuotojo gijai. Variklius sutelkus vienoje vietoje, dvi galinės programos laiko tik įvykių ciklą ir paruoštumo lentelę, nebeglauso atskirų failų sistemos kodų.

## Pagrindinės savybės

- Tylus disko baseino paleidimas: `FsPool` vienintelę darbo giją sukuria tik atlikus pirmąją failo operaciją; gryname tinklo cikle disko gijos ir žiedo atmintis ne užimamos.
- Ištušinimo kabliukas: `FsPool` implementuoja `hio_trait::AuxDrain` (re-eksportuojamas per `hio_posix::aux`), paregimo ciklas prieš miegą ištuština baigtus elementus.
- Vieno kešos eilutės žiedo langai: branduolys ir darbuotojo gija perduoda užduotis per du 128 B sukeistuvine išlyga vienagamininko / vienavartotojo žiedus; `FsOp`, `SubJob` ir `DoneJob` apriboti viena kešos eilute.
- Atšaukimo saugūs rankenėlės: `BlockFile` bendrina deskriptorių per `Rc<OwnedFd>`, rankenėlėi atmetus, eile esantys veiksmai vis tiek laiko deskriptorių, tik paskutinis savininkas jį iš tikrųjų uždaro.
- Buferiai lieka priskirtame branduolyje: išskaidyti buferiai [hio_slab](https://docs.rs/hio_slab) atkūrimo sargybos atstato ir atleidžia baigus ar atšaukus; palikta apkrova lieka šalia lango ir visada naikinama tame branduolyje, kuriame ji buvo sukurta.
- Bendra failų sutartis: `FsBlockHost` abstraktizuoja galinės programos ciklą ir diskų baseiną, `op` modulis bendrinėmis funkcijomis įgyvendina open/read/write/sync/alloc/advise/stat, katalogų veiksmus, išsklaidytą skaitymą ir rašymą, baitų diapazono rakto ir siekinių veiksmus.
- Priedo rašymo semantika: pridedančių rankenėlių išsklaidytas rašymas eina per `writev`, `O_APPEND` XNU aplinkoje neprarandamas naudojant `pwritev`, o poslinkio parametras neužrašo turimo turinio.
- Platformos skirtumai sutelkti: Linux ir Darwin skirtumai, tokių kaip `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE`, išsaugomi `hio_posix` `cfg` šakose; šis paketas atsako tik už planavimą ir rankenėlių gyvavimo ciklą.

## Savybių vartai

| Savybės pavadinimas | Atidaromi kartu | Naujos galimybės |
| ---------- | -------- | -------------------------------------------------------------- |
| Numatytoji tuščia savybė | Nėra       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Ne-Unix tikslams nei vienas modulis nekompiliuojamas, prekė vis tiek gali būti normaliai sukurta, palengvinant viso darbo ploto skirsnio patikrą.

## Failų išdėstymas

- `src/lib.rs`: modulių organizavimas ir platformos vartai.
- `src/pool.rs`: languojančiai paleidžiamas diskų baseinas, du SPSC žiedai, pateikimas, atšaukimas, atstatymas ir darbuotojo gija.
- `src/file.rs`: `BlockFile` rankenėlė, per atšaukimą bendrinanti deskriptorių.
- `src/op/`: `FsBlockHost`, `file.rs` / `dir.rs` bendrieji `FsDriver`/`FsExtDriver` veiksmai, ir taip pat `macros.rs` `impl_fsblock_file!`, `fs_driver_impl!` bei `fs_ext_driver_impl!`.

## Naudojimas ir sąsajos

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimalus pabudimo rankenėlė: diskų baseinui baigus veiksmą ja pabudinama priskirtas įvykių ciklas.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Sukūrus automatiškai paleidžiama darbuotojo gija; vėlesni failo veiksmai vieningai pateikiami dviem SPSC žiedams.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Diskų baseinas

`FsPool::start` paleidžia vienintelę darbo giją; `submit` ir `submit_batch` grąžina `FsFuture`, o atmetus future operacija atšaukiama. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` ir `worker_qos` atskleidžia veiklos būseną, o `reclaim_idle` atgauna laisvus lizdus.

### Failų rankenėlės

`BlockFile::from_owned_fd` supakuoja deskriptorių, `cloned_fd` eile esantys veiksmai kiekvienas laiko po vieną `Rc<OwnedFd>`, `detach_fd` prieš uždarymą atjungia deskriptorių; `belongs_to` nustato, ar rankenėlė priklauso dabartiniam varikliui.

### Variklio veiksmai

`FsBlockHost` abstrahuoja galinio sluoksnio ciklą ir diskų poolą; `hio_fsblock::op` bendrieji funkcijos `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` ir kt. pateikia prašymus į poolą ir grąžina pilnus `FsDriver`/`FsExtDriver` įgyvendinimus. `run_fd_blocking` leidžia uždėklei, laikant `Rc<OwnedFd>`, pereiti į darbo giją, o `file_target` pirma patikrina rankelės savininką, tada gauna deskryptorių.

Operacijos, grąžinančios `()` arba `bool`, vykdomos per `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` – jų deskriptorių versijos): rezultatas grąžinamas kartu su užbaigtu elementu, todėl atskiro rezultato lizdo nebeskiriama.

Skaidantiesiems skaitymams ir rašymams buferiai tiesiogiai suskaidomi į baseino segmentų lentelę; segmentų lentelės išdėstymas atitinka branduolio `iovec`, o vektoriams, viršijantiems eilutės turinio dydį, nebesukuriama tarpinė griežinėlių lentelė.
