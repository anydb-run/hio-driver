# hio_linux

Backend-ul Linux al runtime-ului hio, care oferă atât un ciclu de evenimente de completere cu `io_uring`, cât și un ciclu de evenimente de gata-șimțire cu `epoll`, furnizând circuitului de execuție monocor: detecție topologică, trezire inter-fire, sloturi de fișiere fixe, TCP, TLS de nucleu, procesare UDP pe loturi cu agregare de segmente, socluri de domeniu Unix și primitive asincrone de fișiere.

Un produs publicat alege backend-ul automat în funcție de mediul de execuție: nucleele noi folosesc `io_uring`, nucleele vechi sau containerele restrânse revin la `epoll`. Cele două cicluri împărtășesc același set de tipuri publice; `LinuxDriver` și fiecare mâner sunt enumerații ale backend-ului la momentul compilării, iar stratul de protocol nu trebuie să conștie de implementarea reală.

Cererile de tip completere din nucleu dețin zona de memorie tampon și starea descriptorului până la returnare, iar firele de sistem obișnuite nu aparțin niciunui inel. `hio_linux` fixează instanțele de inel, sloturile în curs și piscinele de memorie tampon pe un singur nucleu de lucru, împărtășind inter-fire doar mânerul de trezire `LinuxWake`; trezirea folosește prioritar semnalul atomic de trezire partajat, iar nucleele de lucru din același proces pot livra direct evenimente de completare prin inelul de mesaje.

## Funcționalități cheie

