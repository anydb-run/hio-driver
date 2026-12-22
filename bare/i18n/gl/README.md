# hio_bare

Backend de máquina nua e unikernel de hio. Substitúe as chamadas ao sistema operativo por un `BarePlatHook` fornecido polo código a nivel de placa: reloxo monótono, suspensión longa mediante `wfi` e interrupcións entre núcleos, ademais de dous aneis de finalización para dispositivos de bloques e tarxetas de rede. As capacidades de dominio —enumeración de volumes, escucha de montaxes, memoria compartida, illamento de tarefas, consola e sinais— conéctanse mediante ganchos de dominio enchufables, sen necesidade de meter todos os dispositivos na mesma interface.

O dispositivo só depende de `core` e `alloc`, e compílase directamente en `target_os = "none"`. A presentación segue sendo responsabilidade do fío de bucle: o tempo de execución retira descritores da cola de presentación e programa o dispositivo; cando o dispositivo remata, rechea na cola de remate do gancho un `BareDoneItem`. O gancho só realiza operacións no lado da interrupción sen asignación nin bloqueos. Os ganchos de dominio execútanse de forma síncrona no núcleo propiedade; poden retener brevemente o pestelo da placa, pero non poden bloquear nin dormidir.

## Características principais

- Dúas colas de presentación e dúas colas de remate: as peticións de dispositivo de bloque e de rede fanse fila por separado; o código de placa retira descritores segundo a cola, e no lado da interrupción rechea o remate segundo a chave do chan.
- Crecemento da táboa de chans a demanda: ao iniciar o dispositivo non se reservan chans; a capacidade crece por páxinas no primeiro escribio ata o límite `sq_cap`, e o enderezo do chan mantense estable durante todo o ciclo de vida do descritor.
- Xeral para evitar a reutilización: ao liberar un chan, incrémase o xeral; un remate tardío despois dunha cancelación de tarefa considérase obsoleto porque o xeral non coincide, polo que non impacta nun chan reutilizado.
- Activación sen perda: o código de activación e o contador de finalización introdúcense nun `AtomicU64`, mediante unha única CAS reclámase a notificación e avánsase a xeración; antes de durmir, compróbase na mesma rexión crítica; as esperas longas combínanse con `wfi` e interrupcións entre núcleos.
- Características ortogonais: `fs`, `net`, `watch`, `shm`, `proc`, `tty` e `signal` son independentes entre si; por defecto todas están desactivadas, e poden combinarse libremente para compilar en `aarch64-unknown-none` e `x86_64-unknown-none`.
- Ganchos de dominio enchufables: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` móntanse mediante `BareDriver::set_*_hook`; cando falta un gancho, a capacidade correspondente devolve `Unsupported` e `cap()` tamén desactiva esa capacidade.
- Verificación de propiedade dos manipulos: os manipulos de monitor de montaxes e de monitor de sinais levan un identificador de propiedade; se se entrega a outro dispositivo, devólvese `InvalidInput` e non se manipulan chans alleos.
- Sen dependencias da biblioteca estándar: os erros internos dos controladores implementan `Display` escrito a man e convértenos en `hio_trait::IoError`, preservando os códigos de estado orixinais do dispositivo; os ganchos de dominio devolven directamente `IoResult`, e as interfaces públicas non expoñen as enumeracións de erro internas.

## Control de características

| Nome da característica | Activadas conxuntamente | Capacidades engadidas |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Baleiro por defecto | Ningunha | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` e `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Ningunha | `ShmDriver`, `BareShmRegion`, `BareShmHook` e constantes de aliñamento |
| `proc` | Ningunha | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` só se introduce nas porcións que precisan unha táboa de slots reciclables; `shm` e `proc` son asumidos por completo polos ganchos de dominio e non incorporan esa dependencia.

## Disposición de ficheiros

