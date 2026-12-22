# hio_signal

Βιβλιοθήκη διαπλατφορμικής παρακολούθησης σημάτων διεργασιών, ζεστού επαναφόρτωσης και ευγενούς τερματισμού για το hio.

Σε επίπεδο υποδομής, τα διαφορετικά λειτουργικά συστήματα παρέχουν μέσω του `hio_trait::SignalDriver` μια ενιαία σύμβαση σημάτων. Πάνω σε αυτήν, το `hio_signal` αποκρύπτει τις πλατφορμικές διαφορές και προσφέρει μόνιμες ροές πολλαπλών σημάτων, ασύγχρονη αναμονή μίας χρήσης, ενιαίο ρεύμα ελέγχου υπηρεσίας `Control`, σημαίες επαναφόρτωσης και τερματισμού χωρίς κλειδώσεις μεταξύ νημάτων, καθώς και παρακολούθηση αντιδραστήρων με συγχρονισμένη υποστήριξη.

Η επαναφόρτωση και η λήξη στο επίπεδο συμβολαίου αποτελούν δύο αμοιβαία αποκλειόμενα σύνολα σημάτων: το Unix χρησιμοποιεί `SIGHUP` για επαναφόρτωση, το Windows συμβάν κλεισίματος κονσόλας για λήξη. Έτσι, ένας δαίμονας δεν θα ερμηνεύσει λάθος το κλείσιμο παραθύρου ως θερμή επαναφόρτωση ούτε την αποσύνδεση ως λήξη.

Η κλήση του `watch_with`, `ShutdownFlag::watch` ή `ReloadFlag::watch` ολοκληρώνει συγχρονισμένα την εγγραφή του χειριστή σημάτων του ΛΣ πριν από την επιστροφή. Αν ένα σήμα φτάσει αμέσως μετά την επιστροφή, το backend το τοποθετεί στην ουρά του handle και δεν χάνεται στο διάστημα πριν από την πρώτη προγραμματιστική του ασύγχροτου καθήκοντος.

## Αξιολόγηση επιδόσεων

${ ./bench.md }

## Βασικά χαρακτηριστικά

- Χωρίς πλατφορμικές συνθήκες σύνταξης: η ανάπτυξη γίνεται ενιαία με βάση τα `SignalDriver` και `SignalSet`· μόνο το χαρακτηριστικό `chan` (προεπιλεγμένα απενεργοποιημένο) ελέγχει τη γέφυρα καναλιού `hio_chan`.
- Συνεχής αναμονή χωρίς απώλεια σημάτων: το `Signal` καταγράφει συνεχώς τα συνδρομητικά σήματα καθ' όλη τη διάρκεια ζωής του. Τα συμβάντα που φτάνουν μεταξύ δύο `recv` επιστρέφουν άμεσα στην επόμενη αναμονή.
- Ενιαία ροή ελέγχου: το `Control` δεχόταν ταυτόχρονα σήματα επαναφόρτωσης και λήξης με ένα `recv`, ερμηνεύοντάς τα ως `ControlEvent` ανά κατηγορία σήματος. Όταν το ίδιο σήμα ανήκει ταυτόχρονα και στα δύο σύνολα, μεταχειρίζεται ως επαναφόρτωση.
- Πολυνημεδιακή παραπομπή χωρίς κλειδώματα: το `ShutdownFlag` χρησιμοποιεί μονο-βαθμίδιο ατομική κατάσταση για να καταγράφει αν υπάρχει λήξη και ποιο συγκεκριμένο `SignalKind`, ενώ το `ReloadFlag` χρησιμοποιεί μονότονα αύξουσα γενιά ώστε πολλαπλά νήματα να διατηρούν κάθε ένα cursor για έλεγχο επαναφόρτωσης.
- Αποτροπή συνθηκών κούρσας με συγχρονισμένη υποστήριξη: η ενεργοποίηση της παρακολούθησης στο backend πραγματοποιείται πριν από τη δημιουργία των εργασιών· εάν το τρέχον νήμα δεν εκτελεί τον εκτελεστή `hio_exec`, η χειρολαβή απελευθερώνεται αμέσως και επιστρέφεται το `SignalError::NoRuntime`.

## Δομή αρχείων

