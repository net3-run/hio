hio_fs ay saklaw ng 5 ka mahaharap na senaryo, hehekong average na ratio ng pagbilis ×1.

![Hehekong average na ratio ng pagbilis ng hio_fs kumpara sa bawat kalaban](https://x-0.kdns.fr/FBixn8BV-QHPEnn7p6dWBGap6p0i2tU7cVN3ARn4Z2c)

| Kalaban | Bilang ng senaryo | Hehekong average na ratio ng pagbilis |
| --- | ---: | ---: |
| compio | 5 | 1 |
| tokio | 4 | 1 |
| smol | 2 | 0.9 |

> Ang mas malaki kaysa 1 ay nangangahulugang mas mabilis ang hio. Narito ang mga detalye.

### Linux x86_64

#### Linux x86_64 · 4 core

Reaktor ng kaganapan: io_uring. Unit ng oras ng paglaan: nanosegundo (ns); ratio ng pagbilis = median na oras ng paglaan ng kalaban / median na oras ng paglaan ng hio.

| Senaryo | Pinakamabilis na implementasyon ng hio | Median na oras ng paglaan ng hio | Pinakamainam na kalaban | Median na oras ng paglaan ng kalaban | Ratio ng pagbilis |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 713,197.3 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 4,773,606.9 | - | - | - |
| fs/direct_rand_write_4k | hio | 658,205.6 | - | - | - |
| fs/open_close | hio | 2,686.6 | std | 2,463.8 | 0.9 |
| fs/rand_read_4k | hio | 1,670.8 | std | 1,973.1 | 1.2 |
| fs/seq_read_1m | hio | 12,429,523 | std | 10,497,401 | 0.8 |
| fs/seq_write_1m | hio | 286,739,607 | std | 35,669,677 | 0.1 |
| fs/writev_batch | hio | 59,285.2 | std | 4,864.7 | 0.1 |

#### Linux x86_64 · 8 core

Reaktor ng kaganapan: io_uring. Unit ng oras ng paglaan: nanosegundo (ns); ratio ng pagbilis = median na oras ng paglaan ng kalaban / median na oras ng paglaan ng hio.

| Senaryo | Pinakamabilis na implementasyon ng hio | Median na oras ng paglaan ng hio | Pinakamainam na kalaban | Median na oras ng paglaan ng kalaban | Ratio ng pagbilis |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 127,046 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 58,180.8 | - | - | - |
| fs/direct_rand_write_4k | hio | 1,153,743.7 | - | - | - |
| fs/open_close | hio | 2,451.3 | std | 1,397.7 | 0.6 |
| fs/rand_read_4k | hio | 1,478.1 | std | 943 | 0.6 |
| fs/seq_read_1m | hio | 17,385,036 | compio | 17,445,999 | 1 |
| fs/seq_write_1m | hio | 47,100,799 | std | 46,360,201 | 1 |
| fs/writev_batch | hio | 7,293.1 | std | 7,601.5 | 1 |

#### Linux x86_64 · 8 core

Reaktor ng kaganapan: io_uring. Unit ng oras ng paglaan: nanosegundo (ns); ratio ng pagbilis = median na oras ng paglaan ng kalaban / median na oras ng paglaan ng hio.

| Senaryo | Pinakamabilis na implementasyon ng hio | Median na oras ng paglaan ng hio | Pinakamainam na kalaban | Median na oras ng paglaan ng kalaban | Ratio ng pagbilis |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 93,538.8 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 273,520.2 | - | - | - |
| fs/direct_rand_write_4k | hio | 1,059,363.8 | - | - | - |
| fs/open_close | hio | 2,376 | std | 1,960 | 0.8 |
| fs/rand_read_4k | hio | 1,698.6 | std | 1,689.2 | 1 |
| fs/seq_read_1m | hio | 24,670,019 | std | 22,639,607 | 0.9 |
| fs/seq_write_1m | hio | 68,428,900 | compio | 62,980,673 | 0.9 |
| fs/writev_batch | hio | 13,808.4 | compio | 13,870.7 | 1 |

#### Linux x86_64 · 4 core

Reaktor ng kaganapan: io_uring. Unit ng oras ng paglaan: nanosegundo (ns); ratio ng pagbilis = median na oras ng paglaan ng kalaban / median na oras ng paglaan ng hio.

| Senaryo | Pinakamabilis na implementasyon ng hio | Median na oras ng paglaan ng hio | Pinakamainam na kalaban | Median na oras ng paglaan ng kalaban | Ratio ng pagbilis |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 21,944.4 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 44,345.7 | - | - | - |
| fs/direct_rand_write_4k | hio | 215,360 | - | - | - |
| fs/open_close | hio | 2,323.9 | std | 1,722.1 | 0.7 |
| fs/rand_read_4k | hio | 1,481.3 | std | 758.6 | 0.5 |
| fs/seq_read_1m | hio | 12,626,800 | compio | 8,164,639 | 0.6 |
| fs/seq_write_1m | hio | 61,131,615 | std | 44,054,197 | 0.7 |
| fs/writev_batch | hio | 25,510.2 | std | 6,735 | 0.3 |

#### Linux x86_64 · 8 core

Reaktor ng kaganapan: io_uring. Unit ng oras ng paglaan: nanosegundo (ns); ratio ng pagbilis = median na oras ng paglaan ng kalaban / median na oras ng paglaan ng hio.

| Senaryo | Pinakamabilis na implementasyon ng hio | Median na oras ng paglaan ng hio | Pinakamainam na kalaban | Median na oras ng paglaan ng kalaban | Ratio ng pagbilis |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 120,956.9 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 308,625.8 | - | - | - |
| fs/direct_rand_write_4k | hio | 150,574.1 | - | - | - |
| fs/open_close | hio | 2,540 | std | 1,312 | 0.5 |
| fs/rand_read_4k | hio | 1,415.8 | std | 862.3 | 0.6 |
| fs/seq_read_1m | hio | 16,285,641 | compio | 15,840,586 | 1 |
| fs/seq_write_1m | hio | 48,832,679 | std | 45,250,167 | 0.9 |
| fs/writev_batch | hio | 6,865 | compio | 7,390.8 | 1.1 |

### Linux aarch64

#### Linux aarch64 · 6 core

Reaktor ng kaganapan: io_uring. Unit ng oras ng paglaan: nanosegundo (ns); ratio ng pagbilis = median na oras ng paglaan ng kalaban / median na oras ng paglaan ng hio.

| Senaryo | Pinakamabilis na implementasyon ng hio | Median na oras ng paglaan ng hio | Pinakamainam na kalaban | Median na oras ng paglaan ng kalaban | Ratio ng pagbilis |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 722,192.3 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 1,246,954 | - | - | - |
| fs/direct_rand_write_4k | hio | 814,890.9 | - | - | - |
| fs/open_close | hio | 2,558.2 | std | 1,962.4 | 0.8 |
| fs/rand_read_4k | hio | 2,485.8 | std | 2,921.3 | 1.2 |
| fs/seq_read_1m | hio | 18,617,890 | compio | 18,775,811 | 1 |
| fs/seq_write_1m | hio | 153,482,611 | std | 148,371,198 | 1 |
| fs/writev_batch | hio | 103,216.6 | std | 8,838.4 | 0.1 |

#### Linux aarch64 · 1 core

Reaktor ng kaganapan: epoll. Unit ng oras ng paglaan: nanosegundo (ns); ratio ng pagbilis = median na oras ng paglaan ng kalaban / median na oras ng paglaan ng hio.

| Senaryo | Pinakamabilis na implementasyon ng hio | Median na oras ng paglaan ng hio | Pinakamainam na kalaban | Median na oras ng paglaan ng kalaban | Ratio ng pagbilis |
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

#### macOS aarch64 · 12 core

Reaktor ng kaganapan: kqueue. Unit ng oras ng paglaan: nanosegundo (ns); ratio ng pagbilis = median na oras ng paglaan ng kalaban / median na oras ng paglaan ng hio.

| Senaryo | Pinakamabilis na implementasyon ng hio | Median na oras ng paglaan ng hio | Pinakamainam na kalaban | Median na oras ng paglaan ng kalaban | Ratio ng pagbilis |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 8,361.9 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 24,336.8 | - | - | - |
| fs/direct_rand_write_4k | hio | 152,740.8 | - | - | - |
| fs/open_close | hio | 16,454.2 | std | 6,832.9 | 0.4 |
| fs/rand_read_4k | hio | 7,857.5 | std | 805.4 | 0.1 |
| fs/seq_read_1m | hio | 3,740,417 | std | 3,167,583 | 0.8 |
| fs/seq_write_1m | hio | 8,990,042 | tokio | 8,199,250 | 0.9 |
| fs/writev_batch | hio | 8,656.4 | std | 1,952 | 0.2 |

#### macOS aarch64 · 12 core

Reaktor ng kaganapan: kqueue. Unit ng oras ng paglaan: nanosegundo (ns); ratio ng pagbilis = median na oras ng paglaan ng kalaban / median na oras ng paglaan ng hio.

| Senaryo | Pinakamabilis na implementasyon ng hio | Median na oras ng paglaan ng hio | Pinakamainam na kalaban | Median na oras ng paglaan ng kalaban | Ratio ng pagbilis |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 7,556.8 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 26,110.3 | - | - | - |
| fs/direct_rand_write_4k | hio | 128,262.1 | - | - | - |
| fs/open_close | hio | 14,627.9 | std | 6,822.2 | 0.5 |
| fs/rand_read_4k | hio | 6,811.9 | std | 811.2 | 0.1 |
| fs/seq_read_1m | hio | 4,012,958 | std | 3,594,125 | 0.9 |
| fs/seq_write_1m | hio | 9,065,041 | tokio | 8,194,375 | 0.9 |
| fs/writev_batch | hio | 7,606 | std | 2,062 | 0.3 |

### Windows x86_64

#### Windows x86_64 · 8 core

Reaktor ng kaganapan: iocp. Unit ng oras ng paglaan: nanosegundo (ns); ratio ng pagbilis = median na oras ng paglaan ng kalaban / median na oras ng paglaan ng hio.

| Senaryo | Pinakamabilis na implementasyon ng hio | Median na oras ng paglaan ng hio | Pinakamainam na kalaban | Median na oras ng paglaan ng kalaban | Ratio ng pagbilis |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 87,554.4 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 307,321.4 | - | - | - |
| fs/direct_rand_write_4k | hio | 53,944.3 | - | - | - |
| fs/open_close | hio | 67,497.2 | std | 31,156.5 | 0.5 |
| fs/rand_read_4k | hio | 7,148.4 | std | 4,430.8 | 0.6 |
| fs/seq_read_1m | hio | 14,086,400 | std | 11,350,800 | 0.8 |
| fs/seq_write_1m | hio | 24,670,000 | compio | 25,044,900 | 1 |
| fs/writev_batch | hio | 42,147.7 | std | 25,894.6 | 0.6 |

### Windows aarch64

#### Windows aarch64 · 8 core

Reaktor ng kaganapan: iocp. Unit ng oras ng paglaan: nanosegundo (ns); ratio ng pagbilis = median na oras ng paglaan ng kalaban / median na oras ng paglaan ng hio.

| Senaryo | Pinakamabilis na implementasyon ng hio | Median na oras ng paglaan ng hio | Pinakamainam na kalaban | Median na oras ng paglaan ng kalaban | Ratio ng pagbilis |
| --- | --- | ---: | --- | ---: | ---: |
| fs/direct_rand_4k | hio | 257,981.2 | - | - | - |
| fs/direct_rand_4k_qd16 | hio | 1,917,228.9 | - | - | - |
| fs/direct_rand_write_4k | hio | 439,123.8 | - | - | - |
| fs/open_close | hio | 231,199.6 | std | 139,012 | 0.6 |
| fs/rand_read_4k | hio | 52,068.1 | std | 30,595.1 | 0.6 |
| fs/seq_read_1m | hio | 52,874,200 | std | 42,793,600 | 0.8 |
| fs/seq_write_1m | hio | 110,776,300 | smol | 94,230,000 | 0.9 |
| fs/writev_batch | hio | 213,441.7 | std | 754,782.8 | 3.5 |
