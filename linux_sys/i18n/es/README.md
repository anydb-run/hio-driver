# hio_linux_sys

Capa de primitivas del sistema exclusiva de Linux para el runtime de hio, compartida por el backend de completación de `io_uring` y el backend de listo de `epoll`: detección de topología, reloj monótono, TLS de kernel, escaneo por lotes de directorios, derivación de procesos, memoria compartida anónima, motor de señales y monitorización de archivos y procesos basada en `inotify` y `pidfd`.

Los dos backends de Linux difieren en sus mecanismos de completación, pero las llamadas al sistema subyacentes son prácticamente idénticas. Al centralizar estas primitivas en un solo lugar, los backends solo conservan el bucle de eventos y el enlazado de contratos; las diferencias de kernel se expresan mediante `cfg` y control de características.

## Características principales

- Topología leída de una sola vez: `probe_cpu_li` solo lee la máscara de afinidad reportada por el kernel y los atributos de sysfs, de modo que las restricciones de cpuset de contenedores y `taskset` se aplican de forma nativa; los núcleos grandes y pequeños, los nodos NUMA y los grupos de núcleos SMT se analizan a la vez, y `LinuxTopo` y `LinuxClock` implementan directamente `Topology` y `Clock`.
- Afinidad y reloj separados: `pin_current` establece la máscara de afinidad y la política de memoria, `confine_current` limita la hilada a un grupo de CPUs conservando la flexibilidad de programación, `pin_verify` verifica que la hilada actual esté solo fijada a la CPU objetivo, y `mono_now_ns` lee nanosegundos de `CLOCK_MONOTONIC`.
- El TLS del kernel se mapea tal cual al ABI del kernel: `TlsCryptoInfo` y las tres estructuras de claves de registro se disponen byte a byte según `linux/tls.h`; el tamaño, la alineación y el desplazamiento se verifican mediante aserciones en tiempo de compilación, y los bytes de las claves se borran con escrituras `volatile` al destruir el objeto. `probe_kernel_tls` guarda en caché una única vez el resultado de la detección dentro del proceso; `install_ktls_stream` rechaza los manejadores no orientados a flujo y luego delega en `install_ktls_key`; si tiene éxito, intenta activar `TLS_TX_ZEROCOPY` (en el kernel, `TLS_TX_ZEROCOPY_RO`, desde 5.19) y `TLS_RX_EXPECT_NO_PAD` (desde 6.0); el rechazo en kernels antiguos no impide la instalación.
- Motor de señales a nivel de proceso: el manejador de `sigaction` solo incrementa el contador de generación sin bloqueo y escribe en el descriptor de activación registrado; `LinuxSignalState` fija la entrega en el bit pendiente por generación, y la instalación en `0 -> 1` y la restauración en `1 -> 0` comparten un solo tratamiento de proceso.
- Escaneo de directorio en una sola pasada: `read_dir_bulk` itera sobre `getdents64` en un único descriptor de directorio y completa los metadatos de cada entrada con `statx` sobre el mismo descriptor; en kernels antiguos recurre a `fstatat`. El búfer por lotes se reutiliza de forma local al hilo y solo se asigna e inicializa a cero en la primera pasada. `volume_info` determina el espacio disponible y el plegado de mayúsculas y minúsculas mediante `statfs` y `FS_IOC_GETFLAGS`.
- Derivación de procesos sin condiciones de carrera: la búsqueda de rutas, la fusión del entorno, la codificación de argumentos, la validación de descriptores heredados y la conexión de flujos estándar se completan antes del `fork`; el hijo solo usa llamadas al sistema seguras para señales asíncronas, y un fallo de `execve` se devuelve por la tubería de errores close-on-exec para luego recoger al hijo.
- Memoria compartida anónima sellada: `shm_create` asigna con `memfd_create` y sella con `F_SEAL_SHRINK`, evitando conflictos de nombres en `/dev/shm` y residuos tras un crash; `shm_from_raw` verifica la validez del descriptor antes de tomar la propiedad.
- Monitoreo con un único descriptor: `LinuxDirWatch` solo mantiene un descriptor `inotify` no bloqueante y un identificador de watch del kernel; los nombres de los eventos se analizan según los bytes originales; `open_pidfd` y `reap_pidfd` esperan la terminación de procesos hijos mediante `pidfd`, y en kernels antiguos retroceden a `waitpid`. Las múltiples esperas en el mismo handle se registran por separado; al cancelar, solo se revoca el registro de la espera actual. Mientras no se complete el traspaso de la autoridad de sondeo, se transfiere al siguiente esperador activo según el token registrado.

