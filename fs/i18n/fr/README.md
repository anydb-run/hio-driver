# hio_fs

La couche de système de fichiers asynchrone de hio.

Avec une ouverture, une paire de transferts positionnés et un ensemble d'opérations libres, elle couvre l'ensemble des exigences du moteur de stockage envers le disque : lecture/écriture par décalage, trois niveaux de persistance, réservation d'espace, conseils de cache, création de répertoires, renommage et listage.

L'ensemble de l'interface ne contient aucune compilation conditionnelle par système d'exploitation ; les mêmes appels peuvent piloter une simulation mémoire tout aussi bien que les backends kqueue, io_uring et IOCP.

Les options d'ouverture sont liées à un pilote donné et renvoient directement un `File`. `File` implémente les traits de location positionnée ; les utilitaires génériques n'ont pas à nommer un type de pilote spécifique.

`DirectBufWriter` assemble des tranches de longueur arbitraire en secteurs complets pour écrire dans des fichiers ouverts en mode non tamponné. `FileBufReader` et `FileBufWriter` empruntent un seul bloc au pool de tampons à la fois ; une fois le gestionnaire en pause, il ne retient plus de tampon.

`send_file` n'initie un transfert noyau que lorsque le fichier et le socket appartiennent au même pilote ; `send_file_fallback` offre un relais par pool aux backends sans sendfile.

Chaque paramètre de chemin possède sa propre durée de vie. Un chemin local à courte durée de vie peut être transmis directement à n'importe quelle opération, sans avoir à prolonger l'emprunt du pilote.

`std` est activé par défaut et fournit des interfaces pratiques `Path`/`OsString` ainsi qu'une conversion réciproque avec `std::io::Error` ; une fois désactivé, la compilation s'effectue en `no_std + alloc` et les chemins sont transmis via `PathArg`. `ext` active les métadonnées étendues, le verrouillage par intervalle, l'I/O scatter-gather et les opérations de lien ; `watch` active `FileWatch`. Les deux exigent `std`.

## Évaluation des performances

${ ./bench.md }

## Caractéristiques principales

