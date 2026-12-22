# hio_reactor

Motor de socquets compartit pels backends de tipus ready de hio, reutilitzat a través de `epoll` de Linux i `kqueue` de macOS: memòria cau de ready per nucli, taula de ready generacional, totes les operacions de flux / datagrama / domini Unix, i els ganxos de devolució del pool de búfers gestionats.

La espera de ready, el reintent d'`EAGAIN`, el descodificat massiu de metadades i la lògica de prestament de búfers dels dos backends són idèntics; les diferències només radiquen en les crides de registre i en poques constants de política. Amb el motor centralitzat en un sol lloc, els backends només mantenen el bucle d'esdeveniments, els tipus de manipuladors públics i les crides de sistema de la plataforma.

## Característiques principals

- Memòria cau de ready per nucli: cada socquet disposa d'uns bits de ready i un despertador en memòria cau propis; la via calenta llegeix directament el manipulador, sense sol·licitar el driver ni consultar taules; el bucle només conserva eslots febles per restaurar els esdeveniments del nucli a manipuladors.
- Taula de ready generacional segmentada: els eslots s'assignen per segments de `READY_PER_SEG`, la generació s'incrementa i fa wrap-around per evitar que esdeveniments antics col·isionin amb eslots reutilitzats; els segments buits de la cua es tallen en el cicle de recollida, els segments buits intermedis es reutilitzen in situ, i el bucle actiu no es desperta pel temporitzador de recollida.
- Inserció monomòrfica estàtica: `ReactorHost` només descriu el registre, la disposició de ready d'escriptura, els ganxos de recollida i les polítiques de plataforma; els tipus compartits com `Sock<H>`, `SockReadyTable` es monomorfitzen en temps de compilació per a cada backend, sense dispatch dinàmic.
- Implementació de protocol unificada: flux, datagrama, domini Unix, opcions d'extensió i la passada de descriptors `SCM_RIGHTS` s'escriuen només una vegada; els backends només han de fer referència als macros `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!`, i la transferència del contracte es genera en temps de compilació.
- Diferències de plataforma cohesionades: el ready d'escriptura a demanda de Linux, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC`, i els filtres dobles permanents de Darwin, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` es converteixen tots en constants de `ReactorHost` i ganxos de `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; `SendFileHost` només declara el límit per crida i una crida de nucli.
- Els búfers gestionats romàn al nucli propietari: el pool de búfers només registra un ganxo de recollida feble (`hio_slab::WeakHookList`), els blocs reals encara els posseeix el pool i es recullen al nucli que els va crear; les connexions inactives no ocupen búfer de lectura.
- Datagrama connectat: `udp_send_connected` / `try_send_connected` ometen l'adreça de destí i van directament per `send`, evitant `EISCONN` en socquets connectats.
- Memòria cau del contrapart: l'adopció i `udp_connect` registren el contrapart del socquet de datagrama connectat; a l'enviar s'usa per validar l'adreça de destí, sense cridar `getpeername` cada vegada; en fallar la connexió es rellegeix del nucli, i la memòria cau només reflecteix l'estat real.
- Ajust de datagrames centralitzat: `SockReady` desa l'estat de detecció GSO de `UdpAux` de Linux; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` i `dont_frag_ok` es transmeten a `hio_posix::udp` i `hio_posix::net`, de manera que els dos backends obtenen conclusions coherents per al mateix socquet.
- Via ràpida de lectura especulativa: la rebuda gestionada, quan la ready de lectura del nucli en memòria cau encara és vàlida, intenta llegir abans de bloquejar-se; les dades que omplen la finestra sencera no calen esperar el proper esdeveniment del nucli; els canvis d'interès rebutjats encara s'informen com a error primer.

## Control de funcionalitats

- Per defecte, buit: `ReactorInner` (estat buit quan no hi ha la part de xarxa)
- `net` (activa automàticament `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`): `ReactorHost`, `Sock`, `UnboundSock`, taula de ready, enviament i rebuda en flux i opcions d'extensió
- `tcp` (activa automàticament `net`, `hio_posix/tcp`, `hio_posix/fs`): vinculació / escuta / connexió TCP, rebuda gestionada, enviament i rebuda dispersos, `StreamVecHost` i l'estructura bàsica d'enviament de fitxers `send_file_range`
- `udp` (activa automàticament `net`, `hio_posix/udp`): enviament i rebuda de datagrames, finestra massiva, ECN, GSO (Linux; a macOS és una operació buida equivalent), `UdpBatchHost`
- `uds` (activa automàticament `net`, `hio_posix/uds`): vinculació / connexió / escuta de domini Unix i passada de descriptors `SCM_RIGHTS`

Als objectius no Unix no es compila cap mòdul, però el crate es pot construir correctament, cosa que facilita la verificació per fragments de tot el workspace.

## Disposició de fitxers

