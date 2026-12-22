# hio_posix

Themeli i përbashkët POSIX i kohës së ekzekutimit të hio, i cili përmban aftësitë e zakonshme Unix të përbashkuara midis backend-ve Linux dhe macOS: ripërpjekje thirrjesh sisteme, adresa dhe opsione soketesh, soketa në domain Unix, thirrje sisteme të file-ve dhe hartim sinjalesh. Zbulimi i topologjisë, motori i sinjaleve, skanimi në masë i drejtorive, derivimi i proceseve dhe ndjekja e file-ve, të veçanta për Linux, ofrohen nga [hio_linux_sys](https://docs.rs/hio_linux_sys); pjesa e përcjeshme e hartimit të memorisë së përbashkët dhe enkodimit të mjedisit të nënprocesit qendrojnë këtu; puqi i file-ve bllokues dhe kontrata e përgjithshme e file-ve ofrohen nga [hio_fsblock](https://docs.rs/hio_fsblock).

Ciklet e gatishmërisë të dy backend-eve të sistemit nuk janë të njëjta, por thirrjet e nënshtrimit të sistemit janë pothuajse identike. Duke i vendur këto kod në një vend të vetëm, backend-et mbajnë vetëm mekanizmat e tyre të përfundimit, ndërsa dallimet e përshtatjes së bërthamës shprehen në mënyrë të qendërësuar nga degët e `cfg`.

## Karakteristika kryesore

- Kodim i vetëm i adresave të soketeve: `SockAddrBuf` mbështet njëkohësisht adresat me gjatësi fikse të Linux dhe prefiksin `sin_len` të Darwin; bind, connect, accept dhe kërkimet e emrave i përdorin të gjitha.
- Eliminimi i kopjeve të përsëritura të soketeve të domainit Unix: `SockAddrUn`, `bind_fd` dhe `reclaim_stale` trajtojnë në mënyrë të unifikuar shtigjet e skedarëve, hapësirën abstrakte emërtuese të Linux-it dhe zbulimin e soketeve të mbetura.
- Hartim i përbashkët i sinjaleve: konvertimi midis numrave të sinjaleve POSIX dhe `SignalKind` mbahet në një vend të vetëm. Trajtimi i `sigaction` të Linux, slotet e përshkruesve të zgjimës dhe regjistri në nivel procesi mbahej nga hio_linux_sys; `kqueue` e macOS ruaj mekanizmat e veta për instalim dhe kalim.
- Memori e përbashkët e përcjeshme: `PosixShm` njëeson hartimin e `MAP_SHARED`, validimin e gjatësisë së objekteve të rezervuara, inkorporimin dhe çlirimin e përshkruesve; mënyra e kriimit ofrohet ende nga çdo backend.
- Themeli i nënprocesit: `encode_env_pair` / `build_envp` përfundojnë enkodimin e mjedisit para fork ose `posix_spawn`; `proc_kill` dërgon në mënyrë të përbashkët sinjalet standarde.
- Regjistri i varkave të dobëta: `AuxList` përdor `WeakHookList` të [hio_slab](https://docs.rs/hio_slab) për të ruajtur varkat e dobëta; në çdo cikël, varkat e gjalla përditësohen në `Rc` dhe i dorëzohen palës thirrëse; funksionet e kthimit ekzekutohen pas përfundimit të huazimit dhe lejojnë cikle të rifutshme, ndërsa varkat e vdekura hiqen gjatë zbrazjes së njëpasnjëshme.

## Portat e veçorave

- Tiparet e zbrazëta parazgjedhëse: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, opsionet e soketeve si numra të plotë, `configure_fd`, `apply_sock_cfg`, `iov_dst`; në `net_ext` përfshihen mbajtja e lidhjes aktive, linger, transmetimi, TTL, multicast, `sock_fionread`, kufiri i grupit dhe ndihma për të dhënat ndihmëse.
- `tcp` (bashkë me aktivizimin e `net`): `connect_in_progress` / `take_sock_error` (të përbashkëta me `uds`)
- `udp` (bashkë me aktivizimin e `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux-i ofron gjithashtu `UdpAux`, `set_gro` dhe gjendjet `GSO_OFF` / `GSO_STUCK`
- `uds` (bashkë me aktivizimin e `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` e `uds_pass` (kufiri `MAX_PASS_FD` përkufizohet në kontratën `hio_trait`) dhe ndihma për kodimin, dekodimin dhe validimin e mesazheve kontrolluese `SCM_RIGHTS`; `extract_pass_fd_into` i shton drejtpërdrejt përshkruesit listës së palës thirrëse, pa pasur nevojë për një `Vec` të përkohshëm.
- `fs`: ndihma POSIX për hapjen, sinkronizimin, parashpërndarjen, sugjerimin, kyçjet e intervalit dhe lidhjet.
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Qëllimet jo-Unix nuk kompilon asnjë modul; crate-ja vazhdon të ndërtohet normalisht, duke lehtësuar kontrollin e fiseve në të gjithë hapësirën e punës.

## Vendosja e file-ve

- `src/lib.rs`: organizimi i moduleve dhe portat e veçorave.
- `src/err.rs`: capim gabimesh, ripërpjekje ndërprerjesh sinjalesh dhe ndërtim argumentesh të pavlefshme.
- `src/aux.rs`: regjistri i vegjave të ndihmës së përfundimit `AuxList` (në bazë `hio_slab::WeakHookList`) dhe rikuperimi i listave të zgjimës.
- `src/guard.rs`: ndhjesa përshkruesesh të papërpunuara `check_raw_fd` dhe `set_cloexec`.
- `src/net.rs`: adresat e soketeve, kërkimi i emrave, opsionet si numra të plotë, zbatimi i konfigurimit dhe ndarja në nivele e madhësive të dërgimit dhe marrjes.
- `src/net_ext.rs`: mbajtja e lidhjes aktive, linger, transmetimi, TTL, multicast, `sock_fionread`, kufiri i grupit dhe dekodimi i të dhënave ndihmëse.
- `src/udp.rs`: gjendjet e zbulimit GSO/GRO për datagramet e Linux-it, `UdpAux` dhe `set_gro`.
- `src/uds.rs`: adresa, hapje, lidhje dhe rikuperimi file-ve të mbetur për soketa në domain Unix.
- `src/uds_pass.rs`: transmetimi i përshkruesve me `SCM_RIGHTS`, tamponi kontrollues `CmsgPassBuf`, validimi dhe ndihma për kodimin dhe dekodimin e mesazheve kontrolluese.
- `src/fs.rs`: ndhjesa thirrjesh sisteme POSIX për file dhe drejtori.
- `src/signal.rs`: hartim midis numrave të sinjaleve POSIX dhe llojeve të sinjaleve, i përdorur nga backend-et dhe hio_linux_sys.
- `src/shm.rs`: hartim `MAP_SHARED` dhe inkorporim i përshkruesve të memorisë së përbashkët.
- `src/proc.rs`: enkodim i mjedisit të nënprocesit dhe dërgim sinjalesh.
- `src/tty.rs`: kërkimi i informacionit të terminalit dhe mbrojtja e modalitetit bruto.

## Përdorimi dhe ndërfaqja

Shembulli më poshtë kërkon aktivizimin e veçorisë `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Kodim i vetëm i adresave IPv4 dhe IPv6; bind, connect, accept përdorin të njëjtin bufer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Ripërpjekje kur thirrja e sistemit ndërprehet nga sinjal; gabimet e tjera kthehen siç janë.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Refuzon përshkruesit e mbyllur, duke shmangur dhënien e -1 te bërthama.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Adresa soketesh

`SockAddrBuf` mbështet njëkohësisht adresat me gjatësi fikse të Linux-it dhe parashtesën `sin_len` të Darwin-it; `from_addr`, `as_ptr`, `addr_len` dhe `to_addr` mbulojnë bind, connect, accept dhe kërkimin e emrit. Ruajtja e adresës inicializohet sipas nevojës: `from_addr` shkruan vetëm variantin aktiv, ndërsa `to_addr` lexon vetëm parashtesën e shkruar sipas gjatësisë; rruga e dërgimit nuk i fshin më pjesët e pasme të ruajtjes.

### Optimizimi i soketeve

Moduli `net` ofron funksionet bazë për kodimin e adresave dhe opsionet si numra të plotë; `net_ext` ndërton mbi to mbajtjen e lidhjes aktive, linger, transmetimin, TTL-në, multicast-in IPv4, `sock_fionread` dhe `sock_peer`. `apply_sock_cfg` zbaton `SockCfg` mbi përshkruesin, ndërsa `connect_in_progress` dhe `take_sock_error` trajtojnë krijimin asinkron të lidhjes; pas aktivizimit të `udp`, shtohen `set_sock_tos` / `set_sock_ttl`, të cilat shkruajnë fushat IPv4 ose IPv6 sipas familjes së adresës.

### Shkarkimi i datagramave

`UdpAux` mban në keshë gjendjen e zbulimit `UDP_SEGMENT` për çdo soket datagrami Linux: `GSO_OFF` tregon se bërthama e ka refuzuar ose e ka çaktivizuar, ndërsa `GSO_STUCK` tregon se rivendosja neutrale dështoi dhe bërthama do t'i ndajë të dhënat sipas gjatësisë së provës; të dyja gjendjet konsiderohen të çaktivizuara, ndërsa `gso_max_seg` kthen përkatësisht 1 dhe `GSO_PROBE_SEG`. `set_gro` aktivizon ose çaktivizon bashkimin në anën e marrjes; kur bërthama nuk e zbaton këtë opsion, sjellja e mëparshme ruhet.

### Ripërpjekje thirrjesh sisteme

`retry_eintr` ekzekuton përsëri kapjen kur kthehet `EINTR`; `retry_eintr_size` trajton thirrjet e sistemit që kthejnë `isize`; gabimet e tjera kthehen menjëherë si `IoError`; `interrupted` dhe `would_block` përdoren për të dalluar ripërpjekjen nga gatishmëria.

### Ndhjesa përshkruesesh

`check_raw_fd` refuzon përshkruesit e mbyllur para dorëzimit te bërthama; `set_cloexec` e shënon përshkruesin si lëshohet-nga-mbyllja.

### Transmetimi i përshkruesve

Moduli `uds_pass` mbështjell transmetimin e përshkruesve me `SCM_RIGHTS`: `CmsgPassBuf` ofron një tampon kontrollues të rreshtuar sipas fjalës, me një kufi prej `MAX_PASS_FD` përshkruesish për çdo mesazh, sipas kontratës. `validate_send_pass` dhe `validate_recv_pass` verifikojnë para thirrjes së sistemit gjatësinë e ngarkesës, listën e dorezave dhe kapacitetin e marrjes; `fill_pass_cmsg` shkruan mesazhin `SCM_RIGHTS` në `CmsgPassBuf` pa bërë një kontroll të dytë të kufijve; `extract_pass_fd_li` nxjerr përshkruesit dhe, në platformat jashtë Linux-it, u vendos atyre `FD_CLOEXEC`. Në rast të prerjes me `MSG_CTRUNC` ose anulimit asinkron (`close_pass_fd_li`), përshkruesit e instaluar mbyllen me hapësirë O(1) dhe pa alokim në grumbull.

### Regjistri i vegjave të dobëta

`AuxList` përdor `Weak<dyn AuxDrain>` për të regjistruar kllape zbrazjeje; `register` i shton ato, `take_live` i përditëson kllapat aktive, `give_back` i kthen ato, `reclaim_idle` heq elementet e vdekura sipas kapacitetit, `has_idle_capacity` i mundëson ciklit të ngjarjeve të përcaktojë nëse nevojitet zbrazja, ndërsa `wake_li` ekzekuton funksionin e kthimit pasi huazimi përfundon.
