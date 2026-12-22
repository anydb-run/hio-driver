# hio_linux_sys

Základní vrstva linuxových systémových primitiv pro hio runtime, sdílená jak dokonovacím `io_uring` backendem, tak readiness `epoll` backendem: detekce topologie, monotonní hodiny, jádrový TLS, hromadné skenování adresářů, derivace procesů, anonymní sdílená paměť, signálový modul a monitorování souborů a procesů pomocí `inotify` a `pidfd`.

Dva linuxové backends mají odlišný mechanismus dokončení, ale systémová volání na spodní úrovni jsou téměř identická. Primitiva jsou centralizována na jednom místě – backends si ponechávají pouze udalostní cyklus a vazbu na kontrakt, rozdíly mezi jádry se vyjadřují pomocí `cfg` a feature gate.

## Klíčové vlastnosti

- Topologie se přečte najednou: `probe_cpu_li` čte pouze afinitní masky a sysfs atributy hlášené jádrem, limity kontejnerového cpuset a `taskset` se tak přirozeně aplikují; big.LITTLE jádra, NUMA uzly i SMT vrstvy se parsuji současně, `LinuxTopo` a `LinuxClock` přímo implementují `Topology` a `Clock`.
- Separace CPU pinning a hodin: `pin_current` nastaví afinitní masku a pamětovou strategii, `confine_current` omezí vlákno na sadu CPU s flexibilitou plánování, `pin_verify` ověří, zda je aktuální vlákno vázáno pouze na cílové CPU, `mono_now_ns` přečte `CLOCK_MONOTONIC` v nanosekundách.
- Jádrový TLS přímo mapuje jádrové ABI: `TlsCryptoInfo` a tři struktury klíčů záznamů jsou uspořádány po bytech podle `linux/tls.h`; velikost, zarovnání a posuny ověřují kompilační aserce. Bajty klíčů se při destrukci vynulují pomocí volatile zápisu. `probe_kernel_tls` uloží výsledek detekce do mezipaměti procesu jednorázově; `install_ktls_stream` po odmítnutí nestreamového deskriptoru předá požadavek do `install_ktls_key`. Po úspěchu se pokusí povolit `TLS_TX_ZEROCOPY` (jádrové `TLS_TX_ZEROCOPY_RO`, 5.19+) a `TLS_RX_EXPECT_NO_PAD` (6.0+); odmítnutí starším jádrem instalaci neovlivní.
- Procesový signálový modul: `sigaction` handler pouze inkrementuje bezzámkové generační počítadlo a zapíše do registrovaného probuzovacího deskriptoru; `LinuxSignalState` podle generace zapíše dodání do čakacích bitů, instalace `0 -> 1` a obnovení `1 -> 0` sdílejí jediný procesový handler.
- Skenování adresáře v jednom průchodu: `read_dir_bulk` opakovaně volá `getdents64` na jediném deskriptoru adresáře; metadata každého záznamu doplní `statx` na témže deskriptoru, u starších jader se přechází na `fstatat`. Vrstvená vyrovnávací paměť se znovu používá mezi vlákny a alokuje se a vynuluje pouze při prvním použití. `volume_info` určuje dostupný prostor a skládání velkých a malých písmen pomocí `statfs` a `FS_IOC_GETFLAGS`.
- Derivace procesů bez závodních podmínek: vyhledávání cest, sloučení prostředí, kódování argumentů, validace dědívaných deskriptorů a napojení standardních proudů se provede před `fork`; dceřiný proces volá pouze asynchronně signálově bezpečné systémová volání, selhání `execve` se vrací přes close-on-exec chybový pipe a dceřiný proces se sbírá.
- Zapečetěná anonymní sdílená paměť: `shm_create` alokuje pomocí `memfd_create` a zapečetí `F_SEAL_SHRINK`, čímž se vyhná kolizím jmen v `/dev/shm` a zbytkům po pádu; `shm_from_raw` před převzetím vlastnictví nejprve zkontroluje platnost deskriptoru.
- Sledování jednoho deskriptoru: `LinuxDirWatch` drží pouze jeden neblokující deskriptor `inotify` a jeden identifikátor sledování jádra, názvy událostí se analyzují podle původních bajtů; `open_pidfd` a `reap_pidfd` čekají pomocí `pidfd` na ukončení podprocesů, u starších jader přejí na `waitpid`. Více čekání na stejném popisku se registruje samostatně, zrušení odvolá pouze danou registraci; pokud předání iniciativy při polling není dokončeno, podle registračního tokenu se předá dalšímu aktivnímu čekajícímu.

