# hio_linux_sys

La base de primitives de sistema exclusives de Linux per a l'execució de hio, compartida pel dorsal de completament `io_uring` i el dorsal de llestesa `epoll`: detecció de topologia, rellotge monòton, TLS de nucli, escaneig massiu de directoris, derivació de processos, memòria compartida anònima, motor de senyals, i vigilància de fitxers i processos basada en `inotify` i `pidfd`.

Els dos dorsals de Linux tenen mecanismes de completament diferents, però les crides de sistema subjacents són gairebé idèntiques. Aquestes primitives es concentren en un sol lloc; els dorsals només mantenen el bucle d'esdeveniments i l'enllaç del contracte, i les diferències de nucli s'expressen mitjançant `cfg` i control de característiques.

## Característiques principals

- Topologia llegida en un sol pas: `probe_cpu_li` només llegeix la màscara d'affinitat i les propietats de sysfs informades pel nucli; les restriccions de cpuset del contenidor i `taskset` són vàlides per defecte; les grans i petites nuclis, els nodes NUMA i els grups SMT de mateix nucli s'analitzen conjuntament; `LinuxTopo` i `LinuxClock` implementen directament `Topology` i `Clock`.
- Separació d'encobrament de nucli i rellotge: `pin_current` configura la màscara d'affinitat i la política de memòria, `confine_current` restringeix el fil a un conjunt de CPUs conservant l'elasticitat de programació, `pin_verify` verifica que el fil actual estigui només lligat al CPU objectiu, i `mono_now_ns` llegeix `CLOCK_MONOTONIC` en nanosegons.
- Mapeig fidel del TLS del nucli a l'ABI del nucli: `TlsCryptoInfo` i les tres estructures de claus de registre es disposen byte a byte segons `linux/tls.h`; la mida, l'alineament i el desplaçament es verifiquen mitjançant assercions en temps de compilació, i els bytes de les claus s'esborren amb escriptures `volatile` durant la destrucció. `probe_kernel_tls` emmagatzema en memòria cau un únic resultat de detecció per procés; `install_ktls_stream` rebutja els descriptors que no siguin de flux i després delega a `install_ktls_key`. En cas d'èxit, s'intenta activar `TLS_TX_ZEROCOPY` (al nucli, `TLS_TX_ZEROCOPY_RO`, 5.19+) i `TLS_RX_EXPECT_NO_PAD` (6.0+); si el nucli antic ho rebutja, no afecta la instal·lació.
- Motor de senyals a nivell de procés: el gestor `sigaction` només incrementa un comptador generacional sense pany i escriu al descriptor de despertador registrat; `LinuxSignalState` reté la lliurament per generació al bit pendient, i la instal·lació `0 -> 1` i la restitució `1 -> 0` comparteixen un únic tractament de procés.
- Escaneig d'un directori en una sola passada: `read_dir_bulk` itera `getdents64` sobre un únic descriptor de directori i completa les metadades de cada entrada amb `statx` sobre el mateix descriptor; en nuclis antics, retrocedeix a `fstatat`. El búfer per lots es reutilitza com a variable local de fil i només s'al·loca i s'inicialitza a zero la primera vegada. `volume_info` determina l'espai disponible i la distinció entre majúscules i minúscules mitjançant `statfs` i `FS_IOC_GETFLAGS`.
- Derivació de processos sense condicions de carrera: la cerca de camí, la fusió de l'entorn, la codificació de paràmetres, la validació de descriptors heretats i la connexió dels fluxos estàndard es fan abans de `fork`; el procés fill només utilitza crides de sistema segures per a senyals asíncrons, i el fracàs de `execve` es retorna mitjançant un tub d'error close-on-exec i es recull el fill.
- Memòria compartida anònima sel·lada: `shm_create` assigna mitjançant `memfd_create` i la sela amb `F_SEAL_SHRINK`, evitant conflictes de nom a `/dev/shm` i residus de fallada; `shm_from_raw` verifica la validesa del descriptor abans de prendre'n la propietat.
- Escolta d'un únic descriptor: `LinuxDirWatch` només manté un descriptor `inotify` no bloquejant i un identificador de vigilància del nucli; els noms dels esdeveniments s'analitzen segons els bytes originals; `open_pidfd` i `reap_pidfd` esperen la sortida dels processos fills mitjançant `pidfd`, i en nuclis antics es recorre a `waitpid`. Les múltiples esperes sobre el mateix manipulador es registren per separat; en cancel·lar-ne una, només es revoca el registre corresponent a aquella espera; quan el traspàs de la capacitat de sondeig encara no s'ha completat, el control es transmet al següent esperador actiu segons el testimoni registrat.

