### Linux x86_64

#### Linux x86_64 · 4 bërthama

Reaktori i ngjarjeve: io_uring. Njësia e kohëzgjatjes: nanosekonda (ns); raporti i përshpejtimit = kohëzgjatja mediane e konkurrentit / kohëzgjatja mediane e hio.

| Skenari | implementimi më i shpejtë i hio | kohëzgjatja mediane e hio | konkurrenti më i mirë | kohëzgjatja mediane e konkurrentit | raporti i përshpejtimit |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 757,958.4 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 6,208,629.5 | - | - | - |
| fs/direct_rand_write_4k | hio | 664,444.4 | - | - | - |
| fs/open_close | hio | 3,113.1 | std | 2,505.7 | 0.8 |
| fs/rand_read_4k | hio | 1,759.4 | compio | 1,992.8 | 1.1 |
| fs/seq_read_1m | hio | 12,086,072 | std | 11,037,889 | 0.9 |
| fs/seq_write_1m | hio | 44,434,717 | std | 34,848,795 | 0.8 |
| fs/writev_batch | hio | 69,297.6 | std | 5,697 | 0.1 |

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
| fs/direct_rand_4k | hio | 66,164.9 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 264,908.6 | - | - | - |
| fs/direct_rand_write_4k | hio | 869,578.5 | - | - | - |
| fs/open_close | hio | 2,395.6 | std | 2,024.1 | 0.8 |
| fs/rand_read_4k | hio | 1,793.7 | std | 1,694.6 | 0.9 |
| fs/seq_read_1m | hio | 24,157,351 | std | 25,028,965 | 1 |
| fs/seq_write_1m | hio | 72,244,289 | std | 68,000,146 | 0.9 |
| fs/writev_batch | hio | 13,297.6 | std | 18,068.7 | 1.4 |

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
| fs/direct_rand_4k | hio | 26,787.7 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 59,507.8 | - | - | - |
| fs/direct_rand_write_4k | hio | 164,079.8 | - | - | - |
| fs/open_close | hio | 1,549.5 | std | 1,430.7 | 0.9 |
| fs/rand_read_4k | hio | 868.7 | std | 809.3 | 0.9 |
| fs/seq_read_1m | hio | 16,443,856 | tokio | 16,133,900 | 1 |
| fs/seq_write_1m | hio | 44,205,207 | std | 45,690,374 | 1 |
| fs/writev_batch | hio | 6,489.7 | std | 6,007.2 | 0.9 |

### Linux aarch64

#### Linux aarch64 · 6 bërthama

Reaktori i ngjarjeve: io_uring. Njësia e kohëzgjatjes: nanosekonda (ns); raporti i përshpejtimit = kohëzgjatja mediane e konkurrentit / kohëzgjatja mediane e hio.

| Skenari | implementimi më i shpejtë i hio | kohëzgjatja mediane e hio | konkurrenti më i mirë | kohëzgjatja mediane e konkurrentit | raporti i përshpejtimit |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 386,318.4 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 938,927.9 | - | - | - |
| fs/direct_rand_write_4k | hio | 304,713 | - | - | - |
| fs/open_close | hio | 2,405.9 | std | 2,058.7 | 0.9 |
| fs/rand_read_4k | hio | 2,470.5 | std | 2,423 | 1 |
| fs/seq_read_1m | hio | 14,740,239 | compio | 11,621,951 | 0.8 |
| fs/seq_write_1m | hio | 193,185,913 | smol | 113,124,380 | 0.6 |
| fs/writev_batch | hio | 115,618.8 | std | 7,836.9 | 0.1 |

#### Linux aarch64 · 1 bërthamë

Reaktori i ngjarjeve: epoll. Njësia e kohëzgjatjes: nanosekonda (ns); raporti i përshpejtimit = kohëzgjatja mediane e konkurrentit / kohëzgjatja mediane e hio.

| Skenari | implementimi më i shpejtë i hio | kohëzgjatja mediane e hio | konkurrenti më i mirë | kohëzgjatja mediane e konkurrentit | raporti i përshpejtimit |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 242,618.9 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 3,191,871 | - | - | - |
| fs/direct_rand_write_4k | hio | 181,130.2 | - | - | - |
| fs/open_close | hio | 41,196.5 | std | 9,291.8 | 0.2 |
| fs/rand_read_4k | hio | 38,814.5 | std | 8,063.8 | 0.2 |
| fs/seq_read_1m | hio | 63,434,687 | std | 48,371,354 | 0.8 |
| fs/seq_write_1m | hio | 103,423,541 | std | 99,988,907 | 1 |
| fs/writev_batch | hio | 47,370.8 | std | 10,588.9 | 0.2 |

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
| fs/direct_rand_4k | hio | 7,393.1 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 23,972.5 | - | - | - |
| fs/direct_rand_write_4k | hio | 115,864.8 | - | - | - |
| fs/open_close | hio | 13,480.6 | std | 6,632.2 | 0.5 |
| fs/rand_read_4k | hio | 6,558 | std | 853.8 | 0.1 |
| fs/seq_read_1m | hio | 3,629,292 | std | 3,130,750 | 0.9 |
| fs/seq_write_1m | hio | 9,092,459 | tokio | 8,184,791 | 0.9 |
| fs/writev_batch | hio | 7,442.1 | std | 2,150.2 | 0.3 |

### Windows x86_64

#### Windows x86_64 · 8 bërthama

Reaktori i ngjarjeve: iocp. Njësia e kohëzgjatjes: nanosekonda (ns); raporti i përshpejtimit = kohëzgjatja mediane e konkurrentit / kohëzgjatja mediane e hio.

| Skenari | implementimi më i shpejtë i hio | kohëzgjatja mediane e hio | konkurrenti më i mirë | kohëzgjatja mediane e konkurrentit | raporti i përshpejtimit |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 81,857.4 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 300,846.5 | - | - | - |
| fs/direct_rand_write_4k | hio | 59,009.5 | - | - | - |
| fs/open_close | hio | 36,286.9 | std | 29,307 | 0.8 |
| fs/rand_read_4k | hio | 8,514.3 | std | 4,537.9 | 0.5 |
| fs/seq_read_1m | hio | 16,489,000 | std | 11,424,500 | 0.7 |
| fs/seq_write_1m | hio | 26,019,600 | std | 24,500,200 | 0.9 |
| fs/writev_batch | hio | 37,107.9 | std | 33,350.5 | 0.9 |

### Windows aarch64

#### Windows aarch64 · 8 bërthama

Reaktori i ngjarjeve: iocp. Njësia e kohëzgjatjes: nanosekonda (ns); raporti i përshpejtimit = kohëzgjatja mediane e konkurrentit / kohëzgjatja mediane e hio.

| Skenari | implementimi më i shpejtë i hio | kohëzgjatja mediane e hio | konkurrenti më i mirë | kohëzgjatja mediane e konkurrentit | raporti i përshpejtimit |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 257,981.2 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 1,917,228.9 | - | - | - |
| fs/direct_rand_write_4k | hio | 439,123.8 | - | - | - |
| fs/open_close | hio | 231,199.6 | std | 139,012 | 0.6 |
| fs/rand_read_4k | hio | 52,068.1 | std | 30,595.1 | 0.6 |
| fs/seq_read_1m | hio | 52,874,200 | std | 42,793,600 | 0.8 |
| fs/seq_write_1m | hio | 110,776,300 | smol | 94,230,000 | 0.9 |
| fs/writev_batch | hio | 213,441.7 | std | 754,782.8 | 3.5 |
