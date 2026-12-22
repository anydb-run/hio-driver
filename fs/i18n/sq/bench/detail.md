### Linux x86_64

#### Linux x86_64 · 4 bërthama

Reaktori i ngjarjeve: io_uring. Njësia e kohëzgjatjes: nanosekonda (ns); raporti i përshpejtimit = kohëzgjatja mediane e konkurrentit / kohëzgjatja mediane e hio.

| Skenari | implementimi më i shpejtë i hio | kohëzgjatja mediane e hio | konkurrenti më i mirë | kohëzgjatja mediane e konkurrentit | raporti i përshpejtimit |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 733,469.9 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 5,188,515.7 | - | - | - |
| fs/direct_rand_write_4k | hio | 640,627.9 | - | - | - |
| fs/open_close | hio | 2,754.8 | std | 2,478.6 | 0.9 |
| fs/rand_read_4k | hio | 1,667.4 | compio | 2,056 | 1.2 |
| fs/seq_read_1m | hio | 11,400,253 | compio | 11,153,196 | 1 |
| fs/seq_write_1m | hio | 34,942,862 | std | 33,736,257 | 1 |
| fs/writev_batch | hio | 4,636.4 | std | 5,240.4 | 1.1 |

#### Linux x86_64 · 8 bërthama

Reaktori i ngjarjeve: io_uring. Njësia e kohëzgjatjes: nanosekonda (ns); raporti i përshpejtimit = kohëzgjatja mediane e konkurrentit / kohëzgjatja mediane e hio.

| Skenari | implementimi më i shpejtë i hio | kohëzgjatja mediane e hio | konkurrenti më i mirë | kohëzgjatja mediane e konkurrentit | raporti i përshpejtimit |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 127,046 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 58,180.8 | - | - | - |
| fs/direct_rand_write_4k | hio | 1,153,743.7 | - | - | - |
| fs/open_close | hio | 2,451.3 | std | 1,397.7 | 0.6 |
| fs/rand_read_4k | hio | 1,478.1 | std | 943 | 0.6 |
| fs/seq_read_1m | hio | 17,385,036 | compio | 17,445,999 | 1 |
| fs/seq_write_1m | hio | 47,100,799 | std | 46,360,201 | 1 |
| fs/writev_batch | hio | 7,293.1 | std | 7,601.5 | 1 |

#### Linux x86_64 · 8 bërthama

Reaktori i ngjarjeve: io_uring. Njësia e kohëzgjatjes: nanosekonda (ns); raporti i përshpejtimit = kohëzgjatja mediane e konkurrentit / kohëzgjatja mediane e hio.

| Skenari | implementimi më i shpejtë i hio | kohëzgjatja mediane e hio | konkurrenti më i mirë | kohëzgjatja mediane e konkurrentit | raporti i përshpejtimit |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 72,365.5 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 248,459.7 | - | - | - |
| fs/direct_rand_write_4k | hio | 978,604.4 | - | - | - |
| fs/open_close | hio | 2,476.9 | std | 2,064.6 | 0.8 |
| fs/rand_read_4k | hio | 1,721.8 | std | 1,579.3 | 0.9 |
| fs/seq_read_1m | hio | 24,801,740 | std | 22,788,952 | 0.9 |
| fs/seq_write_1m | hio | 76,765,777 | compio | 68,579,951 | 0.9 |
| fs/writev_batch | hio | 13,965.2 | std | 14,493.5 | 1 |

#### Linux x86_64 · 4 bërthama

Reaktori i ngjarjeve: io_uring. Njësia e kohëzgjatjes: nanosekonda (ns); raporti i përshpejtimit = kohëzgjatja mediane e konkurrentit / kohëzgjatja mediane e hio.

| Skenari | implementimi më i shpejtë i hio | kohëzgjatja mediane e hio | konkurrenti më i mirë | kohëzgjatja mediane e konkurrentit | raporti i përshpejtimit |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 21,944.4 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 44,345.7 | - | - | - |
| fs/direct_rand_write_4k | hio | 215,360 | - | - | - |
| fs/open_close | hio | 2,323.9 | std | 1,722.1 | 0.7 |
| fs/rand_read_4k | hio | 1,481.3 | std | 758.6 | 0.5 |
| fs/seq_read_1m | hio | 12,626,800 | compio | 8,164,639 | 0.6 |
| fs/seq_write_1m | hio | 61,131,615 | std | 44,054,197 | 0.7 |
| fs/writev_batch | hio | 25,510.2 | std | 6,735 | 0.3 |