| Αρχείο              | Περιεχόμενο                                                                        |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Σύνοψη επιπέδου πακέτου και εξαγωγή δημόσιων συμβόλων.                              |
| `src/error.rs`      | Ορισμός σφάλματος `SignalError` και μετατροπή σε `io::Error`.                       |
| `src/signal.rs`     | Μόνιμη ροή σημάτων `Signal`, εφάπαξη ασύγχρονη αναμονή και ενιαία ροή ελέγχου `Control`. |
| `src/flag.rs`       | Δείκτης λήξης `ShutdownFlag`, γενιά επαναφόρτωσης `ReloadFlag`, φύλακας καθήκοντος `SignalWatch` και ακρόαση callback. |
| `src/chan.rs`       | Γέφυρα καναλιού υπό το χαρακτηριστικό `chan`, η οποία παραδίδει τα σήματα ως ροή `hio_chan`.                              |
| `examples/watch.rs` | Επίδειξη ενιαίας ροής ελέγχου, παραπομπής γενιάς επαναφόρτωσης και δείκτη λήξης σε προσομοιωμένο backend. |

## Χρήση και διεπαφή

```rust
//! Εκτέλεση ενιαίας ροής ελέγχου υπηρεσίας σε προσομοιωμένο backend με καθορισμένη συμπεριφορά: διανομή συμβάντων επαναφόρτωσης και λήξης μέσω ενός handle [`Control`],
//! παρακολούθηση γενιάς επαναφόρτωσης δια-συλήρων με [`ReloadFlag`] και καταγραφή σήματος λήξης με [`ShutdownFlag`].

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// Άνω όριο χρόνου αναμονής του νήματος παραπομπής για σήμα επαναφόρτωσης.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Και οι δύο δείκτες είναι κοινή ατομική κατάσταση. Τα εργατικά νήματα μπορούν να παραπέφουν τη γενιά επαναφόρτωσης με ανεξάρτητα cursors, ενώ ο εκτελεστής συνεχίζει να κατέχει
  // το handle ακρόασης. Πριν την εκκίνηση νήματος, διαβάστε την αρχική γενιά για να αποφευχθεί η απώλεια της πρώτης επαναφόρτωσης αν το νήμα εκκινήσει αργά.
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // Ένα handle ελέγχου διαχειρίζεται ταυτόχρονα δύο κατηγορίες σημάτων: στην επαναφόρτωση συνεχίζει την εκτέλεση, στη λήξη τερματίζει.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Η εγγραφή σημάτων ολοκληρώνεται συγχρονισμένα πριν από το πρώτο await. Σήματα που φτάνουν αμέσως μετά την επιστροφή τράβονται από το backend και δεν χάνονται.
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // Είσαγε σήματα ένα-ένα και όσε τον εκτελεστή μεταξύ δύο εισαγωγών, ώστε κάθε παράδοση να παρατηρείται ξεχωριστά.
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

Η επίδειξη εκτελείται σε προσομοιωμένο backend με καθορισμένη συμπεριφορά, με έξοδο της μορφής `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. Το `polled` είναι η γενιά που παρατήρησε το νήμα παραπομπής. Αν περιμένει περισσότερο, θα δει τη δεύτερη επαναφόρτωση, οπότε μπορεί να είναι `Some(1)` ή `Some(2)`.

## Διεπαφή

### Μόνιμη ροή σημάτων

Το `Signal<D>` παρέχει `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` και `close`.

- Το `open` επιβεβαιώνει αυστηρά ότι το σύνολο δεν είναι κενό και ότι όλα τα σήματα υποστηρίζονται από το τρέχον backend, διαφορετικά επιστρέφει `SignalError::EmptySet` ή `SignalError::Unsupported` αντίστοιχα.
- Το `open_supported` υπολογίζει την τομή του αιτούμενου συνόλου με τις ικανότητες του backend. Αν η τομή είναι κενή, επιστρέφει `SignalError::Unsupported`. Το `shutdown` αντιστοιχεί στο `SignalSet::TERM`, το `shutdown_all` στο `SignalSet::SHUTDOWN` και το `reload` στο `SignalSet::RELOAD`.

### Εφάπαξη ασύγχρονη αναμονή

Τα `ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` και `reload` οπλίζουν το handle κατά τη διάρκεια ενός `await` και το απελευθερώνουν κατά την επιστροφή ή ακύρωση. Το `wait_any` επιβεβαιώνει αυστηρά το εισαγόμενο σύνολο, ενώ οι υπόλοιπες βοηθητικές συναρτήσεις φιλτράρουν αυτόματα στο υποσύνολο που υποστηρίζεται από την τρέχουσα πλατφόρμα.

### Ενιαία ροή ελέγχου υπηρεσίας

Το `Control<D>` ενοποιεί ένα σύνολο επαναφόρτωσης και ένα σύνολο λήξης στο ίδιο handle ακρόασης.

