# hio_posix

Baza POSIX comună a runtime-ului hio, care adăpostește capabilitățile Unix obișnuite partajate de backend-urile Linux și macOS: reîncercarea apelurilor de sistem, adresele și opțiunile de socket, socket-urile de domeniu Unix, apelurile de sistem de fișiere și maparea semnalelor. Explorarea topologică specifică Linux, motorul de semnale, scanarea pe lot a directorilor, generarea de procese și monitorizarea fișierelor sunt oferite de [hio_linux_sys](https://docs.rs/hio_linux_sys); porțiunile portabile ale mapării memoriei partajate și a codării mediului de subproces rămân aici; piscina de fișiere blocante și contractul general de fișiere sunt oferite de [hio_fsblock](https://docs.rs/hio_fsblock).

Ciclurile de pregătire ale celor două backend-uri de sistem sunt diferite, dar apelurile de sistem de bază sunt aproape identice. Păstrând aceste coduri într-un singur loc, backend-urile își păstrează doar propriile mecanisme de finalizare, iar diferențele de adaptare la nucleu sunt exprimate centralizat prin ramurile `cfg`.

## Caracteristici principale

- Codificare unică a adreselor de socket: `SockAddrBuf` suportă atât adresele de lungime fixă Linux, cât și prefixul `sin_len` Darwin, fiind partajată de bind, connect, accept și consultarea numelui.
- Eliminarea duplicatelor de socket-uri de domeniu Unix: `SockAddrUn`, `bind_fd` și `reclaim_stale` gestionează în mod unificat căile de fișiere, spațiul de nume abstract Linux și detectarea socket-urilor reziduale.
- Mapare unificată de semnale: conversia dintre numerele de semnale POSIX și `SignalKind` este menținută într-un singur loc. Procesorul `sigaction` Linux, sloturile de descriptor de trezire și registrul la nivel de proces sunt purtate de hio_linux_sys; `kqueue` macOS-ului își păstrează propriul mecanism de instalare și livrare.
- Memorie partajată portabilă: `PosixShm` unifică maparea `MAP_SHARED`, validarea lungiei obiectului de sprijin, adoptarea și eliberarea descriptorilor; metoda de creare este încă oferită de fiecare backend.
- Bază pentru subproces: `encode_env_pair` / `build_envp` finalizează codarea mediului înainte de fork sau `posix_spawn`, iar `proc_kill` livrează uniform semnalele standard.
- Registrul de hook-uri slabe: `AuxList` folosește `WeakHookList` din [hio_slab](https://docs.rs/hio_slab) pentru a stoca hook-urile slabe; la fiecare rundă, hook-urile active sunt promovate la `Rc` și predate apelantului; callback-urile se execută după expirarea împrumutului, buclele sunt reentrante, iar hook-urile moarte sunt eliminate odată cu vidarea.

## Porți de funcții

- Caracteristici goale implicite: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, opțiuni de socket de tip întreg, `configure_fd`, `apply_sock_cfg`, `iov_dst`; în `net_ext`: keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, limită de lot și funcții auxiliare pentru date auxiliare.
- `tcp` (activează și `net`): `connect_in_progress` / `take_sock_error` (partajat cu `uds`)
- `udp` (activează și `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; pe Linux există, de asemenea, `UdpAux`, `set_gro` și stările `GSO_OFF` / `GSO_STUCK`
- `uds` (activează și `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` din `uds_pass` (limita `MAX_PASS_FD` este definită în contractul `hio_trait`) și funcții auxiliare pentru codarea/decodarea și validarea mesajelor de control `SCM_RIGHTS`; `extract_pass_fd_into` adaugă direct descriptorii în lista apelantului, fără a necesita un `Vec` temporar.
- `fs`: funcții auxiliare POSIX pentru deschidere/sincronizare/prealocare/sugestie/blocare pe interval/link.
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Țintele non-Unix nu compilează niciun modul; crate-ul se poate construi în continuare normal, facilitând verificarea pe felii a întregului workspace.

## Structura fișierelor

- `src/lib.rs`: organizarea modulilor și porțile de funcții.
- `src/err.rs`: capturarea erorilor, reîncercarea la întrerupere prin semnal și construirea argumentelor nevalide.
- `src/aux.rs`: registrul de hook-uri de finalizare auxiliare `AuxList` (suportat de `hio_slab::WeakHookList`) și recuperarea listei de trezire.
- `src/guard.rs`: helper pentru descriptori brute `check_raw_fd` și `set_cloexec`.
- `src/net.rs`: adrese de socket, interogări de nume, opțiuni de tip întreg, aplicarea configurației și ierarhizarea dimensiunilor de trimitere/recepție.
- `src/net_ext.rs`: keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, limită de lot și decodarea datelor auxiliare.
- `src/udp.rs`: starea de detectare GSO/GRO a datagramelor Linux, `UdpAux` și `set_gro`.
- `src/uds.rs`: adresa de socket de domeniu Unix, deschidere, legare și recuperarea fișierelor reziduale.
- `src/uds_pass.rs`: transferul de descriptori `SCM_RIGHTS`, buffer-ul de control `CmsgPassBuf`, validarea și funcții auxiliare pentru codarea/decodarea mesajelor de control.
- `src/fs.rs`: helper pentru apeluri de sistem POSIX pe fișiere și directoare.
- `src/signal.rs`: maparea dintre numerele de semnale POSIX și specia semnalului, partajată de fiecare backend și hio_linux_sys.
- `src/shm.rs`: maparea `MAP_SHARED` și adoptarea descriptorilor de memorie partajată.
- `src/proc.rs`: codarea mediului de subproces și livrarea semnalelor.
- `src/tty.rs`: interogarea informațiilor despre terminal și garda pentru modul raw.

## Utilizare și interfață

Următorul exemplu necesită activarea funcției `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Codificare unică a adreselor IPv4 și IPv6; bind, connect, accept partajând același buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Reîncercare când apelul de sistem este întrerupt de un semnal; celelalte erori se returnează neschimbate.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Refuză descriptorii deja închisi, evitând transmiterea lui -1 către nucleu.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Adrese de socket

`SockAddrBuf` suportă atât adresele de lungime fixă din Linux, cât și prefixul `sin_len` din Darwin; `from_addr`, `as_ptr`, `addr_len` și `to_addr` acoperă bind, connect, accept și interogările de nume. Stocarea adresei se inițializează la cerere: `from_addr` scrie doar varianta activă, `to_addr` citește doar prefixul deja scris în funcție de lungime, iar calea de trimitere nu mai golește coada stocării.

### Optimizarea socket-urilor

Modulul `net` oferă funcții de bază pentru codarea adreselor și opțiunile de tip întreg; `net_ext` implementează pe această bază keep-alive, linger, broadcast, TTL, multicast IPv4, `sock_fionread` și `sock_peer`. `apply_sock_cfg` aplică `SockCfg` pe descriptor, iar `connect_in_progress` și `take_sock_error` gestionează stabilerea asincronă a conexiunii; după activarea `udp`, se adaugă `set_sock_tos` / `set_sock_ttl`, care scriu câmpuri IPv4 sau IPv6 în funcție de familia de adrese.

### Descărcarea datagramelor

`UdpAux` stochează în cache starea de detectare `UDP_SEGMENT` pentru fiecare socket de tip datagramă Linux: `GSO_OFF` înseamnă că nucleul a refuzat sau a dezactivat funcționalitatea, iar `GSO_STUCK` înseamnă că resetarea neutră a eșuat și nucleul va fragmenta de acum înainte în funcție de lungimea segmentului detectat; ambele stări sunt considerate dezactivate, iar `gso_max_seg` returnează respectiv 1 și `GSO_PROBE_SEG`. `set_gro` activează/dezactivează combinarea pe partea de recepție; dacă nucleul nu implementează această opțiune, se păstrează comportamentul original.

### Reîncercarea apelurilor de sistem

`retry_eintr` reexecutează închisoarea la returnarea `EINTR`; `retry_eintr_size` tratează apelurile de sistem care returnează `isize`; celelalte erori sunt returnate imediat ca `IoError`, iar `interrupted` și `would_block` distingu reîncercarea de stare de pregătire.

### Helper pentru descriptori

`check_raw_fd` refuză descriptorii deja închisi înainte de a-i preda nucleului; `set_cloexec` marchează descriptorul ca închis-la-execuție.

### Transferul de descriptori

Modulul `uds_pass` încapsulează transferul de descriptori `SCM_RIGHTS`: `CmsgPassBuf` oferă un buffer de control aliniat pe cuvânt, fiecare mesaj putând transporta cel mult `MAX_PASS_FD` descriptori conform contractului. `validate_send_pass` și `validate_recv_pass` verifică, înainte de apelul de sistem, lungimea payload-ului, lista de handle-uri și capacitatea de recepție; `fill_pass_cmsg` scrie mesajul `SCM_RIGHTS` în `CmsgPassBuf`, fără o a doua verificare a limitelor; `extract_pass_fd_li` extrage descriptorii și, pe platformele non-Linux, setează `FD_CLOEXEC`; în caz de truncare `MSG_CTRUNC` sau anulare asincronă (`close_pass_fd_li`), închide descriptorii instalați în spațiu O(1) și fără alocare pe heap.

### Registrul de hook-uri slabe

`AuxList` înregistrează funcții de golire folosind `Weak<dyn AuxDrain>`; `register` le adaugă, `take_live` actualizează funcțiile active, `give_back` le returnează, `reclaim_idle` elimină elementele inactive în funcție de capacitate, `has_idle_capacity` permite buclei de evenimente să determine dacă este necesară golirea, iar `wake_li` execută funcția de callback după încheierea împrumutului.
