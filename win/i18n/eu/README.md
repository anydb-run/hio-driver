[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio exekuzio-garairako Windows atzealdea, MSVC tresna-multzoari zuzendua, amaiera-ataketan eta Windows 11ko `IoRing`-en zuzenean oinarritua, eta prozesadore-taldeen topologia, hariarteko esnatzea, TCP, UDP, Unix domeinuko socket-ak eta fitxategi-primitibak eskaintzen dizkio nukleo bakarreko exekuzio-begiztari.

Windows-eko amaiera-atakak ez dute gertaera-mota bereizten, eta itxaronaldi bakarrean amaiera-erregistro bat baino gehiago biltzen dira. `hio_win`-ek begizta bakoitzeko 1eko konkurrentzia duen ataka pribatu bat sortzen du, eta bidalketa, bilketa eta esnatzea hari berean biltzen ditu; prozesadore logiko 64 baino gehiago daudenean, afinitatea prozesadore-taldeen arabera kodetzen da. Fitxategi-geruzak Windows 11n `IoRing`-en amaiera-gertaerak `NtAssociateWaitCompletionPacket` bidez ataka berean integratzen ditu, eta kernel zaharretan eta onartzen ez diren eragiketetan Overlapped-ra erortzen da.

## Ezaugarri nagusiak

- Prozesadore-talde anitzak: `WinTopo`-k `GetLogicalProcessorInformationEx` bidez prozesadore-nukleoak, NUMA nodoak eta talde-afinitatea irakurtzen ditu, eta `GetProcessGroupAffinity` erabiltzen du prozesuak erabil ezin ditzakeen prozesadoreak iragazteko; CPU identifikatzailea `talde-zenbakia << 6 | taldeko bita` gisa kodetzen da, eta kokatzean `SetThreadGroupAffinity` deitzen da.
- Banaketarik gabeko amaiera-zirrikituak: abian den eragiketa bakoitzak 64 byteko eta cache-lerroarekin lerrokatutako zirrikitu bat okupatzen du; lehen 32 byteek 64 biteko `OVERLAPPED` zehatz estaltzen dute, eta kernelak itzultzen duen helbidea zirrikituaren helbidea bera da; 4 KB-ko orri-oinarrien cache-ak helbidea berriro zirrikitu bihurtzen du, eta kanpoko edo zaharkitutako helbideak erreferentziatu gabe baztertzen dira. `GetQueuedCompletionStatusEx` dei bakoitzak gehienez 256 erregistro biltzen ditu.
- Sistema-deirik gabeko esnatzea: `WinWake`-ek exekutatzen, jakinarazita eta inaktibo hiru egoera dituen bandera partekatu bat erabiltzen du bidaltzailea eta helburuko begizta koordinatzeko; helburuko begizta exekutatzen denean edo dagoeneko jakinarazpen zain bat dagoenean bandera atomikoa bakarrik aldatzen da, eta helburua inaktibotu denean bakarrik bidaltzen da esnatze-erregistro bat `PostQueuedCompletionStatus` bidez.
- Hedapen-erakusleen ebazpen atzeratua: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg` eta `WSASendMsg` helbide-familia bakoitzeko begizta bakoitzean behin kontsultatzen dira eta emaitza cache-an gordetzen da, hutsegiteak ere. Abioan `XP1_IFS_HANDLES` erabiltzen da helbide-familia bakoitza aztertzeko eta, onartzen denean, `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` eta `FILE_SKIP_SET_EVENT_ON_HANDLE` ezartzen dira, sinkronoki osatutako eragiketek erregistrorik bidali ez dezaten.
- Jasotze kudeatua: `tcp_recv_managed`-ek lehenik zero byteko `WSARecv` erabiltzen du irakur daitekeen arte itxaroteko, bufferrarik okupatu gabe; gero `FIONREAD` bidez irakur daitezkeen byte kopurua irakurtzen du, iradokitzailearen arabera hurbileneko tamaina-klasea mailegatzen du, eta denak behin irakurtzen ditu.
- UDP segmentazioa eta batzea: `UDP_SEND_MSG_SIZE`-k bidalketa-aldeko segmentazioa (USO) eskaintzen du, gehienez 512 segmentu aldi bakoitzeko, IPv4ko karga-muga 65507 bytekoa eta IPv6koa 65487 bytekoa izanik; `UDP_RECV_MAX_COALESCED_SIZE`-k jasotze-aldeko batzea (URO) aktibatzen du, eta `UDP_COALESCED_INFO` eta trafiko-klasea `WSAMSG`-ren kontrol-bufferretatik mugak egiaztatuz deskodetzen dira. Socket-ak bereganatzean `SIO_UDP_CONNRESET` erabiltzen da ICMP ataka-eskuraezinaren erroreen jakinarazpena desaktibatzeko.
- Unix domeinuko socket-ak: Windows 10etik aurrerako `AF_UNIX` korronte-socket-ak; bideak UTF-8 gisa kodetzen dira eta NUL-rekin amaitzen, eta bide hutsak, izen abstraktuak, barneko NUL-ak eta luzeegiak diren bideak baztertzen dira; bezeroak konektatu aurretik hiru byteko helbide huts bati lotzen zaio. `WSAEADDRINUSE` gertatzean, birbideratze-puntua izaten jarraitzen duen eta probako konexioak `WSAECONNREFUSED` itzultzen duen zaharkitutako socket-fitxategia bakarrik ezabatzen da.
- Fitxategi eta direktorio-primitibak: Windows 11ko `IoRing`-ek posizio zehatzeko irakurketa eta idazketak eta flush-a egiten ditu, eta eransketa-idazketek, metadatu-eragiketek eta kernel zaharrek Overlapped erabiltzen dute; bideak irekitzea, luzera aldatzea eta direktorioak zerrendatzea bezalako deia blokeatzaileak lehen erabileran abiatzen den hari bakarreko `FsOffload`-ri uzten zaizkio. `TransmitFile`-ek fitxategi-tarte bat socket-ra bidaltzen du, gehienez 0x7FFF_FFFE byte aldi bakoitzeko.

## Ezaugarrien aktibazio-baldintzak

| Ezaugarri-izena | Elkarrekin aktibatzen duena | Gaitasun berriak |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Ezaugarri huts lehenetsia | Bat ere ez | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | Bat ere ez | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf` eta `NetDriver`-en inplementazioa |
| `tcp` | `net` | `TcpDriver`-en inplementazioa, `AcceptEx`/`ConnectEx` bidezko konexio-ezarpena, bektorizatutako igorpen eta jasotzea eta jasotze kudeatua |
| `udp` | `net` | `UdpDriver`-en inplementazioa, 64 paketerainoko multzo-bidalketa eta -jasotzea, USO/URO eta ECN |
| `uds` | `net` | `UdsDriver`-en inplementazioa, `AF_UNIX` bideen kodetzea eta bide zaharkituen berreskurapena |
| `fs` | Bat ere ez | `WinFile`, `IoRingSummary`, `FsDriver`-en inplementazioa, `IoRing` detektatzea eta `FsOffload` |
| `signal` | Bat ere ez | `WinSignal`, `SignalDriver`-en inplementazioa eta `simulate_ctrl_event` |

`fs` eta `tcp` aldi berean aktibatzean, `WinDriver`-ek `SendFileDriver` ere inplementatzen du eta `send_file_handle` eta `send_file_raw` eskaintzen ditu, `TransmitFile` erabiliz fitxategia socket-era bidaltzeko.

## Fitxategien antolaketa

- `src/lib.rs`: moduluen antolaketa, ezaugarrien aktibazio-baldintzak eta crate-aren erroko esportazio publikoak.
- `src/error.rs`: `WinError` eta `io::Error`-ra bihurtzea.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, zirrikitu-taula, orri-helbideen cache-a eta amaiera-ataketako bilketa.
- `src/topo.rs`: `WinTopo`, prozesadore-talde eta NUMA detektatzea, `WinClock` eta `mono_now_ns`.
- `src/wake.rs`: hiru egoerako esnatze-bandera eta `PostQueuedCompletionStatus` bidezko esnatzea; `WinWake` inplementatzen du.
- `src/ioring.rs`: `IoRing` dinamikoki kargatzea, `IoRingBridge`, `IoRingSummary` eta itxaronaldiaren amaiera-paketearen elkartzea.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock hedapen-cachea eta helbide-kodetzea.
- `src/tcp.rs`: `TcpDriver`-en inplementazioa, `AcceptEx`/`ConnectEx`, bektorizatutako igorpen eta jasotzea, jasotze kudeatua eta `TransmitFile`.
- `src/udp.rs`: `UdpDriver`-en inplementazioa, multzo-bidalketa eta -jasotzea, USO/URO kontrol-mezuak eta paketez-paketeko atzeraerorketa.
- `src/uds.rs`: `UdsDriver`-en inplementazioa, helbide lokalen kodetzea eta bide zaharkituen berreskurapena.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` eta Overlapped fitxategi-primitibak.
- `src/signal.rs`: kontsolako gertaera-harpidetza eta `WinSignal`.
- `examples/wake_cancel.rs`: hariarteko esnatzearen, laguntza-hustearen, behin-behineko bidalketen eta inaktibotasun-berreskurapenaren demostrazioa.

## Erabilera eta interfazea

Hurrengo adibide oso exekutagarriak `examples/wake_cancel.rs` dagokio:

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

### Oinarrizko kontrolatzailea eta hariarteko esnatzea

- `WinPlatform`-ek `Platform` inplementatzen du, `probe_topo`-k `WinTopo` itzultzen du, eta `new_driver`-ek uneko hariari lotutako `Rc<WinDriver>` eta harien artean transferi daitekeen `WinWake` sortzen ditu; `WinDriver::new` ere baliokidea da.
- `WinDriver`-ek `IoDriver` inplementatzen du: `flush_submit`-ek lehenik laguntza-iturriak eta seinale-bidalketak husten ditu eta, `fs` aktibatuta dagoenean, eraztun-ilara ere husten du; `submit_wait(None)` amaiera, esnatze edo seinale baten zain itxaroten du, `Some(d)`-k itxaronaldiaren iraupena mugatzen du, eta iraupen nuluak bilketa ez-blokeatzaile bat bakarrik egiten du; `reclaim_idle`-k zirrikitu-orri inaktiboak, karga umezurtzak eta iraungitutako kako ahulak berreskuratzen ditu; gainera, `has_dirty_reclaim`, `raw_poll_handle` eta `local_wake` eskaintzen ditu.
- `WinDriver`-ek berez `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` eta `nop_with_buf` ditu; `net` aktibatu ondoren `wsa_ext_query_cnt` ere eskaintzen du.
- `AuxDrain::drain`-ek txanda horretan prozesatutako sarrera-kopurua itzultzen du. `submit_wait`-ek kernelera sartu aurretik eta itzuli ondoren behin erregistratutako iturriak husten ditu; beraz, nukleoko hariak sartutako sarrerek ez dute tenporizadorearen zain itxaron behar, eta beste hariek sartutakoak esnatzearekin batera iristen dira.
- `WinWake`-ek `RemoteWake` inplementatzen du, eta `wake` edozein haritan deitu daiteke. Handle-a itxi ondoren deia eragiketa huts bihurtzen da; helburuko begizta exekutatzen denean edo dagoeneko jakinarazpen zain bat dagoenean bandera partekatua bakarrik aldatzen da, eta helburua inaktibo dagoenean bakarrik bidaltzen da esnatze-erregistroa. `post_cnt`-k benetan kernelera iristen diren bidalketa-kopurua zenbatzen du.

### Topologia-detektatzea eta erlojua

- `WinTopo`-k `Topology` inplementatzen du, prozesadore-nukleoak, NUMA nodoak eta prozesadore-taldeak irakurtzen ditu, prozesuarentzat erabilgarri dauden taldeen arabera iragazten du, eta `allowed_cpu_li` nodoa, nukleo fisikoa eta zenbakiaren arabera ordenatzen du. `pin_current`-ek talde-afinitatearen bidez uneko haria lotzen du, eta `pin_verify`-k talde-zenbakia eta maskara berriro irakurtzen ditu egiaztatzeko.
- `WinClock`-ek `Clock` inplementatzen du, eta `now_ns` eta `mono_now_ns` biak errendimendu-kontagailua irakurtzen dute; maiztasuna lehen kontsultan bakarrik irakurri eta cache-an gordetzen da, eta bihurketak 128 biteko tarteko balioa erabiltzen du gainezkatzea ekiditeko.
- `platform` modulua Windows-erako eraikuntzetan bakarrik existitzen da, eta `IS_NATIVE` beti da egia.

### Socket generikoak eta bufferrak

`net` ezaugarria aktibatu behar da.

- `UnboundSock`-ek oraindik begizta bati esleitu ez zaion deskriptorea kapsulatzen du, `AsRawSocket` eta `AsSocket` inplementatzen ditu, `domain` eta `sock_type` erabil daitezke protokolo-familia eta mota kontsultatzeko, eta balioz harien artean lekuz alda daiteke.
- `WinSock` begizta batek bereganatutako socket-a da, eta `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` eta `is_bound` eskaintzen ditu, `AsRawSocket` inplementatzeaz gain; `tcp` aktibatu ondoren `AsKtlsFd` ere inplementatzen du. Destrukzioan lehenik handle horren abian dauden eragiketa guztiak bertan behera uzten dira eta gero deskriptorea ixten da.
- `WinBufPool`-ek `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` eta `mapped_byte_cnt` eskaintzen ditu; `WinManagedBuf`-ek `len`, `cap`, `is_empty`, `class` eta `as_slice` eskaintzen ditu, eta `Deref<[u8]>` eta `AsRef<[u8]>` inplementatzen ditu.
- `WinDriver`-ek `NetDriver` inplementatzen du eta `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` eta `sock_close` eskaintzen ditu. Socket guztiak Overlapped moduan eta herentziarik gabe irekitzen dira, eta ez-blokeatzaile gisa ezartzen dira; bereganatzean begizta honen atakari lotzen zaizkio eta `SockCfg`-ren arabera helbide-berrerabilpena, `TCP_NODELAY`, bidalketa- eta jasotze-bufferrak eta `IPV6_V6ONLY` aplikatzen dira.

### TCP garraioa

- `tcp` ezaugarria aktibatu ondoren, `WinDriver`-ek `TcpDriver` inplementatzen du: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` eta `tcp_shutdown`.
- `tcp_accept_unbound`-ek `AcceptEx` erabiltzen du jasotzeko, eta deskriptore berria atakaren kanpo irekitzen da, beste nukleo batzuetara lekuz aldatu eta gero bereganatu ahal izateko; `tcp_connect` eta `tcp_connect_with` `ConnectEx` erabiltzen dute konexioa ezartzeko, eta bigarenak lehen paketea esku-emuarekin batera bidaltzen du.
- Bektorizatutako igorpen eta jasotzeak 16 `WSABUF` txertatu arte egiten dira, eta hortik aurrera pilara pasatzen dira; `tcp_send_zc` eta `tcp_send` berdinak dira, Overlapped bidalketak berak ez ditu deitzailearen bufferrak berriz kopiatzen.
- `tcp_recv_managed`-ek zero byteko `WSARecv` erabiltzen du irakur daitekeen arte itxaroteko eta, `FIONREAD` irakurri ondoren, iradokitzaileari jarraituz ertaineko tamaina txikieneko blokea mailegatzen du; beste irakurle batek datuak hartzen baditu, ertain-blokea itzuli eta berriro itxaroten du.
- `fs` eta `tcp` aldi berean aktibatzean, `WinDriver::send_file_handle` eta `SendFileDriver::send_file_raw` `TransmitFile` erabiltzen dute blokeka eramateko, gehienez 0x7FFF_FFFE byte blokeko; fitxategia aurretik amaitzen bada, jadanik bidalitako byte kopurua itzultzen da.

### UDP multzokatzea eta segmentazioa

`udp` ezaugarria aktibatu behar da.

- `WinDriver`-ek `UdpDriver` inplementatzen du, konfigurazio sinkronoarekin (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), pakete bakarreko eta multzokako bidalketa eta jasotze asinkronoarekin (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) eta bide azkar ez-blokeatzaileekin (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Multzo bakoitzeko gehienez 64 datagrama daude, eta bidalketa segmentatuak gehienez 512 segmentu ditu. `gso_max_seg`-ek `UDP_SEND_MSG_SIZE` irakurtzen du hornitzaileak USO onartzen duen zehazteko, eta onartzen denean karga osoaren aurrekontua itzultzen du, bestela 1; segmentazioa onartzen ez duten edo muga gainditzen duten erroreak automatikoki paketez-paketeko bidalketara erortzen dira.
- `set_gro`-k `UDP_RECV_MAX_COALESCED_SIZE` erabiltzen du jasotze-batzea aktibatu edo desaktibatzeko; ez duten hornitzaileek ez dute ezarpen hori kontuan hartzen. Jasotako mezuen kontrol-bufferrak luzera eta desplazamendua sarreraz sarrera egiaztatzen dituzte, eta deskodetzea gelditzen da moztu edo hondatuta daudenean.
- `set_tos_ecn`-ek IPv4rako `IP_TOS` eta IPv6rako `IPV6_TCLASS` idazten ditu; jasotzaileak `IP_RECVTOS` edo `IPV6_RECVTCLASS` bidez erantsitako trafiko-klaseko bi bit baxuenak hartzen ditu ECN kode-puntu gisa.
- Datagrama-socket-ak bereganatzean `SIO_UDP_CONNRESET = FALSE` erabiltzen da ICMP ataka-eskuraezinak hurrengo jasotzeetan `WSAECONNRESET` gisa agertzea eragozteko; aldi berean `IP_RECVTOS` aktibatzen da, eta IPv6n `IPV6_RECVTCLASS` eta `IP_RECVTOS` ere aktibatzen dira.

### Unix domeinuko socket-ak

`uds` ezaugarria aktibatu behar da.

- `WinDriver`-ek `UdsDriver` inplementatzen du eta `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` eta `uds_shutdown` eskaintzen ditu.
- Bideak fitxategi-sistemako bidea izan behar du, UTF-8 gisa koda daitekeena; bide hutsak, lehen bytea NUL duten izen abstraktuak, barneko NUL-ak eta amaierako NUL barne `sun_path`-en sartzen ez diren luzerak baztertzen dira.
- Windows-ek eskatzen du `ConnectEx`-en helburuko socket-ak aurretik helbide lokal bat izatea, eta horregatik bezeroa hiru byteko helbide huts bati lotzen zaio aurretik; `AcceptEx`-ek jasotze bakoitzeko bi aldeetako helbide-biltegi osoa eta dokumentazioak eskatzen duen gehigarria erreserbatzen ditu.
- `uds_bind`-ek `WSAEADDRINUSE` aurkitzean sarrera hori egiaztatzen du: birbideratze-puntua izaten jarraitzen duen eta probako konexioak `WSAECONNREFUSED` itzultzen duen socket-fitxategia bakarrik ezabatu eta berriro saiatzen da; aktiboki entzuten ari direnak, fitxategi arruntak, direktorioak eta esteka sinbolikoak ez dira aldatzen.

### Fitxategi-eragiketak eta kopiaturik gabeko bidalketa

`fs` ezaugarria aktibatu behar da.

- `WinFile`-ek `AsRawHandle` eta `Debug` inplementatzen ditu. Handle-a `Rc<OwnedHandle>` batean gordetzen da, abian den eragiketa bakoitzak bere klon propioa du, eta future-a bertan behera utzi eta balioa baztertu ondoren ere azken jabeak ixten du.
- `WinDriver`-ek `FsDriver` inplementatzen du: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, eta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` eta `file_write_at` erabilgarri dagoenean `IoRing`-era bidaltzen dira, eta eransketa-idazketek eta onartzen ez diren fitxategi-handle-ek Overlapped erabiltzen dute; `file_sync`-ek lehenik eraztunaren bidez sinkronizatzen saiatzen da eta hutsegitean `FsOffload`-ri uzten zaio; `file_set_len` eta `file_alloc` `SetFileInformationByHandle`-en `FileEndOfFileInfo` eta `FileAllocationInfo` erabiliz osatzen dira, eta bigarenak erreserba handitzen du bakarrik, inoiz ez txikitzen; `file_advise`-ek ez du daturik aldatzen eta arrakasta zuzenean itzultzen du.
- `overlapped_read_at` eta `overlapped_write_at` amaiera-atakako bidea erabiltzera behartzen dira, atzeraerorketa-adarrak eraztuna onartzen duten kerneletan erraz egiaztatu ahal izateko. `fs_offload_pending_cnt` eta `fs_offload_orphan_cnt` erabiltzen dira amaitu gabeko eta bertan behera utzi baina oraindik bildu gabeko zereginak behatzeko.
- `FsOffload` lehen fitxategi-dei blokeatzailean abiatzen da, eta hari bakar batek irekitzea, sinkronizatzea, luzera aldatzea, aurreesleipena, metadatuak eta direktorio-eragiketak egiten ditu; zereginak kanal baten bidez iristen dira, eta amaierako emaitza eta esnatze bat begiztara itzultzen dira; begiztatik irtetean lehenik kanala ixten da eta gero haria amaitzeko itxaroten da.
- `ioring_info`-k `Option<IoRingSummary>` itzultzen du, eta horretako `version`, `sq_size`, `cq_size`, `can_read`, `can_write`, `can_flush` eta `can_cancel` eremuek uneko eraztuna deskribatzen dute; `ioring_sentinel_cnt` eta `ioring_cqe_cnt` esnatze-erregistroak eta amaiera-sarrerak zenbatzen dituzte. Eraztuna erabilgarri ez dagoenean eragiketa guztiek Overlapped atzeraerorketa mantentzen dute.

### Kontsolako seinaleak

`signal` ezaugarria aktibatu behar da.

- `WinSignal` kontsolako gertaera-harpidetzaren handle-a da, eta `WinDriver`-ek `SignalDriver` inplementatzen du: `signal_supported`-ek `SignalSet::SHUTDOWN` itzultzen du, etena, irtetea, ixtea, saio-ixtea eta itzaltzea barne (`CTRL_CLOSE_EVENT` `SignalKind::Close`-ra mapatzen da, eta `SignalKind::Hangup` Unix-ek bakarrik eskaintzen du, hemen onartzen ez dela itzultzen da); `signal_open`-ek eskatutako multzoa balioztatzen du eta `signal_next`-ek hurrengo bidalketa itxaroten du. Handle-ak bere begiztaren erreferentzia ahula bakarrik du, eta begizta suntsitu ondoren deiek errorea itzultzen dute; beste begizta baten kontrolatzailearen bidez handle hori erabiltzea baztertzen da, eta `signal_close`-k harpidetza modu idempotentean askatzen du. Handle berri bat ireki aurretik aurreko bidalketak biltzen dira, eta gertaerak ez zaizkio berriro erreproduzitzen.

### Windows ez diren sistemetarako gurutzatutako eraikuntza

Windows ez diren helburuetan ez dira kontrolatzailearen, sarearen, fitxategien eta seinaleen moduluak konpilatzen; `WinError` eta `From<WinError> for io::Error` bakarrik esportatzen dira, eta `platform` modulua ere ez dago. Horri esker, goi-mailako lan-areak Linux, macOS eta antzeko inguruneetan plataforma-arteko konpilazioa eta egiaztapena egin ditzake.