- Το `open` χρησιμοποιεί τους προεπιλεγμένους συνδυασμούς: `SignalSet::SHUTDOWN` για λήξη, `SignalSet::RELOAD` για επαναφόρτωση.
- Το `with_set` αποδέχεται δύο προσαρμοσμένα σύνολα. Αν η ένωση είναι κενή επιστρέφει `SignalError::EmptySet`, και αν το backend δεν υποστηρίζει κανένα επιστρέφει `SignalError::Unsupported`.
- Το `set` επιστρέφει το σύνολο σημάτων που οπλίστηκε πραγματικά.
- Το `recv` αναμένει το επόμενο συμβάν και επιστρέφει `ControlEvent::Reload` ή `ControlEvent::Shutdown(SignalKind)`. Όταν τα σύνολα έχουν τομή, το σήμα μεταχειρίζεται ως `Reload`. Για τον λόγο αυτό, τα προσαρμοσμένα σύνολα πρέπει να παραμένουν ξένα, διαφορετικά σήματα λήξης θα υποβαθμίζονται σε επαναφόρτωση.
- Το `recv` λαμβάνει `&mut self`· η ίδια χειρολαβή δεν μπορεί να εκκινήσει ταυτόχρονα δύο `await`, ενώ το σύστημα τύπων εγγυάται ότι ο οδηγός καταχωρίζει μόνο έναν αφυπνιστή.
- Το `close` απελευθερώνει το handle ακρόασης.

### Πολυνημεδίοι δείκτες λήξης και επαναφόρτωσης

Το `ShutdownFlag` παρέχει τα `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, καθώς και τα `watch`, `watch_shutdown`, `watch_shutdown_all`, τα οποία συνδέονται με τον τρέχοντα εκτελεστή.

Το `ReloadFlag` είναι μονότονος μετρητής γενιάς και παρέχει `new`, `epoch`, `trigger`, `changed`, `watch` και `watch_set`. Το `changed(&mut seen)` ενημερώνει τον cursor και επιστρέφει `true` όταν η γενιά προχωρά. Πολλαπλά νήματα που διατηρούν κάθε ένα cursor παρατηρούν ανεξάρτητα την ίδια επαναφόρτωση. Πολλές επαναφόρτωσεις που φτάνουν μεταξύ δύο παραπομπών συγχωνεύονται σε μία παρατήρηση, αλλά η τιμή της γενιάς δεν χάνεται.

Τα `watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` και `watch_control_with` επιστρέφουν το `SignalWatch`. Το `watch_control_with` καλεί την αντιδραστήρα σύμφωνα με το `ControlEvent` και ισοδυναμεί με συγχρονισμένη ενεργοποίηση του `Control` και αναμετάδοση κάθε συμβάντος ξεχωριστά. Κατά την καταστροφή του `SignalWatch`, η εργασία αποσυνδέεται ενώ η παρακολούθηση παραμένει ενεργή· μπορούν επίσης να καλούνται τα `cancel`, `abort` ή `is_finished` για ενεργή ακύρωση και έλεγχο της κατάστασης.

### Γέφυρα καναλιού

Μετά την ενεργοποίηση του χαρακτηριστικού `chan`, τα σήματα μπορούν να αναμεταδίδονται ως ασύγχρονη ροή `hio_chan`.

- Το `watch_to_chan` ενεργοποιεί το σύνολο σημάτων και γράφει κάθε `SignalKind` στο `MAsyncTx` που παρέχει ο καλών.
- Το `watch_chan` επιστρέφει το `SignalKindChan`, δηλαδή `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- Το `watch_control_chan` επιστρέφει το `ControlChan`, δηλαδή `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- Τα `watch_shutdown_close` και `watch_shutdown_all_close` επιστρέφουν ταυτόχρονα τη χειρολαβή παρακολούθησης και τη χειρολαβή κλεισίματος καναλιού, ώστε να ειδοποιούν το downstream κατά τον τερματισμό· η πρώτη παράδοση, ένα σφάλμα στο backend ή η ακύρωση/διακοπή της παρακολούθησης προκαλούν αναμετάδοση του κλεισίματος.

Αφού απελευθερωθούν όλοι οι αποδέκτες ή καλεστεί το `SignalWatch::cancel`/`abort`, η εργασία αναμετάδοσης ολοκληρώνεται την επόμενη παράδοση.

### Σφάλματα

Το `SignalError` διακρίνει τέσσερις κατηγορίες καταστάσεων: το `Io` αναμεταδίδει απευθείας τα σφάλματα του υποκείμενου συστήματος, το `EmptySet` δηλώνει κενό σύνολο σημάτων, το `Unsupported` δηλώνει ότι το backend δεν υποστηρίζει το ζητούμενο σήμα, ενώ το `NoRuntime` δηλώνει ότι το τρέχον νήμα δεν βρίσκεται στο πλαίσιο εκτέλεσης του `hio_exec`· επιπλέον, υλοποιεί το `From<SignalError> for io::Error`.

## Λεπτομέρειες αξιολόγησης επιδόσεων

${ ./bench/detail.md }
