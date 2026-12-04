### Linux x86_64

#### Linux x86_64 · 4 bërthama

Reaktori i ngjarjeve: io_uring. Njësia e kohëzgjatjes: nanosekonda (ns); raporti i përshpejtimit = kohëzgjatja mediane e konkurrentit / kohëzgjatja mediane e hio.

| Skenari | implementimi më i shpejtë i hio | kohëzgjatja mediane e hio | konkurrenti më i mirë | kohëzgjatja mediane e konkurrentit | raporti i përshpejtimit |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 732,868.6 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 4,835,985.1 | - | - | - |
| fs/direct_rand_write_4k | hio | 659,947.9 | - | - | - |
| fs/open_close | hio | 3,017.7 | std | 2,805.2 | 0.9 |
| fs/rand_read_4k | hio | 1,684.4 | std | 2,202.2 | 1.3 |
| fs/seq_read_1m | hio | 11,321,334 | compio | 10,907,990 | 1 |
| fs/seq_write_1m | hio | 37,193,375 | smol | 38,009,004 | 1 |
| fs/writev_batch | hio | 5,347.4 | std | 5,345.6 | 1 |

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
| fs/direct_rand_4k | hio | 63,968.8 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 254,099.3 | - | - | - |
| fs/direct_rand_write_4k | hio | 852,714.2 | - | - | - |
| fs/open_close | hio | 2,311 | std | 2,060.3 | 0.9 |
| fs/rand_read_4k | hio | 1,349.5 | std | 1,530.8 | 1.1 |
| fs/seq_read_1m | hio | 22,373,519 | std | 22,407,745 | 1 |
| fs/seq_write_1m | hio | 71,279,876 | std | 66,037,852 | 0.9 |
| fs/writev_batch | hio | 13,245.7 | std | 13,014.4 | 1 |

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
| fs/direct_rand_4k | hio | 440,140.3 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 872,953.4 | - | - | - |
| fs/direct_rand_write_4k | hio | 396,369.6 | - | - | - |
| fs/open_close | hio | 2,373.9 | std | 2,005.4 | 0.8 |
| fs/rand_read_4k | hio | 2,581.8 | std | 2,650.7 | 1 |
| fs/seq_read_1m | hio | 23,146,702 | std | 18,788,890 | 0.8 |
| fs/seq_write_1m | hio | 157,009,578 | smol | 120,296,879 | 0.8 |
| fs/writev_batch | hio | 9,999.1 | std | 7,276.4 | 0.7 |

#### Linux aarch64 · 1 bërthamë

Reaktori i ngjarjeve: epoll. Njësia e kohëzgjatjes: nanosekonda (ns); raporti i përshpejtimit = kohëzgjatja mediane e konkurrentit / kohëzgjatja mediane e hio.

| Skenari | implementimi më i shpejtë i hio | kohëzgjatja mediane e hio | konkurrenti më i mirë | kohëzgjatja mediane e konkurrentit | raporti i përshpejtimit |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 240,083.5 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 3,341,302.1 | - | - | - |
| fs/direct_rand_write_4k | hio | 177,571.8 | - | - | - |
| fs/open_close | hio | 15,014.1 | std | 7,814.4 | 0.5 |
| fs/rand_read_4k | hio | 39,531.9 | std | 7,440.7 | 0.2 |
| fs/seq_read_1m | hio | 57,054,114 | std | 50,872,031 | 0.9 |
| fs/seq_write_1m | hio | 100,510,416 | std | 85,758,542 | 0.9 |
| fs/writev_batch | hio | 44,975.9 | std | 10,577.2 | 0.2 |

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
| fs/direct_rand_4k | hio | 7,804.1 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 24,197.9 | - | - | - |
| fs/direct_rand_write_4k | hio | 118,551.9 | - | - | - |
| fs/open_close | hio | 6,997 | std | 6,555.4 | 0.9 |
| fs/rand_read_4k | hio | 7,148.8 | std | 827.8 | 0.1 |
| fs/seq_read_1m | hio | 4,314,875 | std | 3,722,917 | 0.9 |
| fs/seq_write_1m | hio | 9,055,958 | tokio | 8,337,541 | 0.9 |
| fs/writev_batch | hio | 7,812.3 | std | 2,138.3 | 0.3 |

### Windows x86_64

#### Windows x86_64 · 8 bërthama

Reaktori i ngjarjeve: iocp. Njësia e kohëzgjatjes: nanosekonda (ns); raporti i përshpejtimit = kohëzgjatja mediane e konkurrentit / kohëzgjatja mediane e hio.

| Skenari | implementimi më i shpejtë i hio | kohëzgjatja mediane e hio | konkurrenti më i mirë | kohëzgjatja mediane e konkurrentit | raporti i përshpejtimit |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 85,334.2 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 296,267.5 | - | - | - |
| fs/direct_rand_write_4k | hio | 54,099 | - | - | - |
| fs/open_close | hio | 68,185.6 | std | 29,292.1 | 0.4 |
| fs/rand_read_4k | hio | 7,608.3 | std | 4,506.2 | 0.6 |
| fs/seq_read_1m | hio | 14,974,400 | std | 11,630,100 | 0.8 |
| fs/seq_write_1m | hio | 27,272,400 | std | 24,079,200 | 0.9 |
| fs/writev_batch | hio | 40,938.8 | std | 24,791.6 | 0.6 |

### Windows aarch64

#### Windows aarch64 · 8 bërthama

Reaktori i ngjarjeve: iocp. Njësia e kohëzgjatjes: nanosekonda (ns); raporti i përshpejtimit = kohëzgjatja mediane e konkurrentit / kohëzgjatja mediane e hio.

| Skenari | implementimi më i shpejtë i hio | kohëzgjatja mediane e hio | konkurrenti më i mirë | kohëzgjatja mediane e konkurrentit | raporti i përshpejtimit |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 269,054.3 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 2,468,481.8 | - | - | - |
| fs/direct_rand_write_4k | hio | 215,839.8 | - | - | - |
| fs/open_close | hio | 169,101.1 | std | 148,588.4 | 0.9 |
| fs/rand_read_4k | hio | 55,232.3 | std | 34,310.2 | 0.6 |
| fs/seq_read_1m | hio | 55,596,100 | std | 49,189,900 | 0.9 |
| fs/seq_write_1m | hio | 84,186,800 | std | 78,620,600 | 0.9 |
| fs/writev_batch | hio | 245,357.8 | std | 470,726.6 | 1.9 |
