# hio_posix

Socle POSIX commun du runtime hio, regroupant les capacités Unix génériques partagées par les backends Linux et macOS : retentation des appels système, adresses et options de socket, sockets de domaine Unix, appels système de fichiers et mappage des signaux. La détection topologique propre à Linux, le moteur de signaux, le balayage par lots de répertoires, le spawn de processus et la surveillance de fichiers sont assurés par [hio_linux_sys](https://docs.rs/hio_linux_sys) ; la partie portable du mappage mémoire partagée et de l'encodage de l'environnement des sous-processus reste ici ; le pool de fichiers bloquants et le contrat de fichiers générique sont assurés par [hio_fsblock](https://docs.rs/hio_fsblock).

Les boucles de prêt des deux backends diffèrent, mais les appels système sous-jacents sont quasi identiques. En regroupant ce code en un seul point, chaque backend ne conserve que son propre mécanisme de complétion ; les écarts d'adaptation au noyau sont rendus de façon centralisée par des branches `cfg`.

## Fonctionnalités clés

- Encodage d'adresses de socket en une seule passe : `SockAddrBuf` gère à la fois les adresses à taille fixe de Linux et le préfixe `sin_len` de Darwin ; bind, connect, accept et les requêtes de nom partagent le même tampon.
- Élimination des doublons de sockets de domaine Unix : `SockAddrUn`, `bind_fd` et `reclaim_stale` gèrent de manière unifiée les chemins de fichiers, l'espace de noms abstrait Linux et la détection des sockets résiduels.
- Mappage unifié des signaux : la conversion entre numéros POSIX et `SignalKind` n'est maintenue qu'en un seul point. Le gestionnaire `sigaction` de Linux, les emplacements de descripteur d'éveil et le registre de niveau processus sont portés par hio_linux_sys ; le `kqueue` de macOS conserve ses propres mécanismes d'installation et de propagation.
- Mémoire partagée portable : `PosixShm` unifie le mappage `MAP_SHARED`, la vérification de la longueur de l'objet sous-jacent, la récupération et la libération des descripteurs ; la manière de créer reste à la charge de chaque backend.
- Socle des sous-processus : `encode_env_pair` / `build_envp` finalisent l'encodage de l'environnement avant un `fork` ou un `posix_spawn` ; `proc_kill` envoie de manière unifiée les signaux standard.
- Registre de hooks faibles : `AuxList` utilise `WeakHookList` de [hio_slab](https://docs.rs/hio_slab) pour stocker les hooks faibles ; à chaque cycle, les hooks encore actifs sont promus en `Rc` et remis à l'appelant ; les rappels s'exécutent après la fin de l'emprunt et peuvent être réentrants, tandis que les hooks expirés sont supprimés lors du même vidage.

## Gating des fonctionnalités

- Fonctionnalités vides par défaut : `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net` : `SockAddrBuf`, `sock_name`, options de socket entières, `configure_fd`, `apply_sock_cfg`, `iov_dst` ; dans `net_ext` : keep-alive, linger, diffusion, TTL, multicast, `sock_fionread`, limite de lot et assistance pour les données auxiliaires
- `tcp` (avec activation de `net`) : `connect_in_progress` / `take_sock_error` (partagés avec `uds`)
- `udp` (avec activation de `net`) : `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl` ; Linux propose en outre `UdpAux`, `set_gro` et les états `GSO_OFF` / `GSO_STUCK`
- `uds` (avec activation de `net`) : `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` de `uds_pass` (la limite `MAX_PASS_FD` est définie dans le contrat `hio_trait`), ainsi que l'encodage/décodage et la validation des messages de contrôle `SCM_RIGHTS` ; `extract_pass_fd_into` ajoute directement les descripteurs à la liste de l'appelant, sans `Vec` temporaire
- `fs` : assistance POSIX pour l'ouverture, la synchronisation, la préallocation, les recommandations, les verrous de plage et les liens
- `signal` : `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm` : `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc` : `encode_env_pair`, `build_envp`, `proc_kill`
- `tty` : `PosixRawGuard`, `tty_info`, `tty_set_raw`

Les cibles non Unix ne compilent aucun module ; le crate reste buildable normalement, ce qui facilite le contrôle par tranches de l'ensemble de l'espace de travail.

## Structure des fichiers

- `src/lib.rs` : organisation des modules et gating des fonctionnalités.
- `src/err.rs` : capture d'erreurs, nouvelle tentative en cas d'interruption par signal et construction de paramètres invalides.
- `src/aux.rs` : registre de hooks de complétion auxiliaire `AuxList` (basé sur `hio_slab::WeakHookList`) et réclamation de la liste d'activation.
- `src/guard.rs` : auxiliaires de descripteur brut `check_raw_fd` et `set_cloexec`.
- `src/net.rs` : adresses de socket, requêtes de nom, options entières, application des configurations et gestion des tailles d'envoi/réception par niveaux.
- `src/net_ext.rs` : keep-alive, linger, diffusion, TTL, multicast, `sock_fionread`, limite de lot et décodage des données auxiliaires.
- `src/udp.rs` : état de détection GSO/GRO pour les datagrammes Linux, `UdpAux` et `set_gro`.
- `src/uds.rs` : adresses de socket de domaine Unix, ouverture, liaison et réclamation des fichiers résiduels.
- `src/uds_pass.rs` : transfert de descripteurs via `SCM_RIGHTS`, tampon de contrôle `CmsgPassBuf`, validation et assistance pour l'encodage/décodage des messages de contrôle.
- `src/fs.rs` : auxiliaires d'appels système POSIX pour fichiers et répertoires.
- `src/signal.rs` : mappage entre numéros de signaux POSIX et types de signaux, partagé par les backends et hio_linux_sys.
- `src/shm.rs` : mappage `MAP_SHARED` et récupération des descripteurs de mémoire partagée.
- `src/proc.rs` : encodage de l'environnement des sous-processus et transmission de signaux.
- `src/tty.rs` : interrogation des informations sur le terminal et garde du mode brut.

## Utilisation et interfaces

Les exemples suivants nécessitent l'activation de la fonctionnalité `net` :

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Encodage d'adresses IPv4 et IPv6 en une seule passe ; bind, connect et accept partagent le même tampon.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Un appel système interrompu par un signal est retenté ; toute autre erreur est renvoyée telle quelle.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Rejet des descripteurs déjà fermés pour éviter de passer -1 au noyau.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Adresses de socket

`SockAddrBuf` prend en charge à la fois les adresses de longueur fixe de Linux et le préfixe `sin_len` de Darwin ; `from_addr`, `as_ptr`, `addr_len` et `to_addr` couvrent `bind`, `connect`, `accept` et les requêtes de nom. Le stockage de l'adresse est initialisé à la demande : `from_addr` n'écrit que la variante active, `to_addr` ne lit que le préfixe déjà écrit en fonction de la longueur, et le chemin d'envoi ne vide plus la fin du stockage.

### Optimisation des sockets

Le module `net` fournit les fonctions de base pour l'encodage des adresses et les options entières ; `net_ext` y ajoute le keep-alive, le linger, la diffusion, le TTL, le multicast IPv4, `sock_fionread` et `sock_peer`. `apply_sock_cfg` applique un `SockCfg` à un descripteur, tandis que `connect_in_progress` et `take_sock_error` gèrent l'établissement asynchrone de la connexion ; après l'activation de `udp`, `set_sock_tos` / `set_sock_ttl` écrivent les champs IPv4 ou IPv6 selon la famille d'adresses.

### Déchargement des datagrammes

`UdpAux` met en cache l'état de détection `UDP_SEGMENT` de chaque socket de datagramme Linux : `GSO_OFF` indique que le noyau a refusé ou désactivé la fonctionnalité, tandis que `GSO_STUCK` signifie qu'une réinitialisation neutre a échoué et que le noyau fractionnera désormais les paquets selon la taille de segment détectée ; ces deux états sont considérés comme désactivés, et `gso_max_seg` renvoie respectivement 1 et `GSO_PROBE_SEG`. `set_gro` active ou désactive la fusion côté réception ; si le noyau ne prend pas en charge cette option, le comportement d'origine est conservé.

### Nouvelle tentative des appels système

`retry_eintr` relance le closure lorsqu'une `EINTR` est renvoyée ; `retry_eintr_size` traite les appels système retournant un `isize` ; toute autre erreur est immédiatement renvoyée sous forme d'`IoError` ; `interrupted` et `would_block` permettent de distinguer une nouvelle tentative d'un état de prêt.

### Auxiliaires de descripteurs

`check_raw_fd` rejette les descripteurs déjà fermés avant de les passer au noyau ; `set_cloexec` marque le descripteur en tant que close-on-exec.

### Transfert de descripteurs

Le module `uds_pass` encapsule le transfert de descripteurs via `SCM_RIGHTS` : `CmsgPassBuf` fournit un tampon de contrôle aligné sur les mots, chaque message pouvant transporter au plus `MAX_PASS_FD` descripteurs, conformément au contrat. `validate_send_pass` et `validate_recv_pass` vérifient la longueur de la charge utile, la liste des descripteurs et la capacité de réception avant l'appel système ; `fill_pass_cmsg` écrit le message `SCM_RIGHTS` dans `CmsgPassBuf` sans effectuer de nouvelle vérification de limite ; `extract_pass_fd_li` extrait les descripteurs et, sur les plateformes non Linux, définit `FD_CLOEXEC` sur eux. En cas de troncature `MSG_CTRUNC` ou d'annulation asynchrone (`close_pass_fd_li`), les descripteurs déjà installés sont fermés en espace O(1) et sans allocation sur le tas.

### Registre de hooks faibles

`AuxList` utilise `Weak<dyn AuxDrain>` pour enregistrer des rappels de vidage ; `register` les ajoute, `take_live` met à jour les rappels actifs, `give_back` les restitue, `reclaim_idle` supprime les éléments expirés en fonction de la capacité, `has_idle_capacity` indique à la boucle d'événements s'il est nécessaire de vider, et `wake_li` exécute le rappel après la fin de l'emprunt.
