# hio_bare

Backend bare-metal et unikernel de hio. Il remplace les appels système par un `BarePlatHook` fourni par le code au niveau de la carte : horloge monotone, sommeil long via `wfi` et interruptions inter-cœurs, ainsi que deux files d'achèvement pour les périphériques bloc et la carte réseau. Les capacités du domaine telles que l'énumération des volumes, l'écoute des montages, la mémoire partagée, l'isolation des tâches, la console et les signaux sont intégrées via des hooks de domaine interchangeables, sans avoir à regrouper tous les périphériques dans une même interface.

Le pilote ne dépend que de `core` et `alloc`, et se compile directement pour `target_os = "none"`. La soumission reste contrôlée par le thread de boucle : à l’exécution, il retire les descripteurs de la file de soumission et programme les périphériques ; une fois le périphérique terminé, il réinjecte un `BareDoneItem` dans l’anneau d’achèvement du hook, et le hook n’effectue que des opérations côté interruption, sans allocation ni verrou bloquant. Les hooks de domaine s’exécutent de manière synchrone sur le cœur propriétaire et peuvent brièvement détenir un verrou de niveau carte, mais ne doivent ni bloquer ni dormir.

## Caractéristiques principales

- Deux anneaux de soumission et deux anneaux d’achèvement : les requêtes de périphérique de blocs et réseau sont mises en file séparément, le code de la carte retire les descripteurs par file, et le côté interruption renseigne les achèvements en fonction de la clé de slot.
- Table de slots à croissance à la demande : le pilote ne réserve aucun slot au démarrage ; la capacité augmente par pages à la première écriture jusqu’à la limite `sq_cap`, et l’adresse du slot reste stable pendant tout le cycle de vie du descripteur.
- Génération anti-réutilisation : la génération est incrémentée lors de la libération d’un slot ; une complétion tardive après annulation d’une tâche, dont la génération ne correspond pas, est comptée comme complétion obsolète et ne touche pas un slot réutilisé.
- Réveil sans perte : le code de réveil et le compteur d'achèvement sont empilés dans un `AtomicU64` ; une seule opération CAS permet d'attribuer la notification et d'avancer l'itération. Avant d'entrer en sommeil, une vérification est effectuée dans la même section critique ; les attentes longues utilisent `wfi` combiné à des interruptions inter-cœurs.
- Fonctionnalités orthogonales : `fs`, `net`, `watch`, `shm`, `proc`, `tty` et `signal` sont indépendantes ; toutes sont désactivées par défaut et peuvent être compilées dans n’importe quelle combinaison pour `aarch64-unknown-none` et `x86_64-unknown-none`.
- Crochets de domaine amovibles : `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` sont montés via `BareDriver::set_*_hook` ; en l'absence de crochet, la capacité correspondante retourne `Unsupported`, et `cap()` désactive également cette capacité.
- Validation de propriété des handles : les handles de surveillance de montage et de signaux portent un identifiant de propriétaire ; s’ils sont passés à un autre pilote, l’utilisation renvoie `InvalidInput`, sans risque d’opérer sur des slots sans rapport.
- Aucune dépendance à la bibliothèque standard : les erreurs internes des pilotes implémentent un `Display` manuel et sont converties en `hio_trait::IoError`, en préservant le code d'état d'origine du périphérique ; les hooks de domaine renvoient directement `IoResult`, et les interfaces publiques n'exposent pas les énumérations d'erreurs internes.

## Activation conditionnelle des fonctionnalités

