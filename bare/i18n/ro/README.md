# hio_bare

Backend-ul bare-metal și unikernel al hio. Înlocuiește apelurile de sistem cu un `BarePlatHook` furnizat de codul la nivel de placă: ceas monoton, somn lung prin `wfi` și întreruperi între nuclee, precum și două bucle de finalizare pentru dispozitivele de bloc și pentru placa de rețea. Capabilitățile de domeniu precum enumerarea volumelor, ascultarea montărilor, memoria partajată, izolarea sarcinilor, consola și semnalele sunt integrate prin hook-uri de domeniu detașabile, fără a impune toate dispozitivele într-o singură interfață.

Driverul depinde doar de `core` și `alloc` și poate fi compilat direct cu `target_os = "none"`. Trimiterea rămâne în responsabilitatea thread-ului de ciclu: la runtime se preia descriptorii din coada de trimitere și se programează dispozitivul; la finalizare se completează inelul de al cârligului cu `BareDoneItem`. Cârligul execută doar operații pe partea de întrerupere, fără alocare și fără lockuri blocante. Cârligele de domeniu se execută sincron pe nucleul deținător, pot deține un lock la nivel de placă pe durată scurtă, dar nu pot bloca sau adormi.

## Funcții principale

- Două inele de trimitere și două inele de completare: cererile pentru dispozitive de bloc și rețea sunt în cozi separate; codul la nivel de placă ia descriptorii pe cozi, iar partea de întrerupere completează pe cheia de slot.
- Creștere la cerere a tabelului de sloturi: la pornire driverul nu rezervă sloturi, capacitatea crește pe pagini la prima scriere până la limita `sq_cap`, iar adresele de slot rămân stabile pe toată durata de viață a descriptorului.
- Protejare anti-reutilizare prin generație: la eliberarea slotului, generația se incrementează; completările întârziate după anularea unui task sunt marcate ca expirate datorită neconcordanței de generație și nu lovesc slotul reutilizat.
- Trezire fără pierderi: codul de trezire și contorul de finalizare sunt împachetați într-un `AtomicU64`, permițând revendicarea notificării și avansarea generației printr-o singură operație CAS; înainte de somn se face o verificare în aceeași secțiune critică, iar pentru așteptări lungi se folosește `wfi` combinat cu întrerupere între nuclee.
- Funcții ortogonale: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` sunt independente; toate sunt dezactivate implicit și pot fi combinate liber pentru compilare pe `aarch64-unknown-none` și `x86_64-unknown-none`.
- Hook-uri de domeniu plug-in: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` sunt montate prin `BareDriver::set_*_hook`; în lipsa hook-ului, capacitatea corespunzătoare returnează `Unsupported`, iar `cap()` dezactivează în consecință acea capacitate.
- Verificare de apartenență a mânerului: mânerii de monitorizare a montării și a semnalelor conțin un identificator de deținător; dacă sunt utilizați de un alt driver, se returnează `InvalidInput`, prevenind operații pe sloturi neconexe.
- Fără dependențe de biblioteca standard: erorile interne ale driverului implementează un `Display` scris manual și sunt convertite în `hio_trait::IoError`, păstrând codurile de stare originale ale dispozitivului; hook-urile de domeniu returnează direct `IoResult`, iar interfața publică nu expune enumerația internă de erori.

## Gating de funcționalități