- Adaptare automată dual-backend: `LinuxBackend` distinge modul automat, forțat `io_uring` și forțat `epoll`; modul automat stochează concluzia de detecție într-o cache tri-stare la nivel de proces (necunoscut, disponibil, indisponibil). Când este necunoscut, se verifică mai întâi `io_uring_disabled`, apoi se creează efectiv un inel – succesul marchează disponibil, refuzul de capacitate marchează indisponibil; când este disponibil, se creează inelul direct, iar dacă este dezactivat la runtime se marchează ca indisponibil; când este indisponibil, se folosește direct `epoll`. O lipsură tranzitorie de resurse provoacă doar revenire, fără a modifica cache-ul.
- Revenire imediată la eșec: când `io_uring_setup` returnează `ENOSYS`, `EPERM`, `EACCES` sau `EINVAL`, se marchează ca permanent indisponibil și se comută la `epoll`; sistemele cu `io_uring_disabled=2` nu sunt investigate. Celelalte erori, în afara lipsurilor tranzitorii, sunt transmise neschimbate și nu sunt stocate în cache.
- Erori imediate inter-backend: transmiterea unui soclu sau fișier din ciclul `epoll` către driverul `io_uring` produce `InvalidInput`, fără a atinge descriptorii care nu aparțin acelui ciclu.
- Interfață de nucleu fără încapsulare: intrările cozii de submitere, intrările cozii de completare și anteturile partajate ale inelului sunt mappate byte cu byte conform ABI-ului de nucleu, validate prin aserțiuni de dimensiune și deplasare la nivel de compilare, fără bibliotecă de încapsulare terță parte.
- Negociere progresivă a funcțiilor: inițializarea inelului retrage fanioanele `EINVAL` în funcție de nivelul de suport al versiunii de nucleu; sondarea codurilor de operație și înregistrarea descriptorilor de inel se activează la cel mai bun efort, cu retragere pe calea generică când nu sunt disponibile.
- Trezire hibridă între nuclee: `LinuxWake` deține fanionul de trezire, `eventfd` și descriptorul inelului țintă; când nucleul țintă nu doarme, nu se declanșează apel de sistem; între nucleele de lucru se preferă livrarea fără maner prin `IORING_OP_MSG_RING`, iar firele obișnuite se retrag pe `eventfd`.
- Anulare asincronă și reclaim al orfanilor: `OpFuture`, când starea în curs este abandonată, transferă proprietatea bufferului către contextul slotului și înșirează anularea asincronă; după întoarcerea întârziată a nucleului, eliberează bufferul, blocul împrumutat din inelul de buffere sau noul descriptor de primire.
- Așteptare unică de submitere: poll-ul de trezire și submiterea stocată intră în nucleu împreună prin același `submit_and_wait(1, ...)`, astfel încât runda de așteptare nu mai plătește o apelare suplimentară de sistem pentru submitere.
- Reutilizarea bufferelor de lucru: deschiderea pe cale scurtă și I/O scatter-gather de dimensiune mică partajă `ScratchPool` din driver; bufferul de cale și tabelele `iovec` se reutilizează de la o rundă la alta, iar la inactivitate recuperarea se face gradual, limitată de plafonul de reținere.
- Căutare unică a slotului: evenimentele de finalizare folosesc un singur apel `get_checked_mut` pentru a valida generația și a obține slotul simultan; finalizările deja eliberate sau expirate sunt discărate direct, fără reîntrebare în tabele.
- Destructor sincron: `LinuxFile` și `LinuxSock` partajează un singur nucleu `Rc<OwnedFd>`; operațiile în curs de rulare dețin fiecare o clonă. `Drop` eliberează în mod sigur, la nivel de anulare, pe firul apelant prin `file_drop` / `sock_drop` implicite, fără a pune task-uri în coadă.
- Recuperare condiționată la inactivitate: `has_dirty_reclaim` este setat la adevărat doar când slab-ul conține pagini recuperabile, este înregistrat un hook de recuperare sau bufferul stocat depășește plafonul de reținere; buclele de așteptare la inactivitate pot bloca la nesfârșit fără a se roti în gol.
- Slice de caracteristici ortogonale: `uring`, `poll` și `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` sunt gate-uite independent la compilare; țintele non-Linux se compila ca librărie goală, asigurând că workspace-ul superior poate finaliza verificările cross-platform.
- Detectarea hardware-ului și a mediului: detectarea topologiei partajate citește `cpu_capacity` pentru fiecare CPU permis într-o singură parcurgere, iar instantaneul oferă direct clasificarea finală Perf/Eff (lista `/sys/devices/cpu_atom/cpus` și valorile extreme ale `cpu_capacity`; dacă ambele lipsesc, se consideră Perf); modulul `tune` determină cota de CPU urmărind lanțul de părinți al `cpu.max` din cgroup v2 al procesului curent (sau `cpu.cfs_quota_us` sub montarea v1 `cpu,cpuacct`) și identifică modul de consum redus pe baza nivelurilor de platformă ACPI sau a stării bateriei; `ProfileEnv` este asamblat de constructorul de rulare al `hio` și transportă doar dimensiunea de bază a paginii și setările predefinite, în timp ce cota, consumul redus de energie și instantaneul topologic sunt calculate la deducerea `HardwareProfile`. `probe_eff_cpu_li` furnizează lista de nuclee eficiente energetic în cadrul aceleiași detecții, `confine_eff_cpu` limitează workerii blocați la această mulțime, iar `bind_local_numa` setează `MPOL_PREFERRED` pentru nodul NUMA al primului nucleu permis; apelantul care deține deja topologia folosește `bind_local_numa_node` pentru a specifica direct nodul; în caz de incompatibilitate cu nucleul, permisiuni insuficiente sau depășirea limitelor nodului, se returnează `false` fără a eșua.
- Primitive Linux partajate: topologia, ceasurile, motorul de semnale, scanarea pe lot a directorului, derivarea proceselor, memoria partajată, monitorizarea fișierelor și TLS de nucleu sunt implementate centralizat în [hio_linux_sys](https://docs.rs/hio_linux_sys); acest crate efectuează doar legarea contractelor și re-exports.

## Poarte de funcționalități

- Caracteristici implicite (`uring`, `poll`): se poate alege între două back-end-uri
- `uring` (activează și `hio_uring`): bucla de tip completare `io_uring` și constantele de cod de operare ale buclei brute `hio_uring`
- `poll` (activează și `hio_epoll`): bucla de tip gata `epoll`
- `net` (activează și `hio_posix/net` și `net` din ambele back-end-uri): `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw` partajate de ambele back-end-uri; tabelul de sloturi fixe de fișiere `io_uring`
- `tcp` (activează și `net`, `hio_posix/tcp` și `tcp` din ambele back-end-uri): `TcpDriver`; primirea de pachete prin bucla de buffer `io_uring` (inclusiv reumplere la `ENOBUFS`) și `SEND_ZC`; primire și trimitere pilotate prin gata `epoll`
- `ktls` (activează și `hio_linux_sys/ktls`): instalarea cheilor `SOL_TLS` / `TCP_ULP`; când se activează și `tcp`, `LinuxSock` implementează `AsKtlsFd`; după activarea acestei caracteristici, `ktls_supported` raportează rezultatul detecției, iar `install_ktls` instalează cheile de primire și trimitere prin `install_ktls_stream`
- `udp` (activează și `net`, `hio_posix/udp` și `udp` din ambele back-end-uri): `UdpDriver`, primire și trimitere în lot, `set_ttl` / `dont_frag_ok` și cale rapidă non-blocantă pentru rafale; `io_uring` oferă, de asemenea, agregarea prin segmentare GSO/GRO
- `uds` (activează și `net`, `hio_posix/uds` și `uds` din ambele back-end-uri): implementarea `UdsDriver`, conectare, primire și trimitere asincrone pentru căi `AF_UNIX` și socket-uri abstracte
- `fs` (activează și `hio_posix/fs`, `hio_linux_sys/fs` și `fs` din ambele back-end-uri): `LinuxFile`, citire și scriere fixată prin `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, pre-alocare și gestionarea directoarelor
- `signal` (activează și `hio_posix/signal`, `hio_linux_sys/signal` și `signal` din ambele back-end-uri): `SignalDriver`, `LinuxSignal`; ambele back-end-uri partajează handlerul `sigaction` și slotul de descriptor de trezire
- `shm` (activează și `hio_linux_sys/shm` și `shm` din ambele back-end-uri): `ShmDriver` și `LinuxShm`
- `proc` (activează și `hio_linux_sys/proc` și `proc` din ambele back-end-uri): `ProcSpawnDriver`, `proc_spawn` și `proc_kill`
- `tty` (activează și `hio_posix/tty` și `tty` din ambele back-end-uri): `TtyDriver` și `PosixRawGuard`
- `watch` (activează și `hio_linux_sys/watch` și `watch` din ambele back-end-uri): `WatchDriver`, monitorizarea directoarelor, așteptarea ieșirii proceselor, așteptarea descriptorilor brute și `LinuxMountWatch` / `LinuxMountWatchHandle`

Este necesar minim `uring` sau `poll`, altfel compilarea țintei Linux eșuează. Când sunt activate simultan `fs` și `tcp`, `LinuxDriver` implementează suplimentar `SendFileDriver`: `io_uring` folosește `splice` pe piscina de țevi, `epoll` folosește `sendfile`.

## Structura fișierelor

Acest crate reține doar alegerea backend-ului și stratul de mânere portabile; implementările celor două cicluri de evenimente se află în respectivele crate de backend.

- `src/lib.rs`: organizarea modulelor, poarta de funcționalități și exportul public la rădăcina crate-ului.
- `src/tune.rs`: tip de nucleu P/E și lista nucleelelor eficiente energetic, cota CPU a cgroup-ului, starea de putere redusă și detecția legării locale NUMA.
- `src/select/mod.rs`: alegerea `LinuxBackend`, detecție unică, redirecționarea contractelor pentru `LinuxDriver` / `LinuxWake` / `LinuxPlatform` și diversele enumerații de handle-uri; macro-urile declarative precum `forward!`, `forward_pair!`, `forward_async_triple!` generează implementări de redirecționare în funcție de variantă.
- `src/select/cache.rs`: cache la nivel de proces cu trei stări pentru disponibilitatea `io_uring` (necunoscut, disponibil, indisponibil); toate nucleele de lucru partajează același rezultat al detecției.
- `src/select/fut.rs`: redirecționează direct către future în funcție de back-end, fără a înveli într-o corutină, eliminând o rundă suplimentară de interogare și o mașină de stări duplicată.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` partajate de ambele back-end-uri, precum și instalarea cheii `AsKtlsFd` din `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: forwardarea contractelor fiecărui driver către `io_uring` sau `epoll` conform backend-ului curent.
- Topologia, ceasul, motorul de semnale, scanarea în masă a directoarelor, derivarea de procese, memoria partajată, monitorizarea fișierelor și TLS-ul de kernel sunt implementate de hio_linux_sys; rădăcina crate-ului reexportă doar `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` și interfața kTLS.
- Implementarea de completere cu `io_uring` (ABI de nucleu, inel, anulare, trezire, socluri, inel de memorie tampon și primitive de fișiere) se află în [hio_uring](https://docs.rs/hio_uring).
- Implementarea de gata-șimțire cu `epoll` se află în [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: demonstrație a trezirii între fire, operației nule asincrone și returnării bufferului la expirare.

## Utilizare și interfață

Următorul exemplu complet, rularbil, corespunde `examples/wake_cancel.rs`:

```rust
//! Amestec de trezire, operație asincronă goală și returnare cu timp limitat a memoriei tampon pe un singur ciclu de evenimente Linux.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// Bucla io_uring.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Rulare demo.
  pub fn run() -> io::Result<()> {
    // Operația goală brută și slotul cu timp limitat există doar în backend-ul de completere.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Firele de sistem obișnuite nu dețin inel, deci pot doar crește numărul de evenimente.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Operația asincronă goală se completează prin același ciclu.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Timpul limitat menține memoria tampon activă; la expirare este returnată neschimbată.
    let mut timeout = pin!(uring(&driver).timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Selecția backend-ului

- `LinuxBackend::Auto` detectează automat implicit: variabila de mediu `HIO_LINUX_BACKEND` are prioritate, apoi se citește `/proc/sys/kernel/io_uring_disabled`, iar în final se validează cu un `io_uring_setup` real; inelul creat cu succes este folosit direct, fără a crea un inel de detecție suplimentar.
- `HIO_LINUX_BACKEND` acceptă `auto`, `uring`, `io_uring`, `epoll` și `poll`; alte valori returnează `InvalidInput`.
- `LinuxDriver::with_backend` poate forța explicit backend-ul; solicitarea unui backend necompilat returnează `Unsupported`.
- `LinuxDriver::backend` returnează `IoUring` sau `Epoll` efectiv folosit.
- `LinuxPlatform::new_driver` este echivalent cu `LinuxDriver::new`, folosind modul automat.

### Șofer de bază și trezire între nuclee

- `LinuxPlatform` implementează `Platform`, creând prin `new_driver` un `Rc<LinuxDriver>` legat de firul curent și un `LinuxWake` transferabil între fire.
- `LinuxDriver` implementează `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) și oferă `cfg`, `live_slot_cnt`, `as_uring` și `as_epoll`. Metodele de tip completă și cele de observare a inelului (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) aparțin buclei concrete și se apelează după obținerea `UringDriver` prin `as_uring()`.
- `LinuxWake` implementează `RemoteWake`; `wake` este destinat firelor obișnuite, `wake_from_core` folosește prioritar livrarea directă prin inelul de mesaje când firele apelantă deține driverul și ambele capete sunt `io_uring`, altfel revine la `eventfd`.

### Detectare topologie și ceas

- `LinuxTopo` implementează `Topology`, citind CPU-urile de sistem, nodurile NUMA, grupurile de hyperthreading și restricțiile cpuset/cgroup, oferind legare de afinitate pe nucleu.
- `LinuxClock` implementează `Clock`; `mono_now_ns` returnează un timestamp monocron în nanosecunde.
- `platform::IS_NATIVE` indică dacă construcția curentă vizează platforma Linux.

### Șocete generale și tabel de fișiere fixate

Necesită activarea funcționalității `net`.

- `UnboundSock` encapsulează descriptorul de soclu de bază care nu a fost încă legat de un ciclu de evenimente concret (implementează `AsRawFd` și `AsFd`; `domain` / `sock_type` afișează familia de protocol și tipul), putând fi migrat pe nucleul țintă prin `sock_adopt`.
- `LinuxSock` este compus din variante `io_uring` sau `epoll`, oferind `raw_fd`, `domain`, `sock_type` și `detach_fd`; varianta `io_uring` are suplimentar indicele de slot de fișier fix `fixed_idx`, care la destructurarea proprietății de-anunțează automat slotul și închide descriptorul.
- `LinuxBufPool`, `LinuxManagedBuf` și `LinuxManagedBufRaw` oferă buffer-e de recepție gestionate pe arene de pagini, permit observarea `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt` și pot aloca direct un buffer închiriat (returnând `IoResult`); când este activat și `tcp`, varianta `io_uring` oferă suplimentar `pbuf_active`, `pbuf_inc` și `enobuf_cnt`, cele trei metode de observare returnând `None` pe arena `epoll` (backend-urile de tip gata nu dispun de un inel de buffer-e furnizate), în timp ce arena de tip completă returnează întotdeauna valori concrete; varianta `epoll` închiriază buffer-e la cerere, pe baza indiciilor de bytes furnizate de kernel.
- Ambele backend-uri ale `LinuxDriver` implementează `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, implicit `sock_drop`); observarea tabelului de fișiere fixe (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) returnează zero sub `epoll`.

### Transmitere TCP și criptare de nucleu

- După activarea funcționalității `tcp`, `LinuxDriver` implementează `TcpDriver`, acoperând `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (suportă conectare TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` și `tcp_shutdown`.
- Când `tcp` și `ktls` sunt activate simultan, se exportă `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, constantele `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` și structurile din seria `TlsCryptoInfo`. Implementarea `AsKtlsFd` a `LinuxSock` raportează prin `ktls_supported` rezultatul cache-ului `probe_kernel_tls`, iar `install_ktls` injectează cheile de trimitere și recepție după ce `install_ktls_stream` respinge handle-urile care nu sunt de tip flux.

### Procesare UDP prin loturi și agregare de segmente

Necesită activarea funcționalității `udp`.

- `LinuxDriver` implementează `UdpDriver`, incluzând configurarea sincronă (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), recepția și trimiterea asincrone de pachete unice și în loturi (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), precum și căile rapide non-blocante (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Limita superioară a unui lot este determinată de capacitatea lotului; limita superioară a încărcăturii unui pachet GSO converge, în funcție de familia de protocoale, la 65507 bytes pentru IPv4 și 65487 bytes pentru IPv6 nativ (după eșecul sau retrogradarea sondei `gso_max_seg`, se returnează 1); atunci când kernel-ul nu suportă `UDP_SEGMENT` sau returnează o eroare din cauza depășirii limitei, se trece automat la divizarea datelor sau la calea `sendmmsg` pentru trimitere.

### Șocete de domeniu Unix

Necesită activarea funcționalității `uds`.

- `LinuxDriver` implementează `UdsDriver`, oferind `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` și `uds_shutdown`, cu suport pentru șocete cu cale și spațiu de nume abstract.

### Operații pe fișiere și transmitere zero-copy

- Când este activată caracteristica `fs`, se exportă `LinuxFile` (`raw_fd` și `AsRawFd`), `LinuxDriver` implementează `FsDriver`, `Cap::direct_io` este adevărat, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (sub `io_uring`, `SyncMode::Data` și `SyncMode::Barrier` folosesc `IORING_FSYNC_DATASYNC`; sub `epoll`, echivalentul este `fdatasync`; `SyncMode::Full` folosește `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, implicit `file_drop`, precum și `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Când sunt activate simultan `fs` și `tcp`, `LinuxDriver` implementează `SendFileDriver::send_file_raw`: `io_uring` cache-ază perechi de țevi per nucleu și transferă asincron intervale de fișier către soclul de flux prin `splice`; `epoll` efectuează aceeași trimitere zero-copy prin `sendfile(2)`.
- `io_uring` suportă memorie tampon fixă: `register_buf_li` înregistrează `IORING_REGISTER_BUFFERS` cu o listă `IoSliceRaw`; `file_read_fixed_at` și `file_write_fixed_at` folosesc `READ_FIXED` / `WRITE_FIXED` pe indicele de slot, eliminând costul de blocare a paginilor la fiecare transfer; `unregister_buf_li` de-anunțează, iar la destructurarea driverului se face automat de-anunțarea înainte de închiderea inelului.
- `register_buf_li` este metodă `unsafe`: în timpul înregistrării, adresa și lungimea memoriei tampon trebuie să rămână valide, nu pot fi eliberate sau realocate. Backend-ul `epoll` nu are tabel de memorie tampon fixă; înregistrarea returnează `Unsupported`, dezînregistrarea este o operație goală.

### Compilare încrucișată non-Linux

Sub ținta non-Linux nu se exportă drivere, tipuri de rețea sau fișiere; corpul crate-ului este gol, asigurând că workspace-ul superior poate finaliza compilarea și verificările cross-platform pe macOS, Windows etc.
