# hio_linux_sys

Fundamentul de primitive de sistem exclusive Linux pentru timpul de rulare hio, partajat de backendul complet bazat pe `io_uring` și backendul de gatașe bazat pe `epoll`: detectarea topologiei, ceasul monoton, TLS-ul de nucleu, scanarea în masă a directorului, derivarea de procese, memoria partajată anonimă, motorul de semnale, precum și monitorizarea fișierelor și a proceselor bazată pe `inotify` și `pidfd`.

Cele două backend-uri Linux au mecanisme de finalizare diferite, dar apelurile de sistem de sub ele sunt aproape identice. Aceste primitive sunt centralizate într-un singur loc; backend-urile păstrează doar bucla de evenimente și legarea contractelor, iar diferențele de nucleu sunt exprimate prin `cfg` și porțile de funcții.

## Caracteristici principale

- Topologia este citită integral într-o singură tură: `probe_cpu_li` citește doar masca de afinitate raportată de nucleu și atributele sysfs; restricțiile cpuset ale contenerului și cele ale `taskset` se aplică implicit. Nucleele mari/mici, nodurile NUMA și grupurile SMT de același nucleu sunt analizate împreună; `LinuxTopo` și `LinuxClock` implementează direct `Topology` și `Clock`.
- Decuplarea legării de nucleu de ceas: `pin_current` setează masca de afinitate și politica de memorie, `confine_current` limitează firul la un set de CPU-uri păstrând flexibilitatea de programare, `pin_verify` verifică dacă firul curent este legat exclusiv de CPU-urile țintă, iar `mono_now_ns` citește nanosecundele `CLOCK_MONOTONIC`.
- Maparea directă a TLS-ului din kernel la ABI-ul kernelului: `TlsCryptoInfo` și cele trei structuri de chei de înregistrare sunt aranjate octet cu octet conform `linux/tls.h`, iar dimensiunea, alinierea și decalajul sunt verificate prin aserțiuni la compilare; octeții cheii sunt șterși la distrugere printr-o scriere `volatile`. `probe_kernel_tls` stochează în cache rezultatul detecției o singură dată în cadrul procesului; `install_ktls_stream` respinge handle-urile care nu sunt de tip flux, apoi apelează `install_ktls_key` și, în caz de succes, încearcă să activeze `TLS_TX_ZEROCOPY` (în kernel, `TLS_TX_ZEROCOPY_RO`, 5.19+) și `TLS_RX_EXPECT_NO_PAD` (6.0+); refuzul pe kernelurile mai vechi nu afectează instalarea.
- Motor de semnale la nivel de proces: managerul `sigaction` incrementează doar un contor de generație fără blocare și scrie în descriptorul de trezire înregistrat; `LinuxSignalState` blochează livrarea pe biții de așteptare conform generației; instalarea `0 -> 1` și restaurarea `1 -> 0` partajând un singur mecanism de procesare a procesului.
- Scanare unică a directorului: `read_dir_bulk` apelează în buclă `getdents64` pe un singur descriptor de director, completând metadatele fiecărui element cu `statx` pe același descriptor; pe kernelurile mai vechi, revine la `fstatat`. Buffer-ul de loturi este reutilizat pe bază de per-thread și este alocat și inițializat la zero doar prima dată. `volume_info` determină spațiul disponibil și diferența de majuscule/minuscule prin `statfs` și `FS_IOC_GETFLAGS`.
- Derivare a proceselor fără condiții de cursă: căutarea în cale, fuzionarea mediului, codarea parametrilor, validarea descriptorilor moșteniți și conectarea fluxurilor standard se finalizează înainte de `fork`; procesul fiu utilizează doar apeluri de sistem sigure pentru semnalele asincrone, eșecul `execve` este transmis prin pipa de eroare cu close-on-exec, iar procesul fiu este recuperat.
- Memorie partajată anonimă sigilată: `shm_create` alocă prin `memfd_create` și sigilează cu `F_SEAL_SHRINK`, evitând conflictele de nume pe `/dev/shm` și resturile după eșec; `shm_from_raw` verifică validitatea descriptorului înainte de preluarea proprietății.
- Ascultare cu un singur descriptor: `LinuxDirWatch` deține exclusiv un descriptor `inotify` non-blocant și un identificator de watch al nucleului; numele evenimentelor se analizează ca octeți bruti. `open_pidfd` și `reap_pidfd` așteaptă ieșirea proceselor copil prin `pidfd`, iar pe nucleele mai vechi se revine la `waitpid`. Mai multe așteptări pe același handle sunt înregistrate separat, iar anularea revocă doar înregistrarea curentă; dacă predarea dreptului de polling nu este finalizată, controlul se transferă următorului așteptător activ pe baza token-ului înregistrat.

