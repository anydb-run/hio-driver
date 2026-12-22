# hio_posix

hio-runtidens gemensamma POSIX-baslager, som samlar de vanliga Unix-funktionerna som Linux- och macOS-bakändarna delar: systemanrop med omtag, socketadresser och -flaggor, Unix-domänsockar, filsystemanrop och signalmappning. Linux-specifika funktioner som topologiprövning, signalmotor, samlad katalogskanning, processavledning och filövervakning tillhandahålls av [hio_linux_sys](https://docs.rs/hio_linux_sys); de portabla delarna av gemensamt minnesmappning och avkomprocessmiljökodning finns kvar här; blockerande filpool och generella filkontrakt tillhandahålls av [hio_fsblock](https://docs.rs/hio_fsblock).

De två systembakändarnas redo-cykler skiljer sig åt, men de underliggande systemanropena är i stort sett identiska. Genom att samla denna kod på ett ställe behåller varje bakände bara sin egen slutförandemekanism, medan kärnanspassningsskillnader samlas i `cfg`-grener.

## Huvudegenskaper

- Engångskodning av socketadresser: `SockAddrBuf` stödjer både Linux' fasta-längdsadresser och Darwins `sin_len`-prefix; bind, connect, accept och namnfrågor delar samma buffert.
- Eliminera dubbla Unix-domänsocket-kopior: `SockAddrUn`, `bind_fd` och `reclaim_stale` hanterar enhetligt filsökvägar, Linux abstrakta namnrymder och detektering av kvarvarande sockets.
- Enhetsmappning av signaler: konverteringen mellan POSIX-signalnummer och `SignalKind` underhålls på en enda plats. Linux' `sigaction`-hanterare, vaktdeskriptorslotar och processregistret hanteras av hio_linux_sys; macOS' `kqueue` behåller sina egna installations- och leveransmekanismer.
- Portabelt gemensamt minne: `PosixShm` samlar `MAP_SHARED`-mappning, längdvalidering av underliggande objekt, deskriptorövertagande och frigivning; skapningssätt tillhandahålls fortfarande av respektive bakände.
- Avkomprocessbas: `encode_env_pair` / `build_envp` slutför miljökodningen före fork eller `posix_spawn`; `proc_kill` levererar standard signaler på ett enhetligt sätt.
- Registreringsregister för svaga hakar: `AuxList` använder `WeakHookList` från [hio_slab](https://docs.rs/hio_slab) för att lagra svaga hakar; varje omgång uppgraderas levande hakar till `Rc` och överlämnas till anroparen. Återkallelsen körs efter att lånet avslutats och kan återinträdas i en loop; döda hakar tas bort vid samma tömningstillfälle.

## Egenskapsportar

- Standardinställningar för tomma funktioner: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, socketalternativ som heltal, `configure_fd`, `apply_sock_cfg`, `iov_dst`; i `net_ext` finns keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, gräns för batchstorlek samt hjälp för kontrolldata.
- `tcp` (med `net` aktiverat): `connect_in_progress` / `take_sock_error` (delas med `uds`)
- `udp` (med `net` aktiverat): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux har dessutom `UdpAux`, `set_gro` samt statusen `GSO_OFF` / `GSO_STUCK`
- `uds` (med `net` aktiverat): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` i `uds_pass` (gränsen `MAX_PASS_FD` definieras i `hio_trait`-kontraktet) samt hjälp för kodning, avkodning och validering av `SCM_RIGHTS`-kontrollmeddelanden; `extract_pass_fd_into` lägger direkt till beskrivarna i anroparens lista utan tillfällig `Vec`
- `fs`: POSIX-hjälp för open/sync/preallocate/advise/range lock/link
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

För icke-Unixmål kompileras inga moduler; kretsen kan byggas som vanligt, vilket underlättar delvis kontroll i hela arbetsområdet.

## Filstruktur

- `src/lib.rs`: modulstruktur och egenskapsportar.
- `src/err.rs`: felfångst, omtag vid signalavbrott och konstruktion av felaktiga parametrar.
- `src/aux.rs`: hjälphäkregistry för slutförandehakar `AuxList` (underlag `hio_slab::WeakHookList`) och återhämtning av vaklistan.
- `src/guard.rs`: rådeskriptorhjälpare `check_raw_fd` och `set_cloexec`.
- `src/net.rs`: Socketadresser, namnuppslag, alternativ som heltal, tillämpning av konfiguration samt indelning av sändnings- och mottagningsstorlekar.
- `src/net_ext.rs`: Keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, gräns för batchstorlek samt avkodning av kontrolldata.
- `src/udp.rs`: Linux-datagramstatus för GSO/GRO-detektering, `UdpAux` och `set_gro`.
- `src/uds.rs`: Unix-domänsocketadresser, öppna, binda och återhämtning av resterande filer.
- `src/uds_pass.rs`: Överföring av beskrivare med `SCM_RIGHTS`, kontrollbuffert `CmsgPassBuf` samt hjälp för validering och kodning/avkodning av kontrollmeddelanden.
- `src/fs.rs`: POSIX-hjälprutiner för fil- och katalogsystemanrop.
- `src/signal.rs`: mappning mellan POSIX-signalnummer och signalarter, gemensam för alla bakändar och hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED`-mappning och deskriptorövertagande för gemensamt minne.
- `src/proc.rs`: avkomprocessmiljökodning och signalleverans.
- `src/tty.rs`: Hämtning av terminalinformation och skydd för rått läge.

## Användning och gränssnitt

Följande exempel kräver att `net`-egenskapen är aktiverad:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Engångskodning av IPv4- och IPv6-adresser; bind, connect och accept delar samma buffert.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Om ett systemanrop avbryts av en signal försöks det igen; andra fel returneras oförändrade.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Avslår stängda deskriptorer för att undvika att skicka -1 till kärnan.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Socketadresser

`SockAddrBuf` rymmer både Linux fasta adresser och Darwins `sin_len`-prefix; `from_addr`, `as_ptr`, `addr_len` och `to_addr` täcker bind, connect, accept och namnuppslag. Adresslagringen initieras vid behov: `from_addr` skriver endast den aktiva varianten, `to_addr` läser endast det skrivna prefixet utifrån längden, och sändningsvägen rensar inte längre den bakre delen av lagringen.

### Socketoptimering

`net`-modulen tillhandahåller grundläggande funktioner för adresskodning och alternativ som heltal; `net_ext` bygger vidare med keep-alive, linger, broadcast, TTL, IPv4-multicast, `sock_fionread` och `sock_peer`. `apply_sock_cfg` tillämpar `SockCfg` på en beskrivare, medan `connect_in_progress` och `take_sock_error` hanterar asynkron anslutningsuppbyggnad. När `udp` aktiveras läggs även `set_sock_tos` / `set_sock_ttl` till, vilka skriver till IPv4- eller IPv6-fält beroende på adressfamilj.

### Avlastning av datagram

`UdpAux` cachar detekteringsstatusen för `UDP_SEGMENT` för varje Linux-datagramsocket: `GSO_OFF` betyder att kärnan nekar eller har inaktiverat funktionen, medan `GSO_STUCK` betyder att en neutral återställning misslyckades och att kärnan därefter delar upp datagram enligt den detekterade segmentlängden. Båda statusarna betraktas som inaktiverade, och `gso_max_seg` returnerar 1 respektive `GSO_PROBE_SEG`. `set_gro` slår på eller av mottagssidan av sammanfogning; om kärnan inte implementerar alternativet bibehålls det ursprungliga beteendet.

### Systemanrop med omtag

`retry_eintr` körs om igen när `EINTR` returneras; `retry_eintr_size` hanterar systemanrop som returnerar `isize`; andra fel returneras omedelbart som `IoError`. `interrupted` och `would_block` används för att skilja omtag från redo.

### Deskriptorhjälpare

`check_raw_fd` avslår stängda deskriptorer innan de lämnas till kärnan; `set_cloexec` markerar deskriptoren för stängning vid exec.

### Överföring av beskrivare

`uds_pass`-modulen kapslar in överföring av beskrivare med `SCM_RIGHTS`: `CmsgPassBuf` tillhandahåller en ordjusterad kontrollbuffert som i ett enda meddelande kan bära högst `MAX_PASS_FD` beskrivare enligt kontraktet. `validate_send_pass` och `validate_recv_pass` validerar nyttolängden, handagslistan och mottagningskapaciteten innan systemanropet utförs; `fill_pass_cmsg` skriver `SCM_RIGHTS`-meddelandet till `CmsgPassBuf` utan en andra gränskontroll. `extract_pass_fd_li` extraherar beskrivarna och markerar dem med `FD_CLOEXEC` på icke-Linux-plattformar. Vid `MSG_CTRUNC`-avkortning eller asynkron avbrytning (via `close_pass_fd_li`) stängs de installerade beskrivarna med O(1)-utrymme och utan heap-allokering.

### Vagghäkregistry

`AuxList` använder `Weak<dyn AuxDrain>` för att registrera tömningskrokar; `register` lägger till dem, `take_live` uppgraderar levande krokar, `give_back` returnerar dem, `reclaim_idle` tar bort döda poster baserat på kapacitet, `has_idle_capacity` används av händelseloopar för att avgöra om tömning behövs, och `wake_li` kör en callback efter att lånet avslutats.
