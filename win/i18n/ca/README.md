[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Backend de Windows per al temps d'execució de hio, orientat a la cadena d'eines MSVC, implementat directament sobre ports de completació i `IoRing` de Windows 11, que facilita topologia de grups de processadors, despertar entre fils, TCP, UDP, socquets de domini Unix i primitives de fitxers a un bucle d'execució d'un sol nucli.

Els ports de completació de Windows no distingeixen el tipus d'esdeveniment, i una única espera pot recollir diverses registres de completació alhora. `hio_win` crea un port privat amb grau de concurrencia 1 per a cada bucle, i convergeix l'enviament, la recollida i el despertar en el mateix fil; quan hi ha més de 64 processadors lògics, l'afinitat s'codifica per grup de processadors. La capa de fitxers a Windows 11 fa confluir els esdeveniments de completació d'`IoRing` al mateix port mitjançant `NtAssociateWaitCompletionPacket`, i els nuclis antics i les operacions no compatibles tornen a Overlapped.

## Característiques principals

- Múltiples grups de processadors: `WinTopo` llegeix els nuclis de processador, els nodes NUMA i l'afinitat de grups mitjançant `GetLogicalProcessorInformationEx`, i filtra els processadors no disponibles per al procés amb `GetProcessGroupAffinity`; l'identificador del CPU s'codifica com a `número_de_grup << 6 | bit_dins_del_grup`, i en el posicionament s'invoca `SetThreadGroupAffinity`.
- Llindres de completació sense assignació: cada operació en curs ocupa un llindre de 64 bytes, alineat a línia de memòria cau, on els primers 32 bytes cobreixen exactament un `OVERLAPPED` de 64 bits, i l'adreça retornada pel nucli és l'adreça del llindre; una memòria cau de base de pàgina de 4 KB resol l'adreça cap al llindre, i les adreces alienes o caducades es descarten sense fer-ne referència. Una sola crida a `GetQueuedCompletionStatusEx` recull com a màxim 256 registres.
- Despertar sense crides al sistema: `WinWake` coordina l'emissor i el bucle objectiu mitjançant un senyal compartit de tres estats (en marxa, notificat, inactiu); quan el bucle objectiu està en marxa o ja té una notificació pendent, només es modifica el senyal atòmic, i només quan l'objectiu ha entrat en estat inactiu s'envia un registre de despertar amb `PostQueuedCompletionStatus`.
- Resolució diferida de punters estesos: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg` i `WSASendMsg` es consulten un cop per família d'adreces dins de cada bucle i es memoitzen els resultats, també en cas d'error. En la inicialització, es detecta el suport de cada família d'adreces amb `XP1_IFS_HANDLES`; quan s'admet, s'estableixen `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` i `FILE_SKIP_SET_EVENT_ON_HANDLE`, de manera que les completacions síncrones ja no generen registres.
- Recepció gestionada: `tcp_recv_managed` primer espera que hi hagi dades llegibles amb un `WSARecv` de zero bytes, sense reservar búfer; a continuació llegeix el nombre de bytes llegibles amb `FIONREAD`, pren la classe de mida més propera segons l'indicació i llegeix tot d'una.
- Segmentació i coalescència UDP: `UDP_SEND_MSG_SIZE` proporciona segmentació del costat de l'enviament (USO), amb un màxim de 512 segments per operació; el límit de càrrega és de 65507 bytes per a IPv4 i 65487 bytes per a IPv6. `UDP_RECV_MAX_COALESCED_SIZE` activa la coalescència del costat de la recepció (URO), i `UDP_COALESCED_INFO` juntament amb la categoria de trànsit es decoden de la búfer de control de `WSAMSG` validant les fronteres. En adoptar un socquet, es desactiva la notificació d'errors ICMP de port inassolible mitjançant `SIO_UDP_CONNRESET`.
- Socquets de domini Unix: socquets de flux `AF_UNIX` a partir de Windows 10, on les vies es codifiquen en UTF-8 i s'acaben amb NUL; es rebutgen vies buides, noms abstractes, NUL interns i vies excessivament llargues. Abans de connectar, el client s'associa a una adreça buida de tres bytes. En cas de `WSAEADDRINUSE`, només s'eliminen els fitxers de socquet obsolets que siguin punts de resolció reencadenada i per als quals una connexió de proves retorna `WSAECONNREFUSED`.
- Primitives de fitxers i directoris: a Windows 11, `IoRing` gestiona la lectura i escriptura posicionada i la sincronització; l'escriptura en mode d'apendat, les operacions de metadades i els nuclis antics recuren a Overlapped. Les crides bloquejants com l'obertura amb temps d'espera, el canvi de longitud o l'enumeració de directoris es deleguen a `FsOffload`, un fil únic que s'inicia en el primer ús. `TransmitFile` transmet intervals de fitxer al socquet, amb un límit de 0x7FFF_FFFE bytes per operació.

## Control per característiques

| Nom de la característica | Activació vinculada | Capacitats noves                                                                                              |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Característica buida per defecte | Cap | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Cap       | Implementació de `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf` i `NetDriver`              |
| `tcp`      | `net`    | Implementació de `TcpDriver`, connexió mitjançant `AcceptEx`/`ConnectEx`, enviament i recepció vectorials, recepció gestionada        |
| `udp`      | `net`    | Implementació de `UdpDriver`, enviament i recepció per lots de 64 paquets, USO/URO, ECN             |
| `uds`      | `net`    | Implementació de `UdsDriver`, codificació de vies `AF_UNIX` i recollida de vies obsoletes           |
| `fs`       | Cap       | `WinFile`, `IoRingSummary`, implementació de `FsDriver`, detecció d'`IoRing` i `FsOffload`        |
| `signal`   | Cap       | `WinSignal`, implementació de `SignalDriver`, `simulate_ctrl_event`                                |

Quan s'activen `fs` i `tcp` simultàniament, `WinDriver` implementa addicionalment `SendFileDriver` i ofereix `send_file_handle` i `send_file_raw`, fent servir `TransmitFile` per transmetre de fitxer a socquet.

## Disposició de fitxers

- `src/lib.rs`: organització de mòduls, control per característiques i exports públics a l'arrel del crate.
- `src/error.rs`: `WinError` i la conversió cap a `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, taula de llindres, memòria cau d'adreces de pàgina i recollida del port de completació.
- `src/topo.rs`: `WinTopo`, detecció de grups de processadors i NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: senyal compartit de tres estats i despertar mitjançant `PostQueuedCompletionStatus`, implementa `WinWake`.
- `src/ioring.rs`: càrrega dinàmica d'`IoRing`, `IoRingBridge`, `IoRingSummary` i associació de paquets de completació d'espera.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, memòria cau d'extensions Winsock i codificació d'adreces.
- `src/tcp.rs`: implementació de `TcpDriver`, `AcceptEx`/`ConnectEx`, enviament i recepció vectorials, recepció gestionada i `TransmitFile`.
- `src/udp.rs`: implementació de `UdpDriver`, enviament i recepció per lots, missatges de control USO/URO i retrocés paquet a paquet.
- `src/uds.rs`: implementació de `UdsDriver`, codificació d'adreces locals i recollida de vies obsoletes.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` i primitives de fitxers Overlapped.
- `src/signal.rs`: subscripció a esdeveniments de consola i `WinSignal`.
- `examples/wake_cancel.rs`: demostració de despertar entre fils, buidat d'auxili, enviament en espera i recollida d'inactivitat.

## Ús i interfície

L'exemple complet i executable següent correspon a `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one Windows loop.

#[cfg(target_os = "windows")]
use std::io;

#[cfg(target_os = "windows")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};
  use hio_win::{AuxDrain, WinClock, WinPlatform, WinTopo, mono_now_ns};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = WinPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Windows addresses at most 64 CPUs per processor group, so placement uses
    // the group-aware affinity the topology encoded into the CPU identifier.
    WinTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = WinPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = WinClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel record, so the sender keeps
    // ringing until one wake record was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake record must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // No operation is staged for the kernel, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation returns every slot and abandoned payload.
    driver.reclaim_idle();
    assert_eq!(driver.live_slot_cnt(), 0, "every slot must be released");
    assert_eq!(driver.orphan_cnt(), 0, "no abandoned future may remain");
    Ok(())
  }
}

