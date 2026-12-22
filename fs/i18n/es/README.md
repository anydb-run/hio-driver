# hio_fs

Capa de sistema de archivos asíncrono de hio.

Con una única apertura, un par de transferencias posicionales y un conjunto de operaciones libres, cubre todos los requisitos de los motores de almacenamiento respecto al disco: lectura y escritura por desplazamiento, tres niveles de persistencia, reserva de espacio, pistas de caché, creación de directorios, renombrado y listado.

La interfaz completa no contiene ninguna compilación condicional por sistema operativo; la misma llamada puede impulsar la simulación en memoria así como los backends de kqueue, io_uring y IOCP.

Las opciones de apertura se asocian a un driver y devuelven directamente un `File`. `File` implementa el rasgo de alquiler posicional, de modo que los helpers genéricos no necesitan especificar el tipo concreto de driver.

`DirectBufWriter` ensambla fragmentos cortos de cualquier longitud en sectores completos y escribe en archivos abiertos en modo no bufereado. `FileBufReader` y `FileBufWriter` prestan solo un bloque de la piscina de buffers por operación; cuando el handle está inactivo ya no retiene buffers.

`send_file` solo inicia la transferencia en el kernel cuando el archivo y el socket pertenecen al mismo driver; `send_file_fallback` ofrece un relé por piscina para los backends sin sendfile.

Todos los parámetros de ruta tienen un ciclo de vida independiente. Una ruta local de ciclo de vida corto puede pasarse directamente a cualquier operación sin necesidad de extender el préstamo del driver.

El feature `std` está habilitado por defecto y ofrece interfaces convenientes de `Path`/`OsString` con conversión mutua a `std::io::Error`; al desactivarlo, la compilación se realiza con `no_std + alloc` y las rutas se pasan a través de `PathArg`. El feature `ext` habilita metadatos extendidos, bloqueos por rango, I/O disperso-agregado y operaciones de enlace; `watch` habilita `FileWatch`. Ambos requieren `std`.

## Evaluación de rendimiento

${ ./bench.md }

## Características principales

