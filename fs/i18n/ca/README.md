# hio_fs

La capa de sistema de fitxers asíncron de hio.

Amb una obertura, un parell de transferències fixes i un conjunt d'operacions lliures, cobreix tots els requisits del motor d'emmagatzematge cap al disc: lectura i escriptura per desplaçament, tres nivells de persistència, reserva d'espai, indicacions de memòria cau, creació de directoris, canvi de nom i llistat.

Tota la interfície no conté cap compilació condicional per sistema operatiu; la mateixa crida pot impulsar la simulació en memòria com també els controladors kqueue, io_uring i IOCP.

Les opcions d'obertura s'associen a un controlador i retornen directament `File`. `File` implementa els trets de lloguer per desplaçament; els assistents genèrics no cal que especifiquin el tipus de controlador concret.

`DirectBufWriter` reuneix talls de qualsevol longitud en sectors complets i els escriu a fitxers oberts en mode sense memòria intermèdia. `FileBufReader` i `FileBufWriter` presten només un bloc del pool de memòria intermèdia cada vegada; quan el mà queda inactiu, deixa d'ocupar el bloc.

`send_file` només inicia una transferència al nucli quan el fitxer i el socket pertanyen al mateix controlador; `send_file_fallback` ofereix un relleu per pool pels controladors sense sendfile.

Tots els paràmetres de camí tenen cicles de vida independents. Els camins locals de vida curta es poden passar directament a qualsevol operació, sense alargar el préstec del controlador.

Per defecte s'activa `std`, que ofereix interfícies còmodes de `Path`/`OsString` i conversió mútua amb `std::io::Error`; en desactivar-lo, es compila amb `no_std + alloc` i les rutes es transmeten mitjançant `PathArg`. `ext` activa metadades esteses, pèrtols d'interval, I/O dispersa i agregada i operacions d'enllaç; `watch` activa `FileWatch`; tots dos requereixen `std`.

## Avaluació del rendiment

${ ./bench.md }

## Característiques principals