#[cfg(target_os = "windows")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "windows"))]
fn main() {}
```

### Controlador bàsic i despertar entre fils

- `WinPlatform` implementa `Platform`, `probe_topo` retorna `WinTopo`, i `new_driver` crea un `Rc<WinDriver>` lligat al fil actual juntament amb un `WinWake` transmissible entre fils; `WinDriver::new` és equivalent.
- `WinDriver` implementa `IoDriver`: `flush_submit` buida primer les fonts auxiliars i les lliures de senyal, i quan `fs` està activat es buida també la cua circular; `submit_wait(None)` espera una completació, un despertar o un senyal, mentre que `Some(d)` limita la durada de l'espera, i una durada nul·la fa només una recollida no bloquejant; `reclaim_idle` recupera pàgines de llindres inactives, càrregues orfes i ganxos febles caducats; també s'ofereixen `has_dirty_reclaim`, `raw_poll_handle` i `local_wake`.
- `WinDriver` inclou `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` i `nop_with_buf`; amb `net` activat s'ofereix `wsa_ext_query_cnt`.
- `AuxDrain::drain` retorna el nombre d'entrades processades en aquest cicle. `submit_wait` buida les fonts registrades un cop abans d'entrar al nucli i un altre cop en retornar, de manera que les entrades introduïdes pel fil principal no calgui esperar el cronometrador, i les entrades d'altres fils arriben amb el despertar.
- `WinWake` implementa `RemoteWake`, i `wake` es pot cridar des de qualsevol fil. Un cop tancat el gestor, la crida esdevé una operació nul·la; quan el bucle objectiu està en marxa o ja té notificacions pendents, només es modifica el senyal compartit, i només quan l'objectiu està inactiu s'envia un registre de despertar. `post_cnt` compta les lliures que realment entren al nucli.

### Detecció de topologia i rellotge

- `WinTopo` implementa `Topology`, llegeix els nuclis de processador, els nodes NUMA i els grups de processadors, filtra segons els grups disponibles per al procés i ordena `allowed_cpu_li` per node, nucli físic i número. `pin_current` associa el fil actual mitjançant afinitat de grup, i `pin_verify` llegeix el número de grup i la màscara per a validació.
- `WinClock` implementa `Clock`; tant `now_ns` com `mono_now_ns` llegeixen el comptador de rendiment; la freqüència es llegeix i es memoitza només en la primera consulta, i la conversió utilitza un valor intermedi de 128 bits per evitar desbordaments.
- El mòdul `platform` només existeix en compilacions per a Windows, i `IS_NATIVE` és sempre cert.

### Socquets i búfers generals

Cal activar la característica `net`.

- `UnboundSock` encapsula un descriptor encara no assignat a cap bucle, implementa `AsRawSocket` i `AsSocket`, permet consultar la família de protocol i el tipus amb `domain` i `sock_type`, i es pot desplaçar per valor entre fils.
- `WinSock` és un socquet ja adoptat per un bucle; ofereix `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` i `is_bound`, i implementa `AsRawSocket`; amb `tcp` activat, també implementa `AsKtlsFd`. En la destrucció, primer es cancel·len totes les operacions en curs del gestor i després es tanca el descriptor.
- `WinBufPool` ofereix `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` i `mapped_byte_cnt`; `WinManagedBuf` ofereix `len`, `cap`, `is_empty`, `class` i `as_slice`, i implementa `Deref<[u8]>` i `AsRef<[u8]>`.
- `WinDriver` implementa `NetDriver` i ofereix `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` i `sock_close`. Tots els socquets s'obren en mode solap i no hereable, i es configuren en mode no bloquejant; en adoptar-se, s'associen al port d'aquest bucle i s'apliquen la reutilització d'adreces, `TCP_NODELAY`, els búfers d'enviament i recepció, i `IPV6_V6ONLY` segons `SockCfg`.

### Transmissió TCP

- Amb la característica `tcp` activada, `WinDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`.
- `tcp_accept_unbound` accepta mitjançant `AcceptEx`; el nou descriptor s'obre fora del port, de manera que es pot desplaçar primer a un altre nucli i després adoptar-se. `tcp_connect` i `tcp_connect_with` estableixen la connexió amb `ConnectEx`, i el segon envia el primer paquet junt amb el negociat.
- L'enviament i la recepció vectorials utilitzen com a límit 16 estructures `WSABUF` en memòria apil; en excedir-ho, es traslladen al mont. `tcp_send_zc` és equivalent a `tcp_send`; l'enviament solap en si mateix ja no copia el búfer del cridador.
- `tcp_recv_managed` espera que hi hagi dades amb un `WSARecv` de zero bytes, llegeix `FIONREAD` i pren el bloc de la piscina de la mida mínima segons l'indicació; si les dades les agafen un altre lector, es retorna el bloc a la piscina i es torna a esperar.
- Quan s'activen `fs` i `tcp` alhora, `WinDriver::send_file_handle` i `SendFileDriver::send_file_raw` utilitzen `TransmitFile` per transportar per blocs, amb un límit de 0x7FFF_FFFE bytes per bloc; si el fitxer finalitza abans, es retorna el nombre de bytes enviats.

### Lot de treball UDP i segmentació

Cal activar la característica `udp`.

- `WinDriver` implementa `UdpDriver`, que inclou configuració síncrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), enviament i recepció asíncrons de paquets individuals i per lots (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) i camins ràpids no bloquejants (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- El màxim per lot és de 64 datagrames, i l'enviament segmentat suporta fins a 512 segments. `gso_max_seg` llegeix `UDP_SEND_MSG_SIZE` per determinar si el proveïdor admet USO; en cas afirmatiu retorna el pressupost complet de càrrega, altrament retorna 1; els errors per manca de suport a la segmentació o per excés de mida es resolen retrocedint automàticament a l'enviament paquet a paquet.
- `set_gro` activa la coalescència de recepció amb `UDP_RECV_MAX_COALESCED_SIZE`; els proveïdors que no ho admeten ignoren aquesta configuració. La búfer de control dels missatges de recepció es valida entrada per entrada segons longitud i desplaçament, i en cas de truncament o dany s'interromp la decodificació.
- `set_tos_ecn` escriu `IP_TOS` per a IPv4 i `IPV6_TCLASS` per a IPv6; el receptor extreu els dos bits menys significatius de la categoria de trànsit annexada via `IP_RECVTOS` o `IPV6_RECVTCLASS` com a punt de codi ECN.
- Els socquets de datagrames, en adoptar-se, utilitzen `SIO_UDP_CONNRESET = FALSE` per impedir que els errors ICMP de port inassolible apareguin com a `WSAECONNRESET` en recepcions posteriors; s'activen simultàniament `IP_RECVTOS`, i per a IPv6 s'afegixen `IPV6_RECVTCLASS` i `IP_RECVTOS`.

### Socquets de domini Unix

Cal activar la característica `uds`.

- `WinDriver` implementa `UdsDriver` i ofereix `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`.
- La via ha de ser una via del sistema de fitxers codificable en UTF-8; es rebutgen vies buides, noms abstractes que comencin amb NUL, NUL interns i longituds que, amb el NUL final inclòs, no caben a `sun_path`.
- Windows requereix que el socquet objectiu de `ConnectEx` tingui primer una adreça local, de manera que el client s'associa primer a una adreça buida de tres bytes; `AcceptEx` reserva emmagatzematge complet d'adreces per a ambdós costats en cada recepció, juntament amb el marge que documenta l'especificació.
- Quan `uds_bind` troba `WSAEADDRINUSE`, examina l'entrada: només s'eliminen i es reintente els fitxers de socquet que siguin punts de resolció reencadenada i per als quals una connexió de proves retorna `WSAECONNREFUSED`; els escoltadors actius, els fitxers comuns, els directoris i els enllaços simbòlics es mantenen intactes.

### Operacions de fitxers i enviament sense còpia

Cal activar la característica `fs`.

- `WinFile` implementa `AsRawHandle` i `Debug`. El gestor es desa com a `Rc<OwnedHandle>`; cada operació en curs manté el seu propi clon, i fins i tot en cancel·lar el futur i descartar el valor, el darrer tenidor el tanca.
- `WinDriver` implementa `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, així com `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` i `fs_read_dir`.
- `file_read_at` i `file_write_at` s'envien a `IoRing` quan està disponible; l'escriptura en mode d'apendat i els gestors de fitxer no compatibles recuren a Overlapped. `file_sync` prioritza la sincronització per anella i, en fallar, delega a `FsOffload`. `file_set_len` i `file_alloc` s'acaben amb `FileEndOfFileInfo` i `FileAllocationInfo` de `SetFileInformationByHandle`; el segon només amplia la reserva sense reduir-la. `file_advise` no modifica dades i retorna èxit directament.
- `overlapped_read_at` i `overlapped_write_at` forcen el camí del port de completació, cosa que facilita fixar les branques de retrocés en nuclis que suporten anelles per a validació. `fs_offload_pending_cnt` i `fs_offload_orphan_cnt` observen tasques pendents no completades i cancel·lades però no recollides.
- `FsOffload` s'activa en la primera crida de fitxer bloquejant i executa en un sol fil les operacions d'obertura, sincronització, canvi de longitud, preasignació, metadades i directoris; les tasques arriben per un canal, i el resultat de completació junt amb un despertar torna al bucle; en sortir del bucle, primer es tanca el canal i després s'espera que el fil acabi.
- `ioring_info` retorna `Option<IoRingSummary>`, on `version`, `sq_size`, `cq_size` i `can_read`, `can_write`, `can_flush`, `can_cancel` descriuen l'anella actual; `ioring_sentinel_cnt` i `ioring_cqe_cnt` compten registres de despertar i elements de completació. Quan l'anella no està disponible, totes les operacions mantenen el retrocés a Overlapped.

