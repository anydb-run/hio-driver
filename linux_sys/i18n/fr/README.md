# hio_linux_sys

Couche de primitives système exclusives à Linux pour le runtime hio, partagée entre le backend de complétion `io_uring` et le backend de disponibilité `epoll` : détection topologique, horloge monotone, TLS noyau, balayage de répertoires par lots, dérivation de processus, mémoire partagée anonyme, moteur de signaux, ainsi que surveillance de fichiers et de processus basée sur `inotify` et `pidfd`.

Les deux backends Linux ont des mécanismes de complétion différents, mais les appels système sous-jacents sont quasi identiques. Ces primitives sont regroupées en un seul endroit ; les backends ne conservent que la boucle d'événements et le binding du contrat, les différences de noyau étant exprimées via `cfg` et les portes fonctionnelles.

## Caractéristiques principales

- Lecture topologique en un seul passe : `probe_cpu_li` ne lit que le masque d'affinité signalé par le noyau et les attributs sysfs, les restrictions de cpuset de conteneur et de `taskset` s'appliquent naturellement ; les cœurs gros/petits, les nœuds NUMA et les groupes SMT de cœurs homologues sont analysés d'un bloc, `LinuxTopo` et `LinuxClock` implémentent directement `Topology` et `Clock`.
- Séparation de l'ancrage cœur et de l'horloge : `pin_current` configure le masque d'affinité et la politique mémoire, `confine_current` restreint le thread à un ensemble de CPU tout en préservant la flexibilité de planification, `pin_verify` vérifie que le thread courant n'est lié qu'aux CPU cibles, `mono_now_ns` lit `CLOCK_MONOTONIC` en nanosecondes.
- Le TLS du noyau mappe l'ABI du noyau tel quel : `TlsCryptoInfo` et les trois structures de clés d'enregistrement sont disposées octet par octet conformément à `linux/tls.h` ; leur taille, leur alignement et leurs décalages sont vérifiés par des assertions à la compilation, et les octets de clé sont effacés via une écriture volatile lors de la destruction. `probe_kernel_tls` met en cache une seule fois le résultat de la détection au sein du processus ; `install_ktls_stream` refuse les descripteurs non orientés flux puis délègue à `install_ktls_key` ; en cas de succès, il tente d'activer `TLS_TX_ZEROCOPY` (équivalent noyau `TLS_TX_ZEROCOPY_RO`, 5.19+) et `TLS_RX_EXPECT_NO_PAD` (6.0+) ; le refus par un noyau plus ancien n'affecte pas l'installation.
- Moteur de signaux au niveau processus : le gestionnaire `sigaction` n'incrémente qu'un compteur de génération sans verrou et écrit dans le descripteur de réveil enregistré ; `LinuxSignalState` verrouille la livraison par génération dans les bits en attente, l'installation `0 -> 1` et la restauration `1 -> 0` partagent un même traitement de processus.
- Balayage de répertoire en un seul passage : `read_dir_bulk` exécute en boucle `getdents64` sur un descripteur de répertoire, puis complète les métadonnées de chaque entrée à l'aide de `statx` sur le même descripteur ; sur les noyaux anciens, il revient à `fstatat`. Le tampon par lots est réutilisé localement par thread, alloué et initialisé à zéro uniquement la première fois. `volume_info` détermine l'espace disponible et le repliement de la casse à l'aide de `statfs` et `FS_IOC_GETFLAGS`.
- Dérivation de processus sans condition de course : la résolution de chemin, la fusion d'environnement, l'encodage des arguments, la validation des descripteurs hérités et le branchement des flux standards sont effectués avant le `fork` ; le processus enfant n'invoque que des appels système sûrs en contexte de signal asynchrone, un échec d'`execve` est remonté via un tube d'erreur close-on-exec et le processus enfant est récupéré.
- Mémoire partagée anonyme scellée : `shm_create` alloue via `memfd_create` et scelle avec `F_SEAL_SHRINK`, évitant les conflits de nommage dans `/dev/shm` et les résidus de crash ; `shm_from_raw` vérifie la validité du descripteur avant de prendre la main sur la propriété.
- Surveillance à descripteur unique : `LinuxDirWatch` ne détient qu'un descripteur `inotify` non bloquant et un identifiant de surveillance noyau ; les noms d'événements sont analysés en octets bruts. `open_pidfd` et `reap_pidfd` attendent la sortie des sous-processus via `pidfd`, avec repli sur `waitpid` pour les noyaux anciens. Plusieurs attentes sur le même descripteur sont enregistrées séparément ; l'annulation ne supprime que l'enregistrement courant. Tant que le transfert de leadership du sondage n'est pas achevé, le jeton est transmis au prochain attenteur actif.