| Nom de fonctionnalité | Activation conjointe | Capacités ajoutées |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Vide par défaut | Aucune | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` et `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Aucune | `ShmDriver`, `BareShmRegion`, `BareShmHook` et constantes d’alignement |
| `proc` | Aucune | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` n’est introduit que dans les tranches nécessitant une table de slots recyclables ; `shm` et `proc` reposent entièrement sur les hooks de domaine et n’entraînent pas cette dépendance.

## Organisation des fichiers

| Fichier                  | Contenu                                                              |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Exports de modules et interface publique.                            |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` et le `BareNullHook` portable.         |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, files de descripteurs et table de slots à croissance à la demande. |
| `src/future.rs`          | Tâches d’opération en attente d’achèvement : état, résultat de taille fixe, tampon de lecture et tampon d’écriture. |
| `src/error.rs`           | Classification des erreurs internes et décodage de l’état d’achèvement. |
| `src/event_queue.rs`     | File d’événements partagée par les montages, les répertoires et la console. |
| `src/op.rs`              | Codes d’opération des descripteurs, bits d’option et bits d’indicateur d’achèvement. |
| `src/fs.rs`              | Implémentation de `FsDriver` et `BareFile`.                           |
| `src/fs_bulk.rs`         | Implémentation de `FsBulkDirDriver` : répertoires en lot et informations de volume. |
| `src/net.rs`             | Implémentation de `NetDriver`, `BareSock`, `BareUnboundSock` et `BareBufPool`. |
| `src/watch.rs`           | Implémentation de `WatchDriver`, `BareDirWatch` et file d’événements de répertoire. |
| `src/mount.rs`           | Implémentation de `MountWatchDriver`, `BareMountWatch` et file d’événements de hotplug. |
| `src/shm.rs`             | Implémentation de `ShmDriver` et `BareShmRegion`.                     |
| `src/proc.rs`            | Implémentation de `ProcSpawnDriver` et interrogation du statut de sortie. |
| `src/tty.rs`             | Implémentation de `TtyDriver`, `BareRawGuard` et file d’événements de console. |
| `src/signal.rs`          | Implémentation de `SignalDriver`, `BareSignal` et livraison de la bitmap d’interruptions. |
| `tests/bare_sim.rs`      | Simulation déterministe : injection d’achèvements, interruptions inter-processeurs, dépassements de délai et annulation. |
| `tests/bare_ext_sim.rs`  | Simulation des hooks de domaine : énumération des volumes, montages, pages partagées, tâches, console et signaux. |

## Utilisation et interface

Le code de la carte implémente d’abord le hook, puis confie le pilote au thread de boucle :

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Squelette du hook de carte : chaque méthode lit ou pilote le matériel correspondant.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Lire le minuteur de la carte
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Revérifier la génération de réveil, puis wfi ou hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Déclencher une interruption inter-processeurs
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Déplacer les achèvements de blocs en attente vers out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Déplacer les achèvements réseau en attente vers out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Le thread de boucle vide d’abord les descripteurs temporairement stockés, s’en sert pour programmer les périphériques, puis attend un achèvement ou un réveil inter-cœur.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programmer le périphérique de blocs avec item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` accepte `Arc<dyn BarePlatHook>` ; le code de la carte peut conserver un handle du même hook pour l’injection d’interruptions, tandis que le thread de boucle continue de détenir `Rc<BareDriver>`.

### Pilote

- `new` / `new_on` : crée le pilote et le handle de réveil selon `DriverCfg` ; le processeur logique vaut zéro par défaut.
- `with_shared_hook` : crée le pilote avec un hook partagé, ce qui permet au côté carte de conserver un point d’entrée d’interruption.
- `now_ns` : lit l’horloge monotone de la carte, tout en satisfaisant `Clock`.
- `flush_submit` : déplace les descripteurs temporairement stockés vers la file de soumission disponible ; si `submit_all` est faux, en déplace au plus 32 à chaque fois.
- `drain_blk_submit_li` / `drain_net_submit_li` : extrait les descripteurs par catégorie de périphérique et renvoie le nombre d’entrées écrites.
- `submit_wait` : soumet d'abord, puis vide les deux files d'achèvement ; en l'absence d'achèvement, il entre en `wfi` selon le délai d'attente, et renvoie zéro s'il est réveillé par une interruption inter-cœur.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt` : compteurs des slots en vol, des achèvements obsolètes, des orphelins libérés par un achèvement après annulation, des descripteurs mis en attente et des descripteurs à récupérer.
- `local_wake` : renvoie un `BareWake` pointant vers cette boucle.
- `BareQueue` distingue les files de soumission pour périphériques bloc et pour le réseau ; `slot_leak_cnt` signale les slots non rendus au moment de la destruction du pilote, pour que les tests de carte vérifient les fuites.

### Plateforme et topologie