### Senyals de consola

Cal activar la característica `signal`.

- `WinSignal` és un gestor de subscripció a esdeveniments de consola; `WinDriver` implementa `SignalDriver`: `signal_supported` retorna `SignalSet::SHUTDOWN`, que cobreix interrupció, sortida, tancament, tancament de sessió i terminació (`CTRL_CLOSE_EVENT` es mapeja a `SignalKind::Close`, i `SignalKind::Hangup` només el proporciona Unix, per la qual cosa aquí es retorna no suportat); `signal_open` valida el conjunt sol·licitat, i `signal_next` espera la següent lliura. El gestor només fa referència feble al bucle al qual pertany, i en destruir el bucle, les crides retornen error; utilitzar-lo des del controlador d'un altre bucle es rebutja, i `signal_close` allibera la subscripció de manera idempotent. Abans d'obrir un nou gestor, es recullen les lliures històriques; els esdeveniments no es repreten sobre el nou gestor.

### Compilació creuada no Windows

En objectius no Windows no es compilen els mòduls de controladors, xarxa, fitxers i senyals; només s'exporten `WinError` i `From<WinError> for io::Error`, i el mòdul `platform` tampoc no existeix. Així, el workspace superior pot completar compilacions i verificacions multiplataforma en entorns com Linux, macOS, etc.
