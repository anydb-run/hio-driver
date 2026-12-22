# hio_mac

hio-runtidens macOS-bakände, implementerad direkt på `kqueue`-gränssnittets `kevent64`, som tillhandahåller en enjärnsexekveringsloop med topologi- och tjänstekvalitetsstyrning, uppväckningar mellan trådar, kachering av socket-tillstånd, TCP, UDP, Unix-domänsockets samt en filpool som startas vid behov.

macOS saknar `eventfd` och stödjer ingen asynkron inskickning till sockets. `hio_mac` bär loopen med en enda `kqueue`-beskrivare; inskickning, skörd och uppväckning konvergerar alla till samma väg; vanliga filer kan inte drivas av `kqueue` och lämnas över till filpooltrådar som startas vid behov.

## Kärnfunktioner

- Händelseloop för en enda deskriptor: inskickning, skördning och väckning delar en `kqueue`; ändringar lämnas till kärnan i batchar om 128 poster och `EV_ERROR`-kvittenser läses, maxgränsen för händelsebatchar är också 128.
- Kanttriggad beredskap: Vid första adopteringen sätts `EVFILT_READ` och `EVFILT_WRITE` (`EV_CLEAR`) i vänteläge, och registreringarna skickas samlade med nästa `submit_wait`-runda; i steady state skickas inga fler ändringar för sändning och mottagning. Handtagslappar delar motorns `hio_reactor::Sock` och ansluter direkt till `Rc<SockReady>`-enjärnskachen, låsfri på den kritiska sökvägen. Efter lyckad inskickning skrivs `set_registered(true)` direkt utifrån den förbrukade prefixen, utan att dekodera `udata` eller slå upp i tabell; parade filters markeringskostnad är oberoende av ändringslängd; den förbrukade prefixen framdrivs av `change_head`-pekaren utan att flytta svansen. När prefixen avbryts mitt i ett par förblir paret outsett och endast den förbrukade kvantiteten dras bort; vid frigörning av en socket slås bara dess ändringar med gravsten och motsvarande outsatte poster tas bort, svansen komprimeras en gång vid nästa inskickning utan att omordna övriga index för varje socket.
- Partitionerad fördröjd frigörning: När en loop med utlånade beskrivare stängs, köas frigöringsposter grupperat efter ägarloopen; varje runda plockar endast denna loops grupp, väntande poster från andra loopar deltar inte i skanning, och grupper från försvunna loopar frigörs enhetligt av denna tråd innan kärnans slutförande.
- Basids- och justeringsanpassning: `getattrlistbulk`-batchbufferten avrundas uppåt enligt `hio_buf::page_byte()`; `F_PREALLOCATE`-intervall avrundas utåt enligt `hio_buf::io_align()` (med basida på minst 4 KiB), och 4 KiB används inte längre som sidstorlek för Apple Silicon.
- Trådöverskridande väckning: `MacWake` håller en delad vakenflagga och en registrerad `EVFILT_USER`; när målloopen kör ändras endast flaggan, först när målet sover eller är på väg att somna går `NOTE_TRIGGER` in i kärnan.
- Tjänstekvalitetsplacering: `MacTopo` tolkar prestanda- och effektivitet kärnor från `hw.perflevel*`, sätter `pthread`-tjänstekvalitetsklass vid placering och bifogar Mach-cache-afinitetstips; händelseloopen använder `QOS_CLASS_USER_INTERACTIVE`, blockerande arbetstrådar kan erhålla `QOS_CLASS_UTILITY` via `background_worker_init`, vid kärnans avslag bevaras endast den ärftliga klassen; diskpoolens arbetstrådklass upptäcks av `hio_fsblock` själv.
- Fakultativ diskpool: `hio_fsblock::FsPool` startas vid första filoperationen, arbetstrådar placeras på prestandakärnor med `QOS_CLASS_USER_INITIATED` för att undvika synkroniserad burst-krosskluster-uppväkningsfördröjning; kärnan och arbetstrådarna kommunicerar via två 128-bytesjusterade ringar med en producenter och en konsument, ringslott begränsas till en enda cache-rad (`FsOp` ≤ 48 byte, `SubJob` och `DoneJob` ≤ 64 byte), inaktiva `OpenPath`- och `IovSet`-boxar återlämnas till poolen för återanvändning.
- Synkron destruktion: `Drop` för `MacFile` och `MacSock` frigör direkt via standard `file_drop` / `sock_drop` beskrivaren och readiness-registreringen i den anropande tråden, utan att tilldela uppgifter eller bero på att loopen är i körning.
- Ortogonala funktionssegment: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty` och `signal` styrs var för sig, och motsvarande primitiver inkluderas vid behov.

## Funktionsgrindar

- Standardmässigt tomma funktioner: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (inklusive aktivering av `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, delad redo-lista i `hio_reactor`
- `tcp` (inklusive aktivering av `net`, `hio_posix/tcp`, `hio_reactor/tcp`): implementering av `TcpDriver`, anslutningsuppbyggnad med `connectx`, vektorbaserad sändning och mottagning samt hanterad paketmottagning baserad på `kevent64_s::data`-ledtrådar
- `idle` (inklusive aktivering av `tcp`, `hio_posix/idle`, `hio_slab/idle`): `IdlePoll`, en privat engångs-`kqueue`-poller för batchövervakning vid inaktivitet
- `udp` (inklusive aktivering av `net`, `hio_posix/udp`, `hio_reactor/udp`): implementering av `UdpDriver`, batchvis sändning och mottagning, ECN-sändning och -mottagning samt destinationsvalidering för anslutna soklar
- `uds` (inklusive aktivering av `net`, `hio_posix/uds`, `hio_reactor/uds`): `UdsDriver`, `UdsHandlePassDriver` (atomär överföring av flera handtag med `SCM_RIGHTS`)
- `fs` (inklusive aktivering av `hio_fsblock`, `hio_posix/fs`): `MacFile`, `FsOp`/`FsPool` i `hio_fsblock`, komplett uppsättning asynkrona filfunktioner samt `FsExtDriver` och `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (aktiverar även `hio_posix/fs`, `hio_fsblock` och `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pipor) och `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); mappskanning och monteringstabellskanning körs båda på diskpoolen
- `shm` (aktiverar även `hio_posix/shm`): `ShmDriver` och `MacShm` (`shm_open` + `mmap`)
- `proc` (aktiverar även `hio_posix/proc`): `ProcSpawnDriver` (vitlistearv av `posix_spawnp`, `Suspend`/`Resume`/`Kill`)
- `tty` (aktiverar även `hio_posix/tty`): `TtyDriver` och `MacRawGuard`
- `signal` (aktiverar även `hio_posix/signal`, `parking_lot` och `hio_slab`): `SignalDriver` och `MacSignal` (`EVFILT_SIGNAL`)

När både `fs` och `tcp` är aktiverade implementerar `MacDriver` dessutom `SendFileHost` och `SendFileDriver`, som skickar filintervall till en socket via Darwins `sendfile`.

## Filstruktur

- `src/lib.rs`: modulorganisation, funktionsgrindar och offentliga exporter från crate-roten.
- `src/tune.rs`: Plattformsoberoende ren härledning: tjänstekvalitetsklassavbildning, väntetidstidtagning avrundning per takt, `io_align` intervallavrundning och upptäckningsfallback, kan enhetstestas på icke-Darwin-värdar.
- `src/topo.rs`: `MacTopo` topologitolkning och tjänstekvalitetsplacering, bas-sida och lågbatterinivåupptäckt, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: delad vakenflagga och implementering av `MacWake` för väckning via `EVFILT_USER`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` och `kevent64`-händelselågen, delat redo-tillstånd `ReactorInner`; tillfällig lista använder `change_head`-pekare och tombstone-markeringar för att undvika att flytta en och en socket, `compact_dead_change` komprimerar allt på en gång vid nästa commit, frigöring och skrivintresseändringar läggs in i `hio_slab::DeferQueue`, stödregistrering för avlastning återanvänder `hio_posix::aux`.
- `src/watch.rs`: `WatchDriver`-implementation för mappskanning, processavslutning och råa filbeskrivare; slottabellen återanvänder `hio_slab::GenSlab`, vakttoken behåller watch-markering i hög bit, stängda handtag läggs in i `DeferQueue`-dröjskön.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`-implementationer samt `NetDriver` / `NetStdDriver` forwardering till den delade motorn.
- `src/tcp.rs`: `TcpDriver`-framkoppling, `connectx`-anslutning, `SendFileHost`-implementation (en enda `sendfile`, maxgräns `u64::MAX`) och `StreamVecHost`-`writev`-spridd sändning.
- `src/udp.rs`: `UdpDriver` forwardering och `UdpBatchHost` `recvmsg_x`/`sendmsg_x` batch hantering samt per-paket fallback.
- `src/uds.rs`: `UdsDriver` forwardering; Unix-domänadresser, bindning och inaktiva sökvägsåtervinning tillhandahålls av den delade motorn och `hio_posix::uds`.
- `src/fs.rs`: Opaka `MacFile`-handtag, `FsBlockHost` bindning, `FsDriver` och `SendFileDriver` forwardering; `file_alloc` avrundar intervallet enligt `io_align` innan det lämnas över till diskpoolen, diskpool och generella filoperationer kommer från `hio_fsblock`, POSIX filhjälpare från `hio_posix`.
- `src/fs_bulk.rs`: `FsBulkDirDriver` `getattrlistbulk` batchskanning och volyminformationsläsning; batchbuffertar avrundas uppåt till bas-sidan.
- `src/fs_ext.rs`: `FsExtDriver`-spridd läsning/skrivning, områdeslås, länkar och tidsstämplar.
- `src/net_ext.rs`: `NetExtDriver`-socketjustering, icke-förbrukande förfrågan och spridda dataagram.
- `src/uds_pass.rs`: `SCM_RIGHTS`-överföring av flera handtag och `MAX_PASS_FD`.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` monteringstabellöversikt och differenssammanfogning (återanvänder `hio_trait::diff_mount_li`, förändringar i återstående respektive total kapacitet räknas inte som omontering); handtagsslot återanvänder `hio_slab::GenSlab`, blockstorlek, total och tillgänglig kapacitet hämtas direkt från `statfs`; filter registreras före första översikten, översikt samt `pathconf` körs på diskpoolen.
- `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` och `tcp.rs` täcker målresolution för tillfälliga commitar, beredskapslistor, plattformsdetektering, signalbekräftelser samt fördröjd frigöring och stängning av handtag; integrationsprov som `tests/net_ready.rs` ligger i rotkatalogen `tests/`.
- `examples/wake_cancel.rs`: demonstration av trådöverskridande väckning, hjälpdränering, mellanlagrad inskickning och återvinning vid tomgång.