## Portes fonctionnelles

| Nom de fonctionnalité  | Activation liée         | Capacité ajoutée                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Fonctionnalité vide par défaut | Aucune              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) et module `topo` (topologie, liaison aux cœurs, `parse_cpu_list`, horloge monotone) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Aucune               | Module `ktls` : constantes `SOL_TLS`, `TCP_ULP`, `TLS_*`, structures de clés d'enregistrement, `probe_kernel_tls`, `install_ktls_stream` et `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` et `POSIX_SUPPORTED` réexporté                    |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

Pour les cibles non Linux, aucun module n'est compilé ; le crate reste néanmoins construit normalement, ce qui facilite l'inspection par tranches de l'ensemble de l'espace de travail.

## Organisation des fichiers

- `src/lib.rs` : organisation des modules et portes fonctionnelles.
- `src/topo.rs` : masques d'affinité, analyse des cœurs de grande et petite taille ainsi que de NUMA via sysfs, liaison aux cœurs, `parse_cpu_list` en un seul passage sans allocation, CPU courant, `LinuxTopo`, `LinuxClock` et `mono_now_ns`.
- `src/eventfd.rs` : création et vidage du compteur de réveil partagé par les deux backends Linux.
- `src/volume.rs` : géométrie de blocs du volume et détection de pliage casse-insensible, partagée entre le balayage de répertoires par lots et les instantanés de montage.
- `src/ktls.rs` : constantes du TLS noyau, structures de clés d'enregistrement, `probe_kernel_tls`, `install_ktls_stream` et `install_ktls_key` (fonctionnalité `ktls`).
- `src/signal.rs` : gestionnaire `sigaction`, emplacements de descripteurs de réveil, registre au niveau processus et poignées de signaux (fonctionnalité `signal`).
- `src/fs_bulk.rs` : balayage par lots via `getdents64` et métadonnées `statx` (fonctionnalité `fs`).
- `src/proc.rs` : dérivation `fork`/`execve` sans condition de course, liste blanche de descripteurs et livraison de signaux (fonctionnalité `proc`).
- `src/shm.rs` : allocation, importation et mapping de mémoire partagée scellée via `memfd` (fonctionnalité `shm`).
- `src/watch.rs` : surveillance de répertoires avec `inotify`, attente de fin de processus avec `pidfd` et masque de scrutation des descripteurs bruts (fonctionnalité `watch`) ; `drive_dir_watch`, `wait_proc_exit` et `wait_raw_fd` regroupent les seules différences restantes de flux d’attente entre les deux backends Linux.
- `src/mount.rs` : instantané de `/proc/self/mountinfo`, calcul des différences après tri et surveillance des montages via `LinuxMountWatch` (fonctionnalité `watch`).

## Utilisation et interface

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // N'extrait que les cœurs logiques autorisés par le masque d'affinité du noyau ; les restrictions de cpuset de conteneur et de taskset s'appliquent naturellement.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Ancrage du thread courant, avec vérification en lecture retour.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Horloge monotone en nanosecondes, origine arbitraire, ne peut être comparée qu'aux lectures de la même horloge.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologie et horloge

`probe_cpu_li` renvoie les cœurs logiques autorisés ; `LinuxTopo` et `LinuxClock` implémentent respectivement `Topology` et `Clock`. `pin_current` ancre le thread, `confine_current` le restreint à un ensemble de cœurs en préservant la flexibilité de planification, `pin_verify` effectue la vérification en lecture retour.

### TLS noyau

`TlsCryptoInfo` et les clés d'enregistrement d'envoi et de réception sont disposées conformément à `linux/tls.h` ; `probe_kernel_tls` met en cache une seule fois le résultat de la détection, et `install_ktls_stream` vérifie d'abord qu'il s'agit d'un descripteur orienté flux avant de faire installer la clé sur le socket par `install_ktls_key`.

### Surveillance de répertoires et de processus

`LinuxDirWatch::open` crée une surveillance `inotify` ; `drain_event_li` analyse les événements en octets bruts. `open_pidfd` et `reap_pidfd` attendent la sortie des sous-processus, avec repli sur `waitpid` pour les noyaux anciens. Lorsqu'un descripteur en cours de sondage sur un descripteur partagé est fermé, un réveil est émis et un état de fermeture est renvoyé. La désinscription de la surveillance noyau précède tout rappel de réveil ; rouvrir la surveillance sur le même chemin dans le rappel la maintient active.

### Mémoire partagée

`shm_create` alloue via `memfd_create` et scelle avec `F_SEAL_SHRINK`, `shm_from_raw` valide le descripteur avant de prendre la main sur la propriété.
