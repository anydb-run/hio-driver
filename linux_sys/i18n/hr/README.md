# hio_linux_sys

Temelj Linux-specifičnih sustavnih primitiva hio runtimea, koji zajednički koriste backend na temelju dovršavanja (`io_uring`) i backend na temelju spremnosti (`epoll`): otkrivanje topologije, monoton sat, jezgrni TLS, skupno skeniranje direktorija, izvedba procesa, anonima zajednička memorija, signalni sustav, te praćenje datoteka i procesa temeljeno na `inotify` i `pidfd`.

Mehanizmi dovršavanja dva Linux backenda razlikuju se, ali ležeći pozivi sustava gotovo su identični. Ovi primitivi centralizirani su na jednom mjestu; backend zadržava samo event loop i vezu ugovora, a razlike jezgre izražene su putem `cfg` i gate značajki.

## Ključne značajke

- Topologija se pročitava u jednom prolazu: `probe_cpu_li` čita samo afinitetnu masku i sysfs atribute koje prijavljuje jezgra; cpuset kontejnera i ograničenja `taskset` automatski se primjenjuju; velike i male jezgre, NUMA čvorovi i SMT grupe analiziraju se odjednom, a `LinuxTopo` i `LinuxClock` izravno implementiraju `Topology` i `Clock`.
- Vezanje jezgre i sat razdvojeni su: `pin_current` postavlja afinitetnu masku i strategiju memorije, `confine_current` ograničava nit na skup CPU-jeva čuvajući elastičnost raspoređivanja, `pin_verify` provjerava je li trenutna nit vezana isključivo na ciljani CPU, a `mono_now_ns` čita nanosekunde s `CLOCK_MONOTONIC`.
- Izravno preslikavanje jezgrenog TLS-a na jezgreni ABI: `TlsCryptoInfo` i tri strukture ključeva zapisa raspoređene su bajt po bajt prema `linux/tls.h`, a njihove veličine, poravnanje i pomaci provjeravaju se tvrdnjama na vrijeme kompajliranja. Bajtovi ključeva brišu se volatile zapisom pri destrukciji. `probe_kernel_tls` jednom sprema rezultat detekcije u predmemoriju procesa; `install_ktls_stream` odbija nestrimske deskriptore, a zatim ih proslijeđuje funkciji `install_ktls_key`. Nakon uspjeha nastoji uključiti `TLS_TX_ZEROCOPY` (jezgreni `TLS_TX_ZEROCOPY_RO`, 5.19+) i `TLS_RX_EXPECT_NO_PAD` (6.0+); odbijanje na starijim jezgrama ne utječe na instalaciju.
- Signalni sustav procesne razine: `sigaction` procesor samo inkrementira bez-zaključni generacijski brojač i piše u registrirani opisnik buđenja; `LinuxSignalState` generacijski latchira dostavu u bit izravanja, a `0 -> 1` instalacija i `1 -> 0` povratak dijele jednu procesnu obradu.
- Jednoprolazno skeniranje direktorija: `read_dir_bulk` ciklički poziva `getdents64` na jednom deskriptoru direktorija, a za svaki unos dopunjava metapodatke pozivom `statx` na istom deskriptoru; na starijim jezgrama vraća se na `fstatat`. Međuspremnik za skupove obavlja se putem podatka lokalnog za svaku nit, a dodjeljuje i briše se samo prvi put. `volume_info` procjenjuje raspoloživi prostor i osjetljivost na velike i male slova pomoću `statfs` i `FS_IOC_GETFLAGS`.
- Izvedba procesa bez utrke: pretraga putanje, spajanje okruženja, kodiranje parametara, provjera naslijeđenih deskriptora i povezivanje standardnih tokova završava se prije `fork`-a; kći proces koristi isključivo pozive sustava sigurne za asinkronske signale, neuspjeh `execve`-a prenosi se kroz close-on-exec kanal za greške i kći se oporavi.
- Zapečaćena anonima zajednička memorija: `shm_create` rezervira putem `memfd_create` i zapečaćava s `F_SEAL_SHRINK`, izbjegavajući sukobljavanje imena u `/dev/shm` i ostatke srušenih procesa; `shm_from_raw` prije preuzimanja vlasništva provjerava valjanost deskriptora.
- Nadzor s jednim deskriptorom: `LinuxDirWatch` drži samo jedan neblokirajući `inotify` deskriptor i jedan identifikator jezgrenog nadzora; nazivi događaja tumače se po izvirnim bajtovima. `open_pidfd` i `reap_pidfd` koriste `pidfd` za čekanje izlaska podprocesa, na starijim jezgrama se vraća na `waitpid`. Viška čekanja na istom ručki registriraju se zasebno, a poništavanje poništava samo tekuću registraciju; ako prenošenje vodstva pri upitivanju nije dovršeno, upravljanje se prenosi sljedećem živom čekaču prema registriranom tokenu.

