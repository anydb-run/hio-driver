[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Backend prohio runtime pro Windows, zaměřený na MSVC toolchain, implementovaný přímo nad dokončovacími porty a Windows 11 `IoRing`; poskytuje topologii procesorových skupin, probuzení mezi vlákny, TCP, UDP, sokety Unix domény a souborové primitivy pro jedn jádrovou smyčku vykonávání.

Dokončovací port Windows nerozlišuje typy událostí – jedno čekání může najednou vybrat více záznamů o dokončení. `hio_win` pro každou smyčku vytvoří soukromý port s konkurencí 1 a sjednotí odesílání, výběr i probuzení do jednoho vlákna; při více než 64 logických procesorech se affinita kóduje podle procesorové skupiny. Souborová vrstva na Windows 11 přesouvá dokončovací události `IoRing` skrze `NtAssociateWaitCompletionPacket` do stejného portu; na starších jádrech a nepodporených operacích se přepíná na Overlapped.

## Klíčové vlastnosti

- Více procesorových skupin: `WinTopo` čte jádra procesorů, NUMA uzly a skupinovou affinitu prostřednictvím `GetLogicalProcessorInformationEx` a pomocí `GetProcessGroupAffinity` odfiltruje procesory nepoužitelné pro daný proces; identifikátor CPU se kóduje jako `číslo_skupiny << 6 | bit_v_skupině`, při umísťování se volá `SetThreadGroupAffinity`.
- Nulová alokace dokončovacího slotu: každá probíhající operace zabírá jeden 64bytevý slot zarovnaný na cache linku, prvních 32 bytů přesně pokrývá 64bitové `OVERLAPPED`; adresa vrácená jádrem je adresou slotu. Cache 4 KB stránkových základních adres zpětně rozpozná adresu na slot, cizí nebo prošlé adresy se zahodí bez demultiplexe. Jedno `GetQueuedCompletionStatusEx` vybere maximálně 256 záznamů.
- Probuzení bez systémového volání: `WinWake` koordinuje odesílatele a cílovou smyčku pomocí trojstavového sdíleného praporku (běží / oznámeno / prázdné). Když cílová smyčka běží nebo už má vyčkávající oznámení, mění se jen atomický praporek; záznam o probuzí se odešle přes `PostQueuedCompletionStatus` pouze tehdy, když cíl přejde do prázdného stavu.
- Lenivé vyhodnocení rozšířených ukazatelů: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` se pro každou smyčku dotazují jednou podle adresní rodiny a výsledky (včetně selhání) se ukládají do cache. Při inicializaci se pro každou adresní rodinu detekuje podpora pomocí `XP1_IFS_HANDLES`; při podpoře se nastaví `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` a `FILE_SKIP_SET_EVENT_ON_HANDLE`, aby se synchronní dokončení již neodesílalo jako záznam.
- Spravované přijímání: `tcp_recv_managed` nejdříve čeká na čitelnost nultýbytovým `WSARecv`, neobsazuje buffer; poté čte počet čitelných bytů pomocí `FIONREAD`, požádá o nejbližší velikostní třídu a data přečte v jednom tahu.
- UDP segmentace a slučování: `UDP_SEND_MSG_SIZE` zajišťuje odesílací segmentaci (USO), maximálně 512 segmentů, s maximem IPv4 payloadu 65507 bytů a IPv6 65487 bytů; `UDP_RECV_MAX_COALESCED_SIZE` zapíná přijímací slučování (URO), `UDP_COALESCED_INFO` a třídu provozu se dekódují z kontrolních bufferů `WSAMSG` s validací hranic. Při adopci socketu se pomocí `SIO_UDP_CONNRESET` vypne hlášení chyb ICMP portunahledatelnosti.
- Sokety Unix domény: streamové sokety `AF_UNIX` od Windows 10; cesty se kódují v UTF-8 a uzavírají se NUL, prázdné cesty, abstraktní názvy, vnitřní NUL a příliš dlouhé cesty se zamítají. Klientské spojení se předem naváže na tříbytovou prázdnou adresu. Při `WSAEADDRINUSE` se smaže pouze zastaralý soubor socketu, který je stále reparse bodem a zkoušecí spojení z něj vrací `WSAECONNREFUSED`.
- Souborové a adresářové primitivy: na Windows 11 `IoRing` provádí náhradné čtení/zápis a flush; přírůstkový zápis, metadata a stará jádra jdou přes Overlapped. Blokující volání (časový limit otevírání, změna délky, vyčíslování adresáře) se svěřuje do jednovlákného `FsOffload` spouštěného při prvním použití. `TransmitFile` posílá rozsah souboru do socketu, maximálně 0x7FFF_FFFE bytů na jednou.

## Přepínače funkcí

| Název funkce | Zajištěné funkce | Nové schopnosti                                                                                       |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Výchozí prázdná funkce | Žádné | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Žádné   | Implementace `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`                   |
| `tcp`      | `net`   | Implementace `TcpDriver`, spojení `AcceptEx`/`ConnectEx`, vektorová odesílání/přijímání, spravované přijímání |
| `udp`      | `net`   | Implementace `UdpDriver`, dávkové odesílání/přijímání 64 datagramů, USO/URO, ECN                   |
| `uds`      | `net`   | Implementace `UdsDriver`, kódování cesty `AF_UNIX` a úklid zastaralých cest                         |
| `fs`       | Žádné   | `WinFile`, `IoRingSummary`, implementace `FsDriver`, detekce `IoRing` a `FsOffload`                |
| `signal`   | Žádné   | `WinSignal`, implementace `SignalDriver`, `simulate_ctrl_event`                                    |

Při současném zapnutí `fs` a `tcp` navíc `WinDriver` implementuje `SendFileDriver` a poskytuje `send_file_handle` a `send_file_raw`, které pomocí `TransmitFile` provedou přenos ze souboru do socketu.

## Struktura souborů

- `src/lib.rs`: organizace modulů, přepínače funkcí a veřejné exporty kořene crate.
- `src/error.rs`: `WinError` a konverze do `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, tabulka slotů, cache stránkových adres a výběr dokončovacího portu.
- `src/topo.rs`: `WinTopo`, detekce procesorových skupin a NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: trojstavový bdělostní praporek a probuzení přes `PostQueuedCompletionStatus`, implementace `WinWake`.
- `src/ioring.rs`: dynamické načítání `IoRing`, `IoRingBridge`, `IoRingSummary` a asociování čekacích dokončovacích paketů.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, cache rozšíření Winsock a kódování adres.
- `src/tcp.rs`: implementace `TcpDriver`, `AcceptEx`/`ConnectEx`, vektorová odesílání/přijímání, spravované přijímání a `TransmitFile`.
- `src/udp.rs`: implementace `UdpDriver`, dávkové odesílání/přijímání, kontrolní zprávy USO/URO a zpáteční režim po dategramu.
- `src/uds.rs`: implementace `UdsDriver`, kódování lokální adresy a úklid zastaralých cest.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` a souborové primitivy Overlapped.
- `src/signal.rs`: odběr konzolových událostí a `WinSignal`.
- `examples/wake_cancel.rs`: ukázka probuzení mezi vlákny, odčerpání pomocných zdrojů, přechodné odesílání a ukládání prázdných slotů.

## Použití a rozhraní

Následující kompletně spustitelný příklad odpovídá `examples/wake_cancel.rs`:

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

### Základní driver a probuzení mezi vlákny

- `WinPlatform` implementuje `Platform`, `probe_topo` vrací `WinTopo`, `new_driver` vytvoří `Rc<WinDriver>` vázanou na aktuální vlákno a `WinWake` předatelný mezi vlákny; `WinDriver::new` je ekvivalentně použitelné.
- `WinDriver` implementuje `IoDriver`: `flush_submit` nejdříve odčerpá pomocné zdroje a odložené signály, při zapnutém `fs` navíc projde prstencovou frontu; `submit_wait(None)` čeká na dokončení, probuzení nebo signál, `Some(d)` omezuje délku čekání, nulová délka provede pouze jednonen blocking výběr; `reclaim_idle` zrekvíruje prázdné stránky slotů, osiřelé zátěže a prošlé slabé háčky; dále poskytuje `has_dirty_reclaim`, `raw_poll_handle` a `local_wake`.
- `WinDriver` nese `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` a `nop_with_buf`; po zapnutí `net` poskytuje `wsa_ext_query_cnt`.
- `AuxDrain::drain` vrací počet záznamů zpracovaných v daném kole. `submit_wait` odčerpá registrované zdroje jednou před vstupem do jádra a jednou po návratu, takže položky vložené hlavním vláknem nemusí čekat na časovač; položky vložené jinými vlákny dorazí současně s probuzením.
- `WinWake` implementuje `RemoteWake`, `wake` lze volat z libovolného vlákna. Po uzavření desktoru se volání stává no-op; když cílová smyčka běží nebo už má vyčkávající oznámení, mění se jen sdílený praporek, záznam o probuzí se odešle až při prázdném stavu cíle. `post_cnt` počítá skutečně odebrané odeslání do jádra.

### Detekce topologie a hodin

- `WinTopo` implementuje `Topology`, čte jádra procesorů, NUMA uzly a procesorové skupiny, filtruje podle skupin dostupných procesu a řadí `allowed_cpu_li` podle uzlu, fyzického jádra a čísla. `pin_current` váže aktuální vlákno pomocí skupinové affinity, `pin_verify` zpětně přečte a ověří číslo skupiny a masku.
- `WinClock` implementuje `Clock`, `now_ns` i `mono_now_ns` čtou výkonnostní čítač; frekvence se načte a ukládá do cache pouze při prvním dotazu, přepočet používá 128bitovou meziproměnnou, aby nedošlo k přetečení.
- Modul `platform` existuje pouze ve Windows sestavení, `IS_NATIVE` je vždy pravda.

### Univerzální sokety a buffery

Je třeba zapnout funkci `net`.

- `UnboundSock` obaluje deskriptor, který ještě nepatří žádné smyčce; implementuje `AsRawSocket` a `AsSocket`, přes `domain` a `sock_type` lze zjistit adresní rodinu a typ, a lze ho přenést mezi vlákny hodnotově.
- `WinSock` je socket, který už smyčka přijala; poskytuje `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` a `is_bound`, implementuje `AsRawSocket`; po zapnutí `tcp` navíc implementuje `AsKtlsFd`. Při destrukci se nejdříve zruší všechny probíhající operace na daném desktoru, poté se deskriptor zavře.
- `WinBufPool` poskytuje `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` a `mapped_byte_cnt`; `WinManagedBuf` poskytuje `len`, `cap`, `is_empty`, `class`, `as_slice` a implementuje `Deref<[u8]>` i `AsRef<[u8]>`.
- `WinDriver` implementuje `NetDriver` a poskytuje `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` a `sock_close`. Všechny sokety se otevřou jako překryvané, nedědičné a neblokující; při adopci se navážou na port dané smyčky a podle `SockCfg` se aplikují znovu použitelnost adresy, `TCP_NODELAY`, odesílací/přijímací buffery a `IPV6_V6ONLY`.

### TCP přenos

- Po zapnutí funkce `tcp` implementuje `WinDriver` rozhraní `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`.
- `tcp_accept_unbound` přijímá přes `AcceptEx`; nový deskriptor se otevře mimo port, takže lze nejprve přesunout na jiné jádro a pak přijmout. `tcp_connect` a `tcp_connect_with` spojují přes `ConnectEx`, druhý odesílá první paket současně s handshake.
- Vektorová odesílání/přijímání jsou omezena 16 inline `WSABUF`, při překročení se přesunou do heapu; `tcp_send_zc` se chová stejně jako `tcp_send`, překrytové odesílání samotné již nekopíruje buffer volajícího.
- `tcp_recv_managed` čeká na čitelnost nultýbytovým `WSARecv`, po načtení `FIONREAD` požádá o nejmenší dostupný blok z poolu; pokud data sebral jiný čtenář, blok se vrátí do poolu a čekání se opakuje.
- Při současném zapnutí `fs` a `tcp` používají `WinDriver::send_file_handle` a `SendFileDriver::send_file_raw` funkci `TransmitFile` pro blokovaný přenos, maximální velikost bloku 0x7FFF_FFFE bytů; při předčasném konci souboru vrací počet odeslaných bytů.

### UDP dávkování a segmentace

Je třeba zapnout funkci `udp`.

- `WinDriver` implementuje `UdpDriver`, zahrnující synchronní konfiguraci (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynchronní jednodatagramové a dávkové odesílání/přijímání (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) a neblokující rychlé cesty (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Maximální velikost dávky je 64 datagramů, segmentované odesílání max. 512 segmentů. `gso_max_seg` přečte `UDP_SEND_MSG_SIZE` a určí, zda poskytovatel podporuje USO; při podpoře vrátí celkový rozpočet payloadu, jinak 1. Chyby kvůli nepodpořené segmentaci nebo překročení limitu automaticky přepnou na po-datagramové odesílání.
- `set_gro` přepíná přijímací slučování pomocí `UDP_RECV_MAX_COALESCED_SIZE`; nepodporený poskytovatel toto nastavení ignoruje. Kontrolní buffery přijatých zpráv se řádkově validují podle délky a posunu; při zkrácení nebo poškození se dekódování zastaví.
- `set_tos_ecn` pro IPv4 zapíše `IP_TOS`, pro IPv6 `IPV6_TCLASS`; na přijímací straně se z třídy provozu připojené přes `IP_RECVTOS` nebo `IPV6_RECVTCLASS` berou nejnižší dva bity jako ECN kód.
- Datagramový socket se při adopci nastaví na `SIO_UDP_CONNRESET = FALSE`, čímž se zabrání tomu, aby ICMP portunahledatelnost v dalších přijímacích operacích vyvolávala `WSAECONNRESET`; současně se zapne `IP_RECVTOS`, pro IPv6 navíc `IPV6_RECVTCLASS` i `IP_RECVTOS`.

### Sokety Unix domény

Je třeba zapnout funkci `uds`.

- `WinDriver` implementuje `UdsDriver` a poskytuje `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`.
- Cesta musí být souborová cesta kódovatelná v UTF-8; prázdná cesta, abstraktní název začínající NUL, vnitřní NUL a délka, která spolu s uzavíracím NUL nevejde do `sun_path`, se zamítají.
- Windows vyžaduje, aby cílový socket `ConnectEx` měl již lokální adresu; klientská strana se proto nejprve naváže na tříbytovou prázdnou adresu. `AcceptEx` při každém přijetí rezervuje úplné adresové úložiště pro obě strany včetně dokumentem požadované rezervy.
- `uds_bind` při `WSAEADDRINUSE` zkontroluje danou položku: smaže se pouze soubor socketu, který je stále reparse bodem a zkoušecí spojení z něj vrací `WSAECONNREFUSED`, a pak se bind opakuje. Aktivní naslouchající socket, běžný soubor, adresář a symbolický odkaz se ponechávají beze změny.

### Souborové operace a nulokopie odesílání

Je třeba zapnout funkci `fs`.

- `WinFile` implementuje `AsRawHandle` a `Debug`. Deskriptor se uchovává jako `Rc<OwnedHandle>`, každá probíhající operace drží vlastní klon; i po zrušení future a zahodění hodnoty ho zavře poslední držitel.
- `WinDriver` implementuje `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` a `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` a `file_write_at` se při dostupnosti odešlou do `IoRing`; přírůstkový zápis a nepodporované souborové deskriptory přepínají na Overlapped. `file_sync` dává přednost prstencovému flush, při selhání předá operaci do `FsOffload`. `file_set_len` a `file_alloc` se dokončí přes `SetFileInformationByHandle` s `FileEndOfFileInfo` a `FileAllocationInfo`; druhý rozšiřuje pouze rezervaci, ne zmenšuje ji. `file_advise` neupravuje data a vrací okamžitý úspěch.
- `overlapped_read_at` a `overlapped_write_at` nuceně jdou přes dokončovací port, což usnadňuje ověření zpáteční větve na jádře s podporou prstence. `fs_offload_pending_cnt` a `fs_offload_orphan_cnt` sledují nedokončené a zrušené, ale zatím nevybrané úkoly.
- `FsOffload` se spustí při prvním blokujícím souborovém volání a jedním vláknem provádí otevírání, synchronizaci, změnu délky, předalokaci, metadata i adresářové operace. Úkoly se doručují přes kanál, hotový výsledek a jedno probuzení se vrátí do smyčky; při ukončení smyčky se kanál nejdříve uzavře a teprve pak se počká na konec vlákna.
- `ioring_info` vrací `Option<IoRingSummary>`, kde `version`, `sq_size`, `cq_size` a `can_read`, `can_write`, `can_flush`, `can_cancel` popisují aktuální prstenec; `ioring_sentinel_cnt` a `ioring_cqe_cnt` počítají sentinelové (probuzení) a dokončovací položky. Když prstenec není dostupný, všechny operace zůstávají na Overlapped zpáteční cestě.

### Konzolové signály

Je třeba zapnout funkci `signal`.

- `WinSignal` je odběrný deskriptor konzolových událostí; `WinDriver` implementuje `SignalDriver`: `signal_supported` vrací `SignalSet::SHUTDOWN`, pokrývající přerušení, ukončení, zavírání, odhlášení a zastavení (`CTRL_CLOSE_EVENT` se mapuje na `SignalKind::Close`, `SignalKind::Hangup` poskytuje jen Unix a zde se vrátí nepodporováno). `signal_open` ověří požadovanou množinu, `signal_next` čeká na další doručení. Deskriptor drží pouze slabou referenci na příslušnou smyčku; po zničení smyčky volání vrátí chybu. Použití deskriptoru přes driver jiné smyčky se zamítne; `signal_close` je idempotentní uvolnění odběru. Před otevřením nového deskriptoru se nejdříve vybere historická doručení, aby se na něj nehrály znovu.

### Křížové sestavení mimo Windows

Na ne-Windows terčích se nesestavují moduly driveru, sítě, souborů ani signálů; exportují se pouze `WinError` a `From<WinError> for io::Error`, modul `platform` neexistuje. Horní vrstva tak může dokončit křížové platformové sestavení a kontrolu v prostředí Linux, macOS apod.
