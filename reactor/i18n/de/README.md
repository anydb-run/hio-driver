# hio_reactor

Die von den hio-Readiness-Backends geteilte Socket-Engine, von Linux `epoll` und macOS `kqueue` gemeinsam genutzt: Single-Core-Readiness-Cache, generationsbasierte Readiness-Tabelle, sämtliche Operationen für Ströme / Datagramme / Unix-Domains sowie die Rückgabe-Hooks des verwalteten Pufferspools.

Die Readiness-Wartung, `EAGAIN`-Wiederholungen, die Batch-Metadaten-Dekodierung und die Pufferleih-Logik der beiden Backends sind identisch; die Unterschiede beschränken sich auf die Registrierungsaufrufe und wenige Strategiekonstanten. Nach Zentralisierung des Engines an einer Stelle behalten die Backends nur noch den Event-Loop, die öffentlichen Handle-Typen und die plattformspezifischen Systemaufrufe.

## Kernmerkmale

- Single-Core-Readiness-Cache: Jeder Socket verfügt über einen eigenen gecachten Readiness-Status und einen Wecker; der Hot-Path liest direkt vom Handle – weder wird der Driver geliehen noch eine Tabelle abgefragt; die Schleife behält nur schwache Slots, um Kernel-Events in Handles zurückzuübersetzen.
- Segmentierte generationsbasierte Readiness-Tabelle: Slots werden in Segmente à `READY_PER_SEG` aufgeteilt, die Generation wird inkrementiert und bei Überschreitung zurückgesetzt, um zu verhindern, dass alte Events auf wiederverwendete Slots treffen; freie Segmente am Ende werden beim Recycling-Trimm entfernt, leere Segmente in der Mitte werden an Ort und Stelle wiederverwendet, aktive Schleifen werden nicht durch Recycling-Timer geweckt.
- Statische Monomorphisierung: `ReactorHost` beschreibt nur Registrierung, Write-Readiness-Überwachung, Recycling-Hooks und Plattformstrategie; geteilte Typen wie `Sock<H>`, `SockReadyTable` werden zur Compile-Time für jedes Backend monomorphisiert, ohne dynamischen Dispatch.
- Einheitliche Protokollimplementierung: Ströme, Datagramme, Unix-Domains, erweiterte Optionen und `SCM_RIGHTS`-Deskriptorübergabe werden jeweils nur einmal implementiert; die Backends referenzieren lediglich die Makros `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` – die Vertragsweiterleitung wird zur Compile-Time generiert.
- Kohäsive Plattformunterschiede: Linux' on-demand Write-Readiness, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC` sowie Darwins permanente Doppel-Filter, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` werden zu `ReactorHost`-Konstanten und `UdpBatchHost` / `StreamVecHost` / `SendFileHost`-Hooks zusammengeführt; `SendFileHost` deklariert nur das Einmalkontingent und einen Kernelaufruf.
- Verwaltete Puffer bleiben im Ursprungskern: Der Pufferspool registriert nur schwache Recycling-Hooks (`hio_slab::WeakHookList`); die tatsächlichen Blöcke werden weiterhin vom Pool besessen und im Kern recycelt, der sie erstellt hat; inaktive Verbindungen belegen keine Lese-Puffer.
- Angeschlossene Datagramme: `udp_send_connected` / `try_send_connected` lassen die Zieladresse weg und nutzen `send` direkt, um `EISCONN` auf verbundenen Sockets zu vermeiden.
- Peer-Cache: Adoption und `udp_connect` vermerken den Peer eines verbundenen Datagram-Sockets; beim Senden wird die Zieladresse anhand dieses Caches validiert, statt jedes Mal `getpeername` aufzurufen; bei Verbindungsfehlern wird der Kernel neu abgefragt – der Cache spiegelt nur den tatsächlichen Zustand wider.
- Datagram-Tuning-Zugriff: `SockReady` speichert den GSO-Erkennungszustand von Linux `UdpAux`; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` und `dont_frag_ok` werden an `hio_posix::udp` und `hio_posix::net` weitergegeben, sodass beide Backends für denselben Socket konsistente Ergebnisse liefern.
- Spekulativer Lese-Fast-Path: Verwaltete Datagram-Empfänge versuchen zuerst zu lesen und zu blockieren, wenn der gecachte Kernel-Readiness-Status noch gültig ist; Daten, die nach dem Lesen des gesamten Fensters übrig bleiben, müssen nicht auf das nächste Kernel-Event warten; abgewiesene Interest-Änderungen melden weiterhin zuerst den Fehler.

## Feature-Gates

- Standardmäßig leer: `ReactorInner`（leerer Zustand, wenn keine Netzwerk-Teile enthalten sind）
- `net`（aktiviert mit `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`）: `ReactorHost`, `Sock`, `UnboundSock`, Readiness-Tabelle, Stream-Send/Empfang und erweiterte Optionen
- `tcp`（aktiviert mit `net`, `hio_posix/tcp`, `hio_posix/fs`）: TCP-Bindung/Listen/Verbinden, verwalteter Empfang, scatter/gather-I/O, `StreamVecHost` und die Send-File-Skeleton-Funktion `send_file_range`
- `udp`（aktiviert mit `net`, `hio_posix/udp`）: Datagram-Send/Empfang, Batch-Fenster, ECN, GSO（Linux; auf macOS als No-Op）, `UdpBatchHost`
- `uds`（aktiviert mit `net`, `hio_posix/uds`）: Unix-Domain-Bindung/Verbinden/Listen und `SCM_RIGHTS`-Deskriptorübergabe

Nicht-Unix-Ziele kompilieren keine Module; die Crate lässt sich dennoch normal bauen, was Workspace-Schnitte-Checks erleichtert.

## Dateistruktur

- `src/lib.rs`: Modulorganisation und Plattform-Gates.
- `src/host.rs`: `ReactorHost`-Vertrag und `ReactorInner`-Shared-State.
- `src/ready.rs`: `SockReady`-Cache（inkl. Linux GSO-Erkennungszustand und Datagram-Peer-Cache）, `ReadyEvent`-Dekodierung und `SockReadyTable`-Generations-Tabelle.
- `src/net.rs`: `Sock`, `UnboundSock`, Socket öffnen/adoptieren/schließen, Readiness-Warten und verwalteter Pufferspool, Peer-Cache-Zugriff.
- `src/op.rs`: Gemeinsame Readiness-Wiederversuchsschleife für alle Socket-Operationen（Readiness-Flag → Systemaufruf → `EINTR`-Wiederholung / `EAGAIN`-Blockierung）.
- `src/send_file.rs`: `SendFileHost`-Hooks und `send_file_range`; Dateiinterval-Validierung, Schreibbit-Backoff, Kurztransfer-Kumulierung, Dateiende-Erkennung und Fehlerkategorisierung sind hier zusammengefasst.
- `src/tcp.rs`: Stream-Operationen und `StreamVecHost`-Scatter-Send-Hook.
- `src/udp.rs`: Datagram-Batch-Tabelle, ECN-Dekodierung, GSO-Fenster, connected-Send und `UdpBatchHost`-Hooks.
- `src/uds.rs`: Unix-Domain-Stream-Operationen.
- `src/net_ext.rs`: Erweiterte Socket-Optionen, nicht-verbrauchende Peek und scatter-Datagramme.
- `src/uds_pass.rs`: `SCM_RIGHTS`-Deskriptorübergabe.
- `tests/unit/ready.rs`: Unit-Tests für Readiness-Cache und Generations-Slot-Tabelle; `tests/ready.rs`, `tests/udp.rs` und `tests/tcp_vec.rs` decken öffentliche Pfade ab.

## Verwendung und Schnittstellen

Die folgenden Beispiele erfordern das `net`-Feature:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Sockets öffnen, die noch keinem Loop zugeordnet sind; sie können threadübergreifend auf den Zielkern migriert und dort adoptiert werden.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Socket-Handles

`UnboundSock` repräsentiert einen noch nicht registrierten Deskriptor und kann threadübergreifend verschoben werden; `sock_adopt` adoptiert ihn auf dem Zielkern, `sock_from_std_tcp` und `sock_from_std_udp` übernehmen Standardlib-Handles. `Sock<H>` gehört ausschließlich einem Kern an; `ready` liefert den mitgeführten Bereitschafts-Cache, `belongs_to` prüft die Zuordnung.

### Bereitschaftstabelle

`SockReadyTable` speichert Handles in segmentierten Slots über Kodes; `ReadyKey` kodiert den Kernel-Event-Key. `SockReady` cached Read-/Write-Bereitschaft, EOF- und Fehlerbits; der Hot-Path liest den Handle direkt, ohne den Driver zu referenzieren.

### Datei senden

Erfordert die `tcp`-Feature. `send_file_range` schickt einen Dateibereich in einen streamenden Socket; pro Block wird ein Kernelaufruf getätigt, die Nutzlast durchläuft keinen User-Space:

- Handle-Zuordnung und Schließprüfung gehen jeder Wartezeit voraus: Wenn der Handle nicht dem aktuellen Loop gehört oder der Deskriptor bereits geschlossen ist, wird unmittelbar ein Fehler gemeldet.
- Es werden ausschließlich streamende Sockets akzeptiert; Datagram-Handles liefern `InvalidInput`.
- Null-Länge wird vor der Clamping-Operation als `Ok(0)` zurückgegeben: `sendfile` interpretiert Null-Länge als »bis zum Dateiende senden«, was nicht an den Kernel delegiert werden kann – daher wird auch bei außerhalb des gültigen Bereichs liegendem Offset mit Null-Länge kein Fehler gemeldet.
- Die Länge wird auf den verbleibenden darstellbaren Bereich des Kernel-Vorzeichen-Offsets geklemmt; liegt das Offset außerhalb dieses Bereichs, wird ein Fehler gemeldet. Ist die geklemmte Länge null, wird ebenfalls `Ok(0)` zurückgegeben.
- In jeder Runde wird zunächst das gecachte Write-Bereitschaftsbit geprüft; erst wenn es nicht gesetzt ist, wird auf Schreibbereitschaft gewartet. Ein False Wake-up führt nicht zu einem zum Scheitern verurteilten Kernelaufruf.
- Pro Block wird ab `off + bereitsGesendet` begonnen; die Länge überschreitet nicht `SendFileHost::TRANSFER_MAX`. Nach jeder Warte wird der Zieldeskriptor neu aufgelöst – ein geschlossener Handleübergibt den alten Deskriptor nicht an den Kernel.
- Zuerst wird der Fortschritt des aktuellen Schritts akkumuliert, dann wird das Dateiende geprüft: Gelingt der Aufruf, es wird aber kein Fortschritt gemacht, wird über die bereits gesendete Menge beendet.
- `EINTR` wird unmittelbar wiederholt; `WouldBlock` setzt das Write-Bereitschaftsbit zurück und hält bis zur nächsten Runde. Alle anderen Fehler werden weitergeworfen.
- Der Backend stellt lediglich `SendFileHost::TRANSFER_MAX` und `send_file_step` bereit: Ersteres ist das Single-Block-Limit, Letzteres liefert das Kernelaufruf-Ergebnis und die Anzahl der vorangebrachten Bytes. Signal-Unterbrechungen werden unverändert gemeldet; die Klassifikation erfolgt ausschließlich in der Skeleton-Schicht.

### Backend-Anbindung

`ReactorHost` beschreibt ausschließlich Registrierung, Write-Bereitschafts-Armierung, Aufräum-Hooks und Plattform-Strategien; `ReactorInner` speichert den geteilten Zustand und schwache Aufräum-Hooks. Sobald die Backends `ReactorHost` implementieren, werden Stream-, Datagram- und Unix-Domain-Operationen durch diese crate monomorphisiert erzeugt.

`tcp_driver_impl!`, `udp_driver_impl!` und `net_driver_impl!` generieren die Weitergabe-Implementierung für `*Driver`; der Backend behält lediglich öffentliche Handles, Plattform-Systemaufrufe und wenige Hooks. Die Deskriptor-Feinjustierung bei der Adoption übernimmt `ReactorHost::tune_adopted`; standardmäßig wird keine Änderung vorgenommen. Die Verträge für Unix-Domain und Dateisystem werden durch `uds_driver_impl!` und `hio_fsblock::fs_driver_impl!` erzeugt.
