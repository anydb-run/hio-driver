# hio_linux

Backend de Linux del runtime hio, que proporciona simultàniament un bucle d'esdeuiments de completament amb `io_uring` i un bucle d'esdeuiments de disponibilitat amb `epoll`, oferint al bucle d'execució de nucli únic la detecció de topologia, el despertar interxramat, les ranures de fitxers fixos, el TCP, el TLS del nucli, el processament per lots i l'agregació de segmentació d'UDP, els connectex de domini Unix i els primitius asíncrons de fitxers.

Una publicació selecciona automàticament el backend segons l'entorn d'execució: el nucli nou va per `io_uring`, el nucli antic o el contenidor restringit torna a `epoll`. Els dos bucles comparteixen el mateix conjunt de tipus públics; `LinuxDriver` i cada manega són enumeracions del backend en temps de compilació, i la capa de protocol no ha de ser conscient de la implementació real.

Les peticions del nucli de completament mantenen el bufer i l'estat de la descripció fins que retornen, i els fils de sistema ordinaris no pertanyen a cap anell. `hio_linux` fixa les instàncies d'anell, les ranures en curs i el pool de buferos a un únic nucli de treball, i només comparteix interxramats la manega de despertar `LinuxWake`; el despertar prioritza el senyal d'alerta atòmic compartit, i el nucli de treball del mateix procés pot enviar directament esdeuiments de completació a través de l'anell de missatges.

## Característiques principals

