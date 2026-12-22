### Linux x86_64

#### Linux x86_64 · 4 jezgre

Reaktor događaja: io_uring. Jedinica vremena: nanosekunde (ns); omjer ubrzanja = medijano vrijeme konkurenta / medijano vrijeme hio-a.

| Scenario | Najbrža implementacija hio-a | Medijano vrijeme hio-a | Najbolji konkurent | Medijano vrijeme konkurenta | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 3,940.6 | tokio | 9,093.3 | 2.3 |

#### Linux x86_64 · 8 jezgri

Reaktor događaja: io_uring. Jedinica vremena: nanosekunde (ns); omjer ubrzanja = medijano vrijeme konkurenta / medijano vrijeme hio-a.

| Scenario | Najbrža implementacija hio-a | Medijano vrijeme hio-a | Najbolji konkurent | Medijano vrijeme konkurenta | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 1,663.6 | tokio | 4,054.4 | 2.4 |

#### Linux x86_64 · 8 jezgri

Reaktor događaja: io_uring. Jedinica vremena: nanosekunde (ns); omjer ubrzanja = medijano vrijeme konkurenta / medijano vrijeme hio-a.

| Scenario | Najbrža implementacija hio-a | Medijano vrijeme hio-a | Najbolji konkurent | Medijano vrijeme konkurenta | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 2,304.8 | tokio | 5,969.3 | 2.6 |

#### Linux x86_64 · 4 jezgre

Reaktor događaja: io_uring. Jedinica vremena: nanosekunde (ns); omjer ubrzanja = medijano vrijeme konkurenta / medijano vrijeme hio-a.

| Scenario | Najbrža implementacija hio-a | Medijano vrijeme hio-a | Najbolji konkurent | Medijano vrijeme konkurenta | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 1,475.8 | tokio | 3,583.6 | 2.4 |

#### Linux x86_64 · 8 jezgri

Reaktor događaja: io_uring. Jedinica vremena: nanosekunde (ns); omjer ubrzanja = medijano vrijeme konkurenta / medijano vrijeme hio-a.

| Scenario | Najbrža implementacija hio-a | Medijano vrijeme hio-a | Najbolji konkurent | Medijano vrijeme konkurenta | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 1,640.2 | tokio | 3,931.7 | 2.4 |

### Linux aarch64

#### Linux aarch64 · 6 jezgri

Reaktor događaja: io_uring. Jedinica vremena: nanosekunde (ns); omjer ubrzanja = medijano vrijeme konkurenta / medijano vrijeme hio-a.

| Scenario | Najbrža implementacija hio-a | Medijano vrijeme hio-a | Najbolji konkurent | Medijano vrijeme konkurenta | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 2,925.7 | tokio | 7,824.4 | 2.7 |

#### Linux aarch64 · 1 jezgra

Reaktor događaja: epoll. Jedinica vremena: nanosekunde (ns); omjer ubrzanja = medijano vrijeme konkurenta / medijano vrijeme hio-a.

| Scenario | Najbrža implementacija hio-a | Medijano vrijeme hio-a | Najbolji konkurent | Medijano vrijeme konkurenta | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 8,193.6 | tokio | 22,194.6 | 2.7 |

### macOS aarch64

#### macOS aarch64 · 12 jezgri

Reaktor događaja: kqueue. Jedinica vremena: nanosekunde (ns); omjer ubrzanja = medijano vrijeme konkurenta / medijano vrijeme hio-a.

| Scenario | Najbrža implementacija hio-a | Medijano vrijeme hio-a | Najbolji konkurent | Medijano vrijeme konkurenta | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 693.9 | tokio | 3,676.9 | 5.3 |

#### macOS aarch64 · 12 jezgri

Reaktor događaja: kqueue. Jedinica vremena: nanosekunde (ns); omjer ubrzanja = medijano vrijeme konkurenta / medijano vrijeme hio-a.

| Scenario | Najbrža implementacija hio-a | Medijano vrijeme hio-a | Najbolji konkurent | Medijano vrijeme konkurenta | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 690.8 | tokio | 5,040.4 | 7.3 |
