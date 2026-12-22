# hio_linux_sys

Fondamenta di primitivi di sistema esclusivamente per Linux per il runtime hio, condivise tra il backend di completamento `io_uring` e il backend di readiness `epoll`: rilevamento della topologia, clock monotono, TLS di kernel, scansione batch di directory, fork di processi, memoria condivisa anonima, motore di segnali e monitoraggio di file e processi basato su `inotify` e `pidfd`.

I due backend Linux hanno meccanismi di completamento diversi, ma le syscall sottostanti sono pressoché identiche. Centralizzare questi primitivi in un unico punto consente ai backend di mantenere solo il ciclo di eventi e l'adesione ai contratti, mentre le differenze tra kernel vengono espresse tramite `cfg` e feature gate.

## Caratteristiche principali

- Lettura topologica in un solo passaggio: `probe_cpu_li` legge solo la mask di affinità riportata dal kernel e gli attributi sysfs; i vincoli di cpuset di container e `taskset` sono efficaci per natura; core grandi/piccoli, nodi NUMA e gruppi SMT vengono analizzati insieme, e `LinuxTopo` e `LinuxClock` implementano direttamente `Topology` e `Clock`.
- Separazione tra pinning e clock: `pin_current` imposta la mask di affinità e la policy di memoria, `confine_current` confina il thread su un insieme di CPU preservando l'elasticità di scheduling, `pin_verify` verifica che il thread corrente sia vincolato solo alla CPU di destinazione, `mono_now_ns` legge i nanosecondi di `CLOCK_MONOTONIC`.
- Mappatura trasparente del TLS del kernel sull'ABI del kernel: `TlsCryptoInfo` e le tre strutture delle chiavi di registrazione sono disposte byte per byte secondo `linux/tls.h`; dimensioni, allineamenti e offset sono verificati tramite asserzioni a tempo di compilazione, e i byte delle chiavi vengono azzerati con scrittura volatile alla distruzione. `probe_kernel_tls` memorizza in cache una sola volta il risultato della rilevazione all'interno del processo; `install_ktls_stream` rifiuta i handle non orientati al flusso e delega a `install_ktls_key`, che in caso di successo tenta di abilitare `TLS_TX_ZEROCOPY` (nel kernel `TLS_TX_ZEROCOPY_RO`, da 5.19 in poi) e `TLS_RX_EXPECT_NO_PAD` (da 6.0 in poi); il rifiuto da parte di kernel più vecchi non pregiudica l'installazione.
- Motore di segnali a livello di processo: il handler `sigaction` incrementa solo un contatore di generazione lock-free e scrive nel wakeup descriptor già registrato; `LinuxSignalState` lancia in latch la consegna alla generazione corrente sul bit pending; l'installazione `0 -> 1` e il ripristino `1 -> 0` condividono un'unica disposizione a livello di processo.
- Scansione della directory in un solo passaggio: `read_dir_bulk` esegue in loop `getdents64` su un unico descrittore di directory; per ogni voce completa i metadati con `statx` sullo stesso descrittore, con fallback a `fstatat` sui kernel più vecchi; il buffer per le operazioni in batch viene riutilizzato a livello di thread, allocato e azzerato solo alla prima chiamata. `volume_info` determina lo spazio disponibile e la case folding tramite `statfs` e `FS_IOC_GETFLAGS`.
- Fork di processo senza race: ricerca del percorso, merging dell'ambiente, encoding dei parametri, validazione dei descrittori ereditati e wiring dei flussi standard avvengono prima di `fork`; il figlio esegue solo syscall async-signal-safe, un fallimento di `execve` viene restituito tramite un pipe di errore close-on-exec e il figlio viene reaped.
- Memoria condivisa anonima sigillata: `shm_create` alloca con `memfd_create` e la sigilla con `F_SEAL_SHRINK`, evitando conflitti di naming su `/dev/shm` e residui da crash; `shm_from_raw` verifica la validità del descrittore prima di assumerne la ownership.
- Ascolto a descrittore singolo: `LinuxDirWatch` mantiene un unico descrittore `inotify` non bloccante e un identificativo di watch del kernel; i nomi degli eventi vengono analizzati in base ai byte grezzi. `open_pidfd` e `reap_pidfd` attendono l'uscita dei processi figli tramite `pidfd`, con fallback a `waitpid` sui kernel più vecchi. Più attese sullo stesso handle vengono registrate ciascuna in modo indipendente; l'annullamento revoca solo la registrazione corrente. Se la transizione della leadership del polling non è ancora completata, il controllo viene ceduto al successivo waiter attivo in base al token registrato.