| Nume funcționalitate | Activează împreună | Capabilități adăugate |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Implicit gol | Niciuna | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` și `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Niciuna | `ShmDriver`, `BareShmRegion`, `BareShmHook` și constante de aliniere |
| `proc` | Niciuna | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` este introdus doar în slice-urile care necesită o tabelă de sloturi recuperabile; `shm` și `proc` sunt acoperite în întregime de cârlige de domeniu și nu aduc această dependență.

## Structura fișierelor

| Fișier                   | Conținut                                                             |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Export de module și interfață publică.                                |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` și `BareNullHook` portabil.           |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, cozi de descriptori și o tabelă de sloturi care crește la cerere. |
| `src/future.rs`          | Task de operație așteptând finalizarea: stare, rezultat de lungime fixă, buffer de citire și buffer de scriere. |
| `src/error.rs`           | Clasificarea erorilor interne și decodificarea stării de finalizare. |
| `src/event_queue.rs`     | Coadă de evenimente comună pentru montare, director și consolă.      |
| `src/op.rs`              | Opcode-uri ale descriptorului, biți de opțiuni și biți de flag de finalizare. |
| `src/fs.rs`              | Implementarea `FsDriver` și `BareFile`.                              |
| `src/fs_bulk.rs`         | Implementarea `FsBulkDirDriver`: director în lot și informații de volum. |
| `src/net.rs`             | Implementarea `NetDriver`, `BareSock`, `BareUnboundSock` și `BareBufPool`. |
| `src/watch.rs`           | Implementarea `WatchDriver`, `BareDirWatch` și coada de evenimente a directorului. |
| `src/mount.rs`           | Implementarea `MountWatchDriver`, `BareMountWatch` și coada de evenimente hot-plug. |
| `src/shm.rs`             | Implementarea `ShmDriver` și `BareShmRegion`.                        |
| `src/proc.rs`            | Implementarea `ProcSpawnDriver` și interogarea stării de ieșire.     |
| `src/tty.rs`             | Implementarea `TtyDriver`, `BareRawGuard` și coada de evenimente a consolei. |
| `src/signal.rs`          | Implementarea `SignalDriver`, `BareSignal` și livrarea bitmap-ului de întrerupere. |
| `tests/bare_sim.rs`      | Simulare deterministă: injectare completări, întrerupere inter-nucleu, timeout și anulare. |
| `tests/bare_ext_sim.rs`  | Simulare cârlige de domeniu: enumerare volumuri, montare, pagini partajate, taskuri, consolă și semnale. |

## Utilizare și interfață

Codul la nivel de placă implementează mai întâi cârligul, apoi îi încredințează driverul thread-ului de ciclu:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Schelet de cârlig la nivel de placă: fiecare metodă citește sau pilotează hardware-ul corespunzător.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Citește timer-ul la nivel de placă
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Re-verifică eticheta de trezire, apoi wfi sau hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Declanșează întrerupere inter-nucleu
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Mută completările de bloc în așteptare în out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Mută completările de rețea în așteptare în out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Thread-ul de ciclu mai întâi eliberează descriptorii din stadiu, îi folosește pentru programarea dispozitivului, apoi așteaptă finalizarea sau trezirea inter-nucleu.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programează dispozitivul de bloc cu item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` acceptă un `Arc<dyn BarePlatHook>`; codul la nivel de placă poate păstra un mâner al aceluiași cârlig pentru injectarea de întreruperi, în timp ce thread-ul de ciclu deține în continuare `Rc<BareDriver>`.

### Driver

- `new` / `new_on`: creează driverul și mânerul de trezire conform `DriverCfg`; procesorul logic implicit este zero.
- `with_shared_hook`: creează driverul cu un cârlig partajat, permitând menținerea intrării de întrerupere pe partea de placă.
- `now_ns`: citește ceasul monoton la nivel de placă, îndeplinind totodată `Clock`.
- `flush_submit`: mută descriptorii din stadiu în coada de trimitere accesibilă; dacă `submit_all` este fals, se mută cel mult 32 pe o singură operație.
- `drain_blk_submit_li` / `drain_net_submit_li`: extrage descriptorii pe categoria de dispozitiv și returnează numărul de intrări scrise.
- `submit_wait`: se trimite cererea, apoi se golește ambele bucle de finalizare; dacă nu există finalizări, se intră în `wfi` conform timeout-ului, iar dacă trezirea provine dintr-o întrerupere între nuclee, se returnează zero.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: contoare pentru sloturile în curs, finalizările învechite, orfanii eliberați de finalizare după anulare, descriptorii în stagiu și descriptorii în așteptare de preluare.
- `local_wake`: returnează un `BareWake` care indică acest ciclu.
- `BareQueue` distinge cozile de trimitere pentru dispozitive bloc și rețea; `slot_leak_cnt` raportează sloturile încă nerevenite la distrugerea driverului, pentru ca testele la nivel de placă să verifice scurgerile.

### Platformă și topologie

- `BarePlatform<H>` implementează `Platform`: `probe_topo` returnează un `BareTopo` monoclic, `new_driver` construiește cârligul cu `H::default()`; plăcile care necesită parametri de runtime folosesc direct `BareDriver::new_on`.
- `BareTopo::new` (și `Default`) construiește o topologie de performanță omogenă cu un singur nucleu, `with_cpu_li` acceptă tabelul de procesoare al plăcii; `pin_current` înregistrează nucleul curent, `pin_verify` verifică înregistrarea.
- `BareWake` implementează `RemoteWake`: `wake` incrementează codul de trezire și declanșează o întrerupere între nuclee; `wake_from_core`, când nucleul sursă este și nucleul proprietar, setează doar un indicator de procesare așteptată, fără a declanșa întreruperea.

### Sistem de fișiere

Cu `fs` activat se implementează `FsDriver`; tipul mânerului este `BareFile`, iar `Cap::direct_io` este adevărat.

- Deschiderea, citirea, scrierea, sincronizarea, redimensionarea, prealocarea, sugestii de acces și închiderea trec toate prin coada de trimitere de bloc; bufferele și căile sunt deținute de task până la finalizare.
- `file_stat` și `fs_stat` copiază `FileStat` scris înapoi de dispozitiv din bufferul de rezultat al slotului; bufferul de rezultat are o dimensiune fixă de 128 de octeți.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` și `fs_sync_dir` completează doar starea.
- `fs_read_dir` returnează `Unsupported`: înregistrările de director conțin nume de fișiere de lungime variabilă, iar ABI-ul de descriptor de lungime fixă nu le poate exprima; placa trebuie să-și definească propriul format de înregistrări.