| Ficheiro                     | Contido                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Exportacións de módulos e interface pública.                                                 |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` e o portable `BareNullHook`.           |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, cola de descritores e táboa de slots que medra baixo demanda. |
| `src/future.rs`          | Tarefas operativas que agardan o remate: estado, resultado de lonxitude fixa, búfer de lectura e búfer de escrita.                 |
| `src/error.rs`           | Clasificación de erros internos e decodificación do estado de remate.                                         |
| `src/event_queue.rs`     | Cola de eventos compartida entre montaxes, directorios e consola.                                   |
| `src/op.rs`              | Códigos de operación do descritor, bits de opcións e bits de bandeira de remate.                                   |
| `src/fs.rs`              | Implementación de `FsDriver` e `BareFile`.                                       |
| `src/fs_bulk.rs`         | Implementación de `FsBulkDirDriver`: directorio por lotes e información de volumes.                           |
| `src/net.rs`             | Implementación de `NetDriver`, `BareSock`, `BareUnboundSock` e `BareBufPool`.    |
| `src/watch.rs`           | Implementación de `WatchDriver`, `BareDirWatch` e cola de eventos de directorio.                  |
| `src/mount.rs`           | Implementación de `MountWatchDriver`, `BareMountWatch` e cola de eventos de inserción/extracción en quente.         |
| `src/shm.rs`             | Implementación de `ShmDriver` e `BareShmRegion`.                                 |
| `src/proc.rs`            | Implementación de `ProcSpawnDriver` e consulta do estado de remate.                               |
| `src/tty.rs`             | Implementación de `TtyDriver`, `BareRawGuard` e cola de eventos da consola.                  |
| `src/signal.rs`          | Implementación de `SignalDriver`, `BareSignal` e envío mediante mapa de bits de interrupción.                   |
| `tests/bare_sim.rs`      | Simulación determinista: inxección de remates, interrupcións entre núcleos, tempo esgotado e cancelación.                         |
| `tests/bare_ext_sim.rs`  | Simulación de ganchos de dominio: enumeración de volumes, montaxes, páxinas compartidas, procesos, consola e sinais.             |

## Uso e interface

O código de placa implementa primeiro o gancho e despois entrega o dispositivo ao fío de bucle:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Esbo do gancho de placa: cada método le ou impulsa o hardware correspondente.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Lectura do temporizador da placa
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Reverificar o xeral de despertar e despois wfi ou hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Disparar interrupción entre núcleos
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Mover os remates de bloque pendentes a out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Mover os remates de rede pendentes a out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // O fío de bucle retira primeiro os descritores temporais, programa o dispositivo con eles e despois agarda o remate ou un despertar inter-core.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programar o dispositivo de bloque con item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` acepta `Arc<dyn BarePlatHook>`; o código de placa pode retener un manipulo do mesmo gancho para inxección de interrupcións, mentres o fío de bucle segue a manter `Rc<BareDriver>`.

### Dispositivo

- `new` / `new_on`: crea o dispositivo e o manipulo de despertar segundo `DriverCfg`; o procesador lóxico é cero por defecto.
- `with_shared_hook`: crea o dispositivo cun gancho compartido, para que o lado da placa mantña a entrada de interrupción.
- `now_ns`: le o reloxo monotónico da placa, satisfacendo simultaneamente `Clock`.
- `flush_submit`: move os descritores temporais á cola de presentación recuperable; cando `submit_all` é falso, móvense no máximo 32 a cada vez.
- `drain_blk_submit_li` / `drain_net_submit_li`: retira descritores segundo a categoría de dispositivo e devolve o número de entradas escritas.
- `submit_wait`: primeiro envía a solicitude e despois baleira os dous aneis de finalización; se non hai finalizacións, entra en `wfi` segundo o tempo de espera esgotado, e se é activada por unha interrupción entre núcleos, retorna cero.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: contadores de slots en voo, finalizacións obsoletas, orfos liberados pola finalización tras cancelación, descritores en preparación e descritores pendentes de recollida.
- `local_wake`: devolve un `BareWake` que apunta a este bucle.
- `BareQueue` distingue entre colas de envío de dispositivos de bloque e de rede; `slot_leak_cnt` informa dos slots aínda non devoltos durante a destrución do controlador, para que as probas de placa verifiquen fugas.