- Adaptació automàtica de doble backend: `LinuxBackend` distingeix entre automàtic, forçat `io_uring` i forçat `epoll`; el mode automàtic emmagatzema la conclusió de la detecció en una memòria cau de tres estats a nivell de procés (desconegut, disponible, no disponible). Quan és desconegut, primer es consulta `io_uring_disabled` i després es crea un anell real; si té èxit es registra com a disponible, si es denega per capacitats es registra com a no disponible; quan és disponible es crea l'anell directament, i si es desactiva en temps d'execució es canvia a no disponible; quan no està disponible es va directament a `epoll`. L'escassetat transitària de recursos només provoca retorn, no modifica la memòria cau.
- Error i retorn: quan `io_uring_setup` retorna `ENOSYS`, `EPERM`, `EACCES` o `EINVAL`, es registra com a no disponible permanentment i es canvia a `epoll`; en sistemes amb `io_uring_disabled=2` no es fa cap detecció. Els altres errors fora de l'escassetat transitària es propaguen tal qual i no es memoritzen.
- Error immediat entre backends per a manegues: passar el connectex o el fitxer del bucle `epoll` al controlador `io_uring` produeix `InvalidInput`, i no es toquen els descriptors que no pertanyen a aquell bucle.
- Interfície de nucli sense embolcall: les entrades de la cua d'enviament, les entrades de la cua de completació i la capçalera compartida de l'anell es mapegen byte a byte segons l'ABI del nucli, i es validen amb assercions de mida i desplaçament en temps de compilació, sense cap biblioteca d'embolcall de tercers.
- Negociació progressiva de característiques: la inicialització de l'anell relliga les banderes `EINVAL` segons el grau de suport de la versió del nucli; la detecció d'operadors i el registre de descriptors d'anell s'activen al màxim possible i es retrocedeix a la via genèrica quan no estiguin disponibles.
- Activació híbrida entre nuclis: `LinuxWake` conté la bandera d'estat despert, `eventfd` i el descriptor de l'anell objectiu; si el nucli objectiu no està en repòs, no es dispara cap crida al sistema; entre nuclis de treball s'usa prioritàriament el lliurament sense manipul d'`IORING_OP_MSG_RING`, i les fils normals retrocedeixen a `eventfd`.
- Cancel·lació asíncrona i recollida d'orphans: quan `OpFuture` es descarta en estat en trànsit, transfereix la propietat del buffer al context de la ranura i encola una cancel·lació asíncrona; el nucli retorna amb retard i després es lliura el buffer, el bloc prestat de l'anell de buffers o el descriptor de rebuda nou.
- Espera de comissió única: la consulta de despertador i la comissió provisional entren al nucli mitjançant el mateix `submit_and_wait(1, ...)`, i la tornada d'espera ja no implica una crida al sistema extra per a la comissió.
- Reutilització del bufer temporal: l'obertura de camins curts i les operacions petites de dispersió-connexió comparteixen el `ScratchPool` intern del controlador; el bufer de camí i la taula `iovec` es reutilitzen entre tornades, i en estat d'oció es recullen segons el límit de retenció.
- Consulta de ranura única: els esdeveniments de finalització fan servir una sola `get_checked_mut` per verificar la generació i obtenir la ranura alhora; les finalitzacions alliberades o caducades es descarten directament, sense tornar a consultar la taula.
- Destructió síncrona: `LinuxFile` i `LinuxSock` comparteixen un nucli únic `Rc<OwnedFd>`; cada operació en curs manté un clon; `Drop` allibera de manera segura per a la cancel·lació en el fil d'execució de la crida mitjançant `file_drop` / `sock_drop` predeterminats, sense encolar tasques.
- Recollida condicional d'oció: `has_dirty_reclaim` només s'estableix a cert quan al slab hi ha pàgines recuperables, s'ha registrat un ganxó de recollida o el bufer provisional supera el límit de retenció; per tant, el bucle de gir en buit pot bloquejar-se indefinidament sense estar en gir en buit.
- Retalls de característiques ortogonals: `uring`, `poll` i `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` es compilen independentment amb control per portelles; els objectius no Linux es compilen com a buits, garantint que l'espai de treball superior pugui completar la verificació entre plataformes.
- Detecció de maquinari i de l'entorn: la detecció de topologia compartida llegeix el `cpu_capacity` de cada CPU permesa en el mateix recorregut; la instantània proporciona directament la classificació final Perf/Eff (la llista de `/sys/devices/cpu_atom/cpus` i els extrems de `cpu_capacity`; si no hi ha cap informació, es considera Perf); el mòdul `tune` determina la quota de CPU seguint la cadena d'ancestrais de `cpu.max` del cgroup v2 del procés actual (o de `cpu.cfs_quota_us` sota el muntatge `cpu,cpuacct` de v1) i detecta el mode de baix consum a partir de la configuració de plataforma ACPI o de l'estat de la bateria; `ProfileEnv` és muntat pel constructor d'execució de `hio` i només transporta la mida de pàgina base i les preestablertes; la quota, el mode de baix consum i la instantània de topologia s'hi inclouen en la deducció de `HardwareProfile`. `probe_eff_cpu_li` proporciona la llista de nuclis d'eficiència energètica dins de la mateixa detecció; `confine_eff_cpu` restringeix els treballadors bloquejants a aquest conjunt; `bind_local_numa` estableix `MPOL_PREFERRED` per al node NUMA del primer nucli permès, i els cridants que ja disposen de la topologia fan servir `bind_local_numa_node` per especificar el node directament; retorna `false` sense fallar quan el nucli no és compatible, no hi ha permisos suficients o el node està fora de límits.
- Primitius de Linux compartits: topologia, rellotge, motor de senyals, escaneig per lots de directoris, derivació de processos, memòria compartida, supervisió de fitxers i TLS del nucli estan implementats centralitzadament per [hio_linux_sys](https://docs.rs/hio_linux_sys), i aquest crate només fa l'enllaç de contractes i la reexportació.

## Control de característiques

- Funcions per defecte (`uring`, `poll`): es pot triar entre dos backends
- `uring` (activa també `hio_uring`): bucle de tipus completació de `io_uring` i constants d'operacions crues del bucle de `hio_uring`
- `poll` (activa també `hio_epoll`): bucle de tipus disponibilitat de `epoll`
- `net` (activa també `hio_posix/net`, `net` dels dos backends): `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw` compartits pels dos backends; taula de llocs de fitxer fixos de `io_uring`
- `tcp` (activa també `net`, `hio_posix/tcp`, `tcp` dels dos backends): `TcpDriver`; recepció de paquets amb anell de búfer gestionat de `io_uring` (incloent-hi la reposició per `ENOBUFS`) i `SEND_ZC`, enviament i rebuda conduïts per disponibilitat amb `epoll`
- `ktls` (activa també `hio_linux_sys/ktls`): instal·lació de claus `SOL_TLS` / `TCP_ULP`; quan `tcp` també està activat, `LinuxSock` implementa `AsKtlsFd`; un cop activada aquesta funció, `ktls_supported` informa del resultat de la detecció i `install_ktls` instal·la les claus d'enviament i rebuda mitjançant `install_ktls_stream`
- `udp` (activa també `net`, `hio_posix/udp`, `udp` dels dos backends): `UdpDriver`, enviament i rebuda per lots, `set_ttl` / `dont_frag_ok` i ruta ràpia de burst no bloquejant; `io_uring` també inclou segmentació i agregació GSO/GRO
- `uds` (activa també `net`, `hio_posix/uds`, `uds` dels dos backends): implementació de `UdsDriver`, connexió i comunicació asíncrona per camí `AF_UNIX` i socket abstracte
- `fs` (activa també `hio_posix/fs`, `hio_linux_sys/fs`, `fs` dels dos backends): `LinuxFile`, lectura i escriptura a posició fixa de `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, preassignació i gestió de directoris
- `signal` (activa també `hio_posix/signal`, `hio_linux_sys/signal`, `signal` dels dos backends): `SignalDriver`, `LinuxSignal`; els dos backends comparteixen el processador de `sigaction` i el lloc del descriptor de despertar
- `shm` (activa també `hio_linux_sys/shm`, `shm` dels dos backends): `ShmDriver` i `LinuxShm`
- `proc` (activa també `hio_linux_sys/proc`, `proc` dels dos backends): `ProcSpawnDriver`, `proc_spawn` i `proc_kill`
- `tty` (activa també `hio_posix/tty`, `tty` dels dos backends): `TtyDriver` i `PosixRawGuard`
- `watch` (activa també `hio_linux_sys/watch`, `watch` dels dos backends): `WatchDriver`, monitoratge de directoris, espera de finalització de procés, espera de descriptors crus i `LinuxMountWatch` / `LinuxMountWatchHandle`

Cal almenys `uring` o `poll`, en cas contrari la compilació per a Linux falla. Quan s'obren simultàniament `fs` i `tcp`, `LinuxDriver` implementa addicionalment `SendFileDriver`: `io_uring` utilitza `splice` del pool de canonades, `epoll` utilitza `sendfile`.

## Disposició de fitxers

Aquest crate només manté la selecció del backend i la capa de manegues portables; les implementacions dels dos bucles d'esdeuiments es troben als seus respectius crates de backend.

- `src/lib.rs`: organització de mòduls, control de característiques i exports públics de la arrel del crate.
- `src/tune.rs`: tipus de nucli P/E i llista de nuclis d'eficiència energètica, quota de CPU de cgroup, estat de baix consum i detecció d'enllaç local NUMA.
- `src/select/mod.rs`: selecció de `LinuxBackend`, detecció d'un sol pas, retransmissió del contracte de `LinuxDriver` / `LinuxWake` / `LinuxPlatform` i dels enums de mànecs; macros declaratives com `forward!`, `forward_pair!`, `forward_async_triple!` generen les implementacions de retransmissió per variant.
- `src/select/cache.rs`: memò cau trista de disponibilitat de `io_uring` a nivell de procés (desconegut, disponible, no disponible); tots els nuclis de treball comparteixen el resultat de la mateixa detecció.
- `src/select/fut.rs`: injecció directa del future segons el backend, sense cap capa de coroutine intermèdia, evitant una pol·lució extra i una màquina d'estats duplicada.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` compartits pels dos backends, així com l'instal·lació de claus de `LinuxSock` via `AsKtlsFd`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: reencaminament de les contractes dels controladors al backend `io_uring` o `epoll` segons el cas.
- La topologia, el rellotge, el motor de senyals, l'escaneig per lots de directoris, la derivació de processos, la memòria compartida, la vigilància de fitxers i el TLS del nucli són implementats per hio_linux_sys; l'arrel del crate només reexporta `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` i la interfície kTLS.
- La implementació de completament d'`io_uring` (ABI del nucli, anells, cancel·lació, despertar, connectex, anell de buferos i primitius de fitxers) es troba a [hio_uring](https://docs.rs/hio_uring).
- La implementació de disponibilitat d'`epoll` es troba a [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: demostració d'activació entre fils, operació nul·la asíncrona i devolució de buffers de temporitzador.

## Ús i interfícies

El següent exemple complet i executable correspon a `examples/wake_cancel.rs`:

```rust
//! Despert mixt en un sol bucle d'esdeuiments de Linux, operacions nul·les asíncrones i retorn de bufer per expiració.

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

  /// Bucle d'io_uring.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Execució de la demostració.
  pub fn run() -> io::Result<()> {
    // Les operacions nul·les en brut i les ranures de temps límit només existeixen al backend de completament.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Els fils de sistema ordinaris no mantenen cap anell, per tant només poden incrementar el comptador d'esdeuiments.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Les operacions nul·les asíncrones es completen a través del mateix bucle.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // El temps límit manté el bufer viu i el retorna tal qual en expirar.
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

### Selecció del backend

- `LinuxBackend::Auto` detecta automàticament per defecte: la variable d'entorn `HIO_LINUX_BACKEND` té prioritat, a continuació es llegeix `/proc/sys/kernel/io_uring_disabled`, i finalment es valida amb un `io_uring_setup` real; l'anell correctament creat s'utilitza directament, sense crear un anell de detecció addicional.
- `HIO_LINUX_BACKEND` accepta `auto`, `uring`, `io_uring`, `epoll` i `poll`; qualsevol altre valor retorna `InvalidInput`.
- `LinuxDriver::with_backend` pot forçar el backend explícitament; si es demana un backend no compilat, retorna `Unsupported`.
- `LinuxDriver::backend` retorna el `IoUring` o `Epoll` realment utilitzat.
- `LinuxPlatform::new_driver` és equivalent a `LinuxDriver::new`, utilitzant el mode automàtic.

### Driver bàsic i activació entre nuclis

- `LinuxPlatform` implementa `Platform` i, mitjançant `new_driver`, crea un `Rc<LinuxDriver>` lligat al fil actual i un `LinuxWake` transferible entre fils.
- `LinuxDriver` implementa `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) i proporciona `cfg`, `live_slot_cnt`, `as_uring` i `as_epoll`. Els mètodes de tipus de completament i d'observació del bucle (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) pertanyen al bucle concret i es criden després d'obtenir un `UringDriver` mitjançant `as_uring()`.
- `LinuxWake` implementa `RemoteWake`; `wake` és per a fils ordinaris, i `wake_from_core` prioritza l'enviament directe per l'anell de missatges quan el fil cridant manté el controlador i ambdós extrems són `io_uring`, altrament torna a `eventfd`.