- Le pilote comme contexte : `OpenOpt::new(driver)` mémorise le pilote, et `open` renvoie directement un `File` ; `File` implémente simultanément `AsyncReadAtRent`, `AsyncWriteAtRent` et `AsDriverFile`. Une lecture par décalage n'avance pas le curseur, et plusieurs lecteurs peuvent partager le même gestionnaire.
- Trois niveaux de synchronisation : `sync_data` n'écrit que les données, `sync_barrier` force également la persistance des métadonnées, et `sync_all` va jusqu'au-delà du cache d'écriture du périphérique (sur macOS, `F_FULLFSYNC`).
- Assemblage automatique par secteur : `DirectBufWriter` détient en interne un tampon aligné sur secteur ; lorsqu'un secteur complet est atteint, il est immédiatement écrit sur le disque. Au moment du `flush`, le dernier bloc est complété selon le `FlushMode` — rembourrage par zéro, ou relecture du secteur d'origine pour préserver ses octets de fin. Aucun allocation sur le tas sur le chemin critique.
- Lecture/écriture en streaming avec pool : `FileBufReader` et `FileBufWriter` empruntent des blocs à la demande auprès de [BufPool](https://docs.rs/hio_buf), les restituent dès vidage, et les poignées inactives n'occupent aucune mémoire.
- Zéro copie sans dépendance croisée : `send_file` n'exige que `SendFileDriver`, `AsDriverFile` et `AsDriverSock` ; il vérifie d'abord que le fichier et le socket proviennent du même pilote, puis délègue au backend pour déclencher `sendfile`, `SPLICE` ou `TransmitFile`. Le paquet ne dépend donc d'aucun paquet de protocole réseau.
- Propriété linéaire de la poignée : `close` consomme la poignée et attend la fermeture asynchrone du pilote ; la destruction libère la poignée de façon synchrone sur le thread appelant via `file_drop`, zéro allocation, et aucune dépendance à un exécuteur.

## Disposition des fichiers

- `src/error.rs` : branches `Io`, `InvalidSectorSize`, `DriverMismatch` de `FsError`, alias `Result` et conversion vers `std::io::Error`.
- `src/opt.rs` : constructeur en chaîne `OpenOpt`, couvrant lecture/écriture, création, création exclusive, troncature, ajout, écriture directe, mode sans cache et bits de permissions.
- `src/file.rs` : ouverture, transferts positionnés, lectures de remplissage et écritures de vidange, synchronisation, troncature, réservation, conseils, métadonnées et fermeture de `File`.
- `src/op.rs` : fonctions libres pour la lecture/écriture de fichiers entiers et la gestion de répertoires, recevant un pilote et un chemin.
- `src/sched.rs` : `IoSched`, `IoPermit`, `IoPermitFut` et `DEFAULT_MAX_INFLIGHT_COST`, limitant les octets en vol par catégorie d'I/O.
- `src/buf_io/` : `DirectBufWriter`, `FlushMode`, `FileBufReader` et `FileBufWriter`, avec boucle de réessai et de mise en tampon après interruption, partagée.
- `src/ext.rs` : opérations étendues sous la fonctionnalité `ext`, incluant les horodatages, l'inœud, le verrouillage par intervalle, les liens durs et les liens symboliques.
- `src/watch.rs` : `FileWatch` sous la fonctionnalité `watch`, restreignant la surveillance de répertoire à un nom de fichier unique.
- `src/send_file.rs` : `send_file` et `send_file_fallback`.
- `examples/fs_direct.rs` : démonstration complète d'écriture non tamponnée de fragments de taille impaire, suivie d'une relecture et vérification via le lecteur par pool.

## Utilisation et interface

L'exemple complet et exécutable ci-dessous correspond à `examples/fs_direct.rs` :

```rust
//! Écrire des fragments de longueur impaire dans un fichier non tamponné via un écrivain aligné sur les secteurs, puis les relire à l'aide d'un lecteur poolé.
//!
//! L'arrière-plan simulé conserve l'exemple entier en mémoire, si bien qu'il s'exécute dans n'importe quel environnement sans manipuler de descripteurs réels. Chaque future est piloté
//! par une petite boucle ci-dessous, sans recours à une crate d'exécution.

use std::{
  future::Future,
  io,
  path::Path,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_buf::BufPool;
use hio_fs::{DirectBufWriter, File, FileBufReader, FlushMode, OpenOpt, read as read_all};
use hio_mock::MockDriver;
use hio_trait::DriverCfg;

/// Taille des fragments transmis à l'écrivain, toutes non alignées sur les secteurs.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Répertoire de destination de l'écriture de l'exemple.
const DIR: &str = "/demo";

/// Interroge `fut` entre les étapes de la boucle, le pilotant jusqu'à son achèvement.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    driver.tick();
  }
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  // Avant que l'arrière-plan n'ait déclaré son support, l'arrière-plan simulé refuse l'ouverture non tamponnée.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Des fragments de taille quelconque, concaténés en streaming pour former des secteurs entiers.
  let chunk_li: Vec<Vec<u8>> = CHUNK_LEN_LI
    .iter()
    .enumerate()
    .map(|(idx, &len)| vec![idx as u8 + 1; len])
    .collect();
  let file = block_on(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(true)
      .open(&path),
  )?;
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ZeroPad);
  // Réduire le bourrage de zéros du dernier secteur à la longueur logique.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Relire en une passe via un bloc du pool, pour obtenir exactement ces octets.
  let expect: Vec<u8> = chunk_li.concat();
  let file = block_on(&driver, File::open(Rc::clone(&driver), &path))?;
  let mut reader = FileBufReader::new(file, Rc::new(BufPool::new()));
  let mut got = vec![0u8; expect.len()];
  block_on(&driver, reader.read_exact(&mut got))?;
  block_on(&driver, reader.close())?;

  assert_eq!(got, expect, "the pooled reader must reproduce the payload");
  let stored = block_on(&driver, read_all(&driver, &path))?;
  println!("read {} bytes back through the pooled reader", got.len());
  println!("stored length on the file is {}", stored.len());
  Ok(())
}
```

## Interface

### Ouverture

Chaque méthode de `OpenOpt` consomme et renvoie le constructeur ; `open` emprunte le constructeur pour effectuer l'ouverture. `direct(true)` exige que le backend active nativement le transfert non tamponné ; si le périphérique ne peut pas y répondre, l'ouverture échoue directement plutôt que de revenir silencieusement au cache de pages, si bien que le chemin de dégradation côté appelant est toujours atteignable.

```rust
let file = OpenOpt::new(driver)
  .read(true)
  .write(true)
  .create_new(true)
  .direct(true)
  .mode(0o640)
  .open("payload.bin")
  .await?;
```

`raw_opt` récupère le `hio_trait::OpenOpt` sous-jacent, et `driver` récupère le pilote lié.

### Transferts positionnés et gouvernance du stockage

`File::read_at` et `write_at` effectuent chacun un transfert et renvoient le nombre d'octets réellement transférés ainsi que le tampon. `read_exact_at` et `write_all_at` itèrent en interne, ne passant à chaque tour qu'un segment non encore traité à une vue du même tampon, sans aucune copie d'octeurs. `readv_at` et `writev_at` exigent que le pilote implémente `FsExtDriver`, acceptent des tampons scatter-gather et s'invoquent en `&self` ; `read_to_end(off, prealloc_max)` lit de l'offset indiqué jusqu'à la fin du fichier.

`sync_data`, `sync_barrier`, `sync_all` correspondent à trois niveaux de persistance ; `set_len` tronque ou étend, `allocate` réserve de l'espace sans allonger le fichier, `advise` indique le mode d'accès, `stat` lit les métadonnées, `close` consomme la poignée et attend sa libération ; la destruction la restitue de manière synchrone via `file_drop`, aucune des deux voies ne fuit de descripteur.

`File::open` ouvre en lecture seule, `File::create` ouvre en écriture avec troncature, et `File::from_raw` reprend un gestionnaire déjà ouvert par le backend.

### Ordonnancement de l'I/O

`IoSched` limite les octets en vol selon `IoClass` et `IoOpKind` ; les demandes dépassant le budget sont d'abord suspendues, puis relâchées quand les I/O achevés restituent leur quota.

- `new(max_inflight_cost)` et `with_default` créent l'ordonnanceur ; `DEFAULT_MAX_INFLIGHT_COST` vaut 4 Mo.
- `acquire` renvoie un `IoPermitFut` ; une fois le `IoPermit` attendu, l'opération peut être lancée.
- `read_at`, `write_at`, `readv_at` et `writev_at` exécutent les transferts à décalage correspondants dans les limites autorisées. Les quatre ne prennent en charge que `&File<D>`, et les opérations de lecture/écriture à des décalages différents sur le même descripteur peuvent être effectuées en parallèle ; `readv_at` et `writev_at` requièrent en outre `FsExtDriver`.
- `set_share`, `share` et `set_class_cfg` ajustent les parts et les paramètres de coût de chaque catégorie d'I/O.

### Opérations étendues

Une fois `ext` activé, `hio_fs::ext` fournit `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` et `unsafe fn from_raw`. Le verrouillage par intervalle et les opérations de lien exigent `FsExtDriver`.

Une fois `watch` activé, `FileWatch::open` reçoit le pilote, le chemin et un `WatchFilter` ; `next` écrit les événements de répertoire dans le `Vec<DirEvent>` fourni par l'appelant et `close` libère la surveillance.

### Écriture par secteur

`DirectBufWriter::new` utilise des secteurs de 4 Ko ; `with_sector` accepte toute puissance de deux supérieure ou égale à 4 Ko, et une valeur invalide renvoie `FsError::InvalidSectorSize`.

`write` accepte une tranchée de longueur arbitraire ; dès qu'un secteur complet est atteint, il est écrit sur le disque. `flush` complète le dernier bloc, et l'écriture peut se poursuivre ; `close` complète, tronque au besoin à la longueur écrite et ferme. En cas d'échec d'écriture, le secteur reste en attente en interne ; le prochain `write` ou `flush` le réessaie d'abord, l'appelant n'a pas à le soumettre à nouveau.

`flush_mode` choisit la méthode de complétion : `FlushMode::ZeroPad` effectue un simple rembourrage par zéro, tandis que `FlushMode::ReadModifyWrite` relit d'abord le secteur d'origine pour préserver les octets déjà écrits au-delà de la fin logique. `sync_on_flush` fait passer chaque écriture jusqu'au cache d'écriture du périphérique. `exact_len` impose que la longueur du fichier égale la longueur logique écrite, n'entrant en jeu qu'en mode rembourrage par zéro — le lecture-modification-écriture vise précisément à préserver la fin du secteur.

### Lecture/écriture streaming par pool

`FileBufReader::new` utilise des blocs de 64 Ko ; `with_class` précise le `SizeClass`. `fill_buf` emprunte la fenêtre courante, `consume` restitue le préfixe consommé, et `read` et `read_exact` copient directement dans la tranchée de l'appelant. Dès que la fenêtre est vide, le tampon est immédiatement restitué ; `release_idle` rend également au pool la fenêtre non encore entièrement lue, et rétrograde le décalage fichier sur les octets non lus, qui seront récupérés à la lecture suivante.

L'usage de `FileBufWriter::new` et de `with_class` est identique. `write_all` tamponne les octets dans un bloc du pool ; une fois le bloc complet, il est soumis. `flush` soumet les octets restants et restitue le tampon. Une lecture courte reprend au point d'arrêt ; `Interrupted` est réessayé en interne, et le bloc tampon n'est pas réemprunté pour autant.

Pour un fichier non tamponné, utilisez `DirectBufWriter` : l'écrivain par pool peut, au moment du `flush`, soumettre une longueur inférieure à un secteur.

### Transfert de fichier sans copie

`send_file` accepte un `AsDriverFile` et un `AsDriverSock` ; après avoir vérifié qu'ils appartiennent au même pilote, il enchaîne des transferts noyau dans une boucle jusqu'à ce que la longueur demandée soit transmise ou que la fin de fichier soit atteinte, et renvoie le nombre d'octets réellement transférés.

`send_file_fallback` cible les transferts ne disposant que de `AsyncWriteRent` : il emprunte des blocs de 64 Ko au pool, écrit à la volée dès la lecture, et restitue le bloc après chaque soumission. L'étendue writable de chaque lecture est resserrée à l'intervalle demandé ; le pilote ne lit pas au-delà.

### Opérations libres

`read` lit l'ensemble du fichier, `write` remplace l'ensemble du fichier, `metadata` lit les métadonnées du chemin ; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` et `read_dir` correspondent aux opérations de répertoire du même nom, et `list_file_li` ne renvoie que les noms des fichiers ordinaires du répertoire.

## Détails de l'évaluation des performances

${ ./bench/detail.md }