### Rețea

Cu `net` activat se implementează `NetDriver`.

- `sock_open` alocă un număr de socket și trimite un descriptor de control în coada de trimitere de rețea; biții de opțiuni se găsesc în modulul `op`; `sock_adopt` convertește un mâner nebinderit într-un `BareSock` deținut de ciclu.
- `buf_pool_new` returnează un `BareBufPool`, înregistrând numărul de bucăți și octeții pe bucată; se refuză dacă numărul de bucăți sau octeții pe bucată sunt zero. `ManagedBuf` este `Vec<u8>`.
- `sock_close` trece prin inelul de completare de rețea; la finalizare se returnează mânerul.

### Monitorizare

Cu `watch` activat se implementează `WatchDriver`.

- `dir_watch_open` păstrează calea și biții de filtrare, refuzând filtrul vid; placa, după detectarea unei modificări a directorului pe thread-ul de ciclu, apelează `inject_dir_event`; driverul latch-uiește evenimentul și trezește taskul corespunzător.
- La destructurarea mânerului de monitorizare se șterg evenimentele și așteptătorii proprii; chiar și fără un `dir_watch_close` explicit, nu rămân resturi.
- `dir_watch_next` prelevă într-un singur apel toate evenimentele de pe acel monitor; același monitor poate fi așteptat simultan de mai multe sarcini, fiecare așteptare fiind înregistrată independent, iar anularea elimină doar propria intrare și nu lasă evenimente reziduale.
- `dir_watch_close` este idempotent; evenimentele după închidere sunt aruncate, iar așteptările ulterioare returnează `Closed`.
- `proc_wait_exit` și `raw_fd_wait` folosesc bucla de finalizare de rețea pentru a decoda, respectiv, starea de ieșire și indicatorul de gata; handle-ul de ascultare pentru descriptorul brut este `BareRawHandle`. La ieșirea unui subproces, placa trimite o finalizare `PROC_WAIT` în bucla de rețea, fără nicio ramură de interogare sincronă.

### Cârlige de domeniu

