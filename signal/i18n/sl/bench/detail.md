### Linux x86_64

#### Linux x86_64 · 4 jedra

Odzivnik dogodkov: io_uring. Enota časa: nanosekunde (ns); faktor pospeška = mediana časa izvajanja konkurenčnega izdelka / mediana časa izvajanja hio.

| Scenarij | Najhitrejša izvedba hio | Mediana časa izvajanja hio | Najboljši konkurenčni izdelek | Mediana časa izvajanja konkurenčnega izdelka | Faktor pospeška |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 3,940.6 | tokio | 9,093.3 | 2.3 |

#### Linux x86_64 · 8 jedro

Odzivnik dogodkov: io_uring. Enota časa: nanosekunde (ns); faktor pospeška = mediana časa izvajanja konkurenčnega izdelka / mediana časa izvajanja hio.

| Scenarij | Najhitrejša izvedba hio | Mediana časa izvajanja hio | Najboljši konkurenčni izdelek | Mediana časa izvajanja konkurenčnega izdelka | Faktor pospeška |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 1,663.6 | tokio | 4,054.4 | 2.4 |

#### Linux x86_64 · 8 jedro

Odzivnik dogodkov: io_uring. Enota časa: nanosekunde (ns); faktor pospeška = mediana časa izvajanja konkurenčnega izdelka / mediana časa izvajanja hio.

| Scenarij | Najhitrejša izvedba hio | Mediana časa izvajanja hio | Najboljši konkurenčni izdelek | Mediana časa izvajanja konkurenčnega izdelka | Faktor pospeška |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 2,304.8 | tokio | 5,969.3 | 2.6 |

#### Linux x86_64 · 4 jedra

Odzivnik dogodkov: io_uring. Enota časa: nanosekunde (ns); faktor pospeška = mediana časa izvajanja konkurenčnega izdelka / mediana časa izvajanja hio.

| Scenarij | Najhitrejša izvedba hio | Mediana časa izvajanja hio | Najboljši konkurenčni izdelek | Mediana časa izvajanja konkurenčnega izdelka | Faktor pospeška |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 1,475.8 | tokio | 3,583.6 | 2.4 |

#### Linux x86_64 · 8 jedro

Odzivnik dogodkov: io_uring. Enota časa: nanosekunde (ns); faktor pospeška = mediana časa izvajanja konkurenčnega izdelka / mediana časa izvajanja hio.

| Scenarij | Najhitrejša izvedba hio | Mediana časa izvajanja hio | Najboljši konkurenčni izdelek | Mediana časa izvajanja konkurenčnega izdelka | Faktor pospeška |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 1,640.2 | tokio | 3,931.7 | 2.4 |

### Linux aarch64

#### Linux aarch64 · 6 jedro

Odzivnik dogodkov: io_uring. Enota časa: nanosekunde (ns); faktor pospeška = mediana časa izvajanja konkurenčnega izdelka / mediana časa izvajanja hio.

| Scenarij | Najhitrejša izvedba hio | Mediana časa izvajanja hio | Najboljši konkurenčni izdelek | Mediana časa izvajanja konkurenčnega izdelka | Faktor pospeška |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 2,925.7 | tokio | 7,824.4 | 2.7 |

#### Linux aarch64 · 1 jedro

Odzivnik dogodkov: epoll. Enota časa: nanosekunde (ns); faktor pospeška = mediana časa izvajanja konkurenčnega izdelka / mediana časa izvajanja hio.

| Scenarij | Najhitrejša izvedba hio | Mediana časa izvajanja hio | Najboljši konkurenčni izdelek | Mediana časa izvajanja konkurenčnega izdelka | Faktor pospeška |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 8,193.6 | tokio | 22,194.6 | 2.7 |

### macOS aarch64

#### macOS aarch64 · 12 jedro

Odzivnik dogodkov: kqueue. Enota časa: nanosekunde (ns); faktor pospeška = mediana časa izvajanja konkurenčnega izdelka / mediana časa izvajanja hio.

| Scenarij | Najhitrejša izvedba hio | Mediana časa izvajanja hio | Najboljši konkurenčni izdelek | Mediana časa izvajanja konkurenčnega izdelka | Faktor pospeška |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 693.9 | tokio | 3,676.9 | 5.3 |

#### macOS aarch64 · 12 jedro

Odzivnik dogodkov: kqueue. Enota časa: nanosekunde (ns); faktor pospeška = mediana časa izvajanja konkurenčnega izdelka / mediana časa izvajanja hio.

| Scenarij | Najhitrejša izvedba hio | Mediana časa izvajanja hio | Najboljši konkurenčni izdelek | Mediana časa izvajanja konkurenčnega izdelka | Faktor pospeška |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 690.8 | tokio | 5,040.4 | 7.3 |
