### Linux x86_64

#### Linux x86_64 · 4 core

Reattore di eventi: io_uring. Unità di tempo: nanosecondi (ns); Rapporto di accelerazione = tempo mediano del concorrente / tempo mediano di hio.

| Scenario | Implementazione più veloce di hio | Tempo mediano di hio | Miglior concorrente | Tempo mediano del concorrente | Rapporto di accelerazione |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 3,940.6 | tokio | 9,093.3 | 2.3 |

#### Linux x86_64 · 8 core

Reattore di eventi: io_uring. Unità di tempo: nanosecondi (ns); Rapporto di accelerazione = tempo mediano del concorrente / tempo mediano di hio.

| Scenario | Implementazione più veloce di hio | Tempo mediano di hio | Miglior concorrente | Tempo mediano del concorrente | Rapporto di accelerazione |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 1,663.6 | tokio | 4,054.4 | 2.4 |

#### Linux x86_64 · 8 core

Reattore di eventi: io_uring. Unità di tempo: nanosecondi (ns); Rapporto di accelerazione = tempo mediano del concorrente / tempo mediano di hio.

| Scenario | Implementazione più veloce di hio | Tempo mediano di hio | Miglior concorrente | Tempo mediano del concorrente | Rapporto di accelerazione |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 2,304.8 | tokio | 5,969.3 | 2.6 |

#### Linux x86_64 · 4 core

Reattore di eventi: io_uring. Unità di tempo: nanosecondi (ns); Rapporto di accelerazione = tempo mediano del concorrente / tempo mediano di hio.

| Scenario | Implementazione più veloce di hio | Tempo mediano di hio | Miglior concorrente | Tempo mediano del concorrente | Rapporto di accelerazione |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 1,475.8 | tokio | 3,583.6 | 2.4 |

#### Linux x86_64 · 8 core

Reattore di eventi: io_uring. Unità di tempo: nanosecondi (ns); Rapporto di accelerazione = tempo mediano del concorrente / tempo mediano di hio.

| Scenario | Implementazione più veloce di hio | Tempo mediano di hio | Miglior concorrente | Tempo mediano del concorrente | Rapporto di accelerazione |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 1,640.2 | tokio | 3,931.7 | 2.4 |

### Linux aarch64

#### Linux aarch64 · 6 core

Reattore di eventi: io_uring. Unità di tempo: nanosecondi (ns); Rapporto di accelerazione = tempo mediano del concorrente / tempo mediano di hio.

| Scenario | Implementazione più veloce di hio | Tempo mediano di hio | Miglior concorrente | Tempo mediano del concorrente | Rapporto di accelerazione |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 2,925.7 | tokio | 7,824.4 | 2.7 |

#### Linux aarch64 · 1 core

Reattore di eventi: epoll. Unità di tempo: nanosecondi (ns); Rapporto di accelerazione = tempo mediano del concorrente / tempo mediano di hio.

| Scenario | Implementazione più veloce di hio | Tempo mediano di hio | Miglior concorrente | Tempo mediano del concorrente | Rapporto di accelerazione |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 8,193.6 | tokio | 22,194.6 | 2.7 |

### macOS aarch64

#### macOS aarch64 · 12 core

Reattore di eventi: kqueue. Unità di tempo: nanosecondi (ns); Rapporto di accelerazione = tempo mediano del concorrente / tempo mediano di hio.

| Scenario | Implementazione più veloce di hio | Tempo mediano di hio | Miglior concorrente | Tempo mediano del concorrente | Rapporto di accelerazione |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 693.9 | tokio | 3,676.9 | 5.3 |

#### macOS aarch64 · 12 core

Reattore di eventi: kqueue. Unità di tempo: nanosecondi (ns); Rapporto di accelerazione = tempo mediano del concorrente / tempo mediano di hio.

| Scenario | Implementazione più veloce di hio | Tempo mediano di hio | Miglior concorrente | Tempo mediano del concorrente | Rapporto di accelerazione |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 690.8 | tokio | 5,040.4 | 7.3 |
