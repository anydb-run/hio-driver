# hio_posix

Η κοινή POSIX βάση του hio runtime φιλοξενεί τις κοινές ικανότητες Unix που μοιράζονται τα backends Linux και macOS: επανάληψη κλήσεων συστήματος, διεύθυνσεις και επιλογές socket, Unix domain socket, κλήσεις συστήματος αρχείων και χαρτογράφηση σημάτων. Η αποκλειστικά του Linux ανίχνευση τοπολογίας, μηχανή σημάτων, μαζική σάρωση καταλόγων, παράγωγη διαδικασιών και παρακολούθηση αρχείων παρέχονται από το [hio_linux_sys](https://docs.rs/hio_linux_sys), ενώ τα μεταφορικά μέρη της χαρτογράφησης κοινής μνήμης και της κωδικοποίησης περιβάλλοντος υπο-διαδικασίας παραμένουν εδώ· το απορροφητικό file pool και η γενική σύμβαση αρχείων παρέχονται από το [hio_fsblock](https://docs.rs/hio_fsblock).

Τα δύο backends συστήματος έχουν διαφορετικούς βρόχους ετοιμότητας, αλλά οι υποκείμενες κλήσεις συστήματος είναι σχεδόν ταυτόμορφες. Τοποθετώντας τον κώδικα σε μία θέση, τα backends διατηρούν μόνο τους δικούς τους μηχανισμούς ολοκλήρωσης, ενώ οι διαφορές προσαρμογής kernel εκφράζονται συγκεντρωμένα μέσω κλάδων `cfg`.

## Βασικά χαρακτηριστικά

- Κωδικοποίηση διεύθυνσης socket μία φορά: το `SockAddrBuf` υποστηρίζει τόσο τις σταθερού μήκους διευθύνσεις Linux όσο και το προόφιο `sin_len` του Darwin· bind, connect, accept και αναζήτηση ονόματος μοιράζονται.
- Αφαίρεση διπλότυπων αντιγράφων Unix domain socket: τα `SockAddrUn`, `bind_fd`, `reclaim_stale` διαχειρίζονται ομοιόμορφα διαδρομές αρχείων, αφηρημένα όνοματα Linux και ανίχνευση υπολειμμάτων socket.
- Ενοποιημένη χαρτογράφηση σημάτων: η μετατροπή μεταξύ αριθμών σημάτων POSIX και `SignalKind` διατηρείται σε μία μόνο θέση. Οι επεξεργαστές `sigaction` του Linux, οι θύρες δαγκυλίου προτροπής και το μητρώο επιπέδου διαδικασίας φέρνονται από το hio_linux_sys· το `kqueue` του macOS διατηρεί τους δικούς του μηχανισμούς εγκατάστασης και μετάδοσης.
- Μεταφορική κοινή μνήμη: το `PosixShm` ενοποιεί την χαρτογράφηση `MAP_SHARED`, την επαλήθευση μήκους αντικειμένου υποστήριξης, την υιοθεσία και απελευθέρωση δαγκυλίων· ο τρόπος δημιουργίας παρέχεται από κάθε backend.
- Βάση υπο-διαδικασίας: το `encode_env_pair` / `build_envp` ολοκληρώνει την κωδικοποίηση περιβάλλοντος πριν από fork ή `posix_spawn`, ενώ το `proc_kill` παράδιδει ομοιόμορφα τα πρότυπα σήματα.
- Μητρώο ασθενών hook: το `AuxList` χρησιμοποιεί το `WeakHookList` του [hio_slab](https://docs.rs/hio_slab) για αποθήκευση ασθενών hook· κάθε γύρος αναβαθμίζει τα επιζώντα hook σε `Rc` και τα παρέχει στον κλήτη· τα callbacks εκτελούνται μετά τον τερματισμό του δανεισμού, επιτρέποντας επαναμετρικούς βρόχους· τα νεκρά hook αποκομίζονται στον ίδιο κύκλο εκκένωσης.

## Πύλες χαρακτηριστικών

- Προεπιλεγμένα κενά features: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, αριθμητικές επιλογές socket, `configure_fd`, `apply_sock_cfg`, `iov_dst`· keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, batch limits και auxiliary data helpers του `net_ext`
- `tcp` (ενεργοποιεί και το `net`): `connect_in_progress` / `take_sock_error` (κοινό με `uds`)
- `udp` (ενεργοποιεί και το `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`· στο Linux υπάρχουν επιπλέον `UdpAux`, `set_gro` και οι καταστάσεις `GSO_OFF` / `GSO_STUCK`
- `uds` (ενεργοποιεί και το `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, το `CmsgPassBuf` του `uds_pass` (το `MAX_PASS_FD` ορίζεται στην σύμβαση `hio_trait`) και `SCM_RIGHTS` control message κωδικοποίηση/αποκωδικοποίηση και επαλήθευση helpers· το `extract_pass_fd_into` προσθέτει άμεσα στη λίστα δρομολογίων του κλήτη, χωρίς προσωρινό `Vec`
- `fs`: βοηθήματα POSIX άνοιγμα/συγχρονισμός/προαποστοιχία/συμβουλή/κλείδα περιοχής/σύνδεσμος
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Στόχοι μη-Unix δεν μεταγλωττίζουν κανένα module, το crate οικοδομείται κανονικά, διευκολύνοντας έλεγχο τομής σε επίπεδο workspace.

## Διάταξη αρχείων

- `src/lib.rs`: οργάνωση modules και πύλες χαρακτηριστικών.
- `src/err.rs`: πολλαπλή λαθμάτων, επανάληψη διακοπής σημάτων και δημιουργία άκυρων παραμέτρων.
- `src/aux.rs`: μητρώο βοηθητικών hook ολοκλήρωσης `AuxList` (υπόγεια `hio_slab::WeakHookList`) και ανάκτηση λιστών προτροπής.
- `src/guard.rs`: βοηθοί πρώτων δαγκυλίων `check_raw_fd` και `set_cloexec`.
- `src/net.rs`: socket διευθύνσεις, αναζήτηση ονόματος, αριθμητικές επιλογές, εφαρμογή конфигурации και διαβάθμιση μεγέθους I/O.
- `src/net_ext.rs`: keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, batch limits και αποκωδικοποίηση auxiliary data.
- `src/udp.rs`: Linux datagram GSO/GRO ανακάλυψη κατάστασης `UdpAux` και `set_gro`.
- `src/uds.rs`: διευθύνσεις Unix domain socket, άνοιγμα, σύνδεση και ανάκτηση παρωχημένων αρχείων.
- `src/uds_pass.rs`: `SCM_RIGHTS` μεταβίβαση δρομολογίων, `CmsgPassBuf` control buffer, επαλήθευση και control message κωδικοποίηση/αποκωδικοποίηση helpers.
- `src/fs.rs`: βοηθοί κλήσεων συστήματος POSIX αρχείων και καταλόγων.
- `src/signal.rs`: χαρτογράφηση αριθμών σημάτων POSIX σε είδη σημάτων, κοινή για όλα τα backends και το hio_linux_sys.
- `src/shm.rs`: χαρτογράφηση `MAP_SHARED` και υιοθεσία δαγκυλίων κοινής μνήμης.
- `src/proc.rs`: κωδικοποίηση περιβάλλοντος υπο-διαδικασίας και παράδοση σημάτων.
- `src/tty.rs`: τερματικό πληροφορίες ερωτήματα και raw mode φρούδα.

## Χρήση και διασύνδεση

Τα παρακάτω παραδείγματα απαιτούν το χαρακτηριστικό `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Κωδικοποίηση διεύθυνσης IPv4 και IPv6 μία φορά· bind, connect, accept μοιράζονται τον ίδιο buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Όταν μια κλήση συστήματος διακοπεί από σήμα, επαναλαμβάνεται· άλλα σφάλματα επιστρέφουν ως έχουν.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Απόρριψη κλειστών δαγκυλίων, ώστε να μην περάσουμε -1 στον kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Διεύθυνσεις socket

Το `SockAddrBuf` καταγράφει ταυτόχρονα σταθερού μήκους διευθύνσεις Linux και `sin_len` prefix Darwin· τα `from_addr`, `as_ptr`, `addr_len` και `to_addr` καλύπτουν bind, connect, accept και αναζήτηση ονόματος. Η αποθήκευση διευθύνσεων αρχικοποιείται κατά την απαίτηση: το `from_addr` γράφει μόνο την ενεργή παράσταση, το `to_addr` διαβάζει μόνο το γραφμένο prefix κατά μήκος· η διαδρομή αποστολής δεν καθαρίζει πια το όριο αποθήκευσης.

### Ρυθμίσεις socket

Το модуль `net` παρέχει βασικές συναρτήσεις κωδικοποίησης διευθύνσεων και αριθμητικών επιλογών· το `net_ext` υλοποιεί από πάνω keep-alive, linger, broadcast, TTL, IPv4 multicast, `sock_fionread` και `sock_peer`. Το `apply_sock_cfg` εφαρμόζει το `SockCfg` στο δρομολόγιο· τα `connect_in_progress` και `take_sock_error` διαχειρίζονται ασύγχρονη σύνδεση· με ενεργό `udp` υπάρχουν επιπλέον `set_sock_tos` / `set_sock_ttl`, γράφοντας στα πεδία IPv4 ή IPv6 ανά οικογένεια διεύθυνσης.

### Αφορτίση datagram

Το `UdpAux` καταγράφει την κατάσταση ανακάλυψης `UDP_SEGMENT` κάθε datagram socket Linux: `GSO_OFF` σημαίνει απόρριψη ή απενεργοποίηση από τον πυρήνα, `GSO_STUCK` σημαίνει αποτυχία ουδέτερου reset· ο πυρήνας θα τοποθετεί κατά μήκος ανακάλυψης από εδώ και πέρα· και οι δύο καταστάσεις θεωρούνται απενεργοποιημένες, το `gso_max_seg` επιστρέφει 1 και `GSO_PROBE_SEG` αντίστοιχα. Το `set_gro` ενεργοποιεί/απενεργοποιεί τη συνένωση πλευράς λήψης· αν ο πυρήνας δεν υλοποιεί την επιλογή, διατηρείται η αρχική συμπεριφορά.

### Επανάληψη κλήσεων συστήματος

Το `retry_eintr` επαναλαμβάνει το closure όταν επιστρέφει `EINTR`, το `retry_eintr_size` διαχειρίζεται κλήσεις συστήματος που επιστρέφουν `isize`· άλλα σφάλματα επιστρέφονται άμεσα ως `IoError`, ενώ `interrupted` και `would_block` διακρίνουν επανάληψη από ετοιμότητα.

### Βοηθοί δαγκυλίων

Το `check_raw_fd` απορρίπτει κλειστά δαγκύλια πριν περάσουν στον kernel, το `set_cloexec` σημαίνει τα δαγκύλια ως close-on-exec.

### Μεταβίβαση δρομολογίων

Το модуль `uds_pass` περιλαμβάνει τη μεταβίβαση δρομολογίων `SCM_RIGHTS`: το `CmsgPassBuf` παρέχει word-aligned control buffer, ένα μήνυμα μεταφέρει το πολύ `MAX_PASS_FD` δρομολόγια από τη σύμβαση. Το `validate_send_pass` και το `validate_recv_pass` επιβεβαιώνουν μήκος φορτίου, λίστα handles και χωρητικότητα λήψης πριν από τη system call· το `fill_pass_cmsg` γράφει το `SCM_RIGHTS` μήνυμα στο `CmsgPassBuf` χωρίς δεύτερο έλεγχο ορίου· το `extract_pass_fd_li` εξάγει δρομολόγια και σημαδεύει `FD_CLOEXEC` σε μη-Linux πλατφόρμες· σε `MSG_CTRUNC` διακοπή ή ασύγχρονη ακύρωση (`close_pass_fd_li`), τα εγκατεστημένα δρομολόγια κλείνουν με O(1) χώρο και μηδενική alloqueση heap.

### Μητρώο αδρανών hook

Το `AuxList` καταχωρεί hook αποφόρτισης μέσω `Weak<dyn AuxDrain>`, το `register` προσθέτει, το `take_live` αναβαθμίζει τα ζωντανά hook, το `give_back` επιστρέφει, το `reclaim_idle` αποκόπτει νεκρά στοιχεία βάσει χωρητικότητας, το `has_idle_capacity` επιτρέπει στον βρόχο γεγονότων να κρίνει αν απαιτείται αποφόρτιση, και το `wake_li` εκτελεί το callback μετά το τέλος του δανεισμού.