- `src/lib.rs`: organització de mòduls i control per plataforma.
- `src/host.rs`: contracte de `ReactorHost` i estat compartit de `ReactorInner`.
- `src/ready.rs`: memòria cau de `SockReady` (incloent-hi l'estat de detecció GSO de Linux i la memòria cau del contrapart de datagrames), descodificació de `ReadyEvent` i taula generacional de `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, obertura / acollida / tancament de socquets, espera de ready i pool de búfers gestionats, accés a la memòria cau del contrapart.
- `src/op.rs`: bucle de reintent de ready compartit per totes les operacions de socquet (bits de ready → crida de sistema → reintent d'`EINTR` / bloqueig per `EAGAIN`).
- `src/send_file.rs`: ganxos de `SendFileHost` i `send_file_range`; la validació de l'interval de fitxer, el retrocés del bit d'escriptura, l'acumulació de transferències curtes, la detecció de final de fitxer i la classificació d'errors es recullen tots en aquest lloc.
- `src/tcp.rs`: operacions de flux i ganxos d'enviament dispers de `StreamVecHost`.
- `src/udp.rs`: taules massives de datagrames, descodificació d'ECN, finestra GSO, enviament connectat i ganxos de `UdpBatchHost`.
- `src/uds.rs`: operacions de flux de domini Unix.
- `src/net_ext.rs`: opcions d'extensió de socquet, espiada no consumidora i datagrames dispersos.
- `src/uds_pass.rs`: passada de descriptors `SCM_RIGHTS`.
- `tests/unit/ready.rs`: proves unitàries de la memòria cau de ready i la taula d'eslots generacionals; `tests/ready.rs`, `tests/udp.rs` i `tests/tcp_vec.rs` cobreixen les vies públiques.

## Ús i interfície

Els següents exemples requereixen activar la funcionalitat `net`:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Obre un socket encara no assignat a cap bucle; pot migrar entre fils cap a un nucli objectiu per ser adoptat.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Mans de socket

`UnboundSock` representa un descriptor encara no registrat, es pot moure entre fils; `sock_adopt` l'adapta al nucli objectiu, `sock_from_std_tcp` i `sock_from_std_udp` assumeixen els mans de la biblioteca estàndard. `Sock<H>` només pertany a un nucli, `ready` retorna la memòria cau de llestesa pròpia, `belongs_to` verifica la pertenència.

### Taula de llestesa

`SockReadyTable` emmagazema els mans en comutacions segmentades i codis, `ReadyKey` codifica les claus d'esdeveniments del nucli; `SockReady` cau les senyals de llestesa de lectura/escriptura, EOF i bits d'error, el camí càlid llegeix directament el man i no pren a préstec el controlador.

### Enviament de fitxers

Cal activar el tret `tcp`. `send_file_range` envia un interval de fitxer cap a un socket en flux, una crida al nucli per bloc, la càrrega útil no passa per l'espai d'usuari:

- La verificació de pertenència i tancament del man és anterior a qualsevol espera: si el man no pertany a aquest bucle o el descriptor ja està tancat, es retorna un error directament.
- Només accepta sockets en flux; els mans de datagrames retornen `InvalidInput`.
- Una longitud nul·la retorna `Ok(0)` abans del tall: `sendfile` interpreta la longitud nul·la com a enviament fins al final del fitxer, no es pot delegar al nucli, per tant, fins i tot quan l'offset és fora de límits però la longitud és zero, no es retorna cap error.
- La longitud es talla segons l'interval representable restant de l'offset signat del nucli; si l'offset supera aquest rang, es retorna error; si després del tall és zero, també es retorna `Ok(0)`.
- Cada tornada primer consulta el bit d'escriptura a la memòria cau; només espera la llestesa d'escriptura si no està llest; un despertar fals no es converteix en una crida al nucli condemnada a fallar.
- Cada bloc compta des de `off + enviat`, la longitud no supera `SendFileHost::TRANSFER_MAX`; després d'esperar cada tornada, el descriptor objectiu es resol de nou, un man tancat no passa un descriptor antic al nucli.
- Primer s'acumula la quantitat avançada en aquest pas i després es verifica el final del fitxer: si la crida té èxit però no avança, es finalitza amb la quantitat ja enviada.
- `EINTR` es reintenta directament; `WouldBlock` neteja el bit d'escriptura i s'atura fins al següent torn; la resta d'errors es rellançen cap amunt.
- El darrere només ofereix `SendFileHost::TRANSFER_MAX` i `send_file_step`: el primer és el límit per bloc, el segon retorna el resultat de la crida al nucli i els bytes avançats, les interrupcions per senyal també s'informen tal qual, i la classificació la fa uniformament l'esquelet.

### Connexió del darrere

`ReactorHost` només descriu el registre, el desplegament de llestesa d'escriptura, els ganxos de recollida i les estratègies de plataforma; `ReactorInner` conserva l'estat compartit i els ganxos febles de recollida. Quan cada darrere implementa `ReactorHost`, les operacions de flux, datagrames i domini Unix es generen per monomorfisme en aquest crate.

`tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` generen les implementacions de reenviament de `*Driver`; el darrere només conserva els mans públics, les crides de sistema de la plataforma i uns quants ganxos; l'ajust del descriptor en l'adopció és a càrrec de `ReactorHost::tune_adopted`, per defecte no es fa cap canvi. El contracte del domini Unix i del sistema de fitxers el generen `uds_driver_impl!` i `hio_fsblock::fs_driver_impl!`.
