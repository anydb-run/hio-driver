# hio_linux_sys

Az hio futtató Linuxra szűkült rendszerprimitív alapvetése, amelyet az `io_uring` befejezésorientált és az `epoll` készenlésjelző háttérfolyamatok egyaránt használnak: topológiafeltárás, monoton óra, mag TLS, könyvtár-kötet-olvasás, folyamatteremtés, névtelen közös memória, jelzési motor, valamint az `inotify` és `pidfd` alapú fájl- és folyamatafigyelés.

A két Linux háttérfolyamat befejezésmechanizmusa eltér, de az alapszintű rendszerhívások szinte azonosak. Ezeket a primitíveket egy központi pontba koncentráljuk; a háttérfolyamatok csupán az eseménykör és a szerződési kötés megtartására szorulnak, a mageltéréseket pedig a `cfg` és a feature-gate fejezi ki.

## Alapvető jellemzők

- A topológia egyetlen olvasással lekérdezhető: a `probe_cpu_li` kizárólag a mag által jelentett afinítási maszkot és a sysfs-tulajdonságokat olvassa; a konténer cpuset- és a `taskset`-korlátok természetesen érvénybe lépnek. A nagy/kis magok, a NUMA-csúcsok és az SMT-azonos magcsoportok együttesen feloldódnak, a `LinuxTopo` és a `LinuxClock` közvetlenül implementálja a `Topology` és a `Clock` interfészeket.
- A magkötés és az óra elkülönítése: a `pin_current` afinítási maszkot és memóriastratégiát állít be, a `confine_current` egy magcsoportra korlátozza a szálát, miközben fenntartja az ütemezési rugalmasságot, a `pin_verify` ellenőrzi, hogy a jelenlegi szál kizárólag a cél-CPU-hoz van-e kötve, a `mono_now_ns` pedig a `CLOCK_MONOTONIC` nanoszekundumos értékét olvassa.
- A kernel TLS a kernel ABI-ját változatlanul tükrözi: a `TlsCryptoInfo` és a három rekordkulcs-struktúra a `linux/tls.h` szerinti bájtonkénti elrendezést követi; méretüket, igazításukat és eltolásukat fordítási idejű állítások ellenőrzik, a kulcsbájtokat a destrukció során volatile írással nullázzák. A `probe_kernel_tls` a folyamaton belül egyetlen alkalommal gyorsítótárazza a felderítési eredményt; az `install_ktls_stream` a nem stream jellegű leírók elutasítása után átadja az `install_ktls_key`-nek, sikeres befejezéskor minden erőfeszítéssel bekapcsolja a `TLS_TX_ZEROCOPY`-t (kernel: `TLS_TX_ZEROCOPY_RO`, 5.19+) és a `TLS_RX_EXPECT_NO_PAD`-ot (6.0+); a régi kernelben történő elutasítás nem befolyásolja a telepítést.
- Folyamatszintű jelzési motor: a `sigaction` kezelő kizárólag zárolás nélküli generációs számlálót emel, és írásba hoz a regisztrált ébresztési leíróba; a `LinuxSignalState` generációnként láncon tartja a szállításokat a feldolgozásra váró bitre, a `0 -> 1` telepítés és a `1 -> 0` visszaállítás közös folyamatkezelési eljárást használ.
- Egyetlen áthaladásos könyvtárszkennelés: a `read_dir_bulk` egyetlen könyvtárleíróon ciklikusan meghívja a `getdents64`-et, minden bejegyzés metaadatait ugyanazon leíró `statx`-ével egészíti ki; régi kernelben `fstatat`-ra esik vissza. A tömbpuffert a szálak lokálisan újrahasznosítják, és csak első alkalommal foglalnak ki, illetve nulláznak. A `volume_info` a `statfs` és az `FS_IOC_GETFLAGS` alapján állapítja meg a szabad helyet és a kis- és nagybetűk összevonását.
- Versenyfeltétel-mentes folyamatteremtés: a kereshető útvonalak, a környezet ötvözése, a paraméterek kódolása, az örökölt leírók ellenőrzése és a standard csatornák bekötése mind a `fork` előtt megtörténik; a gyermekfolyamat kizárólag aszinkron jelzésbiztos rendszerhívásokat futtasson, az `execve` hiba pedig a close-on-exec hibacsöven keresztül adódik vissza, majd a gyermekfolyamatot begyűjtjük.
- Tömített névtelen közös memória: a `shm_create` a `memfd_create`-tel juttat, és `F_SEAL_SHRINK`-kel tömít, elkerülve a `/dev/shm` névütközéseket és a crash-maradványokat; a `shm_from_raw` a birtoklás átvehetősége előtt előbb teszteli a leíró érvényességét.
- Egyetlen leíró figyelése: a `LinuxDirWatch` csupán egy nem blokkoló `inotify` leírót és egy mag watch azonosítót tart fenn; az eseményneveket az eredeti bájtok szerint értelmezi. Az `open_pidfd` és a `reap_pidfd` a `pidfd` segítségével várakozik a gyermekfolyamat befejeződésére, régi magok esetén `waitpid`-re esik vissza. Ugyanazon fogantyún több várakozás is regisztrálható, a lemondás csak az aktuális regisztrációt vonja vissza; ha a lekérdezési vezetés átadása nincs befejezve, a regisztrált tokenek alapján a következő élőlévő várakozónak adódik át.

