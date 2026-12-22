[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Backend ya Windows ya runtime ya hio, ikiwa na MSVC toolchain, imejengwa moja kwa moja juu ya I/O completion port na Windows 11 `IoRing`, ikitoa topolojia ya vikundi vya kichakata, wake-up kati ya nyuzi, TCP, UDP, soketi za eneo la Unix na kanuni za faili kwa mzunguko wa uendeshaji wa kiini kimoja.

Completion port ya Windows haigawani aina za matukio; kwa kupumzika moja kunaweza kuvuna rekodi nyingi za ukamilisho kwa wakati mmoja. `hio_win` inaunda port ya faragha yenye concurrency ya 1 kwa kila mzunguko, ikikusanya ushirikisho, kuvuna na wake-up kwenye nyuzi moja; wakati vichakata vya kiutambulisho vinazidi 64, affinity huhesabiwa kulingana na kikundi cha kichakata. Safu ya faili kwenye Windows 11 inaruhusu matukio ya ukamilisho ya `IoRing` kupitia `NtAssociateWaitCompletionPacket` kuingia kwenye port ileyo, na kernels vya zamani na matendo yasiyotambuliwa hurudi kwenye Overlapped.

## Sifa za msingi

- Vikundi vya kichakata vingi: `WinTopo` inasoma vichakata, noda za NUMA na affinity ya kikundi kupitia `GetLogicalProcessorInformationEx`, na kutumia `GetProcessGroupAffinity` kuchuja vichakata visivyotumika na mchakato; kiambulisho cha CPU kihesabiwa kama `namba ya kikundi << 6 | nafasi ndani ya kikundi`, na wakati wa kuweka inaita `SetThreadGroupAffinity`.
- Visafu vya ukamilisho visivyoandikishwa: kila kitendo kinachoendelea hushughulikia nafasi moja ya nychi 64, iliyopangwa kulingana na cache line; nychi 32 za kwanza zinakamilisha `OVERLAPPED` ya biti 64, na anwani inayorudishwa na kernel ndio anwani ya nafasi hiyo; cache ya msingi wa kurasa 4KB inaruhusu anwani kufafanuliwa tena kwenye nafasi, anwani za nje au zilizozidi wakati zinaachwa bila kufanywa dereferencing. `GetQueuedCompletionStatusEx` moja haina kuvuna rekodi zaidi ya 256.
- Wake-up isiyoitaji syscall: `WinWake` inatumia alama ya pamoja ya hali tatu – inakaa, imesongezwa, imesimama – kufanya ushirikiano kati ya mtoaji na mzunguko lengwa; mzunguko lengwa unapoendelea au kuna taarifa inasubiri, alama ya atomic tu inabadilishwa, na wakati tu lengwa limesaini kukaa, `PostQueuedCompletionStatus` hutumika kutoa rekodi ya wake-up.
- Ufafanuzi wa pole pole wa pointer za kupanua: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` zote zinanadiwa mara moja ndani ya kila mzunguko kulingana na ukoo wa anwani na matokeo ya hudumishwa, hata kushindikana huli hudumishwa. Wakati wa kuanzisho, `XP1_IFS_HANDLES` hutumika kuchunguza kila ukoo wa anwani; ukilengwa, `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` na `FILE_SKIP_SET_EVENT_ON_HANDLE` huwekwa, na ukamilisho wa synchronous haupitii rekodi tena.
- Ukupokea kwa mtawala: `tcp_recv_managed` kwanza huwaita kwa nychi sifuri `WSARecv` kupumzika kwa kubofyana, bila kuchukua buffer; kisha hutumia `FIONREAD` kusoma idadi ya nychi zinazoweza kusomwa, ikachukua kundi la ukubwa kinalokusanya na maoni, na kisha kusoma tumboni mmoja.
- Ukagani na kuunganisha kwa UDP: `UDP_SEND_MSG_SIZE` hutoa ukagani wa upande wa kutuma (USO), kwa mara moja hadi segmenti 512, kikomo cha payload ya IPv4 ni nychi 65507, na IPv6 ni nychi 65487; `UDP_RECV_MAX_COALESCED_SIZE` hufungua kuunganisha upande wa kupokea (URO), `UDP_COALESCED_INFO` na flow class zinaandiliwa kutoka kwa control buffer ya `WSAMSG` kulingana na uchunguzi wa mipaka. Wakati wa kufugua soketi, `SIO_UDP_CONNRESET` hufungua ripoti za hitilafu za ICMP port unreachable.
- Soketi za eneo la Unix: soketi za streaming za `AF_UNIX` tangu Windows 10, njia huandikishwa kwa UTF-8 na kuishia kwa NUL, njia tupu, majina ya abstract, NUL ya ndani na njia zilizozidi urefu hudimishwa; mteja anafungia anwani tupu ya nychi tatu kabla ya kuunganisha. Katika `WSAEADDRINUSE`, husafisha tu faili za soketi zilizopita ambazo bado ni reparse point na uchunguzi wa muunganisho unarudisha `WSAECONNREFUSED`.
- Kanuni za faili na direktori: `IoRing` ya Windows 11 hushughulikia kusoma na kuandika kwa nafasi na kuchuja, kuongeza kuandika, matendo ya metadata na kernels vya zamani hufuata Overlapped; vitumizi vya blocking kama kufungua njia zilizozidi wakati, kubadilisha urefu, na kuorodhesha direktori vinakabidhiwa kwa `FsOffload` ya nyuzi moja inayoozishwa mara ya kwanza inapotumika. `TransmitFile` huleta sehemu ya faili kwenye soketi, kikomo cha mara moja ni nychi 0x7FFF_FFFE.

## Udhibiti wa vipendeleo

| Jina la kipendeleo | Kufungua kati | Uwezo mpya                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Kipendeleo tupu chakutawa | Hapana | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Hapana | Utekelezaji wa `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`                           |
| `tcp`      | `net` | Utekelezaji wa `TcpDriver`, kuunganisha `AcceptEx`/`ConnectEx`, kutuma na kupokea kwa vector, ukupokea kwa mtawala                                   |
| `udp`      | `net` | Utekelezaji wa `UdpDriver`, kutuma na kupokea kwa batch 64, USO/URO, ECN                                                         |
| `uds`      | `net` | Utekelezaji wa `UdsDriver`, kuandikisha njia za `AF_UNIX` na kurejesha njia za zamani                                                  |
| `fs`       | Hapana | `WinFile`, `IoRingSummary`, Utekelezaji wa `FsDriver`, uchunguzi wa `IoRing` na `FsOffload`                            |
| `signal`   | Hapana | `WinSignal`, Utekelezaji wa `SignalDriver`, `simulate_ctrl_event`                                             |

Tukiwasha pamoja `fs` na `tcp`, `WinDriver` hufanya pia `SendFileDriver`, ikitoa `send_file_handle` na `send_file_raw`, ikitumia `TransmitFile` kusafirisha faili kwenye soketi.

## Usanifu wa faili

- `src/lib.rs`: mpangilio wa moduli, udhibiti wa vipendeleo na usafirishaji wa crate root.
- `src/error.rs`: `WinError` na mabadiliko hadi `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, tafti ya visafu, cache ya anwani ya kurasa na kuvunua completion port.
- `src/topo.rs`: `WinTopo`, uchunguzi wa vikundi vya kichakata na NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: alama ya hali tatu na wake-up kupitia `PostQueuedCompletionStatus`, kutekeleza `WinWake`.
- `src/ioring.rs`: kupakia `IoRing` kwa dynamic, `IoRingBridge`, `IoRingSummary` na kuunganisha wait completion packet.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, cache ya winsock extensions na kuandikisha anwani.
- `src/tcp.rs`: Utekelezaji wa `TcpDriver`, `AcceptEx`/`ConnectEx`, kutuma na kupokea kwa vector, ukupokea kwa mtawala na `TransmitFile`.
- `src/udp.rs`: Utekelezaji wa `UdpDriver`, kutuma na kupokea kwa batch, ujumbe wa USO/URO na kurejesha kwa packet moja kwa moja.
- `src/uds.rs`: Utekelezaji wa `UdsDriver`, kuandikisha anwani za ndani na kurejesha njia za zamani.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` na kanuni za faili za Overlapped.
- `src/signal.rs`: ushiriki wa matukio ya msaada na `WinSignal`.
- `examples/wake_cancel.rs`: mifano ya wake-up kati ya nyuzi, aux drain, ushirikisho wa muda na kutoa kukaa.

## Matumizi na kielelezo

Mifano kamili inayofaa iliyo chini inalingana na `examples/wake_cancel.rs`:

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

### Kichakulisho cha msingi na wake-up kati ya nyuzi

- `WinPlatform` inatekeleza `Platform`, `probe_topo` inarudisha `WinTopo`, `new_driver` huunda `Rc<WinDriver>` iliyojilenga na nyuzi ya sasa na `WinWake` inayoweza kupitishwa kati ya nyuzi; `WinDriver::new` ni sawa kwa matumizi.
- `WinDriver` inatekeleza `IoDriver`: `flush_submit` kwanza hupuuza chanzo cha msaidizi na usafirishaji wa signal, ikiwa `fs` imewashwa, kisha huwaflua ring queue; `submit_wait(None)` huwaita ukamilisho, wake-up au signal, `Some(d)` huamua muda wa kupumzika, muda wa sifuri hufanya kuvunua mara moja isiyo-blocking; `reclaim_idle` inatoa kurasa za visafu za kukaa, payloads za orphan na hooks za dhaifu zilizozidi wakati; pia inatoa `has_dirty_reclaim`, `raw_poll_handle` na `local_wake`.
- `WinDriver` inakuwa na `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain` na `nop` pamoja na `nop_with_buf`; ikiwa `net` imewashwa, inatoa `wsa_ext_query_cnt`.
- `AuxDrain::drain` inarudisha idadi ya vitu vilivyotibiwa kwa zunguko hii. `submit_wait` hupuuza chanzo kilichohudumishwa mara moja kabla ya kuingia kernel na mara nyingine baada ya kurudi, hivyo vitu vinavyoongeshwa na kiini cha nyuzi hautahitaji kupumzika kwa timer, na vitu vinavyoongeshwa na nyuzi nyingine hutia wake-up.
- `WinWake` inatekeleza `RemoteWake`, `wake` inaweza kutumiwa kwenye nyuzi yoyote. Baada ya kuvaliwa kwa handle, kupita kunawa kuwa kazi tupu; mzunguko lengwa unapoendelea au kuna taarifa inasubiri, alama ya pamoja tu inabadilishwa, na rekodi ya wake-up hutumiwa tu ukilengwa kukaa. `post_cnt` inahesabu mara ambazo zikiliwa kwenye kernel.

### Uchunguzi wa topolojia na saa

- `WinTopo` inatekeleza `Topology`, inasoma vichakata, noda za NUMA na vikundi vya kichakata, ikiwa na kuchuja kwa vikundi vya mchakato vinavyoweza kutumika, na kupanga `allowed_cpu_li` kulingana na noda, kiini cha kima na namba. `pin_current` inatumia affinity ya kikundi kufunga nyuzi ya sasa, `pin_verify` inasoma tena namba ya kikundi na mask kuthibitisha.
- `WinClock` inatekeleza `Clock`, `now_ns` na `mono_now_ns` zote zinasoma counter ya performance; frequency inasomwa na kuhudumishwa tu mara ya kwanza inapotafitiwa, mabadiliko hutumia thamani ya kati ya biti 128 kugeuzia overflow.
- Moduli ya `platform` inapatikana tu kwenye kujenga wa Windows, `IS_NATIVE` daima ni kweli.

### Soketi na buffer za jumla

Inahitaji kipendeleo cha `net`.

- `UnboundSock` inafunga kielelezo chisichobaki kwenye mzunguko fulani, kinatekeleza `AsRawSocket` na `AsSocket`, kinaweza kutumika kwa `domain` na `sock_type` kutazama protocol family na aina, na kinaweza kupitishwa kati ya nyuzi kwa thamani.
- `WinSock` ni soketi iliyofugwa na mzunguko, inatoa `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` na `is_bound`, ikitekeleza `AsRawSocket`; ikiwa `tcp` imewashwa, pia ikitekeleza `AsKtlsFd`. Wakati wa kufa, vitendo vyote vya in-flight vya handle hiyo huyataliwa, kisha kielelezo hufungwa.
- `WinBufPool` inatoa `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` na `mapped_byte_cnt`; `WinManagedBuf` inatoa `len`, `cap`, `is_empty`, `class`, `as_slice`, na kinatekeleza `Deref<[u8]>` na `AsRef<[u8]>`.
- `WinDriver` inatekeleza `NetDriver`, ikitoa `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` na `sock_close`. Soketi zote zinafunguliwa kwa overlapping na non-inheritable na kuwekwa kwa non-blocking; wakati wa kufugua, inafungwa kwenye port ya mzunguko huu, na `SockCfg` hutumika kuboresha upanuzi wa anwani, `TCP_NODELAY`, buffer za kutuma na kupokea na `IPV6_V6ONLY`.

### Usafirishaji wa TCP

- Ikiwa kipendeleo cha `tcp` kimewashwa, `WinDriver` inatekeleza `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` na `tcp_shutdown`.
- `tcp_accept_unbound` hutumia `AcceptEx` kupokea, kielelezo kipya hufunguliwa nje ya port, kinaweza kusafirishwa kwenye kiini kingine kabla ya kufugua; `tcp_connect` na `tcp_connect_with` hutumia `ConnectEx` kuunganisha, ya pili hutoa packet ya kwanza pamoja na handshake.
- Kutuma na kupokea kwa vector hufuata kulingana na `WSABUF` 16 za inline, zikizidi husafirishwa kwenye heap; `tcp_send_zc` ni sawa na `tcp_send`, overlapping send yenyewe haishikili tena buffer ya mteja.
- `tcp_recv_managed` huwaita kwa nychi sifuri `WSARecv` kupumzika kwa kubofyana, ikisoma `FIONREAD` na kisha kuchukua kundi dogo la pool; data ikiwa imechukuliwa na mkusanyaji mwingine, kundi la pool hurejeshwa na kupumzika tena.
- Tukiwasha pamoja `fs` na `tcp`, `WinDriver::send_file_handle` na `SendFileDriver::send_file_raw` hutumia `TransmitFile` kusafirisha kwa blocks, kikomo cha block moja ni nychi 0x7FFF_FFFE; faili ikimaliza mapema, idadi ya nychi zilizotumwa inarudishwa.

### Ukuatili wa UDP na ukagani

Inahitaji kipendeleo cha `udp`.

- `WinDriver` inatekeleza `UdpDriver`, ikiwa na muundo wa sync (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), kutuma na kupokea kwa packet moja na batch (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) na njia ya haraka isiyo-blocking (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Kikomo cha batch moja ni datagrami 64, ukagani wa kutuma hadi segmenti 512. `gso_max_seg` inasoma `UDP_SEND_MSG_SIZE` kuamua kutoa provider inayolenga USO; ikiwa inaletwa, inarudisha bajeti yote ya payload, ukilinganishwa inarudisha 1; hitilafu za ukagani au kuzidi kikomo hukaa kwenye kutuma kwa packet moja kwa moja.
- `set_gro` hutumia `UDP_RECV_MAX_COALESCED_SIZE` kufungua kupokea kwa kuunganisha; providers zisizolenga zinaachia muundo huo. Control buffers za ujumbe unapokea huchunguzwa kwa urefu na offset moja kwa moja; ikiwa imesongea au imeharibiwa, decoding huamkiniwa.
- `set_tos_ecn` kwa IPv4 huliandika `IP_TOS`, kwa IPv6 huliandika `IPV6_TCLASS`; mpendelezaji anachukua biti mbili za chini za flow class iliyofanywa na `IP_RECVTOS` au `IPV6_RECVTCLASS` kama ECN codepoint.
- Soketi za datagram wakati wa kufugua zinatumiwa `SIO_UDP_CONNRESET = FALSE` kuzuia ICMP port unreachable kuwa `WSAECONNRESET` kwenye kupokea lilolofuata; pamoja na `IP_RECVTOS`, IPv6 pia inawasha `IPV6_RECVTCLASS` na `IP_RECVTOS`.

### Soketi za eneo la Unix

Inahitaji kipendeleo cha `uds`.

- `WinDriver` inatekeleza `UdsDriver`, ikitoa `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` na `uds_shutdown`.
- Njia lazima iwe njia ya file system inayoweza kuandikishwa kwa UTF-8; njia tupu, mamba wa abstract wenye byte ya kwanza NUL, NUL ya ndani, na urefu unaofanya kazi na NUL ya mwisho usikwe kwenye `sun_path` hudimishwa.
- Windows inahitaji soketi ya `ConnectEx` lengwa kuwa na anwani ya ndani kwanza, hivyo mteja unamua kujongesha anwani tupu ya nychi tatu; `AcceptEx` kila unapokea huhifadhiwa anwani kamili ya pande mbili na kiasi cha ziada ambacho chandiko kinahitaji.
- `uds_bind` ikigundua `WSAEADDRINUSE` inachunguza agano hilo: faili ya soketi husasishwa tu ukilengwa kuwa reparse point na kuung'anisha kuchunguza kurejea `WSAECONNREFUSED`; mteja aliyeendeleeza, faili ya kawaida, direktori na symbolic link hushikiliwa.

### Matendo ya faili na kutuma bila kufuta

Inahitaji kipendeleo cha `fs`.

- `WinFile` inatekeleza `AsRawHandle` na `Debug`. Handle huhifadhiwa kama `Rc<OwnedHandle>`, kila kitendo kinachoendelea hufunga kope yake, na hata ikiwa future ya kufungua imekataliwa na thamani imeachwa, mwisho wa kufunga unafanywa na mteja wa kufunga.
- `WinDriver` inatekeleza `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, pamoja na `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` na `file_write_at` zikapatikana hutumwa kwenye `IoRing`, kuongeza kuandika na handles zisizolengwa hufuata Overlapped; `file_sync` kwanza hutumia ring flush, ikishindwa inakabidhiwa kwa `FsOffload`; `file_set_len` na `file_alloc` hufanywa kwa `SetFileInformationByHandle` ya `FileEndOfFileInfo` na `FileAllocationInfo`, ya pili inapanua tu allocation bila kushuka; `file_advise` haubadilishi data, inarudisha mafanikio moja kwa moja.
- `overlapped_read_at` na `overlapped_write_at` hupaswa kufuata njia ya completion port, kuwezesha kuthibitisha fallback branches kwenye kernels zinazolenga ring. `fs_offload_pending_cnt` na `fs_offload_orphan_cnt` hufuatilia matendo yasiyokamilika na yaliyokataliwa lakini bado hayajavunuliwa.
- `FsOffload` huanzishwa wakati wa tumizi ya kwanza ya faili ya blocking, nyuzi moja hufanya kufungua, kuchuja, kubadilisha urefu, preallocation, metadata na matendo ya direktori; matumizi yanakisiwa kupitia channel, matokeo ya ukamilisho na wake-up moja inarudi mzunguko, mzunguko unapomaliza kwanza hufunga channel kisha huwaita nyuzi kumalizi.
- `ioring_info` inarudisha `Option<IoRingSummary>`, ambapo `version`, `sq_size`, `cq_size` na `can_read`, `can_write`, `can_flush`, `can_cancel` vinasema ring ya sasa; `ioring_sentinel_cnt` na `ioring_cqe_cnt` zinasema wake-up records na CQEs. Ikiwa ring haipatikani, matendo yote hufuata Overlapped fallback.

### Signals za msaada

Inahitaji kipendeleo cha `signal`.

- `WinSignal` ni mshiriki wa matukio ya msaada, `WinDriver` inatekeleza `SignalDriver`: `signal_supported` inarudisha `SignalSet::SHUTDOWN`, inayolenga interrupt, quit, close, logoff na terminate (`CTRL_CLOSE_EVENT` inamwanga kama `SignalKind::Close`, `SignalKind::Hangup` inapatikana tu kwa Unix, hapa inarudisha siyolengwa); `signal_open` inathibitisha seti iliyotakiwa, `signal_next` inawaita upitishaji unaofuata. Handle hufuata mzunguko wake kwa reference dhaifu, baada ya mzunguko kufungwa kupita kunawa kosa; kutumia handle hii kupitia driver ya mzunguko mwingine hudimishwa, `signal_close` inafungua subscription kwa idempotent. Kabla ya kufungua handle mpya, upitishaji wa historia humshwa, matukio hayapiti tena kwenye hiyo.

### Kujenga kwa cross kwenye Windows isiyo

Kwenye targets zisizo Windows, moduli ya driver, mtandao, faili na signals hazijengei, hali zisafirishwa ni `WinError` na `From<WinError> for io::Error`, na moduli ya `platform` haipo. Workspace ya juu kwa hivyo inaweza kumalisha kujenga na kuchunguza kwa multi-platform kwenye mazingira kama Linux, macOS, n.k.
