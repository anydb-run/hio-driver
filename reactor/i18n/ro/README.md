# hio_reactor

Motorul de socket partajat de backend-urile ready din hio, bazat pe `epoll` (Linux) și `kqueue` (macOS): cache de ready pe un singur nucleu, tabel generațional de ready, toate operațiile pentru flux / datagramă / domeniul Unix, precum și hook-urile de returnare ale pool-ului de buffere gestate.

Logica de așteptare ready, reîncercarea la `EAGAIN`, decodarea metadata-urilor în lot și împrumutul de buffere este identică pentru ambele backend-uri; diferențele se limitează la apelurile de înregistrare și la câteva constante de politică. Cu motorul centralizat într-un singur loc, backend-urile păstrează doar bucla de evenimente, tipurile de handle-uri publice și apelurile de sistem ale platformei.

## Caracteristici esențiale

- Cache de ready pe un singur nucleu: fiecare socket are propriile bituri de ready și wake-up în cache; pe calea caldă se citește direct handle-ul, fără a apela la driver și fără a consulta tabelul; bucla păstrează doar sloturi slabe pentru a transforma evenimentele de kernel în handle-uri.
- Tabel generațional de ready segmentat: sloturile sunt alocate pe segmente de `READY_PER_SEG`, generația crește și wrap-uiește, astfel încât evenimentele vechi nu lovesc sloturile reutilizate; segmentele libere de la coadă se trunchiază în tura de reclaim, segmentele goale din mijloc se reutilizează pe loc, iar bucla activă nu este trezită de timer-ul de reclaim.
- Instantiere statică monomorfă: `ReactorHost` descrie doar înregistrarea, armarea ready la scriere, hook-urile de reclaim și politica platformei; tipurile partajate precum `Sock<H>`, `SockReadyTable` sunt monomorfizate la compilare pentru fiecare backend, fără dispatch dinamic.
- Implementare unificată a protocolului: flux, datagramă, domeniul Unix, opțiuni extinse și transferul de descriptori prin `SCM_RIGHTS` se scriu o singură dată; backend-urile doar referă macro-urile `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!`, iar contractele de forwardare se generează la compilare.
- Diferențele de platformă sunt concentrate: ready la scriere la cerere pe Linux, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC`, precum și filtrele duble rezidente pe Darwin, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` – toate converg în constantele `ReactorHost` și hook-urile `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; `SendFileHost` declară doar limita per apel și un singur apel de kernel.
- Bufferele gestate rămân pe nucleul proprietar: pool-ul de buffere înregistrează doar hook-uri slabe de reclaim (`hio_slab::WeakHookList`), blocurile propriu-zise aparțin în continuare pool-ului și sunt reclaim-uite pe nucleul care le-a creat; conexiunile inerte nu ocupă buffere de citire.
- Datagramă conectată: `udp_send_connected` / `try_send_connected` omite adresa destinației și merge direct prin `send`, evitând `EISCONN` pe socket-urile conectate.
- Cache de peer: adoptarea și `udp_connect` înregistrează peer-ul socket-ului de datagramă conectat; la trimitere se folosește pentru a valida adresa destinației, eliminând necesitatea apelului repetat `getpeername`; la eșecul conexiunii se re-cite din kernel, iar cache-ul reflectă doar starea reală.
- Tuning-ul datagramelor centralizat: `SockReady` păstrează starea de sondare GSO pentru `UdpAux` de Linux; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` și `dont_frag_ok` sunt delegate la `hio_posix::udp` și `hio_posix::net`, astfel încât ambele backend-uri obțin concluzii identice pentru același socket.
- Cale rapidă de citire speculativă: recepția gestată încearcă citirea înainte de a stoca atâta timp cât ready-ul de citire de kernel din cache este încă valid; datele rămase după umplerea ferestrei complete nu necesită așteptarea unui eveniment de kernel ulterior; modificările de interes respinse raportează totuși eroarea mai întâi.

## Gode de funcții

- Implicit gol: `ReactorInner` (stare goală atunci când nu include partea de rețea)
- `net` (activează concomitent `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`): `ReactorHost`, `Sock`, `UnboundSock`, tabel de ready, I/O în flux și opțiuni extinse
- `tcp` (activează concomitent `net`, `hio_posix/tcp`, `hio_posix/fs`): bind/listen/connect TCP, recepție gestată, I/O în lot, `StreamVecHost` și scheletul de trimitere de fișiere `send_file_range`
- `udp` (activează concomitent `net`, `hio_posix/udp`): I/O datagramă, fereastră în lot, ECN, GSO (Linux; pe macOS echivalent operație nulă), `UdpBatchHost`
- `uds` (activează concomitent `net`, `hio_posix/uds`): bind/connect/listen pe domeniul Unix și transfer de descriptori prin `SCM_RIGHTS`

Pe țintele non-Unix nu se compilează nicio modulă, iar crate-ul se construiește normal, facilitând verificarea de tip pe toată spațiul de lucru.

## Așezare fișiere