- `BarePlatform<H>` implémente `Platform` : `probe_topo` renvoie un `BareTopo` à un seul cœur, `new_driver` construit le hook avec `H::default()` ; une carte nécessitant des paramètres d’exécution utilise directement `BareDriver::new_on`.
- `BareTopo::new` (et `Default`) construit une topologie de performance homogène mono-cœur ; `with_cpu_li` accepte la table de processeurs fournie par la carte ; `pin_current` enregistre le cœur courant, `pin_verify` vérifie l’enregistrement.
- `BareWake` implémente `RemoteWake` : `wake` incrémente le code de réveil et déclenche une interruption inter-cœur ; `wake_from_core` se contente de définir le drapeau « en attente » lorsque le cœur d'origine est le cœur propriétaire, sans déclencher d'interruption.

### Système de fichiers

Lorsque `fs` est activé, implémente `FsDriver` ; le type de handle est `BareFile` et `Cap::direct_io` vaut vrai.

- L’ouverture, la lecture, l’écriture, la synchronisation, le redimensionnement, la préallocation, les conseils d’accès et la fermeture passent tous par la file de soumission de blocs ; les tampons et les chemins sont détenus par la tâche jusqu’à l’achèvement.
- `file_stat` et `fs_stat` copient le `FileStat` réécrit par le périphérique depuis le tampon de résultat du slot ; le tampon de résultat fait 128 octets fixes.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` et `fs_sync_dir` ne renseignent que le statut.
- `fs_read_dir` renvoie `Unsupported` : les enregistrements de répertoire comportent des noms de fichier de longueur variable, que l’ABI à descripteurs de taille fixe ne peut pas exprimer ; la carte doit fournir son propre format d’enregistrement.

### Réseau

Lorsque `net` est activé, implémente `NetDriver`.

- `sock_open` alloue un numéro de socket et dépose un descripteur de contrôle dans la file de soumission réseau ; les bits d’option se trouvent dans le module `op` ; `sock_adopt` convertit un handle non lié en `BareSock` détenu par la boucle.
- `buf_pool_new` renvoie `BareBufPool` et enregistre le nombre de blocs et le nombre d’octets par bloc ; refuse si le nombre de blocs ou le nombre d’octets par bloc est zéro. `ManagedBuf` est un `Vec<u8>`.
- `sock_close` passe par l’anneau d’achèvement réseau et rend le handle une fois terminé.

### Surveillance

Lorsque `watch` est activé, implémente `WatchDriver`.

- `dir_watch_open` enregistre le chemin et les bits de filtre et refuse un filtre vide ; après que la carte a récupéré une modification de répertoire sur le thread de boucle, elle appelle `inject_dir_event`, et le pilote capture l’événement et réveille la tâche correspondante.
- À la destruction d’un handle de surveillance, ses événements et ses attentes sont nettoyés ; même sans `dir_watch_close` explicite, rien ne subsiste.
- `dir_watch_next` consomme en un seul appel l'ensemble des événements de ce watcher ; le même watcher peut être attendu simultanément par plusieurs tâches, chaque attente étant enregistrée de manière indépendante, une annulation ne retirant que son propre enregistrement sans laisser d'événements résiduels.
- `dir_watch_close` est idempotent ; les événements postérieurs à la fermeture sont ignorés et les attentes suivantes renvoient `Closed`.
- `proc_wait_exit` et `raw_fd_wait` utilisent la file d'achèvement réseau pour décoder respectivement le statut de sortie et le drapeau de disponibilité ; le descripteur brut écoute un handle de type `BareRawHandle`. À la sortie d'un sous-processus, la carte envoie un achèvement `PROC_WAIT` dans la file réseau, sans branche de requête synchronisée.

### Hooks de domaine

Les hooks de domaine sont tous conservés dans le pilote sous la forme `&'static dyn` et installés avec `set_*_hook`. Un hook non installé fait renvoyer `Unsupported` à l’appel correspondant, et `IoDriver::cap()` efface le bit correspondant ; la constante `CAP` reflète toujours les fonctionnalités définies à la compilation. `BareNullHook` est l’implémentation entièrement vide des hooks de plateforme, destinée aux tests et au démarrage de cartes qui ne sont pas encore connectées au matériel.