#### Linux x86_64 · 8 bërthama

Reaktori i ngjarjeve: io_uring. Njësia e kohëzgjatjes: nanosekonda (ns); raporti i përshpejtimit = kohëzgjatja mediane e konkurrentit / kohëzgjatja mediane e hio.

| Skenari | implementimi më i shpejtë i hio | kohëzgjatja mediane e hio | konkurrenti më i mirë | kohëzgjatja mediane e konkurrentit | raporti i përshpejtimit |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 65,549 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 231,586.9 | - | - | - |
| fs/direct_rand_write_4k | hio | 181,167.2 | - | - | - |
| fs/open_close | hio | 1,660.6 | std | 1,385.4 | 0.8 |
| fs/rand_read_4k | hio | 827.1 | std | 893.2 | 1.1 |
| fs/seq_read_1m | hio | 17,432,426 | std | 17,399,524 | 1 |
| fs/seq_write_1m | hio | 52,523,834 | std | 44,808,188 | 0.9 |
| fs/writev_batch | hio | 7,127.5 | std | 6,520.6 | 0.9 |

### Linux aarch64

#### Linux aarch64 · 6 bërthama

Reaktori i ngjarjeve: io_uring. Njësia e kohëzgjatjes: nanosekonda (ns); raporti i përshpejtimit = kohëzgjatja mediane e konkurrentit / kohëzgjatja mediane e hio.

| Skenari | implementimi më i shpejtë i hio | kohëzgjatja mediane e hio | konkurrenti më i mirë | kohëzgjatja mediane e konkurrentit | raporti i përshpejtimit |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 437,627.1 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 1,237,906.5 | - | - | - |
| fs/direct_rand_write_4k | hio | 813,607.9 | - | - | - |
| fs/open_close | hio | 2,399.1 | std | 1,985 | 0.8 |
| fs/rand_read_4k | hio | 3,185.8 | std | 3,015.4 | 0.9 |
| fs/seq_read_1m | hio | 23,668,865 | compio | 18,110,770 | 0.8 |
| fs/seq_write_1m | hio | 160,805,721 | std | 143,732,514 | 0.9 |
| fs/writev_batch | hio | 16,233.2 | std | 10,243.1 | 0.6 |

#### Linux aarch64 · 1 bërthamë

Reaktori i ngjarjeve: epoll. Njësia e kohëzgjatjes: nanosekonda (ns); raporti i përshpejtimit = kohëzgjatja mediane e konkurrentit / kohëzgjatja mediane e hio.

| Skenari | implementimi më i shpejtë i hio | kohëzgjatja mediane e hio | konkurrenti më i mirë | kohëzgjatja mediane e konkurrentit | raporti i përshpejtimit |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 232,037.6 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 3,851,171.9 | - | - | - |
| fs/direct_rand_write_4k | hio | 178,314.4 | - | - | - |
| fs/open_close | hio | 15,586.3 | std | 7,918.6 | 0.5 |
| fs/rand_read_4k | hio | 40,640.2 | std | 6,158.2 | 0.2 |
| fs/seq_read_1m | hio | 56,235,781 | std | 50,532,708 | 0.9 |
| fs/seq_write_1m | hio | 95,051,406 | std | 83,318,437 | 0.9 |
| fs/writev_batch | hio | 46,220 | std | 10,760.6 | 0.2 |

### macOS aarch64

#### macOS aarch64 · 12 bërthama

Reaktori i ngjarjeve: kqueue. Njësia e kohëzgjatjes: nanosekonda (ns); raporti i përshpejtimit = kohëzgjatja mediane e konkurrentit / kohëzgjatja mediane e hio.

