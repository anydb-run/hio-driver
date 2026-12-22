# hio_mac

hio-runtidets macOS-bakende, implementert direkte basert på `kqueue` sitt `kevent64`-grensesnitt, som gir topologi- og QoS-styring, kryss-tråds-våkenering, sokkelberedskapsbuffer, TCP, UDP, Unix-domainsokkeller og en filpool som startes ved behov til single-core-utføringssykkelen.

macOS har ikke `eventfd`, og kan ikke initiere asynkrone innsendinger for sokkeller. `hio_mac` bærer løkken på én `kqueue`-beskrivelse, hvor innsending, innhenting og våkenering konvergerer til samme sti; vanlige filer kan ikke drives av `kqueue` og overles til filpooltråder som startes ved behov.

## Kjernefunksjoner

- En-beskrivelse-hendelsessykkel: innsending, henting og vekking deler én `kqueue`; endringer leveres til kjernen i partier på 128 og `EV_ERROR`-mottaksbekreftelser leses, øvre grense for hendelsespartiene er også 128.
- Kantutløst beredskap: Ved første adopsjon stilles `EVFILT_READ` og `EVFILT_WRITE` (`EV_CLEAR`) i ventelisten, registreres samlet ved neste runde av `submit_wait`, og i stabil drift sendes det ingen endringer lenger. Håndtakspakningen deler den delte motorens `hio_reactor::Sock`, koblet direkte til `Rc<SockReady>` single-core-buffer, uten lås i varmstien. Etter vellykket innsending skrives `set_registered(true)` direkte basert på forbrukt prefiks, uten å dekode `udata` eller slå opp i tabell; markørkostnaden for parfiltre er uavhengig av endringslengden. Forbrukt prefiks fremmes av `change_head`-visiringen, og det flyttes ikke lenger halepartiet. Når prefiksen avbrytes midt i et par, holdes paret utestående og det trekkes bare bort den forbrukte mengden; ved frigjøring av en sokkel settes bare en gravmarkør på endringen dens og den tilhørende utestående oppføringen fjernes; halepartiet komprimeres i én operasjon ved neste innsending, og det omorganiseres ikke de øvrige indeksene for hver sokkel lenger.
- Partisjonert forsinket frigjøring: Når en beskrivelse lånt av en løkke lukkes, grupperes frigjøringsoppføringer etter tilhørende løkke og stilles i kø; hver runde hentes bare denne løkkens gruppe, og frigjøringsoppføringer fra andre løkker tas ikke med i skanningen; grupper fra forsvunne løkker frigjøres samlet av denne tråden før kjernen fullfører.
- Grunnside og adaptiv justering: Batchbufferen til `getattrlistbulk` avrundes oppover med `hio_buf::page_byte()`; intervallet for `F_PREALLOCATE` avrundes utover med `hio_buf::io_align()` (grunnside på minst 4 KiB), og 4 KiB behandles ikke lenger som sidesstørrelsen på Apple Silicon.
- Vekking over tråder: `MacWake` holder et delt våkenhetsflagg og en registrert `EVFILT_USER`; når målsykken kjører endres kun flagget, `NOTE_TRIGGER` sendes til kjernen bare når målet sover eller snart skal sove.
- QoS-placing: `MacTopo` utleder ytelses- og effektivitetskjerener fra `hw.perflevel*`; ved placing settes `pthread`-QoS-klasse, og en Mach-cache-affinitetsantydning vedlegges. Hendelsesløkken får `QOS_CLASS_USER_INTERACTIVE`, blokkerende arbeidertråder kan via `background_worker_init` få `QOS_CLASS_UTILITY`, og ved kjerners avvisning beholdes bare den arvede kategorien; diskpoolens arbeiderkategori oppdages av `hio_fsblock` selv.
- Valgfri diskpool: `hio_fsblock::FsPool` startes ved første filoperasjon; arbeidertråder peramanenteres på ytelseskjernene med `QOS_CLASS_USER_INITIATED` for å unngå at synkrone utfall betaler kryss-klusters våkeneringsforsinkelse; kjernen og arbeidertrådene kommuniserer via to 128-byte-justerte én produsent/én forbruker-ringer, ringerammer begrenset til én cache-linje (`FsOp` ≤ 48 byte, `SubJob` og `DoneJob` ≤ 64 byte), og ledige `OpenPath`- og `IovSet`-bokser returneres til poolen for gjenbruk.
- Synkron destruksjon: MacFile og MacSock sin Drop frigjør beskrivere og beredskapsregistreringer direkte via standard file_drop / sock_drop på kalletegnstråden, uten å allokere oppgaver, og uten avhengighet av at løkken kjører.
- Ortogonale funksjonsskår: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty` og `signal` styres hver for seg, og tilhørende primitive operasjoner legges inn ved behov.

## Funksjonsporter

- Standardtomme funksjoner: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (aktiverer også `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, delt klarhetsliste for `hio_reactor`
- `tcp` (aktiverer også `net`, `hio_posix/tcp`, `hio_reactor/tcp`): implementasjon av `TcpDriver`, opprettelse av forbindelser med `connectx`, vektorisert sending og mottak, samt håndterte mottakspakker basert på hintene i `kevent64_s::data`
- `idle` (aktiverer også `tcp`, `hio_posix/idle`, `hio_slab/idle`): `IdlePoll`, en privat engangs-`kqueue`-avhøring for batchvis overvåking i inaktivitetsperioder
- `udp` (aktiverer også `net`, `hio_posix/udp`, `hio_reactor/udp`): implementasjon av `UdpDriver`, batchvis sending og mottak, ECN-sending og -mottak, samt destinasjonsvalidering for tilkoblede sokkeler
- `uds` (aktiverer også `net`, `hio_posix/uds`, `hio_reactor/uds`): `UdsDriver`, `UdsHandlePassDriver` (atomær overføring av flere håndtak med `SCM_RIGHTS`)
- `fs` (aktiverer også `hio_fsblock`, `hio_posix/fs`): `MacFile`, `FsOp`/`FsPool` for `hio_fsblock`, et komplett sett med asynkrone filfunksjoner og `FsExtDriver`, samt `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (aktiverer også `hio_posix/fs`, `hio_fsblock` og `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/rørledninger) og `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); skanning av kataloger og monteringstabeller utføres på en diskpool
- `shm` (aktiverer også `hio_posix/shm`): `ShmDriver` og `MacShm` (`shm_open` + `mmap`)
- `proc` (aktiverer også `hio_posix/proc`): `ProcSpawnDriver` (hvitelistet arv med `posix_spawnp`, `Suspend`/`Resume`/`Kill`)
- `tty` (aktiverer også `hio_posix/tty`): `TtyDriver` og `MacRawGuard`
- `signal` (aktiverer også `hio_posix/signal`, `parking_lot`, `hio_slab`): `SignalDriver` og `MacSignal` (`EVFILT_SIGNAL`)

Når både `fs` og `tcp` er aktivert, implementerer `MacDriver` i tillegg `SendFileHost` og `SendFileDriver`, som sender filintervaller til sokkeler ved hjelp av Darwins `sendfile`.

## Filoppbygging

- `src/lib.rs`: modulorganisasjon, funksjonsporter og crate-rotens offentlige eksporter.
- `src/tune.rs`: Plattformuavhengig ren utledning: QoS-klassekartlegging, ventetidstidutløping avrundet til stegstørrelse, `io_align`-intervallavrunding og utforskings tilbakkefall; kan enhetstestres på ikke-Darwin-verts.
- `src/topo.rs`: `MacTopo` topologiutledning og QoS-placing, base side og lavbatteridetektering, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: delt våkenhetsflagg og `EVFILT_USER`-vekking-implmentasjon `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` og hendelsessløyfen for `kevent64`, samt den delte klarhetstilstanden `ReactorInner`; midlertidige lister bruker `change_head`-markøren og gravsteinsmerker for å unngå flytting av hver sokkel én etter én, mens `compact_dead_change` komprimerer alt ved neste innsending; frigjøring og endringer i skriveinteresse sendes til `hio_slab::DeferQueue`, og `hio_posix::aux` brukes til å tømme og gjenbruke registreringer.
- `src/watch.rs`: implementasjon av `WatchDriver` for overvåking av kataloger, prosessavslutninger og råe deskriptorer; plasseringstabellen gjenbruker `hio_slab::GenSlab`, overvåkingsjetongene bærer overvåkingsmerket i de øverste bitene, og lukkede håndtak sendes til forsinkelseskøen `DeferQueue`.
- `src/net.rs`: Implementasjoner av `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`, samt videresending fra `NetDriver` / `NetStdDriver` til den delte motoren.
- `src/tcp.rs`: videresending med `TcpDriver`, opprettelse av forbindelser med `connectx`, implementasjon av `SendFileHost` (én `sendfile`-operasjon med øvre grense på `u64::MAX`) og distribuert sending med `writev` i `StreamVecHost`.
- `src/udp.rs`: `UdpDriver`-videresending og `UdpBatchHost`-s `recvmsg_x`/`sendmsg_x`-batchbehandling med pakkefor pakke-tilbakefall.
- `src/uds.rs`: `UdsDriver`-videresending; Unix-domener-adresser, binding og resirkulering av utdaterte stier leveres av den delte motoren og `hio_posix::uds`.
- `src/fs.rs`: Ugjennsiktig `MacFile`-håndtak, `FsBlockHost`-binding, `FsDriver` og `SendFileDriver`-videresending; `file_alloc` avrunder intervaller til `io_align` før de sendes til diskpoolen; diskpool og generelle filoperasjoner kommer fra `hio_fsblock`, POSIX-filhjelp fra `hio_posix`.
- `src/fs_bulk.rs`: `FsBulkDirDriver`s `getattrlistbulk`-batchskanning og voluminformasjonslesing; batchbuffer avrundet opp til base siden.
- `src/fs_ext.rs`: distribuert lesing og skriving, områdelåser, lenker og tidsstempler i `FsExtDriver`.
- `src/net_ext.rs`: sokkeljustering, ikke-konsumerende kikking og distribuerte datagrammer i `NetExtDriver`.
- `src/uds_pass.rs`: overføring av flere håndtak med `SCM_RIGHTS` og `MAX_PASS_FD`.
- `src/mount.rs`: øyeblikksbilder av monteringstabellen med `EVFILT_FS` + `getfsstat` og sammenføyling av forskjeller (gjenbruker `hio_trait::diff_mount_li`; endringer i både gjenværende og total kapasitet regnes ikke som en ny montering); håndtakksplasseringene gjenbruker `hio_slab::GenSlab`, og blokkstørrelse, total kapasitet og ledig kapasitet hentes direkte fra `statfs`; filteret registreres før det første øyeblikksbildet, og både øyeblikksbildet og `pathconf` utføres på en diskpool.
- `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` og `tcp.rs` dekker målparset for mellomlagrede committer, klarhetslisten, plattformdeteksjon, signalbekreftelser, forsinket frigjøring og lukking av håndtak; integrasjonstester som `tests/net_ready.rs` ligger i rotkatalogen `tests/`.
- `examples/wake_cancel.rs`: demonstrasjon av vekking over tråder, hjelpe-draining, midlertidig innsending og ledig gjenvinning.

## Bruk og grensesnitt

Følgende komplette, kjørbare eksempel svarer til [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Kryss-tråds-våkenering, hjelpeoppreising og ventelistesending på én macOS-hendelsesløkke.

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

  /// Tid for hvilken demonstrasjonen tillater sender å kjøre.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Intervall mellom to våkeneringer fra senderen.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Kort ventetidsgrense for å avslutte demonstrasjonen.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Antall poster produsenten skyver inn ved hver våkenering.
  const ITEM_CNT: usize = 3;

  /// Hjelpekilder løkken tømmes før og etter hver venting.
  struct DrainHook {
    /// Antall poster produsenten har skyvet inn, men løkken ikke har frigjort ennå.
    pending: Arc<AtomicUsize>,
    /// Antall poster denne haken frigjør løkkens livssyklus.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Kjør demonstrasjonen.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS kan ikke fikse tråd-id; ved placing berettes om den valgte kjernens QoS-klasse i stedet,
    // og en Mach-cache-affinitetsantydning vedlegges.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Løkken holder kun en svak referanse; kilden styrer sin egen livssyklus.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Vanlige operativsystemtråder holder ikke løkken, og øker derfor bare våkeneringstelleren,
    // og skyver arbeid inn for hjelpeoppreising.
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
    // Våkeneringer som ankommer før løkken nullstilles til tomgang gjør bare neste runde til en
    // ikke-blokkerende skanning uten kjernehendelser, slik at senderen fortsetter å våkenering til den faktisk plukker opp en våkeneringshendelse.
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

    // Basebyggeren lager ingen venteliste-kjernendringer, så flukingen leverer ingenting.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Begrenset venting returnerer etter at timeren utløper selv om den ikke er fullført.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Tomgangsgjenvinning frigjør bufferer igjen fra utfall som er tømt.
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

### Grunnleggende driver og vekking over tråder

- `MacPlatform` implementerer `Platform`, `probe_topo` returnerer `MacTopo`, `new_driver` oppretter en `Rc<MacDriver>` bundet til gjeldende tråd og en trådgjennomgangbar `MacWake`, og forsøker å sette gjeldende tråd til `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` er ekvivalent tilgjengelig; `new_with_tick` mottar ventestegstørrelse direkte.
- `MacDriver` implementerer `IoDriver` og tilbyr `flush_submit`, `submit_wait`, `reclaim_idle` og `local_wake`. `submit_wait(None)` venter til fullføring, våkenering eller signal; `Some(d)` begrenser ventetid; etter at stegstørrelse er installert avrundes ikke-null venting opp til stegstørrelsen, mens uinstallert stegstørrelse eller nullventing beholdes, og timeout over `i32::MAX` sekunder skæres av.
- `MacDriver` har i tillegg `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` og `register_aux_drain`. Med `net` aktivert tilgjengeliggjøres `ready_live_cnt` og `ready_seg_cnt`; med `fs` aktivert tilgjengeliggjøres `fs_pool_started` og `fs_pool`.
- `AuxDrain::drain` returnerer antallet elementer behandlet i denne runden. `submit_wait` drenerer registrerte kilder én gang før søvn og én gang etter retur, så elementer som kjernetråden skyver inn trenger ikke vente på tidsur, elementer som andre tråder skyver inn ankommer ved vekking.
- `MacWake` implementerer `RemoteWake`, `wake` kan kaldes fra valgfri tråd. Etter at hendelen er lukket blir kalden en ingen-operasjon; når målsykken kjører settes kun det delflagget, `EVFILT_USER` utløses bare når målet er ledig.

### Topologi-detektering og klokke

- `MacTopo` implementerer `Topology`, leser `hw.nperflevels` og `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, merker nivå null som prestasjonskjerner, resten som effektivitetskjerner; når treet mangler faller den tilbake til `hw.logicalcpu`, `hw.ncpu` og `hw.physicalcpu`.
- `pin_current` setter `QOS_CLASS_USER_INTERACTIVE` eller `QOS_CLASS_UTILITY` basert på kjertype, og skriver cache-affinitetsmerke via `thread_affinity_policy`; `pin_verify` leser tilbake affinitetspolicyen, når kjernen ikke støtter spørring brukes i stedet trådens egen kvalitetstenestehint.
- `probe_page_byte` leser først `hw.pagesize`, faller tilbake til `hio_buf::page_byte()` ved feil, og ytterligere til 4 KiB; `probe_low_power` leser kun `HIO_LOW_POWER`, mangler eller er `0` gir `false`, og en utforskingssvikt åpner ikke feilaktig busy-polling.
- `profile_env` kombinerer base side, lavbatteri og forhåndsstillinger til `ProfileEnv`; macOS har verken NUMA eller cgroup, og begge holdes deaktivert.
- `background_worker_init` kan direkte overleveres til `hio_exec::BlockingCfg::with_worker_init`; ved oppretting av `MacDriver` settes gjeldende tråd til interaktiv klasse med samme primitiv. Begge bruker `pthread_set_qos_class_np` for å sette gjeldende tråd; ved feil beholdes kun den arvede kategorien.
- `MacClock` implementerer `Clock`, både `now_ns` og `mono_now_ns` leser `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Denne klokken leveres av commpage, utlesning går ikke inn i systemkall, og holder monotont over hele prosessens levetid.
- `platform`-modulen eksisterer kun i macOS-bygg, `IS_NATIVE` er alltid sant.

### Hardware-tilpassede profilnivåer

- Sidesize styres av `hw.pagesize`, og `io_align` tar `max(4 KiB, page_byte)`; Apples Silicons 16 KiB-sider avgrensder derfor både direkte I/O-bufferer og forutallogerte intervaller.
- Hendelsesløkken bevarer standardkallerens presise ventetid; med `new_with_tick` og et ikke-null stegstørrelse avrund
- P/E-kjerne avgjøres av `hw.perflevel*`, og ved manglende verdi faller alle tilbake til ytelseskjerner; hendelsesløkken får interaktiv klasse, blokkerende tråder kan installere verktøyklasse, innstilling kan feile trygt ved kjøring, og kjernetildelte tråder beholdes sin kjernekategori.
- Lavbatteri erklæres av startende part via `HIO_LOW_POWER` (ikke tom og ikke `0` aktiveres); ved aktivert tvinger kjøretid `Interrupt` og deaktiverer NAPI, macOS-bakenden gjett er ikke battertilstand selv.

### Generiske sokketer og buffere

Krever at `net`-funksjonen er aktivert.

- `UnboundSock` inkapsler en beskrivelse som ennå ikke er tilordnet en sykkel, implementerer `AsRawFd` og `AsFd`, protokollfamilie og type kan vises via `domain`, `sock_type`, og kan migreres som verdi mellom kjerner.
- `MacSock` er et sokketer som er adoptert av sykkelen, tilbyr `raw_fd`, `domain`, `sock_type` og `AsRawFd`. Denne typen kan ikke overføres mellom tråder, klarhetsstasjonen returneres ved destruksjon.
- `MacBufPool` og `MacManagedBuf` er henholdsvis typealiaser for `hio_buf::ManagedBufPool` og `ManagedBuf`, og deler samme implementasjon med andre backend-er. Pullet tilbyr `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` og `mapped_byte_cnt`; bufferten tilbyr `len`, `cap`, `is_empty`, `class` og `as_slice`, og implementerer `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` og `SetLen`.
- `MacDriver` implementerer `NetDriver` og tilbyr `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` og standardimplementasjonen av `sock_drop`. Nye deskriptorer settes konsekvent til ikke-blokkerende, med `FD_CLOEXEC` og `SO_NOSIGPIPE`, og får adressegjenbruk, `TCP_NODELAY`, sende- og mottaksbuffer samt `IPV6_V6ONLY` anvendt i henhold til `SockCfg`. I tillegg finnes `suspend_sock` og `resume_sock`: ved inaktiv parkering fjernes bare filteret fra hovedløkken, mens håndtaket og klarhetsplassen beholdes; ved gjenopptak kobles de på nytt på stedet, uten ny adoptering eller tildeling av klarhetsstatus.
- Adress-koding skriver til `sin_len` eller `sin6_len`; ved dekoding valideres det først at lengden dekker adressfamiliene og tilhørende varianter, før feltene leses.

### TCP-overføring og filsending

- Når `tcp`-funksjonen er aktivert implementerer `MacDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- `tcp_connect_with` kaller `connectx` for å sende den første pakken sammen med SYN; dersom kjernen avslår, bobles feilen direkte opp uten å gå om vanlig `connect`-forsøk, slik at den opprinnelige årsaken ikke overskrives. Etter at den asynkrone forbindelsen er opprettet, brukes `SO_ERROR` til å skille mellom suksess og avslåelse.
- Vektor send/mottak bruker `readv` og `writev`; opptil 16 `iovec` plasseres på stakk, over det flyttes til hobb og begrenses av `IOV_MAX`. `tcp_send_zc` har ingen null-kopi-vei på Darwin, og handler som `tcp_send`.
- `tcp_recv_managed` leser byte-hintet fra klarhendelsen, ved behov verifiseres med `FIONREAD` og én `MSG_PEEK`, og en minimums-størrelse pool-blokk lånes basert på hintet; når hintet er tomt returneres pool-blokken og sykkelen sovner igjen.
- Når både `fs` og `tcp` er aktivert, beholder `MacDriver::send_file_fd` inngangspunktet med rå deskriptor og videresender internt til den delte rammekoden `send_file_range`; `SendFileDriver::send_file_raw` analyserer filhåndtaket til en deskriptor og går deretter gjennom samme inngangspunkt. Validering, unngåelse av skrivbare posisjoner og feilklassifisering foretas i hio_reactor; denne crate-en utfører bare én `sendfile`: den sender restmengden i én operasjon (`SendFileHost::TRANSFER_MAX` er `u64::MAX`). Darwin rapporterer også antall byte som allerede er sendt ved `EAGAIN` eller signalavbrudd; dette tallet brukes som fremdrift for trinnets rammekode.
- En lengde på null returnerer `Ok(0)` før uttak: `sendfile` vil da tolke det som sending til slutten av filen. Ved lengde større enn null rapporteres `InvalidInput` dersom offset overstiger `off_t`-grensen; intervallet avkortes ved `off_t::MAX` og ruller ikke over til en negativ offset. Måldeskriptoren analyseres på nytt etter hver venting, og et allerede lukket håndtak returnerer `EBADF` før kjernen kalles.

