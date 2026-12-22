[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio rekstrarvarðar Windows bakendur, miðað að MSVC verkstæðinu, sett beint á grundvelli loknunarports og Windows 11 `IoRing`, sem veita einuhreyfingu lykkju processorhóp tópológíu, gagnvirk milli þráða, TCP, UDP, Unix svæðisbundin skot og fíl grunnaðgerðir.

Windows loknunarports skilja ekki á milli atburðatypanna, og ein bið getur fær margar loknunaruppýslur á sama tíma. `hio_win` skapar hverri lykkju privat port með samræmi 1, sem sameinar framlag, uppsafnað og vakningu í eina þráð; þegar rökfræðilegir þar sem meira en 64, affinity er kóðað eftir processorhóp. Fíllagið á Windows 11 flytur `IoRing` loknunarviðburði í þá sömu port með `NtAssociateWaitCompletionPacket`, en eldri kernel og óstuð aðgerðir falla aftur á Overlapped.

## Helstu einkenni

- Fleiri processorhóp: `WinTopo` les processorkjarna, NUMA hnuta og hóptengingu með `GetLogicalProcessorInformationEx`, og filtrerir þá processor sem ferlið getur ekki notað með `GetProcessGroupAffinity`; CPU merki er kóðað sem `hópnúmer << 6 | biti í hóp`, og `SetThreadGroupAffinity` er kallað þegar það er sett.
- Núllúthlutun loknunarlása: hver í ferli aðgerð tekur eitt 64 bæta, með cache-línu skilningu, fyrstu 32 bæta ná alveg yfir 64 bita `OVERLAPPED`, og addressa sem kernel sendir aftur er lás-addressa; 4KB síðubás minnisvarði leysir addressa aftur til láss, og erlendar eða útrunnar addressa eru kastaðar án þess að fylgja þær. Ein `GetQueuedCompletionStatusEx` getur að hámarki fengið 256 færslur.
- Án kerfakalli vakning: `WinWake` samþykir rekrun, tilkynnta og ónýt þrjú stig í sameiginlegu merki til að samræma sendanda og marklykkju; þegar marklykkjan er í gangi eða tilkynning er til staðar eru aðeins atmiðuð merki breytt, en aðeins þegar markið hefur komið í ónýt er vakningaskráning send með `PostQueuedCompletionStatus`.
- Seinleiðis lausn á útþynntum vísum: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg` og `WSASendMsg` greinia einu sinni í hverri lykkju eftir aðlaði og geyma niðurstöður, jafnvel þótt leiðin mislægji; við upphaf eru aðlar kannaðir með `XP1_IFS_HANDLES`, og þegar stuðningur er fyrir hendi eru `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` og `FILE_SKIP_SET_EVENT_ON_HANDLE` sett, svo samstilltar loknir senda engar skráningar.
- Stýrð móttaka: `tcp_recv_managed` byrjar á núllbæta `WSARecv` til að biða eftir lesanlegri gögn, án þess að taka pláss í brú; síðan er lesinn fjöldi lesanlegra bæta með `FIONREAD`, næsta stærðarflokkur er fáanlegur á láni eftir tilvísun, og gögnin eru lesin í einu.
- UDP sundurliðun og sameining: `UDP_SEND_MSG_SIZE`veitir sendingarhliðar sundurliðun (USO), í einu að hámarki 512 sundurlið, IPv4 þungi að hámarki 65507 bæta og IPv6 65487 bæta; `UDP_RECV_MAX_COALESCED_SIZE` kviknar móttökuhliðar sameiningu (URO), og `UDP_COALESCED_INFO` og flæðisflokkur eru þýddir með grensuskoðun úr `WSAMSG` stjórnbrú. Við skotvísun er tilkynning um ICMP portónöög læst með `SIO_UDP_CONNRESET`.
- Unix svæðisbundin skot: flæðiskot `AF_UNIX` frá Windows 10, slóðin er kóðuð sem UTF-8 og endar á NUL, en tómar slóðir, huglæg nöfn, innri NUL og of langar slóðir eru hafnað; viðskiptavinur bind fyrst við þrjú bæta tóma addressa áður en hann tengir sig. Þegar `WSAEADDRINUSE` kemur upp er aðeins úreltri skotskrá, sem er ennþá endurvísunarpunktur og þar sem kannað tenging svarar `WSAECONNREFUSED`, eyði.
- Fíl og möppu frumgerðir: Windows 11 `IoRing` tekur að sér staðsettar les og skrif og uppfærslur, en aðlagð skrif, metadata-aðgerðir og eldri kernel fara í Overlapped; blokkerande köll eins og opnun tímaða slóða, lengdarbreyting og möppuskráning eru færð til eins þráða `FsOffload` sem byrjar við fyrstu notkun. `TransmitFile` sendir fílsvið í skot, að hámarki 0x7FFF_FFFE bæta í einu.

## Eiginleikaportgætur

| Eiginleiknafn | Fylgjandi kviknun | Ný kunnleikaþættir |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Sjálfgefnar tómar eiginleikar | Nei | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | Nei | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` framkvæmd |
| `tcp` | `net` | `TcpDriver` framkvæmd, `AcceptEx`/`ConnectEx` tenging, vektor sending og móttaka, stýrð móttaka |
| `udp` | `net` | `UdpDriver` framkvæmd, 64 pakka í lotu sending og móttaka, USO/URO, ECN |
| `uds` | `net` | `UdsDriver` framkvæmd, `AF_UNIX` slóðakóðun og brottnám úreltra slóða |
| `fs` | Nei | `WinFile`, `IoRingSummary`, `FsDriver` framkvæmd, `IoRing` kannað og `FsOffload` |
| `signal` | Nei | `WinSignal`, `SignalDriver` framkvæmd, `simulate_ctrl_event` |

Þegar `fs` og `tcp` eru kviknaðir á sama tíma, framkvæmir `WinDriver` að auki `SendFileDriver`, og býður upp á `send_file_handle` og `send_file_raw`, sem nýta `TransmitFile` til að ljúka flutning fíla í skot.

## Skjalaskráning

- `src/lib.rs`: mótula skipulag, eiginleikaportgætur og opinber uppsprettja útflutningur crate.
- `src/error.rs`: `WinError` og breyting í `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, lástaxtalur, síðuaddressa minnisvarði og loknunarport uppsafnaður.
- `src/topo.rs`: `WinTopo`, processorhóp og NUMA kannanir, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: þrjú stig vitundarmerki og `PostQueuedCompletionStatus` vakning, sem framkvæmir `WinWake`.
- `src/ioring.rs`: `IoRing` hreyfingar innlæsing, `IoRingBridge`, `IoRingSummary` og tenging biðr loknunarpökk.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock útþynningaminnisvarði og addressakóðun.
- `src/tcp.rs`: `TcpDriver` framkvæmd, `AcceptEx`/`ConnectEx`, vektor sending og móttaka, stýrð móttaka og `TransmitFile`.
- `src/udp.rs`: `UdpDriver` framkvæmd, lotusending og móttaka, USO/URO stjórnlysingar og pakkavis brotfall.
- `src/uds.rs`: `UdsDriver` framkvæmd, staðladdressakóðun og brottnám úreltra slóða.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` og Overlapped fílgrummgerðir.
- `src/signal.rs`: stjórnborðsatburðaáskrif og `WinSignal`.
- `examples/wake_cancel.rs`: sýning á gagnvirk þráða, aðstoðar sýslun, tímabundinn framlag og ónýt endurheimt.

## Notkun og viðmót

Hér fyrir neðan er fullt og keyrilanlegt dæmi sem samsvarar `examples/wake_cancel.rs`:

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

### Grundvallarkeyrir og gagnvirk þráða

- `WinPlatform` framkvæmir `Platform`, `probe_topo` skilar `WinTopo`, `new_driver` skapar `Rc<WinDriver>` sem er tengt núverandi þráð og `WinWake` sem er hægt að færð á milli þráða; `WinDriver::new` er jafngildra.
- `WinDriver` framkvæmir `IoDriver`: `flush_submit` sýslir aðstoðaruppsprettur og skjalbaskráningar áður, og þegar `fs` er kviknað er ringrásin þvegin; `submit_wait(None)` biður eftir loknum, vakningu eða merki, `Some(d)` takmörkar biðtíma, núlltími gerir aðeins eina óblokkerande uppsafnað; `reclaim_idle` endurheimtir ónýtar lás síður, núningslausa þung og úreltra veika haus; þar að auki býður upp á `has_dirty_reclaim`, `raw_poll_handle` og `local_wake`.
- `WinDriver` á að sjálfgefnu `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` og `nop_with_buf`; þegar `net` er kviknað er `wsa_ext_query_cnt` í boði.
- `AuxDrain::drain` skilar fjölda atriða sem fjallað er um í þessari lotu. `submit_wait` sýslir skráðar upplysingar einu sinni áður en það fer í kernel og eftir að það skilar, þannig að atriði sem kjarnahreyfingar sljóða þurfa ekki að biða eftir tímastýri, en atriði sem aðrir þræðir sljóða koma með vakningu.
- `WinWake` framkvæmir `RemoteWake`, `wake` er hægt að kalla frá hvaða þráð sem er. Eftir að handfari er lokað verður köll tómgerðarmál; þegar marklykkjan er í gangi eða tilkynning er til staðar er aðeins sameiginlegu merki breytt, en aðeins þegar markið er ónýt er vakningaskráning send. `post_cnt` tekur saman fjölda skráningar sem þegar fara inn í kernel.

### Tópológíukönnun og tímavaxi

- `WinTopo` framkvæmir `Topology`, les processorkjarna, NUMA hnuta og processorhóp, filtrerir hópa sem ferlið getur notað, og raðar `allowed_cpu_li` eftir hnuti, hlutlægum kjörnum og númer. `pin_current` bind núverandi þráð með hópaffinity, `pin_verify` les aftur hópnum og maskunni til staðfestingar.
- `WinClock` framkvæmir `Clock`, `now_ns` og `mono_now_ns` lesa bæði af perfcountri; tíðnin er lesin og geymd aðeins við fyrstu leit, og umreikningur notar 128 bita millivirði til að koma í veg fyrir ofþynging.
- `platform` módulí er aðeins til í Windows byggingum, `IS_NATIVE` er alltaf sönn.

### Almenn skot og brúar

`net` eiginleikann þarf að kvikna.

- `UnboundSock` innheldur lýsingarmerki sem enn er ekki tengt neinni lykkju, framkvæmir `AsRawSocket` og `AsSocket`, og er hægt að skoða samskiptahús og typ með `domain` og `sock_type`, ásamt því að flytja á milli þráða sem gildi.
- `WinSock` er skot sem hefur verið skopast í lykkju, býður upp á `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` og `is_bound`, og framkvæmir `AsRawSocket`; þegar `tcp` er kviknað er `AsKtlsFd` framkvæmt í viðbót. Við niðurstöðu eru öll í ferli aðgerðir fyrir þennan handfari áður afturkallaðar, og lýsingarmerkið er lokað.
- `WinBufPool` býður upp á `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` og `mapped_byte_cnt`; `WinManagedBuf` býður upp á `len`, `cap`, `is_empty`, `class`, `as_slice`, og framkvæmir `Deref<[u8]>` og `AsRef<[u8]>`.
- `WinDriver` framkvæmir `NetDriver`, býður upp á `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` og `sock_close`. Öll skot eru opnuð með yfirlagningu og án arfleifðar og sett í óblokkerande stöðu; við skopun eru tengd við lykkjuport þessarar, og samkvæmt `SockCfg` eru addressa endurnýjun, `TCP_NODELAY`, sendingar- og móttökubrúar og `IPV6_V6ONLY` sett.

### TCP flutningur

- Þegar `tcp` eiginleikanum er kviknað, framkvæmir `WinDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- `tcp_accept_unbound` notar `AcceptEx` til móttak, lýsingarmerkið er opnað utan ports, og er hægt að flytja það fyrst til annarra kjarna áður en það er skopið; `tcp_connect` og `tcp_connect_with` nota `ConnectEx` til að stofna tengingu, og það síðara sendir fyrsta pakka með handshake.
- Vektor sending og móttaka er takmörkuð við 16 innfellda `WSABUF`, og yfirfærð yfir á heap ef það er of mikið; `tcp_send_zc` er eins og `tcp_send`, og yfirlagning sendingin sjálf endurtekur ekki brú callers.
- `tcp_recv_managed` biður eftir lesanlegri gögn með núllbæta `WSARecv`, les `FIONREAD` og tekur lán á því í minnsta stærðarflokki brúarinnar; þegar gögn eru færð af öðrum lesanda er brúarflotkurinn endurlesin og biðin hrunin aftur.
- Þegar `fs` og `tcp` eru kviknaðir á sama tíma, flytja `WinDriver::send_file_handle` og `SendFileDriver::send_file_raw` í sundurliðum með `TransmitFile`, að hámarki 0x7FFF_FFFE bæta í hvern sundurlið; þegar fílið endar fyrir tímann er fjöldi sendra bæta skilað.

### UDP lotusýslun og sundurliðun

`udp` eiginleikanum þarf að kvikna.

- `WinDriver` framkvæmir `UdpDriver`, sem innheldur samstillt uppsetningu (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ósamstillta einpakka og lotusendingu/móttöku (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) og óblokkerande flýtileið (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Hæfilegur fjöldi í einni lotu er 64 datagram, en að hámarki 512 sundurlið í sundurliðaðri sendingu. `gso_max_seg` les `UDP_SEND_MSG_SIZE` til að ákvarða hvort birgðin styðji USO, skilar þau heil þungi eða 1; ef sundurliðun er ekki stydd eða ofmörg sundurlið eru fallin aftur á einpakka sending.
- `set_gro` kviknar og slökkvun móttökusamþykktar með `UDP_RECV_MAX_COALESCED_SIZE`; birgðir sem geta ekki studd þessa skipun hunsa hana. Stjórnbrú móttökupakka er staðfest fyrir hverja færslu með lengd og færslu, og þýðing er hætt þegar hún er afþyngin eða skemmd.
- `set_tos_ecn` skrifar `IP_TOS` fyrir IPv4 og `IPV6_TCLASS` fyrir IPv6; móttakid tekur neðri tvö bitin af flæðisflokknum sem fylgja með `IP_RECVTOS` eða `IPV6_RECVTCLASS` sem ECN kóðpunkt.
- Datagramskot eru við skopun sett með `SIO_UDP_CONNRESET = FALSE` til að koma í veg fyrir að ICMP portónög birtist sem `WSAECONNRESET` í eftirfarandi móttöku; `IP_RECVTOS` er einnig kviknað, og fyrir IPv6 eru `IPV6_RECVTCLASS` og `IP_RECVTOS` kviknuð.

### Unix svæðisbundin skot

`uds` eiginleikanum þarf að kvikna.

- `WinDriver` framkvæmir `UdsDriver`, sem býður upp á `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`.
- Slóðin þarf að vera fílkerfisslóð sem er hægt að kóða sem UTF-8; tómar slóðir, huglæg nöfn sem byrja á NUL, innri NUL og lengdir sem ekki passa í `sun_path` ásamtlokuðu NUL eru hafnað.
- Windows krefst þess að mark-skot `ConnectEx` hafi fyrst staðladdressa, þess vegna bind viðskiptavinur fyrst við þrjú bæta tóma addressa; `AcceptEx` gæðir að hverri móttöku geymslu fyrir heilar addressar báða áður og þá sköm sem skýrslur krefjast.
- Þegar `uds_bind` mætir `WSAEADDRINUSE` er atriðið kannað: aðeins skotskrá sem er enn endurvísunarpunktur og þar sem kannað tenging skilar `WSAECONNREFUSED` er eyðið og reynt aftur; virkir hlustendur, venjulegir fílar, möppur og tengilínur verða óbreyttar.

### Fílaðgerðir og núllkopa sending

`fs` eiginleikanum þarf að kvikna.

- `WinFile` framkvæmir `AsRawHandle` og `Debug`. Handfar er geymt sem `Rc<OwnedHandle>`, hver í ferli aðgerð heldur í eigin eftirmynd, og þrátt fyrir að fremja þessu og kasta gildi er lokað af síðasta eiganda.
- `WinDriver` framkvæmir `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, sem og `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` og `file_write_at` eru, þegar stuðningur er fyrir hendi, lagðir fram á `IoRing`, en aðlagð skrif og óstuð handfari fara í Overlapped; `file_sync` notar fyrst ringuppfærslu, en skilar það til `FsOffload` ef það mislægjar; `file_set_len` og `file_alloc` eru framkvæmd með `FileEndOfFileInfo` og `FileAllocationInfo` í `SetFileInformationByHandle`, og það síðara víkkar aðeins fyrirfram ráðstöfun en þræðir það ekki; `file_advise` breytir ekki gögnum og skilar því beint árangri.
- `overlapped_read_at` og `overlapped_write_at` halda fast við loknunarportleiðina, til að auðvelda að staðfesta það sem fallið aftur á hlið sem studd er á kernel. `fs_offload_pending_cnt` og `fs_offload_orphan_cnt` fylgjast með óloknu og afturkölluðum, en ekki uppsafnuðum verkefnum.
- `FsOffload` byrjar við fyrstu blokkerande fílakall, og framkvæmir opnun, samstillningu, lengdarbreytingu, fyrirfram ráðstöfun, metadata- og möppuaðgerðir í einum þræði; verkefni koma í gegnum rás, niðurstöður og ein vakning eru flutt aftur í lykkjuna, og þegar lykkjan hættir er rásin lokað fyrst áður en þræðurinn er biðinn um að ljúka.
- `ioring_info` skilar `Option<IoRingSummary>`, þar sem `version`, `sq_size`, `cq_size` og `can_read`, `can_write`, `can_flush`, `can_cancel` lýsa núverandi ring; `ioring_sentinel_cnt` og `ioring_cqe_cnt` taka saman vakningaskráningar og loknunaratriði. Þegar ringurinn er ekki í boði halda öll aðgerðir í Overlapped falli.

### Stjórnborðsmerki

`signal` eiginleikanum þarf að kvikna.

- `WinSignal` er stjórnborðsatburða-áskrifa handfari, `WinDriver` framkvæmir `SignalDriver`: `signal_supported` skilar `SignalSet::SHUTDOWN`, sem nýtur niðurstöður, brottnám, loknun, afskráningar og loka (`CTRL_CLOSE_EVENT` er þýtt sem `SignalKind::Close`, en `SignalKind::Hangup` er eingöngu til á Unix og skilar hér óstuð); `signal_open` staðfesta að tilgreint samsett, `signal_next` biður eftir næstu skráningu. Handfarinn vísar aðeins veika til tilheyrandi lykkju, og köll eru eftir að lykkjan er eyðið skila villum; notkun handfarnarins í gegnum keyrir annarra lykkja er hafnað, og `signal_close` sleppir áskrifinni á vandað hátt. Áður en nýtt handfari er opnað eru sögulegar skráningar uppsafnaðar, og atburðir eru ekki endurfluttir á það.

### Öðruvísi bygging utan Windows

Á ekki-Windows miðum eru stýri-, net-, fíl- og merkjamátseiningar ekki þýddar; aðeins eru `WinError` og `From<WinError> for io::Error` flutt út, og `platform` einingin er heldur ekki til. Vinnusvæðið ofar getur þess vegna lokið krossvirkri þýðingu og athugun í umhverfum eins og Linux og macOS.