## Feature gate

| Feature    | Attiva anche     | Nuove capacità                                                                                 |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Funzionalità predefinita vuota | Nessuna              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) e modulo `topo` (topologia, binding dei core, `parse_cpu_list`, clock monotono) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Nessuna               | Modulo `ktls`: costanti `SOL_TLS`, `TCP_ULP`, `TLS_*`, strutture delle chiavi di registrazione, `probe_kernel_tls`, `install_ktls_stream` e `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` e `POSIX_SUPPORTED` riesportato                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

Per i target non Linux non viene compilato alcun modulo; il crate può comunque essere costruito normalmente, facilitando l'analisi a fette dell'intero workspace.

## Layout dei file

- `src/lib.rs`: organizzazione dei moduli e feature gate.
- `src/topo.rs`: maschere di affinità, parsing di sysfs per core grandi/piccoli e NUMA, binding dei core, `parse_cpu_list` in un solo passaggio senza allocazioni, CPU corrente, `LinuxTopo`, `LinuxClock` e `mono_now_ns`.
- `src/eventfd.rs`: creazione e drain del contatore di wakeup condiviso dai due backend Linux.
- `src/volume.rs`: geometria dei blocchi del volume e rilevamento della case folding, condivisa tra scansione batch di directory e snapshot dei mount.
- `src/ktls.rs`: costanti del TLS del kernel, strutture delle chiavi di registrazione, `probe_kernel_tls`, `install_ktls_stream` e `install_ktls_key` (funzionalità `ktls`).
- `src/signal.rs`: handler `sigaction`, slot del descrittore di wakeup, registro a livello di processo e handle di segnale (feature `signal`).
- `src/fs_bulk.rs`: scansione batch con `getdents64` e metadati `statx` (feature `fs`).
- `src/proc.rs`: fork/execve senza race, whitelist dei descrittori e consegna di segnali (feature `proc`).
- `src/shm.rs`: alloc, import e mapping di memoria condivisa sigillata con `memfd` (feature `shm`).
- `src/watch.rs`: monitoraggio delle directory tramite `inotify`, attesa della terminazione del processo tramite `pidfd` e maschera di polling del descrittore grezzo (feature `watch`); `drive_dir_watch`, `wait_proc_exit` e `wait_raw_fd` raccolgono le sole differenze rimaste nei flussi di attesa tra i due backend Linux.
- `src/mount.rs`: snapshot di `/proc/self/mountinfo`, diff ordinato e ascolto dei montaggi tramite `LinuxMountWatch` (funzionalità `watch`).

## Utilizzo e interfaccia

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Restituisce solo i core logici consentiti dalla mask di affinità del kernel; i vincoli di cpuset di container e taskset sono efficaci per natura.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Pina il thread corrente ed esegue una verifica di lettura.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Clock monotono in nanosecondi; origine arbitraria, confrontabile solo con letture dello stesso clock.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologia e clock

`probe_cpu_li` restituisce i core logici consentiti; `LinuxTopo` e `LinuxClock` implementano rispettivamente `Topology` e `Clock`. `pin_current` pina il thread, `confine_current` lo confina su un insieme di core preservando l'elasticità di scheduling, `pin_verify` esegue una verifica di lettura.

### TLS di kernel

`TlsCryptoInfo` e le chiavi di registrazione per invio/ricezione sono disposte secondo `linux/tls.h`; `probe_kernel_tls` memorizza in cache una sola volta il risultato della rilevazione; `install_ktls_stream` verifica prima che l'handle sia orientato al flusso, per poi delegare a `install_ktls_key` l'installazione della chiave sul socket.

### Monitoraggio di directory e processi

`LinuxDirWatch::open` crea l'ascolto `inotify`; `drain_event_li` analizza gli eventi in base ai byte grezzi. `open_pidfd` e `reap_pidfd` attendono l'uscita dei processi figli, con fallback a `waitpid` sui kernel più vecchi. Quando un handle che sta effettuando il polling su un descrittore condiviso viene chiuso, riceve un risveglio e restituisce lo stato di chiusura; la disattivazione dell'ascolto del kernel avviene prima di qualsiasi callback di risveglio, e la riattivazione dell'ascolto sullo stesso percorso all'interno del callback resta valida.

### Memoria condivisa

`shm_create` alloca con `memfd_create` e sigilla con `F_SEAL_SHRINK`; `shm_from_raw` verifica la validità del descrittore prima di assumerne il possesso.
