# hio_linux_sys

Base de primitivas de sistema exclusivas de Linux para o tempo de execución de hio, compartida pola backend de completación de `io_uring` e pola backend de dispoñibilidade de `epoll`: sondeaxe de topoloxía, reloxo monótono, TLS de núcleo, escaneo por lotes de directorios, derivación de procesos, memoria compartida anónima, motor de sinais, así como monitorización de ficheiros e procesos baseada en `inotify` e `pidfd`.

As dúas backends de Linux teñen mecanismos de completación distintos, pero as chamadas de sistema subxacentes case son idénticas. Concentrar estas primitivas nun só lugar fai que as backends manteñan só o bucle de eventos e o enlace de contratos; as diferenzas de núcleo exprésanse mediante `cfg` e control por características.

## Características principais

- Lectura da topoloxía nunha soa pasada: `probe_cpu_li` só le a máscara de afinidade informada polo núcleo e os atributos de sysfs; as restricións de cpuset de contedores e de `taskset` téñense en conta de forma natural; os núcleos grandes e pequenos, os nós NUMA e os grupos SMT de mesmo núcleo resólvense en conxunto; `LinuxTopo` e `LinuxClock` implementan directamente `Topology` e `Clock`.
- Separación da afinidade a CPU e do reloxo: `pin_current` establece a máscara de afinidade e a política de memoria; `confine_current` limita o fío a un conxunto de CPUs mantendo a flexibilidade de planificación; `pin_verify` comprobando se o fío actual só está ligado aos CPUs obxectivo; `mono_now_ns` le `CLOCK_MONOTONIC` en nanosegundos.
- O TLS do kernel mapea o ABI do kernel tal cal: `TlsCryptoInfo` e as tres estruturas de claves de rexistro seguen a disposición byte a byte de `linux/tls.h`; o tamaño, o aliñamento e o desprazamento compróbanse mediante asercións en tempo de compilación, e os bytes das claves limpáanse a cero mediante escrituras volatile no destrutor. `probe_kernel_tls` garda en caché unha única vez o resultado da detección dentro do proceso; `install_ktls_stream` rexeita os identificadores non de fluxo e delega en `install_ktls_key`; tras o éxito, intenta activar `TLS_TX_ZEROCOPY` (no kernel, `TLS_TX_ZEROCOPY_RO`, 5.19+) e `TLS_RX_EXPECT_NO_PAD` (6.0+); que os kernels antigos os rexeitan non afecta á instalación.
- Motor de sinais a nivel de proceso: o manexador de `sigaction` só incrementa un contador de xeración sen candado e escribe no descriptor de desperte rexistrado; `LinuxSignalState` retén a entrega por xeración nun bit pendente; a instalación `0 -> 1` e a restauración `1 -> 0` comparten un único manexo a nivel de proceso.
- Escaneo dunha soa pasada do directorio: `read_dir_bulk` executa en bucle `getdents64` sobre un único descriptor de directorio e completa os metadatos de cada entrada con `statx` sobre o mesmo descriptor; nos kernels antigos recórrese a `fstatat`. O búfer por lotes reutilízase de forma local por fío e só se asigna e pon a cero na primeira vez. `volume_info` determina o espazo dispoñible e a conmutación de maiúsculas e minúsculas mediante `statfs` e `FS_IOC_GETFLAGS`.
- Derivación de procesos sen condicións de carreira: a procura de camiños, a fusión do entorno, a codificación dos argumentos, a validación dos descriptores heredados e o emparellamento dos fluxos estándar remátanse antes de `fork`; o fillo só usa chamadas de sistema seguras para sinais asíncronos; os erros de `execve` retransmítense mediante un tubo de erro con close-on-exec e recóllese o proceso fillo.
- Memoria compartida anónima sellada: `shm_create` aloca mediante `memfd_create` e sella con `F_SEAL_SHRINK`, evitando conflitos de nomenclatura en `/dev/shm` e restos tras un abono; `shm_from_raw` verifica a validez do descriptor antes de asumir a propiedade.
- Escucha dun único descritor: `LinuxDirWatch` só mantén un descritor `inotify` non bloqueante e un identificador de vixilancia do kernel; os nomes dos eventos analízanse segundo os bytes orixinais; `open_pidfd` e `reap_pidfd` agardan a saída dos procesos fillos mediante `pidfd`, e nos kernels antigos recaen en `waitpid`. As múltiples agardas sobre o mesmo manexo rexístranse por separado; a cancelación só revoca a rexistración da agarda actual; cando a transferencia da autoridade de sondeo non se completou, transfírese ao seguinte agardante activo segundo o token rexistrado.