## Control de característiques

| Nom de característica | Activació conjunta | Nova capacitat                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Funcionalitat predeterminada buida | Cap              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) i mòdul `topo` (topologia, vinculació a nuclis, `parse_cpu_list`, rellotge monòton) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Cap               | Mòdul `ktls`: `SOL_TLS`, `TCP_ULP`, constants `TLS_*`, estructures de claus de registre, `probe_kernel_tls`, `install_ktls_stream` i `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` i `POSIX_SUPPORTED` reexportat                    |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

En

## Disposició de fitxers

- `src/lib.rs`: organització de mòduls i control de característiques.
- Màscara d’afinitat, anàlisi de nuclis grans i petits i NUMA de sysfs, vinculació a nuclis, `parse_cpu_list` sense assignacions en una sola passada, CPU actual, `LinuxTopo`, `LinuxClock` i `mono_now_ns`.
- `src/eventfd.rs`: creació i buidat del comptador de despertador compartit pels dos dorsals de Linux.
- `src/volume.rs`: geometria de blocs de la unitat i detecció de plegament de majúscules/minúscules, compartit entre l'escaneig massiu de directoris i les instantànies de muntatge.
- Constants de TLS del nucli, estructura de claus de registre, `probe_kernel_tls`, `install_ktls_stream` i `install_ktls_key` (funcionalitat `ktls`).
- `src/signal.rs`: gestor `sigaction`, llocs de descriptor de despertador, registre a nivell de procés i mànigues de senyals (característica `signal`).
- `src/fs_bulk.rs`: escaneig massiu amb `getdents64` i metadades `statx` (característica `fs`).
- `src/proc.rs`: derivació `fork`/`execve` sense condicions de carrera, llista blanca de descriptors i lliurament de senyals (característica `proc`).
- `src/shm.rs`: assignació, importació i mapeig de memòria compartida sel·lada amb `memfd` (característica `shm`).
- `src/watch.rs`: monitorització de directoris amb `inotify`, espera de sortida de procés amb `pidfd` i màscara de sondeig de descriptors raw (tret `watch`); `drive_dir_watch`, `wait_proc_exit` i `wait_raw_fd` unifiquen les diferències restants en el flux d'espera dels dos backends de Linux.
- Instantània de `/proc/self/mountinfo`, diferència ordenada i monitoratge de muntatges amb `LinuxMountWatch` (funcionalitat `watch`).

## Ús i interfície

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Només retorna els nuclis lògics permesos per la màscara d'affinitat del nucli; el cpuset del contenidor i taskset són vàlids per defecte.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Lliga el fil actual i verifica amb rellegida.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Rellotge monòton en nanosegons; l'origen és arbitrari; només es pot comparar amb lectures del mateix rellotge.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologia i rellotge

`probe_cpu_li` retorna els nuclis lògics permesos; `LinuxTopo` i `LinuxClock` implementen respectivament `Topology` i `Clock`. `pin_current` lliga el fil, `confine_current` restringeix el fil a un conjunt de nuclis conservant l'elasticitat de programació, i `pin_verify` verifica amb rellegida.

### TLS de nucli

`TlsCryptoInfo` i les claus de registre d’enviament i recepció segueixen la disposició de `linux/tls.h`; `probe_kernel_tls` emmagatzema en memòria cau el resultat d’una única detecció, i `install_ktls_stream` primer valida el descriptor de flux abans que `install_ktls_key` instal·li la clau al sòcol.

### Vigilància de directoris i processos

`LinuxDirWatch::open` crea una escolta `inotify`, i `drain_event_li` analitza els esdeveniments segons els bytes originals; `open_pidfd` i `reap_pidfd` esperen la sortida dels processos fills, i en nuclis antics es recorre a `waitpid`. Quan es tanca un manipulador que està sondejant un descriptor compartit, rep una notificació de desvetllament i retorna l'estat de tancament; la cancel·lació de la vigilància del nucli es produeix abans que qualsevol callback de desvetllament, i tornar a obrir l'escolta sobre el mateix camí dins del callback manté la vigència de la vigilància.

### Memòria compartida

`shm_create` assigna amb `memfd_create` i sela amb `F_SEAL_SHRINK`; `shm_from_raw` verifica la validesa abans de prendre el descriptor.
