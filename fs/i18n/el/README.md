# hio_fs

Το ασύγχρονο επίπεδο συστήματος αρχείων του hio.

Με ένα άνοιγμα, ένα ζεύγος μεταφορών σταθερής θέσης και ένα σετ ελεύθερων ενεργειών, καλύπτει όλες τις απαιτήσεις του μηχανισμού αποθήκευσης προς τον δίσκο: ανάγνωση/εγγραφή με μετατόπιση, τριεπίπεδη διατήρηση, επιφύλαξη χώρου, οδηγίες κρυφής μνήμης, δημιουργία καταλόγου, μετονομασία και εγγραφή.

Σε όλη τη διεπαφή δεν υπάρχει καμία συνθετική επεξεργασία ανά ΛΕ· η ίδια κλήση οδηγεί τόσο τον προσομοιωτή μνήμης όσο και τα backend kqueue, io_uring και IOCP.

Οι επιλογές ανοίγματος συνδέονται σε έναν οδηγό και επιστρέφουν άμεσα `File`. Το `File` υλοποιεί τα χαρακτηριστικά ενοικίασης σταθερής θέσης, ώστε γενικοί βοηθοί να μην χρειάζεται να αναφέρουν συγκεκριμένο τύπο οδηγού.

Το `DirectBufWriter` συναρμολογεί κομμάτια οποιουδήποτε μεγέθους σε ολόκληρους τομείς και τα γράφει σε αρχείο που ανοίχτηκε χωρίς ταμείο. Τα `FileBufReader` και `FileBufWriter` δανείζονται μόνο ένα μπλοκ από τη λίμνη ταμείου κάθε φορά· όταν το χέρι αναστέλλει τη χρήση, δεν καταλαμβάνει πια ταμείο.

Το `send_file` εκκινεί μεταφορά kernel μόνο όταν το αρχείο και το socket ανήκουν στον ίδιο οδηγό· το `send_file_fallback` παρέχει ενδιάμεση μεταφορά μέσω pool για backend χωρίς sendfile.

Όλα τα ορίσματα διαδρομής έχουν ανεξάρτητο κύκλο ζωής. Τοπικές διαδρομές βραχυπρόθεσμου κύκλου ζωής μπορούν να περάσουν απευθείας σε οποιαδήποτε ενέργεια, χωρίς να επιμηκύνεται το δανεισμένο του οδηγού.

Το `std` είναι ενεργοποιημένο ως προεπιλογή, παρέχοντας βολικά interfaces για `Path`/`OsString` και αμοιβαία μετατροπή με `std::io::Error`; όταν απενεργοποιηθεί, η κατασκευή γίνεται με `no_std + alloc` και τα μονοπάτια εισάγονται μέσω `PathArg`. Το `ext` ενεργοποιεί επεκτενημένα μεταδεδομένα, κλειδώματα διαστημάτων, διασκορμιζόμενη/συγκεντρωτική I/O και λειτουργίες συνδέσμων, το `watch` ενεργοποιεί το `FileWatch`, και και τα δύο απαιτούν `std`.

## Αξιολόγηση απόδοσης

${ ./bench.md }

## Βασικά χαρακτηριστικά