- Driver como contexto: `OpenOpt::new(driver)` retiene el driver y `open` devuelve directamente un `File`; `File` implementa simultáneamente `AsyncReadAtRent`, `AsyncWriteAtRent` y `AsDriverFile`. La lectura por desplazamiento no avanza el cursor, y varios lectores pueden compartir el mismo handle.
- Sincronización en tres niveles: `sync_data` solo volca datos, `sync_barrier` persiste también metadatos y `sync_all` avanza hasta después de la caché de escritura del dispositivo (en macOS, equivale a `F_FULLFSYNC`).
- Concatenación automática de sectores: `DirectBufWriter` mantiene internamente un buffer alineado a sectores; cuando un sector se llena se vuelca de inmediato, y `flush` completa el último bloque según `FlushMode` —relleno con ceros o lectura del sector original para conservar sus bytes finales—. No hay asignaciones en el montón en la ruta crítica.
- Lectura y escritura en flujo con pool: `FileBufReader` y `FileBufWriter` prestan bloques de [BufPool](https://docs.rs/hio_buf) bajo demanda, los devuelven al vaciarse y los descriptores inactivos no ocupan memoria.
- Copia cero sin dependencias cruzadas: `send_file` solo exige `SendFileDriver`, `AsDriverFile` y `AsDriverSock`; primero valida que el archivo y el socket provienen del mismo driver y luego delega al backend para invocar `sendfile`, `SPLICE` o `TransmitFile`; por ello, este paquete no depende de ningún paquete de protocolo de red.
- Propiedad lineal del descriptor: `close` consume el descriptor y espera al cierre asíncrono del controlador; el destructor lo libera de forma síncrona en el hilo de llamada mediante `file_drop`, sin asignaciones de memoria y sin depender de un executor.

## Estructura de archivos

- `src/error.rs`: ramas `Io`, `InvalidSectorSize` y `DriverMismatch` de `FsError`, el alias `Result` y la conversión a `std::io::Error`.
- `src/opt.rs`: constructor encadenado `OpenOpt`, que cubre lectura/escritura, creación, creación exclusiva, truncamiento, append, escritura directa, sin caché y bits de permiso.
- `src/file.rs`: apertura, transferencias posicionales, lectura de relleno y escritura de vaciado, sincronización, truncamiento, reserva, pistas, metadatos y cierre de `File`.
- `src/op.rs`: funciones libres de lectura/escritura de archivo completo y gestión de directorios, que reciben un driver y una ruta.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` y `DEFAULT_MAX_INFLIGHT_COST`, que limitan los bytes en tránsito por categoría de I/O.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` y `FileBufWriter`, con bucles compartidos de reintento por interrupción y de buffer intermedio.
- `src/ext.rs`: operaciones extendidas bajo el feature `ext`, incluidas marcas de tiempo, inode, bloqueos por rango, enlaces duros y enlaces simbólicos.
- `src/watch.rs`: `FileWatch` bajo el feature `watch`, que restringe la vigilancia de directorios a un único nombre de archivo.
- `src/send_file.rs`: `send_file` y `send_file_fallback`.
- `examples/fs_direct.rs`: demostración completa de escritura no bufereada de fragmentos impares y verificación posterior mediante un lector por piscina.

## Uso e interfaz

El siguiente ejemplo completamente ejecutable corresponde a `examples/fs_direct.rs`:

```rust
//! Escribe fragmentos de longitud impar en un archivo sin búfer mediante un escritor alineado a sector y los recupera a través de un lector con pool.
//!
//! El backend simulado mantiene el ejemplo completo en memoria, de modo que se puede ejecutar en cualquier entorno sin tocar descriptores reales. Cada future lo
//! lo impulsa el pequeño bucle que sigue, sin necesidad de un crate de executor.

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

/// Tamaños de fragmentos entregados al escritor, ninguno alineado a sector.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Directorio donde el ejemplo escribe.
const DIR: &str = "/demo";

/// Hace polling de `fut` entre los pasos del bucle, impulsándolo hasta su finalización.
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
  // Antes de que el backend declare soporte, el backend simulado rechaza las aperturas sin búfer.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Fragmentos de longitud arbitraria, que se concatenan en flujo para formar sectores completos.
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
  // Recorta el relleno de ceros del último sector a la longitud lógica.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Se leen de una vez a través de un bloque del pool, obteniendo exactamente esos bytes.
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

## Interfaz

### Apertura

Cada método de `OpenOpt` consume y devuelve el constructor; `open` toma el constructor por préstamo y realiza la apertura. `direct(true)` exige que el backend active nativamente la transferencia no bufereada; si el dispositivo no puede satisfacerlo, la apertura falla directamente en lugar de retroceder en silencio a la caché de páginas, de modo que las ramas de degradación del llamador siempre son alcanzables.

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

`raw_opt` extrae el `hio_trait::OpenOpt` subyacente y `driver` extrae el controlador vinculado.

### Transferencias posicionales y gobierno del almacenamiento

`File::read_at` y `write_at` inician cada uno una transferencia y devuelven el número de bytes reales junto con el búfer. `read_exact_at` y `write_all_at` iternan internamente; en cada iteración solo se entrega la vista de la porción aún no procesada del mismo búfer, sin copiar bytes en todo el proceso. `readv_at` y `writev_at` requieren que el driver implemente `FsExtDriver`, aceptan búferes disperso-agregados y se invocan con `&self`; `read_to_end(off, prealloc_max)` lee desde el offset indicado hasta el final del archivo.

`sync_data`, `sync_barrier` y `sync_all` corresponden a tres niveles de persistencia; `set_len` trunca o amplía, `allocate` reserva espacio sin alargar el archivo, `advise` indica el patrón de acceso, `stat` lee metadatos, `close` consume el descriptor y espera su liberación; el destructor lo devuelve de forma síncrona mediante `file_drop`, y ninguna de las dos vías provoca fugas de descriptores.

`File::open` abre en modo solo lectura, `File::create` escribe y trunca, y `File::from_raw` asume el control de un handle ya abierto por el backend.

### Programación de I/O

`IoSched` limita los bytes en tránsito según `IoClass` e `IoOpKind`; las solicitudes que superan el presupuesto se suspenden hasta que las operaciones de I/O completadas devuelvan sus cuotas y se les permita reanudar.

- `new(max_inflight_cost)` y `with_default` crean el programador; `DEFAULT_MAX_INFLIGHT_COST` equivale a 4 MiB.
- `acquire` devuelve `IoPermitFut`; una vez obtenida la `IoPermit`, se puede iniciar la operación.
- `read_at`, `write_at`, `readv_at` y `writev_at` ejecutan las transferencias de desplazamiento fijo correspondientes dentro de los límites permitidos. Los cuatro solo aceptan `&File<D>`, y las operaciones de lectura y escritura con desplazamientos distintos sobre el mismo manejador pueden ejecutarse en paralelo; `readv_at` y `writev_at` además requieren `FsExtDriver`.
- `set_share`, `share` y `set_class_cfg` ajustan las cuotas y parámetros de coste de cada categoría de I/O.

### Operaciones extendidas

Al habilitar `ext`, `hio_fs::ext` ofrece `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` y `unsafe fn from_raw`. Los bloqueos por rango y las operaciones de enlace requieren `FsExtDriver`.

Al habilitar `watch`, `FileWatch::open` recibe el driver, la ruta y un `WatchFilter`; `next` escribe los eventos del directorio en el `Vec<DirEvent>` proporcionado por el llamador, y `close` libera la vigilancia.

### Escritura por sectores

`DirectBufWriter::new` usa sectores de 4 KB; `with_sector` acepta cualquier potencia de dos no inferior a 4 KB; los valores inválidos devuelven `FsError::InvalidSectorSize`.

`write` acepta fragmentos de cualquier longitud; cuando un sector se llena se vuelca de inmediato; `flush` completa el último bloque y luego se puede seguir escribiendo; `close` completa, trunca al largo lógico de escritura si es necesario y cierra. Si una escritura falla, ese sector permanece provisionalmente en el buffer interno; la siguiente `write` o `flush` lo reintenta primero, de modo que el llamador no necesita reenviarlo.

`flush_mode` elige el método de relleno: `FlushMode::ZeroPad` solo hace relleno con ceros y `FlushMode::ReadModifyWrite` lee primero el sector original para conservar los bytes ya almacenados después del final lógico. `sync_on_flush` hace que cada volcado llegue hasta la caché de escritura del dispositivo. `exact_len` iguala la longitud del archivo al largo lógico de escritura y solo rige bajo relleno con ceros: la lectura-modificación-escritura existe precisamente para preservar el final del sector.

### Lectura y escritura en flujo por piscina

`FileBufReader::new` usa bloques de 64 KB y `with_class` especifica un `SizeClass`. `fill_buf` presta la ventana actual, `consume` devuelve el prefijo, y `read` y `read_exact` copian directamente en el fragmento del llamador. Cuando la ventana se agota, el buffer se devuelve al instante; `release_idle` devuelve también a la piscina de buffers la ventana aún no leída y retrocede el desplazamiento del archivo hasta los bytes no leídos, de modo que la siguiente lectura los recupere de nuevo.

`FileBufWriter::new` y `with_class` se usan de igual modo. `write_all` almacena provisionalmente los bytes en bloques de la piscina; al llenarse, se comprometen; `flush` compromete los bytes restantes y devuelve el buffer. Una lectura parcial continúa desde el desplazamiento donde se detuvo; `Interrupted` se reintenta internamente y el bloque de buffer no se vuelve a pedir prestado.

Para archivos no bufereados, use `DirectBufWriter`: un escritor por piscina puede comprometer en `flush` una longitud menor que un sector.

### Transferencia de archivos sin copias

`send_file` acepta `AsDriverFile` y `AsDriverSock`; tras validar que ambos pertenecen al mismo driver, itera transferencias en el kernel hasta que se envía la longitud solicitada o se alcanza el fin del archivo, y devuelve el número de bytes realmente transferidos.

`send_file_fallback` se dirige a transferencias que solo ofrecen `AsyncWriteRent`: presta bloques de 64 KB de la piscina de buffers; lo que se lee se escribe al instante y el bloque se devuelve tras cada compromiso. En cada lectura, el rango escribible se estrecha al intervalo solicitado; el driver no lee fuera de ese intervalo.

### Operaciones libres

`read` lee el archivo completo, `write` sobrescribe el archivo completo, `metadata` lee los metadatos de la ruta; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` y `read_dir` corresponden a operaciones de directorio del mismo nombre, y `list_file_li` devuelve solo los nombres de los archivos regulares bajo el directorio.

## Detalle de la evaluación de rendimiento

${ ./bench/detail.md }