## Användning och gränssnitt

Följande fullständiga körbara exempel motsvarar [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Uppväckningar mellan trådar, auxiliary dränering och samlad inskickning på en enda macOS-händelseloop.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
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

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Tid som tillåter sändaren att köra i demonstrationen.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Intervall mellan sändarens två uppväckningar.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Kort väntetidsgräns för att avsluta demonstrationen.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Antal poster som produktenten skjuter in per uppväckning.
  const ITEM_CNT: usize = 3;

  /// Auxiliärkällor som loopen dränerar före och efter varje väntan.
  struct DrainHook {
    /// Antal poster som produktenten skjutt in men loopen ännu inte frigjort.
    pending: Arc<AtomicUsize>,
    /// Antal poster som denna krok frigör under loopens livscykel.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Kör demonstrationen.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS kan inte fästa trådid, vid placering begärs i stället valda kärnans tjänstekvalitetsklass,
    // och bifogas ett Mach-cache-afinitetstips i dess närhet.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Loopen håller endast svaga referenser, källan hanterar sin egen livscykel.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Vanliga operativsystemtrådar håller inte loopen, och ökar därför bara uppväkningsräknaren,
    // och skjuter in arbete för auxiliary dränering.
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

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // Uppväckningar som når innan loopen återställd till inaktiv förvandlar bara nästa runda till en
    // icke-blockerande skanning utan kärneshändelser, därför sänder sändaren uppväckningar i fortgående tills en riktig uppväckningshändelse skördas.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // Grundbygget ställer inte in några kärnändringar, därför lämnar flödet inget kvar.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Begränsad väntan returnerar trots otillfredsställdhet när timer löper ut.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Inaktiv återvinning frigör buffert som kvarstod från dränerad burst.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Grundläggande drivrutin och trådöverskridande väckning

- `MacPlatform` implementerar `Platform`, `probe_topo` returnerar `MacTopo`, `new_driver` skapar en `Rc<MacDriver>` bunden till aktuell tråd och en trådöverförbar `MacWake`, och sätter så gott det går aktuell tråd till `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` är ekvivalent och tillgänglig; `new_with_tick` mottar vänttstakt direkt.
- `MacDriver` implementerar `IoDriver` och tillhandahåller `flush_submit`, `submit_wait`, `reclaim_idle` och `local_wake`. `submit_wait(None)` väntar till slutförande, uppväckning eller signal, `Some(d)` begränsar väntan; med installerad takt avrundas icke-noll väntan uppåt till taktet, utan takt eller noll väntan bevarar originaltiden, tidsgränser över `i32::MAX` sekunder klippas av.
- `MacDriver` har även `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` och `register_aux_drain`. Med `net` aktiverat tillhandahålls `ready_live_cnt`, `ready_seg_cnt`; med `fs` aktiverat tillhandahålls `fs_pool_started` och `fs_pool`.
- `AuxDrain::drain` returnerar antalet poster som behandlats i denna omgång. `submit_wait` tömmer registrerade källor en gång före sömn och en gång efter återkomst, så poster som kärntråden skjuter in behöver inte vänta på en timer, medan poster som andra trådar skjuter in anländer tillsammans med väckningen.
- `MacWake` implementerar `RemoteWake`, och `wake` kan anropas från vilken tråd som helst. Efter att handtaget stängts blir anrop till en no-op; när målloopen kör sätts endast den delade flaggan, och `EVFILT_USER` utlöses först när målet är ledigt.

### Topologiprobning och klocka

- `MacTopo` implementerar `Topology` och läser `hw.nperflevels` samt `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`; nivå noll markeras som prestandakärnor och övriga som effektivitetskärnor. Om trädet saknas faller den tillbaka på `hw.logicalcpu`, `hw.ncpu` och `hw.physicalcpu`.
- `pin_current` ställer in `QOS_CLASS_USER_INTERACTIVE` eller `QOS_CLASS_UTILITY` beroende på kärntyp och skriver cacheaffinitetsetikett med `thread_affinity_policy`; `pin_verify` läser tillbaka affinitetspolicyn och använder, när kärnan inte stöder frågan, denna tråds QoS-tips i stället.
- `probe_page_byte` läser först `hw.pagesize`, faller tillbaka till `hio_buf::page_byte()` vid misslyckande, och vidare till 4 KiB; `probe_low_power` läser endast `HIO_LOW_POWER`, saknad eller `0` ger `false`, misslyckad upptäckt öppnar inte felaktigt busy polling.
- `profile_env` kombinerar bas-sida, låg batterinivå och förinställningar till `ProfileEnv`; macOS saknar NUMA och cgroup, båda förblir inaktiverade.
- `background_worker_init` kan direkt skickas till `hio_exec::BlockingCfg::with_worker_init`; vid `MacDriver`-skapning sätts aktuell tråd till interaktiv klass med samma primitiv. Båda använder `pthread_set_qos_class_np` för att sätta aktuell tråd, vid misslyckande bevaras endast den ärftliga klassen.
- `MacClock` implementerar `Clock`, och både `now_ns` och `mono_now_ns` läser `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Klockan tillhandahålls av commpage, sampling går inte in i ett systemanrop och den förblir monoton under processens livstid.
- Modulen `platform` finns endast i macOS-byggen, och `IS_NATIVE` är alltid sant.

### Hårdvaruadaptiv nivå

- Side storlek styrs av `hw.pagesize`, `io_align` tar `max(4 KiB, page_byte)`; Apple Silicons 16 KiB-sida begränsar därför både direkta I/O-buffertar och förra reserverade intervall.
- Händelseloopen bevarar som standard anroparens exakta väntan; vid icke-noll takt via `new_with_tick` avrundas begränsad tidsgräns uppåt till taktet, noll tidsgränser utför endast en icke-blockerande skanning.
- P/E-kärnor avgörs av `hw.perflevel*`, vid saknad faller alla tillbaka till prestandakärnor; händelseloopen tar interaktiv klass, blockerande trådar kan installera verktygs klass, inställning kan säkert misslyckas under körning, kärnabundna trådar bevarar sin kärnklass.
- Låg batterinivå förklaras av startaren via `HIO_LOW_POWER` (icke tom och inte `0` = aktiverad); när satt tvingar runtime `Interrupt` och stänger NAPI, macOS-bakändan gissar inte själv batteristatus.

### Generiska sockets och buffertar

Kräver att funktionen `net` är aktiverad.

- `UnboundSock` kapslar in en deskriptor som ännu inte tillhör någon loop, implementerar `AsRawFd` och `AsFd`, låter `domain` och `sock_type` visa protokollfamilj och typ, och kan flyttas mellan kärnor som ett värde.
- `MacSock` är en socket som redan adopterats av loopen och tillhandahåller `raw_fd`, `domain`, `sock_type` och `AsRawFd`. Typen får inte flyttas mellan trådar och återlämnar beredskapsplatsen vid destruktion.
- `MacBufPool` och `MacManagedBuf` är respektive typaliaser för `hio_buf::ManagedBufPool` och `ManagedBuf` och delar samma implementering som andra backends. Poolen tillhandahåller `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` och `mapped_byte_cnt`; bufferten tillhandahåller `len`, `cap`, `is_empty`, `class`, `as_slice` och implementerar `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` samt `SetLen`.
- `MacDriver` implementerar `NetDriver` och tillhandahåller `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` samt den förvalda `sock_drop`. Nya deskriptorer ställs enhetligt in som icke-blockerande med `FD_CLOEXEC` och `SO_NOSIGPIPE`, och adressåteranvändning, `TCP_NODELAY`, sänd- och mottagningsbuffertar samt `IPV6_V6ONLY` tillämpas enligt `SockCfg`. Vidare finns `suspend_sock` och `resume_sock`: vid inaktiv parkering tas endast filtret från huvudloopen bort medan handtaget och beredskapsplatsen bevaras; vid återupptagning kopplas de om på plats utan att ett nytt handtag tas emot eller att beredskapsstatus allokeras.
- Adresskodning skriver `sin_len` eller `sin6_len`; vid avkodning kontrolleras först att längden räcker för att täcka adressfamilj och motsvarande variant, därefter läses fälten.

### TCP-transport och filutskick

- Med funktionen `tcp` aktiverad implementerar `MacDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` och `tcp_shutdown`.
- `tcp_connect_with` anropar `connectx` för att skicka det första paketet tillsammans med SYN; när kärnan avvisar propageras felet direkt uppåt, utan att en vanlig `connect`-omförsök överskriver den ursprungliga orsaken. När den asynkrona anslutningen är slutförd används `SO_ERROR` för att skilja mellan framgång och avvisning.
- Vektorsändning och -mottagning använder `readv` och `writev`; upp till 16 `iovec` läggs på stacken, fler flyttas till heapen och begränsas av `IOV_MAX`. `tcp_send_zc` har ingen zero-copy-väg på Darwin och är identisk med `tcp_send`.
- `tcp_recv_managed` läser den byte-hint som beredskapshändelsen bär, verifierar vid behov med `FIONREAD` och en `MSG_PEEK`, och lånar sedan ett poolblock av minsta storlek enligt tipset; om tipset inte slår in återlämnas poolblocket och funktionen går tillbaka till vila.
- När både `fs` och `tcp` är aktiverade behåller `MacDriver::send_file_fd` en rå filbeskrivar-ingång och vidarebefordrar internt till den delade stommen `send_file_range`; `SendFileDriver::send_file_raw` tolkar filhandtaget som en filbeskrivare och använder sedan samma ingång. Validering, undvikande av skrivbarhetsbitar och felklassificering sker i `hio_reactor`. Denna crate anropar endast `sendfile` en gång: hela den återstående mängden överförs i ett enda anrop (`SendFileHost::TRANSFER_MAX` är `u64::MAX`), och Darwin skriver även vid `EAGAIN` eller signalavbrott tillbaka antalet redan framförda byte, vilka sedan används som detta stegs framstegsmängd i stommen.
- Noll längd returnerar `Ok(0)` innan trunkering: `sendfile` skulle tolka det som att skicka till filens slut. Vid längd större än noll rapporteras `InvalidInput` om förskjutningen överskrider `off_t`-gränsen; intervallet trunkeras vid `off_t::MAX` och lindas inte om till negativ förskjutning. Efter varje väntan tolkas målbeskrivaren om; ett redan stängt handtag returnerar `EBADF` innan anropet till kärnan.

### UDP-batchning och ECN

Kräver att funktionen `udp` är aktiverad.

- `MacDriver` implementerar `UdpDriver` och inkluderar synkron konfiguration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asynkron enpakets- och batch-sändning/–mottagning (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) samt icke-blockerande snabba vägar (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Den övre gränsen för en batch bestäms av batchens kapacitet. `recvmsg_x` och `sendmsg_x` analyseras via `dlsym(RTLD_DEFAULT, ...)` en gång vid första användning i den tillhörande loop-tråden och cachas i en trådlokal enhet; batch-ingångarna läser därför inte atomära variabler. Om symbolen saknas eller om `ENOSYS`, `ENOTSUP` eller `EOPNOTSUPP` returneras faller man tillbaka till `recvmsg` respektive `sendmsg` per paket. I felsökningskonfigurationer tvingar `HIO_MAC_UDP_NO_MSG_X` fram fallback-vägen; variabeln och symbolen läses en gång per loop-tråd.
- `udp_send_connected` och `try_send_connected` utelämnar destinationsadressen på anslutna soklar för att undvika att XNU avvisar en explicit adress med `EISCONN`; `udp_recv_connected` och `try_recv_connected` utelämnar källadressen och returnerar endast antalet byte, i enlighet med kärnans semantik för anslutna soklar.
- `MsghdrX` deklareras enligt XNU:s `struct msghdr_x`, och kompileringstidsassertioner fäster varje fältförskjutning i den publika `msghdr` samt strukturens storlek och justering vid den strukturen.
- Mottagningssidan läser varje pakets trafikklass via `IP_RECVTOS` eller `IPV6_RECVTCLASS` och tar de två låga bitarna som ECN-kodpunkt; `set_tos_ecn` skriver till `IP_TOS` respektive `IPV6_TCLASS`.
- Batchsändning på anslutna sockets läser först ut motparten med `getpeername` och jämför per paket; vid avvikelse rapporteras `EISCONN`, så att `sendmsg_x` inte tyst ignorerar destinationsadressen på den anslutna snabbvägen.
- `set_gro` accepterar begäran men utför ingen sammanslagning, `gso_max_seg` returnerar 1; `udp_send_gso` lämnar varje segment som ett fristående datagram till batchanropet.

### Unix-domänsockets

Kräver att funktionen `uds` är aktiverad.

- `MacDriver` implementerar `UdsDriver` och tillhandahåller `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` och `uds_shutdown`.
- Sökvägen måste vara en icke-tom filsystemssökväg: abstrakta namn med NUL som första byte avvisas, och interna NUL-tecken samt sökvägar som tillsammans med avslutande NUL inte får plats i `sun_path`-längden ger också fel; vid kodning skrivs `sun_len`, och längden täcker adressfamilj, sökväg och avslutande NUL.
- När `uds_bind` stöter på `EADDRINUSE` ansluter den först till sökvägen med en datagram-prob: endast föråldrade poster som fortfarande är socketfiler och returnerar `ECONNREFUSED` tas bort och försöket görs om; aktiva lyssnare, vanliga filer, kataloger och symboliska länkar lämnas orörda.

### Fördröjd frigöring av handtag

- Handtaget för katalog- och monteringsövervakning som destrueras medan loopstatusen är lånat överför slots och deskriptor till den trådlokala `hio_slab::DeferQueue`-köen för fördröjd hantering, och stängs i nästa `submit_wait`-omgång; deskriptorn hålls öppen tills `EV_DELETE` är slutfört, för att undvika att radera en ny övervakning som återanvänder samma deskriptor.
- `MacSignal` som destrueras medan loopstatusen är lånat skickar slots och generationsmarkörer till den trådlokala fördröjningskön, där nästa `submit_wait`-omgång slutför frigöringen av slots, `EV_DELETE` och minskningen av processnivåns arm-räknare; vid loopavstängning kasseras kvarvarande köelement i den aktuella loopen direkt, eftersom avstängningen redan har frigjort allt enhetligt.
- När socket-frikö är tom hoppas svagarefrensdegradering och ägarejämförsel över, inaktiva rundar bär inte längre denna kostnad.
- `MacDirWatch` genererar endast smutsiga händelser på katalognivå (`name` är tomt, nolla heap-allokeringar), och anroparen samarbetar med `FsBulkDirDriver` för att skanna om; XNU:s `EVFILT_VNODE` tillhandahåller inte underkatalogens filnamn, så handtaget sparar därför inte sökvägen och bär inte heller med sig snapshotstatus. När man endast prenumererar på `RENAME` prenumererar man samtidigt på katalogens `NOTE_WRITE`, så att ett namnbyte av ett objekt i katalogen genererar en `RenameTo`-omskanningssignal med tomt namn.
- `getfsstat` för monteringslistan samt `pathconf` för respektive monteringspunkt sköts helt av `MacDriver::fs_pool`; blockerande anrop på nätverksmonteringar eller externa volymer i viloläge kommer inte att blockera händelseloopen.
- Monteringsövervakningen registrerar först `EVFILT_FS` i `mount_watch_open`; den första anropningen av `mount_watch_next` etablerar endast en baslinje. Därefter rensas `dirty` i varje omgång, därefter tas en ny snapshot och skillnader slås samman; endast om inga ändringar sker sätts väntningen i vila. Aviseringar som anländer under snapshot-perioden gör att nästa omgång väcks omedelbart istället för att de tappas bort. Samtidiga väntningar på samma handtag tilldelas snapshotnummer i den ordning de skickas in; en äldre snapshot som återställs efter en nyare snapshot kasseras, och baslinjen flyttas inte bakåt.
- Katalogväntningar registrerar en waker via väntningstoken: den första väntningen sker inline, och vid konkurrens används `GenSlab<Waker>` lat; vid avbrytning tas endast den egna registreringen bort, och händelseväckning väcker alla aktiva väntningar medan `pending` fortfarande endast hämtas av en väntare. Monteringsväntningsplatser registrerar en `WaitSet` per väntare; vid samtidiga väntningar och avbrytningar tas endast den egna registreringen bort.
- `dir_watch_close` och `mount_watch_close` verifierar handtagets ägare; anrop som sträcker sig över olika `MacDriver`-instanser returnerar `InvalidInput`. Ett konsumerat handtag frigörs fortfarande av dess ägarloop vid destruktion.

### Filoperationer och diskpool

Kräver att antingen `fs`- eller `watch`-funktionen är aktiverad; katalog- och monteringslistskanningen för `watch` återanvänder samma diskpool.

- `MacFile` tillhandahåller `raw_fd`, `AsRawFd` och `Debug`. Deskriptorn lagras som `Rc<OwnedFd>`, pågående operationer håller sin egen klon, och efter att en future avbrutits och handtaget släppts stängs den fortfarande av den sista ägaren.
- `hio_fsblock::FsPool` startas vid behov av `MacDriver::fs_pool`. `submit` returnerar `FsFuture`, `submit_batch` returnerar en inmatningsordnad `Vec<FsFuture<R>>` där utmatning är `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` och `worker_qos` används för övervakning.
- `FsOp` tillhandahåller `nop`, `callback` samt de osäkra konstruktorerna `read_at` och `write_at`, som kräver att anroparen garanterar att deskriptor och buffert lever. När en future släpps i förtid kortsluts den enligt ringfackets avbrytflagga; den övergivna nyttolasten parkeras intill facket och frigörs av kärntråden när slutförandehändelserna töms.
- Mellan kärn- och arbetstrådar finns två ringar med en producent och en konsument och 256 fack, och de två indexen upptar var sin 128-byte-cacherad; arbetstråden utför en `SeqCst`-barriär före sömn och kärntråden före signalering, vilket undviker att omordning av lagringar och laddningar på ARM64 tappar bort väckningen. Arbetstråden fångar upp panik i operationer och publicerar ett felresultat, vilket undviker att ringfack förloras permanent.
- `MacDriver` implementerar `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standard `file_drop`, samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin saknar `O_DIRECT`, `Cap::direct_io` är sant, vid öppning stängs beskrivarens enhetliga buffertcache med `F_NOCACHE`, avslag på hinten gör att öppningen misslyckas; `no_cache` stänger cache så gott det går. Vanliga läs och skrift görs med `pread` respektive `pwrite` av arbetstrådar, enskild längd inte över `i32::MAX`; handtag med `O_APPEND` byter till `write` eftersom XNU förkastar tilläggssemantik på `pwrite`.
- `file_sync`:s `SyncMode::Data` och `SyncMode::Barrier` går via `F_BARRIERFSYNC`, `SyncMode::Full` via `F_FULLFSYNC`; om volymen inte stöder motsvarande kommando faller den tillbaka på `fsync`. `fs_sync_dir` öppnar katalogen med `O_DIRECTORY` och utför sedan `F_FULLFSYNC`.
- `file_alloc` avrundar först `[off, off + len)` utåt enligt `io_align`, reserverar sedan med `F_PREALLOCATE` och `F_PEOFPOSMODE` till måländ, kräver först kontinuitet, vid misslyckande tas kontinuitet bort och försöket upprepas; vid avrundning över `i64::MAX` bevaras originalet för intervaljkollens avgörande, ursprungligen utanför intervallets begäranden returnerar ogiltig inmatning utan att vända.
- Med `F_NOCACHE` öppnade beskrivare går inte igenom enhetlig cache, lässkriftbuffertar och filintervall bör landa på `io_align`-gränser; buffersidan säkerställs av `hio_buf::AlignedBuf`, `file_advise` växlar sekventiell förinläsning med `F_RDAHEAD`, `Advise::DontNeed` returnerar direkt.

### Korsbygge för icke-macOS

På icke-macOS-mål kompileras inte drivrutins-, nätverks- och filmoduler, `platform`-modulen existerar inte heller, crate bevarar bara en tom rotmodul. Övre workspace kan därför slutföra plattformsoberoende kompilering och kontroller i Linux, Windows m.fl. miljöer.
