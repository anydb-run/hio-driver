# hio_fsblock

Κοινός blocking file engine των ready-type backends του hio, επαναχρησιμοποιημένος μέσω Linux `epoll` και macOS `kqueue`: αργά εκκινούμενος μονο-eworker δίσκος, file handles ασφαλής ακύρωσης μεταξύ threads, και γενική υλοποίηση των `FsDriver` και `FsExtDriver`.

Ο ready loop δεν μπορεί να drive απευθείας κανονικά αρχεία, οπότε όλες οι potentially blocking calls παραδίδονται στους worker threads του δίσκου. Με τον κινητήρα συγκεντρωμένο σε ένα σημείο, οι δύο backends διατηρούν μόνο το event loop και το ready table, χωρίς να αποθηκεύουν ξεχωριστό filesystem code.

## Κύρια χαρακτηριστικά

- Οκνηρή εκκίνηση συνόλου δίσκου: το `FsPool` δημιουργεί το μοναδικό νήμα εργαζομένου μόνο κατά την πρώτη λειτουργία αρχείου· καθαροί κύκλοι δικτύου δεν καταλαμβάνουν νήματα δίσκου ούτε μνήμη δακτυλίου.
- Hook αποστράγγισης: το `FsPool` υλοποιεί το `hio_trait::AuxDrain` (αναεξαγόμενου από το `hio_posix::aux`), και ο βρόχος ετοιμότητας αποστραγγίζει τα ολοκληρωμένα στοιχεία πριν από την αναμονή.
- Μονό cache line ring slot: ο kernel και ο worker thread ανταλλάσσουν tasks μέσω δύο 128 B aligned SPSC rings, με `FsOp`, `SubJob` και `DoneJob` περιορισμένα εντός ενός cache line.
- Cancel-safe handle: το `BlockFile` μοιράζεται τον descriptor μέσω `Rc<OwnedFd>`, σε περίπτωση απόρριψης οι in-flight operations still pin the descriptor, και μόνο ο τελευταίος owner κλείνει πραγματικά.
- Τα buffers παραμένουν στον πυρήνα τους: τα decomposed buffers επιστρέφονται από το [hio_slab](https://docs.rs/hio_slab) guard που επανασύνθεσε και απελευθερώθηκε κατά την ολοκλήρωση ή ακύρωση; τα abandoned payloads σταματούν δίπλα στο slot και αποκινούνται πάντα στον πυρήνα που τα δημιούργησε.
- Ενιαία file contract: το `FsBlockHost` αφαιρεί το backend loop και τον δίσκο, η `op` module υλοποιεί με generics open/read/write/sync/alloc/advise/stat, directory operations, scatter-gather I/O, byte-range locks και link operations.
- Append semantics: οι scatter-gather writes για append handles πηγαίνουν μέσω `writev`, το `O_APPEND` δεν χάνεται από `pwritev` στο XNU, και το offset parameter δεν υπερκαλύπτει υπάρχοντα περιεχόμενα.
- Cohesion platform differences: οι διαφορές Linux/Darwin για `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` παραμένουν στα `cfg` branches του `hio_posix`; αυτό το πακέτο αναλαμβάνει μόνο scheduling και handle lifecycle.

## Feature gates

| Όνομα feature | Συν-ενεργοποιεί | Νέα ικανότητα |
| ---------- | -------- | -------------------------------------------------------------- |
| Προεπιλεγμένο κενό σύνολο χαρακτηριστικών | Καμία | `FsPool`、`FsOp`、`FsFuture`、`FsOutcome`、`BlockFile`、`FsBlockHost`、`run_fd_blocking`、`detached_worker_cnt` |

Μη-Unix targets δεν compile κανένα module, το crate εξακολουθεί να build κανονικά, χρήσιμο για workspace slice checks.

## Δομή αρχείων

- `src/lib.rs`: Οργάνωση modules και platform gates.
- `src/pool.rs`: Αργά εκκινούμενος δίσκος, δύο SPSC rings, submit, cancel, reclaim και worker thread.
- `src/file.rs`: `BlockFile` handle για shared descriptors δια-ακύρωση.
- `src/op/`: γενιχερές λειτουργίες `FsDriver`/`FsExtDriver` για το `FsBlockHost` (στα `file.rs` / `dir.rs`), καθώς και τα `impl_fsblock_file!`, `fs_driver_impl!` και `fs_ext_driver_impl!` στο `macros.rs`.

## Χρήση και interface

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimum wake handle: το δίσκο το χρησιμοποιεί για να ξυπνήσει το event loop του after completing an operation.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Η δημιουργία εκκινεί τον worker thread; τα subsequent file operations submit στα δύο SPSC rings.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Δίσκος

Το `FsPool::start` εκκινεί το μοναδικό νήμα εργαζομένου· τα `submit` και `submit_batch` επιστρέφουν `FsFuture`, η απορρίψια του future αποτελεί ακύρωση. Τα `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` και το `worker_qos` αποκαλύπτουν την κατάσταση εκτέλεσης, ενώ το `reclaim_idle` ανακτά τις αδρανείς θέσεις.

### File handles

Το `BlockFile::from_owned_fd` wrap τον descriptor, το `cloned_fd` κάθε in-flight operation holds ένα `Rc<OwnedFd>`, το `detach_fd` αφαιρεί τον descriptor πριν το close; το `belongs_to` επιβεβαιώνει αν το handle ανήκει στον τρέχοντα driver.

### Driver operations

Το `FsBlockHost` αφαιρεί τον βρόχο backend και τη δεξαμενή δίσκου· οι γενιχερές συναρτήσεις `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` κ.λπ. στο `hio_fsblock::op` υποβάλλουν αιτήματα στη δεξαμενή και επιστρέφουν πλήρη υλοποίηση `FsDriver`/`FsExtDriver`. Το `run_fd_blocking` επιτρέπει σε ένα closure να εισέλθει σε εργατικό νήμα κατέχοντας `Rc<OwnedFd>`, ενώ το `file_target` επιβεβαιώνει πρώτα την ιδιοκτησία της χειριστικής πριν ανακτήσει τον περιγραφέα.

Λειτουργίες που επιστρέφουν `()` ή `bool` εκτελούνται μέσω `run_blocking_unit_with` / `run_blocking_bool_with` (τα `run_fd_blocking_unit` / `run_fd_blocking_bool` είναι οι εκδόσεις περιγραφέα): το αποτέλεσμα επιστρέφει μαζί με το ολοκληρωμένο στοιχείο, χωρίς πλέον ξεχωριστή εκχώρηση θέσης αποτελέσματος.

Η διάσπαρτη/συσπείρωτη I/O διαβασματός-γραφής αποσυνθέτει τα buffers απευθείας στον συγκεντρωμένο πίνακα τμημάτων· η διάταξη του πίνακα τμημάτων ταυτίζεται με το `iovec` του πυρήνα, και διανύσματα που ξεπερνούν το περιεχόμενο μιας σελίδας δεν δημιουργούν πλέον ενδιάμεσο πίνακα τομών.