## Gate značajki

| Naziv značajke | Aktivira i    | Nove mogućnosti                                                                                |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Zadana prazna značajka | Nema              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) i modul `topo` (topologija, veza s jezgrama, `parse_cpu_list`, monotoni sat) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Nema               | Modul `ktls`: konstante `SOL_TLS`, `TCP_ULP` i `TLS_*`, strukture ključeva zapisa, `probe_kernel_tls`, `install_ktls_stream` i `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` i ponovno izvezena `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

Za ciljeve koji nisu Linux ne kompajlira se nijedan modul, no crate se i dalje može normalno izgraditi, što olakšava provjeru presjeka cijelog radnog prostora.

## Raspored datoteka

- `src/lib.rs`: organizacija modula i gate značajki.
- `src/topo.rs`: maske afiniteta, analiza velikih i malih jezgara te NUMA-a iz sysfs-a, veza s jezgrama, jednoprolazni `parse_cpu_list` bez dodjele memorije, trenutačna CPU, `LinuxTopo`, `LinuxClock` i `mono_now_ns`.
- `src/eventfd.rs`: kreiranje i ispraznjavanje brojača buđenja zajedničkih za dva Linux backenda.
- `src/volume.rs`: detekcija geometrije bloka volumena i foldinga veličine slova, zajednička za batch skeniranje direktorija i snapshot montaže.
- `src/ktls.rs`: konstante jezgrenog TLS-a, strukture ključeva zapisa, `probe_kernel_tls`, `install_ktls_stream` i `install_ktls_key` (značajka `ktls`).
- `src/signal.rs`: `sigaction` procesor, slotovi opisnika buđenja, procesni registar i signalne ručke (`signal` značajka).
- `src/fs_bulk.rs`: `getdents64` batch skeniranje i `statx` metapodaci (`fs` značajka).
- `src/proc.rs`: izvedba `fork`/`execve` bez utrke, bijela lista deskriptora i dostava signala (`proc` značajka).
- `src/shm.rs`: alokacija, uvoz i mapiranje `memfd` zapečaćene zajedničke memorije (`shm` značajka).
- `src/watch.rs`: `inotify` nadzor direktorija, `pidfd` čekanje na izlaz procesa i maska za anketiranje sirovih deskriptora (značajka `watch`); `drive_dir_watch`, `wait_proc_exit` i `wait_raw_fd` objedinjuju preostale razlike u tijeku čekanja između dvaju Linux pozadinskih sustava.
- `src/mount.rs`: snimka `/proc/self/mountinfo`, poredana razlika i nadzor montiranja putem `LinuxMountWatch` (značajka `watch`).

## Korištenje i sučelje

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Vraća samo logičke jezgre koje dopušta jezgrna afinitetna maska; cpuset kontejnera i taskset automatski se primjenjuju.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Vezanje trenutne niti i ponovno čitanje za provjeru.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotone nanosekunde, proizvoljni početak, uspoređuj samo s čitanjima istog sata.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologija i sat

`probe_cpu_li` vraća dopuštene logičke jezgre; `LinuxTopo` i `LinuxClock` implementiraju `Topology` i `Clock` za respektivno. `pin_current` veže nit, `confine_current` ograničava nit na skup jezgri čuvajući elastičnost raspoređivanja, `pin_verify` provjerava ponovnim čitanjem.

### Jezgrni TLS

`TlsCryptoInfo` te ključevi za prijenos i primanje zapisa raspoređeni su prema `linux/tls.h`. `probe_kernel_tls` jednom sprema rezultat detekcije u predmemoriju, a `install_ktls_stream` najprije provjerava strimski deskriptor, nakon čega `install_ktls_key` instalira ključ na utičnicu.

### Praćenje direktorija i procesa

`LinuxDirWatch::open` stvara `inotify` nadzor, a `drain_event_li` tumači događaje po izvirnim bajtovima; `open_pidfd` i `reap_pidfd` čekaju izlazak podprocesa, na starijim jezgrama se vraća na `waitpid`. Kada se zatvori ručka koja upitno koristi zajednički deskriptor, primijenit će se buđenje i vratiti status zatvaranja; poništavanje jezgrenog nadzora odvija se prije bilo kakvog povratnog poziva buđenja, a ponovno pokretanje nadzora za isti put u povratnom pozivu ostaje valjano.

### Zajednička memorija

`shm_create` rezervira putem `memfd_create` i zapečaćava s `F_SEAL_SHRINK`, `shm_from_raw` prije preuzimanja deskriptora provjerava valjanost.
