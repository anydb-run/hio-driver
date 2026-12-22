[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Windowská backendová vrstva hio runtimeu, smerovaná pre MSVC toolchain, implementovaná priamo na dokončených portoch a Windows 11 `IoRing`; poskytovaná jednójadrovej vykonávacej slučke – topológia procesorových skupín, prevláknové prebudenie, TCP, UDP, Unixovské doménové sockety a súborové primitívy.

Dokončené porty v Windows nediskriminujú typ udalosti – jedným očakávaním sa dá naraz zberať viac záznamov o dokončení. `hio_win` vytvorí pre každý cyklus privátne port s konkurenciou 1 a zlúči odosielanie, zber aj prebudenie do toho istého vlákna; ak je logických procesorov viac ako 64, afinita sa kóduje podľa procesorovej skupiny. Súborová vrstva v Windows 11 smeruje dokončovacie udalosti `IoRing` cez `NtAssociateWaitCompletionPacket` do toho istého portu; staré jadrá a nepodporované operácie spadnú do režimu Overlapped.

## Hlavné vlastnosti

- Viacero procesorových skupín: `WinTopo` číta jadrá procesorov, NUMA uzly a skupinovú afinitu cez `GetLogicalProcessorInformationEx` a filtruje nepoužiteľné procesory pomocou `GetProcessGroupAffinity`; identifikátor CPU sa kóduje ako `skupinové číslo << 6 | pozícia v skupine`, pri umiestnení sa volá `SetThreadGroupAffinity`.
- Null-aločné dokončovacie sloty: každá bežiaca operácia obsadí jeden 64-bytevý slot zarovnaný na cache riadok; prvých 32 bajtov presne pokrýva 64-bitový `OVERLAPPED`, adresa vrátená jadrom je práve adresa slotu. Cache základných adries 4 KB stránok rozbaľuje adresu späť na slot; cudzie alebo expirované adresy sa zahodia bez odkazovania. Jedno volanie `GetQueuedCompletionStatusEx` zbere najviac 256 záznamov.
- Prebudenie bez systémového volania: `WinWake` koordinuje odosielateľa a cieľový cyklus pomocou trojstavovej zdieľanej značky (beží / notifikované / voľno); ak cieľový cyklus beží alebo má už čakajúcu notifikáciu, zmení sa len atómová značka; prebúdzací záznam sa odovzdá cez `PostQueuedCompletionStatus` až keď cieľ vošiel do stavu voľna.
- Okamžité rozbaľovanie rozšírených ukazovateľov: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` sa pre každú adresovú rodinu v danom cykle dohodnú jednorazovo a výsledok sa cachuje (vrátane zlyhania). Pri inicializácii sa jednotlivé adresové rodiny preskúmajú cez `XP1_IFS_HANDLES`; ak sú podporované, nastaví sa `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` a `FILE_SKIP_SET_EVENT_ON_HANDLE`, takže synchronné dokončenia už neprinášajú záznamy.
- Spravované prijímanie: `tcp_recv_managed` najprv čaká na čitateľnosť cez nulový `WSARecv` bez obsadenia buffera; potom prečíta počet dostupných bajtov cez `FIONREAD`, požičia si najbližšiu triedu veľkosti podľa tipu a dáta sa načítajú naraz.
- UDP segmentácia a zlučovanie: `UDP_SEND_MSG_SIZE` zabezpečuje segmentáciu na strane odosielania (USO), najviac 512 segmentov za raz; horná hranica nákladu je 65 507 bajtov pre IPv4 a 65 487 pre IPv6. `UDP_RECV_MAX_COALESCED_SIZE` zapne zlučovanie na strane prijímania (URO); `UDP_COALESCED_INFO` a trieda dopravy sa dekódujú z kontrolnej časti `WSAMSG` s kontrolou hraníc. Pri osvojení soketu sa cez `SIO_UDP_CONNRESET` vypne hlásenie ICMP chýb nedostupnosti portu.
- Unixovské doménové sockety: od Windows 10 sú k dispozícii `AF_UNIX` stream sockety; cesty sa kódujú ako UTF-8 a končia NUL – odmietajú sa prázdne cesty, abstraktné názvy, vnútorné NUL a prelhované cesty. Klient pred pripojením najprvviaže trojbajtovú prázdnu adresu. Pri `WSAEADDRINUSE` sa odstráni len starý súbór soketu, ak je ešte re-parsovacím bodom a skúšobné pripojenie vráti `WSAECONNREFUSED`.
- Súborové a adresárové primitívy: v Windows 11 sa `IoRing` používa na pozíčné čítanie/zápis a flush; prírastkové zápisovanie, metaoperácie a staré jadrá prechádzajú cez Overlapped; blokujúce volania (otváranie s časovým limitom, zmena dĺžky, prehliadanie adresárov) sa odovzdávajú jednovláknovému `FsOffload` spustenému pri prvom použití. `TransmitFile` posiela úsek súboru do soketu s hornou hranicou 0x7FFF_FFFE bajtov za raz.

## Bránenie vlastností

| Vlastnosť  | Zapnuté spolu | Nové schopnosti                                                                                      |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Predvolaná prázdna vlastnosť | Žiadne | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Žiadne   | Implementácia `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`                  |
| `tcp`      | `net`    | Implementácia `TcpDriver`, spojenie cez `AcceptEx`/`ConnectEx`, vektorový prenos, spravované prijímanie |
| `udp`      | `net`    | Implementácia `UdpDriver`, 64-paketový batch prenos, USO/URO, ECN                                   |
| `uds`      | `net`    | Implementácia `UdsDriver`, kódovanie `AF_UNIX` ciest a vyčistenie starých ciest                     |
| `fs`       | Žiadne   | Implementácia `WinFile`, `IoRingSummary`, `FsDriver`, detekcia `IoRing` a `FsOffload`               |
| `signal`   | Žiadne   | Implementácia `WinSignal`, `SignalDriver`, `simulate_ctrl_event`                                    |

Pri súčasnom zapnutí `fs` aj `tcp` implementuje `WinDriver` navyše `SendFileDriver` a poskytne `send_file_handle` a `send_file_raw` na prenos súboru do soketu cez `TransmitFile`.

## Ukladanie súborov

- `src/lib.rs`: štruktúra modulov, bránenie vlastností a verejné exporty koreňa crate.
- `src/error.rs`: `WinError` a konverzia na `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, tabuľka slotov, cache stránokových adries a zber dokončených portov.
- `src/topo.rs`: `WinTopo`, detekcia procesorových skupín a NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: trojstavová prebúdzacia značka a prebudenie cez `PostQueuedCompletionStatus`, implementácia `WinWake`.
- `src/ioring.rs`: dynamické načítanie `IoRing`, `IoRingBridge`, `IoRingSummary` a asociovanie očakávaných dokončovacích paketov.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, cache Winsock rozšírení a kódovanie adries.
- `src/tcp.rs`: implementácia `TcpDriver`, `AcceptEx`/`ConnectEx`, vektorový prenos, spravované prijímanie a `TransmitFile`.
- `src/udp.rs`: implementácia `UdpDriver`, batch prenos, USO/URO kontrolné správy a fallback na jednotlivé pakety.
- `src/uds.rs`: implementácia `UdsDriver`, kódovanie lokálnej adresy a vyčistenie starých ciest.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` a Overlapped súborové primitívy.
- `src/signal.rs`: odoberanie konzolových udalostí a `WinSignal`.
- `examples/wake_cancel.rs`: demonštrácia prevláknového prebudenia, výplňovania pomocných zdrojov, dočasného odosielania a reklamácie voľna.

## Používanie a rozhranie

Nasledujúci kompletný spustiteľý príklad zodpovedá `examples/wake_cancel.rs`:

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

### Základný driver a prevláknové prebudenie

- `WinPlatform` implementuje `Platform`, `probe_topo` vráti `WinTopo`, `new_driver` vytvorí viazané na aktuálne vlákno `Rc<WinDriver>` a prenosný `WinWake`; `WinDriver::new` je ekvivalentné.
- `WinDriver` implementuje `IoDriver`: `flush_submit` najprv vyprázdni pomocné zdroje a signálové odovzdanie, pri zapnutom `fs` aj vyperí prstencovú frontu; `submit_wait(None)` čaká na dokončenie, prebudenie alebo signál, `Some(d)` obmedzí trvanie čakania, nulové trvanie vykoná len neblokujúci zber raz; `reclaim_idle` rekonfiguruje voľné slotové stránky, osirené záťaže a expirované slabé háky; navyše poskytuje `has_dirty_reclaim`, `raw_poll_handle` a `local_wake`.
- `WinDriver` má vlastné `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` a `nop_with_buf`; po zapnutí `net` je k dispozícii `wsa_ext_query_cnt`.
- `AuxDrain::drain` vráti počet položiek spracovaných v tomto kole. `submit_wait` vyprázdni registrované zdroje raz pred vstupom do jadra a raz po návrate, takže položky pridané jadrovým vláknom sa nedostanú do čakania na časovač, položky iných vlákien prídu spolu s prebudením.
- `WinWake` implementuje `RemoteWake`, `wake` sa dá volať z ľubovoľného vlákna. Zavretie rukojeti zmení volanie na prázdnu operáciu; ak cieľový cyklus beží alebo má čakajúcu notifikáciu, zmení sa len zdieľaná značka, prebúdzací záznam sa odovzdá až v stave voľna. `post_cnt` eviduje skutočný počet odovzdania do jadra.

### Detekcia topológie a hodiny

- `WinTopo` implementuje `Topology`, číta jadrá procesorov, NUMA uzly a procesorové skupiny, filtruje podľa procesovo dostupných skupín a zoradzuje `allowed_cpu_li` podľa uzla, fyzického jadra a číslovanie. `pin_current` spne aktuálne vlákno cez skupinovú afinitu, `pin_verify` prečíta skupinové číslo a masku na overenie.
- `WinClock` implementuje `Clock`; `now_ns` aj `mono_now_ns` čítajú výkonový čítač; frekvencia sa načíta a cachuje len pri prvom dotaze, prevod používa 128-bitnú medzihodnotu proti pretečeniu.
- Modul `platform` existuje len pri Windows buildoch, `IS_NATIVE` je vždy pravdivé.

### Všeobecné sockety a buffere

Vyžaduje zapnutú vlastnosť `net`.

- `UnboundSock` zapája deskriptory ešte nepričlenené k cyklu, implementuje `AsRawSocket` a `AsSocket`, protokolovú rodinu a typ možno zistiť cez `domain` a `sock_type`; inštancia sa dá prenášať medzi vláknami hodnotovo.
- `WinSock` je socket osvojený cykлом; poskytuje `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` a `is_bound`, implementuje `AsRawSocket`; po zapnutí `tcp` navyše `AsKtlsFd`. Pri destrukcii sa najprv zrušia všetky bežiace operácie rukojeti a potom sa deskriptor zavrie.
- `WinBufPool` poskytuje `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` a `mapped_byte_cnt`; `WinManagedBuf` poskytuje `len`, `cap`, `is_empty`, `class`, `as_slice` a implementuje `Deref<[u8]>` a `AsRef<[u8]>`.
- `WinDriver` implementuje `NetDriver` s `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` a `sock_close`. Všetky sockety sa otvoria preklápajúcim sa, nezdeditelným a neblokujúcim režimom; pri osvojení sa socket viaže na port tohto cyklu a podľa `SockCfg` sa aplikujú adresa reuse, `TCP_NODELAY`, prenosové buffere a `IPV6_V6ONLY`.

### TCP prenos

- Po zapnutí `tcp` implementuje `WinDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`.
- `tcp_accept_unbound` prijíma cez `AcceptEx`; nový deskriptor sa otvorí mimo port, takže sa dá skôr presunúť do iného jadra a osvojiť; `tcp_connect` a `tcp_connect_with` spájajú cez `ConnectEx`, druhý odosle počiatočné balíky spolu s handshake.
- Vektorový prenos používa 16 inline `WSABUF` ako hornú hranicu, nad to sa presúva do kopy; `tcp_send_zc` je ekvivalentné `tcp_send`, preklápajúci zápis sam o sebe už nekopíruje volateľov buffere.
- `tcp_recv_managed` čaká na čitateľnosť cez nulový `WSARecv`, prečíta `FIONREAD` a požičia najmenší bufferepool block podľa tipu; ak dáta odobral iný čitateľ, block sa vráti a čakanie sa opakuje.
- Pri súčasnom zapnutí `fs` aj `tcp` používajú `WinDriver::send_file_handle` a `SendFileDriver::send_file_raw` `TransmitFile` na blokový prenos s hranicou 0x7FFF_FFFE bajtov na blok; ak sa súbor skončí predčasne, vráti sa počet odoslaných bajtov.

### UDP batch a segmentácia

Vyžaduje zapnutú vlastnosť `udp`.

- `WinDriver` implementuje `UdpDriver` vrátane synchronnej konfigurácie (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynchrónneho jednotkového a batch prenosu (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) a neblokujúceho rýchleho cesty (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Horná hranica jedného batchu je 64 datagramov; segmentovaný zápis najviac 512 segmentov. `gso_max_seg` číta `UDP_SEND_MSG_SIZE` a overuje, či provider podporuje USO; ak áno, vráti celú nákladovú kapacitu, inak 1; nepodporovaná segmentácia alebo prekročenie hranice automaticky spadnú na balíkový zápis.
- `set_gro` prepní prijímaciu kombináciu cez `UDP_RECV_MAX_COALESCED_SIZE`; nepodporované providery nastavenie ignorujú. Kontrolné buffere prichádzajúcich správ sa skúmajú postupne podľa dĺžky a posunu; pri strižení alebo poškodení sa dekódovanie zastaví.
- `set_tos_ecn` zapisuje `IP_TOS` pre IPv4 a `IPV6_TCLASS` pre IPv6; prijímacia strana berie dva nižšie bity z triedy dopravy pripojenej cez `IP_RECVTOS` resp. `IPV6_RECVTCLASS` ako ECN kód.
- Datagramové sockety sa pri osvojení nastavujú na `SIO_UDP_CONNRESET = FALSE`, čím sa zabráni tomu, aby sa ICMP nedostupnosť portu pri ďalších príjmoch javila ako `WSAECONNRESET`; súčasne sa zapne `IP_RECVTOS`, pre IPv6 navyše `IPV6_RECVTCLASS` a `IP_RECVTOS`.

### Unixovské doménové sockety

Vyžaduje zapnutú vlastnosť `uds`.

- `WinDriver` implementuje `UdsDriver` s `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`.
- Cesta musí byť súborová cesta kódovateľná ako UTF-8; odmietajú sa prázdne cesty, abstraktné názvy začínajúce NUL, vnútorné NUL a dĺžky, ktoré vrátane koncového NUL nezmestia do `sun_path`.
- Windows vyžadujú, aby cieľový socket pre `ConnectEx` mal už lokálnu adresu, preto klient najprvviaže trojbajtovú prázdnu adresu; `AcceptEx` pri každom prijatí rezervuje kompletné adresové úložisko oboch strán a dokumentovanú rezerváciu.
- `uds_bind` pri `WSAEADDRINUSE` skontroluje položku: starý súbór soketu sa odstráni a skúška sa zopakuje len ak je ešte re-parsovacím bodom a skúšobné pripojenie vráti `WSAECONNREFUSED`; aktívny listener, bežné súbory, adresáre a symbolické odkazy zostanú nedotknuté.

### Súborové operácie a nulokopírovací zápis

Vyžaduje zapnutú vlastnosť `fs`.

- `WinFile` implementuje `AsRawHandle` a `Debug`. Rukojeť sa uchováva ako `Rc<OwnedHandle>`; každá bežiaca operácia drží vlastný klon, tak aj po zrušení future a zahodení hodnoty sa rukojeť zavrie až posledným držiteľom.
- `WinDriver` implementuje `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, plus `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` a `file_write_at` sa pri dostupnosti odosielajú do `IoRing`; prírastkové zápisovanie a nepodporované súborové rukojeťia prechádzajú cez Overlapped; `file_sync` preferuje prstencový flush a pri zlyhaní prejde na `FsOffload`; `file_set_len` a `file_alloc` sa realizujú cez `SetFileInformationByHandle` s `FileEndOfFileInfo` resp. `FileAllocationInfo` – druhá len zväčšuje rezerváciu, nezmenšuje; `file_advise` nemení dáta a vráti úspech.
- `overlapped_read_at` a `overlapped_write_at` prinútenie prejdú cestou cez dokončený port, čo uľahčuje overenie fallback vetiev na jadrách s podporou prstenca. `fs_offload_pending_cnt` a `fs_offload_orphan_cnt` monitorujú neskončené a zrušené, ale nezberané úlohy.
- `FsOffload` sa spustí pri prvej blokujúcej súborovej operácii; jedn vlákno vykonáva otváranie, synchronizáciu, zmeny dĺžky, predalokáciu, metaoperácie a adresárové operácie; úlohy sa odovzdávajú cez kanál, výsledok a jedno prebudenie sa vracajú do cyklu; pri ukončení cyklu sa kanál najprv zavrie a potom sa čaká na koniec vlákna.
- `ioring_info` vráti `Option<IoRingSummary>`, pričom `version`, `sq_size`, `cq_size` a `can_read`, `can_write`, `can_flush`, `can_cancel` opíšu aktuálny prstene; `ioring_sentinel_cnt` a `ioring_cqe_cnt` evidujú prebúdzacie záznamy a dokončovacie položky. Ak prstene nie je dostupný, všetky operácie zostanú v Overlapped fallbacku.

### Konzolové signály

Vyžaduje zapnutú vlastnosť `signal`.

- `WinSignal` je odoberacia rukojeť konzolových udalostí; `WinDriver` implementuje `SignalDriver`: `signal_supported` vráti `SignalSet::SHUTDOWN` pokrývajúci prerušenie, ukončenie, zavretie, odhlásenie a zastavenie (`CTRL_CLOSE_EVENT` sa mapuje na `SignalKind::Close`, `SignalKind::Hangup` je výhradne Unixový a tu vráti neniepodporený); `signal_open` overí žiadanú množinu, `signal_next` čaká na ďalšie odovzdanie. Rukojeť iba slabí odoberá vlastný cyklus; po zničení cyklu volanie vráti chybu; použitie cez driver iného cyklu sa odmietne, `signal_close` idempotentne uvoľní odoberanie. Pred otvorením novej rukojeti sa najprv zberú historické odovzdania, udalosti sa nenahrajú spätne.

### Krížový build mimo Windows

Pre ne-Windows ciele sa driver, sieťové, súborové a signálové moduly nekompilujú; exportuje sa len `WinError` a `From<WinError> for io::Error`, modul `platform` neexistuje. Horný workspace tak dokáže dokončiť prekroplátové kompilovanie a kontrolu v Linuxe, macOS a iných prostrediach.
