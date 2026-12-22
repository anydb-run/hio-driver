# hio_posix

Zajednička POSIX baza za hio runtime; obuhvata opšte Unix sposobnosti koje dele Linux i macOS backendi: ponavljanje sistemskih poziva, adrese i opcije soketa, Unix domain soketi, pozivi datotečnog sistema i mapiranje signala. Isključivo Linux funkcionalnosti — otkrivanje topologije, signalni engine, skupinsko skeniranje direktorijuma, izvođenje procesa i praćenje datoteka — obezbeđuje [hio_linux_sys](https://docs.rs/hio_linux_sys); prenosivi delovi mapiranja deljene memorije i kodiranja okruženja podprocesima ostaju ovde; blokujajući pool datoteka i opšti ugovor za datoteke obezbeđuje [hio_fsblock](https://docs.rs/hio_fsblock).

Petlja spremnosti dva backenda razlikuje se, ali osnovni sistemski pozivi su gotovo identični. Stavljanjem ovih kôda na jednom mestu, backendi zadržavaju samo svoje mehanizme završavanja, a razlike u adaptaciji jezgra centralizovano se izražavaju kroz `cfg` grane.

## Ključne karakteristike

- Jednostruko kodiranje adresa soketa: `SockAddrBuf` podržava i Linux adrese fiksne dužine i Darwin `sin_len` prefiks; bind, connect, accept i upit imena dele isti buffer.
- Уклањање дупликата Unix домена сокет-адреса: `SockAddrUn`, `bind_fd` и `reclaim_stale` јединствено обрађују путање датотека, Linux апстрактни простор имена и детектовање преосталих сокета.
- Unifikovano mapiranje signala: konverzija između POSIX broja signala i `SignalKind` održava se na jednom mestu. Linux `sigaction` procesori, slotovi za opise budnjenja i procesni registar nosi hio_linux_sys; macOS `kqueue` zadržava sopstvene mehanizme instaliranja i prosleđivanja.
- Prenosiva deljena memorija: `PosixShm` unifikuje `MAP_SHARED` mapiranje, proveru dužine pozadinskog objekta, preuzimanje i oslobađanje deskriptora; način stvaranja i dalje obezbeđuju backendi.
- Osnova za podprocese: `encode_env_pair` / `build_envp` završava kodiranje okruženja pre fork ili `posix_spawn`; `proc_kill` jedinstveno dostavlja standardne signale.
- Регистар слабих хукова: `AuxList` користи `WeakHookList` из [hio_slab](https://docs.rs/hio_slab) за чување слабих хукова; у свакој итерацији преживеле хукове надграђује у `Rc` и предаје их позивачу; повратни позиви се извршавају након истека позајмице и могу реентрантно да круже, док се мртви хукови уклањају у истом пражњењу.

## Kontrole feature-a

- Подразумеване празне функције: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, опције сокета као цели бројеви, `configure_fd`, `apply_sock_cfg`, `iov_dst`; у `net_ext`: keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, ограничење пакетних операција и помоћ за пратеће податке.
- `tcp` (укључује и `net`): `connect_in_progress` / `take_sock_error` (заједнички са `uds`).
- `udp` (укључује и `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux додаје и `UdpAux`, `set_gro` као и стања `GSO_OFF` / `GSO_STUCK`.
- `uds` (укључује и `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` из `uds_pass` (ограничење `MAX_PASS_FD` дефинисано је у уговору `hio_trait`), као и помоћ за кодирање, декодирање и проверу контролних порука `SCM_RIGHTS`; `extract_pass_fd_into` директно додаје описнике у листу позивача, без привременог `Vec`.
- `fs`: POSIX помоћ за отварање, синхронизацију, претходну алокацију, препоруке, блокирање опсега и линкове.
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`.
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`.
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`.
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`.

Na ne-Unix ciljevima ne prevodi se nijedan modul, ali crate se i dalje normalno izgrađuje, što olakšava prosekiranje celog workspace-a.

## Raspored datoteka

- `src/lib.rs`: organizacija modula i kontrole feature-a.
- `src/err.rs`: hvatanje grešaka, ponavljanje kod prekida signala i konstrukcija nevažećeg parametra.
- `src/aux.rs`: registar pomoćnih hakova za završavanje `AuxList` (osnovan na `hio_slab::WeakHookList`) i prikupljanje liste budnjenja.
- `src/guard.rs`: pomoć za sirove deskriptore `check_raw_fd` i `set_cloexec`.
- `src/net.rs`: сокет-адресе, упити имена, опције као цели бројеви, примена конфигурације и нивелисање величина при пријему и слању.
- `src/net_ext.rs`: keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, ограничење пакетних операција и декодирање пратећих података.
- `src/udp.rs`: стање GSO/GRO детектовања за Linux датаграмске сокете, `UdpAux` и `set_gro`.
- `src/uds.rs`: adrese Unix domain soketa, otvaranje, vezivanje i prikupljanje preostalih datoteka.
- `src/uds_pass.rs`: пренос описника преко `SCM_RIGHTS`, контролни бафер `CmsgPassBuf`, провера и помоћ за кодирање/декодирање контролних порука.
- `src/fs.rs`: pomoć za POSIX sistemske pozive za datoteke i direktorijume.
- `src/signal.rs`: mapiranje POSIX brojeva signala i vrsta signala, zajednički za sve backendе i hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED` mapiranje i preuzimanje deskriptora deljene memorije.
- `src/proc.rs`: kodiranje okruženja podprocesima i dostava signala.
- `src/tty.rs`: упити информација о терминалу и чувар за сирови режим.

## Upotreba i interfejs

Sledeći primer zahteva aktiviran `net` feature:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Jednostruko kodiranje IPv4 i IPv6 adresa; bind, connect i accept dele isti buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Sistemske pozive prekinute signalom ponovo pokreće, ostale greške vraća ne promenjene.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Odbija zatvorene deskriptore, izbegavajući da -1 stigne do jezgra.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Adrese soketa

`SockAddrBuf` истовремено подржава Linux адресе фиксне дужине и Darwin префикс `sin_len`; `from_addr`, `as_ptr`, `addr_len` и `to_addr` покривају bind, connect, accept и упите имена. Адреса се иницијализује по потреби: `from_addr` записује само активну варијанту, док `to_addr` према дужини чита само већ записани префикс; путања слања више не обрисава завршни део складишта.

### Подешавање сокета

Модул `net` пружа основне функције за кодирање адреса и опције као цели бројеви; `net_ext` на њих гради keep-alive, linger, broadcast, TTL, IPv4 multicast, `sock_fionread` и `sock_peer`. `apply_sock_cfg` примењује `SockCfg` на описник, док `connect_in_progress` и `take_sock_error` обрађују асинхрону изградњу везе; након укључивања `udp` додају се `set_sock_tos` / `set_sock_ttl`, који према адресној фамилији записују IPv4 или IPv6 поља.

### Дељење оптерећења датаграма

`UdpAux` кешира стање детектовања `UDP_SEGMENT` за сваки Linux датаграмски сокет: `GSO_OFF` означава да је језгро одбило или да је функција искључена, док `GSO_STUCK` означава неуспех неутралног ресетовања и да ће језгро од тада делити податке према дужини детектованог сегмента; оба стања сматрају се искљученим, а `gso_max_seg` враћа редом 1 и `GSO_PROBE_SEG`. `set_gro` укључује или искључује спајање на пријемној страни; када језгро не подржава ову опцију, задржава се претходно понашање.

### Ponavljanje sistemskih poziva

`retry_eintr` ponovo pokreće closure kada se vrati `EINTR`; `retry_eintr_size` obrađuje sistemske pozive koji vraćaju `isize`; ostale greške se odmah vraćaju kao `IoError`, dok `interrupted` i `would_block` služe za razlikovanje ponavljanja od spremnosti.

### Pomoć za deskriptore

`check_raw_fd` odbija zatvorene deskriptore pre predaje jezgru; `set_cloexec` označava deskriptor da se oslobodi pri zatvaranju.

### Пренос описника

Модул `uds_pass` обухвата пренос описника преко `SCM_RIGHTS`: `CmsgPassBuf` обезбеђује контролни бафер поравнат по речи, при чему једна порука може да садржи највише `MAX_PASS_FD` описника из уговора. `validate_send_pass` и `validate_recv_pass` пре уласка у системски позив проверавају дужину корисног оптерећења, листу дескриптора и капацитет пријема; `fill_pass_cmsg` уписује поруку `SCM_RIGHTS` у `CmsgPassBuf` без друге провере граница, док `extract_pass_fd_li` извлачи описнике и на не-Linux платформама поставља `FD_CLOEXEC`. У случају скраћивања због `MSG_CTRUNC` или асинхроног отказивања (`close_pass_fd_li`), већ постављени описници се затварају у O(1) простору и без алокације на хипу.

### Registar slabih hakova

`AuxList` koristi `Weak<dyn AuxDrain>` za registraciju kuka za pražnjenje; `register` ga dodaje, `take_live` unapređuje kuke koje su još aktivne, `give_back` ih vraća, `reclaim_idle` uklanja mrtve stavke prema kapacitetu, `has_idle_capacity` omogućava ciklusu događaja da proceni da li je potrebno pražnjenje, a `wake_li` izvršava povratnu funkciju nakon završetka pozajmice.