- Οδηγός ως πλαίσιο: το `OpenOpt::new(driver)` θυμάται τον οδηγό και το `open` επιστρέφει άμεσα `File`. Το `File` υλοποιεί ταυτόχρονα `AsyncReadAtRent`, `AsyncWriteAtRent` και `AsDriverFile`· η ανάγνωση με μετατόπιση δεν προωθεί τον δείκτη και πολλοί αναγνώστες μπορούν να μοιραστούν το ίδιο handle.
- Τριεπίπεδη συγχρονισμός: το `sync_data` εξάγει μόνο δεδομένα, το `sync_barrier` εξάγει δεδομένα και μετα-δεδομένα στο δίσκο, το `sync_all` φτάνει πέρα από το write cache της συσκευής (στο macOS είναι `F_FULLFSYNC`).
- Αυτόματη συναρμολόγηση sector: το `DirectBufWriter` κρατά εσωτερικά ένα sector-aligned buffer· όταν γεμίζει πλήρης sector, τον εξάγει άμεσα στο δίσκο. Στο `flush`, το τελευταίο μερικό κομμάτι συμπληρώνεται ανάλογα με το `FlushMode` — είτε zero-fill, είτε ανάγνωση του αρχικού sector για διατήρηση των bytes της ουράς του. Στη θερμή διαδρομή δεν υπάρχει heap allocation.
- Δεξαμενοποιημένη ροή αναγνώσης/εγγραφής: το `FileBufReader` και το `FileBufWriter` δανείζονται μπλοκ από το [BufPool](https://docs.rs/hio_buf) ανά ζήτηση, τα επιστρέφουν μόλις αδειάσουν, και τα αδρανή handles δεν καταλαμβάνουν μνήμη.
- Zero-copy χωρίς σταυρωτές εξαρτήσεις: το `send_file` απαιτεί μόνο `SendFileDriver`, `AsDriverFile` και `AsDriverSock`· πρώτα επαληθεύει ότι αρχείο και socket προέρχονται από τον ίδιο οδηγό, στη συνέχεια παραπέμπει στο backend για τριγύρισμα `sendfile`, `SPLICE` ή `TransmitFile`. Η παρούσα πακέτο δεν εξαρτάται από κανένα πακέτο δικτυακού πρωτοκόλλου.
- Γραμμική ιδιοκτησία λαβής: το `close` καταναλώνει τη λαβή και περιμένει το ασύγχρονο κλείσιμο του οδηγού· ο καταστροφέας, μέσω `file_drop`, απελευθερώνει τη λαβή συγχρονικά στη νήμα κλήσης, με μηδενική αλλοκατιον και χωρίς εξάρτηση από εκτελεστή.

## Διάταξη αρχείων

- `src/error.rs`: τα κλάδη `Io`, `InvalidSectorSize`, `DriverMismatch` του `FsError`, το alias `Result` και η μετατροπή σε `std::io::Error`.
- `src/opt.rs`: ο catenated builder του `OpenOpt`, καλύπτωντας ανάγνωση/εγγραφή, δημιουργία, αποκλειστική δημιουργία, truncation, προσθήκη, direct write, χωρίς cache και bits δικαιωμάτων.
- `src/file.rs`: άνοιγμα του `File`, μεταφορές σταθερής θέσης, ανάγνωση γέμισης και εγγραφή εκκένωσης, συγχρονισμός, truncation, επιφύλαξη, οδηγίες, μετα-δεδομένα και κλείσιμο.
- `src/op.rs`: ελεύθερες συναρτήσεις για ανάγνωση/εγγραφή ολόκληρου αρχείου και διαχείριση καταλόγου, λαμβάνοντας οδηγό και διαδρομή.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` και `DEFAULT_MAX_INFLIGHT_COST`, περιορίζοντας τα bytes σε εκκρεμότητα ανά κατηγορία I/O.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` και `FileBufWriter`, κοινός βρόχος επανάληψης διακοπής και προσωρινής αποθήκευσης.
- `src/ext.rs`: επεκτενημένες λειτουργίες υπό το χαρακτηριστικό `ext`, περιλαμβάνοντας χρονικά σήματα, inode, κλειδώματα διαστημάτων και σκληρούς συνδέσμους, συμβολικούς συνδέσμους.
- `src/watch.rs`: το `FileWatch` υπό το χαρακτηριστικό `watch`, που περιορίζει την παρακολούθηση καταλόγου σε ένα μόνο όνομα αρχείου.
- `src/send_file.rs`: `send_file` και `send_file_fallback`.
- `examples/fs_direct.rs`: πλήρης επίδειξη εγγραφής ακριθών μη-ακεραίων κομματιών σε μη bufferized τρόπο, με επαναανάγνωση μέσω pooled αναγνώστη για επαλήθευση.

## Χρήση και διεπαφή

Το παρακάτω πλήρες εκτελεστό παράδειγμα αντιστοιχεί στο `examples/fs_direct.rs`:

```rust
//! Εγγραφή θραυσμάτων περιττού μήκους σε αρχείο χωρίς buffer μέσω γραφέα ευθυγράμμισης τομέα, και ξανά αναγνώρωση μέσω δεξαμενοποιημένου αναγνώστη.
//!
//! Ο mock backend κρατά ολόκληρο το παράδειγμα στη μνήμη, οπότε δεν χρειάζεται να αγγίξει πραγματικούς deskriptores για να εκτελεστεί σε οποιοδήποτε περιβάλλον. Κάθε future οδηγείται από
//! τον μικρό βρόχο παρακάτω, που τα οδηγεί, χωρίς να χρειαστεί crate εκτελεστή.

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

/// Μεγέθη θραυσμάτων που δίνονται στον γραφέα, κανένα δεν είναι ευθυγραμμισμένο σε τομέα.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Ο κατάλογος όπου γράφει το παράδειγμα.
const DIR: &str = "/demo";

/// Polling του `fut` μεταξύ βημάτων του βρόχου, ώσπου να ολοκληρωθεί.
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
  // Πριν ο backend δηλώσει υποστήριξη, ο mock backend απορρίπτει το άνοιγμα χωρίς buffer.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Κομμάτια οποιουδήποτε μεγέθους, συνδεμένα ροοειδώς σε ολόκληρους τομείς.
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
  // Αποκοπή της zero-padding του τελευταίου τομέα, επαναφορά στο λογικό μήκος.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Αναγνώρωση ανά ένα μπλοκ δεξαμενής, δίνοντας ακριβώς εκείνα τα bytes.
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

## Σyntax

### Άνοιγμα

Κάθε μέθοδος του `OpenOpt` καταναλώνει και επιστρέφει τον builder· το `open` δανείζεται τον builder για να ολοκληρώσει το άνοιγμα. Το `direct(true)` απαιτεί από το backend να ενεργοποιήσει nativly μη-bufferized μεταφορά· αν η συσκευή δεν μπορεί να την ικανοποιήσει, το άνοιγμα αποτυγχάνει άμεσα αντί να υποχωρεί σιωπηλά στο page cache — το κλαύσμα υποβιβασμού του caller είναι λοιπόν πάντα προσβάσιμο.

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

Το `raw_opt` αποκτά το υποκείμενο `hio_trait::OpenOpt`, το `driver` αποκτά τον δεσμευμένο driver.

### Μεταφορές σταθερής θέσης και διαχείριση αποθήκευσης

`File::read_at` και `write_at` ξεκινούν από μία μεταφορά ο καθένας, επιστρέφοντας τα πραγματικά bytes και το buffer. Το `read_exact_at` και το `write_all_at` επαναλαμβάνουν εσωτερικά, παραδίδοντας σε κάθε βήμα μόνο το επεξεργαστένο τμήμα σε view του ίδιου buffer, χωρίς καμία αντιγραφή bytes καθ' όλη τη διάρκεια. Το `readv_at` και το `writev_at` απαιτούν ο driver να υλοποιήσει `FsExtDriver`, δέχονται διασκορμιζόμενα/συγκεντρωτικά buffers και καλούνται μέσω `&self`· το `read_to_end(off, prealloc_max)` διαβάζει από την καθορισμένη μετατόπιση μέχρι το τέλος του αρχείου.

Τα `sync_data`, `sync_barrier`, `sync_all` αντιστοιχούν σε τρεις βαθμίδες μόνιμης αποθήκευσης· το `set_len` αποκοπτει ή επεκτείνει, το `allocate` διακρατεί χώρο χωρίς να επεκτείνει το αρχείο, το `advise` υποδεικνύει το πρότυπο πρόσβασης, το `stat` διαβάζει τα μεταδεδομένα, το `close` καταναλώνει τη λαβή και περιμένει την απελευθέρωση· ο καταστροφέας, μέσω `file_drop`, αποδίδει συγχρονικά, και κανένα από τα δύο μονοπάτια δεν προκαλεί διέρρευση αποδεικτικών.

Το `File::open` ανοίγει σε read-only, το `File::create` γράφει και truncate, το `File::from_raw` παίρνει πάνω από ένα ήδη ανοιχτό handle του backend.

### Διαχείριση I/O

Το `IoSched` περιορίζει τα bytes σε εκκρεμότητα με βάση το `IoClass` και το `IoOpKind`· οι αιτήσεις που υπερβαίνουν το budget κρατούνται σε αναμονή, έως ότου τα ολοκληρωμένα I/O επιστρέψουν τα διαθέσιμα και απελευθερωθούν.

- Το `new(max_inflight_cost)` και το `with_default` δημιουργούν το scheduler, το `DEFAULT_MAX_INFLIGHT_COST` είναι 4 MiB.
- Το `acquire` επιστρέφει `IoPermitFut`, μόλις λάβετε `IoPermit` μπορείτε να ξεκινήσετε τη λειτουργία.
- `read_at`, `write_at`, `readv_at`, `writev_at` εκτελούν την αντίστοιχη μεταφορά σταθερής θέσης εντός των επιτρεπόμενων ορίων· και οι τέσσερις δέχονται μόνο το `&File<D>`, ενώ αναγνώσεις και εγγραφές σε διαφορετικές θέσεις του ίδιου χειριστή μπορούν να εκτελούνται παράλληλα· τα `readv_at` και `writev_at` απαιτούν επίσης το `FsExtDriver`.
- Το `set_share`, `share`, `set_class_cfg` προσαρμόζουν το μερίδιο και τους παράγοντες κόστους ανά κατηγορία I/O.

### Επεκτενημένες λειτουργίες

Με την ενεργοποίηση του `ext`, το `hio_fs::ext` παρέχει `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` και `unsafe fn from_raw`. Τα κλειδώματα διαστημάτων και οι λειτουργίες συνδέσμων απαιτούν `FsExtDriver`.

Με την ενεργοποίηση του `watch`, το `FileWatch::open` δέχεται driver, μονοπάτι και `WatchFilter`, το `next` γράφει τα γεγονότα καταλόγου στο `Vec<DirEvent>` που παρέχει ο καλών, το `close` απελευθερώνει την παρακολούθηση.

### Εγγραφή sector

Το `DirectBufWriter::new` χρησιμοποιεί sector 4 KB· το `with_sector` αποδέχεται οποιαδήποτε δύναμη του 2 ≥ 4 KB. Αννόμ τιμή επιστρέφει `FsError::InvalidSectorSize`.

Το `write` δέχεται κομμάτια οποιουδήποτε μεγέθους· μόλις γεμίσει ολόκληρο τομέα, εγγράφεται στον δίσκο· το `flush` συμπληρώνει το τελευταίο μπλοκ, και στη συνέχεια μπορεί να συνεχιστεί η εγγραφή· το `close` συμπληρώνει, αποκοπάζει κατά ανάγκη στο μήκος εγγραφής και κλείνει. Σε περίπτωση αποτυχίας εγγραφής, ο τομέας παραμένει προσωρινά εσωτερικά· το επόμενο `write` ή `flush` θα επαναλάβει πρώτα, και ο κάλων δεν χρειάζεται να υποβάλλει ξανά.

Το `flush_mode` επιλέγει τον τρόπο συμπλήρωσης: `FlushMode::ZeroPad` κάνει μόνο zero-fill, `FlushMode::ReadModifyWrite` διαβάζει πρώτα το αρχικό sector και διατηρεί τα bytes που έχουν αποθηκευτεί πέρα από το λογικό τέλος. Το `sync_on_flush` κάνει κάθε εξάγηση να περάσει από το write cache της συσκευής. Το `exact_len` κάνει το μήκος αρχείου να ισούται με τη λογική εγγεγραμμένη έκταση, ισχύει μόνο με zero-fill — το read-modify-write υπάρχει ακριβώς για να διατηρηθεί η ουρά του sector.

### Ροή ανάγνωσης/εγγραφής με pool

Το `FileBufReader::new` χρησιμοποιεί blocks 64 KB· το `with_class` ορίζει `SizeClass`. Το `fill_buf` δανείζεται το τρέχον παράθυρο, το `consume` επιστρέφει το πρόθεμα, τα `read` και `read_exact` αντιγράφουν απευθείας στο slice του caller. Όταν ένα παράθυρο εξαντλείται, το buffer επιστρέφει άμεσα· το `release_idle` επιστρέφει και τα μη-εξαντλημένα παράθυρα στο buffer pool και επιστρέφει την μετατόπιση αρχείου στα μη-διαβασμένα bytes, ώστε το επόμενο διάβασμα να τα ξαναπάει.

Το `FileBufWriter::new` και το `with_class` χρησιμοποιούνται ίδιο τρόπο. Το `write_all` προσωποποιεί bytes σε pool blocks, πλήρες block υποβάλλεται άμεσα. Το `flush` υποβάλλει τα απομένοντα bytes και επιστρέφει το buffer. Ανεπαρκές διάβασμα συνεχίζει από την διακοπική μετατόπιση· το `Interrupted` δοκιμάζεται εσωτερικά χωρίς επαναναζήτηση pool block.

Για μη-ακεραία αρχεία να συνδυαστεί με `DirectBufWriter`: pooled writer στο `flush` μπορεί να υποβάλει μήκος μικρότερο από έναν sector.

### Μεταφορά αρχείου zero-copy

Το `send_file` λαμβάνει `AsDriverFile` και `AsDriverSock`· μετά επαλήθευση ότι και τα δύο ανήκουν στον ίδιο οδηγό, επαναλαμβάνει μεταφορές kernel μέχρι να παραδοθεί το ζητούμενο μήκος ή να φτάσει το τέλος αρχείου, επιστρέφοντας τα πραγματικά μεταφερθέντα bytes.

Το `send_file_fallback` απευθύνεται σε μεταφορές με μόνο `AsyncWriteRent`: δανείζεται blocks 64 KB από το buffer pool, γράφει όσο διαβάζεται, και επιστρέφει κάθε block μετά από υποβολή. Το writable range κάθε διαβάσματος περιορίζεται στο ζητούμενο διάστημα· ο οδηγός δεν διαβάζει πέρα από αυτό.

### Ελεύθερες ενέργειες

Το `read` διαβάζει ολόκληρο αρχείο, το `write` αντικαθιστά ολόκληρο αρχείο, το `metadata` διαβάζει μετα-δεδομένα διαδρομής, τα `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` και `read_dir` αντιστοιχούν ομώνυμες ενέργειες καταλόγου, το `list_file_li` επιστρέφει μόνο τα ονόματα κανονικών αρχείων υπό τον κατάλογο.

## Λεπτομέρειες αξιολόγησης απόδοσης

${ ./bench/detail.md }