## Feature gate

| Název feature | Souvisle aktivuje | Přidané funkce                                                                                   |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Výchozí prázdná funkčnost | Ne              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) a modul `topo` (topologie, vazba na jádro, `parse_cpu_list`, monotónní hodiny) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Ne               | Modul `ktls`: konstanty `SOL_TLS`, `TCP_ULP`, `TLS_*`, struktury klíčů záznamů, `probe_kernel_tls`, `install_ktls_stream` a `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` a znovu exportované `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

Pro ne-linuxové cíle se nekompiluje žádný modul; crate lze i nadále normálně sestavit, což usnadňuje kontrolu řezů v celém pracovním prostoru.

## Rozložení souborů

- `src/lib.rs`: organizace modulů a feature gate.
- `src/topo.rs`: maska affinity, analýza velkých a malých jader a NUMA ze sysfs, vazba na jádro, jednopřechodový `parse_cpu_list` bez alokace, aktuální CPU, `LinuxTopo`, `LinuxClock` a `mono_now_ns`.
- `src/eventfd.rs`: vytvoření a vyprazdňování probuzovacího počítadla sdíleného oběma linuxovými backends.
- `src/volume.rs`: detekce blokové geometrie svazku a case-folding, sdíleno hromadným skenováním adresářů a snímkem připojení.
- `src/ktls.rs`: Konstanty TLS jádra, struktury klíčů záznamů, `probe_kernel_tls`, `install_ktls_stream` a `install_ktls_key` (vlastnost `ktls`).
- `src/signal.rs`: `sigaction` handler, sloty probuzovacích deskriptorů, procesový rejstřík a signálové úchyty (feature `signal`).
- `src/fs_bulk.rs`: hromadné skenování přes `getdents64` a metadata přes `statx` (feature `fs`).
- `src/proc.rs`: bezzávodné `fork`/`execve` derivace, bílá lista deskriptorů a dodávání signálů (feature `proc`).
- `src/shm.rs`: alokace, import a mapování zapečetěné `memfd` sdílené paměti (feature `shm`).
- `src/watch.rs`: `inotify` sledování adresářů, čekání na ukončení procesu pomocí `pidfd` a maska pro pollování surového deskriptoru (funkce `watch`); `drive_dir_watch`, `wait_proc_exit` a `wait_raw_fd` shromažďují zbývající rozdíly v postupech čekání mezi dvěma linuxovými backendy.
- `src/mount.rs`: Snímek `/proc/self/mountinfo`, seřazený rozdíl a sledování připojení `LinuxMountWatch` (vlastnost `watch`).

## Použití a rozhraní

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Vrací pouze logická jádra povolená jádrem afinitní maskou, limity kontejnerového cpuset a taskset se aplikují přirozeně.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Váže aktuální vlákno a provede zpětné ověření.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotonní nanosekundové hodiny, počátek libovolný, srovatelné pouze s četby stejného hodinného zdroje.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologie a hodiny

`probe_cpu_li` vrátí povolená logická jádra; `LinuxTopo` a `LinuxClock` implementují resp. `Topology` a `Clock`. `pin_current` váže vlákno, `confine_current` omezí vlákno na sadu jader s flexibilitou plánování, `pin_verify` provede zpětné ověření.

### Jádrový TLS

`TlsCryptoInfo` a klíče záznamů pro příjem a odesílání mají rozvržení dle `linux/tls.h`; `probe_kernel_tls` ukládá do mezipaměti výsledek jednoho průzkumu, `install_ktls_stream` nejprve ověří streamový popisovač a teprve poté `install_ktls_key` nainstaluje klíč na soketu.

### Monitorování adresářů a procesů

`LinuxDirWatch::open` vytvoří sledování `inotify`, `drain_event_li` analyzuje události podle původních bajtů; `open_pidfd` a `reap_pidfd` čekají na ukončení podprocesů, u starších jader přejí na `waitpid`. Popisek, který právě provádí polling sdíleného deskriptoru, po zavření obdrží probuzení a vrátí stav uzavření; odhlášení sledování jádra proběhne před jakýmkoli zpětným voláním probuzení a opětovné spuštění sledování stejné cesty v tomto zpětném volání zůstává platné.

### Sdílená paměť

`shm_create` alokuje pomocí `memfd_create` a zapečetí `F_SEAL_SHRINK`, `shm_from_raw` před převzetím deskriptoru nejprve zkontroluje jeho platnost.