- El controlador és el context: `OpenOpt::new(driver)` recorda el controlador i `open` retorna directament `File`; `File` implementa simultàniament `AsyncReadAtRent`, `AsyncWriteAtRent` i `AsDriverFile`; la lectura per desplaçament no avança el cursor, i diversos lectors poden compartir el mateix mà.
- Tres nivells de sincronització: `sync_data` només buida les dades, `sync_barrier` les escriu a disc juntament amb la metadada, i `sync_all` arriba més enllà de la memòria cau d'escriptura del dispositiu (a macOS, `F_FULLFSYNC`).
- Acoblament automàtic de sectors: `DirectBufWriter` manté internament un búfer alineat a sectors; quan es completa un sector s'escriu a disc immediatament, i en fer `flush` s'omple l'últim bloc segons el `FlushMode` — reompliment amb zeros o lectura del sector original per conservar els seus bytes de final. No hi ha cap assignació al montant en el camí calent.
- Lectura i escriptura en flux amb memòria en pool: `FileBufReader` i `FileBufWriter` presten blocs des de [BufPool](https://docs.rs/hio_buf) sota demanda, els retornen quan s'agoten, i els descriptors inactius no ocupen memòria.
- Còpia zero sense dependències creuades: `send_file` només imposa `SendFileDriver`, `AsDriverFile` i `AsDriverSock`; primer valida que el fitxer i el socket provenen del mateix controlador i després el passa al controlador per activar `sendfile`, `SPLICE` o `TransmitFile`; per tant, aquest paquet no depèn de cap paquet de protocol de xarxa.
- Propietat lineal del gestionari: `close` consumeix el gestionari i espera que el controlador el tanzi de manera asíncrona; la destrucció, en canvi, l'allibera de manera síncrona al fil d'apel·lació mitjançant `file_drop`, sense assignacions ni dependència de cap executor.

## Disposició de fitxers

- `src/error.rs`: branques de `FsError` (`Io`, `InvalidSectorSize`, `DriverMismatch`), l'alias `Result` i la conversió a `std::io::Error`.
- `src/opt.rs`: constructor encadenat d'`OpenOpt` que cobreix lectura/escriptura, creació, creació exclusiva, truncament, adossament, escriptura directa, sense memòria intermèdia i bits de permís.
- `src/file.rs`: obertura, transferències fixes, lectura d'ompliment i escriptura d'esgotament, sincronització, truncament, reserva, indicació, metadades i tancament de `File`.
- `src/op.rs`: funcions lliures de lectura/escriptura de fitxers complets i gestió de directoris, que reben un controlador i un camí.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` i `DEFAULT_MAX_INFLIGHT_COST`, que limiten els bytes en trànsit segons la categoria d'I/O.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` i `FileBufWriter`, amb bucle compartit de reintent d'interrupcions i apilament temporal.
- `src/ext.rs`: operacions esteses sota la característica `ext`, incloent-hi marques de temps, inode, pèrtols d'interval i enllaços durs, i enllaços simbòlics.
- `src/watch.rs`: `FileWatch` sota la característica `watch`, que restringeix la vigilància de directoris a un sol nom d'arxiu.
- `src/send_file.rs`: `send_file` i `send_file_fallback`.
- `examples/fs_direct.rs`: demostració completa d'escriptura sense memòria intermèdia en fragments impars i posterior lectura i validació amb un lector per pool.

## Ús i interfície

El següent exemple complet i executable correspon a `examples/fs_direct.rs`:

```rust
//! Escriu fragments de longitud senar en un fitxer sense buffer mitjançant un escriptor alineat per sectors, i després els llegeix de nou a través d'un lector de pool.
//!
//! El backend simulat guarda la mostra sencera a la memòria, de manera que no cal tocar descriptors reals per executar-la en qualsevol entorn. Cada future és conduït per
//! el petit bucle de més avall, sense necessitat d'un crate d'execució.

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

/// Mida dels fragments que es passen a l'escriptor, tots ells sense alinear per sectors.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Directori on s'escriu la mostra.
const DIR: &str = "/demo";

/// Sol·licita `fut` entre passos del bucle i el fa avançar fins a completar-se.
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
  // Abans que el backend declari el seu suport, el backend simulat rebutja l'obertura sense buffer.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Fragments de qualsevol longitud, concatenats en flux per formar sectors complets.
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
  // Es redueix el reompliment de zeros de l'últim sector a la longitud lògica.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Es llegeix de nou un cop, a través d'un bloc de pool, obtenint exactament aquests bytes.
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

## Interfície

### Obertura

Cada mètode d'`OpenOpt` consumeix i retorna el constructor; `open` presta el constructor per completar l'obertura. `direct(true)` exigeix que el controlador activi nativament la transferència sense memòria intermèdia; si el dispositiu no ho pot satisfer, l'obertura falla directament en lloc de retornar silenciosament a la memòria cau de pàgines, de manera que la branca de degradació del crident és sempre accessible.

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

`raw_opt` extreu l'`hio_trait::OpenOpt` subjaçant, i `driver` extreu el controlador associat.

### Transferències fixes i govern d'emmagatzematge

`File::read_at` i `write_at` inicien cadascun una transferència i retornen el nombre real de bytes i el búfer. `read_exact_at` i `write_all_at` iteren internament, passant cada vegada només un segment encara no processat a una vista del mateix búfer, sense copiar bytes en cap moment. `readv_at` i `writev_at` requereixen que el controlador implementi `FsExtDriver`, accepten búfers dispersos i agregats i s'atenen amb `&self`; `read_to_end(off, prealloc_max)` llegeix des de l'indicat desplaçament fins al final de l'arxiu.

`sync_data`, `sync_barrier` i `sync_all` corresponen a tres nivells de persistència; `set_len` trunca o amplia, `allocate` reserva espai sense allargar el fitxer, `advise` indica el patró d'accés, `stat` llegeix els metadades i `close` consumeix el gestionari i espera l'alliberament; la destrucció el retorna de manera síncrona mitjançant `file_drop`, i cap de les dues vies fuita descriptors.

`File::open` obre en mode només lectura, `File::create` obre per escriptura i truncament, i `File::from_raw` assumeix el control d'un mà que el controlador ja ha obert.

### Programació d'I/O

`IoSched` limita els bytes en trànsit segons `IoClass` i `IoOpKind`; les peticions que excedeixin el pressupost es posen en espera fins que les I/O completades retornin la quota, i llavors es deixen passar.

- `new(max_inflight_cost)` i `with_default` creen el planificador; `DEFAULT_MAX_INFLIGHT_COST` és 4 MiB.
- `acquire` retorna un `IoPermitFut`; un cop s'obté el `IoPermit`, es pot iniciar l'operació.
- `read_at`, `write_at`, `readv_at` i `writev_at` executen les transferències puntuals corresponents dins dels límits permesos; tots quatre només accepten `&File<D>`, i les operacions de lectura i escriptura amb desplaçaments diferents sobre el mateix descriptorem es poden executar en paral·lel. `readv_at` i `writev_at` també requereixen `FsExtDriver`.
- `set_share`, `share` i `set_class_cfg` ajusten la quota i els paràmetres de cost de cada categoria d'I/O.

### Operacions esteses

En activar `ext`, `hio_fs::ext` ofereix `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` i `unsafe fn from_raw`. Els pèrtols d'interval i les operacions d'enllaç requereixen `FsExtDriver`.

En activar `watch`, `FileWatch::open` accepta el controlador, la ruta i un `WatchFilter`; `next` escriu els esdeveniments del directori al `Vec<DirEvent>` proporcionat per l'apidant, i `close` allibera la vigilància.

### Escriptura per sectors

`DirectBufWriter::new` utilitza sectors de 4 KB; `with_sector` accepta qualsevol potència de 2 no inferior a 4 KB; els valors no vàlids retornen `FsError::InvalidSectorSize`.

`write` accepta talls de qualsevol longitud; quan es completa un sector s'escriu a disc immediatament; `flush` omple l'últim bloc i després es pot seguir escrivint; `close` omple, trunca al llarg escrit si cal, i tanca. En cas de fallada d'escriptura, el sector roman interinament a l'interior; la següent `write` o `flush` l'intenta primer de nou, i el crident no ha de tornar a enviar-lo.

`flush_mode` tria el mode d'ompliment: `FlushMode::ZeroPad` només reomple amb zeros; `FlushMode::ReadModifyWrite` llegeix primer el sector original per conservar els bytes desats més enllà del final lògic. `sync_on_flush` fa que cada escriptura a disc arribi fins a la memòria cau d'escriptura del dispositiu. `exact_len` fa que el llarg del fitxer coincideixi amb el llarg lògic escrit; només és vàlid en mode de reompliment amb zeros — la lectura-modificació-escriptura ja va pensada per conservar la cua del sector.

### Lectura i escriptura en flux amb pool

`FileBufReader::new` utilitza blocs de 64 KB; `with_class` especifica el `SizeClass`. `fill_buf` presta la finestra actual, `consume` retorna el prefix, i `read` i `read_exact` copien directament al tall del crident. Quan la finestra s'esgota, el búfer es retorna immediatament; `release_idle` retorna fins i tot les finestres no esgotades al pool de búfers i retrocedeix el desplaçament del fitxer als bytes no llegits, de manera que la següent lectura els recuperarà.

`FileBufWriter::new` i `with_class` tenen el mateix ús. `write_all` emmagatzema temporalment els bytes en blocs del pool; quan un bloc es completa, es compromet; `flush` compromet els bytes restants i retorna el búfer. La lectura curta es reprèn des del desplaçament on va aturar-se; `Interrupted` es reintenta internament, de manera que el bloc de búfer no es torna a prestar.

Per a fitxers sense memòria intermèdia, utilitzeu `DirectBufWriter`: l'escriptor per pool en fer `flush` pot comprometre menys d'un sector.

### Transferència de fitxers amb còpia zero

`send_file` accepta `AsDriverFile` i `AsDriverSock`; un cop validat que pertanyen al mateix controlador, inicia en bucle transferències al nucli fins que s'ha enviat la longitud demanada o s'arriba al final del fitxer, i retorna el nombre real de bytes transferits.

`send_file_fallback` està pensat per a transferències que només tenen `AsyncWriteRent`: pren blocs de 64 KB del pool de búfers, llegeix i escriu, i retorna el bloc després de cada compromís. L'abast d'escriptura de cada lectura es restringeix al interval demanat; el controlador no llegeix més enllà d'aquest interval.

### Operacions lliures

`read` llegeix el fitxer sencer, `write` substitueix el fitxer sencer, `metadata` llegeix les metadades del camí; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` i `read_dir` corresponen a les operacions de directori del mateix nom, i `list_file_li` retorna només els noms dels fitxers regulars del directori.

## Detall de l'avaluació del rendiment

${ ./bench/detail.md }