### Detecció de topologia i rellotge

- `LinuxTopo` implementa `Topology`; llegeix els CPU del sistema, els nodes NUMA, els grups de superllançament i les limitacions de cpuset/cgroup, i proporciona el lligament d'afinitat de nucli.
- `LinuxClock` implementa `Clock`; `mono_now_ns` retorna una marca de temps de nanosegons monòtona.
- `platform::IS_NATIVE` indica si la compilació actual està dirigida a una plataforma Linux.

### Connectes genèrics i taula de fitxers fixos

Cal activar la característica `net`.

- `UnboundSock` encapsula el descriptor de connectex subjacent no encara lligat a un bucle d'esdeuiments concret (implementa `AsRawFd` i `AsFd`; `domain` / `sock_type` mostren el grup de protocols i el tipus), i es pot migrar al nucli de destinació mitjançant `sock_adopt`.
- `LinuxSock` està format per variants d'`io_uring` o `epoll`, i proporciona `raw_fd`, `domain`, `sock_type` i `detach_fd`; la variant d'`io_uring` té també un índex de ranura de fitxer fixa `fixed_idx`, que es dona de baixa automàticament amb la destrucció de la propietat i tanca el descriptor.
- `LinuxBufPool`, `LinuxManagedBuf` i `LinuxManagedBufRaw` proporcionen búfers de recepció gestionats per arenes de pàgines, permeten observar `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` i `mapped_byte_cnt`, i es pot reservar directament un bloc amb `alloc` (retornant un `IoResult`); quan també s'activa `tcp`, la variant d'`io_uring` disposa a més de `pbuf_active`, `pbuf_inc` i `enobuf_cnt`. Les tres observacions retornen `None` en el pool d'`epoll` (els sistemes de tipus pròxim no disposen d'un anell de búfers proporcionat), mentre que el pool de tipus de completament sempre retorna un valor concret; la variant d'`epoll` reserva segons calgui a partir de les indicacions de bytes del nucli.
- Ambdós backends de `LinuxDriver` implementen `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` per defecte); la observació de la taula de fitxers fixos (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) retorna zero sota `epoll`.

