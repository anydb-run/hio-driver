# hio_fsblock

Moteur de fichiers bloquant partagé par les backends à prérédisposition de hio, fondé sur Linux `epoll` et macOS `kqueue` : pool de disques à thread de travail unique avec démarrage paresseux, descripteurs de fichiers résilients à l'annulation inter-thread, et implémentations génériques de `FsDriver` et `FsExtDriver`.

La boucle de prérédisposition ne peut pas conduire directement des fichiers ordinaires ; tous les appels potentiellement bloquants sont donc délégués au thread de travail du pool de disques. Le moteur étant centralisé en un point, les deux backends ne conservent que la boucle d'événements et la table de prérédisposition, sans dupliquer le code de système de fichiers.

## Caractéristiques principales

- Démarrage différé du pool de disques : `FsPool` ne crée le thread de travail unique qu'au moment de la première opération sur un fichier ; une boucle purement réseau n'occupe ni les threads disque ni la mémoire du ring.
- Accroche de drainage : `FsPool` implémente `hio_trait::AuxDrain` (réexporté par `hio_posix::aux`), et la boucle de prêt évacue les éléments terminés avant de s'endormir.
- Emplacements de ring en cache line unique : le cœur et le thread de travail se transmettent les tâches via deux rings à producteur unique / consommateur unique alignés sur 128 octets ; `FsOp`, `SubJob` et `DoneJob` sont tous confinés dans une seule cache line.
- Descripteurs résilients à l'annulation : `BlockFile` partage le descripteur via `Rc<OwnedFd>` ; même si le propriétaire est abandonné plus tard, les opérations en cours maintiennent le descripteur, et c'est le dernier détenteur qui le ferme réellement.
- Les tampons restent sur leur cœur : les tampons décomposés sont restaurés par [hio_slab](https://docs.rs/hio_slab) — le gardien est reconstruit et libéré à l'achèvement ou à l'annulation ; les charges abandonnées restent amarrées à côté de leur emplacement et sont toujours détruites sur le cœur qui les a créées.
- Contrat de fichiers unifié : `FsBlockHost` abstrait la boucle du backend et le pool de disques ; le module `op` fournit des implémentations génériques de open/read/write/sync/alloc/advise/stat, des opérations sur répertoires, des I/O dispersées/agrégées, des verrous sur plage d'octets et des opérations de liens.
- Sémantique d'écriture en append : les écritures dispersées sur des descripteurs en append passent par `writev` ; le drapeau `O_APPEND` n'est pas perdu par `pwritev` sur XNU, et le paramètre de décalage ne remplace pas le contenu existant.
- Cohésion des écarts de plateforme : les divergences Linux/Darwin pour `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` sont maintenues dans les branches `cfg` de `hio_posix` ; le présent paquet ne gère que la planification et le cycle de vie des descripteurs.

## Portes de fonctionnalités

| Nom de fonctionnalité | Active conjointement | Capacités ajoutées |
| ---------- | -------- | -------------------------------------------------------------- |
| Trait vide par défaut | Aucun | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Les cibles non Unix ne compilent aucun module ; le crate se construit normalement, facilitant la vérification par tranches sur l'ensemble de l'espace de travail.

## Organisation des fichiers

- `src/lib.rs` : organisation des modules et portes de plateforme.
- `src/pool.rs` : pool de disques à démarrage paresseux, deux rings SPSC, soumission, annulation, réclamation et thread de travail.
- `src/file.rs` : descripteur `BlockFile` partagé à travers les annulations.
- `src/op/` : opérations génériques `FsDriver`/`FsExtDriver` dans `FsBlockHost`, `file.rs` / `dir.rs`, ainsi que `impl_fsblock_file!`, `fs_driver_impl!` et `fs_ext_driver_impl!` dans `macros.rs`.

## Utilisation et interface

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Poignée de réveil minimale : le pool de disques l'utilise pour réveiller la boucle d'événements qui l'a créée après l'achèvement d'une opération.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Le thread de travail est démarré à la construction ; les opérations fichiers suivantes sont soumises aux deux rings SPSC.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Pool de disques

`FsPool::start` lance le thread de travail unique ; `submit` et `submit_batch` renvoient un `FsFuture` : abandonner le future équivaut à une annulation. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` et `worker_qos` exposent l'état d'exécution, et `reclaim_idle` récupère les slots inactifs.

### Descripteurs de fichiers

`BlockFile::from_owned_fd` encapsule le descripteur, `cloned_fd` donne à chaque opération en cours son propre `Rc<OwnedFd>`, `detach_fd` détache le descripteur avant fermeture ; `belongs_to` détermine si le descripteur appartient au driver courant.

### Opérations du driver

`FsBlockHost` abstrait la boucle de l'arrière-plan et le pool de disques ; les fonctions génériques telles que `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` dans `hio_fsblock::op` soumettent les requêtes au pool et renvoient une implémentation complète de `FsDriver`/`FsExtDriver`. `run_fd_blocking` permet à une closure d'entrer dans le thread de travail tout en détenant `Rc<OwnedFd>`, et `file_target` vérifie d'abord la possession du handle avant de récupérer le descripteur.

Les opérations renvoyant `()` ou `bool` passent par `run_blocking_unit_with` / `run_blocking_bool_with` (leurs versions descripteur étant `run_fd_blocking_unit` / `run_fd_blocking_bool`) : le résultat est renvoyé avec l'élément terminé, sans allocation distincte d'un slot de résultat.

Les lectures et écritures hachées décomposent directement les tampons dans la table de segments mise en pool ; le layout de cette table est identique à celui des `iovec` du noyau, et les vecteurs excédant la capacité du contenu n'engendrent plus de table intermédiaire de tranches.