Cârligele de domeniu sunt păstrate în driver sub forma `&'static dyn` și se montează cu `set_*_hook`. Cârligele nemontate fac ca apelul corespunzător să returneze `Unsupported`, iar `IoDriver::cap()` elimină bitul corespunzător; constanta `CAP` reflectă în continuare funcționalitățile din timpul compilării. `BareNullHook` este implementarea complet vidă a cârligelor de platformă, folosită pentru teste și pentru pornirea la nivel de placă înainte de conectarea hardware-ului.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` și `volume_info` susțin `FsBulkDirDriver`; `mount_list` furnizează un instantaneu inițial pentru monitorizarea montării. Înregistrările de director sunt produse direct de stratul de volumi read-only la nivel de placă, fără a trece prin descriptori de bloc.
- `MountWatchDriver` (`watch`): `mount_watch_open` la prima deschidere inițializează snapshot-ul prin hook; placa raportează hot-plug prin `inject_mount_event`, driverul actualizează snapshot-ul și trezește toate sarcinile așteptătoare; același monitor susține mai multe așteptări concurente. Când coada unui monitor depășește 8 intrări, se compresază într-un singur `Overflow`, iar apelantul trebuie să refacă lectura lui `mount_list`. Mana conține identificatorul proprietar; transmiterea către un alt driver întoarce `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` returnează din pool-ul de pagini fizice rezervate adresa de bază mapată direct și handle-ul fizic; driverul validează alinierea și lungimea, iar `BareShmRegion` returnează cota prin `shm_free` la distrugere. Alinierea implicită este 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` acceptă până la 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` preia prin `shm_adopt` regiunea deja transferată, iar implicit returnează `Unsupported`.
- `BareProcHook`（`proc`）: `spawn` returnează pid-ul și handle-urile pipe-urilor pentru fluxurile standard, iar `signal` trimite un `ProcSignal`; la ieșirea subprocesului, placa trimite o finalizare `PROC_WAIT` în bucla de rețea, decodată de `proc_wait_exit` ca `ProcExitStatus`.
- `BareConsoleHook` (`tty`): `info` returnează `TtyInfo`, `set_raw` returnează starea brută anterioare comutării; `BareRawGuard` la distrugere restaurează exact starea respectivă, poate fi imbricat în siguranță. Placa raportează apăsări de taste, tasta de întrerupere sau schimbări de dimensiuni ale ferestrei prin `inject_tty_event`; `tty_next_event` trezește toate sarcinile așteptătoare, aceeași consolă susține mai multe așteptări concurente; limita de evenimente per apel este `BARE_TTY_EVENT_MAX`, tipul evenimentului este `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook`（`signal`）: handler-ul de întrerupere doar setează un bitmap atomic, iar `take_pending` golește pe nucleul de buclă; driverul stochează fiecare semnal pentru handle-ul de ascultare care l-a solicitat și trezește sarcina, semnalele duplicate fiind fuzionate. `inject_signal` permite thread-ului de buclă să trimită semnale direct. Handle-ul de ascultare verifică, de asemenea, proprietatea; handle-urile externe returnează `InvalidInput`.

## ABI a descriptorului

`BareSubmitItem` este un descriptor `#[repr(C)]` cu 12 câmpuri (inclusiv câmpul de padding explicit `_pad`); `slot_key` zero înseamnă doar control, fără reciclare a completării. Modulul `op` definește opcode-uri stabile:

- operații de fișier 1–16, operații de rețea 32 și 33, operații de monitorizare 48 și 49.
- `flag` poartă opțiuni de deschidere, nivel de sincronizare, sugestie de acces sau direcție de gata; `handle` este mânerul fișierului, socket-ului, monitorului sau procesului; `off` împreună cu `arg0`, `arg1` poartă deplasarea și scalarii adiționali; `addr` și `len` descriu intrarea, `out_addr` și `out_len` descriu ieșirea de lungime fixă.

`BareDoneItem` este un record `#[repr(C)]` de 16 octeți: `slot_key` indică înapoi slotul, `res` este numărul de octeți, mânerul sau starea negativă, `flag` este flag-ul de gata sau de ieșire. Starea negativă se mapează în `IoError`, păstrând codul original.