## Control de características

| Nombre de característica | Activación asociada | Nueva capacidad                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Característica vacía por defecto | Ninguna | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) y módulo `topo` (topología, vinculación a núcleos, `parse_cpu_list`, reloj monótono) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Ninguna | Módulo `ktls`: constantes `SOL_TLS`, `TCP_ULP`, `TLS_*`, estructuras de claves de registro, `probe_kernel_tls`, `install_ktls_stream` e `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create` y `unsafe shm_from_raw` |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` y `POSIX_SUPPORTED` reexportado |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

En objetivos no Linux no se compila ningún módulo; la crate sigue pudiendo construirse con normalidad, lo que facilita la inspección por secciones de todo el espacio de trabajo.

## Disposición de archivos

- `src/lib.rs`: organización de módulos y control de características.
- `src/topo.rs`: máscaras de afinidad, análisis de núcleos grandes y pequeños y NUMA a través de sysfs, vinculación a núcleos, `parse_cpu_list` sin asignaciones en una sola pasada, CPU actual, `LinuxTopo`, `LinuxClock` y `mono_now_ns`.
- `src/eventfd.rs`: creación y vaciado del contador de activación compartido por ambos backends de Linux.
- `src/volume.rs`: geometría de bloques de volumen y detección de plegado de mayúsculas/minúsculas, compartidos entre el escaneo por lotes de directorios y las instantáneas de montaje.
- `src/ktls.rs`: constantes del TLS del kernel, estructuras de claves de registro, `probe_kernel_tls`, `install_ktls_stream` e `install_ktls_key` (característica `ktls`).
- `src/signal.rs`: manejador de `sigaction`, ranuras de descriptores de activación, registro a nivel de proceso y manejadores de señal (característica `signal`).
- `src/fs_bulk.rs`: escaneo por lotes con `getdents64` y metadatos de `statx` (característica `fs`).
- `src/proc.rs`: derivación `fork`/`execve` sin condiciones de carrera, lista blanca de descriptores y entrega de señales (característica `proc`).
- `src/shm.rs`: asignación, importación y mapeo de memoria compartida sellada con `memfd` (característica `shm`).
- `src/watch.rs`: monitorización de directorios con `inotify`, espera de salida de procesos con `pidfd` y máscara de sondeo de descriptores sin procesar (característica `watch`); `drive_dir_watch`, `wait_proc_exit` y `wait_raw_fd` concentran las únicas diferencias restantes en el flujo de espera entre los dos backends de Linux.
- `src/mount.rs`: instantánea de `/proc/self/mountinfo`, cálculo de diferencias ordenadas y escucha de montajes mediante `LinuxMountWatch` (característica `watch`).

## Uso e interfaz

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Solo devuelve los núcleos lógicos permitidos por la máscara de afinidad del kernel; las restricciones de cpuset de contenedores y taskset se aplican de forma nativa.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Fija la hilada actual y verifica por relectura.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Reloj monótono en nanosegundos con origen arbitrario; solo comparable con lecturas del mismo reloj.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topología y reloj

`probe_cpu_li` devuelve los núcleos lógicos permitidos; `LinuxTopo` y `LinuxClock` implementan respectivamente `Topology` y `Clock`. `pin_current` fija la hilada, `confine_current` la limita a un grupo de núcleos conservando flexibilidad de programación, y `pin_verify` verifica por relectura.

### TLS de kernel

`TlsCryptoInfo` y las claves de registro de envío y recepción se disponen según `linux/tls.h`; `probe_kernel_tls` guarda en caché una única vez el resultado de la detección; `install_ktls_stream` primero valida que el manejador sea orientado a flujo y, a continuación, `install_ktls_key` instala la clave en el socket.

### Monitorización de directorios y procesos

`LinuxDirWatch::open` crea un monitoreo `inotify`, y `drain_event_li` analiza los eventos según los bytes originales; `open_pidfd` y `reap_pidfd` esperan la terminación de procesos hijos, y en kernels antiguos retroceden a `waitpid`. Cuando se cierra un handle que estaba sondeando un descriptor compartido, recibe una notificación y devuelve un estado de cierre; la anulación del monitoreo del kernel se ejecuta antes de cualquier devolución de llamada de notificación, y reabrir el monitoreo de la misma ruta dentro de dicha devolución de llamada mantiene su validez.

### Memoria compartida

`shm_create` asigna con `memfd_create` y sella con `F_SEAL_SHRINK`; `shm_from_raw` verifica la validez del descriptor antes de tomar posesión de él.
