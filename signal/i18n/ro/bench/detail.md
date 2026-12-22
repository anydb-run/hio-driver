### Linux x86_64

#### Linux x86_64 · 4 nuclee

Reactor de evenimente: io_uring. Unitate de timp: nanosecunde (ns); Raport de accelerare = Timpul median al concurenților / Timpul median hio.

| Scenariu | Cea mai rapidă implementare hio | Timp median hio | Cel mai bun concurent | Timp median al concurenților | Raport de accelerare |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 3,940.6 | tokio | 9,093.3 | 2.3 |

#### Linux x86_64 · 8 nuclee

Reactor de evenimente: io_uring. Unitate de timp: nanosecunde (ns); Raport de accelerare = Timpul median al concurenților / Timpul median hio.

| Scenariu | Cea mai rapidă implementare hio | Timp median hio | Cel mai bun concurent | Timp median al concurenților | Raport de accelerare |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 1,663.6 | tokio | 4,054.4 | 2.4 |

#### Linux x86_64 · 8 nuclee

Reactor de evenimente: io_uring. Unitate de timp: nanosecunde (ns); Raport de accelerare = Timpul median al concurenților / Timpul median hio.

| Scenariu | Cea mai rapidă implementare hio | Timp median hio | Cel mai bun concurent | Timp median al concurenților | Raport de accelerare |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 2,304.8 | tokio | 5,969.3 | 2.6 |

#### Linux x86_64 · 4 nuclee

Reactor de evenimente: io_uring. Unitate de timp: nanosecunde (ns); Raport de accelerare = Timpul median al concurenților / Timpul median hio.

| Scenariu | Cea mai rapidă implementare hio | Timp median hio | Cel mai bun concurent | Timp median al concurenților | Raport de accelerare |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 1,475.8 | tokio | 3,583.6 | 2.4 |

#### Linux x86_64 · 8 nuclee

Reactor de evenimente: io_uring. Unitate de timp: nanosecunde (ns); Raport de accelerare = Timpul median al concurenților / Timpul median hio.

| Scenariu | Cea mai rapidă implementare hio | Timp median hio | Cel mai bun concurent | Timp median al concurenților | Raport de accelerare |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 1,640.2 | tokio | 3,931.7 | 2.4 |

### Linux aarch64

#### Linux aarch64 · 6 nuclee

Reactor de evenimente: io_uring. Unitate de timp: nanosecunde (ns); Raport de accelerare = Timpul median al concurenților / Timpul median hio.

| Scenariu | Cea mai rapidă implementare hio | Timp median hio | Cel mai bun concurent | Timp median al concurenților | Raport de accelerare |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 2,925.7 | tokio | 7,824.4 | 2.7 |

#### Linux aarch64 · 1 nucleu

Reactor de evenimente: epoll. Unitate de timp: nanosecunde (ns); Raport de accelerare = Timpul median al concurenților / Timpul median hio.

| Scenariu | Cea mai rapidă implementare hio | Timp median hio | Cel mai bun concurent | Timp median al concurenților | Raport de accelerare |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 8,193.6 | tokio | 22,194.6 | 2.7 |

### macOS aarch64

#### macOS aarch64 · 12 nuclee

Reactor de evenimente: kqueue. Unitate de timp: nanosecunde (ns); Raport de accelerare = Timpul median al concurenților / Timpul median hio.

| Scenariu | Cea mai rapidă implementare hio | Timp median hio | Cel mai bun concurent | Timp median al concurenților | Raport de accelerare |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 693.9 | tokio | 3,676.9 | 5.3 |

#### macOS aarch64 · 12 nuclee

Reactor de evenimente: kqueue. Unitate de timp: nanosecunde (ns); Raport de accelerare = Timpul median al concurenților / Timpul median hio.

| Scenariu | Cea mai rapidă implementare hio | Timp median hio | Cel mai bun concurent | Timp median al concurenților | Raport de accelerare |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 690.8 | tokio | 5,040.4 | 7.3 |