## Feature-gate

| Feature név    | Együtt engedélyezve         | Új képesség                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Alapértelmezett üres feature | Nincs              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) és a `topo` modul (topológia, maghoz kötés, `parse_cpu_list`, monoton óra) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Nincs               | `ktls` modul: `SOL_TLS`, `TCP_ULP`, `TLS_*` konstansok, rekordkulcs-struktúrák, `probe_kernel_tls`, `install_ktls_stream` és `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` és az újrakivont `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

Linuxon kívüli célok esetén egyetlen modul sem kerül fordításra, a crate viszont továbbra is normálisan építhető, ami megkönnyíti a teljes munkaterület szeletelt ellenőrzését.

## Fájlelrendezés

- `src/lib.rs`: modul-szervezés és feature-gate.
- `src/topo.rs`: affinitási maszk, a sysfs nagy- és kismagos felépítésének valamint a NUMA érzékelése, maghoz kötés, egyetlen bejárású, nullamemória-allokációs `parse_cpu_list`, az aktuális CPU, `LinuxTopo`, `LinuxClock` és `mono_now_ns`.
- `src/eventfd.rs`: a két Linux háttérfolyamat által közösen használt ébresztőszámláló létrehozása és ürítése.
- `src/volume.rs`: kötet blokkmérlet és betűnagyság-egybenolvadás-felderítés, a kötetes könyvtárascan és a mount-snapshot közös használatára.
- `src/ktls.rs`: kernel-TLS-állandók, rekordkulcs-szerkezetek, `probe_kernel_tls`, `install_ktls_stream` és `install_ktls_key` (`ktls` feature).
- `src/signal.rs`: `sigaction` kezeltő, ébresztési leíró helyfoglalás, folyamat-szintű nyilvántartás és jelzési kezeli (a `signal` feature).
- `src/fs_bulk.rs`: `getdents64` kötetes scan és `statx` metaadat (a `fs` feature).
- `src/proc.rs`: versenyfeltétel-mentes `fork`/`execve` folyamatteremtés, leíró-fehőlista és jelzési szállítás (a `proc` feature).
- `src/shm.rs`: `memfd` tömített közös memória juttatás, importálás és leképezés (a `shm` feature).
- `src/watch.rs`: `inotify` könyvtárfigyelés, `pidfd` folyamatkilépésre való várakozás és nyers leíró poll maszk (`watch` funkció); a `drive_dir_watch`, a `wait_proc_exit` és a `wait_raw_fd` vonja össze a két Linux-háttér várakozási folyamataiban már csak fennmaradó különbségeket.
- `src/mount.rs`: a `/proc/self/mountinfo` pillanatképe, rendezett differenciálás és a `LinuxMountWatch` csatolásfigyelő (`watch` feature).

## Használat és interfész

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Csak a mag afinítási maszkjával megengedett logikai magokat adja vissza; a konténer cpuset és a taskset természetesen érvénybe lép.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // A jelenlegi szál kötése, és visszaolvasásos ellenőrzés.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monoton nanoszekundumos óra, eredet tetszőleges, csak ugyanazon óra méréseivel összehasonlítható.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topológia és óra

A `probe_cpu_li` a megengedett logikai magokat adja vissza; a `LinuxTopo` és a `LinuxClock` a `Topology` és a `Clock` interfészeket implementálja. A `pin_current` a szál kötése, a `confine_current` egy magcsoportra korlátozza a szál, miközben fenntartja az ütemezési rugalmasságot, a `pin_verify` visszaolvasva ellenőrzi.

### Mag TLS

A `TlsCryptoInfo` és a küldési/fogadási rekordkulcsok a `linux/tls.h` szerinti elrendezést követik; a `probe_kernel_tls` egyetlen felismerési eredményt gyorsítótáraz, az `install_ktls_stream` először a stream-kezelőt ellenőrzi, majd az `install_ktls_key` telepíti a kulcsot a szoketre.

### Könyvtár- és folyamatafigyelés

A `LinuxDirWatch::open` létrehozza az `inotify` figyelést, a `drain_event_li` az eseményeket az eredeti bájtok szerint értelmezi; az `open_pidfd` és a `reap_pidfd` a gyermekfolyamat befejeződésére várakozik, régi magok esetén `waitpid`-re esik vissza. Ha a megosztott leírónak a lekérdezését végző fogantyút bezárják, ébresztést kap és bezárási állapotot jelez; a mag figyelés felmondása minden ébresztési hívás előtt megtörténik, így a hívásban azonos útvonalú figyelés újranyitása érvényben marad.

### Közös memória

A `shm_create` a `memfd_create`-tel juttat és `F_SEAL_SHRINK`-kel tömít, a `shm_from_raw` a leíró átvevés előtt ellenőrzi annak érvényességét.