## Control por características

| Nome da característica | Actívase xunto  | Capacidade engadida                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Característica baleira por defecto | Ningunha              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) e módulo `topo` (topoloxía, vinculación a núcleos, `parse_cpu_list`, reloxo monótono) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Ningunha               | Módulo `ktls`: constantes `SOL_TLS`, `TCP_ULP`, `TLS_*`, estruturas de claves de rexistro, `probe_kernel_tls`, `install_ktls_stream` e `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create` e `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab` e `parking_lot` | `LinuxSignal`, `LinuxSignalState` e `POSIX_SUPPORTED` reexportado                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

Os obxectivos non Linux non compilan ningún módulo; a crate aínda se pode construír con normalidade, o que facilita a inspección por fatias de todo o espazo de traballo.

## Disposición de ficheiros

- `src/lib.rs`: organización de módulos e control por características.
- `src/topo.rs`: máscaras de afinidade, análise de núcleos grandes e pequenos e NUMA mediante sysfs, vinculación a núcleos, `parse_cpu_list` sen asignacións nunha soa pasada, CPU actual, `LinuxTopo`, `LinuxClock` e `mono_now_ns`.
- `src/eventfd.rs`: creación e esvaziado do contador de desperte compartido entre as dúas backends de Linux.
- `src/volume.rs`: xeometría de blocos de volume e detección de rebatido de maiúsculas/minúsculas, compartidos polo escaneo por lotes de directorios e os instantes de montaxe.
- `src/ktls.rs`: constantes do TLS do kernel, estruturas de claves de rexistro, `probe_kernel_tls`, `install_ktls_stream` e `install_ktls_key` (característica `ktls`).
- `src/signal.rs`: manexador de `sigaction`, slots de descriptores de desperte, rexistro a nivel de proceso e mans de sinais (característica `signal`).
- `src/fs_bulk.rs`: escaneo por lotes con `getdents64` e metadatos de `statx` (característica `fs`).
- `src/proc.rs`: derivación sen condicións de carreira mediante `fork`/`execve`, lista branca de descriptores e entrega de sinais (característica `proc`).
- `src/shm.rs`: aloctación, importación e mapeo da memoria compartida sellada con `memfd` (característica `shm`).
- `src/watch.rs`: vixilancia de directorios con `inotify`, agardo pola saída do proceso con `pidfd` e máscara de sondeo de descriptor en bruto (característica `watch`); `drive_dir_watch`, `wait_proc_exit` e `wait_raw_fd` unifican as únicas diferenzas restantes nos fluxos de agardo entre os dous backends de Linux.
- `src/mount.rs`: instantánea de `/proc/self/mountinfo`, diferenza ordenada e vixilancia de montaxes mediante `LinuxMountWatch` (característica `watch`).

## Uso e interface

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Devolve só os núcleos lóxicos permitidos pola máscara de afinidade do núcleo; as restricións de cpuset de contedores e taskset téñense en conta de forma natural.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Liga o fío actual e verifica por lectura.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Reloxo monótono en nanosegundos; o orixe é arbitrario; só comparable con lecturas do mesmo reloxo.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topoloxía e reloxo

`probe_cpu_li` devolve os núcleos lóxicos permitidos; `LinuxTopo` e `LinuxClock` implementan respectivamente `Topology` e `Clock`. `pin_current` liga o fío; `confine_current` limita o fío a un conxunto de núcleos mantendo flexibilidade de planificación; `pin_verify` verifica por lectura.

### TLS de núcleo

`TlsCryptoInfo` e as claves de rexistro de envío e recepción seguen a disposición de `linux/tls.h`; `probe_kernel_tls` garda en caché unha única vez o resultado da detección, e `install_ktls_stream` primeiro comprueba que o identificador sexa de fluxo e, a continuación, `install_ktls_key` instala a clave no socket.

### Monitorización de directorios e procesos

`LinuxDirWatch::open` crea a escucha `inotify`; `drain_event_li` analiza os eventos segundo os bytes orixinais; `open_pidfd` e `reap_pidfd` agardan a saída dos procesos fillos e, nos kernels antigos, recaen en `waitpid`. Cando se pecha un manexo que está a sondear un descritor compartido, recibe unha activación e devolve o estado de pechado; a anulación da vixilancia do kernel realízase antes de calquera devolución de chamada de activación, e reabrir a escucha da mesma ruta dentro desa devolución de chamada mantém a súa validez.

### Memoria compartida

`shm_create` aloca mediante `memfd_create` e sella con `F_SEAL_SHRINK`; `shm_from_raw` verifica a validez do descriptor antes de asumilo.