| Skenari | implementimi më i shpejtë i hio | kohëzgjatja mediane e hio | konkurrenti më i mirë | kohëzgjatja mediane e konkurrentit | raporti i përshpejtimit |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 8,361.9 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 24,336.8 | - | - | - |
| fs/direct_rand_write_4k | hio | 152,740.8 | - | - | - |
| fs/open_close | hio | 16,454.2 | std | 6,832.9 | 0.4 |
| fs/rand_read_4k | hio | 7,857.5 | std | 805.4 | 0.1 |
| fs/seq_read_1m | hio | 3,740,417 | std | 3,167,583 | 0.8 |
| fs/seq_write_1m | hio | 8,990,042 | tokio | 8,199,250 | 0.9 |
| fs/writev_batch | hio | 8,656.4 | std | 1,952 | 0.2 |

#### macOS aarch64 · 12 bërthama

Reaktori i ngjarjeve: kqueue. Njësia e kohëzgjatjes: nanosekonda (ns); raporti i përshpejtimit = kohëzgjatja mediane e konkurrentit / kohëzgjatja mediane e hio.

| Skenari | implementimi më i shpejtë i hio | kohëzgjatja mediane e hio | konkurrenti më i mirë | kohëzgjatja mediane e konkurrentit | raporti i përshpejtimit |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 8,520.2 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 28,168.1 | - | - | - |
| fs/direct_rand_write_4k | hio | 135,473.7 | - | - | - |
| fs/open_close | hio | 9,886 | std | 11,601.3 | 1.2 |
| fs/rand_read_4k | hio | 7,831.9 | std | 1,002.3 | 0.1 |
| fs/seq_read_1m | hio | 4,427,666 | std | 3,693,958 | 0.8 |
| fs/seq_write_1m | hio | 9,078,417 | tokio | 8,302,209 | 0.9 |
| fs/writev_batch | hio | 8,931.7 | std | 2,494.8 | 0.3 |

### Windows x86_64

#### Windows x86_64 · 8 bërthama

Reaktori i ngjarjeve: iocp. Njësia e kohëzgjatjes: nanosekonda (ns); raporti i përshpejtimit = kohëzgjatja mediane e konkurrentit / kohëzgjatja mediane e hio.

| Skenari | implementimi më i shpejtë i hio | kohëzgjatja mediane e hio | konkurrenti më i mirë | kohëzgjatja mediane e konkurrentit | raporti i përshpejtimit |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 79,325.2 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 280,637.7 | - | - | - |
| fs/direct_rand_write_4k | hio | 51,645.9 | - | - | - |
| fs/open_close | hio | 31,717.9 | std | 29,278.6 | 0.9 |
| fs/rand_read_4k | hio | 7,484.1 | std | 4,330.3 | 0.6 |
| fs/seq_read_1m | hio | 13,281,100 | std | 11,059,600 | 0.8 |
| fs/seq_write_1m | hio | 24,354,300 | compio | 24,458,500 | 1 |
| fs/writev_batch | hio | 35,898.8 | std | 24,593.9 | 0.7 |

### Windows aarch64

#### Windows aarch64 · 8 bërthama

Reaktori i ngjarjeve: iocp. Njësia e kohëzgjatjes: nanosekonda (ns); raporti i përshpejtimit = kohëzgjatja mediane e konkurrentit / kohëzgjatja mediane e hio.

| Skenari | implementimi më i shpejtë i hio | kohëzgjatja mediane e hio | konkurrenti më i mirë | kohëzgjatja mediane e konkurrentit | raporti i përshpejtimit |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 249,602.1 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 3,812,645.5 | - | - | - |
| fs/direct_rand_write_4k | hio | 201,436.8 | - | - | - |
| fs/open_close | hio | 160,890.4 | std | 144,938.7 | 0.9 |
| fs/rand_read_4k | hio | 53,710.6 | std | 33,718.5 | 0.6 |
| fs/seq_read_1m | hio | 55,214,300 | std | 52,202,500 | 0.9 |
| fs/seq_write_1m | hio | 86,757,900 | compio | 82,030,200 | 0.9 |
| fs/writev_batch | hio | 168,093.7 | compio | 860,998.4 | 5.1 |
