[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio runtime'ile mõeldud Windowsi tagaplaat, suunatud MSVC tööriistalahendusele, rakendatud otse valmimisseportide ja Windows 11 `IoRing` baasil; pakub ühe tuuma täiustusringsammule protsessorirühma topoloogiat, lõimitest ärkustamist, TCP-d, UDP-t, Unixi domeeni pesasid ja failiprimitiive.

Windowsi valmimisseport ei erista sündmustüüpe – ühe ootamise käigus saab korraga sisse korjata mitu valmiskirjet. `hio_win` loob igale ringile konkurentsivõime 1-ga privaatse porta, viies esitamise, korjamise ja ärkustamise samale lõimale; kui loogilisi protsessoreid on rohkem kui 64, kodeeritakse sidusvõime protsessorirühmade järgi. Failikiht suunab Windows 11-l `IoRing` valmimisündmused `NtAssociateWaitCompletionPacket` kaudu samale portile; vana tuumal ja mittetoetatud operatsioonidel lülitatakse üle Overlapped'ile.

## Põhiomadused

- Mitu protsessorirühma: `WinTopo` loeb `GetLogicalProcessorInformationEx` abil protsessorituumi, NUMA-sõlmede ja rühma sidusvõime ning filtreerib `GetProcessGroupAffinity` abil protsessorid, mis protsessile ei ole saadaval; CPU identifitseerija kodeeritakse kujul `rühmanr << 6 | rühmasisene bitt`, paigutamisel kutsutakse `SetThreadGroupAffinity`.
- Nullalokatsioon valmispesad: iga käimasolev operatsioon hõivab ühe 64-bäütse, sisetuuriga joondatud pesa, mille esimesed 32 baitä täpselt katavad 64-bitse `OVERLAPPED`-struktuuri; tuuma poolt tagasi saadetud aadress ongi pesa aadress; 4 KB lehe alusadresse mälu lahutab aadressi pesale, võõrad või aegunud aadressid visatakse otse välja, ilma viidete lahutamata. Üks `GetQueuedCompletionStatusEx` kogub maksimaalselt 256 kirjet.
- Süsteekutseta ärkustamine: `WinWake` koordineerib saatjat ja sihtringi kolme oleku (aktiivne, teavitatud, vaba) jagatud lippudega; kui sihiring on aktiivne või tal on juba ootel teavitus, muudetakse ainult aatomlipu, ärkustamiskirje edastatakse `PostQueuedCompletionStatus` abil ainult siis, kui sihiring on juba vabaolekus.
- Laiendatud näitajate lene lahutamine: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` – kõik interreteeritakse aadressiperekonna järgi iga ringi sees korra ja tulemused kaardistatakse; ka ebaõnnestumised kaardistatakse. Initsialiseerimisel uuritakse iga aadressipereka `XP1_IFS_HANDLES` abil; toetusel määratakse `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` ja `FILE_SKIP_SET_EVENT_ON_HANDLE`, nii et sünkroonsed valmimised ei edasta enam kirjeid.
- Hallatud vastuvõtmine: `tcp_recv_managed` ootab loetavat andet nullbäütse `WSARecv` abil, ilma buferit hõivamata; seejärel loeb `FIONREAD` abil loetavate baitide arvu, laenab viitena lähima suurusklassi buferi ja loeb andmed korraga sisse.
- UDP segmenteerimine ja ühendamine: `UDP_SEND_MSG_SIZE` annab saatepoolel segmenteerimise (USO), maksimaalselt 512 segmenti, IPv4 koormuse piir on 65507 baitä ja IPv6 65487 baitä; `UDP_RECV_MAX_COALESCED_SIZE` lülitab sisse vastuvõtupoole ühendamise (URO), `UDP_COALESCED_INFO` ja liiklusliik dekodeeritakse `WSAMSG` juhistusepuhvrist piiride kontrolliga. Pesade omandamisel suletakse `SIO_UDP_CONNRESET` abil ICMP port ei saavutata veateavitus.
- Unixi domeeni pesad: `AF_UNIX` voolupesad alates Windows 10-st; tee krübitakse UTF-8 kujul ja lõpetatakse NULiga, tühi tee, abstraktne nimi, sise-NUL ja liia pikk tee lükatakse tagasi; kliend seob enne ühendumist kolmebäätse tühi aadress. `WSAEADDRINUSE` korral eemaldatakse ainult vananenud pesa fail, kui see on ikka veel taastav ja proovühendus tagastab `WSAECONNREFUSED`.
- Faili ja kausta primitiivid: Windows 11 `IoRing` käsitseb asukoha lugemist-kirjutamist ja värskendamist; lisakirjutamine, metaandmete operatsioonid ja vana tuumal käitumist suunatakse Overlapped'ile; tee avamine, pikkuse muutmine, kausta loendamine jms blokeerivad operatsioonid antakse üle ühelõimelisele `FsOffload`-le, mis käivitub esimesel kasutamisel. `TransmitFile` suunab faili vahemiku pesasse, ühe korra piir on 0x7FFF_FFFE baitä.

## Funktsioonide lülitid

| Funktsiooni nimi     | Kaasas lülitatud | Uus võimekus                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Vaikimisi tühi funktsioon | Ei       | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Ei       | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` rakendused                           |
| `tcp`      | `net`    | `TcpDriver` rakendus, `AcceptEx`/`ConnectEx` ühendamine, vektori saatmine-vastuvõtt, hallatud vastuvõtt                                   |
| `udp`      | `net`    | `UdpDriver` rakendus, 64 paketi partiite saatmine-vastuvõtt, USO/URO, ECN                                                         |
| `uds`      | `net`    | `UdsDriver` rakendus, `AF_UNIX` tee kodeerimine ja vananenud tee taastumine                                                  |
| `fs`       | Ei       | `WinFile`, `IoRingSummary`, `FsDriver` rakendus, `IoRing` uurimine ja `FsOffload`                            |
| `signal`   | Ei       | `WinSignal`, `SignalDriver` rakendus, `simulate_ctrl_event`                                             |

Kui `fs` ja `tcp` on samal ajal sisse lülitatud, lisab `WinDriver` rakenduseks `SendFileDriver`-i ning pakub `send_file_handle` ja `send_file_raw` funktsioone, mis kasutavad `TransmitFile`-i faili pesasse edastamiseks.

## Faili paigutus

- `src/lib.rs`: moodulite struktuur, funktsioonide lülitid ja kasti juure avalikud eksportid.
- `src/error.rs`: `WinError` ja `io::Error`-i konvertoor.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, pesade laud, lehe aadressimälu ja valmimisseportide korjamine.
- `src/topo.rs`: `WinTopo`, protsessorirühmade ja NUMA uurimine, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: kolme oleku ärvel lipud ja `PostQueuedCompletionStatus` ärkustamine, rakendab `WinWake`.
- `src/ioring.rs`: `IoRing` dünaamiline laadimine, `IoRingBridge`, `IoRingSummary` ja ootusvalmispaketi seotud.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsocki laienduste mälu ja aadresside kodeerimine.
- `src/tcp.rs`: `TcpDriver` rakendus, `AcceptEx`/`ConnectEx`, vektori saatmine-vastuvõtt, hallatud vastuvõtt ja `TransmitFile`.
- `src/udp.rs`: `UdpDriver` rakendus, partiite saatmine-vastuvõtt, USO/URO juhiste sõnumid ja paketi kaupa tagasijuh.
- `src/uds.rs`: `UdsDriver` rakendus, kohaliku aadressi kodeerimine ja vananenud tee taastumine.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` ja Overlapped failiprimitiivid.
- `src/signal.rs`: konsoolisündmuse tellimused ja `WinSignal`.
- `examples/wake_cancel.rs`: lõimitest ärkustamine, abivahendite tühjendamine, esialgse esitamise ja vabaoleku taastamise näide.

## Kasutamine ja liides

Allpool toodud täielikult täidetav näide vastab `examples/wake_cancel.rs`-le:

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

### Põhikindlus ja lõimitest ärkustamine

- `WinPlatform` rakendab `Platform`, `probe_topo` tagastab `WinTopo`, `new_driver` loob praeguse lõimale seotud `Rc<WinDriver>` ja lõimitest edastatava `WinWake`-i; `WinDriver::new` on samaväärne.
- `WinDriver` rakendab `IoDriver`: `flush_submit` tühjendab esmalt abiallikad ja signaalide edastuse, kui `fs` on sisse lülitatud, loputab ringikujulise järjekorra; `submit_wait(None)` ootab kuni valmimiseni, ärkustamiseni või signaali, `Some(d)` piirab ootamise kestust, null kestus teeb ühe mittelokkiva korjamise; `reclaim_idle` taastab vabad pesade lehed, tüütud koormused ja aegunud nõrkad kaded; pakub lisaks `has_dirty_reclaim`, `raw_poll_handle` ja `local_wake`.
- `WinDriver` sisaldab `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` ja `nop_with_buf`; kui `net` on sisse lülitatud, pakub ka `wsa_ext_query_cnt`.
- `AuxDrain::drain` tagastab sel korraga töödeldud kirjed. `submit_wait` tühjendab registreeritud allikad korra enne tuuma sissepääsu ja korra pärast naasmist, seega põhilõimalt sisse surutud kirjed ei pea taimerit ootama, teistelt lõimitelt sisse surutud kirjed jõuavad kohale ärkustamisega koos.
- `WinWake` rakendab `RemoteWake`, `wake`-i saab kutsuda mistahes lõimelt. Käsitluse sulgemisel muutub kutsub tühioperatsiooniks; kui sihiring on aktiivne või tal on juba ootel teavitus, muudetakse ainult jagatud lippu, ärkustamiskirje edastatakse ainult siis, kui sihiring on vaba. `post_cnt` loeb tegelikult tuuma jõudnud edastuste arvu.

### Topoloogia uurimine ja kell

- `WinTopo` rakendab `Topology`, loeb protsessorituumi, NUMA-sõlmede ja protsessorirühma, filtreerib protsessile saadavate rühmade järgi ning sorteerib `allowed_cpu_li` sõlmepõhiselt, füüsilise tuuma järgi ja numbrilisel järjestusel. `pin_current` seob praeguse lõima rühma sidusvõimega, `pin_verify` loeb tagasi rühmanumbru ja maski kontrolliks.
- `WinClock` rakendab `Clock`, `now_ns` ja `mono_now_ns` loevad mõlemad jõudlusarvestit; sagedus loetakse ainult esimesel päringul ja kaardistatakse, teisendus kasutab 128-bitse vaheainet, et vältida ülevoolu.
- `platform` moodul on olemas ainult Windowsi koosluses, `IS_NATIVE` on alati tõene.

### Üldised pesad ja puhvrid

Nõuab `net` funktsiooni sisse lülitamist.

- `UnboundSock` kapseldab kirjeldajat, mis ei ole veel ühelegi ringile omistatud, rakendab `AsRawSocket` ja `AsSocket`, saab vaadata protokolliperekonda ja tüüpi `domain` ja `sock_type` abil ning on lõimitest väärtuse järgi edastatav.
- `WinSock` on ringile omandatud pesas, pakub `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` ja `is_bound`, rakendab `AsRawSocket`; kui `tcp` on sisse lülitatud, rakendab ka `AsKtlsFd`. Lõhustumisel tühistatakse kõigepealt käsitluse kõiki käimasolevaid operatsioone, seejärel sulgemine kirjeldaja.
- `WinBufPool` pakub `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ja `mapped_byte_cnt`; `WinManagedBuf` pakub `len`, `cap`, `is_empty`, `class`, `as_slice` ning rakendab `Deref<[u8]>` ja `AsRef<[u8]>`.
- `WinDriver` rakendab `NetDriver`, pakub `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ja `sock_close`. Kõik pesad avatakse kattega, pärandamata kujul ja seatud mittelokkavaks; omandamisel seotakse pesa selle ringi portile ning rakendatakse `SockCfg` järgi aadressi taaskasutamine, `TCP_NODELAY`, saatmise-vastuvõtmise puhvrid ja `IPV6_V6ONLY`.

### TCP edastus

- Kui `tcp` funktsioon on sisse lülitatud, rakendab `WinDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ja `tcp_shutdown`.
- `tcp_accept_unbound` vastuvõtab `AcceptEx` abil, uus kirjeldaja avatakse port väljaspool, seega saab seda esmalt teisele tuulele üle viia ja seejärel omandada; `tcp_connect` ja `tcp_connect_with` luuavad ühenduse `ConnectEx` abil, viimane edastab esimese paketi koos käepigistusega.
- Vektori saatmine-vastuvõtt on piiratud 16 sissesammutatud `WSABUF`-ga, ületamisel viiakse põhi mällu; `tcp_send_zc` on samaväärne `tcp_send`-ile, katteed saatmine ei kopeeri enam kutuja puhvrit.
- `tcp_recv_managed` ootab loetavat andet nullbäütse `WSARecv` abil, loeb `FIONREAD` ja laenab viitena väikeseima suurusklassi mälu; kui andmed on teise vastuvõtja poolt ära võetud, tagastatakse mälu ja oodatakse uuesti.
- Kui `fs` ja `tcp` on samal ajal sisse lülitatud, kasutavad `WinDriver::send_file_handle` ja `SendFileDriver::send_file_raw` `TransmitFile`-i faili pesasse edastamiseks, ühe plaadi piir on 0x7FFF_FFFE baitä; kui fail lõppeb varem, tagastatakse saadetud baitide arv.

### UDP partiite ja segmenteerimine

Nõuab `udp` funktsiooni sisse lülitamist.

- `WinDriver` rakendab `UdpDriver`, sisaldab sünkroonseid seadeid (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asünkroonseid üksikpaketi ja partiite saatmist-vastuvõttu (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ning mittelokkavaid kiirteid (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Ühe partiidi maksimaalne suurus on 64 datagrammi, segmenteeritud saatmine maksimaalselt 512 segmenti. `gso_max_seg` loeb `UDP_SEND_MSG_SIZE` abil, kas pakkuja toetab USO-d; toetusel tagastatakse kogu koormuse eelarve, muidu 1; mitte-toetatud segmenteerimise või piiriületuse vead lülitavad automaatselt üle paketi kaupa saatmisele.
- `set_gro` lülitab vastuvõtupoole ühendamise `UDP_RECV_MAX_COALESCED_SIZE` abil; mittesaadaval pakkujal ignoreeritakse seadet. Vastuvõtusõnumi juhistuspuffri kirjed kontrollitakse pikkuse ja nihke järgi, lõikamisel või kahjustusel peatatakse dekodeerimine.
- `set_tos_ecn` kirjutab IPv4-ile `IP_TOS` ja IPv6-le `IPV6_TCLASS`; vastuvõtja poolt loetakse liiklusliigi kahe alumise bitti `IP_RECVTOS`-st või `IPV6_RECVTCLASS`-st kui ECN koodipunkt.
- Datagrammipesad suletakse omandamisel `SIO_UDP_CONNRESET = FALSE` abil, et vältida ICMP port ei saavutata vea ilmnemist `WSAECONNRESET`-ina hilisematel vastuvõttudel; samal ajal lülitatakse sisse `IP_RECVTOS`, IPv6-le ka `IPV6_RECVTCLASS` ja `IP_RECVTOS`.

### Unixi domeeni pesad

Nõuab `uds` funktsiooni sisse lülitamist.

- `WinDriver` rakendab `UdsDriver`, pakub `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ja `uds_shutdown`.
- Tee peab olema failisüsteemi tee, mis on kodeeritav UTF-8 kujul; tühi tee, abstraktne nimi, mille esimene sümbol on NUL, sise-NUL ja pikkus, mis koos lõpp-NUL-iga ei mahu `sun_path`-i, lükatakse tagasi.
- Windows nõuab, et `ConnectEx` sihipesal oleks juba kohalik aadress, seega kliend seob esmalt kolmebäätse tühi aadress; `AcceptEx` reserveerib iga vastuvõtu jaoks mõlema poole täis aadressisalvestuse ja dokumentatsioonis nõutud lisaruumi.
- `uds_bind` kontrollib `WSAEADDRINUSE` korral kirjet: kustutatakse ainult pesa fail, kui see on ikka veel reparse point ja proovühendus tagastab `WSAECONNREFUSED`; aktiivne kuulaja, tavaline fail, kaust ja sümbolilised lingid jäävad puutumatuks.

### Failioperatsioonid ja nullkopeeruse saatmine

Nõuab `fs` funktsiooni sisse lülitamist.

- `WinFile` rakendab `AsRawHandle` ja `Debug`. Käsitlused hoiustatakse `Rc<OwnedHandle>` kujul, iga käimasolev operatsioon hoiab oma kloonat; tuleviku tühistamisel ja väärtuse mahaheitmisel sulgeb viimane omanik käsitluse.
- `WinDriver` rakendab `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` ning `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` ja `file_write_at` esitatakse kasutamisel `IoRing`-ile, lisakirjutamine ja mittetoetatud failikäsitlused suunatakse Overlapped'ile; `file_sync` eelistab ringikujulist värskendamist, ebaõnnestumisel antakse üle `FsOffload`-ile; `file_set_len` ja `file_alloc` viiakse lõpule `SetFileInformationByHandle` kaudu, vastavalt `FileEndOfFileInfo` ja `FileAllocationInfo`-le, viimane laiendab ainult reservi, ei vähenda; `file_advise` ei muuda andmeid, tagastab kohe edukalt.
- `overlapped_read_at` ja `overlapped_write_at` sunnivad läbi valmimisseporta, et toetada tagasijuhu harude testimist ringi toetaval tuumal. `fs_offload_pending_cnt` ja `fs_offload_orphan_cnt` jälgivad lõpetamata ja tühistamata, kuid korjamata ülesandeid.
- `FsOffload` käivitub esimesel blokeerival failioperatsioonil, töötab ühel lõimel failide avamist, sünkroniseerimist, pikkuse muutmist, eelarvestamist, metaandmete ja kausta operatsioone; ülesanded saadetakse kanaliga, valmimistulemus ja ärkustamine tagastatakse ringile, ringi lõppemisel suletakse kanal enne lõimi ootamist.
- `ioring_info` tagastab `Option<IoRingSummary>`, kus `version`, `sq_size`, `cq_size` ning `can_read`, `can_write`, `can_flush`, `can_cancel` kirjeldavad praegust ringi; `ioring_sentinel_cnt` ja `ioring_cqe_cnt` loevad ärkustamiskirjeid ja valmiskirjeid. Kui ring ei ole saadaval, jäävad kõik operatsioonid Overlapped tagasijuhule.

### Konsoolisignaalid

Nõuab `signal` funktsiooni sisse lülitamist.

- `WinSignal` on konsoolisündmuse tellimuskäsitlus, `WinDriver` rakendab `SignalDriver`: `signal_supported` tagastab `SignalSet::SHUTDOWN`, kaetud on katkestamine, väljumine, sulgemine, logiärahaldamine ja lõpetamine (`CTRL_CLOSE_EVENT` kaardistatakse `SignalKind::Close`-iks, `SignalKind::Hangup` on ainult Unixile saadaval, siin tagastatakse mittetoetust); `signal_open` kontrollib taotatud hulgat, `signal_next` ootab järgmist edastamist. Käsitlus hoiab omast ringi ainult nõrke viidet, ringi hävimisel tagastab kutvead; teise ringi käsitluse kaudu selle käsitluse kasutamine lükatakse tagasi, `signal_close` vabastab idempotentse tellimuse. Uue käsitluse avamise eel korjatakse varem edastatud signaalid, sündmused ei mängita nende peale uuesti.

### Mitte-Windowsi ristkoostus

Mitte-Windowsi sihtudel ei koondata liikur-, võrgu-, faili- ega signaalimooduleid, eksportida ainult `WinError` ja `From<WinError> for io::Error`; `platform` moodul puudub samuti. Ülemine töörühm saab nii Linuxi, macOS-i ja teistes keskkondades läbi viia platvormiülese koostamise ja kontrolli.
