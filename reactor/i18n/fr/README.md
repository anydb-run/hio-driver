# hio_reactor

Moteur de sockets partagé par les backends de type readiness de hio, réutilisant `epoll` sur Linux et `kqueue` sur macOS : cache de readiness par cœur, table de readiness générative, l'ensemble des opérations de flux / datagrammes / Unix domain, ainsi que les hooks de restitution du pool de tampons géré.

L'attente de readiness, la reprise sur `EAGAIN`, le décodage par lots des métadonnées et la logique d'emprunt de tampons sont identiques pour les deux backends ; les différences se limitent aux appels d'enregistrement et à quelques constantes de politique. Une fois le moteur centralisé, les backends ne conservent que la boucle d'événements, les types de poignées publiques et les appels système de la plateforme.

## Caractéristiques principales

- Cache de readiness par cœur : chaque socket possède un cache dédié de bits de readiness et d'un wake-up ; le chemin chaud lit directement la poignée, sans emprunt au pilote ni consultation de table ; la boucle ne conserve que des emplacements faibles pour reconstituer la poignée à partir d'un événement noyau.
- Table de readiness générative segmentée : les emplacements sont alloués par segments de `READY_PER_SEG`, les générations s'incrémentent avec retour à zéro pour éviter qu'un événement obsolète ne tombe sur un emplacement réutilisé ; les segments vides en fin de table sont tronqués à chaque cycle de réclamation, les segments vides en milieu de table sont réutilisés in situ, et une boucle active n'est jamais réveillée par le minuteur de réclamation.
- Monomorphisation statique : `ReactorHost` décrit uniquement l'enregistrement, l'armement de la readiness en écriture, les hooks de réclamation et la politique plateforme ; les types partagés tels que `Sock<H>`, `SockReadyTable` sont monomorphisés à la compilation pour chaque backend, sans dispatch dynamique.
- Implémentation unifiée des protocoles : flux, datagrammes, Unix domain, options étendues et transmission de descripteurs via `SCM_RIGHTS` sont écrits une seule fois ; les backends n'ont qu'à référencer les macros `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!`, le renvoi de contrat étant généré à la compilation.
- Cohésion des différences de plateforme : la readiness en écriture à la demande, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC` sur Linux, et les doubles filtres résidents, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` sur Darwin convergent tous vers les constantes de `ReactorHost` et les hooks `UdpBatchHost` / `StreamVecHost` / `SendFileHost` ; `SendFileHost` ne déclare que la limite par appel et un appel noyau unique.
- Les tampons gérés restent sur le cœur qui les possède : le pool ne registre que des hooks de réclamation faibles (`hio_slab::WeakHookList`) ; les blocs réels demeurent la propriété du pool et sont réclamés sur le cœur qui les a créés ; une connexion inerte n'occupe aucun tampon de lecture.
- Datagrammes connectés : `udp_send_connected` / `try_send_connected` omettent l'adresse de destination et passent directement par `send`, évitant `EISCONN` sur un socket déjà connecté.
- Cache de l'extrémité distante : l'adoption et `udp_connect` enregistrent l'extrémité du socket datagramme connecté ; lors de l'envoi, elle sert à vérifier l'adresse de destination sans appeler `getpeername` à chaque fois ; en cas d'échec de connexion, le noyau est relu et le cache ne reflète que l'état réel.
- Référencement de l'optimisation des datagrammes : `SockReady` conserve l'état de la détection GSO de `UdpAux` sur Linux ; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` et `dont_frag_ok` sont délégués à `hio_posix::udp` et `hio_posix::net`, les deux backends aboutissant à la même conclusion pour un même socket.
- Chemin rapide de lecture spéculative : lors de la réception gérée, tant que la readiness en lecture noyau en cache est encore valide, une lecture spéculative est tentée avant le parking ; les données restantes après un remplissage complet de la fenêtre n'attendent pas le prochain événement noyau ; un changement d'intérêt refusé signale d'abord l'erreur.

## Gating par fonctionnalités

- Vide par défaut : `ReactorInner` (état vide lorsque la partie réseau est absente)
- `net` (active également `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`) : `ReactorHost`, `Sock`, `UnboundSock`, table de readiness, lecture/écriture en flux et options étendues
- `tcp` (active également `net`, `hio_posix/tcp`, `hio_posix/fs`) : bind/listen/connect TCP, réception gérée, I/O scatter-gather, `StreamVecHost` et squelette d'envoi de fichier `send_file_range`
- `udp` (active également `net`, `hio_posix/udp`) : envoi/réception de datagrammes, fenêtre par lots, ECN, GSO (Linux ; opération équivalente à un no-op sur macOS), `UdpBatchHost`
- `uds` (active également `net`, `hio_posix/uds`) : bind/connect/listen Unix domain et transmission de descripteurs via `SCM_RIGHTS`

Sur les cibles non Unix, aucun module n'est compilé ; le crate reste constructible, facilitant les vérifications par tranches sur l'ensemble de l'espace de travail.

## Organisation des fichiers

- `src/lib.rs` : organisation des modules et gating plateforme.
- `src/host.rs` : contrat `ReactorHost` et état partagé de `ReactorInner`.
- `src/ready.rs` : cache `SockReady` (incluant l'état de détection GSO Linux et le cache d'extrémité distante pour datagrammes), décodage de `ReadyEvent` et table générative `SockReadyTable`.
- `src/net.rs` : `Sock`, `UnboundSock`, ouverture/rattachement/fermeture de sockets, attente de readiness et pool de tampons gérés, accès au cache d'extrémité distante.
- `src/op.rs` : boucle de reprise sur readiness partagée par toutes les opérations socket (bits de readiness → appel système → reprise sur `EINTR` / parking sur `EAGAIN`).
- `src/send_file.rs` : hooks `SendFileHost` et `send_file_range` ; validation des intervalles de fichier, backoff sur les bits d'écriture, accumulation des transferts courts, détection de fin de fichier et classification des erreurs sont regroupés ici.
- `src/tcp.rs` : opérations de flux et hooks d'envoi scatter-gather de `StreamVecHost`.
- `src/udp.rs` : table par lots de datagrammes, décodage ECN, fenêtre GSO, envoi connecté et hooks `UdpBatchHost`.
- `src/uds.rs` : opérations de flux Unix domain.
- `src/net_ext.rs` : options de socket étendues, peek non consommant et datagrammes scatter-gather.
- `src/uds_pass.rs` : transmission de descripteurs via `SCM_RIGHTS`.
- `tests/unit/ready.rs` : tests unitaires du cache de readiness et de la table de slots générative ; `tests/ready.rs`, `tests/udp.rs` et `tests/tcp_vec.rs` couvrent les chemins publics.

## Utilisation et interface

Les exemples suivants nécessitent la fonctionnalité `net` :

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Ouvre un socket non encore rattaché à une boucle ; migrable inter-thread vers le cœur cible avant adoption.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Descripteurs de socket

`UnboundSock` représente un descripteur non encore enregistré, déplaçable inter-thread ; `sock_adopt` l'adopte sur le cœur cible, `sock_from_std_tcp` et `sock_from_std_udp` reprennent la main sur les descripteurs de la bibliothèque standard. `Sock<H>` n'appartient qu'à un seul cœur ; `ready` renvoie le cache de disponibilité interne ; `belongs_to` valide la propriété.

### Tableau de disponibilité

`SockReadyTable` conserve les descripteurs via des segments et des codes ; `ReadyKey` code la clé d'événement noyau ; `SockReady` met en cache les bits de disponibilité en lecture/écriture, de fin de flux et d'erreur ; le chemin critique lit directement le descripteur sans emprunter le pilote.

### Envoi de fichier

Nécessite l'activation de la fonctionnalité `tcp`. `send_file_range` envoie un intervalle de fichier dans un socket en mode flux, un appel au noyau par bloc, la charge utile ne traverse pas l'espace utilisateur :

- Les vérifications d'appartenance et de fermeture du descripteur précèdent toute attente : si le descripteur n'appartient pas à cette boucle ou a déjà été fermé, l'erreur est renvoyée immédiatement.
- N'accepte que les sockets en mode flux ; un descripteur de datagramme renvoie `InvalidInput`.
- Une longueur nulle renvoie `Ok(0)` avant tout bornage : `sendfile` interprète une longueur nulle comme un envoi jusqu'à la fin du fichier, ce qui ne peut être délégué au noyau ; par conséquent, un décalage hors bornes avec une longueur nulle ne génère pas d'erreur.
- La longueur est bornée par l'intervalle restant représentable par le décalage signé du noyau ; une erreur est signalée si le décalage excède cette plage, et un résultat nul après bornage renvoie également `Ok(0)`.
- À chaque passe, on vérifie d'abord le bit « écriture disponible » en cache ; on n'attend la disponibilité en écriture que si elle n'est pas acquise ; un réveil inopiné ne se traduira pas par un appel au noyau voué à l'échec.
- Chaque bloc démarre à partir de `off + envoyé`, avec une longueur n'excédant pas `SendFileHost::TRANSFER_MAX` ; après chaque attente, le descripteur cible est résolu à nouveau ; un descripteur fermé ne transmettra pas un descripteur obsolète au noyau.
- On cumule d'abord le progrès de l'étape courante avant de vérifier la fin de fichier : si l'appel réussit sans avancée, on s'arrête sur le volume déjà transmis.
- `EINTR` est relancé directement ; `WouldBlock` efface le bit « écriture disponible » puis suspend jusqu'au tour suivant ; les autres erreurs sont remontées.
- Le backend ne fournit que `SendFileHost::TRANSFER_MAX` et `send_file_step` : le premier est la limite par bloc, le second renvoie le résultat de l'appel au noyau et le nombre d'octets avancés ; une interruption par signal est également transmise telle quelle ; la classification est uniformément assurée par la structure porteuse.

### Branchement du backend

`ReactorHost` ne décrit que l'enregistrement, l'armement de la disponibilité en écriture, les crochets de réclamation et les politiques de plateforme ; `ReactorInner` conserve l'état partagé et les crochets de réclamation faibles. Chaque backend implémentant `ReactorHost`, les opérations sur les flux, les datagrammes et les domaines Unix sont monomorphisées par ce crate.

`tcp_driver_impl!`, `udp_driver_impl!` et `net_driver_impl!` génèrent les implémentations de transfert pour `*Driver` ; le backend ne conserve que les descripteurs publics, les appels système de la plateforme et quelques crochets ; le réglage du descripteur lors de l'adoption est assuré par `ReactorHost::tune_adopted`, par défaut sans aucune modification. Les contrats du domaine Unix et du système de fichiers sont générés par `uds_driver_impl!` et `hio_fsblock::fs_driver_impl!`.