### Plataforma e topoloxía

- `BarePlatform<H>` implementa `Platform`: `probe_topo` devolve un `BareTopo` dun só núcleo, e `new_driver` constrúe o gancho con `H::default()`; as placas que requiran parámetros en tempo de execución usan directamente `BareDriver::new_on`.
- `BareTopo::new` (e `Default`) constrúe unha topoloxía de rendemento homoxénea dun só núcleo, `with_cpu_li` acepta a táboa de procesadores propia da placa; `pin_current` rexistra o núcleo actual, `pin_verify` verifica o rexistro.
- `BareWake` implementa `RemoteWake`: `wake` incrementa o código de activación e desencadea unha interrupción entre núcleos; `wake_from_core`, cando o núcleo orixe é o propio núcleo propietario, só establece a bandeira pendente sen desencadear a interrupción.

### Sistema de ficheiros

Activando `fs` implementase `FsDriver`, co tipo de manipulo `BareFile`, e `Cap::direct_io` é verdadeiro.

- Abrir, ler, escribir, sincronizar, axustar lonxitude, reservar por adiantado, suxestión de acceso e pechar van todos pola cola de presentación de bloque; os búferes e os camiños manténos a tarefa ata o remate.
- `file_stat` e `fs_stat` copian o `FileStat` que o dispositivo escribe dende o búfer de resultado do chan; o búfer de resultado ten 128 bytes fixos.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` e `fs_sync_dir` só rechean estado.
- `fs_read_dir` devolve `Unsupported`: os rexistros de directorio teñen nomes de ficheiro de lonxitude variable, e a ABI de descritor de lonxitude fixa non os pode representar; a placa necesita o seu propio formato de rexistro.

### Rede

Activando `net` implementase `NetDriver`.

- `sock_open` asigna un número de socket e presenta un descritor de control na cola de presentación de rede; os bits de opcións están no módulo `op`; `sock_adopt` converte un manipulo non ligado nun `BareSock` propio do bucle.
- `buf_pool_new` devolve `BareBufPool`, rexistrando o número de fragmentos e os bytes por fragmento; réxase cando o número de fragmentos ou os bytes por fragmento son cero. `ManagedBuf` é `Vec<u8>`.
- `sock_close` pasa pola cola de remate de rede; cando remata, devólvese o manipulo.

### Monitores

Activando `watch` implementase `WatchDriver`.

- `dir_watch_open` garde o camiño e os bits de filtrado, e rexeita o filtrado baleiro; a placa, ao captar un cambio de directorio no fío de bucle, chama a `inject_dir_event`; o dispositivo fixa o evento e desperta a tarefa correspondente.
- Ao deseñar un manipulo de monitor, limpánse os seus eventos e agardadores; sen unha chamada explícita a `dir_watch_close`, tampouco queda resíduo.
- `dir_watch_next` retira todos os eventos desta vixilancia nunha única chamada; a mesma vixilancia pode ser agardada por varias tarefas simultaneamente, cada agardo rexístrase de forma independente, a cancelación só elimina a súa propia entrada e non deixa eventos residuais.
- `dir_watch_close` é idempotente; os eventos despois de pechar descártanse, e as seguintes esperas devolven `Closed`.
- `proc_wait_exit` e `raw_fd_wait` percorren o anel de finalización de rede para decodificar, respectivamente, o estado de saída e as bandeiras de preparación; o manexo de escucha de descritores brutos é `BareRawHandle`. Cando un subproceso remata, a placa envía unha finalización `PROC_WAIT` ao anel de rede, sen ningún ramal de consulta sincronizada.

### Ganchos de dominio

Os ganchos de dominio gárdanse nos controladores como `&'static dyn` e móntanse con `set_*_hook`. Os ganchos non montados fan que a chamada correspondente devolva `Unsupported`, e `IoDriver::cap()` limpa o bit correspondente; a constante `CAP` segue reflectindo as características de compilación. `BareNullHook` é a implementación completamente baleira do gancho de plataforma, para probas e para o arranque de placas que aínda non teñen hardware conectado.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` e `volume_info` sustantan `FsBulkDirDriver`; `mount_list` fornece unha instantánea inicial ao monitor de montaxes. Os rexistros de directorio xéranos directamente a capa de volumes de só lectura da placa, sen pasar por descritores de bloque.
- `MountWatchDriver` (`watch`): `mount_watch_open` sementa a instantánea cos ganchos na primeira apertura; a placa usa `inject_mount_event` para informar de conexión a quente, o condutor actualiza a instantánea e desperta a todas as tarefas agardantes, o mesmo observador admite varios agardos concurrentes. Cando a acumulación dun único observador supera 8, colapsa nun `Overflow`, o chamador debería rele `mount_list` de novo. O manexo leva un identificador de propietario, ao entregalo a outro condutor devólvese `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` devolve a base mapeada directamente e o identificador físico desde un pool de páxinas físicas reservadas; o controlador valida o aliñamento e a lonxitude, e `BareShmRegion` devolve a cota mediante `shm_free` ao ser destruído. O aliñamento predeterminado é 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` admite ata 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` toma posesión dunha rexión xa transferida mediante `shm_adopt`, e por defecto devolve `Unsupported`.
- `BareProcHook`（`proc`）: `spawn` retorna o pid e os manexos das tubaxes de fluxos estándar, e `signal` envía un `ProcSignal`; cando un subproceso remata, a placa envía unha finalización `PROC_WAIT` ao anel de rede, que `proc_wait_exit` decodifica como `ProcExitStatus`.
- `BareConsoleHook` (`tty`): `info` devolve `TtyInfo`, `set_raw` devolve o estado orixinal anterior ao cambio; `BareRawGuard` restaura ese estado exactamente ao ser destruído, pode anidarse con seguridade. A placa usa `inject_tty_event` para informar de pulsacións de teclas, tecla de aborte ou cambios na dimensión da ventá, `tty_next_event` desperta a todas as tarefas agardantes, a mesma consola admite varios agardos concurrentes; o límite dun evento único é `BARE_TTY_EVENT_MAX`, os tipos de evento son `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook`（`signal`）: o manexador de interrupcións só establece un bit nun bitmap atómico, e `take_pending` baleira os pendentes nos núcleos de bucle; o controlador almacena cada sinal no manexo de escucha que o solicitou e activa a tarefa, fusionando sinais repetidas. `inject_signal` permítelle ao fío de bucle enviar directamente. O manexo de escucha tamén comprueba a propiedade; os manexos externos retornan `InvalidInput`.

## ABI do descritor

`BareSubmitItem` é un descritor de 12 campos con `#[repr(C)]` (inclúe o campo de recheo explícito `_pad`); `slot_key` cero indica só control sen recuperar remates. O módulo `op` define códigos de operación estables:

- Operacións de ficheiro 1 a 16, operacións de rede 32 e 33, operacións de monitor 48 e 49.
- `flag` transporta opcións de apertura, nivel de sincronización, suxestión de acceso ou dirección de prontitude; `handle` é un manipulo de ficheiro, socket, monitor ou proceso; `off` e `arg0`, `arg1` transportan o desprazamento e escalares adicionais; `addr` e `len` describen a entrada, e `out_addr` e `out_len` describen a saída de lonxitude fixa.

`BareDoneItem` é un rexistro de 16 bytes con `#[repr(C)]`: `slot_key` apunta ao chan, `res` son bytes, un manipulo ou un estado negativo, e `flag` é a bandeira de prontitude ou de remate. O estado negativo mapease a `IoError` conservando o código orixinal.