## Porți de funcții

| Nume funcție    | Activat implicit         | Capacitate nouă                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Caracteristică implicită goală | Niciuna              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) și modulul `topo` (topologie, legare la nuclee, `parse_cpu_list`, ceas monoton) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Niciuna               | Modulul `ktls`: `SOL_TLS`, `TCP_ULP`, constantele `TLS_*`, structuri de chei de înregistrare, `probe_kernel_tls`, `install_ktls_stream` și `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` și `POSIX_SUPPORTED` reexportat                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

Pe țintele non-Linux, niciun modul nu este compilat; crate-ul poate fi totuși construit normal, facilitând verificarea prin felii în întregul spațiu de lucru.

## Dispoziția fișierelor

- `src/lib.rs`: organizarea modulelor și porțile de funcții.
- `src/topo.rs`: măști de afinitate, analiză sysfs pentru nuclee mari/mici și NUMA, legare la nuclee, `parse_cpu_list` fără alocări într-o singură trecere, CPU curent, `LinuxTopo`, `LinuxClock` și `mono_now_ns`.
- `src/eventfd.rs`: crearea și golirea numărătorului de trezire, partajat de cele două backend-uri Linux.
- `src/volume.rs`: geometria de bloc a volumului și detectarea împăturirii majusculel, partajate de scanarea în masă a directorului și instantaneele de montare.
- `src/ktls.rs`: constante TLS din kernel, structuri de chei de înregistrare, `probe_kernel_tls`, `install_ktls_stream` și `install_ktls_key` (caracteristica `ktls`).
- `src/signal.rs`: managerele `sigaction`, sloturile pentru descriptori de trezire, registrul la nivel de proces și mânerurile de semnal (funcția `signal`).
- `src/fs_bulk.rs`: scanare în masă cu `getdents64` și metadate `statx` (funcția `fs`).
- `src/proc.rs`: derivare fără condiții de cursă prin `fork`/`execve`, lista albă a descriptorilor și livrarea semnalului (funcția `proc`).
- `src/shm.rs`: alocarea, importul și maparea memoriei partajate sigilate cu `memfd` (funcția `shm`).
- `src/watch.rs`: monitorizarea directorului cu `inotify`, așteptarea ieșirii procesului cu `pidfd` și masca de polling a descriptorului brut (caracteristica `watch`); `drive_dir_watch`, `wait_proc_exit` și `wait_raw_fd` reunesc singurele diferențe rămase în fluxul de așteptare dintre cele două backend-uri Linux.
- `src/mount.rs`: instantanee ale `/proc/self/mountinfo`, diferențiere sortată și ascultare de montări prin `LinuxMountWatch` (caracteristica `watch`).

## Utilizare și interfață

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Returnează doar nucleele logice permise de masca de afinitate a nucleului; restricțiile cpuset ale contenerului și taskset se aplică implicit.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Leagă firul curent și verifică prin lectură.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Ceas monoton în nanosecunde, origine arbitrară; se poate compara doar cu citiri de pe același ceas.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologie și ceas

`probe_cpu_li` returnează nucleele logice permise; `LinuxTopo` și `LinuxClock` implementează respectiv `Topology` și `Clock`. `pin_current` leagă firul, `confine_current` limitează firul la un set de nuclee păstrând flexibilitatea de programare, iar `pin_verify` verifică prin lectură.

### TLS de nucleu

`TlsCryptoInfo` și cheile de înregistrare pentru transmitere și primire sunt aranjate conform `linux/tls.h`; `probe_kernel_tls` stochează în cache rezultatul detecției o singură dată, iar `install_ktls_stream` verifică mai întâi dacă handle-ul este de tip flux, apoi apelează `install_ktls_key` pentru a instala cheia pe socket.

### Monitorizarea directorului și a proceselor

`LinuxDirWatch::open` creează ascultarea `inotify`, iar `drain_event_li` analizează evenimentele ca octeți bruti; `open_pidfd` și `reap_pidfd` așteaptă ieșirea proceselor copil, iar pe nucleele mai vechi se revine la `waitpid`. Când un handle care face polling pe un descriptor partajat este închis, primește o trezire și returnează starea de închidere; dezabonarea ascultării nucleului precede orice callback de trezire, iar redeschiderea ascultării pentru aceeași cale în interiorul callback-ului rămâne validă.

### Memorie partajată

`shm_create` alocă prin `memfd_create` și sigilează cu `F_SEAL_SHRINK`; `shm_from_raw` verifică validitatea descriptorului înainte de preluare.