- `src/lib.rs`: organizarea modulelor și godele de platformă.
- `src/host.rs`: contractul `ReactorHost` și starea partajată `ReactorInner`.
- `src/ready.rs`: cache-ul `SockReady` (inclusiv starea de sondare GSO pe Linux și cache de peer pentru datagramă), decodarea `ReadyEvent` și tabelul generațional `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, deschidere/adoptare/închidere socket, așteptare ready și pool de buffere gestate, accesul la cache de peer.
- `src/op.rs`: bucla de reîncercare ready partajată de toate operațiile de socket (bit de ready → apel de sistem → reîncercare la `EINTR` / stocare la `EAGAIN`).
- `src/send_file.rs`: hook-urile `SendFileHost` și `send_file_range`; validarea intervalului de fișier, retrocedarea bitului de scriere, acumularea transferului scurt, detectarea sfârșitului de fișier și clasificarea erorilor sunt centralizate aici.
- `src/tcp.rs`: operații de flux și hook-ul `StreamVecHost` de trimitere în lot.
- `src/udp.rs`: tabel de datagramă în lot, decodare ECN, fereastră GSO, trimitere conectată și hook-urile `UdpBatchHost`.
- `src/uds.rs`: operații de flux pe domeniul Unix.
- `src/net_ext.rs`: opțiuni extinse de socket, privire neconsumantă și datagramă în lot.
- `src/uds_pass.rs`: transfer de descriptori prin `SCM_RIGHTS`.
- `tests/unit/ready.rs`: teste unitare pentru cache de ready și tabel generațional de sloturi; `tests/ready.rs`, `tests/udp.rs` și `tests/tcp_vec.rs` acoperă căile publice.

## Utilizare și interfață

Exemplele de mai jos necesită funcția `net`:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Deschide un socket care nu este încă atribuit unui ciclu; poate fi mutat între fire de execuție către nucleul țintă, apoi adoptat.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Handle-uri de socket

`UnboundSock` reprezintă un descriptor neregistrat, care poate fi mutat între fire de execuție; `sock_adopt` îl adoptă pe nucleul țintă, iar `sock_from_std_tcp` și `sock_from_std_udp` preiau handle-urile din biblioteca standard. `Sock<H>` aparține unui singur nucleu; `ready` returnează bufferul propriu de gata, iar `belongs_to` verifică apartenența.

### Tabel de gata

`SockReadyTable` stochează handle-urile folosind sloturi segmentate și coduri; `ReadyKey` codifică cheile evenimentelor din nucleu; `SockReady` cachează biții de gata pentru citire/scriere, EOF și erori, permițând citirea directă a handle-ului pe calea fierbinte, fără a împrumuta driverul.

### Trimiterea de fișiere

Necesită activarea funcționalității `tcp`. `send_file_range` trimite un interval de fișier către un socket de tip stream, cu o singură apelare de nucleu pe bloc, fără ca payload-ul să treacă prin spațiul utilizatorului:

- Verificarea apartenenței handle-ului și a închiderii se face înainte de orice așteptare: dacă handle-ul nu aparține acestui ciclu sau descriptorul a fost deja închis, se returnează direct o eroare.
- Se acceptă doar socket-uri de tip stream; handle-urile de tip datagramă returnează `InvalidInput`.
- O lungime zero returnează `Ok(0)` înainte de capturare: `sendfile` interpretează lungimea zero ca o trimitere până la sfârșitul fișierului, deci nu poate fi predată nucleului; prin urmare, niciun offset depășit cu lungime zero nu generează eroare.
- Lungimea este limitată la intervalul reprezentabil rămas pentru offset-ul cu semn al nucleului; dacă offset-ul depășește acest interval, se returnează o eroare, iar dacă, după limitare, lungimea este zero, se returnează tot `Ok(0)`.
- Fiecare rundă verifică mai întâi bitul de scriere din cache; așteaptă gata pentru scriere doar dacă nu este gata, astfel încât trezirile false să nu ducă la o apelare de nucleu sortită eșecului.
- Fiecare bloc se calculează pornind de la `off + trimis`, cu o lungime care nu depășește `SendFileHost::TRANSFER_MAX`; după fiecare așteptare, descriptorul țintă este reanalizat, iar handle-urile închise nu vor preda descriptorul vechi nucleului.
- Se acumulează mai întâi avansul din această etapă și apoi se verifică sfârșitul fișierului: dacă apelarea reușește, dar nu există avans, se finalizează pe baza cantității deja trimise.
- `EINTR` se reîncearcă direct; `WouldBlock` șterge bitul de scriere și se oprește până la runda următoare; celelalte erori sunt propagate.
- Backend-ul oferă doar `SendFileHost::TRANSFER_MAX` și `send_file_step`: primul reprezintă limita maximă pe un bloc, iar al doilea returnează rezultatul apelării de nucleu și numărul de octeți avansați; întreruperile prin semnal sunt raportate intact, clasificarea fiind realizată în întregime de către schelet.

### Integrarea backend-ului

`ReactorHost` descrie doar înregistrarea, configurarea gata pentru scriere, hook-urile de reciclare și politicile de platformă; `ReactorInner` stochează starea partajată și hook-urile slabe de reciclare. După ce fiecare backend implementează `ReactorHost`, operațiunile pe fluxuri, datagrame și domenii Unix sunt generate într-o manieră singleton de către acest crate.

`tcp_driver_impl!`, `udp_driver_impl!` și `net_driver_impl!` generează implementările de forwarding pentru `*Driver`; backend-ul păstrează doar handle-urile publice, apelurile de sistem ale platformei și câteva hook-uri; optimizarea descriptorului la adoptare este asigurată de `ReactorHost::tune_adopted`, care, în mod implicit, nu face nicio modificare. Contractele pentru domeniile Unix și sistemele de fișiere sunt generate de `uds_driver_impl!` și `hio_fsblock::fs_driver_impl!`.
