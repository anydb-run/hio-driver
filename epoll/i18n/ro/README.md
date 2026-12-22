# hio_epoll

Backend-ul de tip readiness pentru Linux al runtime-ului hio. Funcționează pe baza unui singur descriptor `epoll` pentru o buclă de evenimente pe un singur nucleu, oferind trezire între fire, topologie și ceas, gestionarea stării de gata a socket-urilor, TCP, UDP, socket-uri de domeniul Unix, operații pe fișiere, monitorizare de semnale și trimitere prin `sendfile`.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) poate fi utilizat direct, iar în modul automat se poate recurge la acest crate atunci când nucleul nu suportă `io_uring` (de ex. versiuni mai vechi de 5.1) sau când permisiunile containerului sunt restrânse. Ambele partajează același set de tipuri publice și contractul de driver [hio_trait](https://docs.rs/hio_trait); protocoalele de nivel superior nu trebuie să fie conștiente de backend-ul efectiv.

`epoll` nu poate gestiona fișiere obișnuite; apelurile care implică discul sunt înmâinate unui fir de bazin partajat de disc, pornit la cerere, iar evenimentele de finalizare revin în bucla de evenimente prin trezire.

## Caracteristici esențiale

- Buclă de evenimente cu un singur descriptor: `epoll_create1` creează bucla, `epoll_pwait2` recoltează stările de gata cu o limită de timp în nanosecunde (pe nucleele vechi se revine la `epoll_wait` cu rotunjire la milisecunde), maxim 128 de evenimente pe tură, iar după eliberarea resurselor inactive se păstrează 32 de sloturi.
- Declanșare pe margine: la preluarea unui socket, se înregistrează o singură dată interesul de citire `EPOLLIN | EPOLLET | EPOLLRDHUP`; marginea de citire raportează doar tranzițiile reale de stare. `EPOLLET` se aplică pe elementul înregistrat, nu pe bitul evenimentului, deci și interesul de scriere `EPOLLOUT` este declanșat pe margine: este integrat în aceeași înregistrare la prima oprire a scriitorului și rămâne rezident; ulterior, de fiecare dată când o scriere întâlnește `EAGAIN`, nucleul raportează o nouă margine de scriere disponibilă, iar oprirea în regim staționar nu mai generează `EPOLL_CTL_MOD`. Pentru fiecare socket se memorează modelul de interes deja înregistrat de nucleu, modificând înregistrarea doar la prima echipare; un eșec la modificare șterge bitul de pregătire din cache și transmite eroarea următoarei așteptări, fără a fi tratat niciodată ca stare pregătită.
- Port de gata pentru memoria cache pe partea de citire: când o citire este mai scurtă decât capacitatea buffer-ului, se demonstrează că socket-ul a fost golit; se șterge imediat `RD_READY` / `RD_ASSUMED`, iar următoarea primire oprește în `epoll_pwait2`. Când fereastra este completă, biții din memoria cache sunt păstrați; nucleul cu triggerare pe margine nu mai raportează aceeași stare de citire disponibilă, iar biții de memorie cache permit următoarei primiri să intre direct în nucleu fără a se bloca permanent. Rezultatele de zero octeți (închidere pe jumătate din partea opusă) păstrează, de asemenea, biții din memoria cache; citirile ulterioare continuă să returneze 0. Documentația modulului specifică această invarianță de «golire până la `EAGAIN` sau păstrare fereastră completă».
- Cache de pregătire și verificare a generației: ambalajul de handle partajează `Sock` din [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) al motorului, deținând direct `Rc<SockReady>`; calea critică citește bitul din cache, fără a împrumuta driverul sau a consulta tabele; `SockReadyTable` verifică generația `ReadyKey` pentru fiecare slot, astfel încât evenimentele întârziate de la nucleu nu vor lovi sloturi deja eliberate sau reutilizate.
- Izolare a închiderii pe jumătate și a erorilor expirate: `EPOLLRDHUP` este marcat ca `RD_EOF`, indicând doar că partea opusă a închis canalul de scriere, fără a trezi așteptările de scriere; la `WouldBlock` se șterg biții din memoria cache și `RD_ERR` expirat; erorile care persistă sunt raportate de următorul `EPOLLERR`.
- Fără trimitere de semnale: calea `send` include în mod uniform `MSG_NOSIGNAL`; resetarea din partea opusă se returnează ca eroare, fără a genera `SIGPIPE`.
- Polling activ pentru socket-uri: când `DriverCfg.net_busy_poll_us` este nenul, socket-urile adoptate (inclusiv `sock_from_std_tcp` / `sock_from_std_udp`) setează o dată `SO_BUSY_POLL` și, conform nucleului curent pe care rulează firul apelant, setează `SO_INCOMING_CPU`, astfel încât stack-ul de rețea să țină interogările software de primire pentru acel socket pe același nucleu. Când nucleul nu suportă sau refuză una dintre opțiuni, se păstrează doar calea implicită de interogări, iar adoptarea rămâne reușită.
- Trezire între fire: `EpollWake` este compus din `eventfd` și `AwakeFlag` partajat. Când bucla țintă rulează, se setează doar fanionul; se scrie numărătorul doar când bucla este pe punctul de a adormi; trezirea după închiderea buclei este o operație nulă.
- Tură curată fără împrumuturi: starea de configurare a semnalelor este stocată în `EpollDriver`; dacă nu există monitorizări, întreaga tură omită împrumutul stării de semnale; cele patru cozi de eliberare întârziată locale pe fir verifică mai întâi golirea, iar tura goală nu face degradare la referințe slabe și nu ia împrumut de coadă.
- Reutilizarea tabelului de sloturi pe generații: sloturile pentru monitorizarea de directoare, procese și descriptori brute, precum și pentru monitorizarea de montare, sunt menținute de `GenSlab` din [hio_slab](https://docs.rs/hio_slab), localizate în O(1) după index și generație; evenimentele întârziate din nucleu nu lovesc sloturi eliberate sau reutilizate.
- Înregistrare rezidentă partajată pentru ascultare: ascultarea de director proprie driverului partajează un singur descriptor `inotify`; la prima utilizare se înregistrează o singură dată, ulterior se rearmează doar interesul unic, fără a adăuga sau șterge înregistrări nucleului după terminarea așteptării. `LinuxDirWatch` extern înregistrează propriul descriptor într-un slot independent la fiecare așteptare, iar închiderea eliberează descriptorul; fiecare cale concurentă are propriul waker. Coada de eliberare întârziată poartă proprietatea descriptorului, astfel încât o dezînregistrare întârziată nu va șterge din greșeală o nouă înregistrare care reutilizează același număr.
- Reutilizarea bazei partajate: [hio_posix](https://docs.rs/hio_posix) furnizează bazinul de fire de fișiere și helper-e de socket-uri, [hio_linux_sys](https://docs.rs/hio_linux_sys) furnizează topologia, ceasul, motorul de semnale, scanarea în lot de directoare, derivarea de procese, memoria partajată, monitorizarea fișierelor și polling-ul descriptorilor bruți; cele două backende pentru Linux partajez aceeași implementare.
- Copiere zero în nucleu: cu `fs` și `tcp` activate simultan, se implementează `SendFileHost`, care trimite un interval de fișier către un socket de flux prin `libc::sendfile`; limita per apel este dată de `TRANSFER_MAX` al acestui hook (1 MiB). Înainte de fiecare apel se verifică bitul de scriere din cache; dacă nu este pregătit, se oprește, iar după ce bufferul de trimitere se umple, transmisia se reia la următoarea pregătire de scriere.
- Distrugere sincronă: `Drop` pentru `EpollSock` dezabonează interesele în mod sigur pe firul apelant, restituie slotul, închide descriptorul și trezește task-urile așteptate; `EpollFile` partajează descriptorul prin `Rc<OwnedFd>`, fiecare operație în curs deține un clone, iar ultimul deținător închide. Nivelul superior abandonează direct managerele prin `sock_drop` / `file_drop` implicite; eliberarea nu lansează task-uri.
- Slice de caracteristici ortogonale: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` sunt controlate independent, cu introducerea primitivelor corespunzătoare la cerere; ținte non-Linux rămân compilabile.

## Control prin feature-uri

- Fără funcționalități implicite: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (activează și `hio_posix/net`, `hio_reactor/net`, `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, starea de pregătire a socket-ului și `NetDriver` / `NetStdDriver`
- `tcp` (activează și `net`, `hio_posix/tcp`, `hio_reactor/tcp`): implementarea `TcpDriver`, trimitere și primire vectorială, pachete de primire gestionate alocate pe clase de dimensiuni adaptive
- `udp` (activează și `net`, `hio_posix/udp`, `hio_reactor/udp`): implementarea `UdpDriver`, trimitere și primire în loturi, ECN la trimitere și primire, trimitere fragmentată
- `uds` (activează și `net`, `hio_posix/uds`, `hio_reactor/uds`): implementarea `UdsDriver`, socket-uri pe cale și pe spațiu de nume abstract
- `fs` (activează și `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver`, partajând motorul [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs)
- `ktls` (activează și `hio_linux_sys/ktls`): cu `tcp` activat, `EpollSock` implementează `AsKtlsFd`; `ktls_supported` raportează rezultatul detecției, iar `install_ktls` instalează cheile de trimitere și primire prin `install_ktls_stream`
- `signal` (activează și `hio_posix/signal`, `hio_linux_sys/signal`): `SignalDriver`; handle-urile de semnal fiind `LinuxSignal` din hio_linux_sys
- `shm` (activează și `hio_linux_sys/shm`): `ShmDriver` și `EpollShm`
- `proc` (activează și `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` și `proc_kill`
- `tty` (activează și `hio_posix/tty`): `TtyDriver` și `EpollRawGuard`
- `watch` (activează și `hio_linux_sys/watch`): `WatchDriver`, ascultare de director, așteptare a ieșirii proceselor, așteptare a descriptoarelor brute și ascultare a tabelului de montare prin `EpollMountWatch`

Când `fs` și `tcp` sunt activate simultan, `EpollDriver` implementează suplimentar `SendFileHost` și `SendFileDriver`.

## Organizarea fișierelor

- `src/lib.rs`: organizare modulară, control prin feature-uri și exporturile publice la nivelul rădăcinii crate-ului.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, bucla de evenimente `epoll`, stare de gata partajată `ReactorInner`, golire asistată și coadă de întârziere `hio_slab::DeferQueue` (modificare interes de scriere, eliberare socket/ascultare).
- `src/wake.rs`: `EpollWake` compus din `eventfd` și `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, implementări `ReactorHost`, transfer către motorul partajat pentru `NetDriver` / `NetStdDriver`, precum și portul de gata pentru memoria cache pe partea de citire (`note_stream_read`).
- `src/tcp.rs`: transfer `TcpDriver` și trimitere dispersată-îngrupată cu `MSG_NOSIGNAL` prin `StreamVecHost`.
- `src/udp.rs`: transfer `UdpDriver` și recul pachet cu pachet prin `UdpBatchHost`.
- `src/uds.rs`: transfer `UdsDriver`; căile de sistem de fișiere și spațiul de nume abstract sunt codificate de motorul partajat.
- `src/fs.rs`: manager opac `EpollFile`, legături `FsBlockHost` și transfer `FsDriver`; operațiile generale sunt furnizate de `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, citire/scriere dispersată-îngrupată, lock pe intervale, link-uri și timestamp-uri.
- `src/fs_bulk.rs`: înmânează disc-ului pool scanarea în lot de directoare și interogarea de informații de volum din hio_linux_sys.
- `src/signal.rs`: `SignalDriver`, conectat la registrul de semnale la nivel de proces din hio_linux_sys.
- `src/watch.rs`: `WatchDriver` și tabelă de sloturi de tokenuri bazată pe `GenSlab`; monitorizare de directoare, așteptare terminare de proces și așteptare descriptori bruți.
- `src/mount.rs`: tabela de monitorizare a montărilor `EpollMountWatch` și o tabelă de sloturi de montare bazată pe `GenSlab`; așteptările multiplexate pe același monitor au fiecare câte o înregistrare `hio_slab::wait::WaitSet`, anularea elimină doar propria intrare, iar la sosirea evenimentului sunt trezite toate așteptările active.
- `src/proc.rs`: `ProcSpawnDriver`, legat la implementarea de derivare a proceselor din hio_linux_sys.
- `src/shm.rs`: `ShmDriver` și `EpollShm`.
- `src/splice.rs`: implementarea `SendFileHost`, cu o limită de 1 MiB per apel și un singur `libc::sendfile`; `SendFileDriver` redirecționează către scheletul partajat `send_file_range`; reîncercările și strategia de evitare sunt gestionate în hio_reactor.
- `src/net_ext.rs`: ajustări de socket-uri și export de manageri nativi pentru `NetExtDriver`.
- `src/uds_pass.rs`: transmitere cu mai mulți descriptori; `MAX_PASS_FD` și helper-e de primire/trimiteri provin din motorul partajat.
- `src/tty.rs`: modul brut al terminalului și citire/scriere a dimensiunii.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` și `epoll.rs` acoperă controlul de gata, tabela de sloturi și coada de întârziere; testele de integrare se află în rădăcina `tests/`.
- Topologia și ceasul sunt furnizate de hio_linux_sys; acest crate nu le reexportă.

## Utilizare și interfață

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Un alt fir poate clona EpollWake și apoi apela wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Driver de bază și trezire între fire

- `EpollPlatform` implementează `Platform`: `probe_topo` returnează `LinuxTopo` din hio_linux_sys, iar `new_driver` creează un `Rc<EpollDriver>` legat de firul curent și un `EpollWake` care poate fi clonat între fire. `EpollDriver::new` este privat; construcția trece uniform prin această intrare.
- `EpollDriver` implementează `IoDriver`: `flush_submit` (modelul de gata nu are o coadă de trimitere, se returnează numărul de livrări de semnale deja blocate pe tura curentă), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (returnează descriptorul `epoll`) și `local_wake`.
- `EpollDriver::cfg()` returnează `DriverCfg`-ul efectiv: înainte de construcție se validează parametrii, `SqPoll`, `IoPoll` și `napi` sunt normalizate la așteptare pe întreruperi, iar bugetul de poll în mod ocupat al socket-urilor și `setup_tier` se păstrează ca atare; `register_aux_drain` înregistrează un cârlig auxiliar de drenare cu referință slabă; după activarea `fs`, `fs_pool_started` și `fs_pool` raportează, respectiv pornesc pool-ul de disc al acestei bucle.
- `EpollWake` implementează `RemoteWake`; `wake` poate fi apelat din orice fir. Managerul este generat de `new_driver`; clonările partajez același `eventfd`; după închiderea buclei, apelul devine operație nulă.
- `hio_posix::aux::AuxDrain::drain` returnează numărul de intrări procesate pe tura curentă. `submit_wait` golește o dată sursele înregistrate atât înainte de somn, cât și la revenire; intrările împinse de firele de nucleu nu trebuie să aștepte temporizatorul.

### Topologie și ceas

- `LinuxTopo` din hio_linux_sys implementează `Topology`, citește CPU-urile logice permise pentru utilizare și oferă `pin_current` și `pin_verify` pentru fixare pe nucleu.
- `LinuxClock` din hio_linux_sys implementează `Clock`; `now_ns` citește ceasul monoton, iar `mono_now_ns` returnează același timestamp în nanosecunde de pe ceasul monoton.
- `platform::IS_NATIVE` indică dacă compilarea curentă vizează platforma Linux.

### Socket-uri și buffere

Necesită feature-ul `net`.

- `UnboundSock` encapsulează un descriptor care nu aparține încă unei bucle; implementează `AsRawFd` și `AsFd`, permite vizualizarea familiei de protocoale și tipului prin `domain` și `sock_type`, și se migrează pe nucleu țintă prin valoare.
- `EpollSock` este un socket deja adoptat de buclă; oferă `raw_fd`, `domain`, `sock_type` și `AsRawFd`. Tipul nu este transferabil între fire; după închidere, `raw_fd` returnează `-1`.
- `EpollBufPool` și `EpollManagedBuf` sunt, respectiv, aliasuri de tip pentru `ManagedBufPool` și `ManagedBuf` din [hio_buf](https://docs.rs/hio_buf), partajate cu alte backende.
- `EpollDriver` implementează `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` și `sock_drop` implicit; implementează de asemenea `NetStdDriver`, oferind `sock_from_std_tcp` și `sock_from_std_udp`.
- Descriptorii noi sunt setate în mod implicit pe non-blocant și `FD_CLOEXEC`, iar opțiunile precum repetarea adresei, bufferele de primire/trimiteri și `IPV6_V6ONLY` sunt aplicate conform `SockCfg`.

### TCP și trimitere de fișiere

Necesită feature-ul `tcp`.

- `EpollDriver` implementează `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` și `tcp_shutdown`.
- `tcp_connect_with` finalizează mai întâi conectarea obișnuită, apoi trimite primul pachet; conectarea asincronă semnalează prin gata-scriere, iar `SO_ERROR` distinge reușita de refuz.
- `tcp_recv_managed` acceptă doar stări de citire disponibile furnizate de nucleu, alocând blocuri din pool pe clase de dimensiune adaptivă pe socket (K1/K2/K4/K16/K64, inițial K4): când un bloc este complet citit, se urcă o treaptă; după citiri scurte consecutive, se coboară o treaptă; `EAGAIN` păstrează treapta. Căile fierbinți nu mai apelă `FIONREAD` și nu mai necesită `MSG_PEEK` pentru verificare a marginilor expirate; `FIONREAD` rămâne doar ca interfață publică de interogare pentru `NetExtDriver::sock_fionread`.
- Primirea vectorială folosește `readv`, trimiterea vectorială folosește `sendmsg` cu `MSG_NOSIGNAL`; până la 16 `iovec` sunt alocate pe stivă, iar depășirea se mută pe stog și este limitată de `UIO_MAXIOV`. `tcp_send_zc` nu are o cale zero-copy pe `epoll` și este identic cu `tcp_send`.
- Când `fs` și `tcp` sunt activate simultan, `SendFileDriver::send_file_raw` delegă intervalul de fișier scheletului partajat `send_file_range`; validarea, evitarea biților de scriere și clasificarea erorilor sunt toate în hio_reactor, acest crate executând o singură apelare `sendfile`. O lungime zero este returnată ca `Ok(0)` înainte de limitare, iar `sendfile` o interpretează ca trimitere până la sfârșitul fișierului; lungimea este trunchiată la intervalul reprezentabil de `i64`, iar o depășire a offsetului generează eroare doar dacă lungimea este mai mare decât zero.
- După activarea `ktls`, implementarea `AsKtlsFd` a lui `EpollSock` raportează prin `ktls_supported` rezultatul memorat în cache al `probe_kernel_tls`; `install_ktls`, după ce `install_ktls_stream` respinge handle-urile care nu sunt de tip stream, instalează cheile de trimitere și recepție; bitul de capacitate `ktls` al lui `EpollDriver` este egal cu `all(tcp, ktls)` și este fals când nu este activat.

### Tranziție UDP

Necesită feature-ul `udp`.

- `EpollDriver` implementează `UdpDriver`: configurare sincronă `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; transmitere/recepție asincronă `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; căi rapide nebloante `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Limita superioară a unui lot este determinată de capacitatea lotului. Pentru trimitere și primire pe loturi, se încearcă mai întâi finalizarea întregului lot printr-o singură apelare `recvmmsg` sau `sendmmsg`; dacă nucleul nu le implementează, se revine la `recvmsg` și `sendmsg` pachet cu pachet.
- `set_gro` setează `UDP_GRO`; `gso_max_seg` detectează suportul pentru `UDP_SEGMENT` printr-o singură apelare de testare și returnează limita superioară a sarcinii utile în funcție de familia de adrese (65507 pentru IPv4, 65487 pentru IPv6); în caz de eșec al testării sau al resetării, returnează 1; `udp_send_gso` combină segmentele într-un singur apel `sendmsg` cu `UDP_SEGMENT`, numărul de segmente fiind limitat de capacitatea de segmentare.
- Adresa de destinație pentru socket-urile conectate este verificată cu partea opusă stocată la adoptare și `udp_connect`; trimiterea în lot nu apelează `getpeername` pe fiecare lot; la nepotrivire, se refuză totuși cu `EISCONN`.

### Socket-uri de domeniul Unix

Necesită feature-ul `uds`.

- `EpollDriver` implementează `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` și `uds_shutdown`, cu suport pentru căi în sistemul de fișiere și nume abstracte cu primul octet NUL.
- La `EADDRINUSE`, `uds_bind` explorează întâi calea; doar intrările învechite care sunt încă fișiere de socket și refuză conectarea sunt eliminate și reîncercate; monitorizorii activi și fișierele obișnuite rămân neschimbate.

### Operații pe fișiere

Necesită feature-ul `fs`.

- `EpollFile` oferă `raw_fd`, `AsRawFd` și `Debug`. După închidere, `raw_fd` returnează `-1`.
- `EpollDriver` implementează `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` implicit, precum și `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` suportă `O_DIRECT` și hint-uri de închidere a cache-ului; citirea/scrierea pe deplasare folosește `pread` și `pwrite`, fără a deplasa cursorul de fișier partajat; `SyncMode::Data` și `Barrier` din `file_sync` merg prin `fdatasync`, iar `Full` prin `fsync`.
- `EpollDriver` implementează `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` și `fs_set_time`.

### Semnale

Necesită feature-ul `signal`.

- `EpollDriver` implementează `SignalDriver`; `Cap::signal` este `POSIX_SUPPORTED`, oferind `signal_open`, `signal_next` și `signal_close`; managerele de semnale sunt `hio_linux_sys::signal::LinuxSignal`, partajând aceeași înregistrare de semnale și aceleași handleri la nivel de proces cu backend-ul `io_uring`.
- Starea de configurare este stocată pe driver; `signal_open` setează adevărat, iar `signal_close` și închiderea buclei reactualizează conform stării reale; turele fără monitorizări nu iau împrumut starea de semnale.

### Compilare interplatformă

Pentru țintele non-Linux, corpul crate-ului este gol; tipurile pentru driver, rețea, fișiere și semnale nu există. Spațiul de lucru superior poate astfel finaliza compilarea și verificarea interplatformă pe macOS, Windows etc.
