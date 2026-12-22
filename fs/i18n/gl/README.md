# hio_fs

A capa de sistema de ficheiros asíncrona de hio.

Con unha apertura, un par de transmisións en posición fixa e un conxunto de operacións libres, cubre a totalidade dos requisitos do motor de almacenamento sobre o disco: lectura e escritura por desprazamento, tres niveis de persistencia, reserva de espazo, suxestións de caché, creación de directorios, renomeado e listaxe.

Toda a interface non contén nin unha compilación condicional por sistema operativo; a mesma chamada pode impulsar unha simulación en memoria, así como os backend de kqueue, io_uring e IOCP.

As opcións de apertura están ligadas a un conductor concreto e devolven directamente un `File`. `File` implementa os trazos de arrendamento en posición fixa; os axudantes xerais non precisan especificar o tipo de conductor.

`DirectBufWriter` engloba rebanadas de calquera lonxitude en sectores completos para escribilos en ficheiros abertos en modo sen buffer. `FileBufReader` e `FileBufWriter` toman prestado só un bloco do pozo de buffers en cada momento; cando un manexo está inactivo, non retén buffers.

`send_file` só inicia unha transferencia no núcleo cando o ficheiro e o socket pertencen ao mesmo conductor; `send_file_fallback` ofrece un reencaminado por pozo para os backend sen sendfile.

Todos os parámetros de camiño teñen un ciclo de vida independente. Un camiño local de curta duración pódese pasar directamente a calquera operación sen ter que prolongar o préstamo do conductor.

`std` está activo por defecto, ofrece interfaces convenientes de `Path`/`OsString` e conversión recíproca con `std::io::Error`; cando se desactiva, constrúese con `no_std + alloc` e as rutas introitánse mediante `PathArg`. `ext` activa metadatos estendidos, bloqueos de intervalo, E/S dispersa-agrupada e operacións de enlace; `watch` activa `FileWatch`; ambos requiren `std`.

## Avaliación do rendemento

${ ./bench.md }

## Características centrais