- `BareBlkVolumeHook` (`fs`/`watch`) : `read_dir_bulk` et `volume_info` prennent en charge `FsBulkDirDriver` ; `mount_list` fournit l’instantané initial à la surveillance des montages. Les enregistrements de répertoire sont produits directement par la couche de volume en lecture seule de la carte, sans passer par les descripteurs de blocs.
- `MountWatchDriver` (`watch`) : `mount_watch_open` alimente le snapshott initial via le hook lors de la première ouverture ; la carte signale les événements de branchement à chaud via `inject_mount_event`, le driver met à jour le snapshott et réveille l'ensemble des tâches en attente, le même watcher supporte plusieurs attentes concurrentes. Lorsque le backlog d'un watcher unique dépasse 8 entrées, il est replié en un seul `Overflow` ; l'appelant doit relire `mount_list`. Le poignet porte un identifiant de propriétaire ; le transmettre à un autre driver renvoie `InvalidInput`.
- `BareShmHook` (`shm`) : `shm_alloc` renvoie, depuis un pool de pages physiques réservées, l’adresse de base mappée directement et le handle physique ; le pilote vérifie l’alignement et la longueur, et `BareShmRegion` restitue le quota via `shm_free` lors de sa destruction. L’alignement par défaut est de 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` prend en charge jusqu’à 16 KiB (`BARE_SHM_ALIGN_MAX`) ; `shm_from_raw` prend en charge une région déjà transférée via `shm_adopt`, et renvoie `Unsupported` par défaut.
- `BareProcHook` (`proc`) : `spawn` renvoie le pid et les handles des pipelines des flux standards, tandis que `signal` envoie un `ProcSignal` ; à la sortie d'un sous-processus, la carte envoie un achèvement `PROC_WAIT` dans la file réseau, que `proc_wait_exit` décode en `ProcExitStatus`.
- `BareConsoleHook` (`tty`) : `info` renvoie `TtyInfo`, `set_raw` renvoie l'état brut antérieur au basculement ; `BareRawGuard` restaure précisément cet état à sa destruction, pouvant être imbriqué en toute sécurité. La carte signale les appuis de touche, la touche d'interromption ou le changement de dimensions de la fenêtre via `inject_tty_event`, `tty_next_event` réveille l'ensemble des tâches en attente, le même terminal supporte plusieurs attentes concurrentes ; le nombre maximal d'événements par appel est `BARE_TTY_EVENT_MAX`, les types d'événements sont `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`) : le gestionnaire d'interruption se contente de définir un bit dans un bitmap atomique ; `take_pending` vide les attentes sur le cœur de boucle. Le pilote verrouille chaque signal sur l'écouteur qui l'a demandé et réveille la tâche correspondante ; les signaux répétés sont fusionnés. `inject_signal` permet au thread de boucle d'envoyer directement un signal. Le handle d'écoute vérifie également le propriétaire ; un handle externe renvoie `InvalidInput`.

## ABI des descripteurs

`BareSubmitItem` est un descripteur `#[repr(C)]` à 12 champs (dont le champ de remplissage explicite `_pad`) ; un `slot_key` nul indique une opération de contrôle uniquement, sans récolte d’achèvement. Le module `op` fournit des codes d’opération stables :

- Opérations de fichier 1 à 16, opérations réseau 32 et 33, opérations de surveillance 48 et 49.
- `flag` porte les options d’ouverture, le niveau de synchronisation, les conseils d’accès ou la direction de disponibilité ; `handle` est un handle de fichier, de socket, de surveillance ou de processus ; `off`, `arg0` et `arg1` portent l’offset et des scalaires supplémentaires ; `addr` et `len` décrivent l’entrée, `out_addr` et `out_len` décrivent une sortie de taille fixe.

`BareDoneItem` est un enregistrement de 16 octets `#[repr(C)]` : `slot_key` renvoie au slot, `res` est un nombre d’octets, un handle ou un statut négatif, `flag` est un indicateur de disponibilité ou de sortie. Un statut négatif est associé à `IoError`, le code brut étant conservé.
