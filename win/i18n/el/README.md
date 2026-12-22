[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Το backend Windows του hio runtime, στοχευμένο στο εργαλειοσύνολο MSVC, υλοποιείται άμεσα με θύρες ολοκλήρωσης και το `IoRing` του Windows 11, παρέχοντας στον μονοπύρη κύκλο εκτέλεσης τοπολογία ομάδων επεξεργαστών, εγρήγορση μεταξύ νημάτων, TCP, UDP, sockets επιπέδου Unix και αρχέτυπα αρχείων.

Οι θύρες ολοκλήρωσης στο Windows δεν διακρίνουν τύπο συμβάντος· μία αναμονή μπορεί ταυτόχρονα να συλλέξει πολλαπλές εγγραφές ολοκλήρωσης. Το `hio_win` δημιουργεί για κάθε κύκλο ιδιωτική θύρα με συνεκτέλεση 1, συγκεντρώνοντας αποστολή, συγκομιδή και εγρήγορση στο ίδιο νήμα· όταν οι λογικοί επεξεργαστές υπερβαίνουν τους 64, η συγγένεια κωδικοποιείται ανά ομάδα επεξεργαστών. Το επίπεδο αρχείων στο Windows 11 κανονίζει τα συμβάντα ολοκλήρωσης του `IoRing` μέσω `NtAssociateWaitCompletionPacket` στην ίδια θύρα, ενώ παλιότεροι πυρήνες και μη υποστηριζόμενες λειτουργίες εναλλάσσονται σε Overlapped.

## Βασικά χαρακτηριστικά

- Πολλαπλές ομάδες επεξεργαστών: Η `WinTopo` διαβάζει πυρήνες, κόμβους NUMA και συγγένεια ομάδων μέσω `GetLogicalProcessorInformationEx` και φιλτράρει τους επεξεργαστές που δεν είναι διαθέσιμους στην διαδικασία μέσω `GetProcessGroupAffinity`; η ταυτότητα CPU κωδικοποιείται ως `ομάδα << 6 | bit εντός ομάδας`, και κατά την τοποθέτηση καλείται `SetThreadGroupAffinity`.
- Θέσεις ολοκλήρωσης χωρίς αποκατάταξη: Κάθε επίκαιρη λειτουργία καταλαμβάνει μια θέση 64 bytes, ευθυγραμμισμένη σε γραμμή đệm· τα πρώτα 32 bytes καλύπτουν ακριβώς ένα 64-bit `OVERLAPPED`· η διεύθυνση που επιστρέφει ο πυρήνας είναι η διεύθυνση της θέσης· μια đệm 4KB σελίδας αντιστοιχίζει τη διεύθυνση στη θέση, ενώ ξένες ή περηνείς διευθύνσεις απορρίπτονται χωρίς αναφορά. Μία κλήση `GetQueuedCompletionStatusEx` συλλέγει έως 256 εγγραφές.
- Εγρήγορση χωρίς σύστημα κλήσεων: Το `WinWake` συντονίζει αποστολέα και κύκλο-στόχο με κοινό τριστατικό σημαία (εκτελούμενο, ειδοποιημένο, ανενεργό)· όταν ο κύκλος-στόχος εκτελείται ή υπάρχει ήδη εκκρεμής ειδοποίηση, αλλάζει μόνο το ατομικό σήμα· μόνο όταν ο στόχος έχει περάσει σε ανενεργό αποστέλλεται εγγραφή εγρηγορής μέσω `PostQueuedCompletionStatus`.
- Αργή ανάλυση εκτεταμένων δεικτών: Τα `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` αναζητούνται μία φορά ανά κύκλο ανά οικογένεια διευθύνσεων και το αποτέλεσμα αποθηκεύεται σε đệm, ακόμη και σε αποτυχία. Κατά την αρχικοποίηση, καθεμία οικογένεια διευθύνσεων εξετάζεται με `XP1_IFS_HANDLES`; όταν υποστηρίζεται, ορίζονται `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` και `FILE_SKIP_SET_EVENT_ON_HANDLE`, οπότε οι συγχρονικές ολοκληρώσεις δεν αποστέλλουν πλέον εγγραφές.
- Διαχειριζόμενη λήψη: Το `tcp_recv_managed` πρώτα περιμένει αναγνωσιμότητα με μηδενό-byte `WSARecv`, χωρίς να κατέχει buffer· στη συνέχεια διαβάζει τον αριθμό αναγνωστών bytes μέσω `FIONREAD`, δανείζεται την πλησιέστερη τάξη μεγέθους ως ενδεικτική και διαβάζει σε μία κίνηση.
- Τμηματοποίηση και συγχώνευση UDP: Το `UDP_SEND_MSG_SIZE` παρέχει τμηματοποίηση στο σημείο αποστολής (USO), έως 512 τμήματα ανά αποστολή, όριο φορτίου IPv4 65507 bytes και IPv6 65487 bytes· το `UDP_RECV_MAX_COALESCED_SIZE` ενεργοποιεί συγχώνευση στο σημείο λήψης (URO), τα `UDP_COALESCED_INFO` και η κατηγορία κίνησης αποκωδικοποιούνται από τα ελεγκτικά buffer του `WSAMSG` με έλεγχο ορίων. Κατά την υιοθεσία sockets, το `SIO_UDP_CONNRESET` απενεργοποιεί την αναφορά σφάλματος ICMP port unreachable.
- Sockets επιπέδου Unix: Stream sockets `AF_UNIX` από το Windows 10 και έπειτα, διαδρομές κωδικοποιημένες σε UTF-8 και τερματισμένες με NUL, απορρίπτονται κενές διαδρομές, αφηρημένα ονόματα, εσωτερικά NUL και υπερβολικά μεγάλες διαδρομές· ο πελάτης πριν συνδεθεί πρώτα δένει τρι-βαθμίδα κενή διεύθυνση. Σε `WSAEADDRINUSE` διαγράφεται μόνο το αρχείο socket που παραμένει σημείο επανερμηνείας και η δοκιμαστική σύνδεση επιστρέφει `WSAECONNREFUSED`.
- Αρχέτυπα αρχείων και καταλόγων: Το `IoRing` του Windows 11 αναλαμβάνει ορισμένες αναγνώσεις/εγγραφές και αποφόρτιση· επεγγραφές, λειτουργίες μεταδεδομένων και παλιότεροι πυρήνες χρησιμοποιούν Overlapped· αποκλειστικές κλήσεις για χρονομετρητές διαδρομής, αλλαγή μήκους, καταμέτρηση καταλόγου παραδίδονται σε μονονήμα `FsOffload` που εκκινείται την πρώτη χρήση. Το `TransmitFile` στέλνει διαστήματα αρχείου σε socket, με άνω όριο 0x7FFF_FFFE bytes ανά μεταφορά.

## Πύλες χαρακτηριστικών

| Ονομα χαρακτηριστικού | Συν-ενεργοποίηση | Νέα ικανότητα                                                                                        |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Προεπιλεγμένο κενό χαρακτηριστικό | Καμία | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Καμία | Υλοποιήσεις `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`                       |
| `tcp`      | `net` | Υλοποίηση `TcpDriver`, σύνδεση `AcceptEx`/`ConnectEx`, διανυσματική αποστολή/λήψη, διαχειριζόμενη λήψη |
| `udp`      | `net` | Υλοποίηση `UdpDriver`, δέσμια 64 πακέτων, USO/URO, ECN                                                 |
| `uds`      | `net` | Υλοποίηση `UdsDriver`, κωδικοποίηση διαδρομών `AF_UNIX` και ανακλήσεις περηνών διαδρομών               |
| `fs`       | Καμία | `WinFile`, `IoRingSummary`, υλοποίηση `FsDriver`, ανίχνευση `IoRing` και `FsOffload`                    |
| `signal`   | Καμία | `WinSignal`, υλοποίηση `SignalDriver`, `simulate_ctrl_event`                                          |

Όταν είναι ταυτόχρονα ενεργά τα `fs` και `tcp`, το `WinDriver` υλοποιεί επιπλέον `SendFileDriver`, παρέχοντας `send_file_handle` και `send_file_raw`, χρησιμοποιώντας `TransmitFile` για τη μεταφορά από αρχείο σε socket.

## Διάταξη αρχείων

- `src/lib.rs`: οργάνωση μονάδων, πύλες χαρακτηριστικών και δημόσιες εξαγωγές ρίζας crate.
- `src/error.rs`: `WinError` και μετατροπή σε `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, πίνακας θέσεων, đệm διευθύνσεων σελίδας και συγκομιδή θύρας ολοκλήρωσης.
- `src/topo.rs`: `WinTopo`, ανίχνευση ομάδων επεξεργαστών και NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: τριστατική σημαία εγρηγορής και εγρήγορση μέσω `PostQueuedCompletionStatus`, υλοποίηση `WinWake`.
- `src/ioring.rs`: δυναμική φόρτωση `IoRing`, `IoRingBridge`, `IoRingSummary` και συσχέτιση πακέτου αναμονής ολοκλήρωσης.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, đệm επεκτάσεων Winsock και κωδικοποίηση διευθύνσεων.
- `src/tcp.rs`: υλοποίηση `TcpDriver`, `AcceptEx`/`ConnectEx`, διανυσματική αποστολή/λήψη, διαχειριζόμενη λήψη και `TransmitFile`.
- `src/udp.rs`: υλοποίηση `UdpDriver`, δέσμια αποστολή/λήψη, μηνύματα ελέγχου USO/URO και εναλλαγή ανά πακέτο.
- `src/uds.rs`: υλοποίηση `UdsDriver`, κωδικοποίηση τοπικής διεύθυνσης και ανακλήσεις περηνών διαδρομών.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` και αρχέτυπα Overlapped αρχείων.
- `src/signal.rs`: εγγραφή συμβάντων κονσόλας και `WinSignal`.
- `examples/wake_cancel.rs`: επίδειξη εγρηγορής μεταξύ νημάτων, βοηθητικής αποστράγγισης, σταδιακής αποστολής και ανακλήσεως ανενεργών.

## Χρήση και διεπαφή

Το ακόλουθο πλήρες και εκτελέσιμο παράδειγμα αντιστοιχεί στο `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one Windows loop.

#[cfg(target_os = "windows")]
use std::io;

#[cfg(target_os = "windows")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};
  use hio_win::{AuxDrain, WinClock, WinPlatform, WinTopo, mono_now_ns};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = WinPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Windows addresses at most 64 CPUs per processor group, so placement uses
    // the group-aware affinity the topology encoded into the CPU identifier.
    WinTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = WinPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = WinClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel record, so the sender keeps
    // ringing until one wake record was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake record must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // No operation is staged for the kernel, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation returns every slot and abandoned payload.
    driver.reclaim_idle();
    assert_eq!(driver.live_slot_cnt(), 0, "every slot must be released");
    assert_eq!(driver.orphan_cnt(), 0, "no abandoned future may remain");
    Ok(())
  }
}

#[cfg(target_os = "windows")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "windows"))]
fn main() {}
```

### Βασικός driver και εγρήγορση μεταξύ νημάτων

- Το `WinPlatform` υλοποιεί `Platform`, το `probe_topo` επιστρέφει `WinTopo`, το `new_driver` δημιουργεί `Rc<WinDriver>` δεσμευμένο στο τρέχον νήμα και `WinWake` που μπορεί να περάσει μεταξύ νημάτων· το `WinDriver::new` είναι ισοδύναμα διαθέσιμο.
- Το `WinDriver` υλοποιεί `IoDriver`: το `flush_submit` πρώτα εκτρέπει βοηθητικές πηγές και παράδοση σημάτων, όταν το `fs` είναι ενεργό αποφορτίζει επιπλέον την ουρά δακτυλίου· το `submit_wait(None)` περιμένει ολοκλήρωση, εγρήγορση ή σήμα, το `Some(d)` περιορίζει τη διάρκεια αναμονής, μηδενική διάρκεια κάνει μία μη αποκλειστική συγκομιδή· το `reclaim_idle` ανακτά ανενεργές σελίδες θέσεων, ορφανά φορτία και λήξαντες αδύναμους ανακλητές· παρέχει επίσης `has_dirty_reclaim`, `raw_poll_handle` και `local_wake`.
- Το `WinDriver` διαθέτει `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` και `nop_with_buf`· μετά την ενεργοποίηση `net` παρέχει `wsa_ext_query_cnt`.
- Το `AuxDrain::drain` επιστρέφει τον αριθμό εγγραφών που επεξεργάστηκε σε αυτόν τον γύρο. Το `submit_wait` εκτρέπει τις εγγεγραμμένες πηγές μία φορά πριν μπει στον πυρήνα και μία μετά την επιστροφή, ώστε οι εγγραφές που σπρώχνει το κύριο νήμα να μην περιμένουν χρονομετρητή, ενώ οι εγγραφές από άλλα νήματα φτάνουν μαζί με την εγρήγορση.
- Το `WinWake` υλοποιεί `RemoteWake`, το `wake` καλείται από οποιοδήποτε νήμα. Μετά το κλείσιμο του handle η κλήση γίνεται no-op· όταν ο κύκλος-στόχος εκτελείται ή έχει εκκρεμής ειδοποίηση, αλλάζει μόνο η κοινή σημαία· μόνο όταν ο στόχος είναι ανενεργός αποστέλλεται εγγραφή εγρηγορής. Το `post_cnt` μετρά τις πραγματικές αποστολές στον πυρήνα.

### Ανίχνευση τοπολογίας και ρολόι

- Το `WinTopo` υλοποιεί `Topology`, διαβάζει πυρήνες, κόμβους NUMA και ομάδες επεξεργαστών, φιλτράρει ανά ομάδες διαθέσιμες στην διαδικασία και ταξινομεί το `allowed_cpu_li` ανά κόμβο, φυσικό πυρήνα και αριθμό. Το `pin_current` δένει το τρέχον νήμα με συγγένεια ομάδας, το `pin_verify` διαβάζει πίσω αριθμό ομάδας και μάσκα για επαλήθευση.
- Το `WinClock` υλοποιεί `Clock`, τα `now_ns` και `mono_now_ns` διαβάζουν τον μετρητή απόδοσης· η συχνότητα διαβάζεται και αποθηκεύεται σε đệm μόνο στην πρώτη ερώτηση· η μετατροπή χρησιμοποιεί ενδιάμεση τιμή 128-bit για αποφυγή υπέρβασης.
- Η μονάδα `platform` υπάρχει μόνο σε κατασκευές Windows, το `IS_NATIVE` είναι πάντα αληθές.

### Γενικά sockets και buffers

Απαιτείται η ενεργοποίηση του `net`.

- Το `UnboundSock` περιβάλλει περιγραφέες που δεν ανήκουν ακόμα σε κύκλο, υλοποιεί `AsRawSocket` και `AsSocket`, μπορεί να δει οικογένεια πρωτοκόλλου και τύπο μέσω `domain` και `sock_type`, και μετακινείται από τιμή μεταξύ νημάτων.
- Το `WinSock` είναι socket που έχει ήδη υιοθετηθεί από κύκλο, παρέχει `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` και `is_bound`, υλοποιεί `AsRawSocket`· μετά την ενεργοποίηση `tcp` υλοποιεί επιπλέον `AsKtlsFd`. Κατά την αφαίρεση, ακυρώνονται πρώτα όλες οι επίκαιρες λειτουργίες του handle και μετά κλείνει ο περιγραφέας.
- Το `WinBufPool` παρέχει `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` και `mapped_byte_cnt`· το `WinManagedBuf` παρέχει `len`, `cap`, `is_empty`, `class`, `as_slice` και υλοποιεί `Deref<[u8]>` και `AsRef<[u8]>`.
- Το `WinDriver` υλοποιεί `NetDriver`, παρέχοντας `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` και `sock_close`. Όλα τα sockets ανοίγουν σε τρόπο επικάλυψης, μη κληρονομούμενο, και ρυθμίζονται σε μη αποκλειστικό· κατά την υιοθεσία δένονται στη θύρα του τρέχοντος κύκλου και εφαρμόζεται μέσω `SockCfg` η ανακύκλωση διευθύνσεων, `TCP_NODELAY`, buffers αποστολής/λήψης και `IPV6_V6ONLY`.

### Μεταφορά TCP

- Μετά την ενεργοποίηση του `tcp`, το `WinDriver` υλοποιεί `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` και `tcp_shutdown`.
- Το `tcp_accept_unbound` αποδέχεται με `AcceptEx`, οι νέοι περιγραφέες ανοίγουν εκτός θύρας και μπορούν να μετακινηθούν σε άλλους πυρήνες πριν την υιοθεσία· το `tcp_connect` και το `tcp_connect_with` χρησιμοποιούν `ConnectEx` για δημιουργία σύνδεσης, το δεύτερο στέλνει το πρώτο πακέτο μαζί με τη χειραψία.
- Η διανυσματική αποστολή/λήψη οριοθετείται σε 16 ενσωματωμένα `WSABUF`· πέραν αυτών μετακινείται στη σωρό· το `tcp_send_zc` είναι ίδιο με το `tcp_send`, η επικαλυπτική αποστολή από μόνη της δεν αντιγράφει πλέον το buffer του καλούντος.
- Το `tcp_recv_managed` περιμένει αναγνωσιμότητα με μηδενό-byte `WSARecv`, διαβάζει `FIONREAD` και δανείζεται τον ελάχιστο όγκο μπλοκ από τον δείκτη· όταν τα δεδομένα ληφθούν από άλλο αναγνώστη, το μπλοκ του δείκτη επιστρέφεται και περιμένει ξανά.
- Όταν είναι ταυτόχρονα ενεργά τα `fs` και `tcp`, το `WinDriver::send_file_handle` και το `SendFileDriver::send_file_raw` χρησιμοποιούν `TransmitFile` για μεταφορά σε μπλοκ, άνω όριο μπλοκ 0x7FFF_FFFE bytes· όταν το αρχείο τελειώνει πρόωρα, επιστρέφονται τα bytes που ήδη στάλθηκαν.

### Δέσμια και τμηματοποίηση UDP

Απαιτείται η ενεργοποίηση του `udp`.

- Το `WinDriver` υλοποιεί `UdpDriver`, περιλαμβάνοντας συγχρονική ρύθμιση (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ασύγχρονη μονοπακέτο και δέσμια αποστολή/λήψη (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) και μη αποκλειστικό γρήγορο μονοπάτι (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Το όριο ανά δέσμη είναι 64 ντταγράμματα, η τμηματοποιημένη αποστολή μέχρι 512 τμήματα. Το `gso_max_seg` διαβάζει `UDP_SEND_MSG_SIZE` για να καθορίσει αν ο παροχέας υποστηρίζει USO· όταν υποστηρίζεται επιστρέφει το πλήρες προϋπολογισμό φορτίου, αλλιώς επιστρέφει 1· σφάλματα μη υποστήριξης ή υπέρβασης ορίου εναλλάσσονται αυτόματα σε ανά-πακέτο αποστολή.
- Το `set_gro` χρησιμοποιεί `UDP_RECV_MAX_COALESCED_SIZE` για εναλλαγή συγχώνευσης λήψης· μη διαθέσιμοι παρόχες αγνοούν τη ρύθμιση. Τα ελεγκτικά buffer των μηνυμάτων λήψης επαληθεύονται ένα-ένα ανά μήκος και μετατόπιση· όταν είναι τρωμένα ή βλαμμένα, η αποκωδικοποίηση σταματά.
- Το `set_tos_ecn` γράφει `IP_TOS` για IPv4, `IPV6_TCLASS` για IPv6· ο αποδέκτης λαμβάνει τα δύο κάτω bits από την κατηγορία κίνησης που επισυνάπτεται μέσω `IP_RECVTOS` ή `IPV6_RECVTCLASS` ως κώδικα ECN.
- Τα datagram sockets κατά την υιοθεσία ρυθμίζουν `SIO_UDP_CONNRESET = FALSE` για να εμποδίσουν το ICMP port unreachable να εμφανιστεί ως `WSAECONNRESET` σε μετέπειτα λήψεις· ταυτόχρονα ενεργοποιείται `IP_RECVTOS`, για IPv6 επιπλέον `IPV6_RECVTCLASS` και `IP_RECVTOS`.

### Sockets επιπέδου Unix

Απαιτείται η ενεργοποίηση του `uds`.

- Το `WinDriver` υλοποιεί `UdsDriver`, παρέχοντας `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` και `uds_shutdown`.
- Οι διαδρομές πρέπει να είναι διαδρομές συστήματος αρχείων κωδικοποιήσιμες σε UTF-8· κενές διαδρομές, αφηρημένα ονόματα με πρώτο byte NUL, εσωτερικά NUL και μήκη που μαζί με το τελικό NUL δεν χωρούν στο `sun_path` απορρίπτονται.
- Το Windows απαιτεί το socket-στόχος του `ConnectEx` να έχει πρώτα τοπική διεύθυνση, οπότε ο πελάτης πρώτα δένει τρι-βαθμίδα κενή διεύθυνση· το `AcceptEx` σε κάθε λήψη κρατά πλήρη αποθήκευση διευθύνσεων και για τις δύο πλευρές μαζί με το περιθώριο που απαιτεί η τεκμηρίωση.
- Όταν το `uds_bind` αντιμετωπίζει `WSAEADDRINUSE`, ελέγχει την εγγραφή: μόνο τα αρχεία socket που παραμένουν σημεία επανερμηνείας και η δοκιμαστική σύνδεση επιστρέφει `WSAECONNREFUSED` διαγράφονται και ξαναδοκιμάζονται· ενεργοί ακροβάτες, κανονικά αρχεία, καταλόγοι και συμβολικοί σύνδεσμοι αφήνονται όπως είναι.

### Λειτουργίες αρχείων και αποστολή χωρίς αντίγραφο

Απαιτείται η ενεργοποίηση του `fs`.

- Το `WinFile` υλοποιεί `AsRawHandle` και `Debug`. Τα handles αποθηκεύονται ως `Rc<OwnedHandle>`, κάθε επίκαιρη λειτουργία κατέχει το δικό της κλώνο· μετά την ακύρωση του future και απόρριψη της τιμής, ο τελευταίος κατέχων το κλείνει.
- Το `WinDriver` υλοποιεί `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, καθώς και `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Τα `file_read_at` και `file_write_at` αποστέλλονται στο `IoRing` όταν είναι διαθέσιμο· επεγγραφές και μη υποστηριζόμενα handles αρχείων πάνε σε Overlapped· το `file_sync` προτιμά αποφόρτιση δακτυλίου, σε αποτυχία παραδίδεται στο `FsOffload`· τα `file_set_len` και `file_alloc` ολοκληρώνονται με `SetFileInformationByHandle` και `FileEndOfFileInfo` και `FileAllocationInfo` αντίστοιχα, το δεύτερο μόνο διευρύνει την κράτηση χωρίς να τη συρρικνώνει· το `file_advise` δεν αλλάζει δεδομένα, επιστρέφει επιτυχία άμεσα.
- Τα `overlapped_read_at` και `overlapped_write_at` επιβάλλουν τη διαδρομή θύρας ολοκλήρωσης, επιτρέποντας τη δέσμευση της εναλλακτικής κλάδου σε πυρήνα που υποστηρίζει δακτύλιο για επαλήθευση. Τα `fs_offload_pending_cnt` και `fs_offload_orphan_cnt` παρατηρούν εκκρεμείς και ακυρωμένους αλλά μη συγκομιδευμένους καθήκοντες.
- Το `FsOffload` εκκινείται στην πρώτη αποκλειστική κλήση αρχείου, μονονήματος εκτελεί άνοιγμα, συγχρονισμό, αλλαγή μήκους, προ-αποκατάταξη, μεταδεδομένα και λειτουργίες καταλόγου· καθήκοντα φτάνουν μέσω καναλιού, αποτέλεσμα ολοκλήρωσης και μία εγρήγορση επιστρέφουν στον κύκλο· όταν ο κύκλος τερματίζεται, πρώτα κλείνει το κανάλι και μετά περιμένει το νήμα να τελειώσει.
- Το `ioring_info` επιστρέφει `Option<IoRingSummary>`, όπου τα `version`, `sq_size`, `cq_size` και τα `can_read`, `can_write`, `can_flush`, `can_cancel` περιγράφουν τον τρέχοντα δακτύλιο· τα `ioring_sentinel_cnt` και `ioring_cqe_cnt` μετρούν εγγραφές εγρηγορής και στοιχεία ολοκλήρωσης. Όταν ο δακτύλιος δεν είναι διαθέσιμος, όλες οι λειτουργίες διατηρούν εναλλαγή Overlapped.

### Σήματα κονσόλας

Απαιτείται η ενεργοποίηση του `signal`.

- Το `WinSignal` είναι handle εγγραφής συμβάντων κονσόλας, το `WinDriver` υλοποιεί `SignalDriver`: το `signal_supported` επιστρέφει `SignalSet::SHUTDOWN`, καλύπτοντας διακοπή, έξοδο, κλείσιμο, αποσύνδεση και τερματισμό (`CTRL_CLOSE_EVENT` χαρτογραφείται σε `SignalKind::Close`, το `SignalKind::Hangup` παρέχεται μόνο από Unix και εδώ επιστρέφει μη υποστηριζόμενο)· το `signal_open` επαληθεύει το ζητούμενο σύνολο, το `signal_next` περιμένει την επόμενη παράδοση. Το handle αναφέρεται μόνο αδύναμα στον κύκλο· μετά την καταστροφή του κύκλου οι κλήσεις επιστρέφουν σφάλμα· χρήση του handle μέσω driver άλλου κύκλου απορρίπτεται, το `signal_close` ισόρροπα απελευθερώνει την εγγραφή. Πριν ανοίξει νέο handle, πρώτα συλλέγονται οι ιστορικές παραδόσεις, τα συμβάντα δεν επαναπαράγονται πάνω του.

### Cross-build εκτός Windows

Σε μη-Windows στίγματα, οι μονάδες driver, δικτύου, αρχείων και σημάτων δεν συγκομπίρονται· εξαγείγεται μόνο το `WinError` και το `From<WinError> for io::Error`, η μονάδα `platform` επίσης δεν υπάρχει. Το υπερκείμενο workspace μπορεί έτσι να ολοκληρώσει cross-platform μεταγύρισμα και έλεγχο σε Linux, macOS κ.ά.