- O conductor é o contexto: `OpenOpt::new(driver)` memoriza o conductor e `open` devolve directamente un `File`; `File` implementa simultaneamente `AsyncReadAtRent`, `AsyncWriteAtRent` e `AsDriverFile`; a lectura por desprazamento non avanza o cursor, polo que varios lectores poden compartir o mesmo manexo.
- Tres niveis de sincronización: `sync_data` só escribe datos, `sync_barrier` persiste datos e metadatos xuntos, `sync_all` vai ata a caché de escritura do dispositivo (en macOS, `F_FULLFSYNC`).
- Concatenación automática de sectores: `DirectBufWriter` garda internamente un buffer aliñado a sector; cando se enche un sector completo, escríbese inmediatamente a disco. En `flush`, o último fragmento remátase segundo `FlushMode`—recheo con ceros, ou lectura do sector orixinal para conservar os bytes finais. Non hai asignacións en pilha na ruta quente.
- Lectura e escritura en fluxo con xestión por lotes: `FileBufReader` e `FileBufWriter` pechan bloques por demanda desde [BufPool](https://docs.rs/hio_buf), devólvenos cando están baleiros, e os manexes inactivos non ocupan memoria.
- Cero copias sen dependencias cruzadas: `send_file` só impón `SendFileDriver`, `AsDriverFile` e `AsDriverSock`; verifica que o ficheiro e o socket proxanan do mesmo conductor e despois delega no backend para disparar `sendfile`, `SPLICE` ou `TransmitFile`; este paquete non depende de ningún paquete de protocolo de rede.
- Propiedade lineal do manipula: `close` consome o manipula e agarda pola pechada asíncrona do controlador; a destrución, mediante `file_drop`, libera o manipula de forma síncrona no fío de chamada, sen asignacións, e tampouco depende dun executor.

## Disposición dos ficheiros

- `src/error.rs`: as ramas `Io`, `InvalidSectorSize` e `DriverMismatch` de `FsError`, o alias `Result` e a conversión a `std::io::Error`.
- `src/opt.rs`: o constructor en cadea de `OpenOpt`, que cubre lectura/escritura, creación, creación exclusiva, truncamento, anexado, escrita directa, sen caché e bits de permisos.
- `src/file.rs`: apertura de `File`, transmisións en posición fixa, lectura por recheo e escritura por esvazamento, sincronización, truncamento, reserva, suxestións, metadatos e peche.
- `src/op.rs`: funcións libres de lectura/escritura de ficheiro completo e xestión de directorios, que reciben o conductor e o camiño.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` e `DEFAULT_MAX_INFLIGHT_COST`, limitan os bytes en voo por categoría de E/S.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` e `FileBufWriter`, o ciclo compartido de reintentos por interrupción e de almacenamiento temporal.
- `src/ext.rs`: operacións estendidas baixo a característica `ext`, incluíndo marcas temporais, inode, bloqueos de intervalo e enlaces duros, enlaces simbólicos.
- `src/watch.rs`: `FileWatch` baixo a característica `watch`, que estreita a monitorización de directorios a un único nome de ficheiro.
- `src/send_file.rs`: `send_file` e `send_file_fallback`.
- `examples/fs_direct.rs`: demostración completa de escritura sen buffer de fragmentos impares, con lectura de verificación mediante un lector con pozo.

## Uso e interface

O seguinte exemplo completo e funcional corresponde a `examples/fs_direct.rs`:

```rust
//! Escribe fragmentos de lonxitude impar nun ficheiro sen buffer mediante un escribidor aliñado por sectores, e léese de novo a través dun lector por lotes.
//!
//! O backend simulado garda todo o exemplo en memoria, polo que pode executarse en calquera entorno sen tocar descritores reais. Cada future é impulsionado por
//! un pequeno bucle a continuación, sen precisar un crate de executor.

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

/// Tamños dos fragmentos entregados ao escribidor, ningún deles aliñado a sector.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Directorio no que o exemplo escribe.
const DIR: &str = "/demo";

/// Consulta `fut` entre pasos do bucle, impulsándoo ata completalo.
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
  // Antes de que o backend declare soporte, o backend simulado rexe a apertura sen buffer.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Fragmentos de calquera lonxitude, concátanse en fluxo en sectores completos.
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
  // Recorta o recheo de ceros do último sector á lonxitude lóxica.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Léese de novo nunha soa vez a través dun bloque do lote, obténdose exactamente eses bytes.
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

### Apertura

Cada método de `OpenOpt` consome e devolve o constructor; `open` usa o constructor por referencia para completar a apertura. `direct(true)` esixe que o backend active a transferencia sen buffer de forma nativa; se o dispositivo non o pode facer, a apertura fracasa directamente en vez de retroceder silenciosamente á caché de páxinas, polo que a rama de degradación do chamador é sempre accesible.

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

`raw_opt` extrae o `hio_trait::OpenOpt` subxacente, e `driver` extrae o conductor asociado.

### Transmisión en posición fixa e gobernanza do almacenamento

`File::read_at` e `write_at` inician cada un unha transferencia, devolvendo o número real de bytes e o búfer. `read_exact_at` e `write_all_at` fan un bucle interno; en cada iteración só se entrega un trozo non procesado como vista do mesmo búfer, sen copiar bytes en ningún momento. `readv_at` e `writev_at` requiren que o conductor implemente `FsExtDriver`, aceptan búferes dispersos-agrupados e chámanse con `&self`; `read_to_end(off, prealloc_max)` lê desde o desplazamento indicado ata o final do ficheiro.

`sync_data`, `sync_barrier` e `sync_all` corresponden a tres niveis de persistencia; `set_len` trunca ou estende, `allocate` reserva espazo sen alargar o ficheiro, `advise` suxire o patrón de acceso, `stat` le metadatos, `close` consome o manipula e agarda polo liberamento; a destrución, mediante `file_drop`, devolveo de forma síncrona, e ningunha das dúas vías filtra descritores.

`File::open` abre en modo só lectura; `File::create` escribe e truncou; `File::from_raw` assume un manexo que o backend xa abriou.

### Planificación de E/S

`IoSched` limita os bytes en voo por `IoClass` e `IoOpKind`; as solicitudes que superan o presuposto suspéndense e só se autorizan cando a E/S completada devolve a cota.

- `new(max_inflight_cost)` e `with_default` crean o planificador; `DEFAULT_MAX_INFLIGHT_COST` é 4 MiB.
- `acquire` devolve `IoPermitFut`; unha vez obtido o `IoPermit`, pode iniciarse a operación.
- `read_at`, `write_at`, `readv_at` e `writev_at` executan, dentro dos límites permitidos, as correspondentes transmisións con desplazamento fixo; os catro só aceptan `&File<D>`, e as operacións de lectura e escritura con distintos desplazamentos sobre o mesmo manexo poden realizarse en paralelo; ademais, `readv_at` e `writev_at` requiren `FsExtDriver`.
- `set_share`, `share` e `set_class_cfg` axustan as cotas e parámetros de custo de cada categoría de E/S.

### Operacións estendidas

Cando se activa `ext`, `hio_fs::ext` ofrece `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` e `unsafe fn from_raw`. Os bloqueos de intervalo e as operacións de enlace requiren `FsExtDriver`.

Cando se activa `watch`, `FileWatch::open` recibe o conductor, a ruta e `WatchFilter`; `next` escribe os eventos de directorio no `Vec<DirEvent>` facilitado polo chamador, e `close` libera a monitorización.

### Escritura por sector

`DirectBufWriter::new` usa sectores de 4 KB; `with_sector` acepta calquera potencia de 2 non inferior a 4 KB; un valor ilegal devolve `FsError::InvalidSectorSize`.

`write` acepta rebanadas de calquera lonxitude; cando se enche un sector completo, escríbese a disco. `flush` remata o último fragmento e despois pode continuar escribindo; `close` remata, truncou á lonxitude escrita se é necesario e pecha. Se unha escritura falla, ese sector segue a gardarse internamente; a próxima `write` ou `flush` tentará de novo primeiro, sen que o chamador teña que reenvialo.

`flush_mode` escolle o método de remate: `FlushMode::ZeroPad` só fai recheo con ceros; `FlushMode::ReadModifyWrite` le primeiro o sector orixinal para conservar os bytes xa gardados despois do final lóxico. `sync_on_flush` fai que cada escritura a disco chegue ata a caché de escritura do dispositivo. `exact_len` iguala a lonxitude do ficheiro á lonxitude da escritura lóxica; só ten efecto co recheo en ceros—o le-mudou-escriviu existe precisamente para conservar o final do sector.

### Lectura e escritura en fluxo con pozo

`FileBufReader::new` emprega bloques de 64 KB, `with_class` especifica un `SizeClass`. `fill_buf` empresta a ventá actual, `consume` devolve o prefijo, e `read` e `read_exact` copian directamente na folla do chamador. Cando a ventá se esgota, o buffer devólvese de inmediato; `release_idle` tamén devolve á piscina de buffers as ventás aínda non esgotadas, reemite o desprazamento do ficheiro aos bytes sen ler, e na seguinte lectura volveranse a atopar.

O uso de `FileBufWriter::new` e `with_class` é o mesmo. `write_all` garde os bytes provisionalmente nun bloque do pozo; cando se enche, permítese. `flush` permite os bytes restantes e devolve o buffer. Unha lectura curta retoma do desprazamento onde se detivo; `Interrupted` reinténtase internamente sen tomar prestado de novo o bloque do buffer.

Para ficheiros sen buffer, emprega `DirectBufWriter`: o escritor con pozo pode permeter en `flush` unha lonxitude inferior a un sector.

### Transmisión de ficheiro en cero copias

`send_file` acepta `AsDriverFile` e `AsDriverSock`; tras verificar que ambos pertencen ao mesmo conductor, itera a transferencia no núcleo ata entregar a lonxitude solicitada ou atopar o final do ficheiro, devolvendo os bytes transferidos realmente.

`send_file_fallback` está dirixido a transmisións que só teñen `AsyncWriteRent`: toma prestados bloques de 64 KB do pozo de buffers, escribe o lido inmediatamente, e o bloque devólvese tras cada permiso. O intervalo escribible de cada lectura réxase ao rango solicitado; o conductor non le máis alá do intervalo.

### Operacións libres

`read` le o ficheiro completo; `write` sobrepón o ficheiro completo; `metadata` le os metadatos do camiño; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` e `read_dir` corresponden ás operacións de directorio homónimas; `list_file_li` devolve só os nomes dos ficheiros regulares no directorio.

## Detalles da avaliación do rendemento

${ ./bench/detail.md }
