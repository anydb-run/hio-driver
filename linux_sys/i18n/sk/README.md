# hio_linux_sys

Základná vrstva Linuxových systémových prím pre runtime hio, zdieľaná dokončovacím backendom `io_uring` aj pripravenostným backendom `epoll`: topologické preskúmanie, monotónne hodiny, jadro TLS, hromadné skenovanie adresárov, odvodenie procesov, anonymná zdieľaná pamäť, signálový mechanizmus a monitorovanie súborov a procesov na báze `inotify` a `pidfd`.

Dva Linuxové backendy majú odlišné dokončovacie mechanizmy, ale základné systémové volania sú takmer identické. Tieto prímy sú centralizované na jednom mieste, backendy si ponechávajú len event loop a viazanie kontraktov; rozdiely v jadre vyjadruje `cfg` a feature gate.

## Hlavné vlastnosti

- Topológia sa načíta naraz: `probe_cpu_li` číta len afinitnú masku a vlastnosti sysfs reportované jadrom, obmedzenia kontajnerového cpuset a `taskset` platia automaticky; veľké a malé jadrá, NUMA uzly a SMT skupiny rovnakého jadra sa analyzujú spolu, `LinuxTopo` a `LinuxClock` priamo implementujú `Topology` a `Clock`.
- Viazanie jadier a hodiny sú oddelené: `pin_current` nastaví afinitnú masku a stratégiu pamäte, `confine_current` obmedzí vlákno na skupinu CPU s ponechaním flexibility plánovania, `pin_verify` overí, či sa aktuálne vlákno viaže len na cieľové CPU, `mono_now_ns` číta `CLOCK_MONOTONIC` v nanosekundách.
- Jadrové TLS mapuje ABI jadra priamo: `TlsCryptoInfo` a tri štruktúry kľúčov záznamov sú usporiadané bajt po bajte podľa `linux/tls.h`; veľkosť, zarovnanie a posuny sa overujú kompilačnými aserciami, bajty kľúčov sa pri deštrukcii nulujú volatile zápisom. `probe_kernel_tls` si v procese jednorazovo vyrovná výsledky detekcie; `install_ktls_stream` odmietne neprúdový popisovač a prejde na `install_ktls_key`, po úspechu podľa možnosti zapne `TLS_TX_ZEROCOPY` (v jadre `TLS_TX_ZEROCOPY_RO`, 5.19+) a `TLS_RX_EXPECT_NO_PAD` (6.0+); odmietnutie v starších jadrách neovplyvní inštaláciu.
- Procesový signálový mechanizmus: spracovateľ `sigaction` len inkrementuje bezuzemkovú generačnú hodnotu a zapisuje do registrovaného wake-up deskriptora; `LinuxSignalState` podľa generácie uchováva doručenie do čakajúcich bitov, inštalácia `0 -> 1` a obnovenie `1 -> 0` zdieľajú jedno procesové rozporiadenie.
- Jednoprechodové skenovanie adresára: `read_dir_bulk` opakovane volá `getdents64` na jednom popisovači adresára a pre každý záznam doplní metadáta pomocou `statx` na tom istom popisovači; v starších jadrách sa prejde na `fstatat`. Vyrovnávacia pamäť pre dávkové operácie sa opätovne využíva na úrovni vlákna a alokuje sa a vynuluje iba pri prvom použití. `volume_info` určuje dostupný priestor a spracovanie veľkosti písmen pomocou `statfs` a `FS_IOC_GETFLAGS`.
- Odvodenie procesov bez pretekania: vyhľadávanie cesty, zlúčenie prostredia, kódovanie parametrov, overenie dedičenských deskriptorov a pripojenie štandardných prúdov sa vykonajú pred `fork`; dcérsky proces používa len asynchrónne signálové bezpečné systémové volania, zlyhanie `execve` sa vráti cez close-on-exec chybový potok a dcérsky proces sa zlikviduje.
- Utesnená anonymná zdieľaná pamäť: `shm_create` alokuje cez `memfd_create` a utesi `F_SEAL_SHRINK`, čím sa eliminujú menovacie kolízie a reziduí po páde v `/dev/shm`; `shm_from_raw` pred prevzatím vlastníctva skontroluje platnosť deskriptora.
- Jednoduché deskriptorové počúvanie: `LinuxDirWatch` drží iba jeden neblokujúci deskriptor `inotify` a jeden identifikátor watch jadra; názvy udalostí sa analyzujú ako pôvodné bajty; `open_pidfd` a `reap_pidfd` čakajú na ukončenie podprocesov pomocou `pidfd`, pri starších jadrách sa prepína na `waitpid`. Viaceré čakania na rovnakom handle sa registrujú samostatne a zrušenie odvolá iba aktuálnu registráciu; kým sa nedokončí odovzdanie vedenia pollingov, registrácia sa podľa tokenu prenáša na ďalšieho aktívneho čakajúceho.

