# hio_posix

Die POSIX-Gemeinschaftsgrundlage des hio-Runtimes, die die gemeinsamen Unix-Fähigkeiten der Linux- und macOS-Backends bündelt: Systemaufruf-Wiederholung, Socket-Adressen und -Optionen, Unix-Domain-Sockets, Dateisystemaufrufe und Signal-Mapping. Linux-spezifische Topologie-Erkennung, Signal-Engine, Batch-Verzeichnis-Scans, Prozessableitung und Dateibeobachtung werden von [hio_linux_sys](https://docs.rs/hio_linux_sys) bereitgestellt; der portable Teil der Shared-Memory-Mappings und der Kindprozess-Umgebungs-Codierung verbleibt hier; der blockierende Dateipool und der generische Dateivertrag werden von [hio_fsblock](https://docs.rs/hio_fsblock) bereitgestellt.

Die Bereitschaftsschleifen der beiden System-Backends unterscheiden sich, doch die zugrundeliegenden Systemaufrufe sind nahezu identisch. Diese Code an einer Stelle zu bündeln, damit die Backends nur ihre jeweiligen Abschlussmechanismen beibehalten und die Kernel-Adaptierungsunterschiede in `cfg`-Branches zentral ausgedrückt werden.

## Kernmerkmale

- Einmaliges Encodieren von Socket-Adressen: `SockAddrBuf` unterstützt sowohl die Adressen fester Länge von Linux als auch den `sin_len`-Präfix von Darwin; bind, connect, accept und Namensabfragen teilen sich denselben Puffer.
- Duplikate von Unix-Domain-Sockets beseitigen: `SockAddrUn`, `bind_fd` und `reclaim_stale` behandeln Dateipfade, Linux-Abstraktionsnamenräume und die Erkennung verbliebener Sockets einheitlich.
- Vereinheitlichtes Signal-Mapping: Die Konvertierung zwischen POSIX-Signalnummern und `SignalKind` wird nur einmal gepflegt. Die `sigaction`-Handler, Wake-Up-Deskriptor-Slots und die prozessweite Registry von Linux werden von hio_linux_sys bereitgestellt; macOS `kqueue` behält seinen eigenen Installations- und Übertragungsmechanismus.
- Portabler Shared Memory: `PosixShm` vereinheitlicht `MAP_SHARED`-Mappings, Längenvalidierung der Backing-Objekte, Deskriptor-Übernahme und -Freigabe; die Erstellungsmethode wird weiterhin von den jeweiligen Backends bereitgestellt.
- Kindprozess-Grundlage: `encode_env_pair` / `build_envp` schließen die Umgebungs-Codierung vor fork oder `posix_spawn` ab; `proc_kill` sendet Standard-Signale einheitlich.
- Registrierung schwacher Hooks: `AuxList` verwendet `WeakHookList` aus [hio_slab](https://docs.rs/hio_slab) zur Aufbewahrung schwacher Hooks. In jeder Runde werden überlebende Hooks zu `Rc` hochgestuft und an den Aufrufer übergeben; Callbacks werden nach Ablauf der Leihdauer ausgeführt, rekursive Schleifen sind zulässig, und tote Hooks werden mit derselben Räumung entfernt.

## Feature-Gates

- Standardmäßig leere Features: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, ganzzahlige Socket-Optionen, `configure_fd`, `apply_sock_cfg`, `iov_dst`; in `net_ext` zusätzlich Keepalive, Linger, Broadcast, TTL, Multicast, `sock_fionread`, Batch-Obergrenzen und Hilfsfunktionen für Begleitdaten
- `tcp` (aktiviert gleichzeitig `net`): `connect_in_progress` / `take_sock_error` (gemeinsam mit `uds`)
- `udp` (aktiviert gleichzeitig `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux bietet zusätzlich `UdpAux`, `set_gro` sowie die Zustände `GSO_OFF` / `GSO_STUCK`
- `uds` (aktiviert gleichzeitig `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` aus `uds_pass` (die Obergrenze `MAX_PASS_FD` ist im `hio_trait`-Vertrag definiert) sowie Hilfsfunktionen für die Kodierung, Dekodierung und Validierung von `SCM_RIGHTS`-Steuerpaketen; `extract_pass_fd_into` fügt die Deskriptoren direkt an die Liste des Aufrufers an, ohne eine temporäre `Vec` zu benötigen
- `fs`: POSIX-Hilfsfunktionen für Öffnen/Synchronisieren/Vorallokieren/Empfehlen/Bereichssperren/Linken
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Bei Nicht-Unix-Zielen wird kein Modul kompiliert; die Crate lässt sich weiterhin normal bauen, was Workspace-Slice-Checks erleichtert.

## Dateiaufbau

- `src/lib.rs`: Modulorganisation und Feature-Gates.
- `src/err.rs`: Fehlerfang, Signal-Interruption-Wiederholung und Konstruieren ungültiger Argumente.
- `src/aux.rs`: Auxiliary-Completion-Hook-Registry `AuxList` (basierend auf `hio_slab::WeakHookList`) und Recycling der Wake-Up-Liste.
- `src/guard.rs`: Rohdeskriptor-Hilfsfunktionen `check_raw_fd` und `set_cloexec`.
- `src/net.rs`: Socket-Adressen, Namensauflösung, ganzzahlige Optionen, Konfigurationsanwendung sowie abgestufte Senden- und Empfangsgrößen.
- `src/net_ext.rs`: Keepalive, Linger, Broadcast, TTL, Multicast, `sock_fionread`, Batch-Obergrenzen sowie Dekodierung von Begleitdaten.
- `src/udp.rs`: GSO/GRO-Erkennungszustand für Linux-Datagramme in `UdpAux` sowie `set_gro`.
- `src/uds.rs`: Unix-Domain-Socket-Adressen, Öffnen, Binden und Recycling verwaister Dateien.
- `src/uds_pass.rs`: Übertragung von Deskriptoren über `SCM_RIGHTS`, der Steuerpuffer `CmsgPassBuf` sowie Hilfsfunktionen für Validierung und Kodierung/Dekodierung von Steuerpaketen.
- `src/fs.rs`: POSIX-Hilfsfunktionen für Datei- und Verzeichnis-Systemaufrufe.
- `src/signal.rs`: POSIX-Signalnummer- und Signalarten-Mapping, für alle Backends und hio_linux_sys gemeinsam.
- `src/shm.rs`: `MAP_SHARED`-Mappings und Shared-Memory-Deskriptor-Übernahme.
- `src/proc.rs`: Kindprozess-Umgebungs-Codierung und Signal-Sendung.
- `src/tty.rs`: Abfrage von Terminalinformationen und Schutz für den Rohmodus.

## Verwendung und Schnittstellen

Die folgenden Beispiele erfordern das `net`-Feature:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // IPv4- und IPv6-Adressen in einem encodiert; bind, connect und accept teilen denselben Puffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Systemaufrufe, die durch Signale unterbrochen werden, werden wiederholt; andere Fehler werden unverändert zurückgegeben.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Geschlossene Deskriptoren werden abgewiesen, um -1 nicht an den Kernel zu übergeben.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Socket-Adressen

`SockAddrBuf` fasst sowohl die festlängigen Adressen von Linux als auch das `sin_len`-Präfix von Darwin zusammen. `from_addr`, `as_ptr`, `addr_len` und `to_addr` decken `bind`, `connect`, `accept` und Namensauflösung ab. Die Adressspeicherung wird bedarfsgerecht initialisiert: `from_addr` schreibt nur die aktive Variante, `to_addr` liest je nach Länge nur das bereits geschriebene Präfix; im Sendepfad wird der hintere Teil des Speichers nicht mehr geleert.

### Socket-Optimierung

Das `net`-Modul stellt grundlegende Funktionen für die Adresskodierung und ganzzahlige Optionen bereit; `net_ext` implementiert darauf Keepalive, Linger, Broadcast, TTL, IPv4-Multicast, `sock_fionread` und `sock_peer`. `apply_sock_cfg` wendet `SockCfg` auf den Deskriptor an, `connect_in_progress` und `take_sock_error` verarbeiten den asynchronen Verbindungsaufbau; nach Aktivierung von `udp` kommen `set_sock_tos` / `set_sock_ttl` hinzu, die je nach Adressfamilie IPv4- oder IPv6-Felder befüllen.

### Datagram-Offloading

`UdpAux` zwischenspeichert den Erkennungsstatus von `UDP_SEGMENT` für jeden Linux-Datagramm-Socket: `GSO_OFF` bedeutet, dass der Kernel die Funktion ablehnt oder sie deaktiviert ist; `GSO_STUCK` bedeutet, dass ein neutraler Reset fehlgeschlagen ist und der Kernel fortan nach der erkannten Segmentlänge aufteilt. Beide Zustände gelten als deaktiviert; `gso_max_seg` gibt jeweils 1 bzw. `GSO_PROBE_SEG` zurück. `set_gro` schaltet die Zusammenführung auf der Empfangsseite ein oder aus; wenn der Kernel diese Option nicht implementiert, bleibt das bisherige Verhalten erhalten.

### Systemaufruf-Wiederholung

`retry_eintr` führt das Closure bei `EINTR`-Rückgabe erneut aus; `retry_eintr_size` behandelt Systemaufrufe, die `isize` zurückgeben; andere Fehler werden sofort als `IoError` zurückgegeben; `interrupted` und `would_block` dienen zur Unterscheidung von Wiederholung und Bereitschaft.

### Deskriptor-Hilfsfunktionen

`check_raw_fd` weist geschlossene Deskriptoren vor der Übergabe an den Kernel ab; `set_cloexec` markiert Deskriptoren als beim Schließen zu beenden.

### Deskriptorübergabe

Das `uds_pass`-Modul kapselt die Übertragung von Deskriptoren über `SCM_RIGHTS`: `CmsgPassBuf` stellt einen wortausgerichteten Steuerpuffer bereit, der in einer einzelnen Nachricht höchstens die im Vertrag festgelegte Anzahl `MAX_PASS_FD` von Deskriptoren tragen kann. `validate_send_pass` und `validate_recv_pass` prüfen vor dem Aufruf der Systemaufrufe die Nutzlastlänge, die Handle-Liste sowie die Empfangskapazität; `fill_pass_cmsg` schreibt die `SCM_RIGHTS`-Nachricht in `CmsgPassBuf` ohne eine zweite Grenzwertprüfung. `extract_pass_fd_li` extrahiert die Deskriptoren und setzt auf Nicht-Linux-Plattformen `FD_CLOEXEC`; bei einer `MSG_CTRUNC`-Abschneidung oder einem asynchronen Abbruch (über `close_pass_fd_li`) werden bereits installierte Deskriptoren mit O(1)-Speicheraufwand und ohne Heap-Allokation geschlossen.

### Schwache Hook-Registry

`AuxList` registriert Leere-Hooks mit `Weak<dyn AuxDrain>`; `register` fügt sie hinzu, `take_live` aktualisiert die aktiven Hooks, `give_back` gibt sie zurück, `reclaim_idle` entfernt tote Einträge entsprechend der Kapazität, `has_idle_capacity` ermöglicht es dem Event-Loop zu prüfen, ob eine Leerung erforderlich ist, und `wake_li` führt den Callback nach Beendigung der Ausleihe aus.