### Transmissió TCP i xifratge del nucli

- Quan s'activa la característica `tcp`, `LinuxDriver` implementa `TcpDriver`, que inclou `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (amb suport per a connexió TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`.
- Quan s'activen simultàniament `tcp` i `ktls`, s'exporten `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, les constants `TLS_CIPHER_*` i la sèrie d'estructures `TlsCryptoInfo`. La implementació `AsKtlsFd` de `LinuxSock` informa del resultat emmagatzemat de `probe_kernel_tls` mitjançant `ktls_supported`, i `install_ktls` injecta les claus d'enviament i recepció després de rebutjar, mitjançant `install_ktls_stream`, els descriptors que no siguin de flux.

### Processament per lots d'UDP i agregació de segments

Cal activar la característica `udp`.

- `LinuxDriver` implementa `UdpDriver`, que inclou configuració síncrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), recepció i enviament asíncrons d'un sol paquet i per lots (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), i vies ràpides no bloquejants (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- El límit màxim d'un lot el determina la capacitat del lot; el límit màxim de càrrega útil d'un paquet GSO convergeix segons la família de protocols a 65507 bytes per a IPv4 i 65487 bytes per a IPv6 natiu (si el sondeig de `gso_max_seg` falla o es degrada, retorna 1); quan el nucli no admet `UDP_SEGMENT` o es produeix un error per excedir el límit, es divideix automàticament el paquet o es canvia a la via `sendmmsg` per enviar-lo.

### Connectes de domini Unix

Cal activar la característica `uds`.

- `LinuxDriver` implementa `UdsDriver`, que ofereix `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`, amb suport per a connectes de camí i de l'espai de noms abstracte.

### Operacions de fitxers i enviament sense còpia

- Quan s'obre la característica `fs`, s'exporta `LinuxFile` (`raw_fd` i `AsRawFd`), `LinuxDriver` implementa `FsDriver`, `Cap::direct_io` és veritable, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (sota `io_uring`, `SyncMode::Data` i `SyncMode::Barrier` utilitzen `IORING_FSYNC_DATASYNC`, sota `epoll` correspon a `fdatasync`, `SyncMode::Full` utilitza `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` per defecte, així com `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Quan s'obren simultàniament `fs` i `tcp`, `LinuxDriver` implementa `SendFileDriver::send_file_raw`: `io_uring` emmagatzema canonades aparellades dins del nucli i transporta de manera asíncrona el rang del fitxer al connectex de flux mitjançant `splice`; `epoll` utilitza `sendfile(2)` per completar el mateix enviament sense còpia.
- `io_uring` admet buferos fixos: `register_buf_li` registra una llista d'`IoSliceRaw` amb `IORING_REGISTER_BUFFERS`, `file_read_fixed_at` i `file_write_fixed_at` utilitzen `READ_FIXED` / `WRITE_FIXED` per índex de ranura, evitant el cost de bloqueig de pàgines per a cada transferència; `unregister_buf_li` la dona de baixa, i la destrucció del controlador també la dona de baixa automàticament abans de tancar l'anell.
- `register_buf_li` és un mètode `unsafe`: durant la registració, l'adreça i la longitud del bufer han de mantenir-se vàlides, no poden ser alliberades ni reassignades. El backend `epoll` no té una taula de buferos fixos; la registració retorna `Unsupported` i la baixa és una operació buida.

### Compilació creuada no Linux

Els objectius no Linux no exporten els tipus de controlador, xarxa i fitxers; el cos del crate és buit, garantint que l'espai de treball superior pugui completar la compilació i la verificació entre plataformes en entorns com macOS, Windows, etc.