## Bránenie funkcií

| Názov funkcie | Spojené zapnutie | Nové schopnosti |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Predvolané prázdné funkcionality | žiadne | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) a modul `topo` (topológia, viazanie na jadrá, `parse_cpu_list`, monotónne hodiny) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls`    | žiadne | Modul `ktls`: konštanty `SOL_TLS`, `TCP_ULP`, `TLS_*`, štruktúry kľúčov záznamov, `probe_kernel_tls`, `install_ktls_stream` a `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw` |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` a opätovne exportovaný `POSIX_SUPPORTED` |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

Pre ciele mimo Linuxu sa nekomponuje žiadny modul; crate sa napriek tomu dá normálne zostaviť, čo umožňuje kontrolovať celé pracovné priestory pomocou rezov.

## Štruktúra súborov

- `src/lib.rs`: organizácia modulov a bránenie funkcií.
- `src/topo.rs`: masky affinity, analýza veľkých a malých jadier a NUMA zo sysfs, viazanie na jadrá, jednoprechodová `parse_cpu_list` bez alokácie, aktuálne CPU, `LinuxTopo`, `LinuxClock` a `mono_now_ns`.
- `src/eventfd.rs`: vytvorenie a vyčistenie wake-up počítadla zdieľaného dvomi Linuxovými backendmi.
- `src/volume.rs`: bloková geometria zväzku a detekcia case folding, zdieľané pre hromadné skenovanie adresárov a snapshot montáže.
- `src/ktls.rs`: konštanty jadrového TLS, štruktúry kľúčov záznamov, `probe_kernel_tls`, `install_ktls_stream` a `install_ktls_key` (funkcionalita `ktls`).
- `src/signal.rs`: spracovateľ `sigaction`, sloty wake-up deskriptorov, procesový registr a signálové úchyty (feature `signal`).
- `src/fs_bulk.rs`: hromadné skenovanie `getdents64` a metadáta `statx` (feature `fs`).
- `src/proc.rs`: odvodenie `fork`/`execve` bez pretekania, biela lista deskriptorov a doručovanie signálov (feature `proc`).
- `src/shm.rs`: alokácia, import a mapovanie utesnenej zdieľanej pamäte `memfd` (feature `shm`).
- `src/watch.rs`: sledovanie adresárov pomocou `inotify`, čakanie na ukončenie procesu pomocou `pidfd` a maska dopytovania surového deskriptora (funkcia `watch`); `drive_dir_watch`, `wait_proc_exit` a `wait_raw_fd` zhromažďujú jediné zostávajúce rozdiely v priebehu čakania medzi dvoma Linux backendmi.
- `src/mount.rs`: snímka `/proc/self/mountinfo`, zoradený rozdiel a počúvanie montáží pomocou `LinuxMountWatch` (funkcionalita `watch`).

## Použitie a rozhranie

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Vráti len logické jadrá povolené jadrovou afinitnou maskou; obmedzenia kontajnerového cpuset a taskset platia automaticky.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Viaže aktuálne vlákno a overí spätným čítaním.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotónne nanosekundové hodiny; počiatok je ľubovoľný, porovnanie len s čítaniami z tých istých hodín.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topológia a hodiny

`probe_cpu_li` vráti povolené logické jadrá; `LinuxTopo` a `LinuxClock` implementujú resp. `Topology` a `Clock`. `pin_current` viaže vlákno, `confine_current` obmedzí vlákno na skupinu jadier s ponechaním flexibility plánovania, `pin_verify` overí spätným čítaním.

### Jadro TLS

`TlsCryptoInfo` a kľúče odosielaných aj prijímaných záznamov sú usporiadané podľa `linux/tls.h`; `probe_kernel_tls` si jednorazovo vyrovná výsledky detekcie, `install_ktls_stream` najprv overí prúdový popisovač a následne `install_ktls_key` nainštaluje kľúč na soket.

### Monitorovanie adresárov a procesov

`LinuxDirWatch::open` vytvorí počúvanie `inotify` a `drain_event_li` analyzuje udalosti ako pôvodné bajty; `open_pidfd` a `reap_pidfd` čakajú na ukončenie podprocesov, pri starších jadrách sa prepína na `waitpid`. Keď sa zatvorí handle, ktorý práve pollinguje zdieľaný deskriptor, príde prebudenie a vráti sa stav zatvorenia; odhlásenie počúvania jadra prebehne pred akoukoľvek prebudiacou spätnou výzvou a opätovné spustenie počúvania rovnakej cesty v spätnej výzve zostane platné.

### Zdieľaná pamäť

`shm_create` alokuje cez `memfd_create` a utesi `F_SEAL_SHRINK`, `shm_from_raw` pred prevzatím deskriptora skontroluje platnosť.