### UDP-partier og ECN

Krever at `udp`-funksjonen er aktivert.

- `MacDriver` implementerer `UdpDriver`, med synkron konfigurasjon (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asynkron enkelt- og batchsender/mottak (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) samt ikke-blokkerende hurtigbaner (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Den øvre grensen for én batch bestemmes av batchkapasiteten. `recvmsg_x` og `sendmsg_x` analyseres én gang ved første bruk i den tilhørende løketränen via `dlsym(RTLD_DEFAULT, ...)` og lagres deretter i trådlokale enheter; batchinngangspunktene leser derfor ikke atomære tellere. Dersom symbolet mangler eller returnerer `ENOSYS`, `ENOTSUP` eller `EOPNOTSUPP`, tilbakestilles det til `recvmsg` og `sendmsg` per pakke. En feilsøkingskonfigurasjon som setter `HIO_MAC_UDP_NO_MSG_X`, tvinger frem tilbakestigningsbanen; variabelen og symbolet leses én gang per løketrän.
- `udp_send_connected` og `try_send_connected` utelater destinasjonsadressen på allerede tilkoblede sokketer for å unngå at XNU avslår med `EISCONN` ved en eksplisitt angitt adresse; `udp_recv_connected` og `try_recv_connected` utelater kildeadressen og returnerer bare antall byte, i samsvar med kjernens semantikk for tilkoblede sokketer.
- `MsghdrX` erklæres etter XNUs `struct msghdr_x`, med kompilerings-tidspåstander som låser hvert felt-offset i det offentlige `msghdr` og den totale størrelsen/justeringen til strukturen.
- Mottaks-siden leser per-pakke trafikk-klasser via `IP_RECVTOS` eller `IPV6_RECVTCLASS` og tar de to laveste bitene som ECN-kodepunkt; `set_tos_ecn` skriver til `IP_TOS` og `IPV6_TCLASS` henholdsvis.
- Partisending på tilkoblede sokketer leser først ut motparten med `getpeername` og sammenligner pakke for pakke, ved ubeskrivelse rapporteres `EISCONN` for å unngå at `sendmsg_x` stiller ignorerer destinasjonsadressen i tilkoblet snarvei.
- `set_gro` aksepterer forespørselen, men utfører ikke sammenføyning, `gso_max_seg` returnerer 1; `udp_send_gso` leverer hvert segment som uavhengig datagram til parts-kalden.

### Unix-domene-sokketer

Krever at `uds`-funksjonen er aktivert.

- `MacDriver` implementerer `UdsDriver` og tilbyr `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`.
- Stien må være en ikke-tom filsystemsti: abstrakte navn med NUL som første byte forkastes, NUL i midten og stier som ikke sammen med avsluttende NUL får rom i `sun_path`-lengden gir også feil; ved koding skrives `sun_len`, lengden dekker adressfamilie, sti og avsluttende NUL.
- `uds_bind` med `EADDRINUSE` bruker først et datagram-sondering til å koble til stien: kun foråldrede oppføringer som fortsatt er sokketer-filer og returnerer `ECONNREFUSED` slettes og forsøkes på nytt; aktive lyttere, vanlige filer, kataloger og symbolske lenker forblir urørt.

### Forsinket frigjøring av håndtak

- Håndtak for katalogovervåking og monteringsovervåking destrueres mens løkkestatusen er lånt, og overfører da plassen og deskriptoren til den trådlokale `hio_slab::DeferQueue`-køen for forsinket lukking ved neste `submit_wait`; deskriptoren holdes åpen til `EV_DELETE` er fullført, slik at en ny overvåking som gjenbruker samme deskriptorsymbol ikke slettes.
- `MacSignal` destrueres mens løkkestatusen er lånt og legger plassen og generasjonsmerket i den trådlokale forsinkede køen; neste `submit_wait` fullfører frigjøringen av plassen, `EV_DELETE` og reduksjonen av den prosessomfattende arm-tellingen. Ved lukking av løkken kastes eventuelle gjenstående køelementer direkte, fordi nedstengningen allerede har frigjort dem samlet.
- Når sokkelt frigjøringskøen er tom, hoppes svakreferansedegradering og eiernessammenligning over, og tomgangsrundene behøver ikke lenger betale denne kostnaden.
- `MacDirWatch` produserer bare skitne hendelser på katalognivå (`name` er tom, null heap-tilordning), og kalleren samarbeider med `FsBulkDirDriver` om å skanne på nytt; XNUs `EVFILT_VNODE` gir ikke underfilnavn, så håndtaket lagrer derfor ikke stien og bærer ikke øyeblikksbildestatus. Ved å abonnere kun på `RENAME` abonnerer man samtidig på `NOTE_WRITE` for katalogen, slik at navneendring for en post i katalogen utløser en `RenameTo`-påminnelse om nyskanning med tomt navn.
- `getfsstat` for monteringslisten og `pathconf` for hvert monteringspunkt overlates i sin helhet til `MacDriver::fs_pool`; blokkerende anrop på nettverksmonterte eller eksterne volumer i dvalemodus blokkerer ikke hendelsesløkketråden.
- Monteringslyttingen registrerer først `EVFILT_FS` i `mount_watch_open`; den første `mount_watch_next` etablerer kun en baseline. Deretter tømmes `dirty` i hver runde, det tas et nytt øyeblikksbilde som slås sammen med forskjeller, og det settes i dvale bare ved ingen endringer. Meldinger som ankommer mens øyeblikksbildet tas, vekker neste runde umiddelbart i stedet for å bli slukt. Samtidige ventinger på samme håndtak får øyeblikksbildenumre i innsendingsrekkefølge; gamle øyeblikksbilder som gjenopprettes etter at det nyere er oppdatert, forkastes slik at baseline ikke flyttes bakover.
- Katalogventinger registrerer waker ved ventemerket: den første ventingen er inline, og først ved konkurranse brukes `GenSlab<Waker>` latent. Avbrytelse fjerner bare den egene registreringen, mens hendelsesvekking vekker alle aktive ventinger og `pending` hentes fortsatt kun av én venter; monteringsventingsplasser registrerer `WaitSet` per venter, og samtidige ventinger og avbrytelser fjerner bare den egene registreringen.
- `dir_watch_close` og `mount_watch_close` kontrollerer at håndtaket tilhører rett eier; anrop på tvers av `MacDriver` returnerer `InvalidInput`. Et håndtak som allerede er konsumert, frigjøres fortsatt av eierens løkke ved destruksjon.

### Filoperasjoner og filpool

Funksjonene `fs` eller `watch` må aktiveres; katalog- og monteringslisteskanningene til `watch` gjenbruker samme diskpool.

- `MacFile` tilbyr `raw_fd`, `AsRawFd` og `Debug`. Beskrivelser lagres som `Rc<OwnedFd>`, pågående operasjoner holder sine egne kloner, etter at future avbrytes og henelen kastes lukes den av den siste eieren.
- `hio_fsblock::FsPool` startes ved behov av `MacDriver::fs_pool`. `submit` returnerer `FsFuture`, `submit_batch` returnerer `Vec<FsFuture<R>>` i inngangsrekkfølge, med output `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` og `worker_qos` brukes til observasjon.
- `FsOp` tilbyr `nop`, `callback`, samt upertrykte konstruktører `read_at`, `write_at` som krever at kalleren garanterer at beskrivelse og buffer overlever. Når future kastes for tidlig kortsluttes via ring-stasjonens avbrytelsesflagg, forlatt last stoppes ved stasjonen og frigis av kjernetråden ved drenering av fullførings-hendelser.
- Mellom kjernetråd og arbeids-tråder er det to 256-stasjons single-producer-single-consumer-ringer, to indekser opptar hver sin 128 bytes cache-line; arbeids-tråden før søvn og kjernetråden før vekking utfører begge `SeqCst`-gjerder for å unngå at ARM64 omordner skrivinger og lesninger og mister vekking. Arbeids-tråden fanger operasjonspanser og publiserer feilfullføring, slik at ring-stasjonen ikke tapes for alltid.
- `MacDriver` implementerer `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standard `file_drop`, samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin har ikke `O_DIRECT`, `Cap::direct_io` er san, og ved åpning slås den felles buffercachen for beskrivelsen av med `F_NOCACHE`; å avvise denne antydningen får åpningen til å feile; `no_cache` forsøker bare å stenge cachen. Vanlige les/skriv leveres henholdsvis med `pread` og `pwrite` til arbeidertråder, med enkel lengde på ikke mer enn `i32::MAX`; håndtak med `O_APPEND` byttes til `write`, siden XNU forlater tilleggssemantikk ved `pwrite`.
- `file_sync` sin `SyncMode::Data` og `SyncMode::Barrier` går via `F_BARRIERFSYNC`, `SyncMode::Full` via `F_FULLFSYNC`; når volumet ikke støtter kommandoen faller den tilbake til `fsync`. `fs_sync_dir` åpner katalogen med `O_DIRECTORY` og utfører `F_FULLFSYNC`.
- `file_alloc` avrunder først `[off, off + len)` utover til `io_align`, og bruker deretter `F_PREALLOCATE` og `F_PEOFPOSMODE` for å forutallogere til målslutt; kontinuitet kreves først, og ved feil fjernes kontinuiteten og prøves igjen; når avrunding overskrir `i64::MAX` beholdes det opprinnelige intervallet for områdeskjekk, og opprinnelig utenforområde forespørsler returnerer ugyldig input uten å omgå.
- Beskrivelser åpnet med `F_NOCACHE` går ikke gjennom felles cachen; lese/skrivebufferer og filintervaller bør ligge på `io_align`-grenser; buffersiden garanteres av `hio_buf::AlignedBuf`, mens `file_advise` bruker `F_RDAHEAD` for sekvensiell forhåndslesing, og `Advise::DontNeed` returneres direkte.

### Ikke-macOS kryssbygg

For ikke-macOS-mål kompileres verken driver-, nett- eller filmoduler, og `platform`-modulen eksisterer ikke; krateholder bare en tom rotmodul. Overordnet workspace kan derfor fullføre plattformtverrgående kompiling og sjekk i miljøer som Linux, Windows osv.
