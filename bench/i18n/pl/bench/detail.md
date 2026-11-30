## Szczegóły testów wydajności

![Porównanie czasu pojedynczego zadania na poszczególnych hostach w scenariuszu spawn](https://x-0.kdns.fr/oEE6hOqw7gFyR3ZHLCsNnutsgGC5U5bHWBFf0kW63Bw)

### local (linux/x86_64, 32 wątki)

Sygnatura `6bb0a9a510efe1e5`

#### buf/alloc_free_1m

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 22,8 ns ±0,2 | 23,4 ns | 23,5 ns | 27,8 ns | 43,9 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 23,5 ns ±0 | 23,8 ns | 24 ns | 27 ns | 42,6 M/s | - |
| vec | std · std · t0 · none | 23,5 ns ±0,1 | 23,3 ns | 23,3 ns | 28,9 ns | 42,6 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 32,1 ns ±0,9 | 33,2 ns | 34,8 ns | 38,2 ns | 31,2 M/s | - |

#### buf/alloc_free_4k

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 25,4 ns ±0 | 26,6 ns | 27,1 ns | 29,8 ns | 39,4 M/s | - |
| vec | std · std · t0 · none | 25,7 ns ±0 | 26,2 ns | 47 ns | 88,6 ns | 39 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 26,3 ns ±0 | 26,7 ns | 31,3 ns | 135,9 ns | 38 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 36,1 ns ±0 | 36,1 ns | 40,1 ns | 40,4 ns | 27,7 M/s | - |

#### buf/alloc_free_64b

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 2,8 ns ±0 | 2,8 ns | 2,9 ns | 3,4 ns | 357,6 M/s | - |
| vec | std · std · t0 · none | 4,7 ns ±0 | 4,8 ns | 4,8 ns | 5,4 ns | 212,8 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 5 ns ±0 | 5 ns | 5,1 ns | 5,5 ns | 201,9 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 42,2 ns ±0 | 43,4 ns | 45,9 ns | 57,6 ns | 23,7 M/s | - |

#### buf/alloc_free_64k

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 23,1 ns ±0 | 23,5 ns | 23,7 ns | 27,3 ns | 43,4 M/s | - |
| vec | std · std · t0 · none | 23,2 ns ±0 | 23,7 ns | 23,7 ns | 23,7 ns | 43,1 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 23,8 ns ±0 | 24,1 ns | 24,1 ns | 26,2 ns | 42 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 32,1 ns ±0,1 | 32,9 ns | 34,1 ns | 40,7 ns | 31,2 M/s | - |

#### buf/clone_handle

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 1 ns ±0 | 1 ns | 1,1 ns | 1,1 ns | 1 025 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 15,9 ns ±0 | 16 ns | 16,2 ns | 18 ns | 62,8 M/s | - |
| vec | std · std · t0 · none | 42,6 ns ±0,1 | 43 ns | 46,8 ns | 50,1 ns | 23,5 M/s | 96,1 GB/s |

#### buf/fill

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| vec | std · std · t0 · none | 14,1 ns ±0 | 14,3 ns | 14,5 ns | 15,7 ns | 71,1 M/s | 291,4 GB/s |
| hio-local | hio_buf 0.1 · default · t0 · none | 14,5 ns ±0 | 14,7 ns | 14,9 ns | 16,8 ns | 69,1 M/s | 282,9 GB/s |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 15,3 ns ±0,1 | 14,6 ns | 15,8 ns | 17,2 ns | 65,3 M/s | 267,3 GB/s |

#### buf/pool_1m

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 0,8 ns ±0 | 0,8 ns | 0,9 ns | 0,9 ns | 1 203,3 M/s | - |

#### buf/pool_4k

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 15 ns ±0 | 15,4 ns | 15,6 ns | 17,5 ns | 66,8 M/s | - |

#### buf/pool_64b

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 14,1 ns ±0 | 14,4 ns | 16,2 ns | 59,7 ns | 70,9 M/s | - |

#### buf/pool_64k

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 15,9 ns ±0,1 | 15,7 ns | 15,9 ns | 16,9 ns | 62,9 M/s | - |

#### buf/split_view

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 0,8 ns ±0 | 0,8 ns | 0,8 ns | 1 ns | 1 227,1 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 15,7 ns ±0,1 | 16 ns | 16 ns | 18,2 ns | 63,8 M/s | - |

#### chan/async_spsc_b100

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 14,7 ns ±0,3 | 25 ns | 25,9 ns | 40,8 ns | 67,8 M/s | 67,8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 16,5 ns ±0 | 27,9 ns | 31 ns | 64,9 ns | 60,6 M/s | 60,6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 16,6 ns ±0 | 43,4 ns | 46,3 ns | 130,1 ns | 60,1 M/s | 60,1 M msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 25,8 ns ±0,3 | 48,6 ns | 74,5 ns | 254,3 ns | 38,7 M/s | 38,7 M msg/s |
| async-channel | async-channel 2.5 · bench-chan · t1 · none | 61,7 ns ±2,9 | 114,4 ns | 129,1 ns | 258,7 ns | 16,2 M/s | 16,2 M msg/s |

#### chan/mpmc16_b100

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 146,3 ns ±11,8 | 72 038,9 ns | 142 938,2 ns | 210 590,3 ns | 6,8 M/s | 6,8 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 374,9 ns ±51,4 | 5 006,1 ns | 9 698,4 ns | 128 050,9 ns | 2,7 M/s | 2,7 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 435,2 ns ±95,6 | 3 410 ns | 122 863,3 ns | 124 519,4 ns | 2,3 M/s | 2,3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 502,8 ns ±14,1 | 4 981,6 ns | 24 501,8 ns | 40 692,7 ns | 2 M/s | 2 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 583,7 ns ±83,4 | 3 709,3 ns | 125 920,1 ns | 127 245,7 ns | 1,7 M/s | 1,7 M msg/s |

#### chan/mpmc16_unbounded

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 19,9 ns ±1 | 24 349 ns | 57 056,2 ns | 70 228,3 ns | 50,2 M/s | 50,2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 83,7 ns ±2,3 | 3 840,2 ns | 126 142,9 ns | 126 590,6 ns | 11,9 M/s | 11,9 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 87,3 ns ±10,8 | 4 416,8 ns | 128 344,6 ns | 128 776,6 ns | 11,5 M/s | 11,5 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 94,8 ns ±6,1 | 7 558,8 ns | 129 641,3 ns | 132 560,4 ns | 10,5 M/s | 10,5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 395,2 ns ±14,7 | 5 011,7 ns | 7 957,1 ns | 15 441,4 ns | 2,5 M/s | 2,5 M msg/s |

#### chan/mpmc2_b100

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 56,4 ns ±8,9 | 568,3 ns | 1 843,4 ns | 2 575,8 ns | 17,7 M/s | 17,7 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 57,7 ns ±21,5 | 669 ns | 1 752,7 ns | 1 845,1 ns | 17,3 M/s | 17,3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 71,6 ns ±30,8 | 1 031,1 ns | 8 429,1 ns | 17 153,6 ns | 14 M/s | 14 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 112,8 ns ±35,7 | 1 326,1 ns | 4 210,1 ns | 4 820 ns | 8,9 M/s | 8,9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 159 ns ±11 | 2 115,5 ns | 5 156,2 ns | 5 358,2 ns | 6,3 M/s | 6,3 M msg/s |

#### chan/mpmc2_unbounded

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 16,7 ns ±1 | 270,7 ns | 18 871,3 ns | 18 956,4 ns | 60,1 M/s | 60,1 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 27,2 ns ±14,4 | 407,7 ns | 992,4 ns | 1 071,1 ns | 36,8 M/s | 36,8 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 50,6 ns ±31,1 | 748,4 ns | 87 778,9 ns | 92 102,3 ns | 19,8 M/s | 19,8 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 61,1 ns ±22,1 | 727,6 ns | 2 235,3 ns | 2 395 ns | 16,4 M/s | 16,4 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 146,4 ns ±28 | 1 571,3 ns | 5 991 ns | 16 966

#### chan/mpmc4_b100

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 75,5 ns ±10,3 | 1 061,1 ns | 2 208,3 ns | 3 390,3 ns | 13,2 M/s | 13,2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 113,6 ns ±28,6 | 1 680,5 ns | 5 549 ns | 6 277,8 ns | 8,8 M/s | 8,8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 123 ns ±32 | 2 212,9 ns | 142 565 ns | 252 852,1 ns | 8,1 M/s | 8,1 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 182,8 ns ±16,1 | 6 198,8 ns | 500 274,2 ns | 501 383,8 ns | 5,5 M/s | 5,5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 265 ns ±31,1 | 4 864 ns | 13 422,3 ns | 126 351,8 ns | 3,8 M/s | 3,8 M msg/s |

#### chan/mpmc4_unbounded

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 17 ns ±1,1 | 442,8 ns | 39 782,9 ns | 52 125,5 ns | 59 M/s | 59 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 43,7 ns ±4,5 | 960,3 ns | 2 744,6 ns | 34 570,8 ns | 22,9 M/s | 22,9 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 53,7 ns ±20,5 | 1 071,3 ns | 12 002 ns | 12 167,3 ns | 18,6 M/s | 18,6 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 55,7 ns ±20,7 | 1 000 ns | 122 630,4 ns | 125 642,1 ns | 17,9 M/s | 17,9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 227,1 ns ±11,3 | 4 971,5 ns | 8 280 ns | 11 391 ns | 4,4 M/s | 4,4 M msg/s |

#### chan/mpmc8_b100

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 136,7 ns ±20,8 | 4 866,4 ns | 281 229,1 ns | 283 315,5 ns | 7,3 M/s | 7,3 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 142 ns ±28,2 | 2 500,9 ns | 4 482 ns | 6 002,3 ns | 7 M/s | 7 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 193,7 ns ±12,8 | 4 209 ns | 252 882,1 ns | 253 004,9 ns | 5,2 M/s | 5,2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 213,3 ns ±36,9 | 4 929 ns | 9 437,3 ns | 19 006 ns | 4,7 M/s | 4,7 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 384,6 ns ±11,4 | 3 842,1 ns | 6 748,6 ns | 77 950,4 ns | 2,6 M/s | 2,6 M msg/s |

#### chan/mpmc8_unbounded

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 16,6 ns ±0,5 | 745,3 ns | 40 288,5 ns | 40 355,4 ns | 60,2 M/s | 60,2 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 47,8 ns ±7 | 1 675,6 ns | 125 091,8 ns | 125 972,8 ns | 20,9 M/s | 20,9 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 57,3 ns ±6 | 1 530,3 ns | 123 001,5 ns | 123 337,1 ns | 17,4 M/s | 17,4 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 63,1 ns ±8,1 | 1 628,6 ns | 2 843,3 ns | 3 030,6 ns | 15,8 M/s | 15,8 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 344,7 ns ±20,6 | 3 750,6 ns | 37 230,8 ns | 255 423,1 ns | 2,9 M/s | 2,9 M msg/s |

#### chan/mpsc16_b100

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 96,1 ns ±8,9 | 1 140,9 ns | 2 771,9 ns | 2 812,1 ns | 10,4 M/s | 10,4 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 187,7 ns ±15,6 | 1 521,6 ns | 7 099,9 ns | 11 237,4 ns | 5,3 M/s | 5,3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 232,3 ns ±119,8 | 1 666,2 ns | 2 454,5 ns | 3 372,4 ns | 4,3 M/s | 4,3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 1 246 ns ±56,4 | 1 586 ns | 2 811,4 ns | 3 048,1 ns | 802,6 K/s | 802,5 K msg/s |
| std | std · std · t0 · none | 1 652,9 ns ±128,2 | 1 529,7 ns | 2 624,2 ns | 2 644,3 ns | 605 K/s | 605 K msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 3 488,1 ns ±477,9 | 1 994,9 ns | 71 874,8 ns | 140 250,2 ns | 286,7 K/s | 286,6 K msg/s |

#### chan/mpsc16_unbounded

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 13,3 ns ±0,3 | 563,2 ns | 35 092,4 ns | 35 131,3 ns | 74,9 M/s | 74,9 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 28,9 ns ±2,2 | 567,6 ns | 2 396 ns | 8 723,2 ns | 34,6 M/s | 34,6 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 71,4 ns ±13,7 | 2 424,5 ns | 9 595,8 ns | 172 272,6 ns | 14 M/s | 14 M msg/s |
| std | std · std · t0 · none | 72,8 ns ±4,5 | 1 372,6 ns | 3 091,3 ns | 3 860,2 ns | 13,7 M/s | 13,7 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 112,8 ns ±16,9 | 1 854,1 ns | 3 053,1 ns | 4 561,5 ns | 8,9 M/s | 8,9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 152,1 ns ±7,7 | 2 140,1 ns | 33 714,3 ns | 49 861,4 ns | 6,6 M/s | 6,6 M msg/s |

#### chan/mpsc1_b100

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · none | 30,6 ns ±2,9 | 231,3 ns | 991,5 ns | 1 185,2 ns | 32,7 M/s | 32,7 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 31,9 ns ±2,7 | 255,8 ns | 1 013,8 ns | 1 260,4 ns | 31,4 M/s | 31,4 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 40,3 ns ±14,3 | 345 ns | 1 117,7 ns | 1 146,1 ns | 24,8 M/s | 24,8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 79,6 ns ±27,4 | 710,5 ns | 2 543,8 ns | 86 229,5 ns | 12,6 M/s | 12,6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 110,8 ns ±6,9 | 888,6 ns | 3 403,3 ns | 5 173,5 ns | 9 M/s | 9 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 141,3 ns ±49,6 | 1 093,3 ns | 3 011,8 ns | 3 020,5 ns | 7,1 M/s | 7,1 M msg/s |

#### chan/mpsc1_unbounded

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 13,4 ns ±0,9 | 247,1 ns | 15 150,4 ns | 15 159,5 ns | 74,5 M/s | 74,5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 14,8 ns ±1 | 122,9 ns | 518 ns | 526,1 ns | 67,5 M/s | 67,5 M msg/s |
| std | std · std · t0 · none | 21,2 ns ±8,8 | 185,8 ns | 426 ns | 438,1 ns | 47,2 M/s | 47,2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 28,2 ns ±9,3 | 252,7 ns | 867,7 ns | 967,9 ns | 35,5 M/s | 35,5 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 36,1 ns ±2,1 | 380,4 ns | 824 ns | 956,8 ns | 27,7 M/s | 27,7 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 57,9 ns ±12,8 | 530,9 ns | 1 521,7 ns | 1 526,7 ns | 17,3 M/s | 17,3 M msg/s |

#### chan/mpsc2_b100

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · none | 32,1 ns ±9,1 | 151,2 ns | 884,8 ns | 1 342,8 ns | 31,2 M/s | 31,2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 36,6 ns ±7,3 | 313,1 ns | 936,4 ns | 1 625,5 ns | 27,3 M/s | 27,3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 87,2 ns ±30 | 626,2 ns | 1 759,9 ns | 1 825,1 ns | 11,5 M/s | 11,5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 95,1 ns ±25,4 | 836,5 ns | 1 921,5 ns | 3 052,6 ns | 10,5 M/s | 10,5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 96,7 ns ±5,9 | 699,3 ns | 2 606,8 ns | 2 626,8 ns | 10,3 M/s | 10,3 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 1 107,2 ns ±102,1 | 4 879 ns | 17 206,5 ns | 107 947,5 ns | 903,2 K/s | 903,2 K msg/s |

#### chan/mpsc2_unbounded

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 14,5 ns ±0,5 | 254,9 ns | 16 087,2 ns | 16 162,6 ns | 69,1 M/s | 69,1 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 15,7 ns ±4,2 | 138,1 ns | 416,5 ns | 448,8 ns | 63,6 M/s | 63,6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 19,6 ns ±1,5 | 161,1 ns | 467,6 ns | 702,4 ns | 51,1 M/s | 51,1 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 20,5 ns ±6,1 | 210,2 ns | 601,7 ns | 901,4 ns | 48,7 M/s | 48,7 M msg/s |
| std | std · std · t0 · none | 56,8 ns ±7,7 | 440,8 ns | 1 742,1 ns | 1 913,5 ns | 17,6 M/s | 17,6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 83 ns ±6 | 686,3 ns | 2 275 ns | 2 526,3 ns | 12 M/s | 12 M msg/s |

#### chan/mpsc4_b100

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 59 ns ±22 | 581,1 ns | 1 851,5 ns | 2 488,3 ns | 17 M/s | 17 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 67,7 ns ±17,1 | 820,7 ns | 2 733,3 ns | 3 032,3 ns | 14,8 M/s | 14,8 M msg/s |
| std | std · std · t0 · none | 85 ns ±8 | 867,4 ns | 34 572,5 ns | 40 600,3 ns | 11,8 M/s | 11,8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 88,8 ns ±36,9 | 730,5 ns | 2 993 ns | 3 514,8 ns | 11,3 M/s | 11,3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 186,4 ns ±30,5 | 1 622,8 ns | 5 900,8 ns | 6 629,5 ns | 5,4 M/s | 5,4 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 643 ns ±280,2 | 2 975,5 ns | 9 850,5 ns | 12 042,3 ns | 1,6 M/s | 1,6 M msg/s |

#### chan/mpsc4_unbounded

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 12,9 ns ±0,5 | 323,9 ns | 14 931 ns | 29 301,2 ns | 77,5 M/s | 77,5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 19,8 ns ±3,8 | 132,1 ns | 480,5 ns | 1 013,1 ns | 50,4 M/s | 50,4 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 43,9 ns ±22,9 | 338,1 ns | 1 383 ns | 1 501,8 ns | 22,8 M/s | 22,8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 48 ns ±20,9 | 427,8 ns | 983,8 ns | 1 480,2 ns | 20,8 M/s | 20,8 M msg/s |
| std | std · std · t0 · none | 86,4 ns ±13,8 | 743,1 ns | 2 676,6 ns | 3 123,3 ns | 11,6 M/s | 11,6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 111 ns ±21,7 | 1 279,9 ns | 5 149,4 ns | 134 748,3 ns | 9 M/s | 9 M msg/s |

#### chan/mpsc8_b100

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 73,7 ns ±16,2 | 1 241 ns | 3 989,8 ns | 5 135,6 ns | 13,6 M/s | 13,6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 73,7 ns ±13,5 | 1 314,9 ns | 3 582,9 ns | 3 774,4 ns | 13,6 M/s | 13,6 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 111,4 ns ±52,8 | 2 048,8 ns | 294 794 ns | 370 377,5 ns | 9 M/s | 9 M msg/s |
| std | std · std · t0 · none | 170,9 ns ±24,6 | 1 324,9 ns | 3 948,5 ns | 4 093,8 ns | 5,9 M/s | 5,9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 662,9 ns ±87,4 | 1 743,1 ns | 4 438,1 ns | 5 788,1 ns | 1,5 M/s | 1,5 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 3 127 ns ±397,1 | 2 343 ns | 140 550 ns | 140 655,3 ns | 319,8 K/s | 319,8 K msg/s |

#### chan/mpsc8_unbounded

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 12,6 ns ±0,3 | 372,3 ns | 27 906,8 ns | 27 973,8 ns | 79,3 M/s | 79,3 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 26,4 ns ±8,5 | 292,1 ns | 1 174 ns | 1 265,2 ns | 37,9 M/s | 37,9 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 49,2 ns ±14,7 | 767,1 ns | 2 437 ns | 3 095,7 ns | 20,3 M/s | 20,3 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 60,4 ns ±15 | 808,9 ns | 1 943,6 ns | 2 543,4 ns | 16,6 M/s | 16,6 M msg/s |
| std | std · std · t0 · none | 74,3 ns ±6,1 | 1 676,9 ns | 3 271 ns | 4 467 ns | 13,5 M/s | 13,5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 132,4 ns ±20,6 | 1 006,7 ns | 3 304,9 ns | 3 883,4 ns | 7,6 M/s | 7,6 M msg/s |

#### chan/multiplex4

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 17,6 ns ±4,1 | 185,3 ns | 613,6 ns | 770 ns | 56,9 M/s | 56,9 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 18,4 ns ±7 | 136,6 ns | 555,4 ns | 658,1 ns | 54,3 M/s | 54,3 M msg/s |

#### chan/oneshot_rt

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 163,9 ns ±0,3 | 240,4 ns | 246,1 ns | 253,3 ns | 6,1 M/s | 6,1 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 173,3 ns ±0,1 | 263,8 ns | 282,2 ns | 297,2 ns | 5,8 M/s | 5,8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 185,2 ns ±0,1 | 277,2 ns | 294 ns | 519,3 ns | 5,4 M/s | 5,4 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 190,8 ns ±0,8 | 277,2 ns | 340,7 ns | 733 ns | 5,2 M/s | 5,2 M msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 259,6 ns ±0,1 | 408,3 ns | 428,3 ns | 473,3 ns | 3,9 M/s | 3,9 M msg/s |

#### chan/rt_mpmc4_b100

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 18,7 ns ±0,1 | 48,2 ns | 51,8 ns | 109,8 ns | 53,6 M/s | 53,6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 22,9 ns ±0 | 58,8 ns | 60,1 ns | 63,3 ns | 43,7 M/s | 43,7 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 76,6 ns ±5,4 | 201,3 ns | 569,3 ns | 806,5 ns | 13,1 M/s | 13,1 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none · tokio mpsc receiver is not cloneable | Nie dotyczy | - | - | - | - | - |

#### chan/rt_mpsc4_b100

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 16,6 ns ±0,5 | 34,1 ns | 37,4 ns | 105,5 ns | 60,1 M/s | 60,1 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 17,6 ns ±0 | 36,9 ns | 72,4 ns | 79,1 ns | 56,7 M/s | 56,7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 19.1 ns ±0 | 43.9 ns | 47.8 ns | 110 ns | 52.3 M/s | 52.3 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 48.7 ns ±0 | 105.2 ns | 111.7 ns | 127.8 ns | 20.5 M/s | 20.5 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 59.4 ns ±0.1 | 138.4 ns | 242.3 ns | 340 ns | 16.8 M/s | 16.8 M msg/s |

#### chan/rt_multiplex4

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 21 ns ±0 | 49.7 ns | 51.4 ns | 66 ns | 47.6 M/s | 47.6 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 21.4 ns ±0 | 51 ns | 55.1 ns | 121.4 ns | 46.6 M/s | 46.6 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 51.1 ns ±0.2 | 121.3 ns | 143.3 ns | 156.3 ns | 19.6 M/s | 19.6 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 64.9 ns ±0 | 199.1 ns | 215.4 ns | 224.8 ns | 15.4 M/s | 15.4 M msg/s |

#### chan/rt_oneshot

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 69.5 ns ±0 | 74.1 ns | 87.5 ns | 264.5 ns | 14.4 M/s | 14.4 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 175.2 ns ±0.1 | 265.5 ns | 282.2 ns | 444.2 ns | 5.7 M/s | 5.7 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 182.8 ns ±0.9 | 288.8 ns | 325.7 ns | 344 ns | 5.5 M/s | 5.5 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 423.7 ns ±0.8 | 608 ns | 698 ns | 708 ns | 2.4 M/s | 2.4 M msg/s |

#### chan/rt_select4_rr

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 21.7 ns ±0.2 | 51 ns | 55.3 ns | 62.2 ns | 46.1 M/s | 46.1 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 44.4 ns ±0 | 132.8 ns | 136.3 ns | 146.3 ns | 22.5 M/s | 22.5 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 50.7 ns ±0.1 | 121.3 ns | 141.8 ns | 180.4 ns | 19.7 M/s | 19.7 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 64.8 ns ±0.1 | 198.5 ns | 229.2 ns | 231.7 ns | 15.4 M/s | 15.4 M msg/s |

#### chan/rt_spsc_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 14.8 ns ±0.1 | 24.8 ns | 45.7 ns | 85.6 ns | 67.6 M/s | 67.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 16 ns ±0 | 32.1 ns | 37.2 ns | 73.6 ns | 62.6 M/s | 62.6 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 16.9 ns ±0 | 29.4 ns | 37.6 ns | 82.5 ns | 59.3 M/s | 59.3 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 47.6 ns ±0 | 84.4 ns | 89.7 ns | 112.1 ns | 21 M/s | 21 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 57.7 ns ±0 | 109.6 ns | 126.9 ns | 133 ns | 17.3 M/s | 17.3 M msg/s |

#### chan/select4_bias

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 28.3 ns ±5 | 269.1 ns | 943.7 ns | 1,011 ns | 35.3 M/s | 35.3 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 38.1 ns ±6.3 | 410.3 ns | 1,193.4 ns | 1,285.7 ns | 26.3 M/s | 26.3 M msg/s |

#### chan/select4_rand

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 40.5 ns ±12.6 | 414.5 ns | 1,155 ns | 1,295.7 ns | 24.7 M/s | 24.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 41.6 ns ±9.5 | 349.8 ns | 1,211 ns | 1,446.8 ns | 24.1 M/s | 24.1 M msg/s |

#### chan/select4_rr

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 40.3 ns ±9.7 | 452.5 ns | 1,389.2 ns | 1,538.7 ns | 24.8 M/s | 24.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 41.1 ns ±6.8 | 402 ns | 1,006.8 ns | 1,209.7 ns | 24.3 M/s | 24.3 M msg/s |

#### chan/spsc_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 4.2 ns ±0.7 | 48 ns | 143.2 ns | 145.4 ns | 240.7 M/s | 240.7 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 21.5 ns ±1.4 | 149.9 ns | 451 ns | 517.1 ns | 46.5 M/s | 46.5 M msg/s |
| std | std · std · t0 · none | 30.9 ns ±1.6 | 218.3 ns | 857.3 ns | 992.7 ns | 32.3 M/s | 32.3 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 37 ns ±4.1 | 249 ns | 777.1 ns | 850.9 ns | 27 M/s | 27 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 81.6 ns ±19 | 604.2 ns | 1,883.5 ns | 1,976.7 ns | 12.2 M/s | 12.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 92.5 ns ±1.8 | 835.2 ns | 2,474.5 ns | 3,675.8 ns | 10.8 M/s | 10.8 M msg/s |

#### chan/spsc_one

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 81.6 ns ±16.7 | 793.7 ns | 3,519.5 ns | 3,594.3 ns | 12.3 M/s | 12.3 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 136.2 ns ±48.7 | 1,108.3 ns | 149,258.6 ns | 222,324.9 ns | 7.3 M/s | 7.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 162.1 ns ±12.8 | 1,338.1 ns | 3,628.1 ns | 4,413.7 ns | 6.2 M/s | 6.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 307.3 ns ±183.6 | 2,717.5 ns | 9,044 ns | 10,576.8 ns | 3.3 M/s | 3.3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 1,013.4 ns ±375.5 | 8,626 ns | 22,381 ns | 22,481 ns | 986.8 K/s | 986.8 K msg/s |
| std | std · std · t0 · none | 4,714 ns ±1,102.4 | 9,337 ns | 26,839 ns | 39,703 ns | 212.1 K/s | 212.1 K msg/s |

#### chan/spsc_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 1.5 ns ±0.2 | 15.6 ns | 58.9 ns | 851.2 ns | 659.3 M/s | 659.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 14.8 ns ±1.3 | 153.1 ns | 575.3 ns | 701.4 ns | 67.5 M/s | 67.5 M msg/s |
| std | std · std · t0 · none | 15.4 ns ±2.1 | 137 ns | 1,945.6 ns | 2,039.9 ns | 64.8 M/s | 64.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 15.5 ns ±1.3 | 148.3 ns | 17,411.4 ns | 34,235.5 ns | 64.5 M/s | 64.5 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 22 ns ±7.4 | 157.3 ns | 592.8 ns | 827.6 ns | 45.5 M/s | 45.5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 80.7 ns ±6.7 | 551.8 ns | 1,949 ns | 1,987.5 ns | 12.4 M/s | 12.4 M msg/s |

#### chan/wg10k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio-chan-inline | hio_chan 0.1 · bench-hiochan · t0 · none | 40,624 ns ±122.8 | 4 ns | 4.4 ns | 4.5 ns | 24.6 K/s | - |
| crossfire-inline | crossfire 3.1 · bench-chan · t0 · none | 42,457.2 ns ±33.7 | 4.2 ns | 4.8 ns | 5.1 ns | 23.6 K/s | - |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 83,260.4 ns ±183.1 | 8.3 ns | 8.7 ns | 8.9 ns | 12 K/s | - |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 97,113.7 ns ±64.8 | 9.7 ns | 10 ns | 10.1 ns | 10.3 K/s | - |

#### dns/cache_hit

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| tokio-table | tokio 1.54 · bench-dns · t1 · epoll | 3.9 ns ±0 | 4.3 ns | 4.4 ns | 4.9 ns | 259.2 M/s | - |
| hio | hio_dns 0.1 · bench-dns · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 22.8 ns ±0 | 24.1 ns | 24.6 ns | 36.4 ns | 43.8 M/s | - |

#### dns/codec_decode_reply_a4

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 47.4 ns ±0 | 47.4 ns | 48.3 ns | 56 ns | 21.1 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 350.4 ns ±0.5 | 374 ns | 400.7 ns | 501 ns | 2.9 M/s | - |

#### dns/codec_encode_query

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 10.6 ns ±0.1 | 10.3 ns | 10.3 ns | 12 ns | 94.5 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 160.8 ns ±0.8 | 180.3 ns | 207.4 ns | 412.3 ns | 6.2 M/s | - |

#### dns/local_udp_query

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 8,010.4 ns ±707.6 | 6,512 ns | 18,644 ns | 88,973 ns | 124.8 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · epoll | 10,580.9 ns ±421.3 | 8,837 ns | 12,172 ns | 14,487 ns | 94.5 K/s | - |

#### dns/singleflight_64

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 21,028.4 ns ±619.3 | 300.7 ns | 404.7 ns | 509.8 ns | 47.6 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · epoll | 427,704.7 ns ±13,779.8 | 5,744.8 ns | 24,397.5 ns | 28,869.6 ns | 2.3 K/s | - |

#### fs/direct_rand_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · direct · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 6,132.8 ns ±375.1 | 23,574 ns | 35,996 ns | 56,744 ns | 163.1 K/s | 667.9 MB/s |

#### fs/direct_rand_4k_qd16

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · direct · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 30,596.8 ns ±4,314.3 | 25,386 ns | 65,179 ns | 116,864 ns | 32.7 K/s | 2.1 GB/s |

#### fs/direct_rand_write_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · direct · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 33,750.6 ns ±1,478.4 | 34,383 ns | 73,815 ns | 89,845 ns | 29.6 K/s | 121.4 MB/s |

#### fs/open_close

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 416.3 ns ±4.5 | 614.7 ns | 2,077 ns | 2,551.3 ns | 2.4 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 623.7 ns ±0.9 | 932 ns | 2,690 ns | 3,081 ns | 1.6 M/s | - |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 857 ns ±2.6 | 1,157 ns | 2,665 ns | 2,990 ns | 1.2 M/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 5,754 ns ±1,136.6 | 18,123 ns | 26,809 ns | 31,077 ns | 173.8 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 6,569.2 ns ±1,303.8 | 3,867 ns | 9,588 ns | 19,065 ns | 152.2 K/s | - |

#### fs/rand_read_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 236.1 ns ±3.8 | 410.8 ns | 1,102 ns | 4,492.2 ns | 4.2 M/s | 17.4 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 370.7 ns ±5.5 | 738 ns | 2,234 ns | 5,693.7 ns | 2.7 M/s | 11 GB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 405.4 ns ±11.1 | 972 ns | 2,354.3 ns | 6,014.3 ns | 2.5 M/s | 10.1 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 10,898.3 ns ±334.7 | 17,031 ns | 35,485 ns | 43,350 ns | 91.8 K/s | 375.8 MB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 25,707.2 ns ±695.2 | 19,897 ns | 49,851 ns | 52,607 ns | 38.9 K/s | 159.3 MB/s |

#### fs/seq_read_1m

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 1.9 ms ±43,289 | 1.9 ms | 2.3 ms | 2.3 ms | 0.5 K/s | 35.6 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 1.9 ms ±49,030 | 1.9 ms | 2.2 ms | 2.2 ms | 0.5 K/s | 35.6 GB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 2.2 ms ±115,512 | 2.2 ms | 3.7 ms | 3.7 ms | 0.5 K/s | 30.4 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 4.9 ms ±67,463 | 4.9 ms | 5.9 ms | 5.9 ms | 0.2 K/s | 13.7 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 6.4 ms ±60,731 | 6.4 ms | 6.6 ms | 6.6 ms | 0.2 K/s | 10.5 GB/s |

#### fs/seq_write_1m

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 2.8 ms ±127,173 | 2.8 ms | 4 ms | 4 ms | 0.4 K/s | 23.7 GB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 3.6 ms ±418,165 | 3.6 ms | 4.5 ms | 4.5 ms | 0.3 K/s | 18.6 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 4.5 ms ±1,367,315 | 4.5 ms | 11 ms | 11 ms | 0.2 K/s | 14.9 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 4.9 ms ±271,487 | 4.9 ms | 9.2 ms | 9.2 ms | 0.2 K/s | 13.8 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 5.4 ms ±580,824 | 5.4 ms | 6 ms | 6 ms | 0.2 K/s | 12.4 GB/s |

#### fs/writev_batch

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 972.9 ns ±21.8 | 47,271.5 ns | 114,860.5 ns | 436,695 ns | 1 M/s | 16.8 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 6,112.1 ns ±1,577.2 | 85,827 ns | 316,280 ns | 731,460 ns | 163.6 K/s | 2.7 GB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 6,280.2 ns ±947 | 74,135 ns | 1.9 ms | 7.6 ms | 159.2 K/s | 2.6 GB/s |

#### mock/chaos_echo_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 2,729.5 ns ±7.4 | 2,865 ns | 3,837 ns | 4,168 ns | 366.4 K/s | 1.5 GB/s |

#### mock/tcp_echo_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 2,486.7 ns ±2.5 | 2,565 ns | 2,655 ns | 2,835 ns | 402.1 K/s | 1.6 GB/s |

#### mock/wake_storm

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 9.4 ns ±0 | 9.6 ns | 9.6 ns | 10.9 ns | 105.8 M/s | - |

#### net/tcp_conn_rate

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 18,260.7 ns ±429.9 | 38,450 ns | 120,230 ns | 167,446 ns | 54.8 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 19,515.8 ns ±156.8 | 26,248 ns | 33,250 ns | 36,257 ns | 51.2 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 24,276.9 ns ±147 | 28,171 ns | 37,719 ns | 38,240 ns | 41.2 K/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 25,021.3 ns ±107.8 | 27,631 ns | 2.1 ms | 2.1 ms | 40 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 26,429.1 ns ±151.1 | 42,668 ns | 54,820 ns | 105,553 ns | 37.8 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 32,072.2 ns ±1,600.3 | 29,204 ns | 60,060 ns | 81,299 ns | 31.2 K/s | - |

#### net/tcp_echo_64b

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 4,357.4 ns ±17.9 | 29,223 ns | 36,056 ns | 60,201 ns | 229.5 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 4,676.2 ns ±6.6 | 30,356 ns | 36,326 ns | 57,816 ns | 213.8 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 4,780.7 ns ±52.5 | 31,908 ns | 213,090 ns | 255,007 ns | 209.2 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 5,690.3 ns ±72.8 | 42,988 ns | 53,127 ns | 68,396 ns | 175.7 K/s | - |
| std | std · std · t0 · thread | 6,939.8 ns ±798.1 | 39,452 ns | 114,049 ns | 143,513 ns | 144.1 K/s | - |
| hio-throughput | hio_net 0.1 · bench · t1 · io_uring · throughput / page 4096B / interrupt / sq 2048 / blk 16 | 7,192.9 ns ±218.6 | 6,932 ns | 8,836 ns | 9,127 ns | 139 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 7,292.7 ns ±413.2 | 7,223 ns | 10,980 ns | 13,294 ns | 137.1 K/s | - |
| hio-napi | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / napi / busy 50us / cap napi / sq 1024 / blk 16 | 7,641.1 ns ±22.2 | 9,527 ns | 10,429 ns | 10,890 ns | 130.9 K/s | - |
| hio-latency | hio_net 0.1 · bench · t1 · io_uring · latency / page 4096B / sq_poll 1000us / cap sqpoll / sq 1024 / blk 16 | 13,115.4 ns ±2,814.3 | 6,451 ns | 11,851 ns | 22,301 ns | 76.2 K/s | - |
| hio-lowmem | hio_net 0.1 · bench · t1 · io_uring · low_memory / page 4096B / interrupt / sq 512 / blk 8 | 13,518.5 ns ±745.4 | 9,397 ns | 10,960 ns | 11,110 ns | 74 K/s | - |

#### net/tcp_echo_mesh

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · io_uring | 15,058.5 ns ±2,833.3 | 267,793 ns | 596,815.8 ns | 792,589.3 ns | 66.4 K/s | - |
| std | std · std · t0 · thread · multi-core mesh row is implemented for hio only | N/d | - | - | - | - | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll · multi-core mesh row is implemented for hio only | N/d | - | - | - | - | - |
| smol | smol 2.0 · bench-smol · t1 · epoll · multi-core mesh row is implemented for hio only | N/d | - | - | - | - | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · multi-core mesh row is implemented for hio only | N/d | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · multi-core mesh row is implemented for hio only | N/d | - | - | - | - | - |

#### net/tcp_echo_multi_64

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 51,956.1 ns ±4,249.8 | 35,162.7 ns | 83,653.2 ns | 194,122.9 ns | 19.2 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 174,264.7 ns ±15,459.8 | 2,557.2 ns | 6,120.9 ns | 7,124.9 ns | 5.7 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 272,337.8 ns ±1,532.4 | 25,447.9 ns | 29,113.2 ns | 29,765.8 ns | 3.7 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 295,275.6 ns ±827.3 | 26,443.3 ns | 29,697.4 ns | 31,513.5 ns | 3.4 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scene not implemented for compio | N/d | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scene not implemented for monoio | N/d | - | - | - | - | - |

#### net/tcp_pipe_64k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| smol | smol 2.0 · bench-smol · t1 · epoll | 5.6 ms ±151,088 | 5.6 ms | 6.5 ms | 6.5 ms | 0.2 K/s | 12.1 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 6.2 ms ±553,344 | 6.2 ms | 8.2 ms | 8.2 ms | 0.2 K/s | 10.8 GB/s |
| std | std · std · t0 · thread | 6.3 ms ±79,706 | 6.3 ms | 6.6 ms | 6.6 ms | 0.2 K/s | 10.6 GB/s |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 6.8 ms ±22,601 | 6.8 ms | 6.9 ms | 6.9 ms | 0.1 K/s | 9.8 GB/s |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 6.8 ms ±11,051 | 6.8 ms | 6.9 ms | 6.9 ms | 0.1 K/s | 9.8 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 7.1 ms ±8,958 | 7.1 ms | 7.1 ms | 7.1 ms | 0.1 K/s | 9.4 GB/s |

#### net/tcp_proxy_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 10,012 ns ±33.4 | 54,810 ns | 80,467 ns | 135,859 ns | 99.9 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 12,266.7 ns ±30.1 | 68,175 ns | 81,800 ns | 85,747 ns | 81.5 K/s | - |
| std | std · std · t0 · thread | 16,373.7 ns ±1,351.8 | 69,267 ns | 224,241 ns | 267,520 ns | 61.1 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 17,492.2 ns ±1,372.4 | 16,210 ns | 19,025 ns | 19,846 ns | 57.2 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scene not implemented for compio | N/d | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scene not implemented for monoio | N/d | - | - | - | - | - |

#### net/udp_batch_64

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 130,164.4 ns ±1,833 | 2,290.9 ns | 4,844.5 ns | 4,882.5 ns | 7.7 K/s | 491.7 K msg/s |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 227,380.9 ns ±1,715.5 | 3,549.6 ns | 3,634.2 ns | 3,676.1 ns | 4.4 K/s | 281.5 K msg/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 228,974.1 ns ±1,883.5 | 3,668.6 ns | 4,341.2 ns | 4,446.3 ns | 4.4 K/s | 279.5 K msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 230,996.3 ns ±880.7 | 3,740.4 ns | 4,610.8 ns | 5,124.2 ns | 4.3 K/s | 277.1 K msg/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scene not implemented for compio | N/d | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scene not implemented for monoio | N/d | - | - | - | - | - |

#### net/udp_managed_64

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-managed | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 81,628.1 ns ±486.6 | 2,539.3 ns | 2,611.3 ns | 2,637 ns | 12.3 K/s | 392 K msg/s |
| hio-classic | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 81,907.8 ns ±436.3 | 2,544.7 ns | 2,955.8 ns | 2,998.3 ns | 12.2 K/s | 390.7 K msg/s |

#### net/udp_pingpong

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 4,140.4 ns ±6.6 | 11,411 ns | 14,477 ns | 16,080 ns | 241.5 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 4,655.2 ns ±6.6 | 12,062 ns | 20,077 ns | 26,098 ns | 214.8 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 5,325.4 ns ±300.6 | 13,004 ns | 37,529 ns | 452,308 ns | 187.8 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 5,599.3 ns ±16.6 | 14,687 ns | 22,201 ns | 24,605 ns | 178.6 K/s | - |
| std | std · std · t0 · thread | 6,423.8 ns ±301.5 | 20,828 ns | 124,518 ns | 148,101 ns | 155.7 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 6,962.6 ns ±185.9 | 6,712 ns | 9,057 ns | 9,176 ns | 143.6 K/s | - |

#### net/uds_echo_64k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 2.8 ms ±8,476 | 2.8 ms | 3.1 ms | 3.1 ms | 0.4 K/s | 23.6 GB/s |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 2.9 ms ±1,112 | 2.9 ms | 2.9 ms | 2.9 ms | 0.3 K/s | 22.9 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 3 ms ±11,041 | 3 ms | 3 ms | 3 ms | 0.3 K/s | 22.3 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 3.1 ms ±12,111 | 3.1 ms | 3.3 ms | 3.3 ms | 0.3 K/s | 21.6 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 3.3 ms ±9,176 | 3.3 ms | 3.4 ms | 3.4 ms | 0.3 K/s | 20.3 GB/s |
| std | std · std · t0 · thread | 3.6 ms ±105,143 | 3.6 ms | 5 ms | 5 ms | 0.3 K/s | 18.4 GB/s |

#### queue/mpmc_round_b1024

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 8.7 ns ±0 | 8.8 ns | 9 ns | 10 ns | 115.2 M/s | 115.2 M msg/s |
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 8.9 ns ±0 | 9 ns | 9 ns | 10.2 ns | 112.8 M/s | 112.8 M msg/s |

#### queue/mpmc_seg_round

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 18.8 ns ±0 | 19.1 ns | 19.3 ns | 21.5 ns | 53.3 M/s | 53.3 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 23.4 ns ±0.1 | 23.3 ns | 23.5 ns | 27.3 ns | 42.6 M/s | 42.6 M msg/s |

#### queue/mpmc_seg_xthread4

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 3.6 ms ±375,308 | 3.6 ms | 6.3 ms | 6.3 ms | 0.3 K/s | 18 M msg/s |
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 3.9 ms ±505,826 | 3.9 ms | 5.3 ms | 5.3 ms | 0.3 K/s | 16.9 M msg/s |

#### queue/mpmc_xthread4_b1024

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 10.6 ms ±3,642,465 | 10.6 ms | 16.7 ms | 16.7 ms | 0.1 K/s | 6.2 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 15 ms ±2,555,603 | 15 ms | 31.7 ms | 31.7 ms | 0.1 K/s | 4.4 M msg/s |

#### queue/one_round

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-one | hio_queue 0.1 · default · t0 · none | 0.5 ns ±0 | 0.5 ns | 0.5 ns | 0.7 ns | 1,952 M/s | 1,952 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 8.7 ns ±0 | 8.8 ns | 8.9 ns | 10 ns | 115.3 M/s | 115.3 M msg/s |

#### queue/spsc_round_b1024

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-spsc | hio_queue 0.1 · default · t0 · none | 1.4 ns ±0 | 1.4 ns | 2.5 ns | 2.6 ns | 693.5 M/s | 693.5 M msg/s |
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 1.5 ns ±0 | 1.5 ns | 1.7 ns | 5.1 ns | 656.7 M/s | 656.7 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 8.7 ns ±0 | 8.8 ns | 10.3 ns | 10.8 ns | 115.5 M/s | 115.5 M msg/s |

#### queue/spsc_seg_round

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 1.4 ns ±0 | 1.4 ns | 1.4 ns | 2.1 ns | 726.7 M/s | 726.7 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 23.1 ns ±0.1 | 23.2 ns | 23.5 ns | 27.3 ns | 43.3 M/s | 43.3 M msg/s |

#### queue/spsc_seg_xthread

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 341,105 ns ±130,128 | 341,105 ns | 629,804 ns | 629,804 ns | 2.9 K/s | 192.1 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 2.3 ms ±884,291 | 2.3 ms | 4.7 ms | 4.7 ms | 0.4 K/s | 28.4 M msg/s |

#### queue/spsc_xthread_b1024

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 359,940 ns ±45,984 | 359,940 ns | 867,921 ns | 867,921 ns | 2.8 K/s | 182.1 M msg/s |
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 655,481 ns ±173,048 | 655,481 ns | 872,248 ns | 872,248 ns | 1.5 K/s | 100 M msg/s |
| hio-spsc | hio_queue 0.1 · default · t0 · none | 1.2 ms ±133,295 | 1.2 ms | 1.9 ms | 1.9 ms | 0.8 K/s | 55.5 M msg/s |

#### req/http_body_64k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 14,103.4 ns ±317.2 | 1.1 ms | 1.2 ms | 1.3 ms | 70.9 K/s | 4.6 GB/s |
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 14,882.5 ns ±950.8 | 1.1 ms | 1.2 ms | 1.3 ms | 67.2 K/s | 4.4 GB/s |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 19,002.8 ns ±1,371.1 | 1.1 ms | 1.1 ms | 2 ms | 52.6 K/s | 3.4 GB/s |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 19,312.4 ns ±1,604.2 | 969,435 ns | 1.3 ms | 10.1 ms | 51.8 K/s | 3.4 GB/s |

#### req/http_concurrent_16

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 1,847.3 ns ±129 | 78,355.4 ns | 98,397.7 ns | 208,818.1 ns | 541.3 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 3,436.6 ns ±62.7 | 73,485.9 ns | 184,045.3 ns | 207,453.8 ns | 291 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 3,930.7 ns ±142.7 | 75,294.2 ns | 152,204.4 ns | 206,828.3 ns | 254.4 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 7,385.5 ns ±56.8 | 67,188.7 ns | 1.1 ms | 1.3 ms | 135.4 K/s | - |

#### req/http_keepalive

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 8,776.5 ns ±269.1 | 1.1 ms | 1.2 ms | 1.2 ms | 113.9 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 9,107 ns ±366.7 | 1.1 ms | 1.2 ms | 2.1 ms | 109.8 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 11,636.6 ns ±2,079.6 | 1.1 ms | 1.1 ms | 1.1 ms | 85.9 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 13,506 ns ±481.1 | 936,295 ns | 1.2 ms | 2 ms | 74 K/s | - |

#### req/https_keepalive

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 9,772.3 ns ±603.5 | 1.1 ms | 1.2 ms | 1.4 ms | 102.3 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 9,891 ns ±1,299.8 | 1.1 ms | 1.3 ms | 3 ms | 101.1 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 9,969.6 ns ±213.9 | 1.1 ms | 1.3 ms | 1.4 ms | 100.3 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 14,436.4 ns ±1,543.3 | 1.1 ms | 1.4 ms | 1.4 ms | 69.3 K/s | - |

#### signal/recv_one

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_signal 0.1 · bench-signal · t1 · io_uring | 716.8 ns ±2.2 | 862 ns | 1,262.5 ns | 2,690 ns | 1.4 M/s | - |
| tokio | tokio 1.54 · bench-signal · t1 · epoll | 1,862.2 ns ±1 | 2,033 ns | 2,054 ns | 2,375 ns | 537 K/s | - |

#### slab/dense_insert_remove

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 0.8 ns ±0 | 0.8 ns | 0.8 ns | 1.2 ns | 1,225 M/s | - |
| hio-dense | hio_slab 0.1 · default · t0 · none | 1 ns ±0 | 1.1 ns | 1.1 ns | 1.1 ns | 956.5 M/s | - |

#### slab/dense_lookup_hot

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-dense | hio_slab 0.1 · default · t0 · none | 0.5 ns ±0 | 0.6 ns | 0.7 ns | 1.5 ns | 2,014.8 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 0.5 ns ±0 | 0.5 ns | 0.5 ns | 0.5 ns | 2,014.5 M/s | - |

#### slab/gen_insert_remove

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 0.8 ns ±0 | 0.8 ns | 0.8 ns | 1 ns | 1,236.6 M/s | - |
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 1 ns ±0 | 0.8 ns | 0.8 ns | 1 ns | 994.9 M/s | - |
| hio-gen | hio_slab 0.1 · default · t0 · none | 2.2 ns ±0 | 2.2 ns | 3.8 ns | 3.8 ns | 457.3 M/s | - |

#### slab/gen_lookup_hot

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 0.5 ns ±0 | 0.5 ns | 0.5 ns | 0.6 ns | 2,130.2 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 0.5 ns ±0 | 0.5 ns | 1 ns | 2.3 ns | 1,981.8 M/s | - |
| hio-gen | hio_slab 0.1 · default · t0 · none | 0.6 ns ±0 | 0.7 ns | 0.7 ns | 0.8 ns | 1,548.4 M/s | - |

#### slab/insert_remove

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 0.8 ns ±0 | 0.8 ns | 0.8 ns | 1 ns | 1,231.6 M/s | - |
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 1 ns ±0 | 1 ns | 1 ns | 1.2 ns | 992.9 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 2.8 ns ±0 | 2.8 ns | 2.9 ns | 3.2 ns | 360.3 M/s | - |

#### slab/lookup_hot

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 0.5 ns ±0 | 0.5 ns | 0.5 ns | 0.6 ns | 2,147.2 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 0.5 ns ±0 | 0.5 ns | 0.5 ns | 0.7 ns | 1,998.1 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 1 ns ±0 | 1.1 ns | 1.5 ns | 2.5 ns | 992.3 M/s | - |

#### spawn/blocking_batch64

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · io_uring | 48,317.8 ns ±1,078 | 690.6 ns | 2,307 ns | 2,858.4 ns | 20.7 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 122,643.3 ns ±7,128 | 1,910.7 ns | 2,263.7 ns | 2,292 ns | 8.2 K/s | - |

#### spawn/blocking_round

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · io_uring | 3,661.9 ns ±64 | 2,123 ns | 9,858 ns | 9,939 ns | 273.1 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 5,330 ns ±1,449.6 | 3,356 ns | 9,417 ns | 10,890 ns | 187.6 K/s | - |

#### spawn/done

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 26.6 ns ±0 | 27.9 ns | 31.4 ns | 39.3 ns | 37.6 M/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 74.3 ns ±0.1 | 75.9 ns | 79.4 ns | 84.5 ns | 13.5 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 122.9 ns ±5.1 | 120.2 ns | 124.7 ns | 143.7 ns | 8.1 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 150.4 ns ±0.2 | 226.1 ns | 251.9 ns | 594 ns | 6.7 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 275.8 ns ±0.1 | 345.8 ns | 350.8 ns | 380.8 ns | 3.6 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 3,685.9 ns ±668.4 | 2,695 ns | 3,827 ns | 3,847 ns | 271.3 K/s | - |

#### spawn/many_batch

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 1,818 ns ±6 | 29.1 ns | 43.8 ns | 55.7 ns | 550.1 K/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 2,849.1 ns ±151.2 | 42.3 ns | 47.3 ns | 2,587.4 ns | 351 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 3,879.8 ns ±5.9 | 60.4 ns | 68.3 ns | 108.3 ns | 257.7 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 7,417.4 ns ±2.2 | 123.8 ns | 134.9 ns | 155.1 ns | 134.8 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 9,749.4 ns ±28.9 | 155.4 ns | 171.9 ns | 192.5 ns | 102.6 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 28,536.1 ns ±2,394.8 | 231.5 ns | 268.9 ns | 273.3 ns | 35 K/s | - |

#### spawn/remote_wake

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio-mesh | hio-mesh · t1 · none | 3,040.7 ns ±154.8 | 1,713 ns | 3,807 ns | 5,260 ns | 328.9 K/s | - |

#### spawn/yield_rt

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 9.4 ns ±0 | 9.6 ns | 10.8 ns | 12.3 ns | 106.2 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 24.5 ns ±0 | 30.3 ns | 37.4 ns | 38.4 ns | 40.9 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 46.8 ns ±1.6 | 59.2 ns | 76 ns | 82.9 ns | 21.4 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 65.5 ns ±0.4 | 65.8 ns | 66.4 ns | 76.4 ns | 15.3 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 227 ns ±0 | 338.6 ns | 410.8 ns | 438.8 ns | 4.4 M/s | - |

#### sync/gate_round

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 0.2 ns ±0 | 0.3 ns | 0.3 ns | 0.5 ns | 4,581.7 M/s | - |

#### sync/mpsc_pair

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 6.2 ns ±0 | 7.4 ns | 10 ns | 12.8 ns | 161.4 M/s | 161.4 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 48.3 ns ±0.2 | 83.5 ns | 88.3 ns | 246.7 ns | 20.7 M/s | 20.7 M msg/s |

#### sync/mutex_lock

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 2 ns ±0 | 2.2 ns | 2.3 ns | 3.9 ns | 507.3 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 24.8 ns ±0 | 37.1 ns | 38.9 ns | 51.3 ns | 40.4 M/s | - |

#### sync/notify_pingpong

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 25.5 ns ±0 | 28.1 ns | 36.6 ns | 67.1 ns | 39.2 M/s | 39.2 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 127.7 ns ±0.1 | 200.4 ns | 204.1 ns | 264.3 ns | 7.8 M/s | 7.8 M msg/s |

#### sync/oneshot_rt

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 9.1 ns ±0 | 9.8 ns | 10.1 ns | 10.8 ns | 109.9 M/s | 109.9 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 27.7 ns ±0 | 41.2 ns | 51.7 ns | 138.9 ns | 36.2 M/s | 36.2 M msg/s |

#### sync/rwlock_read

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 1.7 ns ±0 | 1.8 ns | 1.9 ns | 2.2 ns | 603.9 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 23.8 ns ±0 | 36.3 ns | 53.9 ns | 98.7 ns | 41.9 M/s | - |

#### sync/rwlock_write

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 1.9 ns ±0 | 2 ns | 2 ns | 2.5 ns | 540 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 24.1 ns ±0 | 36.3 ns | 44.1 ns | 48.2 ns | 41.5 M/s | - |

#### sync/sem_round

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 2.6 ns ±0 | 2.8 ns | 6.4 ns | 13.9 ns | 381.7 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 27 ns ±0.1 | 40.9 ns | 51.2 ns | 60.6 ns | 37.1 M/s | - |

#### timer/arm_cancel

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 11.6 ns ±0 | 12.3 ns | 13 ns | 22.1 ns | 85.9 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 48 ns ±0 | 49.1 ns | 65.3 ns | 65.9 ns | 20.8 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 83 ns ±0.1 | 299 ns | 493.2 ns | 555.7 ns | 12.1 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 132 ns ±6 | 145.3 ns | 166.5 ns | 197.9 ns | 7.6 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 161.1 ns ±0.1 | 244.9 ns | 277.6 ns | 290.6 ns | 6.2 M/s | - |

#### timer/fire_batch

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| compio | compio 0.19 · bench-compio · t1 · io_uring | 55,624.9 ns ±49.1 | 867.8 ns | 1,002.1 ns | 1,026 ns | 18 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 56,946.4 ns ±474 | 900.7 ns | 2,073.8 ns | 2,318.5 ns | 17.6 K/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 1 ms ±3,917.2 | 15,777.7 ns | 31,377.2 ns | 31,413.2 ns | 1 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 1.1 ms ±22,757.2 | 16,845.3 ns | 32,462 ns | 32,496 ns | 0.9 K/s | - |

#### timer/fire_batch_virtual

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 38,098.2 ns ±38 | 38.1 ns | 45.2 ns | 48.2 ns | 26.2 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 227,500.9 ns ±205.6 | 228.2 ns | 233.5 ns | 236.7 ns | 4.4 K/s | - |

#### timer/timeout_ready

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| compio | compio 0.19 · bench-compio · t1 · io_uring | 1.4 ns ±0 | 1.5 ns | 1.5 ns | 1.7 ns | 690.5 M/s | - |
| hio | hio 0.1 · default · t1 · hio_exec | 3.1 ns ±0 | 3.3 ns | 3.4 ns | 4.8 ns | 325.9 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 23.6 ns ±0 | 31.9 ns | 32.4 ns | 58.5 ns | 42.4 M/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 30.9 ns ±0.5 | 28.2 ns | 28.2 ns | 45.2 ns | 32.3 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 33.4 ns ±0 | 52.1 ns | 104.9 ns | 158.6 ns | 30 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 52.8 ns ±0 | 67 ns | 72.8 ns | 160.8 ns | 18.9 M/s | - |

#### tls/echo_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 10,344.5 ns ±575.7 | 10,089 ns | 12,743 ns | 13,074 ns | 96.7 K/s | - |
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 10,493 ns ±506.1 | 9,307 ns | 10,849 ns | 15,799 ns | 95.3 K/s | - |

#### tls/handshake_full

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 209,954.5 ns ±594.1 | 220,364 ns | 230,112 ns | 235,171 ns | 4.8 K/s | - |
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 211,656.7 ns ±3,473.8 | 214,844 ns | 232,746 ns | 244,277 ns | 4.7 K/s | - |

#### tls/handshake_resume

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 209,532.4 ns ±3,668.4 | 216,326 ns | 283,709 ns | 301,572 ns | 4.8 K/s | - |
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 240,388.4 ns ±16,970 | 219,622 ns | 282,768 ns | 283,058 ns | 4.2 K/s | - |

#### tls/pipe_64k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 4.4 ms ±99,252 | 4.4 ms | 4.8 ms | 4.8 ms | 0.2 K/s | 3.8 GB/s |
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 1024 / blk 16 | 5.9 ms ±138,233 | 5.9 ms | 6.2 ms | 6.2 ms | 0.2 K/s | 2.8 GB/s |

### m2 (macos/aarch64, 12 wątków)

Odcisk palca `fee69f207e93cb19`

#### buf/alloc_free_1m

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| vec | std · std · t0 · none | 95.1 ns ±0.4 | 90.9 ns | 125 ns | 125 ns | 10.5 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 96.1 ns ±0.4 | 90.9 ns | 128.8 ns | 128.8 ns | 10.4 M/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 97.1 ns ±0.2 | 90.9 ns | 113.6 ns | 113.6 ns | 10.3 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 98.7 ns ±0.3 | 94.7 ns | 136.4 ns | 140.1 ns | 10.1 M/s | - |

#### buf/alloc_free_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| vec | std · std · t0 · none | 14.8 ns ±0.1 | 15.9 ns | 17.2 ns | 17.8 ns | 67.5 M/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 15 ns ±0.1 | 14.9 ns | 17.4 ns | 17.4 ns | 66.8 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 15.6 ns ±0.1 | 15.4 ns | 18 ns | 18 ns | 64.1 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 19.6 ns ±0.1 | 21.2 ns | 22.9 ns | 22.9 ns | 50.9 M/s | - |

#### buf/alloc_free_64b

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| vec | std · std · t0 · none | 9.7 ns ±0 | 10.9 ns | 14.6 ns | 17 ns | 102.6 M/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 10.1 ns ±0.1 | 10 ns | 11.3 ns | 11.7 ns | 99.2 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 10.5 ns ±0.1 | 11.3 ns | 12.6 ns | 13 ns | 95.1 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 19.7 ns ±0.1 | 21.2 ns | 24.5 ns | 24.5 ns | 50.7 M/s | - |

#### buf/alloc_free_64k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| vec | std · std · t0 · none | 94.1 ns ±0.4 | 90.9 ns | 109.8 ns | 121.3 ns | 10.6 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 94.3 ns ±0.6 | 98.5 ns | 136.4 ns | 140.2 ns | 10.6 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 94.6 ns ±0.6 | 98.5 ns | 121.2 ns | 125 ns | 10.6 M/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 94.7 ns ±0.5 | 90.9 ns | 109.8 ns | 113.6 ns | 10.6 M/s | - |

#### buf/clone_handle

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 3.8 ns ±0 | 3.8 ns | 5 ns | 5 ns | 264.4 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 3.9 ns ±0 | 3.9 ns | 5.2 ns | 5.4 ns | 256.8 M/s | - |
| vec | std · std · t0 · none | 63.1 ns ±0.6 | 65.1 ns | 91.1 ns | 93.8 ns | 15.8 M/s | 64.9 GB/s |

#### buf/fill

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| bytes | bytes 1.12 · bench-bytes · t0 · none | 36.4 ns ±0 | 35.7 ns | 43.1 ns | 44.6 ns | 27.5 M/s | 112.5 GB/s |
| vec | std · std · t0 · none | 36.4 ns ±0.2 | 35.7 ns | 49.1 ns | 52.1 ns | 27.4 M/s | 112.4 GB/s |
| hio-local | hio_buf 0.1 · default · t0 · none | 37 ns ±0.2 | 37.2 ns | 43.2 ns | 46.1 ns | 27 M/s | 110.8 GB/s |

#### buf/pool_1m

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 1.7 ns ±0 | 1.6 ns | 2.1 ns | 2.3 ns | 586.1 M/s | - |

#### buf/pool_4k

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wtórne metryki |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 10 ns ±0 | 10.4 ns | 12.1 ns | 12.5 ns | 99.8 M/s | - |

#### buf/pool_64b

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wtórne metryki |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 10 ns ±0 | 10.3 ns | 12 ns | 12.4 ns | 100.1 M/s | - |

#### buf/pool_64k

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wtórne metryki |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 10 ns ±0.1 | 11.1 ns | 14.4 ns | 14.4 ns | 100.1 M/s | - |

#### buf/split_view

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wtórne metryki |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 3.8 ns ±0 | 3.4 ns | 3.8 ns | 3.9 ns | 265.6 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 4.7 ns ±0.2 | 7 ns | 8.7 ns | 8.9 ns | 214.3 M/s | - |

#### chan/async_spsc_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wtórne metryki |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 14 ns ±0.2 | 24.9 ns | 34.2 ns | 89.7 ns | 71.6 M/s | 71.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 16.4 ns ±0.2 | 37.6 ns | 50.6 ns | 112.7 ns | 60.8 M/s | 60.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 23 ns ±0.4 | 42.6 ns | 50.2 ns | 239.6 ns | 43.4 M/s | 43.4 M msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 27.7 ns ±0.2 | 58.6 ns | 88.9 ns | 228.6 ns | 36.1 M/s | 36.1 M msg/s |
| async-channel | async-channel 2.5 · bench-chan · t1 · none | 39.5 ns ±0.3 | 86.5 ns | 129.8 ns | 298.1 ns | 25.3 M/s | 25.3 M msg/s |

#### chan/mpmc16_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wtórne metryki |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 41 ns ±3 | 8,729.2 ns | 13,059.9 ns | 13,578.1 ns | 24.4 M/s | 24.4 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 72.9 ns ±3.1 | 10,260.4 ns | 12,351.6 ns | 12,562.5 ns | 13.7 M/s | 13.7 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 110.9 ns ±23.1 | 10,093.8 ns | 13,768.3 ns | 14,169.3 ns | 9 M/s | 9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 490.1 ns ±48.7 | 16,450.5 ns | 408,492.2 ns | 540,453.1 ns | 2 M/s | 2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 548.5 ns ±60.7 | 11,229.2 ns | 17,260.4 ns | 17,817.7 ns | 1.8 M/s | 1.8 M msg/s |

#### chan/mpmc16_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wtórne metryki |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 19.4 ns ±0.6 | 2,926.2 ns | 4,305.6 ns | 4,506.1 ns | 51.6 M/s | 51.6 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 25.5 ns ±1.1 | 4,690.1 ns | 6,751.3 ns | 6,865.9 ns | 39.2 M/s | 39.2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 35.9 ns ±2.5 | 7,966.1 ns | 11,476.6 ns | 11,635.4 ns | 27.8 M/s | 27.8 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 146.4 ns ±40.9 | 11,031.3 ns | 17,033.8 ns | 17,065.1 ns | 6.8 M/s | 6.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 1,562.7 ns ±238.3 | 6,158.9 ns | 1.1 ms | 1.1 ms | 639.9 K/s | 639.7 K msg/s |

#### chan/mpmc2_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wtórne metryki |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 24.8 ns ±2 | 333.4 ns | 630.2 ns | 794.8 ns | 40.2 M/s | 40.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 26.2 ns ±2.6 | 330.1 ns | 631.6 ns | 633.8 ns | 38.2 M/s | 38.2 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 40.2 ns ±2.3 | 644.1 ns | 1,888.9 ns | 2,434 ns | 24.9 M/s | 24.9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 97.6 ns ±1.7 | 1,295.9 ns | 3,058.4 ns | 5,504.1 ns | 10.2 M/s | 10.2 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 131.9 ns ±20.6 | 1,515.6 ns | 4,140.6 ns | 4,369.9 ns | 7.6 M/s | 7.6 M msg/s |

#### chan/mpmc2_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wtórne metryki |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 10.1 ns ±0.1 | 141.2 ns | 409.4 ns | 2,342.7 ns | 98.9 M/s | 98.9 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 13.2 ns ±0.2 | 250 ns | 569.6 ns | 761 ns | 75.7 M/s | 75.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 15.2 ns ±0.8 | 210.9 ns | 453.9 ns | 502.5 ns | 65.6 M/s | 65.6 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 18.7 ns ±3.6 | 307.1 ns | 734.6 ns | 787.8 ns | 53.5 M/s | 53.5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 54.1 ns ±0.2 | 803.2 ns | 2,011.6 ns | 5,363.4 ns | 18.5 M/s | 18.5 M msg/s |

#### chan/mpmc4_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wtórne metryki |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 40.7 ns ±3.8 | 1,310.8 ns | 1,892.3 ns | 1,914.9 ns | 24.6 M/s | 24.6 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 67.8 ns ±0.8 | 2,482.7 ns | 3,954.8 ns | 4,875 ns | 14.8 M/s | 14.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 100.6 ns ±1.7 | 3,979.1 ns | 7,088.5 ns | 7,307.3 ns | 9.9 M/s | 9.9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 286.7 ns ±2.3 | 9,427 ns | 16,718.8 ns | 17,010.3 ns | 3.5 M/s | 3.5 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 556.9 ns ±85.8 | 6,177 ns | 26,552 ns | 41,895.8 ns | 1.8 M/s | 1.8 M msg/s |

#### chan/mpmc4_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wtórne metryki |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 12.7 ns ±0.3 | 429.3 ns | 714.9 ns | 751.6 ns | 79 M/s | 79 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 13.9 ns ±0.6 | 472.8 ns | 671.9 ns | 997.1 ns | 72 M/s | 72 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 17.4 ns ±0.8 | 578.1 ns | 1,086.3 ns | 1,230.6 ns | 57.5 M/s | 57.5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 49.6 ns ±0.5 | 1,852.1 ns | 3,475 ns | 3,808.4 ns | 20.2 M/s | 20.2 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 304.7 ns ±104.1 | 6,083.3 ns | 11,031.3 ns | 12,979.3 ns | 3.3 M/s | 3.3 M msg/s |

#### chan/mpmc8_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wtórne metryki |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 39.9 ns ±0.6 | 2,626.8 ns | 4,632 ns | 4,781.3 ns | 25 M/s | 25 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 62.7 ns ±1.9 | 4,135.4 ns | 5,932.3 ns | 6,716.2 ns | 15.9 M/s | 15.9 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 85.5 ns ±1.9 | 9,192.6 ns | 17,974 ns | 21,807.3 ns | 11.7 M/s | 11.7 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 326.5 ns ±21.1 | 5,911.5 ns | 9,166.6 ns | 9,640.6 ns | 3.1 M/s | 3.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 331.3 ns ±9.8 | 10,557.3 ns | 16,328.1 ns | 16,364.6 ns | 3 M/s | 3 M msg/s |

#### chan/mpmc8_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wtórne metryki |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 17 ns ±0.2 | 1,162.2 ns | 1,920.4 ns | 2,674.8 ns | 58.9 M/s | 58.9 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 19.7 ns ±0.7 | 1,415.8 ns | 2,165.8 ns | 2,191 ns | 50.7 M/s | 50.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 21.6 ns ±0.6 | 1,577.1 ns | 2,555.2 ns | 3,277.1 ns | 46.2 M/s | 46.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 47.7 ns ±3.3 | 5,307.3 ns | 8,481.8 ns | 9,192.7 ns | 21 M/s | 21 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 1,345.9 ns ±232.4 | 6,041.6 ns | 942,083.4 ns | 1.5 ms | 743 K/s | 743 K msg/s |

#### chan/mpsc16_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wtórne metryki |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 86.4 ns ±7 | 2,731.8 ns | 4,848.9 ns | 5,041.7 ns | 11.6 M/s | 11.6 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 87.7 ns ±2.3 | 2,679.7 ns | 4,471.4 ns | 4,489.6 ns | 11.4 M/s | 11.4 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 101.6 ns ±1.5 | 2,635.4 ns | 4,562.5 ns | 4,632.8 ns | 9.8 M/s | 9.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 943.5 ns ±120.8 | 2,481.8 ns | 4,919.3 ns | 304,906.3 ns | 1.1 M/s | 1.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 5,961.4 ns ±56.9 | 2,997.4 ns | 4,601.6 ns | 4,919.3 ns | 167.7 K/s | 167.5 K msg/s |
| std | std · std · t0 · none | 6,335.3 ns ±133.2 | 2,906.3 ns | 4,554.7 ns | 4,559.9 ns | 157.8 K/s | 157.7 K msg/s |

#### chan/mpsc16_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wtórne metryki |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 24.7 ns ±4 | 1,363.3 ns | 2,238.3 ns | 2,514.3 ns | 40.4 M/s | 40.4 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 32.8 ns ±0.4 | 2,862 ns | 4,244.8 ns | 4,276 ns | 30.5 M/s | 30.5 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 50 ns ±2.8 | 2,640.6 ns | 4,510.4 ns | 4,552.1 ns | 20 M/s | 20 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 76.7 ns ±0.1 | 2,734.4 ns | 4,520.9 ns | 4,541.6 ns | 13 M/s | 13 M msg/s |
| std | std · std · t0 · none | 96.6 ns ±13.4 | 2,713.6 ns | 4,460.9 ns | 4,497.4 ns | 10.4 M/s | 10.4 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 111.3 ns ±18.3 | 2,500 ns | 5,255.2 ns | 6,213.6 ns | 9 M/s | 9 M msg/s |

#### chan/mpsc1_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wtórne metryki |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 27 ns ±0.8 | 173.4 ns | 403.2 ns | 1,215.1 ns | 37 M/s | 37 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 38.9 ns ±0.4 | 211.5 ns | 533.7 ns | 998.4 ns | 25.7 M/s | 25.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 44.7 ns ±1 | 271.7 ns | 1,032.6 ns | 1,038 ns | 22.4 M/s | 22.4 M msg/s |
| std | std · std · t0 · none | 51.4 ns ±0.7 | 310.4 ns | 3,216.7 ns | 3,950 ns | 19.4 M/s | 19.4 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 57.2 ns ±0.6 | 372.7 ns | 562.5 ns | 578.7 ns | 17.5 M/s | 17.5 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 86.1 ns ±6 | 413.2 ns | 850.7 ns | 1,149.3 ns | 11.6 M/s | 11.6 M msg/s |

#### chan/mpsc1_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wtórne metryki |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 9 ns ±0.1 | 96.8 ns | 958.7 ns | 1,028.5 ns | 110.6 M/s | 110.6 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 9.5 ns ±0 | 89.6 ns | 257.9 ns | 2,071.9 ns | 105.4 M/s | 105.4 M msg/s |
| std | std · std · t0 · none | 9.9 ns ±0.3 | 102.9 ns | 178.9 ns | 227.5 ns | 101.1 M/s | 101.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 10.1 ns ±0.8 | 62.9 ns | 190.4 ns | 250 ns | 99.2 M/s | 99.2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 13.4 ns ±0.3 | 90.5 ns | 401.7 ns | 872.2 ns | 74.5 M/s | 74.5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 36.9 ns ±0.6 | 279.7 ns | 584.8 ns | 631 ns | 27.1 M/s | 27.1 M msg/s |

#### chan/mpsc2_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 39.6 ns ±1.8 | 328.5 ns | 1,216.3 ns | 1,258 ns | 25.3 M/s | 25.3 M msg/s |
| std | std · std · t0 · none | 46.2 ns ±0.2 | 392 ns | 1,659.1 ns | 2,047.4 ns | 21.6 M/s | 21.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 51.7 ns ±2.5 | 462.5 ns | 1,793.8 ns | 1,852.1 ns | 19.3 M/s | 19.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 53.7 ns ±3.5 | 354.2 ns | 740.7 ns | 1,400.5 ns | 18.6 M/s | 18.6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 90.6 ns ±0.5 | 673.6 ns | 1,236.2 ns | 1,333.3 ns | 11 M/s | 11 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 118.6 ns ±21.2 | 687.5 ns | 2,859.4 ns | 3,432.4 ns | 8.4 M/s | 8.4 M msg/s |

#### chan/mpsc2_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 9.9 ns ±0.2 | 120.4 ns | 213.8 ns | 970 ns | 100.9 M/s | 100.9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 10.2 ns ±0.3 | 86.3 ns | 278.1 ns | 289.5 ns | 97.8 M/s | 97.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 10.5 ns ±0.3 | 102.9 ns | 527.8 ns | 727.9 ns | 95.1 M/s | 95.1 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 37.6 ns ±1.5 | 317.3 ns | 995.2 ns | 1,248.4 ns | 26.6 M/s | 26.6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 48 ns ±0.4 | 410.4 ns | 866.7 ns | 1,100 ns | 20.9 M/s | 20.9 M msg/s |
| std | std · std · t0 · none | 48.2 ns ±0.3 | 400 ns | 993.8 ns | 1,043.8 ns | 20.7 M/s | 20.7 M msg/s |

#### chan/mpsc4_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 76.7 ns ±1.9 | 1,493.1 ns | 2,097.3 ns | 2,340.3 ns | 13 M/s | 13 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 84.7 ns ±5.5 | 1,128.5 ns | 2,343.8 ns | 2,864.6 ns | 11.8 M/s | 11.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 105.6 ns ±2.1 | 1,473.9 ns | 4,031.2 ns | 1.3 ms | 9.5 M/s | 9.5 M msg/s |
| std | std · std · t0 · none | 116.6 ns ±2.9 | 1,781.3 ns | 3,796.9 ns | 4,171.9 ns | 8.6 M/s | 8.6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 207.9 ns ±4.1 | 3,364.5 ns | 6,135.3 ns | 6,510.3 ns | 4.8 M/s | 4.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 894.8 ns ±80.4 | 3,937.5 ns | 7,968.8 ns | 8,968.8 ns | 1.1 M/s | 1.1 M msg/s |

#### chan/mpsc4_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 10.7 ns ±0.3 | 168.5 ns | 473.7 ns | 98,518.6 ns | 93.7 M/s | 93.7 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 28.3 ns ±3.1 | 506.9 ns | 781.3 ns | 1,067.1 ns | 35.3 M/s | 35.3 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 31 ns ±3.3 | 575.5 ns | 882.8 ns | 916.7 ns | 32.3 M/s | 32.3 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 37.9 ns ±0.7 | 737.8 ns | 1,206.6 ns | 1,859.4 ns | 26.4 M/s | 26.4 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 47.8 ns ±0.5 | 741.7 ns | 1,620.8 ns | 2,118.8 ns | 20.9 M/s | 20.9 M msg/s |
| std | std · std · t0 · none | 107.4 ns ±4.5 | 1,807.3 ns | 4,000 ns | 4,739.6 ns | 9.3 M/s | 9.3 M msg/s |

#### chan/mpsc8_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 106.6 ns ±6.3 | 3,619.8 ns | 5,171.9 ns | 5,526 ns | 9.4 M/s | 9.4 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 120.1 ns ±1.8 | 3,416.6 ns | 5,510.4 ns | 5,578.1 ns | 8.3 M/s | 8.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 128.5 ns ±1.3 | 3,229.1 ns | 5,458.4 ns | 6,062.5 ns | 7.8 M/s | 7.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 839.4 ns ±166.9 | 2,953.1 ns | 4,942.6 ns | 6,135.4 ns | 1.2 M/s | 1.2 M msg/s |
| std | std · std · t0 · none | 884.2 ns ±35.6 | 3,807.4 ns | 5,515.6 ns | 6,171.9 ns | 1.1 M/s | 1.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 1,803.1 ns ±55.1 | 3,557.3 ns | 5,333.4 ns | 6,234.4 ns | 554.6 K/s | 554.6 K msg/s |

#### chan/mpsc8_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 24.3 ns ±2.3 | 950 ns | 2,367.7 ns | 236,981.3 ns | 41.2 M/s | 41.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 33.4 ns ±0.4 | 1,262.1 ns | 1,743 ns | 1,911.5 ns | 30 M/s | 30 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 46.9 ns ±2.5 | 1,625 ns | 3,114.6 ns | 3,164.1 ns | 21.3 M/s | 21.3 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 50.9 ns ±1.8 | 1,658.9 ns | 2,739.6 ns | 3,023.4 ns | 19.7 M/s | 19.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 62.7 ns ±0.4 | 1,627.6 ns | 2,786.4 ns | 2,890.6 ns | 16 M/s | 16 M msg/s |
| std | std · std · t0 · none | 75.5 ns ±1.3 | 3,885.5 ns | 5,942.8 ns | 6,119.8 ns | 13.2 M/s | 13.2 M msg/s |

#### chan/multiplex4

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 6.9 ns ±0.2 | 147.6 ns | 168.1 ns | 203.1 ns | 145.9 M/s | 145.9 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 12.3 ns ±0.5 | 305.2 ns | 576.6 ns | 601.6 ns | 81.4 M/s | 81.4 M msg/s |

#### chan/oneshot_rt

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| tokio | tokio 1.54 · bench-tokio · t1 · none | 575.9 ns ±3.9 | 521 ns | 708.5 ns | 2,271 ns | 1.7 M/s | 1.7 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 576.4 ns ±5 | 542 ns | 687.5 ns | 1,896 ns | 1.7 M/s | 1.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 584 ns ±5.4 | 542 ns | 708.5 ns | 2,875 ns | 1.7 M/s | 1.7 M msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 623.4 ns ±6.7 | 583.5 ns | 667 ns | 2,396 ns | 1.6 M/s | 1.6 M msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 699.4 ns ±11.8 | 666.5 ns | 812.5 ns | 2,354 ns | 1.4 M/s | 1.4 M msg/s |

#### chan/rt_mpmc4_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 17.4 ns ±0.1 | 40.2 ns | 43.9 ns | 49.1 ns | 57.6 M/s | 57.6 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 33.7 ns ±0.4 | 80.4 ns | 101.2 ns | 276.8 ns | 29.7 M/s | 29.7 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 55.1 ns ±0.8 | 169.3 ns | 190.1 ns | 372.4 ns | 18.2 M/s | 18.2 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none · tokio mpsc receiver is not cloneable | N/D | - | - | - | - | - |

#### chan/rt_mpsc4_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 14 ns ±0 | 28.4 ns | 31.8 ns | 37.6 ns | 71.4 M/s | 71.4 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 21.6 ns ±0.1 | 46.4 ns | 58.7 ns | 186.5 ns | 46.2 M/s | 46.2 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 27.4 ns ±0.4 | 59 ns | 74.1 ns | 151.6 ns | 36.5 M/s | 36.5 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 43.6 ns ±0.7 | 108.4 ns | 187.5 ns | 606.3 ns | 23 M/s | 23 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 44.5 ns ±0.5 | 120.8 ns | 145.9 ns | 277.1 ns | 22.5 M/s | 22.5 M msg/s |

#### chan/rt_multiplex4

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 17.5 ns ±0 | 40.9 ns | 46.1 ns | 53.6 ns | 57.3 M/s | 57.3 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 30.1 ns ±0.2 | 87.2 ns | 220.1 ns | 238.3 ns | 33.2 M/s | 33.2 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 45.4 ns ±0.4 | 191.7 ns | 385.4 ns | 400 ns | 22 M/s | 22 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 145.4 ns ±1.2 | 510.5 ns | 635.5 ns | 2,323 ns | 6.9 M/s | 6.9 M msg/s |

#### chan/rt_oneshot

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 71.6 ns ±0.1 | 77.4 ns | 101.2 ns | 116.1 ns | 14 M/s | 14 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 567.9 ns ±7.3 | 541.5 ns | 687.5 ns | 2,291.5 ns | 1.8 M/s | 1.8 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 629.1 ns ±7.1 | 583.5 ns | 1,021 ns | 2,479 ns | 1.6 M/s | 1.6 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 923.1 ns ±9.4 | 916.5 ns | 1,104.5 ns | 2,750 ns | 1.1 M/s | 1.1 M msg/s |

#### chan/rt_select4_rr

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 30.3 ns ±0.5 | 83.3 ns | 126.3 ns | 296.9 ns | 33 M/s | 33 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 32.2 ns ±0.1 | 80.7 ns | 89.8 ns | 97.7 ns | 31.1 M/s | 31.1 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 45 ns ±0.2 | 189.6 ns | 268.8 ns | 558.4 ns | 22.2 M/s | 22.2 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 144.4 ns ±0.7 | 520.8 ns | 604.3 ns | 1,833.3 ns | 6.9 M/s | 6.9 M msg/s |

#### chan/rt_spsc_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 10.7 ns ±0 | 19.1 ns | 20.8 ns | 22.6 ns | 93.3 M/s | 93.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 13.8 ns ±0.1 | 23.4 ns | 30.8 ns | 82.2 ns | 72.7 M/s | 72.7 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 23.2 ns ±0.2 | 42.6 ns | 55.9 ns | 114.6 ns | 43.1 M/s | 43.1 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 39.8 ns ±0.5 | 80.2 ns | 149 ns | 232.4 ns | 25.1 M/s | 25.1 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 40.4 ns ±0.3 | 88.4 ns | 120 ns | 276.7 ns | 24.8 M/s | 24.8 M msg/s |

#### chan/select4_bias

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 38.5 ns ±1.9 | 812.5 ns | 1,281.3 ns | 1,286.5 ns | 26 M/s | 26 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 39.7 ns ±1.6 | 1,335 ns | 2,289.9 ns | 2,493 ns | 25.2 M/s | 25.2 M msg/s |

#### chan/select4_rand

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 37.6 ns ±2.8 | 796.9 ns | 890.6 ns | 902.8 ns | 26.6 M/s | 26.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 135.6 ns ±0.1 | 2,718.8 ns | 6,083.4 ns | 7,442.8 ns | 7.4 M/s | 7.4 M msg/s |

#### chan/select4_rr

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 52.8 ns ±1.3 | 1,192.8 ns | 1,494.8 ns | 1,557.3 ns | 18.9 M/s | 18.9 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 67 ns ±1.7 | 1,413.2 ns | 4,222.3 ns | 5,111.1 ns | 14.9 M/s | 14.9 M msg/s |

#### chan/spsc_b100

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 12.5 ns ±0.2 | 71.4 ns | 419.8 ns | 618.2 ns | 79.7 M/s | 79.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 16.1 ns ±0.2 | 111.1 ns | 543.7 ns | 679.9 ns | 62.1 M/s | 62.1 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 27.4 ns ±0.4 | 193.7 ns | 470.7 ns | 786 ns | 36.5 M/s | 36.5 M msg/s |
| std | std · std · t0 · none | 51.5 ns ±1.4 | 416.7 ns | 3,337.5 ns | 5,295.9 ns | 19.4 M/s | 19.4 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 57.8 ns ±0.1 | 358.8 ns | 592.6 ns | 664.4 ns | 17.3 M/s | 17.3 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 98.4 ns ±8.5 | 420.5 ns | 2,162.9 ns | 2,223.5 ns | 10.2 M/s | 10.2 M msg/s |

#### chan/spsc_one

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 69.1 ns ±0.8 | 788.9 ns | 1,575 ns | 3,033.3 ns | 14.5 M/s | 14.5 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 98 ns ±0.9 | 712.1 ns | 5,412.9 ns | 13,674.3 ns | 10.2 M/s | 10.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 118.2 ns ±1.4 | 1,361.1 ns | 7,967.7 ns | 8,143.6 ns | 8.5 M/s | 8.5 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 127.4 ns ±8.9 | 802 ns | 3,218.8 ns | 3,250 ns | 7.9 M/s | 7.9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 1,354.8 ns ±5.5 | 3,916 ns | 8,208 ns | 8,583 ns | 738.1 K/s | 738.1 K msg/s |
| std | std · std · t0 · none | 3,834.2 ns ±19.3 | 5,750 ns | 9,792 ns | 10,500 ns | 260.8 K/s | 260.8 K msg/s |

#### chan/spsc_unbounded

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 7.6 ns ±0.1 | 48.6 ns | 203 ns | 217.7 ns | 132 M/s | 132 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 9.2 ns ±0.1 | 90.6 ns | 283.6 ns | 323 ns | 108.4 M/s | 108.4 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 9.3 ns ±0 | 96.5 ns | 507.7 ns | 721.8 ns | 107.6 M/s | 107.6 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 10 ns ±0.2 | 62.9 ns | 272.9 ns | 296.3 ns | 99.6 M/s | 99.6 M msg/s |
| std | std · std · t0 · none | 11.7 ns ±0.8 | 118.2 ns | 356.6 ns | 831.9 ns | 85.5 M/s | 85.5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 25.4 ns ±0.3 | 202.1 ns | 325 ns | 346.9 ns | 39.4 M/s | 39.4 M msg/s |

#### chan/wg10k

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire-inline | crossfire 3.1 · bench-chan · t0 · none | 35,673.5 ns ±13.5 | 3.5 ns | 4.6 ns | 4.8 ns | 28 K/s | - |
| hio-chan-inline | hio_chan 0.1 · bench-hiochan · t0 · none | 36,190.3 ns ±29.2 | 3.6 ns | 4.6 ns | 4.9 ns | 27.6 K/s | - |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 54,077.4 ns ±74.7 | 5.4 ns | 7.2 ns | 7.3 ns | 18.5 K/s | - |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 58,801.5 ns ±334.8 | 6.5 ns | 8.3 ns | 8.6 ns | 17 K/s | - |

#### dns/cache_hit

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio-table | tokio 1.54 · bench-dns · t1 · kqueue | 5.7 ns ±0 | 6.2 ns | 8.3 ns | 8.3 ns | 175.6 M/s | - |
| hio | hio_dns 0.1 · bench-dns · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 14.9 ns ±0 | 15.9 ns | 20.8 ns | 22.1 ns | 67.1 M/s | - |

#### dns/codec_decode_reply_a4

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 89.7 ns ±0.2 | 90.3 ns | 121.5 ns | 135.4 ns | 11.2 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 414.9 ns ±1.2 | 416.7 ns | 541.7 ns | 597 ns | 2.4 M/s | - |

#### dns/codec_encode_query

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 23.1 ns ±0.1 | 23.7 ns | 31.3 ns | 31.3 ns | 43.4 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 263.3 ns ±0.5 | 291.5 ns | 385.5 ns | 437.5 ns | 3.8 M/s | - |

#### dns/local_udp_query

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 34,104.4 ns ±983.6 | 31,750 ns | 58,959 ns | 60,917 ns | 29.3 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · kqueue | 80,086.5 ns ±7,547.6 | 72,792 ns | 123,208 ns | 127,541 ns | 12.5 K/s | - |

#### dns/singleflight_64

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 48,808.2 ns ±3,166 | 853.5 ns | 1,350.3 ns | 1,477.2 ns | 20.5 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · kqueue | 5.4 ms ±1,516,223.6 | 66,688.8 ns | 86,621.1 ns | 88,825.5 ns | 0.2 K/s | - |

#### fs/direct_rand_4k

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · kqueue · direct · balanced / page 16384B / interrupt / sq 512 / blk 8 | 8,361.9 ns ±25.2 | 37,084 ns | 60,875 ns | 61,042 ns | 119.6 K/s | 489.8 MB/s |

#### fs/direct_rand_4k_qd16

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · kqueue · direct · balanced / page 16384B / interrupt / sq 512 / blk 8 | 24,336.8 ns ±54.3 | 55,583 ns | 82,084 ns | 83,125 ns | 41.1 K/s | 2.7 GB/s |

#### fs/direct_rand_write_4k

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · kqueue · direct · balanced / page 16384B / interrupt / sq 512 / blk 8 | 152,740.8 ns ±1,858 | 95,916 ns | 155,292 ns | 377,334 ns | 6.5 K/s | 26.8 MB/s |

#### fs/open_close

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 6,832.9 ns ±14.3 | 13,167 ns | 13,875 ns | 14,792 ns | 146.4 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · kqueue | 14,240.2 ns ±25.1 | 21,958 ns | 24,208 ns | 24,667 ns | 70.2 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · kqueue | 15,501.7 ns ±82.7 | 21,667 ns | 24,958 ns | 26,000 ns | 64.5 K/s | - |
| hio | hio_fs 0.1 · bench · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 16,454.2 ns ±86.7 | 23,583 ns | 32,417 ns | 36,750 ns | 60.8 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · kqueue | 16,600.1 ns ±57.6 | 36,375 ns | 39,625 ns | 39,709 ns | 60.2 K/s | - |

#### fs/rand_read_4k

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 805.4 ns ±0.7 | 7,375 ns | 9,833.5 ns | 22,500 ns | 1.2 M/s | 5.1 GB/s |
| compio | compio 0.19 · bench-compio · t1 · kqueue | 6,763.1 ns ±31.9 | 33,250 ns | 49,333 ns | 55,750 ns | 147.9 K/s | 605.6 MB/s |
| hio | hio_fs 0.1 · bench · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 7,857.5 ns ±25.8 | 41,542 ns | 61,875 ns | 62,458 ns | 127.3 K/s | 521.3 MB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · kqueue | 14,712.4 ns ±56.8 | 56,958 ns | 64,750 ns | 74,208 ns | 68 K/s | 278.4 MB/s |
| smol | smol 2.0 · bench-smol · t1 · kqueue | 32,738.9 ns ±60.7 | 48,417 ns | 69,250 ns | 71,625 ns | 30.5 K/s | 125.1 MB/s |

#### fs/seq_read_1m

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 3.2 ms ±17,791 | 3.2 ms | 3.2 ms | 3.2 ms | 0.3 K/s | 21.2 GB/s |
| compio | compio 0.19 · bench-compio · t1 · kqueue | 3.6 ms ±12,125 | 3.6 ms | 3.7 ms | 3.7 ms | 0.3 K/s | 18.6 GB/s |
| hio | hio_fs 0.1 · bench · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 3.7 ms ±18,250 | 3.7 ms | 3.8 ms | 3.8 ms | 0.3 K/s | 17.9 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · kqueue | 4.9 ms ±51,834 | 4.9 ms | 5.3 ms | 5.3 ms | 0.2 K/s | 13.6 GB/s |
| smol | smol 2.0 · bench-smol · t1 · kqueue | 6.4 ms ±13,666 | 6.4 ms | 6.5 ms | 6.5 ms | 0.2 K/s | 10.5 GB/s |

#### fs/seq_write_1m

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio | tokio 1.54 · bench-tokio · t1 · kqueue | 8.2 ms ±83,875 | 8.2 ms | 12.3 ms | 12.3 ms | 0.1 K/s | 8.2 GB/s |
| std | std · std · t0 · thread | 8.9 ms ±35,000 | 8.9 ms | 33.1 ms | 33.1 ms | 0.1 K/s | 7.6 GB/s |
| compio | compio 0.19 · bench-compio · t1 · kqueue | 9 ms ±25,417 | 9 ms | 48.7 ms | 48.7 ms | 0.1 K/s | 7.5 GB/s |
| hio | hio_fs 0.1 · bench · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 9 ms ±17,125 | 9 ms | 36 ms | 36 ms | 0.1 K/s | 7.5 GB/s |
| smol | smol 2.0 · bench-smol · t1 · kqueue | 9.6 ms ±178,875 | 9.6 ms | 37 ms | 37 ms | 0.1 K/s | 7 GB/s |

#### fs/writev_batch

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 1,952 ns ±10.2 | 87,375 ns | 121,792 ns | 936,167 ns | 512.3 K/s | 8.4 GB/s |
| hio | hio_fs 0.1 · bench · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 8,656.4 ns ±20.6 | 101,334 ns | 134,375 ns | 835,041 ns | 115.5 K/s | 1.9 GB/s |
| compio | compio 0.19 · bench-compio · t1 · kqueue | 8,917.5 ns ±17.5 | 93,167 ns | 115,875 ns | 827,750 ns | 112.1 K/s | 1.8 GB/s |

#### mock/chaos_echo_4k

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 2,375 ns ±2 | 2,541 ns | 3,667 ns | 3,833 ns | 421.1 K/s | 1.7 GB/s |

#### mock/tcp_echo_4k

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 2,099.9 ns ±2.6 | 2,208 ns | 2,542 ns | 7,125 ns | 476.2 K/s | 2 GB/s |

#### mock/wake_storm

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 4.4 ns ±0 | 4.4 ns | 5.3 ns | 5.3 ns | 226.2 M/s | - |

#### net/tcp_conn_rate

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 66,834.2 ns ±478.9 | 89,958 ns | 99,500 ns | 101,625 ns | 15 K/s | - |
| hio | hio_net 0.1 · bench · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 76,738.2 ns ±2,469.7 | 78,750 ns | 121,084 ns | 171,667 ns | 13 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · kqueue | 77,902.6 ns ±673.9 | 109,458 ns | 127,291 ns | 127,667 ns | 12.8 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · kqueue | 81,607.5 ns ±804.5 | 116,167 ns | 138,458 ns | 140,167 ns | 12.3 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · kqueue | 90,784.6 ns ±582.2 | 139,583 ns | 184,542 ns | 205,375 ns | 11 K/s | - |

#### net/tcp_echo_64b

| Implementacja | Metadane | Czas pojedynczego przebiegu | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 20,306.3 ns ±140.1 | 94,417 ns | 123,042 ns | 155,875 ns | 49.2 K/s | - |
| hio-lowmem | hio_net 0.1 · bench · t1 · kqueue · low_memory / page 16384B / interrupt / sq 256 / blk 4 | 21,394.2 ns ±74.8 | 21,583 ns | 34,083 ns | 37,625 ns | 46.7 K/s | - |
| hio-throughput | hio_net 0.1 · bench · t1 · kqueue · throughput / page 16384B / interrupt / sq 1024 / blk 8 | 21,718.8 ns ±71 | 21,792 ns | 30,667 ns | 31,542 ns | 46 K/s | - |
| hio-latency | hio_net 0.1 · bench · t1 · kqueue · latency / page 16384B / interrupt / sq 512 / blk 8 | 21,725.7 ns ±81.4 | 22,000 ns | 31,417 ns | 41,625 ns | 46 K/s | - |
| hio | hio_net 0.1 · bench · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 21,921.8 ns ±109.3 | 22,250 ns | 33,083 ns | 35,125 ns | 45.6 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · kqueue | 21,969 ns ±142.8 | 108,083 ns | 122,333 ns | 122,416 ns | 45.5 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · kqueue | 22,191.6 ns ±127.7 | 117,875 ns | 180,458 ns | 228,541 ns | 45.1 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · kqueue | 23,068.6 ns ±93.5 | 144,542 ns | 174,916 ns | 197,875 ns | 43.3 K/s | - |
| hio-napi | hio_net 0.1 · bench · t1 · kqueue · NAPI requires Linux | Nie dotyczy | - | - | - | - | - |

#### net/tcp_echo_mesh

| Implementacja | Metadane | Czas pojedynczego przebiegu | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · kqueue | 51,635.5 ns ±375 | 86,135.5 ns | 112,531.3 ns | 119,604 ns | 19.4 K/s | - |
| std | std · std · t0 · thread · multi-core mesh row is implemented for hio only | Nie dotyczy | - | - | - | - | - |
| tokio | tokio 1.54 · bench-tokio · t1 · kqueue · multi-core mesh row is implemented for hio only | Nie dotyczy | - | - | - | - | - |
| smol | smol 2.0 · bench-smol · t1 · kqueue · multi-core mesh row is implemented for hio only | Nie dotyczy | - | - | - | - | - |
| compio | compio 0.19 · bench-compio · t1 · kqueue · multi-core mesh row is implemented for hio only | Nie dotyczy | - | - | - | - | - |

#### net/tcp_echo_multi_64

| Implementacja | Metadane | Czas pojedynczego przebiegu | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 312,557.8 ns ±12,782 | 5,061.8 ns | 11,548.8 ns | 11,830.7 ns | 3.2 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · kqueue | 477,669 ns ±5,794.3 | 35,633.5 ns | 44,651 ns | 48,580.1 ns | 2.1 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · kqueue | 584,994.2 ns ±4,588.6 | 40,083.3 ns | 55,915.4 ns | 57,934.9 ns | 1.7 K/s | - |
| std | std · std · t0 · thread | 596,420.8 ns ±9,598.9 | 48,657.6 ns | 76,605.5 ns | 217,536.5 ns | 1.7 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · kqueue · scene not implemented for compio | Nie dotyczy | - | - | - | - | - |

#### net/tcp_pipe_64k

| Implementacja | Metadane | Czas pojedynczego przebiegu | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 8.7 ms ±369,750 | 8.7 ms | 11.7 ms | 11.7 ms | 0.1 K/s | 7.7 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · kqueue | 8.7 ms ±248,916 | 8.7 ms | 11.2 ms | 11.2 ms | 0.1 K/s | 7.7 GB/s |
| compio | compio 0.19 · bench-compio · t1 · kqueue | 8.8 ms ±199,000 | 8.8 ms | 13.5 ms | 13.5 ms | 0.1 K/s | 7.6 GB/s |
| smol | smol 2.0 · bench-smol · t1 · kqueue | 8.8 ms ±283,917 | 8.8 ms | 9.3 ms | 9.3 ms | 0.1 K/s | 7.6 GB/s |
| hio | hio_net 0.1 · bench · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 8.8 ms ±75,333 | 8.8 ms | 8.9 ms | 8.9 ms | 0.1 K/s | 7.6 GB/s |

#### net/tcp_proxy_4k

| Implementacja | Metadane | Czas pojedynczego przebiegu | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 42,393.7 ns ±96.4 | 155,584 ns | 186,917 ns | 216,708 ns | 23.6 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · kqueue | 44,657.1 ns ±307.9 | 175,500 ns | 211,833 ns | 256,334 ns | 22.4 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · kqueue | 48,782.2 ns ±359.4 | 218,583 ns | 353,584 ns | 370,125 ns | 20.5 K/s | - |
| hio | hio_net 0.1 · bench · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 49,050.1 ns ±452.3 | 50,792 ns | 123,375 ns | 163,375 ns | 20.4 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · kqueue · scene not implemented for compio | Nie dotyczy | - | - | - | - | - |

#### net/udp_batch_64

| Implementacja | Metadane | Czas pojedynczego przebiegu | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 492,040.8 ns ±8,058.8 | 7,930.3 ns | 14,854.2 ns | 15,526.7 ns | 2 K/s | 130.1 K msg/s |
| hio | hio_net 0.1 · bench · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 581,533 ns ±2,842 | 9,096.3 ns | 12,365.9 ns | 13,218.1 ns | 1.7 K/s | 110.1 K msg/s |
| smol | smol 2.0 · bench-smol · t1 · kqueue | 722,812.8 ns ±2,409.2 | 11,615.9 ns | 12,610.7 ns | 12,814.5 ns | 1.4 K/s | 88.5 K msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · kqueue | 724,324.8 ns ±1,970.3 | 11,959.6 ns | 12,839.8 ns | 12,946.6 ns | 1.4 K/s | 88.4 K msg/s |
| compio | compio 0.19 · bench-compio · t1 · kqueue · scene not implemented for compio | Nie dotyczy | - | - | - | - | - |

#### net/udp_managed_64

| Implementacja | Metadane | Czas pojedynczego przebiegu | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-classic | hio_net 0.1 · bench · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 267,877.1 ns ±6,227.3 | 8,230.5 ns | 14,664.1 ns | 14,871.1 ns | 3.7 K/s | 119.5 K msg/s |
| hio-managed | hio_net 0.1 · bench · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 270,853.3 ns ±4,316.7 | 8,337.3 ns | 14,516.9 ns | 14,800.8 ns | 3.7 K/s | 118.1 K msg/s |

#### net/udp_pingpong

| Implementacja | Metadane | Czas pojedynczego przebiegu | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 23,530.3 ns ±55.6 | 54,750 ns | 63,333 ns | 109,250 ns | 42.5 K/s | - |
| hio | hio_net 0.1 · bench · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 27,757 ns ±129.7 | 28,916 ns | 35,834 ns | 39,792 ns | 36 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · kqueue | 28,590.4 ns ±151.9 | 72,834 ns | 147,083 ns | 217,166 ns | 35 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · kqueue | 29,928.2 ns ±146.8 | 64,625 ns | 76,125 ns | 82,208 ns | 33.4 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · kqueue | 30,601.5 ns ±69.2 | 94,667 ns | 154,584 ns | 171,625 ns | 32.7 K/s | - |

#### net/uds_echo_64k

| Implementacja | Metadane | Czas pojedynczego przebiegu | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio | tokio 1.54 · bench-tokio · t1 · kqueue | 15.7 ms ±75,999 | 15.7 ms | 16 ms | 16 ms | 0.1 K/s | 4.3 GB/s |
| hio | hio_net 0.1 · bench · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 18.3 ms ±83,918 | 18.3 ms | 18.6 ms | 18.6 ms | 0.1 K/s | 3.7 GB/s |
| smol | smol 2.0 · bench-smol · t1 · kqueue | 30.8 ms ±159,333 | 30.8 ms | 31.1 ms | 31.1 ms | 0 K/s | 2.2 GB/s |
| compio | compio 0.19 · bench-compio · t1 · kqueue | 34 ms ±222,167 | 34 ms | 34.5 ms | 34.5 ms | 0 K/s | 2 GB/s |
| std | std · std · t0 · thread | 45.3 ms ±216,458 | 45.3 ms | 45.9 ms | 45.9 ms | 0 K/s | 1.5 GB/s |

#### queue/mpmc_round_b1024

| Implementacja | Metadane | Czas pojedynczego przebiegu | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 11.8 ns ±0 | 11.8 ns | 12.8 ns | 15.2 ns | 84.8 M/s | 84.8 M msg/s |
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 12.1 ns ±0 | 12 ns | 13.6 ns | 13.6 ns | 83 M/s | 83 M msg/s |

#### queue/mpmc_seg_round

| Implementacja | Metadane | Czas pojedynczego przebiegu | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 15.1 ns ±0 | 15.5 ns | 18 ns | 107.6 ns | 66.2 M/s | 66.2 M msg/s |
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 16.6 ns ±0 | 16.4 ns | 18.4 ns | 21.9 ns | 60.3 M/s | 60.3 M msg/s |

#### queue/mpmc_seg_xthread4

| Implementacja | Metadane | Czas pojedynczego przebiegu | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 1.4 ms ±12,000 | 1.4 ms | 1.7 ms | 1.7 ms | 0.7 K/s | 46.7 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 1.5 ms ±139,876 | 1.5 ms | 3.8 ms | 3.8 ms | 0.7 K/s | 44.6 M msg/s |

#### queue/mpmc_xthread4_b1024

| Implementacja | Metadane | Czas pojedynczego przebiegu | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 4.2 ms ±730,542 | 4.2 ms | 8.2 ms | 8.2 ms | 0.2 K/s | 15.7 M msg/s |
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 11.5 ms ±280,917 | 11.5 ms | 13.2 ms | 13.2 ms | 0.1 K/s | 5.7 M msg/s |

#### queue/one_round

| Implementacja | Metadane | Czas pojedynczego przebiegu | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-one | hio_queue 0.1 · default · t0 · none | 8.3 ns ±0 | 8.3 ns | 9.7 ns | 9.7 ns | 120 M/s | 120 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 15.3 ns ±0 | 15.8 ns | 18.3 ns | 24 ns | 65.3 M/s | 65.3 M msg/s |

#### queue/spsc_round_b1024

| Implementacja | Metadane | Czas pojedynczego przebiegu | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-spsc | hio_queue 0.1 · default · t0 · none | 4.7 ns ±0 | 4.8 ns | 5.6 ns | 5.6 ns | 214.1 M/s | 214.1 M msg/s |
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 4.8 ns ±0 | 4.8 ns | 5.6 ns | 5.6 ns | 208 M/s | 208 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 11.8 ns ±0 | 11.8 ns | 12.8 ns | 12.8 ns | 84.8 M/s | 84.8 M msg/s |

#### queue/spsc_seg_round

| Implementacja | Metadane | Czas pojedynczego przebiegu | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 4.7 ns ±0 | 4.7 ns | 5.4 ns | 5.8 ns | 214 M/s | 214 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 15.1 ns ±0 | 14.9 ns | 17.4 ns | 17.4 ns | 66.2 M/s | 66.2 M msg/s |

#### queue/spsc_seg_xthread

| Implementacja | Metadane | Czas pojedynczego przebiegu | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 162,541 ns ±2,793 | 162,541 ns | 172,583 ns | 172,583 ns | 6.2 K/s | 403.2 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 902,500 ns ±12,208 | 902,500 ns | 964,834 ns | 964,834 ns | 1.1 K/s | 72.6 M msg/s |

#### queue/spsc_xthread_b1024

| Implementacja | Metadane | Czas pojedynczego przebiegu | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-spsc | hio_queue 0.1 · default · t0 · none | 210,334 ns ±793 | 210,334 ns | 222,042 ns | 222,042 ns | 4.8 K/s | 311.6 M msg/s |
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 281,708 ns ±17,917 | 281,708 ns | 658,375 ns | 658,375 ns | 3.5 K/s | 232.6 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 794,791 ns ±171,832 | 794,791 ns | 1.4 ms | 1.4 ms | 1.3 K/s | 82.5 M msg/s |

#### req/http_body_64k

| Implementacja | Metadane | Czas pojedynczego przebiegu | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · kqueue | 39,549.5 ns ±919.6 | 6.2 ms | 9.1 ms | 9.2 ms | 25.3 K/s | 1.7 GB/s |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · kqueue | 39,686 ns ±844.4 | 6.6 ms | 9.2 ms | 9.2 ms | 25.2 K/s | 1.7 GB/s |
| hio-req | hio_req 0.1 · bench-req · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 47,726.4 ns ±1,216.4 | 5.3 ms | 9.1 ms | 18 ms | 21 K/s | 1.4 GB/s |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 64,515.4 ns ±872.6 | 6.2 ms | 9.4 ms | 17.9 ms | 15.5 K/s | 1 GB/s |

#### req/http_concurrent_16

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-ct | hyper 1.13 · bench-hyper · t1 · kqueue | 10,826 ns ±826.8 | 513,377.6 ns | 613,664.1 ns | 676,539.1 ns | 92.4 K/s | - |
| hyper-mt | hyper 1.13 · bench-hyper · t4 · kqueue | 11,205.5 ns ±476.8 | 562,270.8 ns | 614,065.1 ns | 618,487 ns | 89.2 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 12,389.5 ns ±342.6 | 410,661.4 ns | 601,635.4 ns | 1.3 ms | 80.7 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 12,547.6 ns ±265.9 | 465,250 ns | 602,106.8 ns | 602,210.9 ns | 79.7 K/s | - |

#### req/http_keepalive

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-req | hio_req 0.1 · bench-req · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 25,139.2 ns ±899.2 | 6.3 ms | 9.1 ms | 25.8 ms | 39.8 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · kqueue | 25,250.1 ns ±541.5 | 6.4 ms | 9.1 ms | 9.1 ms | 39.6 K/s | - |
| hyper-mt | hyper 1.13 · bench-hyper · t4 · kqueue | 26,143 ns ±1,269.3 | 7.1 ms | 9.2 ms | 12 ms | 38.3 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 48,720.5 ns ±747.9 | 6.7 ms | 9.3 ms | 15.2 ms | 20.5 K/s | - |

#### req/https_keepalive

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-ct | hyper 1.13 · bench-hyper · t1 · kqueue | 24,744.9 ns ±637.8 | 8.1 ms | 9.9 ms | 34.7 ms | 40.4 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 26,190 ns ±810.2 | 6.8 ms | 9.2 ms | 15.5 ms | 38.2 K/s | - |
| hyper-mt | hyper 1.13 · bench-hyper · t4 · kqueue | 26,386.7 ns ±740.6 | 7 ms | 9.2 ms | 9.3 ms | 37.9 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 47,658.5 ns ±1,408.9 | 7.4 ms | 10 ms | 11 ms | 21 K/s | - |

#### signal/recv_one

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_signal 0.1 · bench-signal · t1 · kqueue | 693.9 ns ±2.9 | 1,125 ns | 1,562.5 ns | 1,625 ns | 1.4 M/s | - |
| tokio | tokio 1.54 · bench-signal · t1 · kqueue | 3,676.9 ns ±7.8 | 3,667 ns | 4,625 ns | 4,667 ns | 272 K/s | - |

#### slab/dense_insert_remove

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 1.5 ns ±0 | 1.5 ns | 1.8 ns | 1.8 ns | 648 M/s | - |
| hio-dense | hio_slab 0.1 · default · t0 · none | 4 ns ±0.1 | 3.5 ns | 4.4 ns | 5.2 ns | 247.3 M/s | - |

#### slab/dense_lookup_hot

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-dense | hio_slab 0.1 · default · t0 · none | 0.6 ns ±0 | 0.6 ns | 0.8 ns | 0.8 ns | 1,795.6 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 0.6 ns ±0 | 0.6 ns | 0.9 ns | 0.9 ns | 1,767.5 M/s | - |

#### slab/gen_insert_remove

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 1.5 ns ±0 | 1.5 ns | 1.7 ns | 1.8 ns | 648 M/s | - |
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 2.1 ns ±0 | 2.1 ns | 2.4 ns | 2.4 ns | 486 M/s | - |
| hio-gen | hio_slab 0.1 · default · t0 · none | 3.9 ns ±0 | 4 ns | 4.7 ns | 6.5 ns | 257.3 M/s | - |

#### slab/gen_lookup_hot

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 0.6 ns ±0 | 0.6 ns | 0.8 ns | 0.8 ns | 1,792.9 M/s | - |
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 0.7 ns ±0 | 0.7 ns | 0.9 ns | 1 ns | 1,368.3 M/s | - |
| hio-gen | hio_slab 0.1 · default · t0 · none | 0.8 ns ±0 | 0.9 ns | 1.1 ns | 1.1 ns | 1,178.4 M/s | - |

#### slab/insert_remove

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 1.5 ns ±0 | 1.5 ns | 1.7 ns | 1.8 ns | 647.3 M/s | - |
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 2.1 ns ±0 | 2.1 ns | 2.3 ns | 2.4 ns | 485.5 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 6.1 ns ±0 | 6.1 ns | 6.6 ns | 6.9 ns | 163.8 M/s | - |

#### slab/lookup_hot

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 0.6 ns ±0 | 0.6 ns | 0.7 ns | 0.7 ns | 1,773.9 M/s | - |
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 0.7 ns ±0 | 0.7 ns | 0.9 ns | 0.9 ns | 1,381.4 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 1.1 ns ±0 | 1.2 ns | 1.3 ns | 1.3 ns | 899.7 M/s | - |

#### spawn/blocking_batch64

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · kqueue | 131,650.6 ns ±4,336 | 2,020.8 ns | 3,785.2 ns | 3,845.1 ns | 7.6 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · kqueue | 475,593 ns ±3,206.4 | 7,452.5 ns | 9,098.3 ns | 9,759.1 ns | 2.1 K/s | - |

#### spawn/blocking_round

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · kqueue | 3,449 ns ±22.8 | 2,167 ns | 16,250 ns | 17,792 ns | 289.9 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · kqueue | 7,075.5 ns ±12.7 | 19,959 ns | 27,959 ns | 30,042 ns | 141.3 K/s | - |

#### spawn/done

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 42.7 ns ±0.3 | 43.4 ns | 48.6 ns | 50.4 ns | 23.4 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · kqueue | 559.6 ns ±6 | 521 ns | 771 ns | 2,375 ns | 1.8 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · kqueue | 7,900.9 ns ±40.6 | 7,833 ns | 13,625 ns | 14,083 ns | 126.6 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · kqueue | 13,444.6 ns ±22.3 | 13,875 ns | 17,208 ns | 19,792 ns | 74.4 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · kqueue | 13,794.4 ns ±16.6 | 15,333 ns | 19,750 ns | 19,834 ns | 72.5 K/s | - |

#### spawn/many_batch

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 2,950 ns ±28.9 | 47.5 ns | 50.8 ns | 50.8 ns | 339 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · kqueue | 8,561 ns ±60.8 | 137.4 ns | 187.5 ns | 190.1 ns | 116.8 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · kqueue | 19,131.3 ns ±239.3 | 287.8 ns | 316.4 ns | 343.1 ns | 52.3 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · kqueue | 19,517.8 ns ±112.8 | 296.2 ns | 582 ns | 584 ns | 51.2 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · kqueue | 29,970.2 ns ±120.8 | 479.8 ns | 553.4 ns | 764.3 ns | 33.4 K/s | - |

#### spawn/remote_wake

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-mesh | hio-mesh · t1 · none | 7,562 ns ±22.3 | 6,750 ns | 10,709 ns | 11,125 ns | 132.2 K/s | - |

#### spawn/yield_rt

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 15.8 ns ±0.3 | 20.2 ns | 25.4 ns | 25.4 ns | 63.2 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · kqueue | 28.5 ns ±0 | 32.4 ns | 40.5 ns | 46.3 ns | 35.1 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · kqueue | 31.4 ns ±0.2 | 45.6 ns | 52.1 ns | 65.1 ns | 31.9 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · kqueue | 13,392.9 ns ±12.4 | 13,625 ns | 16,125 ns | 16,667 ns | 74.7 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · kqueue | 13,434.9 ns ±16.4 | 14,792 ns | 23,333 ns | 26,417 ns | 74.4 K/s | - |

#### sync/gate_round

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 0.3 ns ±0 | 0.4 ns | 0.6 ns | 0.7 ns | 3,658.4 M/s | - |

#### sync/mpsc_pair

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 7 ns ±0 | 9.5 ns | 14.2 ns | 14.5 ns | 143.8 M/s | 143.8 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · kqueue | 144.1 ns ±1.3 | 190.4 ns | 267.9 ns | 976.3 ns | 6.9 M/s | 6.9 M msg/s |

#### sync/mutex_lock

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 2.6 ns ±0 | 2.9 ns | 4.8 ns | 16.6 ns | 386.9 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · kqueue | 123.9 ns ±0.7 | 111.1 ns | 171.3 ns | 518.6 ns | 8.1 M/s | - |

#### sync/notify_pingpong

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 44.5 ns ±0.2 | 52.5 ns | 59.8 ns | 61.6 ns | 22.5 M/s | 22.5 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · kqueue | 566.2 ns ±2.9 | 562.5 ns | 750 ns | 2,687.5 ns | 1.8 M/s | 1.8 M msg/s |

#### sync/oneshot_rt

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 15.7 ns ±0.1 | 17.6 ns | 20.2 ns | 20.2 ns | 63.6 M/s | 63.6 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · kqueue | 125.3 ns ±2 | 119.9 ns | 161.5 ns | 401 ns | 8 M/s | 8 M msg/s |

#### sync/rwlock_read

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 3.7 ns ±0 | 3.8 ns | 4.9 ns | 4.9 ns | 271.6 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · kqueue | 123.4 ns ±0.9 | 115.7 ns | 166.7 ns | 555.6 ns | 8.1 M/s | - |

#### sync/rwlock_write

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 2.6 ns ±0 | 2.9 ns | 3.4 ns | 3.4 ns | 381.3 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · kqueue | 123.7 ns ±0.5 | 111.1 ns | 134.2 ns | 435.2 ns | 8.1 M/s | - |

#### sync/sem_round

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 4.2 ns ±0 | 4.7 ns | 5.4 ns | 6 ns | 237.8 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · kqueue | 123.9 ns ±1 | 111.1 ns | 185.2 ns | 597.2 ns | 8.1 M/s | - |

#### timer/arm_cancel

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 11.9 ns ±0 | 12.9 ns | 15.4 ns | 18.4 ns | 83.8 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · kqueue | 39.2 ns ±0.4 | 41.7 ns | 52.9 ns | 52.9 ns | 25.5 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · kqueue | 88.1 ns ±0.4 | 114.6 ns | 288.2 ns | 368 ns | 11.4 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · kqueue | 98.4 ns ±2 | 83.4 ns | 106 ns | 117.5 ns | 10.2 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · kqueue | 227.8 ns ±1.7 | 391.6 ns | 558.4 ns | 966.6 ns | 4.4 M/s | - |

#### timer/fire_batch

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| compio | compio 0.19 · bench-compio · t1 · kqueue | 63,505.2 ns ±33.5 | 994.8 ns | 1,050.8 ns | 1,687.5 ns | 15.7 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · kqueue | 68,812.1 ns ±202.2 | 1,092.5 ns | 7,739.6 ns | 7,767.6 ns | 14.5 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · kqueue | 1.3 ms ±8,524.1 | 20,839.2 ns | 21,953.1 ns | 26,037.8 ns | 0.8 K/s | - |

#### timer/fire_batch_virtual

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 30,483.2 ns ±211.9 | 30.8 ns | 34.8 ns | 36.7 ns | 32.8 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · kqueue | 390,849.2 ns ±710.2 | 397.9 ns | 505.3 ns | 506.7 ns | 2.6 K/s | - |

#### timer/timeout_ready

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| compio | compio 0.19 · bench-compio · t1 · kqueue | 1.9 ns ±0 | 2 ns | 2.3 ns | 2.3 ns | 531.7 M/s | - |
| hio | hio 0.1 · default · t1 · hio_exec | 4.4 ns ±0 | 4.4 ns | 5.5 ns | 5.5 ns | 228.7 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · kqueue | 15.7 ns ±0.2 | 31.9 ns | 37.1 ns | 89.8 ns | 63.7 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · kqueue | 20.2 ns ±0 | 25.8 ns | 31.7 ns | 39.2 ns | 49.5 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · kqueue | 40.4 ns ±0.1 | 46.7 ns | 60 ns | 60 ns | 24.7 M/s | - |

#### tls/echo_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio | hio_tls 0.1 · bench-tls · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 29,089.8 ns ±67.9 | 30,042 ns | 40,625 ns | 40,875 ns | 34.4 K/s | - |
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · kqueue | 30,232.1 ns ±56.1 | 30,708 ns | 39,667 ns | 42,875 ns | 33.1 K/s | - |

#### tls/handshake_full

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · kqueue | 304,089.9 ns ±514.2 | 322,875 ns | 364,834 ns | 4.6 ms | 3.3 K/s | - |
| hio | hio_tls 0.1 · bench-tls · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 334,417.3 ns ±861 | 352,209 ns | 365,625 ns | 369,625 ns | 3 K/s | - |

#### tls/handshake_resume

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · kqueue | 296,811.4 ns ±801.3 | 331,333 ns | 353,416 ns | 8.2 ms | 3.4 K/s | - |
| hio | hio_tls 0.1 · bench-tls · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 326,777.5 ns ±558.6 | 367,875 ns | 383,042 ns | 385,542 ns | 3.1 K/s | - |

#### tls/pipe_64k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · kqueue | 6.3 ms ±25,500 | 6.3 ms | 6.3 ms | 6.3 ms | 0.2 K/s | 2.7 GB/s |
| hio | hio_tls 0.1 · bench-tls · t1 · kqueue · balanced / page 16384B / interrupt / sq 512 / blk 8 | 6.9 ms ±15,083 | 6.9 ms | 7 ms | 7 ms | 0.1 K/s | 2.4 GB/s |

### warm (windows/aarch64, 8 wątków)

Odcisk `0bee0782382d4b10`

#### buf/alloc_free_1m

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| bytes | bytes 1.12 · bench-bytes · t0 · none | 40,702 ns ±8 | 39,900 ns | 51,600 ns | 61,700 ns | 24.6 K/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 40,798.2 ns ±58 | 39,800 ns | 49,800 ns | 53,500 ns | 24.5 K/s | - |
| vec | std · std · t0 · none | 40,898.9 ns ±110.9 | 39,800 ns | 49,400 ns | 52,400 ns | 24.5 K/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 53,688.5 ns ±215.9 | 52,700 ns | 127,700 ns | 148,600 ns | 18.6 K/s | - |

#### buf/alloc_free_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| vec | std · std · t0 · none | 554.4 ns ±1 | 650 ns | 850 ns | 2,850 ns | 1.8 M/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 554.6 ns ±0.9 | 650 ns | 700 ns | 700 ns | 1.8 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 563.5 ns ±1.7 | 650 ns | 800 ns | 2,650 ns | 1.8 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 744 ns ±0.6 | 550 ns | 2,800 ns | 4,150 ns | 1.3 M/s | - |

#### buf/alloc_free_64b

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-aligned | hio_buf 0.1 · default · t0 · none | 550.1 ns ±0.9 | 600 ns | 750 ns | 1,050 ns | 1.8 M/s | - |
| vec | std · std · t0 · none | 556.4 ns ±0.7 | 600 ns | 1,100 ns | 2,700 ns | 1.8 M/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 556.4 ns ±0.6 | 600 ns | 700 ns | 700 ns | 1.8 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 563.5 ns ±0.7 | 600 ns | 700 ns | 750 ns | 1.8 M/s | - |

#### buf/alloc_free_64k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 1,568.6 ns ±1.9 | 1,700 ns | 1,800 ns | 1,900 ns | 637.5 K/s | - |
| vec | std · std · t0 · none | 1,570.6 ns ±2.2 | 1,600 ns | 6,300 ns | 11,500 ns | 636.7 K/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 1,580.5 ns ±1.9 | 1,700 ns | 1,800 ns | 2,000 ns | 632.7 K/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 1,585.7 ns ±2.4 | 1,700 ns | 2,200 ns | 6,100 ns | 630.6 K/s | - |

#### buf/clone_handle

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 12.6 ns ±0 | 13.8 ns | 13.8 ns | 17.5 ns | 79.1 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 49.6 ns ±0 | 52.4 ns | 228.6 ns | 233.3 ns | 20.1 M/s | - |
| vec | std · std · t0 · none | 1,132.6 ns ±0.4 | 1,200 ns | 5,500 ns | 5,700 ns | 882.9 K/s | 3.6 GB/s |

#### buf/fill

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| vec | std · std · t0 · none | 195.1 ns ±0.1 | 200 ns | 233.3 ns | 283.3 ns | 5.1 M/s | 21 GB/s |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 199.5 ns ±0.1 | 216.7 ns | 233.3 ns | 266.7 ns | 5 M/s | 20.5 GB/s |
| hio-local | hio_buf 0.1 · default · t0 · none | 202.3 ns ±0.2 | 220 ns | 940 ns | 940 ns | 4.9 M/s | 20.2 GB/s |

#### buf/pool_1m

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 15 ns ±0 | 16.4 ns | 16.4 ns | 20.9 ns | 66.7 M/s | - |

#### buf/pool_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 87.7 ns ±0.1 | 91.7 ns | 133.3 ns | 408.3 ns | 11.4 M/s | - |

#### buf/pool_64b

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 87.7 ns ±0.1 | 91.7 ns | 100 ns | 116.7 ns | 11.4 M/s | - |

#### buf/pool_64k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 90 ns ±0 | 100 ns | 100 ns | 116.7 ns | 11.1 M/s | - |

#### buf/split_view

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 11 ns ±0 | 12 ns | 12 ns | 14.1 ns | 91.3 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 56.4 ns ±0 | 61.1 ns | 61.1 ns | 77.8 ns | 17.7 M/s | - |

#### chan/async_spsc_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 134.1 ns ±0.2 | 2,625 ns | 4,075 ns | 4,125 ns | 7.5 M/s | 7.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 143.4 ns ±0.1 | 3,342.9 ns | 6,542.9 ns | 13,457.1 ns | 7 M/s | 7 M msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 184.7 ns ±0.1 | 3,533.3 ns | 5,716.7 ns | 5,883.3 ns | 5.4 M/s | 5.4 M msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 242.3 ns ±0.1 | 4,840 ns | 7,180 ns | 7,380 ns | 4.1 M/s | 4.1 M msg/s |
| async-channel | async-channel 2.5 · bench-chan · t1 · none | 385.9 ns ±0.5 | 8,800 ns | 14,233.3 ns | 38,133.3 ns | 2.6 M/s | 2.6 M msg/s |

#### chan/mpmc16_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 71.7 ns ±0.7 | 36,612.5 ns | 44,293.8 ns | 53,868.8 ns | 14 M/s | 14 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 76 ns ±0.6 | 60,700 ns | 69,262.5 ns | 70,300 ns | 13.2 M/s | 13.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 107.1 ns ±4.3 | 36,187.5 ns | 41,700 ns | 43,337.5 ns | 9.3 M/s | 9.3 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 413.4 ns ±12.5 | 36,175 ns | 55,556.3 ns | 60,443.8 ns | 2.4 M/s | 2.4 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 779 ns ±45.9 | 37,012.5 ns | 44,706.3 ns | 45,825 ns | 1.3 M/s | 1.3 M msg/s |

#### chan/mpmc16_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 78.3 ns ±0.4 | 36,956.3 ns | 48,493.8 ns | 63,931.3 ns | 12.8 M/s | 12.8 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 94 ns ±0.3 | 35,737.5 ns | 42,406.3 ns | 45,825 ns | 10.6 M/s | 10.6 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 149.2 ns ±11.3 | 52,225 ns | 61,512.5 ns | 64,262.5 ns | 6.7 M/s | 6.7 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 160.3 ns ±4.3 | 36,412.5 ns | 59,618.8 ns | 144,450 ns | 6.2 M/s | 6.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 464 ns ±14.3 | 38,950 ns | 105,062.5 ns | 105,218.8 ns | 2.2 M/s | 2.2 M msg/s |

#### chan/mpmc2_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 66.5 ns ±0.3 | 5,475 ns | 10,518.8 ns | 12,950 ns | 15 M/s | 15 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 84.9 ns ±0.6 | 10,383.3 ns | 23,691.7 ns | 24,300 ns | 11.8 M/s | 11.8 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 109.2 ns ±0.4 | 8,760 ns | 16,640 ns | 17,410 ns | 9.2 M/s | 9.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 526.4 ns ±36.8 | 42,250 ns | 72,300 ns | 88,250 ns | 1.9 M/s | 1.9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 7,097.4 ns ±589.7 | 44,800 ns | 128,450 ns | 863,600 ns | 140.9 K/s | 140.9 K msg/s |

#### chan/mpmc2_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 81.1 ns ±0.2 | 7,641.7 ns | 19,891.7 ns | 23,341.7 ns | 12.3 M/s | 12.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 82.3 ns ±0.3 | 9,266.7 ns | 20,541.7 ns | 24,700 ns | 12.1 M/s | 12.1 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 90.5 ns ±0.1 | 7,108.3 ns | 14,883.3 ns | 15,475 ns | 11.1 M/s | 11.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 133.4 ns ±4.8 | 10,737.5 ns | 31,337.5 ns | 36,987.5 ns | 7.5 M/s | 7.5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 399.4 ns ±5.9 | 42,950 ns | 77,750 ns | 96,250 ns | 2.5 M/s | 2.5 M msg/s |

#### chan/mpmc4_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 70.5 ns ±0.8 | 14,200 ns | 22,916.7 ns | 26,883.3 ns | 14.2 M/s | 14.2 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 77.1 ns ±0.5 | 18,800 ns | 30,400 ns | 30,408.3 ns | 13 M/s | 13 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 99.1 ns ±0.3 | 21,150 ns | 34,662.5 ns | 36,537.5 ns | 10.1 M/s | 10.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 647.2 ns ±80 | 42,150 ns | 70,550 ns | 77,475 ns | 1.5 M/s | 1.5 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 1,983.5 ns ±133.5 | 42,175 ns | 55,600 ns | 63,275 ns | 504.2 K/s | 504.1 K msg/s |

#### chan/mpmc4_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 78 ns ±0.3 | 14,366.7 ns | 27,175 ns | 27,283.3 ns | 12.8 M/s | 12.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 90.1 ns ±7.7 | 18,516.7 ns | 31,250 ns | 45,791.7 ns | 11.1 M/s | 11.1 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 92.7 ns ±0.6 | 20,800 ns | 32,275 ns | 37,300 ns | 10.8 M/s | 10.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 135.3 ns ±7.8 | 21,300 ns | 45,750 ns | 50,687.5 ns | 7.4 M/s | 7.4 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 431 ns ±29.7 | 42,150 ns | 74,075 ns | 96,975 ns | 2.3 M/s | 2.3 M msg/s |

#### chan/mpmc8_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 71.4 ns ±1.1 | 36,875 ns | 47,462.5 ns | 51,762.5 ns | 14 M/s | 14 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 75.6 ns ±0.5 | 62,325 ns | 84,512.5 ns | 86,812.5 ns | 13.2 M/s | 13.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 101.1 ns ±0.7 | 36,825 ns | 46,687.5 ns | 47,875 ns | 9.9 M/s | 9.9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 771.2 ns ±64.7 | 43,250 ns | 60,487.5 ns | 80,200 ns | 1.3 M/s | 1.3 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 889 ns ±37.5 | 36,937.5 ns | 50,950 ns | 65,387.5 ns | 1.1 M/s | 1.1 M msg/s |

#### chan/mpmc8_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 78.5 ns ±0.4 | 37,562.5 ns | 51,375 ns | 52,575 ns | 12.7 M/s | 12.7 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 93.7 ns ±0.8 | 36,762.5 ns | 44,925 ns | 48,000 ns | 10.7 M/s | 10.7 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 131.9 ns ±4.6 | 54,950 ns | 73,037.5 ns | 114,325 ns | 7.6 M/s | 7.6 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 156.5 ns ±3.9 | 37,000 ns | 59,487.5 ns | 75,150 ns | 6.4 M/s | 6.4 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 421.9 ns ±23.5 | 45,137.5 ns | 61,300 ns | 62,012.5 ns | 2.4 M/s | 2.4 M msg/s |

#### chan/mpsc16_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 124.6 ns ±0.5 | 22,668.8 ns | 34,662.5 ns | 40,643.8 ns | 8 M/s | 8 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 134 ns ±1.2 | 22,412.5 ns | 30,262.5 ns | 30,862.5 ns | 7.5 M/s | 7.5 M msg/s |
| std | std · std · t0 · none | 223.6 ns ±66.7 | 22,312.5 ns | 29,918.8 ns | 30,337.5 ns | 4.5 M/s | 4.5 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 243.8 ns ±11.3 | 22,525 ns | 31,356.3 ns | 34,400 ns | 4.1 M/s | 4.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 665.6 ns ±34.1 | 22,556.3 ns | 30,512.5 ns | 34,781.3 ns | 1.5 M/s | 1.5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 789.6 ns ±17.5 | 22,312.5 ns | 29,243.8 ns | 29,787.5 ns | 1.3 M/s | 1.3 M msg/s |

#### chan/mpsc16_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 94.8 ns ±0.4 | 22,481.3 ns | 33,181.3 ns | 34,662.5 ns | 10.6 M/s | 10.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 112.1 ns ±1 | 22,725 ns | 35,000 ns | 36,625 ns | 8.9 M/s | 8.9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 159.3 ns ±2.9 | 22,418.8 ns | 36,475 ns | 37,768.8 ns | 6.3 M/s | 6.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 164.3 ns ±9.8 | 23,975 ns | 39,125 ns | 41,156.3 ns | 6.1 M/s | 6.1 M msg/s |
| std | std · std · t0 · none | 198.1 ns ±8.6 | 22,881.3 ns | 33,693.8 ns | 64,475 ns | 5 M/s | 5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 332 ns ±25.9 | 22,887.5 ns | 33,450 ns | 36,381.3 ns | 3 M/s | 3 M msg/s |

#### chan/mpsc1_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · none | 89.5 ns ±1.1 | 2,408.3 ns | 9,066.7 ns | 11,675 ns | 11.2 M/s | 11.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 91.1 ns ±1.8 | 3,172.7 ns | 11,045.5 ns | 11,818.2 ns | 11 M/s | 11 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 124.2 ns ±0.4 | 3,655.6 ns | 12,122.2 ns | 16,811.1 ns | 8 M/s | 8 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 133.9 ns ±1.3 | 5,737.5 ns | 14,875 ns | 18,025 ns | 7.5 M/s | 7.5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 383.2 ns ±24.2 | 9,833.3 ns | 38,100 ns | 40,266.7 ns | 2.6 M/s | 2.6 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 8,723.3 ns ±213.8 | 31,700 ns | 121,700 ns | 135,100 ns | 114.6 K/s | 114.6 K msg/s |

#### chan/mpsc1_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 79.2 ns ±0.3 | 2,407.7 ns | 8,861.5 ns | 13,176.9 ns | 12.6 M/s | 12.6 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 82 ns ±0.6 | 2,900 ns | 8,946.2 ns | 10,423.1 ns | 12.2 M/s | 12.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 89.3 ns ±2.3 | 3,091.7 ns | 15,600 ns | 16,341.7 ns | 11.2 M/s | 11.2 M msg/s |
| std | std · std · t0 · none | 90.8 ns ±1.3 | 2,775 ns | 10,425 ns | 11,875 ns | 11 M/s | 11 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 133.2 ns ±3.5 | 6,550 ns | 17,912.5 ns | 19,300 ns | 7.5 M/s | 7.5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 457.8 ns ±10.8 | 10,400 ns | 35,433.3 ns | 41,500 ns | 2.2 M/s | 2.2 M msg/s |

#### chan/mpsc2_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 118.3 ns ±0.2 | 6,475 ns | 14,687.5 ns | 14,950 ns | 8.5 M/s | 8.5 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 122.5 ns ±0.9 | 6,250 ns | 17,875 ns | 20,712.5 ns | 8.2 M/s | 8.2 M msg/s |
| std | std · std · t0 · none | 125.7 ns ±1.1 | 7,450 ns | 31,412.5 ns | 41,187.5 ns | 8 M/s | 8 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 127.4 ns ±2.1 | 6,262.5 ns | 21,012.5 ns | 22,775 ns | 7.8 M/s | 7.8 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 684.3 ns ±28.5 | 20,700 ns | 73,800 ns | 74,400 ns | 1.5 M/s | 1.5 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 10,353.7 ns ±1,430.3 | 24,250 ns | 62,200 ns | 62,250 ns | 96.6 K/s | 96.6 K msg/s |

#### chan/mpsc2_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 74.8 ns ±0.6 | 3,564.3 ns | 9,814.3 ns | 10,800 ns | 13.4 M/s | 13.4 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 80.7 ns ±0.3 | 4,358.3 ns | 14,025 ns | 16,800 ns | 12.4 M/s | 12.4 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 92 ns ±0.8 | 5,090 ns | 15,890 ns | 16,910 ns | 10.9 M/s | 10.9 M msg/s |
| std | std · std · t0 · none | 107.1 ns ±0.8 | 5,190 ns | 10,660 ns | 11,810 ns | 9.3 M/s | 9.3 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 127 ns ±2.2 | 6,912.5 ns | 18,750 ns | 27,662.5 ns | 7.9 M/s | 7.9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 388.8 ns ±29.1 | 20,850 ns | 61,550 ns | 70,800 ns | 2.6 M/s | 2.6 M msg/s |

#### chan/mpsc4_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 117.9 ns ±0.7 | 11,525 ns | 23,875 ns | 26,387.5 ns | 8.5 M/s | 8.5 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 123.1 ns ±0.5 | 11,462.5 ns | 20,875 ns | 22,987.5 ns | 8.1 M/s | 8.1 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 130 ns ±1.6 | 11,600 ns | 21,475 ns | 35,262.5 ns | 7.7 M/s | 7.7 M msg/s |
| std | std · std · t0 · none | 351.3 ns ±112.9 | 22,775 ns | 50,800 ns | 54,100 ns | 2.8 M/s | 2.8 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 1,183.9 ns ±245.7 | 20,850 ns | 48,975 ns | 54,350 ns | 844.7 K/s | 844.6 K msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 5,827.2 ns ±207.3 | 22,975 ns | 50,075 ns | 349,100 ns | 171.6 K/s | 171.6 K msg/s |

#### chan/mpsc4_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 95.9 ns ±0.4 | 11,237.5 ns | 25,887.5 ns | 32,887.5 ns | 10.4 M/s | 10.4 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 100.4 ns ±8.2 | 11,337.5 ns | 28,087.5 ns | 30,212.5 ns | 10 M/s | 10 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 107.6 ns ±0.8 | 11,212.5 ns | 23,275 ns | 25,450 ns | 9.3 M/s | 9.3 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 136.9 ns ±5.1 | 11,887.5 ns | 23,700 ns | 24,287.5 ns | 7.3 M/s | 7.3 M msg/s |
| std | std · std · t0 · none | 155.9 ns ±9.6 | 23,275 ns | 49,950 ns | 55,075 ns | 6.4 M/s | 6.4 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 363.1 ns ±18.4 | 22,500 ns | 41,550 ns | 46,600 ns | 2.8 M/s | 2.8 M msg/s |

#### chan/mpsc8_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 119.7 ns ±0.6 | 22,650 ns | 41,612.5 ns | 47,025 ns | 8.4 M/s | 8.4 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 131.4 ns ±1.2 | 23,250 ns | 33,412.5 ns | 37,037.5 ns | 7.6 M/s | 7.6 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 161.9 ns ±3 | 22,925 ns | 43,875 ns | 44,050 ns | 6.2 M/s | 6.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 1,078.3 ns ±252 | 22,725 ns | 40,300 ns | 44,662.5 ns | 927.4 K/s | 927.3 K msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 1,514.9 ns ±114.5 | 23,000 ns | 38,850 ns | 49,700 ns | 660.1 K/s | 660.1 K msg/s |
| std | std · std · t0 · none | 1,877.5 ns ±644.6 | 23,100 ns | 31,725 ns | 37,200 ns | 532.6 K/s | 532.6 K msg/s |

#### chan/mpsc8_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 94.7 ns ±0.5 | 22,162.5 ns | 38,900 ns | 39,350 ns | 10.6 M/s | 10.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 108.7 ns ±1.4 | 23,075 ns | 38,900 ns | 41,400 ns | 9.2 M/s | 9.2 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 138.6 ns ±13 | 22,950 ns | 38,537.5 ns | 44,200 ns | 7.2 M/s | 7.2 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 143 ns ±4 | 23,087.5 ns | 36,237.5 ns | 39,875 ns | 7 M/s | 7 M msg/s |
| std | std · std · t0 · none | 194.6 ns ±16 | 23,150 ns | 34,575 ns | 37,262.5 ns | 5.1 M/s | 5.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 325.1 ns ±18.7 | 23,137.5 ns | 38,312.5 ns | 40,450 ns | 3.1 M/s | 3.1 M msg/s |

#### chan/multiplex4

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 45.6 ns ±0.1 | 5,535 ns | 10,475 ns | 10,825 ns | 21.9 M/s | 21.9 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 63.4 ns ±2.4 | 7,050 ns | 13,581.3 ns | 15,525 ns | 15.8 M/s | 15.8 M msg/s |

#### chan/oneshot_rt

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 2,327.3 ns ±2.1 | 16,800 ns | 36,400 ns | 44,000 ns | 429.7 K/s | 429.7 K msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 2,385 ns ±0.3 | 16,900 ns | 28,100 ns | 29,900 ns | 419.3 K/s | 419.3 K msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 2,457.2 ns ±0.9 | 17,400 ns | 28,500 ns | 28,700 ns | 407 K/s | 407 K msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 3,729.1 ns ±5.2 | 19,000 ns | 32,300 ns | 34,700 ns | 268.2 K/s | 268.2 K msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 5,191.8 ns ±2 | 21,000 ns | 33,600 ns | 38,600 ns | 192.6 K/s | 192.6 K msg/s |

#### chan/rt_mpmc4_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 149.2 ns ±0.3 | 3,650 ns | 23,075 ns | 23,375 ns | 6.7 M/s | 6.7 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 204.5 ns ±0.5 | 8,700 ns | 13,475 ns | 14,500 ns | 4.9 M/s | 4.9 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 451.1 ns ±1.1 | 9,975 ns | 13,500 ns | 15,600 ns | 2.2 M/s | 2.2 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none · tokio mpsc receiver is not cloneable | N/d | - | - | - | - | - |

#### chan/rt_mpsc4_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 153.8 ns ±0.3 | 2,175 ns | 4,900 ns | 27,525 ns | 6.5 M/s | 6.5 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 166.1 ns ±0.3 | 7,050 ns | 10,700 ns | 11,550 ns | 6 M/s | 6 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 193.3 ns ±0.1 | 6,900 ns | 10,200 ns | 10,850 ns | 5.2 M/s | 5.2 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 383.6 ns ±0.2 | 6,750 ns | 10,375 ns | 10,425 ns | 2.6 M/s | 2.6 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 408.1 ns ±0.9 | 8,200 ns | 12,100 ns | 34,725 ns | 2.5 M/s | 2.5 M msg/s |

#### chan/rt_multiplex4

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 190.9 ns ±0.1 | 5,150 ns | 9,550 ns | 19,350 ns | 5.2 M/s | 5.2 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 468.9 ns ±0.3 | 8,200 ns | 11,200 ns | 12,075 ns | 2.1 M/s | 2.1 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 703.9 ns ±1.4 | 9,175 ns | 28,000 ns | 29,050 ns | 1.4 M/s | 1.4 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 915.2 ns ±0.7 | 14,225 ns | 19,550 ns | 33,100 ns | 1.1 M/s | 1.1 M msg/s |

#### chan/rt_oneshot

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 1,211.4 ns ±2.7 | 2,000 ns | 7,500 ns | 7,600 ns | 825.5 K/s | 825.5 K msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 2,398.2 ns ±2.7 | 16,900 ns | 27,900 ns | 28,700 ns | 417 K/s | 417 K msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 3,811.8 ns ±2.6 | 19,200 ns | 29,500 ns | 29,800 ns | 262.3 K/s | 262.3 K msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 6,999.3 ns ±5.1 | 23,100 ns | 38,200 ns | 39,500 ns | 142.9 K/s | 142.9 K msg/s |

#### chan/rt_select4_rr

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 361.3 ns ±1 | 6,575 ns | 9,850 ns | 10,250 ns | 2.8 M/s | 2.8 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 470 ns ±0.7 | 8,250 ns | 11,475 ns | 18,700 ns | 2.1 M/s | 2.1 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 702.5 ns ±0.3 | 9,375 ns | 12,625 ns | 15,600 ns | 1.4 M/s | 1.4 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 920.9 ns ±1.9 | 14,375 ns | 19,400 ns | 19,900 ns | 1.1 M/s | 1.1 M msg/s |

#### chan/rt_spsc_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 134.1 ns ±0.2 | 2,600 ns | 4,000 ns | 4,050 ns | 7.5 M/s | 7.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 137.7 ns ±0 | 737.5 ns | 1,687.5 ns | 2,887.5 ns | 7.3 M/s | 7.3 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 183.9 ns ±0.2 | 3,750 ns | 6,016.7 ns | 6,383.3 ns | 5.4 M/s | 5.4 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 369 ns ±0.4 | 7,166.7 ns | 11,900 ns | 23,866.7 ns | 2.7 M/s | 2.7 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 387.7 ns ±1.1 | 9,066.7 ns | 13,033.3 ns | 17,133.3 ns | 2.6 M/s | 2.6 M msg/s |

#### chan/select4_bias

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 115.1 ns ±1.1 | 13,800 ns | 30,775 ns | 34,275 ns | 8.7 M/s | 8.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 181.4 ns ±1.9 | 28,450 ns | 55,975 ns | 69,125 ns | 5.5 M/s | 5.5 M msg/s |

#### chan/select4_rand

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 108.8 ns ±0.6 | 13,837.5 ns | 30,162.5 ns | 31,325 ns | 9.2 M/s | 9.2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 179 ns ±1.9 | 28,300 ns | 69,475 ns | 75,050 ns | 5.6 M/s | 5.6 M msg/s |

#### chan/select4_rr

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 93.6 ns ±0.6 | 13,912.5 ns | 32,225 ns | 38,662.5 ns | 10.7 M/s | 10.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 174.6 ns ±2.6 | 27,700 ns | 48,950 ns | 50,950 ns | 5.7 M/s | 5.7 M msg/s |

#### chan/spsc_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 72.1 ns ±1.1 | 2,542.9 ns | 8,464.3 ns | 9,085.7 ns | 13.9 M/s | 13.9 M msg/s |
| std | std · std · t0 · none | 89 ns ±1.5 | 2,600 ns | 4,933.3 ns | 5,958.3 ns | 11.2 M/s | 11.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 92.2 ns ±2.4 | 3,036.4 ns | 9,845.5 ns | 11,254.5 ns | 10.8 M/s | 10.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 96.2 ns ±0.2 | 2,818.2 ns | 13,018.2 ns | 13,881.8 ns | 10.4 M/s | 10.4 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 485.2 ns ±63.7 | 10,333.3 ns | 39,333.3 ns | 54,066.7 ns | 2.1 M/s | 2.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 9,868.3 ns ±533.1 | 29,000 ns | 93,900 ns | 97,400 ns | 101.3 K/s | 101.3 K msg/s |

#### chan/spsc_one

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 157.9 ns ±0.4 | 5,314.3 ns | 17,585.7 ns | 19,171.4 ns | 6.3 M/s | 6.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 238.1 ns ±1.1 | 6,060 ns | 25,920 ns | 29,420 ns | 4.2 M/s | 4.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 263.1 ns ±3.7 | 7,625 ns | 30,400 ns | 31,650 ns | 3.8 M/s | 3.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 382.7 ns ±26.3 | 9,800 ns | 53,966.7 ns | 63,233.3 ns | 2.6 M/s | 2.6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 1,063.1 ns ±67.4 | 24,500 ns | 54,300 ns | 55,600 ns | 940.7 K/s | 940.7 K msg/s |
| std | std · std · t0 · none | 1,089.2 ns ±55.3 | 26,000 ns | 146,000 ns | 243,200 ns | 918.1 K/s | 918.1 K msg/s |

#### chan/spsc_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 42 ns ±2.3 | 1,566.7 ns | 4,391.7 ns | 4,429.2 ns | 23.8 M/s | 23.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 75.9 ns ±1.4 | 2,028.6 ns | 7,757.1 ns | 7,814.3 ns | 13.2 M/s | 13.2 M msg/s |
| std | std · std · t0 · none | 90 ns ±1.6 | 2,541.7 ns | 9,441.7 ns | 9,550 ns | 11.1 M/s | 11.1 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 91.1 ns ±1.5 | 2,872.7 ns | 16,772.7 ns | 18,390.9 ns | 11 M/s | 11 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 125.5 ns ±6.5 | 4,787.5 ns | 20,750 ns | 182,562.5 ns | 8 M/s | 8 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 446.7 ns ±20.3 | 10,066.7 ns | 36,266.7 ns | 38,233.3 ns | 2.2 M/s | 2.2 M msg/s |

#### chan/wg10k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan-inline | hio_chan 0.1 · bench-hiochan · t0 · none | 149,649.1 ns ±22 | 14.7 ns | 16 ns | 16.3 ns | 6.7 K/s | - |
| crossfire-inline | crossfire 3.1 · bench-chan · t0 · none | 201,419 ns ±93.3 | 19.8 ns | 21.3 ns | 21.4 ns | 5 K/s | - |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 328,445.9 ns ±289.6 | 33.4 ns | 34.6 ns | 34.6 ns | 3 K/s | - |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 561,361.5 ns ±922.3 | 56 ns | 62.7 ns | 64.4 ns | 1.8 K/s | - |

#### dns/cache_hit

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio-table | tokio 1.54 · bench-dns · t1 · iocp | 90.5 ns ±0.1 | 150 ns | 241.7 ns | 358.3 ns | 11.1 M/s | - |
| hio | hio_dns 0.1 · bench-dns · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 196 ns ±0.1 | 266.7 ns | 283.3 ns | 516.7 ns | 5.1 M/s | - |

#### dns/codec_decode_reply_a4

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 616 ns ±0.7 | 650 ns | 4,300 ns | 36,100 ns | 1.6 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 5,084.4 ns ±4.4 | 5,000 ns | 6,500 ns | 6,800 ns | 196.7 K/s | - |

#### dns/codec_encode_query

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 152.4 ns ±0.3 | 171.4 ns | 171.4 ns | 214.3 ns | 6.6 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 5,176.6 ns ±11 | 6,600 ns | 8,500 ns | 11,100 ns | 193.2 K/s | - |

#### dns/local_udp_query

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 155,235.4 ns ±5,103.3 | 124,300 ns | 460,300 ns | 707,500 ns | 6.4 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · iocp | 456,438.6 ns ±26,131.6 | 495,700 ns | 1 ms | 1.3 ms | 2.2 K/s | - |

#### dns/singleflight_64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 571,773.5 ns ±34,566.5 | 2,507.8 ns | 146,053.1 ns | 184,667.2 ns | 1.7 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · iocp | 28.5 ms ±125,200 | 447,496.9 ns | 486,162.5 ns | 490,360.9 ns | 0 K/s | - |

#### fs/direct_rand_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · iocp · direct · balanced / page 4096B / interrupt / sq 256 / blk 4 | 257,900 ns ±1,037.4 | 623,000 ns | 720,100 ns | 868,600 ns | 3.9 K/s | 15.9 MB/s |

#### fs/direct_rand_4k_qd16

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · iocp · direct · balanced / page 4096B / interrupt / sq 256 / blk 4 | 2.4 ms ±3,269.4 | 2.6 ms | 2.8 ms | 2.9 ms | 0.4 K/s | 27.7 MB/s |

#### fs/direct_rand_write_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · iocp · direct · balanced / page 4096B / interrupt / sq 256 / blk 4 | 191,761.6 ns ±4,545.6 | 9.1 ms | 20.5 ms | 33.1 ms | 5.2 K/s | 21.4 MB/s |

#### fs/open_close

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 136,848.9 ns ±491.6 | 290,000 ns | 401,300 ns | 775,700 ns | 7.3 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · iocp | 202,080.4 ns ±1,022.8 | 408,800 ns | 534,400 ns | 659,300 ns | 4.9 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 212,558 ns ±671 | 399,400 ns | 484,900 ns | 590,600 ns | 4.7 K/s | - |
| hio | hio_fs 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 223,334 ns ±213.3 | 385,100 ns | 427,700 ns | 440,200 ns | 4.5 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · iocp | 227,103.4 ns ±775.4 | 389,500 ns | 524,300 ns | 581,100 ns | 4.4 K/s | - |

#### fs/rand_read_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 30,726.5 ns ±160.1 | 320,500 ns | 453,700 ns | 1 ms | 32.5 K/s | 133.3 MB/s |
| hio | hio_fs 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 51,137.6 ns ±364.1 | 428,500 ns | 809,600 ns | 1.1 ms | 19.6 K/s | 80.1 MB/s |
| compio | compio 0.19 · bench-compio · t1 · iocp | 55,723.6 ns ±524.9 | 437,300 ns | 809,600 ns | 1.1 ms | 17.9 K/s | 73.5 MB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 138,189.7 ns ±778 | 544,300 ns | 606,900 ns | 619,500 ns | 7.2 K/s | 29.6 MB/s |
| smol | smol 2.0 · bench-smol · t1 · iocp | 641,166 ns ±3,161.8 | 543,400 ns | 863,800 ns | 1.1 ms | 1.6 K/s | 6.4 MB/s |

#### fs/seq_read_1m

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 49.3 ms ±292,200 | 49.3 ms | 50.1 ms | 50.1 ms | 0 K/s | 1.4 GB/s |
| hio | hio_fs 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 57.6 ms ±585,700 | 57.6 ms | 72.1 ms | 72.1 ms | 0 K/s | 1.2 GB/s |
| compio | compio 0.19 · bench-compio · t1 · iocp | 60 ms ±790,400 | 60 ms | 75.7 ms | 75.7 ms | 0 K/s | 1.1 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 76.2 ms ±1,490,800 | 76.2 ms | 78.4 ms | 78.4 ms | 0 K/s | 881.1 MB/s |
| smol | smol 2.0 · bench-smol · t1 · iocp | 83.7 ms ±2,376,700 | 83.7 ms | 123.8 ms | 123.8 ms | 0 K/s | 801.9 MB/s |

#### fs/seq_write_1m

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| smol | smol 2.0 · bench-smol · t1 · iocp | 94.8 ms ±1,672,000 | 94.8 ms | 183.6 ms | 183.6 ms | 0 K/s | 708.2 MB/s |
| std | std · std · t0 · thread | 102.6 ms ±4,992,600 | 102.6 ms | 155.2 ms | 155.2 ms | 0 K/s | 654.3 MB/s |
| hio | hio_fs 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 103.9 ms ±1,971,600 | 103.9 ms | 189.7 ms | 189.7 ms | 0 K/s | 646 MB/s |
| compio | compio 0.19 · bench-compio · t1 · iocp | 104.8 ms ±2,591,600 | 104.8 ms | 114.9 ms | 114.9 ms | 0 K/s | 640.3 MB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 116.8 ms ±2,506,300 | 116.8 ms | 146.1 ms | 146.1 ms | 0 K/s | 574.5 MB/s |

#### fs/writev_batch

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 187,738.5 ns ±2,149.2 | 1.6 ms | 39.5 ms | 43 ms | 5.3 K/s | 87.3 MB/s |
| std | std · std · t0 · thread | 272,414.5 ns ±6,966.4 | 35 ms | 55.2 ms | 58.1 ms | 3.7 K/s | 60.1 MB/s |
| compio | compio 0.19 · bench-compio · t1 · iocp | 509,953.9 ns ±19,065.6 | 33.2 ms | 39.4 ms | 41.9 ms | 2 K/s | 32.1 MB/s |

#### mock/chaos_echo_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 19,750.4 ns ±71.4 | 23,000 ns | 72,900 ns | 103,600 ns | 50.6 K/s | 207.4 MB/s |

#### mock/tcp_echo_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 15,703.2 ns ±22.6 | 17,300 ns | 18,100 ns | 19,200 ns | 63.7 K/s | 260.8 MB/s |

#### mock/wake_storm

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 78.5 ns ±0 | 84.6 ns | 84.6 ns | 161.5 ns | 12.7 M/s | - |

#### net/tcp_conn_rate

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 517,153.3 ns ±51,625.6 | 498,100 ns | 1.1 ms | 1.1 ms | 1.9 K/s | - |
| std | std · std · t0 · thread | 650,483.8 ns ±26,451.3 | 1 ms | 1.5 ms | 1.9 ms | 1.5 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · iocp | 963,268 ns ±8,084 | 1.3 ms | 1.8 ms | 1.9 ms | 1 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 1 ms ±3,533.3 | 1.3 ms | 1.6 ms | 1.6 ms | 1 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · iocp | 1.5 ms ±203,693.5 | 1.4 ms | 1.6 ms | 1.6 ms | 0.7 K/s | - |

#### net/tcp_echo_64b

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 71,652.4 ns ±4,698.5 | 1.2 ms | 1.7 ms | 1.8 ms | 14 K/s | - |
| hio-lowmem | hio_net 0.1 · bench · t1 · iocp · low_memory / page 4096B / interrupt / sq 128 / blk 2 | 71,889.8 ns ±1,479.6 | 93,100 ns | 193,900 ns | 207,700 ns | 13.9 K/s | - |
| hio | hio_net 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 74,180.8 ns ±7,282.8 | 106,300 ns | 230,300 ns | 260,100 ns | 13.5 K/s | - |
| hio-throughput | hio_net 0.1 · bench · t1 · iocp · throughput / page 4096B / interrupt / sq 512 / blk 4 | 75,591.8 ns ±4,693 | 67,800 ns | 177,900 ns | 180,900 ns | 13.2 K/s | - |
| hio-latency | hio_net 0.1 · bench · t1 · iocp · latency / page 4096B / interrupt / sq 256 / blk 4 | 82,532.8 ns ±5,280.2 | 122,600 ns | 209,500 ns | 212,300 ns | 12.1 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · iocp | 138,926.6 ns ±551.6 | 1.2 ms | 1.9 ms | 2.9 ms | 7.2 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · iocp | 153,728.7 ns ±1,002.9 | 1.4 ms | 1.7 ms | 1.8 ms | 6.5 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 165,963.5 ns ±822 | 1.3 ms | 1.6 ms | 1.8 ms | 6 K/s | - |
| hio-napi | hio_net 0.1 · bench · t1 · iocp · NAPI wymaga Linuxa | Nie dotyczy | - | - | - | - | - |

#### net/tcp_echo_mesh

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · iocp | 45,445.6 ns ±1,206.4 | 757,475 ns | 830,750 ns | 3.1 ms | 22 K/s | - |
| std | std · std · t0 · thread · wiersz siatki wielordzeniowej zaimplementowano wyłącznie dla hio | Nie dotyczy | - | - | - | - | - |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp · wiersz siatki wielordzeniowej zaimplementowano wyłącznie dla hio | Nie dotyczy | - | - | - | - | - |
| smol | smol 2.0 · bench-smol · t1 · iocp · wiersz siatki wielordzeniowej zaimplementowano wyłącznie dla hio | Nie dotyczy | - | - | - | - | - |
| compio | compio 0.19 · bench-compio · t1 · iocp · wiersz siatki wielordzeniowej zaimplementowano wyłącznie dla hio | Nie dotyczy | - | - | - | - | - |

#### net/tcp_echo_multi_64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 1.1 ms ±14,370.3 | 436,523.4 ns | 454,182.8 ns | 712,218.8 ns | 0.9 K/s | - |
| hio | hio_net 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 4 ms ±101,413.6 | 59,742.2 ns | 73,840.6 ns | 83,029.7 ns | 0.3 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 59.4 ms ±203,500 | 930,532.8 ns | 970,001.6 ns | 993,359.4 ns | 0 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · iocp | 60.9 ms ±573,300 | 945,404.7 ns | 989,464.1 ns | 989,910.9 ns | 0 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · iocp · scena nie jest zaimplementowana dla compio | Nie dotyczy | - | - | - | - | - |

#### net/tcp_pipe_64k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 113.9 ms ±703,200 | 113.9 ms | 118.4 ms | 118.4 ms | 0 K/s | 589.1 MB/s |
| smol | smol 2.0 · bench-smol · t1 · iocp | 234 ms ±8,609,500 | 234 ms | 250.1 ms | 250.1 ms | 0 K/s | 286.8 MB/s |
| compio | compio 0.19 · bench-compio · t1 · iocp | 235.3 ms ±3,396,700 | 235.3 ms | 250.5 ms | 250.5 ms | 0 K/s | 285.2 MB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 241.4 ms ±11,362,700 | 241.4 ms | 263.5 ms | 263.5 ms | 0 K/s | 278 MB/s |
| hio | hio_net 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 246.1 ms ±11,412,700 | 246.1 ms | 274.6 ms | 274.6 ms | 0 K/s | 272.7 MB/s |

#### net/tcp_proxy_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 124,469.9 ns ±11,176.1 | 1.4 ms | 1.8 ms | 1.8 ms | 8 K/s | - |
| hio | hio_net 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 172,934.1 ns ±10,114.6 | 176,200 ns | 283,900 ns | 502,600 ns | 5.8 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · iocp | 360,000.9 ns ±1,932.1 | 2.7 ms | 3.2 ms | 3.5 ms | 2.8 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp · tokio proxy scene hangs on Windows (issue 197) | Nie dotyczy | - | - | - | - | - |
| compio | compio 0.19 · bench-compio · t1 · iocp · scene not implemented for compio | Nie dotyczy | - | - | - | - | - |

#### net/udp_batch_64

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 2.6 ms ±1,182,817.1 | 65,457.8 ns | 76,265.6 ns | 189,523.4 ns | 0.4 K/s | 24.9 K msg/s |
| hio | hio_net 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 4.5 ms ±235,975 | 70,042.2 ns | 129,100 ns | 142,835.9 ns | 0.2 K/s | 14.2 K msg/s |
| smol | smol 2.0 · bench-smol · t1 · iocp | 5 ms ±7,092.9 | 87,884.4 ns | 99,587.5 ns | 125,867.2 ns | 0.2 K/s | 12.8 K msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 5 ms ±17,578.6 | 89,296.9 ns | 102,262.5 ns | 102,864.1 ns | 0.2 K/s | 12.7 K msg/s |
| compio | compio 0.19 · bench-compio · t1 · iocp · scene not implemented for compio | Nie dotyczy | - | - | - | - | - |

#### net/udp_managed_64

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-managed | hio_net 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 1.5 ms ±239,157.7 | 34,556.3 ns | 81,587.5 ns | 212,840.6 ns | 0.7 K/s | 21.5 K msg/s |
| hio-classic | hio_net 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 1.9 ms ±330,787.3 | 69,693.8 ns | 79,796.9 ns | 149,012.5 ns | 0.5 K/s | 16.6 K msg/s |

#### net/udp_pingpong

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 114,063.4 ns ±619.4 | 546,300 ns | 733,900 ns | 5.5 ms | 8.8 K/s | - |
| hio | hio_net 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 124,038.1 ns ±3,059.6 | 106,400 ns | 211,400 ns | 216,300 ns | 8.1 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · iocp | 155,688.2 ns ±516.1 | 763,200 ns | 924,400 ns | 927,700 ns | 6.4 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · iocp | 161,081.6 ns ±178.8 | 850,400 ns | 946,200 ns | 991,300 ns | 6.2 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 175,918.5 ns ±469.1 | 884,600 ns | 1 ms | 1.1 ms | 5.7 K/s | - |

#### queue/mpmc_round_b1024

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 62.4 ns ±0 | 64.7 ns | 70.6 ns | 76.5 ns | 16 M/s | 16 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 63.5 ns ±0 | 68.8 ns | 312.5 ns | 312.5 ns | 15.7 M/s | 15.7 M msg/s |

#### queue/mpmc_seg_round

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 111.3 ns ±0 | 111.1 ns | 166.7 ns | 233.3 ns | 9 M/s | 9 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 133.8 ns ±0.1 | 112.5 ns | 237.5 ns | 237.5 ns | 7.5 M/s | 7.5 M msg/s |

#### queue/mpmc_seg_xthread4

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 4.3 ms ±33,800 | 4.3 ms | 4.5 ms | 4.5 ms | 0.2 K/s | 15.4 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 5.1 ms ±99,500 | 5.1 ms | 5.4 ms | 5.4 ms | 0.2 K/s | 12.8 M msg/s |

#### queue/mpmc_xthread4_b1024

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 3 ms ±39,800 | 3 ms | 3.1 ms | 3.1 ms | 0.3 K/s | 21.8 M msg/s |
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 4 ms ±238,400 | 4 ms | 4.5 ms | 4.5 ms | 0.3 K/s | 16.5 M msg/s |

#### queue/one_round

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-one | hio_queue 0.1 · default · t0 · none | 22.5 ns ±0 | 24.4 ns | 24.4 ns | 26.7 ns | 44.4 M/s | 44.4 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 63.4 ns ±0 | 68.8 ns | 87.5 ns | 293.8 ns | 15.8 M/s | 15.8 M msg/s |

#### queue/spsc_round_b1024

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-spsc | hio_queue 0.1 · default · t0 · none | 28.9 ns ±0 | 31.4 ns | 137.1 ns | 140 ns | 34.7 M/s | 34.7 M msg/s |
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 34.6 ns ±0 | 37.9 ns | 65.5 ns | 169 ns | 28.9 M/s | 28.9 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 63.5 ns ±0.1 | 68.8 ns | 306.3 ns | 312.5 ns | 15.7 M/s | 15.7 M msg/s |

#### queue/spsc_seg_round

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 35.5 ns ±0 | 37.9 ns | 165.5 ns | 175.9 ns | 28.1 M/s | 28.1 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 133.9 ns ±0.1 | 125 ns | 237.5 ns | 250 ns | 7.5 M/s | 7.5 M msg/s |

#### queue/spsc_seg_xthread

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 2 ms ±48,000 | 2 ms | 2.2 ms | 2.2 ms | 0.5 K/s | 33.3 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 4.8 ms ±57,000 | 4.8 ms | 5 ms | 5 ms | 0.2 K/s | 13.6 M msg/s |

#### queue/spsc_xthread_b1024

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 3 ms ±84,200 | 3 ms | 3.1 ms | 3.1 ms | 0.3 K/s | 22.2 M msg/s |
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 3.6 ms ±47,600 | 3.6 ms | 3.8 ms | 3.8 ms | 0.3 K/s | 18.4 M msg/s |
| hio-spsc | hio_queue 0.1 · default · t0 · none | 4.5 ms ±95,300 | 4.5 ms | 4.8 ms | 4.8 ms | 0.2 K/s | 14.4 M msg/s |

#### req/http_body_64k

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · iocp | 159,455.3 ns ±4,016.9 | 1.3 ms | 2.1 ms | 2.2 ms | 6.3 K/s | 411 MB/s |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · iocp | 172,859.2 ns ±3,500 | 1.6 ms | 2 ms | 2 ms | 5.8 K/s | 379.1 MB/s |
| hio-req | hio_req 0.1 · bench-req · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 213,801.9 ns ±4,970.1 | 1.6 ms | 1.9 ms | 2 ms | 4.7 K/s | 306.5 MB/s |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 276,087.7 ns ±6,615.7 | 1.7 ms | 1.9 ms | 12 ms | 3.6 K/s | 237.4 MB/s |

#### req/http_concurrent_16

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · iocp | 39,340.6 ns ±800.9 | 282,606.3 ns | 383,187.5 ns | 421,475 ns | 25.4 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 106,552 ns ±500.4 | 698,987.5 ns | 731,275 ns | 798,581.3 ns | 9.4 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · iocp | 125,554.6 ns ±838.3 | 772,525 ns | 842,493.8 ns | 844,568.8 ns | 8 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 225,093.4 ns ±1,169.1 | 933,487.5 ns | 986,768.8 ns | 1.1 ms | 4.4 K/s | - |

#### req/http_keepalive

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-req | hio_req 0.1 · bench-req · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 88,170.9 ns ±4,061.3 | 1.6 ms | 1.7 ms | 1.7 ms | 11.3 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · iocp | 118,900.7 ns ±11,671.4 | 1.7 ms | 2.2 ms | 2.2 ms | 8.4 K/s | - |
| hyper-mt | hyper 1.13 · bench-hyper · t4 · iocp | 119,480.9 ns ±1,717.7 | 1.6 ms | 1.8 ms | 1.9 ms | 8.4 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 228,819.6 ns ±19,250.9 | 1.7 ms | 2 ms | 2.2 ms | 4.4 K/s | - |

#### req/https_keepalive

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · iocp | 104,263.7 ns ±4,951.2 | 2.8 ms | 3.7 ms | 3.8 ms | 9.6 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 129,394 ns ±3,844.6 | 2.8 ms | 3.5 ms | 3.6 ms | 7.7 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · iocp | 146,753.4 ns ±6,701 | 2.8 ms | 3.7 ms | 4 ms | 6.8 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 249,239.7 ns ±20,436.1 | 2.8 ms | 3.6 ms | 3.7 ms | 4 K/s | - |

#### slab/dense_insert_remove

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 9.2 ns ±0 | 10.1 ns | 10.1 ns | 11 ns | 108.5 M/s | - |
| hio-dense | hio_slab 0.1 · default · t0 · none | 12.7 ns ±0 | 13.9 ns | 17.7 ns | 62 ns | 78.9 M/s | - |

#### slab/dense_lookup_hot

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-dense | hio_slab 0.1 · default · t0 · none | 6.4 ns ±0 | 7 ns | 7 ns | 8.9 ns | 157 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 6.4 ns ±0 | 7 ns | 31.8 ns | 33.1 ns | 156.8 M/s | - |

#### slab/gen_insert_remove

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 9.2 ns ±0 | 10.1 ns | 39.4 ns | 44 ns | 108.5 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 9.2 ns ±0 | 10.1 ns | 10.1 ns | 11 ns | 108.4 M/s | - |
| hio-gen | hio_slab 0.1 · default · t0 · none | 35.2 ns ±0 | 37.9 ns | 37.9 ns | 44.8 ns | 28.4 M/s | - |

#### slab/gen_lookup_hot

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 6.4 ns ±0 | 7 ns | 7 ns | 8.2 ns | 157.3 M/s | - |
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 7.5 ns ±0 | 8.2 ns | 9 ns | 11.2 ns | 133.1 M/s | - |
| hio-gen | hio_slab 0.1 · default · t0 · none | 11.1 ns ±0 | 12.1 ns | 12.1 ns | 13.2 ns | 90.3 M/s | - |

#### slab/insert_remove

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 9.2 ns ±0 | 10.1 ns | 10.1 ns | 11.9 ns | 108.5 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 9.2 ns ±0 | 10.1 ns | 13.8 ns | 44 ns | 108.5 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 36.4 ns ±0 | 39.3 ns | 53.6 ns | 192.9 ns | 27.5 M/s | - |

#### slab/lookup_hot

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 6.4 ns ±0 | 7 ns | 7 ns | 7.6 ns | 156.8 M/s | - |
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 7.5 ns ±0 | 8.3 ns | 14.3 ns | 37.6 ns | 133 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 14.9 ns ±0 | 14.7 ns | 19.1 ns | 29.4 ns | 67.3 M/s | - |

#### spawn/blocking_batch64

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · iocp | 33,650 ns ±175.2 | 528.1 ns | 2,082.8 ns | 3,145.3 ns | 29.7 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 8.1 ms ±3,514,595.2 | 2,153.1 ns | 952,696.9 ns | 1.8 ms | 0.1 K/s | - |

#### spawn/blocking_round

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · iocp | 12,095.7 ns ±140.5 | 12,200 ns | 47,200 ns | 192,000 ns | 82.7 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 25,089 ns ±2,244.5 | 47,000 ns | 140,700 ns | 148,000 ns | 39.9 K/s | - |

#### spawn/done

| Implementacja | Metadane | Czas pojedynczego | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 417.3 ns ±0.1 | 633.3 ns | 2,066.7 ns | 2,066.7 ns | 2.4 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · iocp | 1,082.1 ns ±0.6 | 1,300 ns | 5,900 ns | 6,000 ns | 924.1 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 1,867 ns ±0.7 | 16,100 ns | 27,000 ns | 27,500 ns | 535.6 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · iocp | 2,078.4 ns ±3.1 | 6,600 ns | 15,200 ns | 16,200 ns | 481.2 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · iocp | 6,209.9 ns ±334.4 | 7,400 ns | 89,300 ns | 112,800 ns | 161 K/s | - |

#### spawn/many_batch

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 29,171.2 ns ±36.4 | 460.9 ns | 575 ns | 578.1 ns | 34.3 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · iocp | 51,059.7 ns ±33.9 | 776.6 ns | 940.6 ns | 957.8 ns | 19.6 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 78,887.4 ns ±81.3 | 1,446.9 ns | 1,718.8 ns | 1,795.3 ns | 12.7 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · iocp | 81,714.6 ns ±209.7 | 1,329.7 ns | 1,592.2 ns | 1,601.6 ns | 12.2 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · iocp | 112,751 ns ±6,685.7 | 1,323.4 ns | 2,753.1 ns | 3,846.9 ns | 8.9 K/s | - |

#### spawn/remote_wake

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| hio-mesh | hio-mesh · t1 · none | 36,395.3 ns ±119.5 | 20,300 ns | 83,500 ns | 88,800 ns | 27.5 K/s | - |

#### spawn/yield_rt

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 140.4 ns ±0 | 212.5 ns | 287.5 ns | 325 ns | 7.1 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · iocp | 158.7 ns ±0.1 | 185.7 ns | 742.9 ns | 757.1 ns | 6.3 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · iocp | 216.2 ns ±0.1 | 680 ns | 1,060 ns | 1,700 ns | 4.6 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · iocp | 319 ns ±0.2 | 1,450 ns | 3,375 ns | 3,800 ns | 3.1 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 8,543.1 ns ±4.8 | 23,500 ns | 35,000 ns | 48,700 ns | 117.1 K/s | - |

#### sync/gate_round

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 1.7 ns ±0 | 2.9 ns | 3.3 ns | 4 ns | 578.3 M/s | - |

#### sync/mpsc_pair

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 92.7 ns ±0.2 | 381.8 ns | 1,054.5 ns | 1,118.2 ns | 10.8 M/s | 10.8 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 434.3 ns ±0.3 | 7,133.3 ns | 11,033.3 ns | 11,100 ns | 2.3 M/s | 2.3 M msg/s |

#### sync/mutex_lock

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 25.9 ns ±0 | 43.6 ns | 156.4 ns | 156.4 ns | 38.5 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 254.3 ns ±0.4 | 3,775 ns | 6,375 ns | 6,400 ns | 3.9 M/s | - |

#### sync/notify_pingpong

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 388.4 ns ±0.6 | 1,033.3 ns | 2,733.3 ns | 3,300 ns | 2.6 M/s | 2.6 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 1,228.4 ns ±2.8 | 18,100 ns | 31,000 ns | 37,500 ns | 814.1 K/s | 814.1 K msg/s |

#### sync/oneshot_rt

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 536.9 ns ±0.6 | 850 ns | 3,200 ns | 3,200 ns | 1.9 M/s | 1.9 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 657.8 ns ±1 | 7,500 ns | 12,900 ns | 13,100 ns | 1.5 M/s | 1.5 M msg/s |

#### sync/rwlock_read

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 26.5 ns ±0 | 44.7 ns | 50 ns | 65.8 ns | 37.7 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 244.8 ns ±0.2 | 3,020 ns | 5,180 ns | 5,280 ns | 4.1 M/s | - |

#### sync/rwlock_write

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 24.2 ns ±0 | 40.5 ns | 45.2 ns | 59.5 ns | 41.3 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 248.6 ns ±0.6 | 3,040 ns | 5,280 ns | 19,840 ns | 4 M/s | - |

#### sync/sem_round

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 42.7 ns ±0 | 75 ns | 83.3 ns | 112.5 ns | 23.4 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 249.4 ns ±0.1 | 3,040 ns | 5,220 ns | 5,240 ns | 4 M/s | - |

#### timer/arm_cancel

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 147.7 ns ±0 | 228.6 ns | 900 ns | 928.6 ns | 6.8 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · iocp | 415.6 ns ±0.4 | 466.7 ns | 533.3 ns | 700 ns | 2.4 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · iocp | 632.2 ns ±4 | 3,200 ns | 10,700 ns | 54,500 ns | 1.6 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · iocp | 1,160 ns ±87.7 | 4,300 ns | 9,800 ns | 18,500 ns | 862.1 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 2,431.1 ns ±9.2 | 1.2 ms | 1.4 ms | 1.6 ms | 411.3 K/s | - |

#### timer/fire_batch

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| smol | smol 2.0 · bench-smol · t1 · iocp | 119,792.7 ns ±891.1 | 2,012.5 ns | 234,654.7 ns | 234,701.6 ns | 8.3 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · iocp | 128,857.7 ns ±165.8 | 1,975 ns | 2,298.4 ns | 3,343.8 ns | 7.8 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · iocp | 15.3 ms ±12,033.3 | 238,631.3 ns | 242,134.4 ns | 242,515.6 ns | 0.1 K/s | - |

#### timer/fire_batch_virtual

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 700,477.5 ns ±206.9 | 704.5 ns | 728.4 ns | 730.8 ns | 1.4 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 3.4 ms ±9,515 | 3,447 ns | 3,880.4 ns | 3,995.2 ns | 0.3 K/s | - |

#### timer/timeout_ready

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| compio | compio 0.19 · bench-compio · t1 · iocp | 18.4 ns ±0 | 21.8 ns | 23.6 ns | 29.1 ns | 54.3 M/s | - |
| hio | hio 0.1 · default · t1 · hio_exec | 41.4 ns ±0 | 68 ns | 100 ns | 132 ns | 24.2 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · iocp | 125.3 ns ±0 | 687.5 ns | 1,662.5 ns | 1,687.5 ns | 8 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 203.1 ns ±0.2 | 2,880 ns | 4,980 ns | 25,260 ns | 4.9 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · iocp | 320 ns ±0.4 | 1,025 ns | 2,575 ns | 2,625 ns | 3.1 M/s | - |

#### tls/echo_4k

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · iocp | 106,425.2 ns ±3,290.1 | 124,400 ns | 281,700 ns | 284,100 ns | 9.4 K/s | - |
| hio | hio_tls 0.1 · bench-tls · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 110,615.1 ns ±6,816.6 | 141,000 ns | 242,400 ns | 245,200 ns | 9 K/s | - |

#### tls/handshake_full

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · iocp | 1.3 ms ±5,759 | 1.4 ms | 2.1 ms | 2.6 ms | 0.8 K/s | - |
| hio | hio_tls 0.1 · bench-tls · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 1.4 ms ±4,984.8 | 1.5 ms | 1.9 ms | 2.1 ms | 0.7 K/s | - |

#### tls/handshake_resume

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| hio | hio_tls 0.1 · bench-tls · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 1.4 ms ±14,191.7 | 1.5 ms | 2.5 ms | 2.6 ms | 0.7 K/s | - |
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · iocp | 6.9 ms ±973,461.8 | 1.5 ms | 17.3 ms | 19 ms | 0.1 K/s | - |

#### tls/pipe_64k

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · iocp | 72 ms ±2,316,200 | 72 ms | 75.9 ms | 75.9 ms | 0 K/s | 233.1 MB/s |
| hio | hio_tls 0.1 · bench-tls · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 4 | 81.5 ms ±144,500 | 81.5 ms | 82 ms | 82 ms | 0 K/s | 205.9 MB/s |

### sea（linux/x86_64，4 wątki）

Odcisk palca `6bb0a9a510efe1e5`

#### buf/alloc_free_1m

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 17,331 ns ±582 | 13,266 ns | 33,771 ns | 66,981 ns | 57.7 K/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 18,080.7 ns ±819.5 | 12,901 ns | 104,495 ns | 109,136 ns | 55.3 K/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 18,720.1 ns ±522.4 | 13,366 ns | 53,324 ns | 56,528 ns | 53.4 K/s | - |
| vec | std · std · t0 · none | 19,587.6 ns ±681.3 | 17,360 ns | 81,276 ns | 124,295 ns | 51.1 K/s | - |

#### buf/alloc_free_4k

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 70 ns ±0.6 | 81.9 ns | 114.4 ns | 117.7 ns | 14.3 M/s | - |
| vec | std · std · t0 · none | 78.7 ns ±4.2 | 71.3 ns | 74.5 ns | 81.5 ns | 12.7 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 81.2 ns ±0.7 | 72.8 ns | 137.3 ns | 145.9 ns | 12.3 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 104.4 ns ±1.5 | 94 ns | 176.5 ns | 177.7 ns | 9.6 M/s | - |

#### buf/alloc_free_64b

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| vec | std · std · t0 · none | 61.8 ns ±1 | 62.1 ns | 372.2 ns | 853.2 ns | 16.2 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 62.6 ns ±0.5 | 63.1 ns | 73.3 ns | 509.7 ns | 16 M/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 64.8 ns ±3.6 | 60.1 ns | 553.5 ns | 1,547.7 ns | 15.4 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 92.3 ns ±0.4 | 92.4 ns | 95.6 ns | 101.5 ns | 10.8 M/s | - |

#### buf/alloc_free_64k

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| hio-aligned | hio_buf 0.1 · default · t0 · none | 15,888.1 ns ±182.8 | 13,577 ns | 29,597 ns | 29,753 ns | 62.9 K/s | - |
| vec | std · std · t0 · none | 17,858.1 ns ±183.4 | 17,264 ns | 76,359 ns | 78,616 ns | 56 K/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 18,077.6 ns ±290.9 | 14,293 ns | 39,797 ns | 46,270 ns | 55.3 K/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 18,271.5 ns ±484.7 | 15,561 ns | 73,142 ns | 86,610 ns | 54.7 K/s | - |

#### buf/clone_handle

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 4.7 ns ±0 | 4.8 ns | 4.9 ns | 5.6 ns | 210.7 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 26.7 ns ±0.1 | 26.8 ns | 30.2 ns | 30.8 ns | 37.4 M/s | - |
| vec | std · std · t0 · none | 192.3 ns ±1 | 191.2 ns | 222.7 ns | 1,902.7 ns | 5.2 M/s | 21.3 GB/s |

#### buf/fill

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Metryka dodatkowa |
|---|---|---|---|---|---|---|---|
| vec | std · std · t0 · none | 37 ns ±0.4 | 37.3 ns | 66 ns | 269.5 ns | 27 M/s | 110.7 GB/s |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 40.8 ns ±2 | 38.4 ns | 59.5 ns | 60.1 ns | 24.5 M/s | 100.5 GB/s |
| hio-local | hio_buf 0.1 · default · t0 · none | 42.6 ns ±0.4 | 65.7 ns | 75.5 ns | 78.2 ns | 23.5 M/s | 96.2 GB/s |

#### buf/pool_1m

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Metryka pomocnicza |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 2.8 ns ±0.1 | 2.7 ns | 4.7 ns | 4.7 ns | 360.1 M/s | - |

#### buf/pool_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Metryka pomocnicza |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 36.7 ns ±0.2 | 35.3 ns | 47.7 ns | 246.6 ns | 27.3 M/s | - |

#### buf/pool_64b

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Metryka pomocnicza |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 36.6 ns ±0.5 | 35.9 ns | 36.7 ns | 49.4 ns | 27.3 M/s | - |

#### buf/pool_64k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Metryka pomocnicza |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 37.7 ns ±0.6 | 36.1 ns | 38.3 ns | 42.7 ns | 26.5 M/s | - |

#### buf/split_view

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Metryka pomocnicza |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 4.1 ns ±0 | 4.2 ns | 4.9 ns | 6.6 ns | 241.4 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 28.7 ns ±0.1 | 28.7 ns | 29.2 ns | 33.4 ns | 34.9 M/s | - |

#### chan/async_spsc_b100

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Metryka pomocnicza |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 37.7 ns ±0.2 | 159.4 ns | 405 ns | 503.3 ns | 26.5 M/s | 26.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 46 ns ±2.4 | 220.5 ns | 530.3 ns | 664.1 ns | 21.7 M/s | 21.7 M msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 49.9 ns ±1 | 232.3 ns | 912 ns | 995.3 ns | 20 M/s | 20 M msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 63.1 ns ±0.2 | 286.1 ns | 878.8 ns | 1,177.1 ns | 15.8 M/s | 15.8 M msg/s |
| async-channel | async-channel 2.5 · bench-chan · t1 · none | 136.5 ns ±1.5 | 775.5 ns | 2,234.4 ns | 2,757.6 ns | 7.3 M/s | 7.3 M msg/s |

#### chan/mpmc16_b100

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Metryka pomocnicza |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 216.6 ns ±12.3 | 23,953.2 ns | 94,950 ns | 199,750.3 ns | 4.6 M/s | 4.6 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 231.7 ns ±13.9 | 22,200.4 ns | 64,485 ns | 134,912.9 ns | 4.3 M/s | 4.3 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 245.9 ns ±48.9 | 26,049.4 ns | 87,004.3 ns | 87,312.1 ns | 4.1 M/s | 4.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 345.5 ns ±30.8 | 23,175 ns | 171,306.1 ns | 171,530.7 ns | 2.9 M/s | 2.9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 907.4 ns ±89.1 | 50,967.2 ns | 191,362.5 ns | 1.4 ms | 1.1 M/s | 1.1 M msg/s |

#### chan/mpmc16_unbounded

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Metryka pomocnicza |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 105.7 ns ±15.1 | 19,195.8 ns | 75,756.6 ns | 76,963.4 ns | 9.5 M/s | 9.5 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 114.2 ns ±7.7 | 26,769.6 ns | 82,810.1 ns | 111,911.6 ns | 8.8 M/s | 8.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 121.5 ns ±34.7 | 24,693.8 ns | 175,078 ns | 182,410.6 ns | 8.2 M/s | 8.2 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 125 ns ±6.5 | 23,609.3 ns | 80,618.4 ns | 96,142.2 ns | 8 M/s | 8 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 474.7 ns ±62.4 | 51,670.8 ns | 107,547.7 ns | 150,276.6 ns | 2.1 M/s | 2.1 M msg/s |

#### chan/mpmc2_b100

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Metryka pomocnicza |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 165.4 ns ±35.5 | 10,222 ns | 33,624.8 ns | 39,044.7 ns | 6 M/s | 6 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 189.5 ns ±67.7 | 11,942 ns | 160,396.7 ns | 477,769 ns | 5.3 M/s | 5.3 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 212.3 ns ±51.2 | 15,050.3 ns | 45,918.8 ns | 81,055.3 ns | 4.7 M/s | 4.7 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 503.5 ns ±19.7 | 29,792.5 ns | 75,001 ns | 75,142.5 ns | 2 M/s | 2 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 749.6 ns ±232.1 | 26,429.5 ns | 243,762.5 ns | 586,050 ns | 1.3 M/s | 1.3 M msg/s |

#### chan/mpmc2_unbounded

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Metryka pomocnicza |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 35.4 ns ±2.8 | 2,049.6 ns | 44,087.5 ns | 46,003.1 ns | 28.2 M/s | 28.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 95.9 ns ±12.2 | 5,190.1 ns | 23,373.5 ns | 25,338.5 ns | 10.4 M/s | 10.4 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 103.4 ns ±7.2 | 6,227.2 ns | 14,969.2 ns | 20,207.5 ns | 9.7 M/s | 9.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 106.6 ns ±20.1 | 5,302.2 ns | 57,279.5 ns | 115,830.1 ns | 9.4 M/s | 9.4 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 230.6 ns ±14 | 15,561.5 ns | 85,229 ns | 233,162.5 ns | 4.3 M/s | 4.3 M msg/s |

#### chan/mpmc4_b100

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Metryka pomocnicza |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 180.3 ns ±25.8 | 22,076 ns | 69,132.5 ns | 70,304.8 ns | 5.5 M/s | 5.5 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 230.3 ns ±17.8 | 35,252.8 ns | 152,245.3 ns | 191,951.3 ns | 4.3 M/s | 4.3 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 288.2 ns ±28.3 | 22,783.8 ns | 42,364.3 ns | 360,059.3 ns | 3.5 M/s | 3.5 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 309.8 ns ±29.9 | 19,292.5 ns | 297,324.3 ns | 305,214.8 ns | 3.2 M/s | 3.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 636.8 ns ±45.2 | 35,858.8 ns | 156,330 ns | 6.1 ms | 1.6 M/s | 1.6 M msg/s |

#### chan/mpmc4_unbounded

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Metryka pomocnicza |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 39.1 ns ±1.7 | 4,624.4 ns | 104,514.3 ns | 186,928.4 ns | 25.6 M/s | 25.6 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 112 ns ±6.2 | 10,613.1 ns | 32,598.1 ns | 42,667.8 ns | 8.9 M/s | 8.9 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 119 ns ±6.1 | 12,883.3 ns | 28,454.6 ns | 31,642.9 ns | 8.4 M/s | 8.4 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 124 ns ±25.3 | 15,007.5 ns | 71,713.4 ns | 72,987.5 ns | 8.1 M/s | 8.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 308.1 ns ±25.4 | 28,344.3 ns | 84,912.8 ns | 124,663.8 ns | 3.2 M/s | 3.2 M msg/s |

#### chan/mpmc8_b100

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Metryka pomocnicza |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 199.8 ns ±12.8 | 23,474.9 ns | 68,061.4 ns | 81,836.3 ns | 5 M/s | 5 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 229.4 ns ±14 | 30,481.8 ns | 107,584.4 ns | 281,022.6 ns | 4.4 M/s | 4.4 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 249.9 ns ±34.1 | 20,300.8 ns | 99,811.9 ns | 160,282.6 ns | 4 M/s | 4 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 314 ns ±45 | 24,828.8 ns | 373,111.8 ns | 672,924.1 ns | 3.2 M/s | 3.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 844.1 ns ±49.9 | 43,724.6 ns | 160,632.8 ns | 215,345.3 ns | 1.2 M/s | 1.2 M msg/s |

#### chan/mpmc8_unbounded

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Metryka pomocnicza |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 42.6 ns ±4.1 | 6,739.7 ns | 99,666.3 ns | 144,149.2 ns | 23.5 M/s | 23.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 102 ns ±5.2 | 28,693.6 ns | 136,390.3 ns | 149,121.8 ns | 9.8 M/s | 9.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 125.4 ns ±2.7 | 25,532.1 ns | 132,188.1 ns | 328,106 ns | 8 M/s | 8 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 129.1 ns ±7.9 | 21,055.9 ns | 48,004.4 ns | 143,891.8 ns | 7.7 M/s | 7.7 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 378.2 ns ±44.1 | 42,901.9 ns | 247,411.8 ns | 283,221.6 ns | 2.6 M/s | 2.6 M msg/s |

#### chan/mpsc16_b100

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Metryka pomocnicza |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 162.5 ns ±7.5 | 9,014.9 ns | 105,905.9 ns | 138,035.9 ns | 6.2 M/s | 6.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 181.5 ns ±35.1 | 9,960.9 ns | 48,427.7 ns | 62,250.1 ns | 5.5 M/s | 5.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 208.1 ns ±15.8 | 7,336.2 ns | 12,699.2 ns | 13,334.5 ns | 4.8 M/s | 4.8 M msg/s |
| std | std · std · t0 · none | 2,180.9 ns ±297.6 | 10,355.6 ns | 31,751.9 ns | 46,181.3 ns | 458.5 K/s | 458.4 K msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 2,482.2 ns ±270.2 | 8,998.9 ns | 77,272 ns | 77,572.3 ns | 402.9 K/s | 402.8 K msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 4,996.7 ns ±338.1 | 16,542.8 ns | 75,759.8 ns | 116,701.9 ns | 200.1 K/s | 200 K msg/s |

#### chan/mpsc16_unbounded

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Metryka pomocnicza |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 42 ns ±1.6 | 11,476.8 ns | 92,578.3 ns | 150,602.9 ns | 23.8 M/s | 23.8 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 81.1 ns ±4.1 | 9,303.2 ns | 30,523.2 ns | 51,463.3 ns | 12.3 M/s | 12.3 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 155.8 ns ±6.7 | 7,827.3 ns | 67,776.4 ns | 97,742.2 ns | 6.4 M/s | 6.4 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 158.8 ns ±13.1 | 8,539.5 ns | 33,920.9 ns | 54,969.1 ns | 6.3 M/s | 6.3 M msg/s |
| std | std · std · t0 · none | 160.9 ns ±2.9 | 9,696.6 ns | 29,282.5 ns | 29,315.2 ns | 6.2 M/s | 6.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 185.8 ns ±7.4 | 10,250.1 ns | 27,648.1 ns | 28,773.1 ns | 5.4 M/s | 5.4 M msg/s |

#### chan/mpsc1_b100

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Metryka pomocnicza |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 66.2 ns ±9.3 | 2,510.1 ns | 10,374.7 ns | 14,703.1 ns | 15.1 M/s | 15.1 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 91.9 ns ±25.3 | 2,729.4 ns | 8,936.6 ns | 16,757.5 ns | 10.9 M/s | 10.9 M msg/s |
| std | std · std · t0 · none | 227.4 ns ±40.2 | 6,286.6 ns | 26,216.8 ns | 26,370.6 ns | 4.4 M/s | 4.4 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 269.8 ns ±15.6 | 8,737.8 ns | 39,681.3 ns | 47,870.5 ns | 3.7 M/s | 3.7 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 331.9 ns ±10.1 | 7,783.3 ns | 24,456 ns | 29,342.8 ns | 3 M/s | 3 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 6,503.9 ns ±715.9 | 22,920 ns | 93,735 ns | 113,836 ns | 153.8 K/s | 153.8 K msg/s |

#### chan/mpsc1_unbounded

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 36.5 ns ±2.2 | 763.1 ns | 41,455.6 ns | 41,585.6 ns | 27.4 M/s | 27.4 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 37.1 ns ±2.9 | 1,357.5 ns | 24,151.1 ns | 27,997 ns | 27 M/s | 27 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 40.2 ns ±3 | 1,600.1 ns | 7,430.1 ns | 8,450.1 ns | 24.9 M/s | 24.9 M msg/s |
| std | std · std · t0 · none | 42.3 ns ±2.4 | 1,805.2 ns | 37,906.9 ns | 58,272.3 ns | 23.6 M/s | 23.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 53.9 ns ±0.6 | 2,102.3 ns | 8,726.8 ns | 8,956.1 ns | 18.6 M/s | 18.6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 148.8 ns ±11.2 | 5,211.4 ns | 39,324.3 ns | 45,338.9 ns | 6.7 M/s | 6.7 M msg/s |

#### chan/mpsc2_b100

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 107.6 ns ±44.1 | 4,352.4 ns | 11,611.2 ns | 16,951.6 ns | 9.3 M/s | 9.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 143.3 ns ±12.6 | 6,248.7 ns | 26,842.7 ns | 134,407 ns | 7 M/s | 7 M msg/s |
| std | std · std · t0 · none | 216.3 ns ±20.8 | 11,729 ns | 190,174.3 ns | 300,308.8 ns | 4.6 M/s | 4.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 219.6 ns ±14 | 9,976.5 ns | 62,235.8 ns | 74,288.5 ns | 4.6 M/s | 4.6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 374 ns ±18.4 | 19,369.5 ns | 142,839 ns | 361,455.5 ns | 2.7 M/s | 2.7 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 7,299.7 ns ±980.3 | 13,979.5 ns | 51,177 ns | 104,693 ns | 137 K/s | 137 K msg/s |

#### chan/mpsc2_unbounded

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 38.5 ns ±1.9 | 856.7 ns | 43,997.3 ns | 44,867.3 ns | 26 M/s | 26 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 65.5 ns ±9.1 | 2,619.9 ns | 17,413.3 ns | 241,455 ns | 15.3 M/s | 15.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 97.7 ns ±18.6 | 3,519.4 ns | 20,437.6 ns | 23,352 ns | 10.2 M/s | 10.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 116.6 ns ±22.5 | 6,403.3 ns | 180,889 ns | 195,038.1 ns | 8.6 M/s | 8.6 M msg/s |
| std | std · std · t0 · none | 119.9 ns ±12.7 | 7,487.4 ns | 40,126.3 ns | 52,559.9 ns | 8.3 M/s | 8.3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 152.6 ns ±7.7 | 6,010 ns | 27,195.2 ns | 44,358.2 ns | 6.6 M/s | 6.6 M msg/s |

#### chan/mpsc4_b100

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 165.3 ns ±17.9 | 17,246.5 ns | 167,510.8 ns | 208,170.5 ns | 6.1 M/s | 6.1 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 169.9 ns ±8.8 | 12,639.3 ns | 104,096 ns | 142,773.3 ns | 5.9 M/s | 5.9 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 204.4 ns ±11.3 | 10,832 ns | 32,421 ns | 73,570.5 ns | 4.9 M/s | 4.9 M msg/s |
| std | std · std · t0 · none | 318.3 ns ±25 | 21,115.5 ns | 121,273.8 ns | 157,630.8 ns | 3.1 M/s | 3.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 757.5 ns ±21.1 | 14,445.3 ns | 283,573.3 ns | 388,295.8 ns | 1.3 M/s | 1.3 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 4,009 ns ±326 | 9,800.8 ns | 26,492.5 ns | 295,365.8 ns | 249.4 K/s | 249.4 K msg/s |

#### chan/mpsc4_unbounded

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 37.8 ns ±1.1 | 7,817.3 ns | 50,129.3 ns | 81,472.5 ns | 26.5 M/s | 26.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 93.7 ns ±6.9 | 5,887.6 ns | 37,722.8 ns | 52,253 ns | 10.7 M/s | 10.7 M msg/s |
| std | std · std · t0 · none | 139.7 ns ±8.6 | 8,259.9 ns | 45,972.3 ns | 47,265 ns | 7.2 M/s | 7.2 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 139.8 ns ±12.8 | 6,795.4 ns | 21,206.4 ns | 44,569.1 ns | 7.2 M/s | 7.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 167.7 ns ±8.4 | 13,585.5 ns | 79,567.5 ns | 130,938 ns | 6 M/s | 6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 175.3 ns ±11.9 | 13,576.5 ns | 57,091 ns | 69,656 ns | 5.7 M/s | 5.7 M msg/s |

#### chan/mpsc8_b100

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 65.7 ns ±10.7 | 4,347.9 ns | 14,433.3 ns | 14,655.6 ns | 15.2 M/s | 15.2 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 167.8 ns ±8.3 | 10,178 ns | 33,292 ns | 67,383.6 ns | 6 M/s | 6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 258.6 ns ±32.1 | 8,806.8 ns | 36,781 ns | 39,235 ns | 3.9 M/s | 3.9 M msg/s |
| std | std · std · t0 · none | 644.3 ns ±68 | 10,366 ns | 22,719.9 ns | 24,820.3 ns | 1.6 M/s | 1.6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 1,749.4 ns ±116.7 | 12,286.9 ns | 66,073.9 ns | 202,820.6 ns | 571.6 K/s | 571.6 K msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 3,049.1 ns ±128.9 | 7,970.6 ns | 145,070.9 ns | 150,558.3 ns | 328 K/s | 327.9 K msg/s |

#### chan/mpsc8_unbounded

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 41.4 ns ±3.5 | 3,474.3 ns | 53,240.9 ns | 54,759.1 ns | 24.2 M/s | 24.2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 81 ns ±8.1 | 13,521.6 ns | 33,105.8 ns | 60,886.5 ns | 12.3 M/s | 12.3 M msg/s |
| std | std · std · t0 · none | 147.4 ns ±11.2 | 17,871.9 ns | 132,260.1 ns | 186,590.3 ns | 6.8 M/s | 6.8 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 150.7 ns ±9.7 | 12,191.8 ns | 36,523.1 ns | 38,634.4 ns | 6.6 M/s | 6.6 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 155.6 ns ±9.7 | 11,210.1 ns | 60,826 ns | 893,568.3 ns | 6.4 M/s | 6.4 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 185 ns ±9.3 | 11,011.6 ns | 81,587 ns | 102,091 ns | 5.4 M/s | 5.4 M msg/s |

#### chan/multiplex4

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 34.2 ns ±11.4 | 2,076 ns | 5,509.4 ns | 7,307.7 ns | 29.2 M/s | 29.2 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 44 ns ±2.4 | 4,278.7 ns | 33,479.2 ns | 35,943.1 ns | 22.7 M/s | 22.7 M msg/s |

#### chan/oneshot_rt

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 435.1 ns ±2.8 | 1,233.7 ns | 2,677.7 ns | 3,245 ns | 2.3 M/s | 2.3 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 461.9 ns ±1.6 | 1,250.3 ns | 2,956 ns | 4,320.7 ns | 2.2 M/s | 2.2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 492 ns ±3.4 | 1,292.7 ns | 2,942.7 ns | 3,907.7 ns | 2 M/s | 2 M msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 677.5 ns ±3.8 | 1,950.5 ns | 4,385 ns | 5,307 ns | 1.5 M/s | 1.5 M msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 906.6 ns ±4.9 | 2,132.5 ns | 5,914.5 ns | 6,670 ns | 1.1 M/s | 1.1 M msg/s |

#### chan/rt_mpmc4_b100

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 50.4 ns ±1.5 | 499.6 ns | 1,121.1 ns | 1,409.8 ns | 19.9 M/s | 19.9 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 51.8 ns ±0.5 | 231.3 ns | 533.9 ns | 843 ns | 19.3 M/s | 19.3 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 136.3 ns ±0.3 | 926.1 ns | 1,679.4 ns | 1,770.8 ns | 7.3 M/s | 7.3 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none · tokio mpsc receiver is not cloneable | Nie dotyczy | - | - | - | - | - |

#### chan/rt_mpsc4_b100

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 42.3 ns ±0.1 | 226.3 ns | 625.3 ns | 654.8 ns | 23.6 M/s | 23.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 45.6 ns ±0.2 | 150.9 ns | 381.3 ns | 672.1 ns | 21.9 M/s | 21.9 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 46.7 ns ±0.1 | 280.9 ns | 911.4 ns | 1,005.6 ns | 21.4 M/s | 21.4 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 118.8 ns ±0.2 | 716.6 ns | 1,459.3 ns | 1,670.5 ns | 8.4 M/s | 8.4 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 128.2 ns ±0.4 | 749.1 ns | 1,292.3 ns | 1,693.9 ns | 7.8 M/s | 7.8 M msg/s |

#### chan/rt_multiplex4

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 51 ns ±0.2 | 721.9 ns | 1,577.5 ns | 1,799 ns | 19.6 M/s | 19.6 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 113.4 ns ±1.3 | 963.5 ns | 3,715.3 ns | 3,762.1 ns | 8.8 M/s | 8.8 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 126.8 ns ±0.1 | 863.6 ns | 1,420.3 ns | 1,475.8 ns | 7.9 M/s | 7.9 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 213.8 ns ±2.1 | 3,304.5 ns | 7,383.5 ns | 8,326.5 ns | 4.7 M/s | 4.7 M msg/s |

#### chan/rt_oneshot

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 232.9 ns ±0.2 | 267.4 ns | 379.2 ns | 1,251.6 ns | 4.3 M/s | 4.3 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 452 ns ±1 | 1,460.3 ns | 3,011.3 ns | 4,197 ns | 2.2 M/s | 2.2 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 697.2 ns ±13.6 | 1,995.5 ns | 5,469.5 ns | 5,514 ns | 1.4 M/s | 1.4 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 1,354.1 ns ±13.9 | 3,797 ns | 10,597 ns | 11,598 ns | 738.5 K/s | 738.5 K msg/s |

#### chan/rt_select4_rr

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 101 ns ±0.9 | 2,096.3 ns | 6,171 ns | 9,853.4 ns | 9.9 M/s | 9.9 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 112.7 ns ±0.5 | 896.3 ns | 1,955.1 ns | 2,608.4 ns | 8.9 M/s | 8.9 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 126.9 ns ±0.2 | 865 ns | 1,778.1 ns | 1,981.5 ns | 7.9 M/s | 7.9 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 211 ns ±0.7 | 2,348.3 ns | 8,616.5 ns | 12,556.5 ns | 4.7 M/s | 4.7 M msg/s |

#### chan/rt_spsc_b100

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 37.9 ns ±0.1 | 160.6 ns | 495.5 ns | 770.5 ns | 26.4 M/s | 26.4 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 42.8 ns ±0.2 | 91.5 ns | 561.8 ns | 731.3 ns | 23.4 M/s | 23.4 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 45.5 ns ±0.1 | 197 ns | 558.1 ns | 690.9 ns | 22 M/s | 22 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 116.3 ns ±0.1 | 490.2 ns | 984.2 ns | 1,296.1 ns | 8.6 M/s | 8.6 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 123.5 ns ±0.2 | 558.2 ns | 1,086.4 ns | 1,527.7 ns | 8.1 M/s | 8.1 M msg/s |

#### chan/select4_bias

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 54.8 ns ±5.4 | 3,594.9 ns | 17,630 ns | 33,940.9 ns | 18.2 M/s | 18.2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 128.6 ns ±10 | 7,292.6 ns | 28,714.1 ns | 39,296 ns | 7.8 M/s | 7.8 M msg/s |

#### chan/select4_rand

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 80 ns ±5.4 | 5,120.8 ns | 19,228.3 ns | 27,658.3 ns | 12.5 M/s | 12.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 240.9 ns ±24.1 | 18,501.5 ns | 64,052.8 ns | 66,833 ns | 4.2 M/s | 4.2 M msg/s |

#### chan/select4_rr

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 90.1 ns ±15.1 | 5,383.7 ns | 21,921.4 ns | 163,280.1 ns | 11.1 M/s | 11.1 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 210.9 ns ±23.4 | 18,650 ns | 63,012.8 ns | 66,528.3 ns | 4.7 M/s | 4.7 M msg/s |

#### chan/spsc_b100

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 22.9 ns ±11 | 817.9 ns | 2,791.5 ns | 7,144.8 ns | 43.7 M/s | 43.7 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 61.5 ns ±6.5 | 1,840.4 ns | 10,544 ns | 12,605.2 ns | 16.3 M/s | 16.3 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 67.1 ns ±25.4 | 2,464.2 ns | 22,961.4 ns | 29,189.7 ns | 14.9 M/s | 14.9 M msg/s |
| std | std · std · t0 · none | 193.8 ns ±27.8 | 5,839.7 ns | 17,270.5 ns | 26,313.3 ns | 5.2 M/s | 5.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 326.7 ns ±21.5 | 9,601.3 ns | 42,718 ns | 89,515.5 ns | 3.1 M/s | 3.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 836.7 ns ±584 | 12,300.5 ns | 64,291.5 ns | 1.5 ms | 1.2 M/s | 1.2 M msg/s |

#### chan/spsc_one

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 353.5 ns ±11.1 | 8,908.7 ns | 32,125 ns | 32,456.7 ns | 2.8 M/s | 2.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 447.2 ns ±115.5 | 32,548 ns | 81,736.3 ns | 86,612 ns | 2.2 M/s | 2.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 535.8 ns ±162.1 | 29,633 ns | 72,453.5 ns | 92,033.5 ns | 1.9 M/s | 1.9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 773.9 ns ±124.2 | 11,322 ns | 39,314.5 ns | 47,510 ns | 1.3 M/s | 1.3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 11,905.5 ns ±1,097.5 | 38,185 ns | 202,773 ns | 211,737 ns | 84 K/s | 84 K msg/s |
| std | std · std · t0 · none | 32,090.6 ns ±1,771.1 | 34,210 ns | 88,928 ns | 244,367 ns | 31.2 K/s | 31.2 K msg/s |

#### chan/spsc_unbounded

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 9.5 ns ±1.7 | 289.6 ns | 628.4 ns | 766.4 ns | 105.3 M/s | 105.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 35 ns ±1.3 | 1,189.2 ns | 28,214.4 ns | 63,029.1 ns | 28.6 M/s | 28.6 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 35.1 ns ±1.2 | 961.8 ns | 40,014.9 ns | 40,706.7 ns | 28.5 M/s | 28.5 M msg/s |
| std | std · std · t0 · none | 40.8 ns ±3.3 | 1,470.2 ns | 6,742.3 ns | 11,451.5 ns | 24.5 M/s | 24.5 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 42.5 ns ±6.6 | 1,326.1 ns | 5,077.5 ns | 5,139 ns | 23.5 M/s | 23.5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 150.5 ns ±17.6 | 5,711 ns | 26,051.1 ns | 29,204 ns | 6.6 M/s | 6.6 M msg/s |

#### chan/wg10k

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio-chan-inline | hio_chan 0.1 · bench-hiochan · t0 · none | 93,779.9 ns ±184 | 9.3 ns | 10.4 ns | 14.1 ns | 10.7 K/s | - |
| crossfire-inline | crossfire 3.1 · bench-chan · t0 · none | 137,322.1 ns ±1,136.3 | 13.4 ns | 14.7 ns | 14.9 ns | 7.3 K/s | - |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 189,878.4 ns ±517.2 | 22.2 ns | 26 ns | 26.3 ns | 5.3 K/s | - |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 243,212.6 ns ±2,253.8 | 30.3 ns | 37.2 ns | 37.4 ns | 4.1 K/s | - |

#### dns/cache_hit

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| tokio-table | tokio 1.54 · bench-dns · t1 · epoll | 20.4 ns ±0.5 | 22.1 ns | 23.9 ns | 62.5 ns | 49.1 M/s | - |
| hio | hio_dns 0.1 · bench-dns · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 58.6 ns ±0.3 | 61.2 ns | 65.5 ns | 215.4 ns | 17.1 M/s | - |

#### dns/codec_decode_reply_a4

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 141.5 ns ±0.2 | 181.9 ns | 573.8 ns | 1,158 ns | 7.1 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 1,776.9 ns ±75.9 | 1,653 ns | 2,640 ns | 2,691 ns | 562.8 K/s | - |

#### dns/codec_encode_query

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 119.9 ns ±0.3 | 121.6 ns | 146.2 ns | 2,428.2 ns | 8.3 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 1,370.7 ns ±0.8 | 1,842 ns | 4,237 ns | 7,759 ns | 729.6 K/s | - |

#### dns/local_udp_query

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 53,789.4 ns ±2,252.4 | 50,956 ns | 102,403 ns | 130,142 ns | 18.6 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · epoll | 75,068.8 ns ±3,928.6 | 60,337 ns | 197,138 ns | 213,173 ns | 13.3 K/s | - |

#### dns/singleflight_64

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 224,109.1 ns ±13,094.6 | 2,988.6 ns | 4,130.5 ns | 16,930.2 ns | 4.5 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · epoll | 2 ms ±163,277.2 | 29,293.5 ns | 46,795.9 ns | 46,846.2 ns | 0.5 K/s | - |

#### fs/direct_rand_4k

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · direct · balanced / page 4096B / interrupt / sq 128 / blk 4 | 718,205.1 ns ±15,993.3 | 706,297 ns | 2.1 ms | 2.8 ms | 1.4 K/s | 5.7 MB/s |

#### fs/direct_rand_4k_qd16

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · direct · balanced / page 4096B / interrupt / sq 128 / blk 4 | 5.4 ms ±26,321 | 1.2 ms | 78.8 ms | 79.2 ms | 0.2 K/s | 12.1 MB/s |

#### fs/direct_rand_write_4k

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · direct · balanced / page 4096B / interrupt / sq 128 / blk 4 | 606,916 ns ±11,727.6 | 623,642 ns | 1 ms | 1.7 ms | 1.6 K/s | 6.7 MB/s |

#### fs/open_close

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 3,252.7 ns ±57.3 | 9,048 ns | 27,032 ns | 28,161 ns | 307.4 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 3,344.4 ns ±51.9 | 10,283 ns | 20,854 ns | 22,935 ns | 299 K/s | - |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 5,114.7 ns ±79.5 | 12,260 ns | 28,100 ns | 30,082 ns | 195.5 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 40,134.2 ns ±1,781.1 | 45,817 ns | 102,516 ns | 108,235 ns | 24.9 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 43,137.2 ns ±2,950.6 | 42,196 ns | 78,593 ns | 88,636 ns | 23.2 K/s | - |

#### fs/rand_read_4k

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 2,084.8 ns ±34.2 | 10,806 ns | 23,092 ns | 49,004 ns | 479.7 K/s | 2 GB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 2,131.3 ns ±20 | 11,303 ns | 22,433 ns | 42,225 ns | 469.2 K/s | 1.9 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 2,250.3 ns ±20.3 | 8,728 ns | 19,216 ns | 50,397 ns | 444.4 K/s | 1.8 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 68,270.9 ns ±1,713.1 | 97,088 ns | 155,363 ns | 187,397 ns | 14.6 K/s | 60 MB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 220,439.2 ns ±6,132.7 | 188,814 ns | 294,529 ns | 356,383 ns | 4.5 K/s | 18.6 MB/s |

#### fs/seq_read_1m

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 10.2 ms ±234,931 | 10.2 ms | 11.7 ms | 11.7 ms | 0.1 K/s | 6.6 GB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 12.1 ms ±258,276 | 12.1 ms | 12.7 ms | 12.7 ms | 0.1 K/s | 5.6 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 12.1 ms ±451,290 | 12.1 ms | 14.4 ms | 14.4 ms | 0.1 K/s | 5.5 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 22.3 ms ±1,172,874 | 22.3 ms | 25.5 ms | 25.5 ms | 0 K/s | 3 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 28.2 ms ±1,861,462 | 28.2 ms | 32.6 ms | 32.6 ms | 0 K/s | 2.4 GB/s |

#### fs/seq_write_1m

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 36.7 ms ±682,918 | 36.7 ms | 39.2 ms | 39.2 ms | 0 K/s | 1.8 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 39.2 ms ±922,143 | 39.2 ms | 44.7 ms | 44.7 ms | 0 K/s | 1.7 GB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 41.8 ms ±1,197,563 | 41.8 ms | 51 ms | 51 ms | 0 K/s | 1.6 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 41.9 ms ±967,993 | 41.9 ms | 46.6 ms | 46.6 ms | 0 K/s | 1.6 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 57 ms ±3,307,941 | 57 ms | 64.4 ms | 64.4 ms | 0 K/s | 1.2 GB/s |

#### fs/writev_batch

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 4,828.5 ns ±175.1 | 715,555 ns | 2.2 ms | 18.8 ms | 207.1 K/s | 3.4 GB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 47,442.3 ns ±2,497.1 | 794,424 ns | 3.1 ms | 22.6 ms | 21.1 K/s | 345.3 MB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 73,004.3 ns ±3,085.1 | 808,972 ns | 1.5 ms | 18.8 ms | 13.7 K/s | 224.4 MB/s |

#### mock/chaos_echo_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 7,867.9 ns ±36.5 | 7,782 ns | 15,412 ns | 24,362 ns | 127.1 K/s | 520.6 MB/s |

#### mock/tcp_echo_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 7,049.5 ns ±46.6 | 7,135 ns | 11,592 ns | 21,455 ns | 141.9 K/s | 581 MB/s |

#### mock/wake_storm

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 20.4 ns ±0 | 20.6 ns | 23.8 ns | 26.6 ns | 49 M/s | - |

#### net/tcp_conn_rate

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 82,377.8 ns ±470.9 | 91,677 ns | 272,116 ns | 314,651 ns | 12.1 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 89,492.9 ns ±2,089 | 106,814 ns | 232,700 ns | 237,371 ns | 11.2 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 95,574.7 ns ±2,323.3 | 100,704 ns | 203,538 ns | 210,205 ns | 10.5 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 109,854.4 ns ±2,006.8 | 173,186 ns | 295,802 ns | 297,731 ns | 9.1 K/s | - |
| std | std · std · t0 · thread | 113,793 ns ±8,075.4 | 226,185 ns | 431,087 ns | 489,337 ns | 8.8 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 126,651 ns ±10,392.4 | 120,188 ns | 258,773 ns | 675,160 ns | 7.9 K/s | - |

#### net/tcp_echo_64b

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 13,702.1 ns ±108.4 | 91,573 ns | 209,269 ns | 281,928 ns | 73 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 16,184.8 ns ±190.5 | 102,430 ns | 219,341 ns | 224,200 ns | 61.8 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 17,827.4 ns ±361.1 | 106,376 ns | 266,119 ns | 313,208 ns | 56.1 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 26,037.6 ns ±76.4 | 149,941 ns | 322,231 ns | 460,884 ns | 38.4 K/s | - |
| std | std · std · t0 · thread | 50,676.2 ns ±1,971.2 | 268,653 ns | 600,202 ns | 2.3 ms | 19.7 K/s | - |
| hio-throughput | hio_net 0.1 · bench · t1 · io_uring · throughput / page 4096B / interrupt / sq 256 / blk 4 | 54,136.7 ns ±2,827.1 | 55,173 ns | 811,102 ns | 959,351 ns | 18.5 K/s | - |
| hio-latency | hio_net 0.1 · bench · t1 · io_uring · latency / page 4096B / busy_poll 50us / napi / busy 50us / cap napi / sq 128 / blk 4 | 57,212.5 ns ±3,060.9 | 44,051 ns | 199,073 ns | 346,862 ns | 17.5 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 59,135.2 ns ±5,348.3 | 38,777 ns | 98,293 ns | 112,917 ns | 16.9 K/s | - |
| hio-lowmem | hio_net 0.1 · bench · t1 · io_uring · low_memory / page 4096B / interrupt / sq 64 / blk 2 | 63,318 ns ±3,656.6 | 50,340 ns | 448,102 ns | 466,552 ns | 15.8 K/s | - |
| hio-napi | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / napi / busy 50us / cap napi / sq 128 / blk 4 | 63,609.4 ns ±2,577.8 | 52,282 ns | 426,684 ns | 2.6 ms | 15.7 K/s | - |

#### net/tcp_echo_mesh

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · io_uring | 45,165.2 ns ±3,661.8 | 1.3 ms | 4.9 ms | 13.4 ms | 22.1 K/s | - |
| std | std · std · t0 · thread · multi-core mesh row is implemented for hio only | N/d | - | - | - | - | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll · multi-core mesh row is implemented for hio only | N/d | - | - | - | - | - |
| smol | smol 2.0 · bench-smol · t1 · epoll · multi-core mesh row is implemented for hio only | N/d | - | - | - | - | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · multi-core mesh row is implemented for hio only | N/d | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · multi-core mesh row is implemented for hio only | N/d | - | - | - | - | - |

#### net/tcp_echo_multi_64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 440,726.3 ns ±11,788.5 | 216,766.6 ns | 299,819.3 ns | 302,411.9 ns | 2.3 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 687,296.5 ns ±93,933.4 | 17,230.9 ns | 44,901 ns | 56,335.8 ns | 1.5 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 1.1 ms ±46,552.3 | 85,471.7 ns | 178,457.9 ns | 213,073.9 ns | 0.9 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 1.4 ms ±15,442 | 89,289.4 ns | 115,477.3 ns | 117,034.2 ns | 0.7 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scene not implemented for compio | N/d | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scene not implemented for monoio | N/d | - | - | - | - | - |

#### net/tcp_pipe_64k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 20 ms ±300,486 | 20 ms | 22.2 ms | 22.2 ms | 0 K/s | 3.4 GB/s |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 22.1 ms ±547,152 | 22.1 ms | 23.8 ms | 23.8 ms | 0 K/s | 3 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 24.5 ms ±381,047 | 24.5 ms | 25.1 ms | 25.1 ms | 0 K/s | 2.7 GB/s |
| std | std · std · t0 · thread | 30.6 ms ±1,505,738 | 30.6 ms | 38 ms | 38 ms | 0 K/s | 2.2 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 31.9 ms ±1,085,628 | 31.9 ms | 35.1 ms | 35.1 ms | 0 K/s | 2.1 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 35.3 ms ±1,202,367 | 35.3 ms | 40.5 ms | 40.5 ms | 0 K/s | 1.9 GB/s |

#### net/tcp_proxy_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 39,410.1 ns ±1,366.7 | 238,238 ns | 412,921 ns | 469,286 ns | 25.4 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 56,508.1 ns ±217.9 | 256,104 ns | 466,260 ns | 503,358 ns | 17.7 K/s | - |
| std | std · std · t0 · thread | 114,386.4 ns ±5,181 | 486,181 ns | 1.5 ms | 3.5 ms | 8.7 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 154,547.1 ns ±7,830.3 | 129,097 ns | 316,603 ns | 341,565 ns | 6.5 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scene not implemented for compio | N/d | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scene not implemented for monoio | N/d | - | - | - | - | - |

#### net/udp_batch_64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 507,050.3 ns ±38,797.1 | 11,362.3 ns | 25,713.9 ns | 31,156.1 ns | 2 K/s | 126.2 K msg/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 632,692.3 ns ±4,518.7 | 9,932.8 ns | 12,416.1 ns | 13,105.8 ns | 1.6 K/s | 101.2 K msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 662,680 ns ±11,626.2 | 10,551.3 ns | 14,592.2 ns | 14,942 ns | 1.5 K/s | 96.6 K msg/s |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 690,644 ns ±61,765.3 | 9,553.7 ns | 16,784.5 ns | 20,043.9 ns | 1.4 K/s | 92.7 K msg/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scene not implemented for compio | N/d | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scene not implemented for monoio | N/d | - | - | - | - | - |

#### net/udp_managed_64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio-classic | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 343,917.2 ns ±27,682.9 | 11,040.5 ns | 14,468.5 ns | 20,584.7 ns | 2.9 K/s | 93 K msg/s |
| hio-managed | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 344,884.3 ns ±23,944.3 | 8,715.7 ns | 12,675.7 ns | 14,072.9 ns | 2.9 K/s | 92.8 K msg/s |

#### net/udp_pingpong

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 12,239 ns ±49.1 | 32,474 ns | 60,722 ns | 74,988 ns | 81.7 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 15,058.2 ns ±239.4 | 38,040 ns | 106,853 ns | 191,168 ns | 66.4 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 15,595.5 ns ±152.6 | 42,121 ns | 86,487 ns | 162,508 ns | 64.1 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 26,849.7 ns ±829.5 | 87,273 ns | 455,792 ns | 17.2 ms | 37.2 K/s | - |
| std | std · std · t0 · thread | 44,398.9 ns ±2,779.1 | 164,706 ns | 296,848 ns | 313,278 ns | 22.5 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 56,647.5 ns ±4,901.6 | 54,165 ns | 116,642 ns | 158,817 ns | 17.7 K/s | - |

#### net/uds_echo_64k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 12.4 ms ±180,553 | 12.4 ms | 13 ms | 13 ms | 0.1 K/s | 5.4 GB/s |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 13.6 ms ±304,113 | 13.6 ms | 15 ms | 15 ms | 0.1 K/s | 4.9 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 13.9 ms ±268,902 | 13.9 ms | 14.3 ms | 14.3 ms | 0.1 K/s | 4.8 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 14 ms ±253,850 | 14 ms | 14.4 ms | 14.4 ms | 0.1 K/s | 4.8 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 16.6 ms ±305,605 | 16.6 ms | 17.5 ms | 17.5 ms | 0.1 K/s | 4.1 GB/s |
| std | std · std · t0 · thread | 30.7 ms ±2,742,125 | 30.7 ms | 38.8 ms | 38.8 ms | 0 K/s | 2.2 GB/s |

#### queue/mpmc_round_b1024

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 20.2 ns ±0 | 20.3 ns | 20.6 ns | 102.3 ns | 49.4 M/s | 49.4 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 21.2 ns ±0 | 21 ns | 21.5 ns | 22.8 ns | 47.2 M/s | 47.2 M msg/s |

#### queue/mpmc_seg_round

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 41.2 ns ±0.2 | 39.3 ns | 60.1 ns | 61.8 ns | 24.3 M/s | 24.3 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 55.3 ns ±0.8 | 55.8 ns | 59.1 ns | 64.2 ns | 18.1 M/s | 18.1 M msg/s |

#### queue/mpmc_seg_xthread4

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 5.1 ms ±835,774 | 5.1 ms | 8.5 ms | 8.5 ms | 0.2 K/s | 12.8 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 9.4 ms ±1,722,971 | 9.4 ms | 11.8 ms | 11.8 ms | 0.1 K/s | 6.9 M msg/s |

#### queue/mpmc_xthread4_b1024

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 6.4 ms ±1,491,041 | 6.4 ms | 12.7 ms | 12.7 ms | 0.2 K/s | 10.3 M msg/s |
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 8.8 ms ±2,146,589 | 8.8 ms | 13.6 ms | 13.6 ms | 0.1 K/s | 7.4 M msg/s |

#### queue/one_round

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-one | hio_queue 0.1 · default · t0 · none | 2 ns ±0 | 2.7 ns | 3.5 ns | 3.7 ns | 511.9 M/s | 511.9 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 20.8 ns ±0.1 | 21 ns | 21.2 ns | 23.3 ns | 48 M/s | 48 M msg/s |

#### queue/spsc_round_b1024

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-spsc | hio_queue 0.1 · default · t0 · none | 5.2 ns ±0 | 8 ns | 10.7 ns | 42.8 ns | 194.1 M/s | 194.1 M msg/s |
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 5.3 ns ±0.2 | 8.3 ns | 9.5 ns | 9.8 ns | 188.8 M/s | 188.8 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 21.1 ns ±0.1 | 21 ns | 22.7 ns | 176.2 ns | 47.4 M/s | 47.4 M msg/s |

#### queue/spsc_seg_round

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 4 ns ±0 | 3.9 ns | 4 ns | 4.3 ns | 247.7 M/s | 247.7 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 55.6 ns ±0.2 | 57.1 ns | 119.4 ns | 133 ns | 18 M/s | 18 M msg/s |

#### queue/spsc_seg_xthread

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 898,423 ns ±261,162 | 898,423 ns | 1.2 ms | 1.2 ms | 1.1 K/s | 72.9 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 2.8 ms ±656,434 | 2.8 ms | 9.7 ms | 9.7 ms | 0.4 K/s | 23.4 M msg/s |

#### queue/spsc_xthread_b1024

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 453,660 ns ±25,274 | 453,660 ns | 644,791 ns | 644,791 ns | 2.2 K/s | 144.5 M msg/s |
| hio-spsc | hio_queue 0.1 · default · t0 · none | 666,055 ns ±269,391 | 666,055 ns | 1.3 ms | 1.3 ms | 1.5 K/s | 98.4 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 2.5 ms ±472,830 | 2.5 ms | 5.7 ms | 5.7 ms | 0.4 K/s | 26.3 M msg/s |

#### req/http_body_64k

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 200,755 ns ±11,549.9 | 1.2 ms | 1.4 ms | 2.4 ms | 5 K/s | 326.4 MB/s |
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 209,488.7 ns ±14,069.2 | 1.2 ms | 2.5 ms | 2.5 ms | 4.8 K/s | 312.8 MB/s |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 243,056.9 ns ±14,542.4 | 1.2 ms | 8.4 ms | 11.6 ms | 4.1 K/s | 269.6 MB/s |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 324,387.3 ns ±11,650.3 | 1.1 ms | 1.9 ms | 3.9 ms | 3.1 K/s | 202 MB/s |

#### req/http_concurrent_16

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 16,430.9 ns ±985.3 | 226,336.9 ns | 349,996 ns | 696,276.4 ns | 60.9 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 16,799.6 ns ±906.1 | 170,572.9 ns | 249,240.1 ns | 278,745.1 ns | 59.5 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 20,657.2 ns ±697.9 | 274,852.8 ns | 622,082.1 ns | 1 ms | 48.4 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 37,652 ns ±1,364.4 | 250,767.9 ns | 362,541 ns | 367,070.3 ns | 26.6 K/s | - |

#### req/http_keepalive

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 64,136.5 ns ±3,690.2 | 1.1 ms | 1.3 ms | 1.3 ms | 15.6 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 64,308.9 ns ±3,107.4 | 1.1 ms | 1.2 ms | 1.5 ms | 15.5 K/s | - |
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 66,537.9 ns ±3,454.4 | 1.1 ms | 1.6 ms | 1.8 ms | 15 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 95,149.3 ns ±4,902 | 1.1 ms | 1.5 ms | 1.5 ms | 10.5 K/s | - |

#### req/https_keepalive

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 71,844.3 ns ±4,011.3 | 1.2 ms | 2.4 ms | 2.7 ms | 13.9 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 76,609.2 ns ±6,320.8 | 1.2 ms | 2.3 ms | 2.6 ms | 13.1 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 77,764.3 ns ±2,022.5 | 1.1 ms | 2.4 ms | 2.7 ms | 12.9 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 117,010.4 ns ±7,151.7 | 1.1 ms | 2.1 ms | 2.5 ms | 8.5 K/s | - |

#### signal/recv_one

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_signal 0.1 · bench-signal · t1 · io_uring | 4,126.1 ns ±48.2 | 5,346 ns | 12,531 ns | 16,255 ns | 242.4 K/s | - |
| tokio | tokio 1.54 · bench-signal · t1 · epoll | 9,325.3 ns ±137.1 | 11,410 ns | 33,007 ns | 54,645 ns | 107.2 K/s | - |

#### slab/dense_insert_remove

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 3.3 ns ±0 | 3.1 ns | 4.3 ns | 20.9 ns | 300.3 M/s | - |
| hio-dense | hio_slab 0.1 · default · t0 · none | 4.1 ns ±0.1 | 4 ns | 4.4 ns | 5.3 ns | 246.6 M/s | - |

#### slab/dense_lookup_hot

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 1.3 ns ±0 | 1.4 ns | 1.4 ns | 1.8 ns | 747.5 M/s | - |
| hio-dense | hio_slab 0.1 · default · t0 · none | 1.5 ns ±0.1 | 1.4 ns | 1.4 ns | 1.9 ns | 663.7 M/s | - |

#### slab/gen_insert_remove

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 3.1 ns ±0 | 3.1 ns | 4.8 ns | 5 ns | 325.8 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 3.4 ns ±0 | 3.1 ns | 3.2 ns | 4 ns | 296.8 M/s | - |
| hio-gen | hio_slab 0.1 · default · t0 · none | 7.5 ns ±0.1 | 7.6 ns | 12.7 ns | 12.8 ns | 132.8 M/s | - |

#### slab/gen_lookup_hot

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 1.3 ns ±0 | 1.4 ns | 2.5 ns | 2.6 ns | 742.9 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 1.4 ns ±0.1 | 1.4 ns | 1.4 ns | 1.6 ns | 699.8 M/s | - |
| hio-gen | hio_slab 0.1 · default · t0 · none | 1.9 ns ±0.1 | 1.7 ns | 3.3 ns | 3.5 ns | 534.9 M/s | - |

#### slab/insert_remove

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 3.1 ns ±0 | 3.1 ns | 3.1 ns | 3.6 ns | 325.3 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 3.4 ns ±0 | 3.1 ns | 3.2 ns | 4 ns | 294 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 12.6 ns ±1.2 | 11.2 ns | 11.6 ns | 12.7 ns | 79.3 M/s | - |

#### slab/lookup_hot

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 1.4 ns ±0 | 1.4 ns | 1.4 ns | 1.6 ns | 717.5 M/s | - |
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 1.4 ns ±0 | 1.4 ns | 2.3 ns | 2.6 ns | 709.6 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 2.8 ns ±0 | 2.6 ns | 2.6 ns | 2.9 ns | 355.8 M/s | - |

#### spawn/blocking_batch64

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · io_uring | 226,255.9 ns ±16,451.4 | 4,381.9 ns | 8,985.7 ns | 19,129 ns | 4.4 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 1 ms ±87,884.4 | 14,424.2 ns | 30,618.5 ns | 33,935.8 ns | 1 K/s | - |

#### spawn/blocking_round

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · io_uring | 17,567.5 ns ±1,009.1 | 14,525 ns | 55,082 ns | 57,010 ns | 56.9 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 38,274.7 ns ±2,287.1 | 42,820 ns | 187,124 ns | 195,457 ns | 26.1 K/s | - |

#### spawn/done

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 79.9 ns ±1.3 | 137.7 ns | 239.5 ns | 604.2 ns | 12.5 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 378.7 ns ±8.5 | 1,154.3 ns | 3,077.3 ns | 4,271.3 ns | 2.6 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 639.1 ns ±0.4 | 1,192.5 ns | 2,836.5 ns | 2,923.5 ns | 1.6 M/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 752.5 ns ±9.1 | 708.5 ns | 918 ns | 4,300.5 ns | 1.3 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 809.7 ns ±8.5 | 815.5 ns | 883.5 ns | 914.5 ns | 1.2 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 40,030.9 ns ±1,002 | 38,304 ns | 140,479 ns | 443,457 ns | 25 K/s | - |

#### spawn/many_batch

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 6,008.2 ns ±417.1 | 78.7 ns | 176.8 ns | 259.4 ns | 166.4 K/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 7,912.2 ns ±49 | 119.7 ns | 189.3 ns | 238.7 ns | 126.4 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 12,217.5 ns ±313.3 | 176.9 ns | 293.9 ns | 413.9 ns | 81.9 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 22,261.4 ns ±24.6 | 362.1 ns | 457.1 ns | 458.3 ns | 44.9 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 46,526.7 ns ±537.9 | 714.1 ns | 2,265.8 ns | 2,298.9 ns | 21.5 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 96,728.1 ns ±4,397.6 | 1,458 ns | 3,443.5 ns | 5,760.6 ns | 10.3 K/s | - |

#### spawn/remote_wake

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-mesh | hio-mesh · t1 · none | 38,050.3 ns ±1,690.6 | 26,952 ns | 66,509 ns | 74,531 ns | 26.3 K/s | - |

#### spawn/yield_rt

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 28.9 ns ±0.3 | 29 ns | 30.3 ns | 40.3 ns | 34.6 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 59.1 ns ±0.5 | 89.9 ns | 259.9 ns | 670.9 ns | 16.9 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 102.7 ns ±0.1 | 220.4 ns | 705.2 ns | 1,568 ns | 9.7 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 621.9 ns ±1 | 624 ns | 830.5 ns | 2,788.5 ns | 1.6 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 1,066.5 ns ±10.8 | 4,321 ns | 14,446 ns | 14,600 ns | 937.6 K/s | - |

#### sync/gate_round

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 0.9 ns ±0 | 0.9 ns | 1.7 ns | 3.2 ns | 1,122 M/s | - |

#### sync/mpsc_pair

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 21.6 ns ±0.6 | 35.7 ns | 119.7 ns | 277.5 ns | 46.3 M/s | 46.3 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 121.1 ns ±0.3 | 486.1 ns | 1,495.6 ns | 1,848.8 ns | 8.3 M/s | 8.3 M msg/s |

#### sync/mutex_lock

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 7 ns ±0.1 | 7.6 ns | 8.1 ns | 22 ns | 142 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 67.2 ns ±0.5 | 227.5 ns | 783.5 ns | 800.7 ns | 14.9 M/s | - |

#### sync/notify_pingpong

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 86.4 ns ±0.9 | 119.3 ns | 242.1 ns | 329.7 ns | 11.6 M/s | 11.6 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 328.5 ns ±4.9 | 1,021 ns | 4,527.3 ns | 4,814 ns | 3 M/s | 3 M msg/s |

#### sync/oneshot_rt

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 80.1 ns ±0.8 | 82.3 ns | 255 ns | 493.6 ns | 12.5 M/s | 12.5 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 112.1 ns ±0.4 | 379.7 ns | 1,239.3 ns | 1,348.1 ns | 8.9 M/s | 8.9 M msg/s |

#### sync/rwlock_read

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 7.1 ns ±0.1 | 8.2 ns | 14.1 ns | 27.4 ns | 141 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 62.4 ns ±0.3 | 202.9 ns | 831 ns | 1,321.5 ns | 16 M/s | - |

#### sync/rwlock_write

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 7 ns ±0.2 | 10.4 ns | 14.1 ns | 31.6 ns | 143.5 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 64 ns ±1 | 246.8 ns | 775.6 ns | 913 ns | 15.6 M/s | - |

#### sync/sem_round

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 9.3 ns ±0.2 | 10.2 ns | 42.5 ns | 81.8 ns | 107.2 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 69.7 ns ±0.4 | 273.9 ns | 1,417.5 ns | 1,518.4 ns | 14.3 M/s | - |

#### timer/arm_cancel

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 41.6 ns ±0.6 | 44 ns | 80 ns | 169.9 ns | 24 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 138.3 ns ±0.1 | 143.9 ns | 285.6 ns | 813.6 ns | 7.2 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 184.2 ns ±7.1 | 496.2 ns | 1,847.5 ns | 2,130.7 ns | 5.4 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 324.1 ns ±25.1 | 360.8 ns | 1,295 ns | 2,500 ns | 3.1 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 949.1 ns ±11.7 | 2,128 ns | 4,174 ns | 4,944.5 ns | 1.1 M/s | - |

#### timer/fire_batch

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| smol | smol 2.0 · bench-smol · t1 · epoll | 82,948.6 ns ±918.3 | 2,763.7 ns | 4,594.3 ns | 6,233.4 ns | 12.1 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 84,362.7 ns ±3,696.1 | 1,195.4 ns | 1,988.5 ns | 2,203.4 ns | 11.9 K/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 1.1 ms ±4,640.1 | 17,118.8 ns | 22,624.5 ns | 32,808.7 ns | 0.9 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 1.2 ms ±5,511.1 | 18,245.8 ns | 20,714.1 ns | 20,779.3 ns | 0.8 K/s | - |

#### timer/fire_batch_virtual

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 157,671.2 ns ±2,995.8 | 151.1 ns | 259.2 ns | 284.2 ns | 6.3 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 1.5 ms ±13,824.3 | 1,437.5 ns | 2,100.7 ns | 2,380.7 ns | 0.7 K/s | - |

#### timer/timeout_ready

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| compio | compio 0.19 · bench-compio · t1 · io_uring | 5.4 ns ±0 | 5.7 ns | 6.2 ns | 11.5 ns | 185.9 M/s | - |
| hio | hio 0.1 · default · t1 · hio_exec | 12.3 ns ±0.2 | 19.3 ns | 95.3 ns | 128.1 ns | 81.4 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 39.2 ns ±0.1 | 88.7 ns | 246.2 ns | 463.2 ns | 25.5 M/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 58.9 ns ±0.2 | 59.6 ns | 99.6 ns | 472.5 ns | 17 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 75.6 ns ±0.2 | 256.7 ns | 649.9 ns | 842.5 ns | 13.2 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 107 ns ±0.3 | 173.4 ns | 594.8 ns | 692.9 ns | 9.3 M/s | - |

#### tls/echo_4k

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 76,699.9 ns ±4,367.3 | 54,438 ns | 87,164 ns | 93,132 ns | 13 K/s | - |
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 87,273.5 ns ±5,885.4 | 84,670 ns | 326,987 ns | 406,779 ns | 11.5 K/s | - |

#### tls/handshake_full

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 819,572 ns ±34,583.7 | 1 ms | 3 ms | 33.6 ms | 1.2 K/s | - |
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 826,485.2 ns ±75,519.2 | 868,383 ns | 2.7 ms | 4 ms | 1.2 K/s | - |

#### tls/handshake_resume

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 777,086.9 ns ±29,237.8 | 932,065 ns | 1.4 ms | 1.7 ms | 1.3 K/s | - |
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 805,490 ns ±39,292.1 | 827,268 ns | 1.2 ms | 1.2 ms | 1.2 K/s | - |

#### tls/pipe_64k

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 19.9 ms ±777,181 | 19.9 ms | 23.5 ms | 23.5 ms | 0.1 K/s | 845.1 MB/s |
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 21.3 ms ±401,182 | 21.3 ms | 26.3 ms | 26.3 ms | 0 K/s | 788.1 MB/s |

### s1 (linux/x86_64, 4 wątki)

Odcisk `6bb0a9a510efe1e5`

#### buf/alloc_free_1m

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| bytes | bytes 1.12 · bench-bytes · t0 · none | 5,049.7 ns ±49.4 | 4,609 ns | 15,609 ns | 16,170 ns | 198 K/s | - |
| vec | std · std · t0 · none | 5,057.6 ns ±32.9 | 4,417 ns | 13,525 ns | 17,754 ns | 197.7 K/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 5,345.2 ns ±42.3 | 4,468 ns | 15,900 ns | 17,232 ns | 187.1 K/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 5,412 ns ±117.6 | 4,569 ns | 14,587 ns | 15,379 ns | 184.8 K/s | - |

#### buf/alloc_free_4k

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 48.4 ns ±0.1 | 49.1 ns | 53.9 ns | 56.8 ns | 20.6 M/s | - |
| vec | std · std · t0 · none | 48.7 ns ±0.1 | 49.1 ns | 56.3 ns | 363 ns | 20.5 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 49.4 ns ±0.1 | 50.1 ns | 51 ns | 56.8 ns | 20.2 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 68 ns ±0.1 | 68.8 ns | 77.5 ns | 881.6 ns | 14.7 M/s | - |

#### buf/alloc_free_64b

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| vec | std · std · t0 · none | 43.3 ns ±0.2 | 42.6 ns | 50.1 ns | 372.8 ns | 23.1 M/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 43.4 ns ±0.2 | 43.8 ns | 44.3 ns | 50.5 ns | 23 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 44.4 ns ±0.2 | 45.3 ns | 45.8 ns | 52.3 ns | 22.5 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 68.5 ns ±0.2 | 68.8 ns | 72.1 ns | 77.5 ns | 14.6 M/s | - |

#### buf/alloc_free_64k

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| vec | std · std · t0 · none | 5,871.4 ns ±33 | 5,040 ns | 16,642 ns | 18,846 ns | 170.3 K/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 5,906.7 ns ±47.9 | 5,060 ns | 13,314 ns | 20,309 ns | 169.3 K/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 5,956.6 ns ±31.2 | 5,220 ns | 13,476 ns | 39,854 ns | 167.9 K/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 5,982.9 ns ±106.5 | 5,110 ns | 21,831 ns | 26,600 ns | 167.1 K/s | - |

#### buf/clone_handle

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 5.1 ns ±0 | 5.1 ns | 5.2 ns | 62.3 ns | 194.9 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 19.9 ns ±0.1 | 19.6 ns | 20.4 ns | 168.8 ns | 50.2 M/s | - |
| vec | std · std · t0 · none | 113.2 ns ±1.3 | 113.6 ns | 115.8 ns | 141.3 ns | 8.8 M/s | 36.2 GB/s |

#### buf/fill

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 60.8 ns ±0.3 | 60.1 ns | 61.3 ns | 67.8 ns | 16.4 M/s | 67.4 GB/s |
| vec | std · std · t0 · none | 64.5 ns ±1 | 63.3 ns | 81.4 ns | 83.9 ns | 15.5 M/s | 63.5 GB/s |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 64.5 ns ±0.6 | 63.9 ns | 65.1 ns | 68.9 ns | 15.5 M/s | 63.5 GB/s |

#### buf/pool_1m

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 2.7 ns ±0 | 2.2 ns | 2.2 ns | 2.6 ns | 372.9 M/s | - |

#### buf/pool_4k

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 30.6 ns ±0.1 | 33.1 ns | 51.9 ns | 292.4 ns | 32.7 M/s | - |

#### buf/pool_64b

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 30.1 ns ±0.4 | 31.8 ns | 34.5 ns | 35.6 ns | 33.2 M/s | - |

#### buf/pool_64k

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 32 ns ±0.1 | 34.1 ns | 35.7 ns | 37.9 ns | 31.2 M/s | - |

#### buf/split_view

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 5 ns ±0 | 5 ns | 6.3 ns | 6.3 ns | 199.8 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 22 ns ±0 | 22.2 ns | 25.9 ns | 131.5 ns | 45.5 M/s | - |

#### chan/async_spsc_b100

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik podrzędny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 22.7 ns ±0.1 | 57.9 ns | 143.2 ns | 341.1 ns | 44 M/s | 44 M msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 26.5 ns ±0.1 | 70.9 ns | 170.8 ns | 289.5 ns | 37.8 M/s | 37.8 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 27.6 ns ±0 | 141.4 ns | 327.9 ns | 381.5 ns | 36.2 M/s | 36.2 M msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 38 ns ±0.1 | 105 ns | 355.5 ns | 562.5 ns | 26.3 M/s | 26.3 M msg/s |
| async-channel | async-channel 2.5 · bench-chan · t1 · none | 82.2 ns ±0.1 | 235.1 ns | 477 ns | 1,006.5 ns | 12.2 M/s | 12.2 M msg/s |

#### chan/mpmc16_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryki drugorzędne |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 20.6 ns ±0.8 | 3,043.9 ns | 6,327.6 ns | 7,238.9 ns | 48.5 M/s | 48.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 53.2 ns ±2.5 | 7,106.5 ns | 12,698.3 ns | 13,864.9 ns | 18.8 M/s | 18.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 73.5 ns ±2.8 | 14,128.5 ns | 155,989.6 ns | 158,595.2 ns | 13.6 M/s | 13.6 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 111.5 ns ±6 | 13,779 ns | 26,954.5 ns | 27,362.3 ns | 9 M/s | 9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 305.5 ns ±20.3 | 15,128.5 ns | 20,186.1 ns | 20,635.1 ns | 3.3 M/s | 3.3 M msg/s |

#### chan/mpmc16_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryki drugorzędne |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 18.6 ns ±0.4 | 2,363.6 ns | 3,762.1 ns | 4,550.4 ns | 53.9 M/s | 53.9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 31.3 ns ±1.4 | 4,770.5 ns | 75,318.2 ns | 76,381.5 ns | 31.9 M/s | 31.9 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 38.1 ns ±2.7 | 6,258.1 ns | 11,962.6 ns | 22,869.9 ns | 26.2 M/s | 26.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 64.4 ns ±3.8 | 10,658.2 ns | 20,568.2 ns | 23,694.1 ns | 15.5 M/s | 15.5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 202.8 ns ±8.3 | 14,349.6 ns | 20,877.5 ns | 21,596.3 ns | 4.9 M/s | 4.9 M msg/s |

#### chan/mpmc2_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryki drugorzędne |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 18.4 ns ±0.5 | 724.9 ns | 5,700 ns | 5,881.8 ns | 54.2 M/s | 54.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 34.8 ns ±2.5 | 891 ns | 2,509 ns | 2,521.6 ns | 28.7 M/s | 28.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 41.8 ns ±3.2 | 931.4 ns | 3,697 ns | 5,481.6 ns | 23.9 M/s | 23.9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 146.3 ns ±9.6 | 3,783.8 ns | 7,071.5 ns | 7,262 ns | 6.8 M/s | 6.8 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 254.2 ns ±12.4 | 10,066.5 ns | 18,570 ns | 22,257 ns | 3.9 M/s | 3.9 M msg/s |

#### chan/mpmc2_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryki drugorzędne |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 16.7 ns ±0.1 | 407.6 ns | 5,855.7 ns | 9,029.5 ns | 59.9 M/s | 59.9 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 17.8 ns ±0.4 | 597 ns | 1,940.3 ns | 2,109 ns | 56.3 M/s | 56.3 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 20.9 ns ±0.4 | 663.3 ns | 2,514.4 ns | 24,522.1 ns | 47.8 M/s | 47.8 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 41.4 ns ±2.4 | 1,950.3 ns | 46,082.3 ns | 47,086.3 ns | 24.2 M/s | 24.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 158.5 ns ±14.7 | 4,769 ns | 10,172.7 ns | 11,535 ns | 6.3 M/s | 6.3 M msg/s |

#### chan/mpmc4_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryki drugorzędne |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 25 ns ±1.8 | 1,376.9 ns | 3,056.2 ns | 4,848.2 ns | 40 M/s | 40 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 47 ns ±2.7 | 1,950.7 ns | 5,677.8 ns | 16,074.8 ns | 21.3 M/s | 21.3 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 51 ns ±2.8 | 2,464.1 ns | 6,487.3 ns | 6,526.3 ns | 19.6 M/s | 19.6 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 94.1 ns ±5.1 | 4,740.3 ns | 9,967.6 ns | 10,378.3 ns | 10.6 M/s | 10.6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 308.2 ns ±16.2 | 16,085.8 ns | 43,006 ns | 104,321.8 ns | 3.2 M/s | 3.2 M msg/s |

#### chan/mpmc4_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryki drugorzędne |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 16.8 ns ±0.3 | 593.8 ns | 1,494.7 ns | 1,665.3 ns | 59.6 M/s | 59.6 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 23 ns ±0.4 | 964.8 ns | 1,937.1 ns | 3,554 ns | 43.4 M/s | 43.4 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 36 ns ±3.2 | 1,457.4 ns | 3,015.3 ns | 4,211.5 ns | 27.8 M/s | 27.8 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 60.7 ns ±5.5 | 4,884.9 ns | 18,818.6 ns | 23,463.6 ns | 16.5 M/s | 16.5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 184.2 ns ±6.9 | 11,095.8 ns | 26,580.3 ns | 35,203.8 ns | 5.4 M/s | 5.4 M msg/s |

#### chan/mpmc8_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryki drugorzędne |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 20.7 ns ±1.2 | 2,017.8 ns | 9,187.5 ns | 10,926.2 ns | 48.4 M/s | 48.4 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 39 ns ±3.2 | 3,494.1 ns | 7,375.6 ns | 7,514.6 ns | 25.7 M/s | 25.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 50.4 ns ±4.1 | 12,351.4 ns | 42,612.8 ns | 49,004.2 ns | 19.9 M/s | 19.9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 77.2 ns ±2.8 | 7,782.3 ns | 16,015.1 ns | 17,063.5 ns | 13 M/s | 13 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 369.1 ns ±19.3 | 18,333.3 ns | 33,489.1 ns | 150,046.6 ns | 2.7 M/s | 2.7 M msg/s |

#### chan/mpmc8_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryki drugorzędne |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 18.4 ns ±0.8 | 3,051 ns | 22,339 ns | 25,902.4 ns | 54.3 M/s | 54.3 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 26.5 ns ±0.8 | 1,833.5 ns | 3,772.4 ns | 36,054.5 ns | 37.7 M/s | 37.7 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 34.9 ns ±3 | 2,887.1 ns | 4,779.4 ns | 6,576.1 ns | 28.6 M/s | 28.6 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 53.2 ns ±4.2 | 8,666.9 ns | 26,017.8 ns | 30,763.6 ns | 18.8 M/s | 18.8 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 189.7 ns ±9.4 | 11,498 ns | 23,250.1 ns | 24,710.5 ns | 5.3 M/s | 5.3 M msg/s |

#### chan/mpsc16_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryki drugorzędne |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 26.5 ns ±1.4 | 1,031 ns | 9,312.8 ns | 19,099.1 ns | 37.7 M/s | 37.7 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 79.4 ns ±7.9 | 3,829.8 ns | 6,489.8 ns | 8,439.1 ns | 12.6 M/s | 12.6 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 209.3 ns ±12.1 | 3,631.8 ns | 8,330.7 ns | 28,710.3 ns | 4.8 M/s | 4.8 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 321.4 ns ±61.8 | 8,566.8 ns | 15,018.3 ns | 15,535.5 ns | 3.1 M/s | 3.1 M msg/s |
| std | std · std · t0 · none | 750.3 ns ±167.8 | 5,780.3 ns | 9,682 ns | 9,970.6 ns | 1.3 M/s | 1.3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 1,909.8 ns ±89.6 | 3,208.5 ns | 10,555.6 ns | 14,945.7 ns | 523.6 K/s | 523.5 K msg/s |

#### chan/mpsc16_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryki drugorzędne |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 23 ns ±0.4 | 2,010.7 ns | 14,592.5 ns | 29,147.8 ns | 43.5 M/s | 43.5 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 23.2 ns ±0.8 | 3,058.6 ns | 37,903.9 ns | 39,837.6 ns | 43.2 M/s | 43.2 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 27.9 ns ±5.8 | 1,757.1 ns | 6,885.2 ns | 11,329.5 ns | 35.9 M/s | 35.9 M msg/s |
| std | std · std · t0 · none | 47.1 ns ±1.4 | 3,698.8 ns | 7,582.4 ns | 8,792.3 ns | 21.2 M/s | 21.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 53 ns ±3.6 | 4,055.8 ns | 7,987 ns | 8,106.5 ns | 18.9 M/s | 18.9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 120.6 ns ±4.6 | 3,215.4 ns | 7,737.8 ns | 12,352.7 ns | 8.3 M/s | 8.3 M msg/s |

#### chan/mpsc1_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryki drugorzędne |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 25.2 ns ±4.9 | 505.5 ns | 837.6 ns | 961.8 ns | 39.6 M/s | 39.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 57 ns ±1.3 | 1,191.7 ns | 3,632.9 ns | 4,580.3 ns | 17.6 M/s | 17.6 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 87.1 ns ±33.8 | 1,802.6 ns | 3,345.5 ns | 3,438.2 ns | 11.5 M/s | 11.5 M msg/s |
| std | std · std · t0 · none | 141.9 ns ±9.3 | 2,592.4 ns | 5,565.6 ns | 6,064 ns | 7 M/s | 7 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 178.6 ns ±21.1 | 2,576.5 ns | 6,896.3 ns | 8,203.7 ns | 5.6 M/s | 5.6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 208.8 ns ±9.4 | 4,915.2 ns | 10,914.8 ns | 12,395.4 ns | 4.8 M/s | 4.8 M msg/s |

#### chan/mpsc1_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryki drugorzędne |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 19.1 ns ±0.3 | 418.9 ns | 932.1 ns | 991.7 ns | 52.3 M/s | 52.3 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 19.5 ns ±0.5 | 381.5 ns | 8,228.2 ns | 11,837.5 ns | 51.3 M/s | 51.3 M msg/s |
| std | std · std · t0 · none | 25.3 ns ±2.7 | 707.8 ns | 1,215.8 ns | 1,271.2 ns | 39.5 M/s | 39.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 28.7 ns ±0.5 | 852.2 ns | 1,684.6 ns | 1,788.8 ns | 34.8 M/s | 34.8 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 53.4 ns ±3.8 | 1,062.5 ns | 1,632.1 ns | 2,224.2 ns | 18.7 M/s | 18.7 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 102.2 ns ±21.2 | 2,084.9 ns | 5,829.9 ns | 6,261.8 ns | 9.8 M/s | 9.8 M msg/s |

#### chan/mpsc2_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Metryki drugorzędne |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 23 ns ±0.5 | 278.7 ns | 932.2 ns | 1,072.5 ns | 43.5 M/s | 43.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 65.1 ns ±1.6 | 1,237.3 ns | 3,695.7 ns | 3,916.1 ns | 15.4 M/s | 15.4 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 94.4 ns ±9.8 | 2,506.6 ns | 8,901.9 ns | 9,199.4 ns | 10.6 M/s | 10.6 M msg/s |
| std | std · std · t0 · none | 99.3 ns ±12.8 | 2,458.6 ns | 5,611.5 ns | 5,713.6 ns | 10.1 M/s | 10.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 187 ns ±2.2 | 2,802.2 ns | 6,757.7 ns | 6,807.8 ns | 5.3 M/s | 5.3 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 192.9 ns ±20.1 | 2,424.7 ns | 7,136.7 ns | 7,799.8 ns | 5.2 M/s | 5.2 M msg/s |

#### chan/mpsc2_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 18.7 ns ±0.4 | 339.1 ns | 809.9 ns | 949.4 ns | 53.6 M/s | 53.6 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 21.7 ns ±0.6 | 597.9 ns | 15,058.8 ns | 24,987.1 ns | 46.1 M/s | 46.1 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 34.3 ns ±9.9 | 402.4 ns | 1,150.5 ns | 1,300.1 ns | 29.1 M/s | 29.1 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 64.3 ns ±23.9 | 1,735.8 ns | 53,299.8 ns | 61,984.9 ns | 15.6 M/s | 15.6 M msg/s |
| std | std · std · t0 · none | 73.4 ns ±10.7 | 1,593 ns | 3,668.3 ns | 3,903.8 ns | 13.6 M/s | 13.6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 106.5 ns ±10.6 | 2,928.5 ns | 6,691.6 ns | 7,061.2 ns | 9.4 M/s | 9.4 M msg/s |

#### chan/mpsc4_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 25.8 ns ±0.7 | 447.8 ns | 1,959.2 ns | 2,071.9 ns | 38.8 M/s | 38.8 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 77.7 ns ±8.9 | 1,754.2 ns | 13,346.8 ns | 14,421.3 ns | 12.9 M/s | 12.9 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 83.9 ns ±7 | 2,377.9 ns | 5,940.4 ns | 6,442.2 ns | 11.9 M/s | 11.9 M msg/s |
| std | std · std · t0 · none | 87 ns ±10 | 1,983.8 ns | 11,363.8 ns | 12,378.3 ns | 11.5 M/s | 11.5 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 196.2 ns ±16.7 | 4,628.8 ns | 11,872.3 ns | 12,308.3 ns | 5.1 M/s | 5.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 301.9 ns ±6.6 | 5,041.8 ns | 20,606.3 ns | 22,086.5 ns | 3.3 M/s | 3.3 M msg/s |

#### chan/mpsc4_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 19.1 ns ±0.7 | 450.6 ns | 1,378.2 ns | 1,560.3 ns | 52.4 M/s | 52.4 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 21.3 ns ±0.4 | 495 ns | 22,797.7 ns | 24,675 ns | 46.9 M/s | 46.9 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 22.1 ns ±2.1 | 354.8 ns | 1,369 ns | 1,427.5 ns | 45.2 M/s | 45.2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 25.2 ns ±1.4 | 470.6 ns | 2,161.6 ns | 2,290.8 ns | 39.7 M/s | 39.7 M msg/s |
| std | std · std · t0 · none | 48 ns ±3.9 | 1,110.1 ns | 2,591.4 ns | 3,084.9 ns | 20.8 M/s | 20.8 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 104.1 ns ±12 | 3,176 ns | 6,815.3 ns | 7,417.8 ns | 9.6 M/s | 9.6 M msg/s |

#### chan/mpsc8_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 27.2 ns ±1.8 | 652.5 ns | 1,539.1 ns | 1,562.7 ns | 36.8 M/s | 36.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 85.3 ns ±3.6 | 4,939.3 ns | 13,839.9 ns | 20,409.8 ns | 11.7 M/s | 11.7 M msg/s |
| std | std · std · t0 · none | 123.5 ns ±11.6 | 4,263 ns | 12,481 ns | 13,317.5 ns | 8.1 M/s | 8.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 190.1 ns ±14 | 3,753.3 ns | 10,268.1 ns | 13,025.8 ns | 5.3 M/s | 5.3 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 204.9 ns ±22.9 | 6,681.4 ns | 15,854.8 ns | 18,031.6 ns | 4.9 M/s | 4.9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 627.1 ns ±32.4 | 4,842.9 ns | 15,034.6 ns | 32,109.4 ns | 1.6 M/s | 1.6 M msg/s |

#### chan/mpsc8_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 19.9 ns ±1.3 | 551.3 ns | 1,706.3 ns | 2,092.9 ns | 50.4 M/s | 50.4 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 21.6 ns ±0.3 | 1,507.8 ns | 29,564 ns | 30,138.3 ns | 46.3 M/s | 46.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 23 ns ±1.8 | 1,613.1 ns | 10,956.4 ns | 26,604.9 ns | 43.5 M/s | 43.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 23.6 ns ±0.9 | 1,896.6 ns | 16,139.2 ns | 27,147.4 ns | 42.3 M/s | 42.3 M msg/s |
| std | std · std · t0 · none | 52.5 ns ±3.4 | 2,147.9 ns | 4,497.8 ns | 5,422.8 ns | 19 M/s | 19 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 121.9 ns ±7.3 | 4,045.4 ns | 11,548 ns | 13,643.3 ns | 8.2 M/s | 8.2 M msg/s |

#### chan/multiplex4

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 15.4 ns ±1.4 | 593 ns | 1,812.8 ns | 2,548.2 ns | 64.9 M/s | 64.9 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 26.8 ns ±6 | 1,151.1 ns | 2,593.2 ns | 2,658.9 ns | 37.3 M/s | 37.3 M msg/s |

#### chan/oneshot_rt

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 282.3 ns ±5.2 | 526.3 ns | 709 ns | 2,359.3 ns | 3.5 M/s | 3.5 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 285.2 ns ±4.7 | 541 ns | 714 ns | 1,743.3 ns | 3.5 M/s | 3.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 294.2 ns ±0.3 | 548.5 ns | 699 ns | 1,671 ns | 3.4 M/s | 3.4 M msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 424.9 ns ±1.6 | 808 ns | 3,096.3 ns | 3,957.7 ns | 2.4 M/s | 2.4 M msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 573.5 ns ±4.1 | 1,107.5 ns | 1,192.5 ns | 3,106 ns | 1.7 M/s | 1.7 M msg/s |

#### chan/rt_mpmc4_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 31.7 ns ±0.3 | 141.5 ns | 253.3 ns | 667.2 ns | 31.5 M/s | 31.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 37.2 ns ±0.1 | 237.1 ns | 265.9 ns | 303.5 ns | 26.9 M/s | 26.9 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 89.5 ns ±0.1 | 379.1 ns | 1,318.3 ns | 1,339.2 ns | 11.2 M/s | 11.2 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none · tokio mpsc receiver is not cloneable | Nie dotyczy | - | - | - | - | - |

#### chan/rt_mpsc4_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 27 ns ±0.2 | 91.6 ns | 173.1 ns | 488.7 ns | 37.1 M/s | 37.1 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 28.4 ns ±0.3 | 98.2 ns | 433.1 ns | 473.4 ns | 35.3 M/s | 35.3 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 32.8 ns ±0.3 | 160.6 ns | 376.4 ns | 385 ns | 30.5 M/s | 30.5 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 74 ns ±0.7 | 392.4 ns | 785.7 ns | 1,603 ns | 13.5 M/s | 13.5 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 86.5 ns ±1 | 300.7 ns | 636.2 ns | 723.1 ns | 11.6 M/s | 11.6 M msg/s |

#### chan/rt_multiplex4

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 32.1 ns ±0.1 | 285.8 ns | 826.6 ns | 940.2 ns | 31.1 M/s | 31.1 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 77.9 ns ±0.3 | 370.7 ns | 727.3 ns | 751.4 ns | 12.8 M/s | 12.8 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 78.1 ns ±0.3 | 389.9 ns | 1,495.3 ns | 1,553.8 ns | 12.8 M/s | 12.8 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 124.4 ns ±0.1 | 750.1 ns | 1,951.1 ns | 2,282 ns | 8 M/s | 8 M msg/s |

#### chan/rt_oneshot

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 174.9 ns ±0.9 | 202.2 ns | 1,255.7 ns | 1,329.2 ns | 5.7 M/s | 5.7 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 284 ns ±0.3 | 543.5 ns | 2,627.3 ns | 2,872.8 ns | 3.5 M/s | 3.5 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 446.9 ns ±2.6 | 805 ns | 1,169 ns | 4,151 ns | 2.2 M/s | 2.2 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 857 ns ±2.3 | 1,387.5 ns | 5,580 ns | 7,564 ns | 1.2 M/s | 1.2 M msg/s |

#### chan/rt_select4_rr

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 67.5 ns ±0.5 | 803.3 ns | 1,927 ns | 2,343.5 ns | 14.8 M/s | 14.8 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 77.3 ns ±0.2 | 378.3 ns | 1,351.7 ns | 1,381.8 ns | 12.9 M/s | 12.9 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 78.6 ns ±0.9 | 373.2 ns | 1,536.3 ns | 1,807.6 ns | 12.7 M/s | 12.7 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 124.9 ns ±0.2 | 745.1 ns | 1,190.9 ns | 2,075.3 ns | 8 M/s | 8 M msg/s |

#### chan/rt_spsc_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 23.2 ns ±0.1 | 58.3 ns | 308.3 ns | 366.4 ns | 43.1 M/s | 43.1 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 28.4 ns ±0.5 | 75.4 ns | 333.7 ns | 453.9 ns | 35.3 M/s | 35.3 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 28.8 ns ±0 | 115.6 ns | 285.1 ns | 307.4 ns | 34.8 M/s | 34.8 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 70.9 ns ±0.2 | 177 ns | 305.9 ns | 781.5 ns | 14.1 M/s | 14.1 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 82.3 ns ±0.1 | 230.4 ns | 553.4 ns | 1,193 ns | 12.1 M/s | 12.1 M msg/s |

#### chan/select4_bias

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 75.6 ns ±20.9 | 4,415 ns | 87,399.7 ns | 87,643.7 ns | 13.2 M/s | 13.2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 91.5 ns ±11.1 | 6,603.8 ns | 15,084.8 ns | 16,084 ns | 10.9 M/s | 10.9 M msg/s |

#### chan/select4_rand

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 34.3 ns ±1.3 | 999 ns | 6,274.4 ns | 8,380.9 ns | 29.1 M/s | 29.1 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 142.3 ns ±14.9 | 5,305 ns | 17,450.5 ns | 18,690.1 ns | 7 M/s | 7 M msg/s |

#### chan/select4_rr

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 24.7 ns ±0.9 | 575.8 ns | 1,602.5 ns | 1,723 ns | 40.5 M/s | 40.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 155.2 ns ±3.2 | 12,027.3 ns | 25,831 ns | 33,443 ns | 6.4 M/s | 6.4 M msg/s |

#### chan/spsc_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 16.2 ns ±1.2 | 429.2 ns | 832.7 ns | 964.1 ns | 61.7 M/s | 61.7 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 26.2 ns ±4.7 | 856 ns | 1,767.4 ns | 2,408.9 ns | 38.2 M/s | 38.2 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 65.4 ns ±10 | 1,599.9 ns | 3,576.1 ns | 3,733.3 ns | 15.3 M/s | 15.3 M msg/s |
| std | std · std · t0 · none | 141.7 ns ±4.8 | 2,402 ns | 7,933.8 ns | 7,950.1 ns | 7.1 M/s | 7.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 155 ns ±12.9 | 2,072.6 ns | 7,040.3 ns | 7,598.7 ns | 6.5 M/s | 6.5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 192.5 ns ±8.5 | 4,411.7 ns | 7,627.7 ns | 7,944.8 ns | 5.2 M/s | 5.2 M msg/s |

#### chan/spsc_one

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 110.4 ns ±3.3 | 1,396.6 ns | 3,932.4 ns | 3,954.4 ns | 9.1 M/s | 9.1 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 111.7 ns ±6.1 | 2,830.9 ns | 7,397.1 ns | 7,507.6 ns | 9 M/s | 9 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 150.6 ns ±6 | 3,332 ns | 7,684.4 ns | 13,385.1 ns | 6.6 M/s | 6.6 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 244.9 ns ±13.7 | 10,027 ns | 31,263 ns | 52,479.2 ns | 4.1 M/s | 4.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 5,458.4 ns ±56.7 | 19,107 ns | 38,112 ns | 40,336 ns | 183.2 K/s | 183.2 K msg/s |
| std | std · std · t0 · none | 16,350.8 ns ±438.4 | 22,873 ns | 48,051 ns | 48,921 ns | 61.2 K/s | 61.2 K msg/s |

#### chan/spsc_unbounded

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 15.2 ns ±0.1 | 327 ns | 766.4 ns | 887.9 ns | 65.9 M/s | 65.9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 20.5 ns ±0.4 | 480.7 ns | 1,147.3 ns | 1,271.4 ns | 48.8 M/s | 48.8 M msg/s |
| std | std · std · t0 · none | 21.1 ns ±0.8 | 448.8 ns | 895.7 ns | 906.1 ns | 47.4 M/s | 47.4 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 28.4 ns ±2.2 | 793.4 ns | 1,645.9 ns | 2,127.3 ns | 35.2 M/s | 35.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 44.9 ns ±11.6 | 1,134.7 ns | 2,294.8 ns | 2,987.8 ns | 22.3 M/s | 22.3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 115.7 ns ±17.1 | 2,985.7 ns | 6,921.8 ns | 8,725.3 ns | 8.6 M/s | 8.6 M msg/s |

#### chan/wg10k

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan-inline | hio_chan 0.1 · bench-hiochan · t0 · none | 52,400.2 ns ±67.3 | 5.1 ns | 7 ns | 7.2 ns | 19.1 K/s | - |
| crossfire-inline | crossfire 3.1 · bench-chan · t0 · none | 55,482.8 ns ±19.3 | 5.5 ns | 7 ns | 7.1 ns | 18 K/s | - |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 108,932.7 ns ±45.7 | 12.3 ns | 14.5 ns | 15.4 ns | 9.2 K/s | - |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 128,638.5 ns ±54.5 | 15.5 ns | 17.4 ns | 17.4 ns | 7.8 K/s | - |

#### dns/cache_hit

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio-table | tokio 1.54 · bench-dns · t1 · epoll | 15.3 ns ±0.1 | 17.6 ns | 17.8 ns | 36.9 ns | 65.5 M/s | - |
| hio | hio_dns 0.1 · bench-dns · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 46.8 ns ±0 | 52.4 ns | 52.4 ns | 67 ns | 21.4 M/s | - |

#### dns/codec_decode_reply_a4

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 124.2 ns ±0.5 | 122.6 ns | 124.7 ns | 147.9 ns | 8 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 1,166.7 ns ±1.8 | 1,182 ns | 9,939 ns | 12,834 ns | 857.1 K/s | - |

#### dns/codec_encode_query

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 55 ns ±0 | 55.9 ns | 56.5 ns | 61.7 ns | 18.2 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 762 ns ±0.7 | 941.5 ns | 1,022 ns | 2,239.5 ns | 1.3 M/s | - |

#### dns/local_udp_query

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 31,300.5 ns ±2,874.8 | 25,969 ns | 48,492 ns | 49,181 ns | 31.9 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · epoll | 36,116 ns ±1,507.6 | 33,332 ns | 104,978 ns | 132,961 ns | 27.7 K/s | - |

#### dns/singleflight_64

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 114,547.7 ns ±2,939.6 | 1,664.1 ns | 2,380 ns | 2,479 ns | 8.7 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · epoll | 803,587.3 ns ±24,738.1 | 11,734 ns | 14,828 ns | 14,932.4 ns | 1.2 K/s | - |

#### fs/direct_rand_4k

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · direct · balanced / page 4096B / interrupt / sq 128 / blk 4 | 21,944.4 ns ±1,639.7 | 34,906 ns | 62,448 ns | 71,033 ns | 45.6 K/s | 186.7 MB/s |

#### fs/direct_rand_4k_qd16

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · direct · balanced / page 4096B / interrupt / sq 128 / blk 4 | 44,345.7 ns ±2,820.3 | 231,255 ns | 287,372 ns | 327,517 ns | 22.6 K/s | 1.5 GB/s |

#### fs/direct_rand_write_4k

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · direct · balanced / page 4096B / interrupt / sq 128 / blk 4 | 215,360 ns ±10,680.3 | 179,218 ns | 455,949 ns | 768,870 ns | 4.6 K/s | 19 MB/s |

#### fs/open_close

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 1,722.1 ns ±14.1 | 4,438 ns | 10,690 ns | 35,426 ns | 580.7 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 1,897.1 ns ±4.7 | 3,918 ns | 13,936 ns | 14,647 ns | 527.1 K/s | - |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 2,323.9 ns ±8.5 | 4,609 ns | 12,946 ns | 16,060 ns | 430.3 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 19,360.6 ns ±1,410.2 | 26,169 ns | 88,297 ns | 93,556 ns | 51.7 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 32,852 ns ±2,152.2 | 22,773 ns | 49,875 ns | 54,474 ns | 30.4 K/s | - |

#### fs/rand_read_4k

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 758.6 ns ±14.4 | 2,114 ns | 7,789.5 ns | 14,261.5 ns | 1.3 M/s | 5.4 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 1,097.3 ns ±14.1 | 4,889 ns | 18,405 ns | 38,824 ns | 911.4 K/s | 3.7 GB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 1,481.3 ns ±10 | 8,836 ns | 26,429 ns | 57,428 ns | 675.1 K/s | 2.8 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 58,107.6 ns ±1,210.4 | 108,213 ns | 159,340 ns | 208,122 ns | 17.2 K/s | 70.5 MB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 135,491.1 ns ±6,198.2 | 124,936 ns | 199,206 ns | 207,311 ns | 7.4 K/s | 30.2 MB/s |

#### fs/seq_read_1m

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| compio | compio 0.19 · bench-compio · t1 · io_uring | 8.2 ms ±185,671 | 8.2 ms | 8.6 ms | 8.6 ms | 0.1 K/s | 8.2 GB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 12.6 ms ±286,049 | 12.6 ms | 13.1 ms | 13.1 ms | 0.1 K/s | 5.3 GB/s |
| std | std · std · t0 · thread | 15 ms ±559,645 | 15 ms | 16.2 ms | 16.2 ms | 0.1 K/s | 4.5 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 22.8 ms ±770,503 | 22.8 ms | 27.7 ms | 27.7 ms | 0 K/s | 2.9 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 28.5 ms ±1,810,594 | 28.5 ms | 31.2 ms | 31.2 ms | 0 K/s | 2.4 GB/s |

#### fs/seq_write_1m

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 44.1 ms ±718,835 | 44.1 ms | 46.6 ms | 46.6 ms | 0 K/s | 1.5 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 52.3 ms ±528,697 | 52.3 ms | 54.4 ms | 54.4 ms | 0 K/s | 1.3 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 55.6 ms ±6,253,607 | 55.6 ms | 62.8 ms | 62.8 ms | 0 K/s | 1.2 GB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 61.1 ms ±5,622,548 | 61.1 ms | 67.7 ms | 67.7 ms | 0 K/s | 1.1 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 78.2 ms ±1,770,228 | 78.2 ms | 83.9 ms | 83.9 ms | 0 K/s | 858.3 MB/s |

#### fs/writev_batch

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 6,735 ns ±170.6 | 251,194 ns | 564,615 ns | 1.2 ms | 148.5 K/s | 2.4 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 25,170.3 ns ±692.9 | 240,964 ns | 547,163 ns | 1.3 ms | 39.7 K/s | 650.9 MB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 25,510.2 ns ±944.7 | 255,280 ns | 542,993 ns | 773,607 ns | 39.2 K/s | 642.3 MB/s |

#### mock/chaos_echo_4k

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 5,800.6 ns ±18.6 | 5,891 ns | 16,120 ns | 21,391 ns | 172.4 K/s | 706.1 MB/s |

#### mock/tcp_echo_4k

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 5,080.6 ns ±9 | 5,241 ns | 11,793 ns | 12,654 ns | 196.8 K/s | 806.2 MB/s |

#### mock/wake_storm

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 11.6 ns ±0 | 11.9 ns | 11.9 ns | 13.1 ns | 86.6 M/s | - |

#### net/tcp_conn_rate

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 59,504.4 ns ±1,832.2 | 130,987 ns | 266,923 ns | 272,112 ns | 16.8 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 59,671.4 ns ±1,668.8 | 66,535 ns | 115,377 ns | 149,102 ns | 16.8 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 62,866.8 ns ±2,622.1 | 94,519 ns | 257,606 ns | 264,178 ns | 15.9 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 63,543.4 ns ±6,133.7 | 90,691 ns | 182,624 ns | 269,919 ns | 15.7 K/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 66,203.9 ns ±4,939.4 | 85,141 ns | 182,405 ns | 300,586 ns | 15.1 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 86,331.3 ns ±4,675.3 | 87,345 ns | 174,267 ns | 193,895 ns | 11.6 K/s | - |

#### net/tcp_echo_64b

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 8,657.6 ns ±139.6 | 70,012 ns | 165,662 ns | 214,945 ns | 115.5 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 9,969.2 ns ±715.7 | 66,286 ns | 131,587 ns | 148,480 ns | 100.3 K/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 10,091.5 ns ±934.7 | 62,578 ns | 113,675 ns | 194,055 ns | 99.1 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 10,652.3 ns ±55.4 | 104,076 ns | 231,656 ns | 320,333 ns | 93.9 K/s | - |
| std | std · std · t0 · thread | 30,380 ns ±2,761.1 | 175,712 ns | 301,679 ns | 1 ms | 32.9 K/s | - |
| hio-latency | hio_net 0.1 · bench · t1 · io_uring · latency / page 4096B / busy_poll 50us / napi / busy 50us / cap napi / sq 128 / blk 4 | 33,382.3 ns ±725.3 | 39,676 ns | 121,909 ns | 149,222 ns | 30 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 38,371.8 ns ±612.4 | 36,538 ns | 110,148 ns | 118,193 ns | 26.1 K/s | - |
| hio-napi | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / napi / busy 50us / cap napi / sq 128 / blk 4 | 41,380.4 ns ±1,379 | 30,688 ns | 84,950 ns | 91,583 ns | 24.2 K/s | - |
| hio-throughput | hio_net 0.1 · bench · t1 · io_uring · throughput / page 4096B / interrupt / sq 256 / blk 4 | 50,554.3 ns ±4,350.3 | 44,854 ns | 161,994 ns | 164,881 ns | 19.8 K/s | - |
| hio-lowmem | hio_net 0.1 · bench · t1 · io_uring · low_memory / page 4096B / interrupt / sq 64 / blk 2 | 60,559.6 ns ±1,953.6 | 53,752 ns | 145,003 ns | 167,937 ns | 16.5 K/s | - |

#### net/tcp_echo_mesh

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · io_uring | 23,925.8 ns ±2,211.9 | 539,319.3 ns | 961,833 ns | 1 ms | 41.8 K/s | - |
| std | std · std · t0 · thread · wiersz siatki wielordzeniowej zaimplementowano wyłącznie dla hio | Nie dotyczy | - | - | - | - | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll · wiersz siatki wielordzeniowej zaimplementowano wyłącznie dla hio | Nie dotyczy | - | - | - | - | - |
| smol | smol 2.0 · bench-smol · t1 · epoll · wiersz siatki wielordzeniowej zaimplementowano wyłącznie dla hio | Nie dotyczy | - | - | - | - | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · wiersz siatki wielordzeniowej zaimplementowano wyłącznie dla hio | Nie dotyczy | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · wiersz siatki wielordzeniowej zaimplementowano wyłącznie dla hio | Nie dotyczy | - | - | - | - | - |

#### net/tcp_echo_multi_64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 224,529.6 ns ±5,672.9 | 113,029.3 ns | 150,092.1 ns | 150,644.1 ns | 4.5 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 303,484.4 ns ±11,432.6 | 7,320.8 ns | 12,025.5 ns | 13,018 ns | 3.3 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 540,482.7 ns ±17,850.9 | 46,963.2 ns | 53,868.4 ns | 53,958.4 ns | 1.9 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 672,200.6 ns ±30,098.8 | 67,034.3 ns | 97,937.1 ns | 101,152.5 ns | 1.5 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scena niezaimplementowana dla compio | Nie dotyczy | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scena niezaimplementowana dla monoio | Nie dotyczy | - | - | - | - | - |

#### net/tcp_pipe_64k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 20.1 ms ±717,243 | 20.1 ms | 21.3 ms | 21.3 ms | 0 K/s | 3.3 GB/s |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 22.5 ms ±770,011 | 22.5 ms | 24.3 ms | 24.3 ms | 0 K/s | 3 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 26.1 ms ±644,114 | 26.1 ms | 28.8 ms | 28.8 ms | 0 K/s | 2.6 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 26.7 ms ±718,082 | 26.7 ms | 29.1 ms | 29.1 ms | 0 K/s | 2.5 GB/s |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 28.5 ms ±896,161 | 28.5 ms | 30.5 ms | 30.5 ms | 0 K/s | 2.4 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 30.3 ms ±1,105,514 | 30.3 ms | 31.9 ms | 31.9 ms | 0 K/s | 2.2 GB/s |

#### net/tcp_proxy_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 20,416.4 ns ±426.1 | 125,736 ns | 187,684 ns | 205,377 ns | 49 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 26,718.5 ns ±2,411.9 | 213,993 ns | 341,373 ns | 425,683 ns | 37.4 K/s | - |
| std | std · std · t0 · thread | 55,738.3 ns ±960.9 | 230,875 ns | 301,479 ns | 322,658 ns | 17.9 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 84,911.1 ns ±6,672.2 | 88,917 ns | 151,625 ns | 154,861 ns | 11.8 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scena niezaimplementowana dla compio | Nie dotyczy | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scena niezaimplementowana dla monoio | Nie dotyczy | - | - | - | - | - |

#### net/udp_batch_64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 257,597.6 ns ±23,722.8 | 6,733 ns | 10,736.2 ns | 10,881.8 ns | 3.9 K/s | 248.4 K msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 367,033.9 ns ±1,779.6 | 6,011.7 ns | 6,855.6 ns | 7,244.9 ns | 2.7 K/s | 174.4 K msg/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 386,994.6 ns ±18,081.1 | 6,247.3 ns | 9,756.4 ns | 10,344.5 ns | 2.6 K/s | 165.4 K msg/s |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 512,592 ns ±28,835.1 | 9,853.3 ns | 13,313.2 ns | 14,026.4 ns | 2 K/s | 124.9 K msg/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scena niezaimplementowana dla compio | Nie dotyczy | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scena niezaimplementowana dla monoio | Nie dotyczy | - | - | - | - | - |

#### net/udp_managed_64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio-managed | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 190,629.1 ns ±8,055 | 10,320.4 ns | 13,191.4 ns | 14,189.5 ns | 5.2 K/s | 167.9 K msg/s |
| hio-classic | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 196,349.5 ns ±14,753.7 | 5,631.2 ns | 13,410.9 ns | 13,752.2 ns | 5.1 K/s | 163 K msg/s |

#### net/udp_pingpong

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 7,828 ns ±65.2 | 20,978 ns | 43,862 ns | 44,583 ns | 127.7 K/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 8,496.9 ns ±440.6 | 25,248 ns | 51,066 ns | 72,497 ns | 117.7 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 9,420.8 ns ±229 | 21,290 ns | 38,542 ns | 88,006 ns | 106.1 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 10,156.7 ns ±189.7 | 65,474 ns | 129,875 ns | 147,398 ns | 98.5 K/s | - |
| std | std · std · t0 · thread | 29,266 ns ±608.6 | 75,022 ns | 194,296 ns | 220,005 ns | 34.2 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 31,842.9 ns ±578.3 | 23,143 ns | 51,918 ns | 69,682 ns | 31.4 K/s | - |

#### net/uds_echo_64k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 10 ms ±221,268 | 10 ms | 10.4 ms | 10.4 ms | 0.1 K/s | 6.7 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 16.1 ms ±309,265 | 16.1 ms | 17.5 ms | 17.5 ms | 0.1 K/s | 4.2 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 16.3 ms ±700,260 | 16.3 ms | 17.6 ms | 17.6 ms | 0.1 K/s | 4.1 GB/s |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 16.5 ms ±234,751 | 16.5 ms | 18 ms | 18 ms | 0.1 K/s | 4.1 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 18.1 ms ±853,409 | 18.1 ms | 20.4 ms | 20.4 ms | 0.1 K/s | 3.7 GB/s |
| std | std · std · t0 · thread | 19.7 ms ±1,929,177 | 19.7 ms | 26.3 ms | 26.3 ms | 0.1 K/s | 3.4 GB/s |

#### queue/mpmc_round_b1024

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 11 ns ±0 | 10.8 ns | 10.9 ns | 11.2 ns | 91.2 M/s | 91.2 M msg/s |
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 11.2 ns ±0.1 | 11.6 ns | 15 ns | 101.9 ns | 89.2 M/s | 89.2 M msg/s |

#### queue/mpmc_seg_round

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 27.7 ns ±0 | 27.6 ns | 32 ns | 39.8 ns | 36.1 M/s | 36.1 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 33.5 ns ±0.1 | 33.7 ns | 38.7 ns | 39.4 ns | 29.8 M/s | 29.8 M msg/s |

#### queue/mpmc_seg_xthread4

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 2 ms ±193,475 | 2 ms | 2.8 ms | 2.8 ms | 0.5 K/s | 33 M msg/s |
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 2.2 ms ±343,417 | 2.2 ms | 5 ms | 5 ms | 0.5 K/s | 29.6 M msg/s |

#### queue/mpmc_xthread4_b1024

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 644,585 ns ±52,628 | 644,585 ns | 888,945 ns | 888,945 ns | 1.6 K/s | 101.7 M msg/s |
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 5.3 ms ±858,368 | 5.3 ms | 7.5 ms | 7.5 ms | 0.2 K/s | 12.4 M msg/s |

#### queue/one_round

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio-one | hio_queue 0.1 · default · t0 · none | 1.5 ns ±0 | 1.6 ns | 1.6 ns | 1.8 ns | 656.4 M/s | 656.4 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 10.9 ns ±0 | 11.2 ns | 11.2 ns | 11.2 ns | 91.7 M/s | 91.7 M msg/s |

#### queue/spsc_round_b1024

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio-spsc | hio_queue 0.1 · default · t0 · none | 3.5 ns ±0.1 | 3.4 ns | 3.5 ns | 3.6 ns | 282.7 M/s | 282.7 M msg/s |
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 3.6 ns ±0 | 3.6 ns | 4 ns | 4.1 ns | 278.9 M/s | 278.9 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 11.1 ns ±0 | 11.1 ns | 11.4 ns | 11.4 ns | 89.9 M/s | 89.9 M msg/s |

#### queue/spsc_seg_round

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 3.2 ns ±0 | 3.3 ns | 3.5 ns | 3.6 ns | 310.4 M/s | 310.4 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 33.4 ns ±0.1 | 34 ns | 38.4 ns | 295.6 ns | 30 M/s | 30 M msg/s |

#### queue/spsc_seg_xthread

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 1.1 ms ±103,203 | 1.1 ms | 1.6 ms | 1.6 ms | 0.9 K/s | 57.9 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 1.9 ms ±180,379 | 1.9 ms | 2.3 ms | 2.3 ms | 0.5 K/s | 34.5 M msg/s |

#### queue/spsc_xthread_b1024

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 208,293 ns ±13,446 | 208,293 ns | 234,330 ns | 234,330 ns | 4.8 K/s | 314.6 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 646,619 ns ±52,218 | 646,619 ns | 756,395 ns | 756,395 ns | 1.5 K/s | 101.4 M msg/s |
| hio-spsc | hio_queue 0.1 · default · t0 · none | 2.6 ms ±90,752 | 2.6 ms | 3.3 ms | 3.3 ms | 0.4 K/s | 25.3 M msg/s |

#### req/http_body_64k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 100,149.2 ns ±4,051.9 | 1.1 ms | 1.2 ms | 1.2 ms | 10 K/s | 654.4 MB/s |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 116,994.4 ns ±6,633.7 | 1.1 ms | 1.5 ms | 1.5 ms | 8.5 K/s | 560.2 MB/s |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 153,814.8 ns ±11,288.3 | 912,820 ns | 1 ms | 1.2 ms | 6.5 K/s | 426.1 MB/s |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 176,664 ns ±8,463.6 | 1.1 ms | 1.1 ms | 1.1 ms | 5.7 K/s | 371 MB/s |

#### req/http_concurrent_16

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 8,622.1 ns ±685 | 132,779 ns | 161,178.2 ns | 165,708.6 ns | 116 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 11,834.9 ns ±1,224.6 | 126,118.9 ns | 192,615.6 ns | 199,452.8 ns | 84.5 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 11,918.1 ns ±1,112.7 | 138,464.1 ns | 192,533.5 ns | 420,862.6 ns | 83.9 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 26,088.2 ns ±935.3 | 156,508.1 ns | 224,620.9 ns | 236,721.8 ns | 38.3 K/s | - |

#### req/http_keepalive

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 35,006.8 ns ±1,189.5 | 1.1 ms | 1.1 ms | 1.1 ms | 28.6 K/s | - |
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 36,626 ns ±2,143.1 | 1.1 ms | 1.3 ms | 1.3 ms | 27.3 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 52,927.9 ns ±2,806 | 1 ms | 1.2 ms | 1.2 ms | 18.9 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 64,647.5 ns ±980.3 | 883,214 ns | 993,203 ns | 996,068 ns | 15.5 K/s | - |

#### req/https_keepalive

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 40,266.2 ns ±2,211.4 | 1.1 ms | 1.4 ms | 1.8 ms | 24.8 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 46,074.3 ns ±2,905.5 | 1.1 ms | 1.3 ms | 1.3 ms | 21.7 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 57,342.7 ns ±2,339.9 | 1.1 ms | 1.2 ms | 1.3 ms | 17.4 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 110,387 ns ±6,610.2 | 1.9 ms | 2.8 ms | 3.9 ms | 9.1 K/s | - |

#### signal/recv_one

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_signal 0.1 · bench-signal · t1 · io_uring | 1,475.8 ns ±4.6 | 2,044 ns | 2,084 ns | 5,822 ns | 677.6 K/s | - |
| tokio | tokio 1.54 · bench-signal · t1 · epoll | 3,583.6 ns ±10.1 | 5,040 ns | 16,731 ns | 20,829 ns | 279 K/s | - |

#### slab/dense_insert_remove

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 2.5 ns ±0 | 2.5 ns | 3.4 ns | 31.2 ns | 402.9 M/s | - |
| hio-dense | hio_slab 0.1 · default · t0 · none | 3.4 ns ±0 | 3.1 ns | 3.1 ns | 3.3 ns | 293.2 M/s | - |

#### slab/dense_lookup_hot

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-dense | hio_slab 0.1 · default · t0 · none | 1.1 ns ±0 | 1.1 ns | 1.1 ns | 1.1 ns | 914.2 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 1.1 ns ±0 | 1.1 ns | 1.4 ns | 1.5 ns | 912.1 M/s | - |

#### slab/gen_insert_remove

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 2.5 ns ±0 | 2.5 ns | 2.8 ns | 23.1 ns | 407.1 M/s | - |
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 2.9 ns ±0 | 2.5 ns | 2.5 ns | 3.3 ns | 339.9 M/s | - |
| hio-gen | hio_slab 0.1 · default · t0 · none | 5.9 ns ±0.1 | 5.8 ns | 6.5 ns | 60.9 ns | 169.8 M/s | - |

#### slab/gen_lookup_hot

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 1 ns ±0 | 1 ns | 1 ns | 1.1 ns | 964.5 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 1.1 ns ±0 | 1.1 ns | 1.1 ns | 1.6 ns | 898.7 M/s | - |
| hio-gen | hio_slab 0.1 · default · t0 · none | 1.4 ns ±0 | 1.4 ns | 1.4 ns | 1.5 ns | 739 M/s | - |

#### slab/insert_remove

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 2.5 ns ±0 | 2.5 ns | 3.9 ns | 31.6 ns | 401.6 M/s | - |
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 2.9 ns ±0 | 2.5 ns | 3.5 ns | 3.6 ns | 339.4 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 8.2 ns ±0.3 | 7.9 ns | 11.4 ns | 101.5 ns | 122.4 M/s | - |

#### slab/lookup_hot

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 1 ns ±0 | 1 ns | 1.4 ns | 12.8 ns | 964 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 1.2 ns ±0 | 1.2 ns | 1.3 ns | 1.4 ns | 836.1 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 2 ns ±0 | 2.1 ns | 2.1 ns | 16.5 ns | 506.6 M/s | - |

#### spawn/blocking_batch64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · io_uring | 97,194.6 ns ±2,522.9 | 1,534.5 ns | 3,825.7 ns | 4,123.5 ns | 10.3 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 507,787.1 ns ±23,849.6 | 5,925.2 ns | 8,711.8 ns | 10,655.9 ns | 2 K/s | - |

#### spawn/blocking_round

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · io_uring | 21,113 ns ±438.2 | 24,165 ns | 60,914 ns | 61,466 ns | 47.4 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 26,168.1 ns ±914.8 | 30,307 ns | 74,830 ns | 256,724 ns | 38.2 K/s | - |

#### spawn/done

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 73.8 ns ±0.7 | 83 ns | 125.2 ns | 173.9 ns | 13.6 M/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 165.1 ns ±0.1 | 170.3 ns | 176.1 ns | 177.6 ns | 6.1 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 222.1 ns ±1.5 | 416.8 ns | 1,030 ns | 1,713.2 ns | 4.5 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 257.2 ns ±1.3 | 255.5 ns | 328.3 ns | 448.5 ns | 3.9 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 419.2 ns ±1.5 | 745 ns | 3,603.7 ns | 5,884.3 ns | 2.4 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 26,508.1 ns ±708.5 | 26,029 ns | 53,491 ns | 58,260 ns | 37.7 K/s | - |

#### spawn/many_batch

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 4,124.7 ns ±5 | 64.3 ns | 155 ns | 155.3 ns | 242.4 K/s | - |
| hio | hio 0.1 · default · t1 · hio_exec | 4,931.1 ns ±29.4 | 77.8 ns | 166.3 ns | 242.3 ns | 202.8 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 5,644.5 ns ±3.1 | 87.8 ns | 110 ns | 110.1 ns | 177.2 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 14,050.8 ns ±28.2 | 222.3 ns | 467.5 ns | 469.2 ns | 71.2 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 37,504.2 ns ±212.5 | 560.1 ns | 1,498.9 ns | 1,636.8 ns | 26.7 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 85,874.7 ns ±2,573.1 | 1,404.5 ns | 3,611.5 ns | 4,820 ns | 11.6 K/s | - |

#### spawn/remote_wake

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-mesh | hio-mesh · t1 · none | 17,697.1 ns ±1,327.8 | 18,535 ns | 33,623 ns | 43,432 ns | 56.5 K/s | - |

#### spawn/yield_rt

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 22.3 ns ±0.4 | 23.8 ns | 24.2 ns | 27.2 ns | 44.9 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 33 ns ±0 | 44.9 ns | 57.2 ns | 127.7 ns | 30.3 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 63 ns ±0.3 | 122.1 ns | 232.3 ns | 480.9 ns | 15.9 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 113.5 ns ±0.4 | 119.1 ns | 121.3 ns | 765.9 ns | 8.8 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 358.3 ns ±3.2 | 1,015.3 ns | 5,564 ns | 7,310.7 ns | 2.8 M/s | - |

#### sync/gate_round

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 0.6 ns ±0 | 0.8 ns | 0.8 ns | 1.2 ns | 1,648.6 M/s | - |

#### sync/mpsc_pair

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 18.2 ns ±0.3 | 34.4 ns | 146.9 ns | 239 ns | 54.9 M/s | 54.9 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 73.9 ns ±0.5 | 185.4 ns | 858.1 ns | 867.4 ns | 13.5 M/s | 13.5 M msg/s |

#### sync/mutex_lock

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 5.4 ns ±0.1 | 5.9 ns | 20.8 ns | 53.3 ns | 186.8 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 37.9 ns ±0.1 | 78 ns | 273.1 ns | 757 ns | 26.4 M/s | - |

#### sync/notify_pingpong

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 74.7 ns ±0.9 | 97.3 ns | 514.5 ns | 631.2 ns | 13.4 M/s | 13.4 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 191.7 ns ±1.6 | 397.5 ns | 1,342.5 ns | 2,605 ns | 5.2 M/s | 5.2 M msg/s |

#### sync/oneshot_rt

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 58.1 ns ±0.7 | 87.9 ns | 246.1 ns | 641.8 ns | 17.2 M/s | 17.2 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 65 ns ±0.4 | 128.4 ns | 176.6 ns | 289.3 ns | 15.4 M/s | 15.4 M msg/s |

#### sync/rwlock_read

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 5.5 ns ±0 | 6.5 ns | 6.8 ns | 19.8 ns | 180.7 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 35.6 ns ±0.4 | 70.8 ns | 369.3 ns | 436 ns | 28.1 M/s | - |

#### sync/rwlock_write

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 4.9 ns ±0 | 5.9 ns | 18.9 ns | 60.1 ns | 202.9 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 35.8 ns ±0.2 | 73.7 ns | 151.8 ns | 221.5 ns | 28 M/s | - |

#### sync/sem_round

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 7.8 ns ±0.3 | 8.7 ns | 16.5 ns | 34.3 ns | 128.9 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 40.7 ns ±0 | 81 ns | 161.1 ns | 498.9 ns | 24.6 M/s | - |

#### timer/arm_cancel

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 26.3 ns ±0.2 | 28.3 ns | 29.8 ns | 77.3 ns | 38 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 112.5 ns ±2 | 114.7 ns | 151.4 ns | 168.1 ns | 8.9 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 158 ns ±2 | 578.3 ns | 4,720.3 ns | 6,386.3 ns | 6.3 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 326.8 ns ±1.3 | 678.5 ns | 3,664.5 ns | 7,739.8 ns | 3.1 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 351.4 ns ±21.4 | 304.3 ns | 477.3 ns | 2,541.7 ns | 2.8 M/s | - |

#### timer/fire_batch

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| compio | compio 0.19 · bench-compio · t1 · io_uring | 65,634.2 ns ±827.8 | 1,001.7 ns | 1,132.5 ns | 1,142.9 ns | 15.2 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 76,820.6 ns ±599.6 | 2,378.4 ns | 3,779.3 ns | 5,163.2 ns | 13 K/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 1.1 ms ±13,009.4 | 16,595.4 ns | 32,480.5 ns | 33,101.6 ns | 0.9 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 1.2 ms ±15,931 | 18,160.3 ns | 20,657.2 ns | 20,736.4 ns | 0.8 K/s | - |

#### timer/fire_batch_virtual

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 94,095.5 ns ±2,405.6 | 90.9 ns | 127.7 ns | 136.6 ns | 10.6 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 696,041.5 ns ±2,870.4 | 705.9 ns | 962 ns | 1,001.8 ns | 1.4 K/s | - |

#### timer/timeout_ready

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| compio | compio 0.19 · bench-compio · t1 · io_uring | 5.2 ns ±0 | 5.4 ns | 8.5 ns | 42.9 ns | 193.9 M/s | - |
| hio | hio 0.1 · default · t1 · hio_exec | 10.1 ns ±0.1 | 11.5 ns | 12.2 ns | 35.2 ns | 98.7 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 43.2 ns ±0.1 | 100.6 ns | 315.2 ns | 650.4 ns | 23.1 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 48.4 ns ±0.3 | 117.8 ns | 192.2 ns | 561.6 ns | 20.7 M/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 58.5 ns ±0 | 60.1 ns | 60.7 ns | 81.3 ns | 17.1 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 90.7 ns ±0.1 | 136.1 ns | 288.9 ns | 783.2 ns | 11 M/s | - |

#### tls/echo_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 44,200.6 ns ±2,315.3 | 37,430 ns | 66,345 ns | 71,315 ns | 22.6 K/s | - |
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 50,293.2 ns ±2,189.8 | 42,990 ns | 71,865 ns | 82,115 ns | 19.9 K/s | - |

#### tls/handshake_full

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 517,639.5 ns ±20,995.8 | 624,025 ns | 795,770 ns | 942,386 ns | 1.9 K/s | - |
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 528,252.4 ns ±7,828.6 | 570,777 ns | 711,712 ns | 718,594 ns | 1.9 K/s | - |

#### tls/handshake_resume

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 529,629.6 ns ±19,761.7 | 582,678 ns | 644,646 ns | 650,687 ns | 1.9 K/s | - |
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 543,826 ns ±27,117.3 | 628,313 ns | 795,990 ns | 810,648 ns | 1.8 K/s | - |

#### tls/pipe_64k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 128 / blk 4 | 16.2 ms ±1,272,268 | 16.2 ms | 225.5 ms | 225.5 ms | 0.1 K/s | 1 GB/s |
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 221.3 ms ±195,709,637 | 221.3 ms | 430 ms | 430 ms | 0 K/s | 75.8 MB/s |

### c3 (linux/x86_64, 8 wątków)

Odcisk `6bb0a9a510efe1e5`

#### buf/alloc_free_1m

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 31.6 ns ±0.8 | 31.6 ns | 44.1 ns | 46 ns | 31.7 M/s | - |
| vec | std · std · t0 · none | 36.3 ns ±0.4 | 32.2 ns | 47.6 ns | 64 ns | 27.5 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 38.9 ns ±1.2 | 32.4 ns | 45.1 ns | 63.2 ns | 25.7 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 58.9 ns ±2 | 53.1 ns | 57.8 ns | 70.7 ns | 17 M/s | - |

#### buf/alloc_free_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 39.1 ns ±0.4 | 36.6 ns | 54.7 ns | 61.3 ns | 25.6 M/s | - |
| vec | std · std · t0 · none | 40.4 ns ±1 | 44.5 ns | 71.7 ns | 81 ns | 24.7 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 41.6 ns ±0.5 | 38.5 ns | 66.9 ns | 67.3 ns | 24.1 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 68.4 ns ±4 | 77.5 ns | 80.9 ns | 93.5 ns | 14.6 M/s | - |

#### buf/alloc_free_64b

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 9 ns ±0.2 | 8.5 ns | 9.4 ns | 11.2 ns | 111.1 M/s | - |
| vec | std · std · t0 · none | 9.1 ns ±0.1 | 8.8 ns | 10.8 ns | 11.1 ns | 109.6 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 12.1 ns ±0.2 | 11.7 ns | 15.7 ns | 15.9 ns | 82.6 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 116.8 ns ±1.8 | 129 ns | 155.9 ns | 211.6 ns | 8.6 M/s | - |

#### buf/alloc_free_64k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 32.2 ns ±0.8 | 40.4 ns | 50.4 ns | 51.1 ns | 31 M/s | - |
| vec | std · std · t0 · none | 36.9 ns ±1.4 | 31.1 ns | 31.5 ns | 40.4 ns | 27.1 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 39.4 ns ±0.4 | 33.1 ns | 54.3 ns | 71.7 ns | 25.4 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 59 ns ±1.6 | 71.9 ns | 73.7 ns | 80.8 ns | 17 M/s | - |

#### buf/clone_handle

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 5.4 ns ±0 | 5.5 ns | 5.6 ns | 6.2 ns | 184.1 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 23.7 ns ±0.1 | 20.7 ns | 21 ns | 26.3 ns | 42.1 M/s | - |
| vec | std · std · t0 · none | 95 ns ±2 | 88.4 ns | 89.3 ns | 113.8 ns | 10.5 M/s | 43.1 GB/s |

#### buf/fill

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| bytes | bytes 1.12 · bench-bytes · t0 · none | 46.6 ns ±1.2 | 54.6 ns | 72 ns | 82 ns | 21.5 M/s | 87.9 GB/s |
| vec | std · std · t0 · none | 48.5 ns ±0.6 | 46.8 ns | 53.4 ns | 876.4 ns | 20.6 M/s | 84.4 GB/s |
| hio-local | hio_buf 0.1 · default · t0 · none | 50.7 ns ±0.7 | 48.1 ns | 684.3 ns | 1,301.4 ns | 19.7 M/s | 80.7 GB/s |

#### buf/pool_1m

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 2.4 ns ±0.1 | 3 ns | 4.5 ns | 5.7 ns | 423.2 M/s | - |

#### buf/pool_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 32.8 ns ±0.2 | 32.6 ns | 39.7 ns | 451.1 ns | 30.5 M/s | - |

#### buf/pool_64b

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 31.6 ns ±0.3 | 32.3 ns | 458.4 ns | 569.2 ns | 31.7 M/s | - |

#### buf/pool_64k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 33.2 ns ±0.1 | 38.5 ns | 42 ns | 43.3 ns | 30.1 M/s | - |

#### buf/split_view

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 5.3 ns ±0 | 5.2 ns | 6.3 ns | 38 ns | 189.2 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 23.1 ns ±0.1 | 22.5 ns | 26 ns | 31.4 ns | 43.3 M/s | - |

#### chan/async_spsc_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 25 ns ±0.3 | 55.5 ns | 291.8 ns | 328.4 ns | 40.1 M/s | 40.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 30.9 ns ±0.9 | 66.8 ns | 115.1 ns | 483.3 ns | 32.4 M/s | 32.4 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 31.9 ns ±0.8 | 156.6 ns | 591.8 ns | 720.7 ns | 31.3 M/s | 31.3 M msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 42.3 ns ±0.4 | 100.6 ns | 718.5 ns | 725.5 ns | 23.7 M/s | 23.7 M msg/s |
| async-channel | async-channel 2.5 · bench-chan · t1 · none | 86.7 ns ±0.2 | 262.2 ns | 1,702.4 ns | 2,776.1 ns | 11.5 M/s | 11.5 M msg/s |

#### chan/mpmc16_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 178.1 ns ±9.5 | 16,638.4 ns | 160,733.9 ns | 173,930.3 ns | 5.6 M/s | 5.6 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 210.3 ns ±10.2 | 17,577.1 ns | 56,436.9 ns | 58,753 ns | 4.8 M/s | 4.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 211.8 ns ±21.5 | 18,053.6 ns | 34,768.4 ns | 62,861.9 ns | 4.7 M/s | 4.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 230.3 ns ±7.5 | 21,969.6 ns | 151,015.1 ns | 162,270.4 ns | 4.3 M/s | 4.3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 420.2 ns ±29.8 | 21,547.5 ns | 59,851.9 ns | 72,869.3 ns | 2.4 M/s | 2.4 M msg/s |

#### chan/mpmc16_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 30.1 ns ±2 | 6,095.4 ns | 78,022.9 ns | 79,001.3 ns | 33.3 M/s | 33.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 45.5 ns ±2 | 19,077.9 ns | 50,136.9 ns | 83,480.3 ns | 22 M/s | 22 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 54.2 ns ±3.7 | 26,520.6 ns | 112,634.4 ns | 161,522.8 ns | 18.5 M/s | 18.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 62 ns ±4.7 | 30,648.9 ns | 160,139.6 ns | 190,472.3 ns | 16.1 M/s | 16.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 427.5 ns ±20 | 26,355.2 ns | 65,298.3 ns | 86,297.9 ns | 2.3 M/s | 2.3 M msg/s |

#### chan/mpmc2_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 71.2 ns ±7 | 3,575.3 ns | 27,237.8 ns | 60,941.9 ns | 14.1 M/s | 14.1 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 101.9 ns ±8.3 | 5,404 ns | 12,270.8 ns | 13,286.6 ns | 9.8 M/s | 9.8 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 130.4 ns ±17.3 | 5,536.5 ns | 13,557.8 ns | 14,578.4 ns | 7.7 M/s | 7.7 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 206.5 ns ±17.2 | 21,923.3 ns | 304,606.5 ns | 306,795.5 ns | 4.8 M/s | 4.8 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 287.3 ns ±27.1 | 11,957.3 ns | 67,242.8 ns | 71,675.8 ns | 3.5 M/s | 3.5 M msg/s |

#### chan/mpmc2_unbounded

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 21.5 ns ±2 | 1,459.2 ns | 27,300.8 ns | 37,900.3 ns | 46.5 M/s | 46.5 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 49.4 ns ±17.3 | 2,777.7 ns | 11,761.4 ns | 12,152.6 ns | 20.3 M/s | 20.3 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 60 ns ±11 | 4,015.6 ns | 13,975.3 ns | 37,018.9 ns | 16.7 M/s | 16.7 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 66.9 ns ±10.2 | 4,425.4 ns | 64,887 ns | 138,145.4 ns | 14.9 M/s | 14.9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 191.7 ns ±18.3 | 9,701.3 ns | 31,396.7 ns | 37,416.3 ns | 5.2 M/s | 5.2 M msg/s |

#### chan/mpmc4_b100

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 119.9 ns ±7.3 | 8,957.9 ns | 20,429.1 ns | 22,630.8 ns | 8.3 M/s | 8.3 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 192.9 ns ±8.3 | 16,200.3 ns | 52,409.8 ns | 70,904.5 ns | 5.2 M/s | 5.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 202.5 ns ±10.6 | 27,894.5 ns | 137,383 ns | 206,706.8 ns | 4.9 M/s | 4.9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 237.9 ns ±7.6 | 19,473.8 ns | 370,213.5 ns | 440,629.3 ns | 4.2 M/s | 4.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 384.3 ns ±44.3 | 10,532 ns | 22,136.3 ns | 23,598.8 ns | 2.6 M/s | 2.6 M msg/s |

#### chan/mpmc4_unbounded

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 21.7 ns ±1.4 | 2,363.7 ns | 32,048.3 ns | 58,897.7 ns | 46.2 M/s | 46.2 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 40.2 ns ±5.5 | 3,036 ns | 7,036.8 ns | 25,938.6 ns | 24.9 M/s | 24.9 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 56.7 ns ±7.4 | 6,413.2 ns | 37,813.4 ns | 43,018.8 ns | 17.6 M/s | 17.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 58.2 ns ±1.6 | 6,473.3 ns | 39,472.8 ns | 39,973.7 ns | 17.2 M/s | 17.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 315.5 ns ±26.6 | 16,728.8 ns | 124,832.2 ns | 179,095.8 ns | 3.2 M/s | 3.2 M msg/s |

#### chan/mpmc8_b100

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 182 ns ±15.5 | 20,133.9 ns | 117,498.4 ns | 144,810.6 ns | 5.5 M/s | 5.5 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 184.5 ns ±37.8 | 19,535 ns | 62,388.5 ns | 140,488.8 ns | 5.4 M/s | 5.4 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 189.6 ns ±10.2 | 16,406.8 ns | 289,063.8 ns | 303,119.9 ns | 5.3 M/s | 5.3 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 235.6 ns ±11.2 | 18,083.6 ns | 46,626.8 ns | 62,731.6 ns | 4.2 M/s | 4.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 305.2 ns ±26.1 | 22,967.8 ns | 123,770.1 ns | 131,848.9 ns | 3.3 M/s | 3.3 M msg/s |

#### chan/mpmc8_unbounded

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 24.9 ns ±1.5 | 8,567.7 ns | 84,541.2 ns | 112,160.3 ns | 40.2 M/s | 40.2 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 43.2 ns ±3.8 | 5,659.3 ns | 9,672.6 ns | 10,889.8 ns | 23.2 M/s | 23.2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 50.4 ns ±4.4 | 20,650.3 ns | 201,163.4 ns | 205,941.1 ns | 19.8 M/s | 19.8 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 52.7 ns ±1.8 | 7,721.9 ns | 29,797.3 ns | 60,037.3 ns | 19 M/s | 19 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 355.8 ns ±21 | 26,371.5 ns | 112,779.8 ns | 162,938 ns | 2.8 M/s | 2.8 M msg/s |

#### chan/mpsc16_b100

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 139.9 ns ±24 | 6,730.7 ns | 38,162.8 ns | 70,000.2 ns | 7.2 M/s | 7.2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 171.5 ns ±24.9 | 6,210.3 ns | 18,473.1 ns | 37,072 ns | 5.8 M/s | 5.8 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 189.6 ns ±35.2 | 9,934.1 ns | 41,177.8 ns | 68,246.9 ns | 5.3 M/s | 5.3 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 295 ns ±22.1 | 4,638.6 ns | 60,022.9 ns | 77,665.7 ns | 3.4 M/s | 3.4 M msg/s |
| std | std · std · t0 · none | 1,999.4 ns ±142.1 | 7,544.6 ns | 44,043.7 ns | 78,560.4 ns | 500.1 K/s | 500.1 K msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 4,175.1 ns ±357.8 | 6,223.4 ns | 28,459.8 ns | 55,719.9 ns | 239.5 K/s | 239.5 K msg/s |

#### chan/mpsc16_unbounded

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 24.8 ns ±0.7 | 4,121.8 ns | 40,000.3 ns | 51,226.5 ns | 40.3 M/s | 40.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 24.9 ns ±2.6 | 3,786.4 ns | 9,707.4 ns | 27,055.6 ns | 40.2 M/s | 40.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 27.2 ns ±1 | 4,332.8 ns | 24,418.5 ns | 41,656.5 ns | 36.8 M/s | 36.8 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 65.6 ns ±1.1 | 6,480.8 ns | 56,847.6 ns | 311,520.5 ns | 15.2 M/s | 15.2 M msg/s |
| std | std · std · t0 · none | 115.7 ns ±3.1 | 7,046.9 ns | 16,009.8 ns | 19,282.7 ns | 8.6 M/s | 8.6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 150.3 ns ±7.8 | 10,426.3 ns | 55,435.6 ns | 63,432.3 ns | 6.7 M/s | 6.7 M msg/s |

#### chan/mpsc1_b100

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 41.8 ns ±8.6 | 1,561.7 ns | 3,887.3 ns | 3,995.8 ns | 23.9 M/s | 23.9 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 84.8 ns ±38.1 | 4,027.4 ns | 9,852.4 ns | 29,892.3 ns | 11.8 M/s | 11.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 180.6 ns ±11.2 | 5,832.3 ns | 15,465.3 ns | 18,016.8 ns | 5.5 M/s | 5.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 205.7 ns ±15.4 | 8,349.4 ns | 19,614.4 ns | 44,424.6 ns | 4.9 M/s | 4.9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 218.5 ns ±19.9 | 9,197 ns | 26,278.8 ns | 26,290.6 ns | 4.6 M/s | 4.6 M msg/s |
| std | std · std · t0 · none | 224.8 ns ±20.4 | 9,271.2 ns | 27,513.2 ns | 41,218.6 ns | 4.4 M/s | 4.4 M msg/s |

#### chan/mpsc1_unbounded

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 19.1 ns ±0.6 | 669.9 ns | 22,047.4 ns | 22,695 ns | 52.3 M/s | 52.3 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 30 ns ±5 | 1,508.7 ns | 11,039.6 ns | 22,450.3 ns | 33.3 M/s | 33.3 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 38.3 ns ±12.4 | 1,339.2 ns | 3,563.7 ns | 4,638.2 ns | 26.1 M/s | 26.1 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 39 ns ±12.2 | 2,064.6 ns | 5,387 ns | 7,789.1 ns | 25.6 M/s | 25.6 M msg/s |
| std | std · std · t0 · none | 51.4 ns ±5.9 | 1,531.4 ns | 5,000.8 ns | 10,496.5 ns | 19.5 M/s | 19.5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 85.3 ns ±6.1 | 3,882.3 ns | 13,601.9 ns | 35,129.4 ns | 11.7 M/s | 11.7 M msg/s |

#### chan/mpsc2_b100

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 72.7 ns ±5.2 | 2,782.3 ns | 9,181.3 ns | 12,704.4 ns | 13.8 M/s | 13.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 92.7 ns ±34.8 | 4,151.7 ns | 11,627.6 ns | 20,204.5 ns | 10.8 M/s | 10.8 M msg/s |
| std | std · std · t0 · none | 123.3 ns ±20.7 | 4,876.5 ns | 19,307 ns | 60,613.9 ns | 8.1 M/s | 8.1 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 205.9 ns ±9.3 | 11,827 ns | 40,237 ns | 42,165.8 ns | 4.9 M/s | 4.9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 214.5 ns ±15.8 | 8,343 ns | 31,468.5 ns | 32,122.3 ns | 4.7 M/s | 4.7 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 234.2 ns ±9 | 9,710.8 ns | 130,623 ns | 160,598.5 ns | 4.3 M/s | 4.3 M msg/s |

#### chan/mpsc2_unbounded

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 26.5 ns ±1.7 | 1,001.3 ns | 31,695.2 ns | 31,746.2 ns | 37.8 M/s | 37.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 30.3 ns ±4.3 | 1,263.9 ns | 3,840.9 ns | 4,323.1 ns | 33 M/s | 33 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 40.6 ns ±4.3 | 1,535.3 ns | 5,533.2 ns | 6,039.6 ns | 24.7 M/s | 24.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 84.3 ns ±8.2 | 4,783.9 ns | 19,237.4 ns | 74,844.2 ns | 11.9 M/s | 11.9 M msg/s |
| std | std · std · t0 · none | 87.4 ns ±23.2 | 3,499.8 ns | 18,051.8 ns | 18,203 ns | 11.4 M/s | 11.4 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 98.5 ns ±8.7 | 4,059.5 ns | 22,806.4 ns | 33,354 ns | 10.2 M/s | 10.2 M msg/s |

#### chan/mpsc4_b100

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 132 ns ±21.5 | 6,066.3 ns | 17,711.6 ns | 24,953.9 ns | 7.6 M/s | 7.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 156.1 ns ±21.2 | 14,545 ns | 67,119.5 ns | 72,409.5 ns | 6.4 M/s | 6.4 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 167.7 ns ±5.8 | 13,382.5 ns | 63,085 ns | 182,476.8 ns | 6 M/s | 6 M msg/s |
| std | std · std · t0 · none | 185.5 ns ±8.7 | 30,056 ns | 196,012 ns | 254,205 ns | 5.4 M/s | 5.4 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 257.4 ns ±20 | 10,842.5 ns | 76,559.8 ns | 97,368.5 ns | 3.9 M/s | 3.9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 450.2 ns ±30.2 | 11,671.8 ns | 77,682 ns | 138,247 ns | 2.2 M/s | 2.2 M msg/s |

#### chan/mpsc4_unbounded

| Implementacja | Metadane | Czas jedn. operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 20.2 ns ±1.4 | 1,345.2 ns | 12,388.9 ns | 13,589.9 ns | 49.5 M/s | 49.5 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 23.2 ns ±0.7 | 1,203.6 ns | 28,066 ns | 32,632 ns | 43.2 M/s | 43.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 40.7 ns ±1.7 | 1,368.8 ns | 5,374.6 ns | 7,109.1 ns | 24.6 M/s | 24.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 83.8 ns ±3.1 | 4,148.5 ns | 21,454.1 ns | 58,240 ns | 11.9 M/s | 11.9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 140.8 ns ±10.7 | 6,440.8 ns | 29,377.3 ns | 32,737.3 ns | 7.1 M/s | 7.1 M msg/s |
| std | std · std · t0 · none | 151.7 ns ±2.8 | 8,210.3 ns | 22,179 ns | 55,155 ns | 6.6 M/s | 6.6 M msg/s |

#### chan/mpsc8_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 173.9 ns ±15.1 | 7,715.6 ns | 76,435.9 ns | 90,708.5 ns | 5.7 M/s | 5.7 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 178.6 ns ±15.9 | 8,484.6 ns | 26,920.1 ns | 32,680.7 ns | 5.6 M/s | 5.6 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 220.3 ns ±6.8 | 13,344.8 ns | 83,966.1 ns | 102,878.9 ns | 4.5 M/s | 4.5 M msg/s |
| std | std · std · t0 · none | 242.3 ns ±22.8 | 13,635.5 ns | 97,607.6 ns | 106,285.1 ns | 4.1 M/s | 4.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 319.2 ns ±11.3 | 7,780.8 ns | 54,809.4 ns | 162,514.6 ns | 3.1 M/s | 3.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 1,295.6 ns ±57.8 | 8,451.9 ns | 25,478.8 ns | 26,068.4 ns | 771.9 K/s | 771.8 K msg/s |

#### chan/mpsc8_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 22.7 ns ±0.8 | 1,876.5 ns | 6,405.9 ns | 7,624.2 ns | 44.1 M/s | 44.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 23.1 ns ±0.9 | 1,895.3 ns | 30,841.1 ns | 32,449.4 ns | 43.3 M/s | 43.3 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 39.1 ns ±6.2 | 2,766.8 ns | 6,197.8 ns | 7,379.5 ns | 25.6 M/s | 25.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 71.1 ns ±4.2 | 11,486.4 ns | 92,262.8 ns | 92,845.1 ns | 14.1 M/s | 14.1 M msg/s |
| std | std · std · t0 · none | 121 ns ±8.6 | 9,615.5 ns | 36,600.5 ns | 37,344.5 ns | 8.3 M/s | 8.3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 185.8 ns ±8.6 | 12,330.5 ns | 65,161 ns | 70,291.9 ns | 5.4 M/s | 5.4 M msg/s |

#### chan/multiplex4

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 16.7 ns ±1.1 | 767.4 ns | 2,262.2 ns | 2,461.1 ns | 59.9 M/s | 59.9 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 26.4 ns ±1.9 | 1,683.1 ns | 7,809.8 ns | 9,270.8 ns | 37.9 M/s | 37.9 M msg/s |

#### chan/oneshot_rt

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 229.7 ns ±2.2 | 406.8 ns | 1,106 ns | 4,161.6 ns | 4.4 M/s | 4.4 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 235.4 ns ±3.9 | 460.8 ns | 3,151.6 ns | 4,997.2 ns | 4.2 M/s | 4.2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 256.3 ns ±4.7 | 481 ns | 4,010 ns | 4,027.5 ns | 3.9 M/s | 3.9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 304.6 ns ±4.9 | 536 ns | 748.8 ns | 2,364.5 ns | 3.3 M/s | 3.3 M msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 418.5 ns ±7.5 | 724.7 ns | 844.7 ns | 4,478.3 ns | 2.4 M/s | 2.4 M msg/s |

#### chan/rt_mpmc4_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 32.9 ns ±0.7 | 124.1 ns | 131.3 ns | 545.3 ns | 30.4 M/s | 30.4 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 39.2 ns ±0.1 | 245.5 ns | 417 ns | 537.3 ns | 25.5 M/s | 25.5 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 93.2 ns ±0.6 | 437 ns | 1,660.5 ns | 1,904.8 ns | 10.7 M/s | 10.7 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none · tokio mpsc receiver is not cloneable | N/d | - | - | - | - | - |

#### chan/rt_mpsc4_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 29.2 ns ±0.5 | 111.8 ns | 134.9 ns | 485 ns | 34.2 M/s | 34.2 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 31.6 ns ±0.7 | 87 ns | 97.4 ns | 394.8 ns | 31.6 M/s | 31.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 34.9 ns ±0.5 | 156.7 ns | 491.3 ns | 716.6 ns | 28.7 M/s | 28.7 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 79.8 ns ±1.1 | 288.9 ns | 1,421.8 ns | 2,310.2 ns | 12.5 M/s | 12.5 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 88.9 ns ±0.6 | 264.7 ns | 1,402.6 ns | 1,966.9 ns | 11.3 M/s | 11.3 M msg/s |

#### chan/rt_multiplex4

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 35.1 ns ±0.5 | 131.7 ns | 289.5 ns | 413.6 ns | 28.5 M/s | 28.5 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 46 ns ±0.5 | 154.3 ns | 819.5 ns | 1,078.1 ns | 21.7 M/s | 21.7 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 86 ns ±1 | 270.5 ns | 1,365 ns | 1,582.2 ns | 11.6 M/s | 11.6 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 101 ns ±0.7 | 563.6 ns | 2,682.4 ns | 3,009.4 ns | 9.9 M/s | 9.9 M msg/s |

#### chan/rt_oneshot

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 166.4 ns ±4.6 | 171.7 ns | 247.6 ns | 300.6 ns | 6 M/s | 6 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 232.5 ns ±1.7 | 412.8 ns | 2,717.2 ns | 3,636.8 ns | 4.3 M/s | 4.3 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 312.1 ns ±4.3 | 541 ns | 713.8 ns | 2,900.5 ns | 3.2 M/s | 3.2 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 656.8 ns ±5.5 | 1,122 ns | 1,678 ns | 7,639.5 ns | 1.5 M/s | 1.5 M msg/s |

#### chan/rt_select4_rr

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 46.1 ns ±0.7 | 155.3 ns | 340.1 ns | 640.2 ns | 21.7 M/s | 21.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 77.4 ns ±1.4 | 367.3 ns | 579.4 ns | 1,072 ns | 12.9 M/s | 12.9 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 86.5 ns ±1 | 272.2 ns | 1,227.3 ns | 1,647.3 ns | 11.6 M/s | 11.6 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 101.1 ns ±0.9 | 564.8 ns | 2,204.1 ns | 3,639.4 ns | 9.9 M/s | 9.9 M msg/s |

#### chan/rt_spsc_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 25 ns ±0.5 | 55 ns | 447.4 ns | 480.1 ns | 40.1 M/s | 40.1 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 31.7 ns ±1.2 | 68.3 ns | 192.3 ns | 360.6 ns | 31.6 M/s | 31.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 32.1 ns ±0.7 | 124 ns | 433.3 ns | 434.2 ns | 31.2 M/s | 31.2 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 81.5 ns ±2.9 | 172.6 ns | 183.4 ns | 921.7 ns | 12.3 M/s | 12.3 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 86.9 ns ±0.3 | 219.6 ns | 1,598.8 ns | 1,836 ns | 11.5 M/s | 11.5 M msg/s |

#### chan/select4_bias

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 66.2 ns ±3 | 2,848.4 ns | 8,009.9 ns | 8,246.6 ns | 15.1 M/s | 15.1 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 98.9 ns ±5.7 | 6,708.6 ns | 99,403.5 ns | 112,503 ns | 10.1 M/s | 10.1 M msg/s |

#### chan/select4_rand

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 86.1 ns ±13.4 | 3,233.6 ns | 9,756.4 ns | 15,212.4 ns | 11.6 M/s | 11.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 129.2 ns ±7.3 | 4,658.8 ns | 14,451.9 ns | 14,666 ns | 7.7 M/s | 7.7 M msg/s |

#### chan/select4_rr

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 128.3 ns ±24.5 | 4,919.1 ns | 15,799.4 ns | 17,447.5 ns | 7.8 M/s | 7.8 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 192.2 ns ±10.7 | 9,557.8 ns | 36,763.5 ns | 37,597.5 ns | 5.2 M/s | 5.2 M msg/s |

#### chan/spsc_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 26 ns ±2.4 | 995.9 ns | 2,683.5 ns | 17,169.9 ns | 38.5 M/s | 38.5 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 34.4 ns ±2.7 | 1,588 ns | 6,879.1 ns | 10,697.9 ns | 29 M/s | 29 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 39.6 ns ±8.5 | 1,424.9 ns | 3,690.3 ns | 5,109.5 ns | 25.3 M/s | 25.3 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 164 ns ±8.6 | 4,876.1 ns | 15,026.6 ns | 17,956.3 ns | 6.1 M/s | 6.1 M msg/s |
| std | std · std · t0 · none | 221 ns ±18.6 | 6,502 ns | 16,226.2 ns | 17,550.8 ns | 4.5 M/s | 4.5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 234.6 ns ±14.3 | 5,620.4 ns | 13,519 ns | 16,220.2 ns | 4.3 M/s | 4.3 M msg/s |

#### chan/spsc_one

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 177.5 ns ±5.5 | 13,381.7 ns | 49,430.2 ns | 52,771.3 ns | 5.6 M/s | 5.6 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 267.6 ns ±7.7 | 27,849.3 ns | 67,082 ns | 103,723 ns | 3.7 M/s | 3.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 408 ns ±13.1 | 21,086 ns | 202,580 ns | 235,705 ns | 2.5 M/s | 2.5 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 447.5 ns ±13.1 | 13,805.7 ns | 41,601 ns | 45,694.7 ns | 2.2 M/s | 2.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 7,452.8 ns ±459 | 46,017 ns | 94,656 ns | 145,942 ns | 134.2 K/s | 134.2 K msg/s |
| std | std · std · t0 · none | 23,803.5 ns ±868.7 | 36,487 ns | 88,765 ns | 98,023 ns | 42 K/s | 42 K msg/s |

#### chan/spsc_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 17.1 ns ±1.2 | 898.5 ns | 27,758.9 ns | 31,380.7 ns | 58.4 M/s | 58.4 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 19.3 ns ±1.3 | 795.2 ns | 23,277.5 ns | 23,282.1 ns | 51.9 M/s | 51.9 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 28.2 ns ±7.5 | 1,183.3 ns | 2,874.8 ns | 4,155.2 ns | 35.5 M/s | 35.5 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 48.5 ns ±12.9 | 1,790 ns | 5,463.5 ns | 5,566.5 ns | 20.6 M/s | 20.6 M msg/s |
| std | std · std · t0 · none | 63.7 ns ±4.9 | 2,560.4 ns | 6,815.1 ns | 7,882.8 ns | 15.7 M/s | 15.7 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 131.8 ns ±9.2 | 5,639.4 ns | 14,191.4 ns | 14,234 ns | 7.6 M/s | 7.6 M msg/s |

#### chan/wg10k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan-inline | hio_chan 0.1 · bench-hiochan · t0 · none | 55,191 ns ±101.5 | 5.4 ns | 7.1 ns | 8.2 ns | 18.1 K/s | - |
| crossfire-inline | crossfire 3.1 · bench-chan · t0 · none | 57,493.3 ns ±159.7 | 5.6 ns | 7.3 ns | 7.7 ns | 17.4 K/s | - |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 114,383.1 ns ±320.1 | 11.2 ns | 14.2 ns | 14.2 ns | 8.7 K/s | - |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 129,929.2 ns ±395.5 | 12.1 ns | 17 ns | 17.4 ns | 7.7 K/s | - |

#### dns/cache_hit

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio-table | tokio 1.54 · bench-dns · t1 · epoll | 14.1 ns ±0.4 | 15.5 ns | 15.9 ns | 40.5 ns | 70.8 M/s | - |
| hio | hio_dns 0.1 · bench-dns · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 55.1 ns ±1.4 | 53.2 ns | 74.3 ns | 255.7 ns | 18.2 M/s | - |

#### dns/codec_decode_reply_a4

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 137.9 ns ±2.3 | 134 ns | 1,474 ns | 2,556.1 ns | 7.3 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 837.2 ns ±11.6 | 791.5 ns | 826.5 ns | 901.5 ns | 1.2 M/s | - |

#### dns/codec_encode_query

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 31.9 ns ±0.4 | 32.9 ns | 42.9 ns | 44.5 ns | 31.3 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 452.7 ns ±9.4 | 521 ns | 1,309.3 ns | 1,596 ns | 2.2 M/s | - |

#### dns/local_udp_query

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 39,482.6 ns ±1,865.9 | 33,332 ns | 112,008 ns | 142,935 ns | 25.3 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · epoll | 48,031.4 ns ±3,954.7 | 36,888 ns | 81,160 ns | 159,786 ns | 20.8 K/s | - |

#### dns/singleflight_64

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 87,411.2 ns ±5,215 | 1,117.8 ns | 1,766.3 ns | 1,778.3 ns | 11.4 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · epoll | 859,398 ns ±24,593.8 | 12,661.2 ns | 22,511.5 ns | 27,903.8 ns | 1.2 K/s | - |

#### fs/direct_rand_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · direct · balanced / page 4096B / interrupt / sq 256 / blk 8 | 127,046 ns ±6,448.6 | 132,927 ns | 652,994 ns | 876,079 ns | 7.9 K/s | 32.2 MB/s |

#### fs/direct_rand_4k_qd16

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · direct · balanced / page 4096B / interrupt / sq 256 / blk 8 | 58,180.8 ns ±3,958.4 | 63,999 ns | 135,001 ns | 147,904 ns | 17.2 K/s | 1.1 GB/s |

#### fs/direct_rand_write_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · direct · balanced / page 4096B / interrupt / sq 256 / blk 8 | 1.2 ms ±63,905.5 | 982,167 ns | 1.8 ms | 2.2 ms | 0.9 K/s | 3.6 MB/s |

#### fs/open_close

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 1,397.7 ns ±41.8 | 3,006 ns | 12,133 ns | 27,742 ns | 715.5 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 1,948.8 ns ±26.9 | 3,387 ns | 22,943 ns | 26,498 ns | 513.1 K/s | - |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 2,451.3 ns ±37.9 | 4,128 ns | 14,567 ns | 25,568 ns | 407.9 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 32,089.5 ns ±1,696.7 | 32,201 ns | 57,918 ns | 78,566 ns | 31.2 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 34,619.1 ns ±2,168.5 | 28,303 ns | 87,463 ns | 89,265 ns | 28.9 K/s | - |

#### fs/rand_read_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 943 ns ±50.5 | 1,888.5 ns | 5,715.5 ns | 32,400.5 ns | 1.1 M/s | 4.3 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 1,461.8 ns ±81.2 | 4,338 ns | 12,994 ns | 69,108 ns | 684.1 K/s | 2.8 GB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 1,478.1 ns ±131.2 | 6,102 ns | 19,276 ns | 51,576 ns | 676.5 K/s | 2.8 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 67,224.1 ns ±4,314.1 | 89,116 ns | 168,432 ns | 173,883 ns | 14.9 K/s | 60.9 MB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 135,768.6 ns ±8,559.4 | 128,790 ns | 336,586 ns | 1.4 ms | 7.4 K/s | 30.2 MB/s |

#### fs/seq_read_1m

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 17.4 ms ±300,548 | 17.4 ms | 23 ms | 23 ms | 0.1 K/s | 3.9 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 17.4 ms ±411,615 | 17.4 ms | 23.1 ms | 23.1 ms | 0.1 K/s | 3.8 GB/s |
| std | std · std · t0 · thread | 17.6 ms ±386,089 | 17.6 ms | 19.2 ms | 19.2 ms | 0.1 K/s | 3.8 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 18.6 ms ±772,647 | 18.6 ms | 20.9 ms | 20.9 ms | 0.1 K/s | 3.6 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 21 ms ±1,520,097 | 21 ms | 24.4 ms | 24.4 ms | 0 K/s | 3.2 GB/s |

#### fs/seq_write_1m

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 46.4 ms ±1,609,012 | 46.4 ms | 49.6 ms | 49.6 ms | 0 K/s | 1.4 GB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 47.1 ms ±1,126,594 | 47.1 ms | 53.2 ms | 53.2 ms | 0 K/s | 1.4 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 49.2 ms ±1,426,323 | 49.2 ms | 55 ms | 55 ms | 0 K/s | 1.4 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 52.1 ms ±3,969,532 | 52.1 ms | 65.4 ms | 65.4 ms | 0 K/s | 1.3 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 59.5 ms ±4,579,305 | 59.5 ms | 97 ms | 97 ms | 0 K/s | 1.1 GB/s |

#### fs/writev_batch

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 7,293.1 ns ±271.7 | 1.3 ms | 6.9 ms | 7 ms | 137.1 K/s | 2.2 GB/s |
| std | std · std · t0 · thread | 7,601.5 ns ±479.1 | 710,681 ns | 1.2 ms | 1.7 ms | 131.6 K/s | 2.2 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 8,967.6 ns ±438.6 | 1.1 ms | 7.2 ms | 8.6 ms | 111.5 K/s | 1.8 GB/s |

#### mock/chaos_echo_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 6,562.8 ns ±213.8 | 6,432 ns | 16,000 ns | 28,483 ns | 152.4 K/s | 624.1 MB/s |

#### mock/tcp_echo_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 5,955.2 ns ±181.9 | 5,440 ns | 7,152 ns | 7,213 ns | 167.9 K/s | 687.8 MB/s |

#### mock/wake_storm

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 12.3 ns ±0.1 | 12.3 ns | 15 ns | 16.1 ns | 81.5 M/s | - |

#### net/tcp_conn_rate

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 68,126.3 ns ±1,081.2 | 83,635 ns | 194,773 ns | 219,187 ns | 14.7 K/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 68,619.3 ns ±1,627.2 | 79,828 ns | 176,699 ns | 206,765 ns | 14.6 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 70,018.8 ns ±2,498.5 | 111,008 ns | 210,131 ns | 211,524 ns | 14.3 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 72,919.8 ns ±5,160.4 | 94,515 ns | 257,599 ns | 265,734 ns | 13.7 K/s | - |
| std | std · std · t0 · thread | 97,762.6 ns ±4,267.7 | 253,231 ns | 677,469 ns | 678,262 ns | 10.2 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 105,181.8 ns ±2,640.1 | 111,838 ns | 239,996 ns | 250,476 ns | 9.5 K/s | - |

#### net/tcp_echo_64b

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 9,857.6 ns ±204.8 | 68,668 ns | 166,399 ns | 193,179 ns | 101.4 K/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 10,460.2 ns ±294.4 | 86,210 ns | 259,463 ns | 339,091 ns | 95.6 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 11,152 ns ±398.1 | 81,913 ns | 213,197 ns | 258,440 ns | 89.7 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 12,178.9 ns ±407.7 | 128,369 ns | 243,232 ns | 276,123 ns | 82.1 K/s | - |
| std | std · std · t0 · thread | 38,682.1 ns ±2,314.5 | 366,202 ns | 669,305 ns | 1.1 ms | 25.9 K/s | - |
| hio-lowmem | hio_net 0.1 · bench · t1 · io_uring · low_memory / page 4096B / interrupt / sq 128 / blk 4 | 45,212 ns ±4,145.3 | 26,750 ns | 62,155 ns | 79,787 ns | 22.1 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 46,094.4 ns ±2,056.4 | 48,040 ns | 84,967 ns | 92,381 ns | 21.7 K/s | - |
| hio-napi | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / napi / busy 50us / cap napi / sq 256 / blk 8 | 47,099.3 ns ±1,339 | 28,492 ns | 78,174 ns | 79,948 ns | 21.2 K/s | - |
| hio-latency | hio_net 0.1 · bench · t1 · io_uring · latency / page 4096B / sq_poll 1000us / cap sqpoll / sq 256 / blk 8 | 47,448.3 ns ±2,797.5 | 54,472 ns | 155,790 ns | 190,083 ns | 21.1 K/s | - |
| hio-throughput | hio_net 0.1 · bench · t1 · io_uring · throughput / page 4096B / interrupt / sq 512 / blk 8 | 48,553.8 ns ±3,706.7 | 45,404 ns | 124,902 ns | 131,815 ns | 20.6 K/s | - |

#### net/tcp_echo_mesh

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · io_uring | 77,975.2 ns ±5,449.9 | 471,922.5 ns | 760,291 ns | 949,452.8 ns | 12.8 K/s | - |
| std | std · std · t0 · thread · multi-core mesh row is implemented for hio only | N/D | - | - | - | - | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll · multi-core mesh row is implemented for hio only | N/D | - | - | - | - | - |
| smol | smol 2.0 · bench-smol · t1 · epoll · multi-core mesh row is implemented for hio only | N/D | - | - | - | - | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · multi-core mesh row is implemented for hio only | Nie dotyczy | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · multi-core mesh row is implemented for hio only | Nie dotyczy | - | - | - | - | - |

#### net/tcp_echo_multi_64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 183,974.2 ns ±8,957.8 | 152,390.9 ns | 247,516.6 ns | 524,159.2 ns | 5.4 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 419,697.4 ns ±63,522.8 | 6,691.8 ns | 17,461.4 ns | 18,895.9 ns | 2.4 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 625,278.5 ns ±27,937.9 | 51,940.2 ns | 87,984.2 ns | 90,336.7 ns | 1.6 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 758,549.1 ns ±34,274.2 | 55,045 ns | 74,814.8 ns | 76,589.8 ns | 1.3 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scene not implemented for compio | Nie dotyczy | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scene not implemented for monoio | Nie dotyczy | - | - | - | - | - |

#### net/tcp_pipe_64k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 22.3 ms ±693,248 | 22.3 ms | 26.9 ms | 26.9 ms | 0 K/s | 3 GB/s |
| std | std · std · t0 · thread | 23.7 ms ±1,703,466 | 23.7 ms | 28.4 ms | 28.4 ms | 0 K/s | 2.8 GB/s |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 23.8 ms ±1,428,878 | 23.8 ms | 27.4 ms | 27.4 ms | 0 K/s | 2.8 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 26.8 ms ±1,893,731 | 26.8 ms | 28.8 ms | 28.8 ms | 0 K/s | 2.5 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 27.8 ms ±1,342,456 | 27.8 ms | 30.7 ms | 30.7 ms | 0 K/s | 2.4 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 28.4 ms ±1,276,353 | 28.4 ms | 31.3 ms | 31.3 ms | 0 K/s | 2.4 GB/s |

#### net/tcp_proxy_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 23,116.5 ns ±680.3 | 146,242 ns | 243,503 ns | 456,990 ns | 43.3 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 28,546.2 ns ±958.6 | 159,136 ns | 258,610 ns | 302,863 ns | 35 K/s | - |
| std | std · std · t0 · thread | 100,927.7 ns ±3,281.6 | 378,474 ns | 665,627 ns | 775,903 ns | 9.9 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 102,224.1 ns ±9,230.2 | 110,075 ns | 596,189 ns | 1.2 ms | 9.8 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scene not implemented for compio | Nie dotyczy | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scene not implemented for monoio | Nie dotyczy | - | - | - | - | - |

#### net/udp_batch_64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 350,403.7 ns ±29,196.1 | 7,335.3 ns | 10,025.8 ns | 11,204.6 ns | 2.9 K/s | 182.6 K msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 408,089.1 ns ±3,702.6 | 6,752.3 ns | 10,059.8 ns | 10,263.1 ns | 2.5 K/s | 156.8 K msg/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 415,754 ns ±9,600.1 | 6,582.5 ns | 9,807.6 ns | 10,507.3 ns | 2.4 K/s | 153.9 K msg/s |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 507,193.3 ns ±31,672.4 | 9,635.4 ns | 15,311.4 ns | 18,427.4 ns | 2 K/s | 126.2 K msg/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scene not implemented for compio | Nie dotyczy | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scene not implemented for monoio | Nie dotyczy | - | - | - | - | - |

#### net/udp_managed_64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-managed | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 248,751 ns ±12,404.9 | 8,133.3 ns | 15,505.4 ns | 15,731.8 ns | 4 K/s | 128.6 K msg/s |
| hio-classic | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 250,379 ns ±11,442.7 | 5,557.2 ns | 7,950.4 ns | 8,079.1 ns | 4 K/s | 127.8 K msg/s |

#### net/udp_pingpong

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 9,111 ns ±343.5 | 17,843 ns | 57,917 ns | 64,349 ns | 109.8 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 9,165.7 ns ±229.8 | 23,874 ns | 117,499 ns | 128,138 ns | 109.1 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 10,722.7 ns ±286.5 | 22,671 ns | 69,138 ns | 70,111 ns | 93.3 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 10,909.1 ns ±334.3 | 74,389 ns | 333,791 ns | 407,578 ns | 91.7 K/s | - |
| std | std · std · t0 · thread | 33,468.4 ns ±1,749.7 | 147,144 ns | 318,001 ns | 373,364 ns | 29.9 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 41,265.3 ns ±2,900.4 | 25,377 ns | 121,456 ns | 143,216 ns | 24.2 K/s | - |

#### net/uds_echo_64k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 11.4 ms ±319,995 | 11.4 ms | 13.4 ms | 13.4 ms | 0.1 K/s | 5.9 GB/s |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 13.9 ms ±832,078 | 13.9 ms | 16.2 ms | 16.2 ms | 0.1 K/s | 4.8 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 16.8 ms ±276,603 | 16.8 ms | 17.7 ms | 17.7 ms | 0.1 K/s | 4 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 16.9 ms ±670,768 | 16.9 ms | 19.5 ms | 19.5 ms | 0.1 K/s | 4 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 17.8 ms ±889,604 | 17.8 ms | 20.2 ms | 20.2 ms | 0.1 K/s | 3.8 GB/s |
| std | std · std · t0 · thread | 35.3 ms ±6,103,328 | 35.3 ms | 67.9 ms | 67.9 ms | 0 K/s | 1.9 GB/s |

#### queue/mpmc_round_b1024

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 11.3 ns ±0 | 11.4 ns | 13.4 ns | 22.7 ns | 88.5 M/s | 88.5 M msg/s |
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 11.6 ns ±0 | 11.8 ns | 13.5 ns | 203.8 ns | 85.9 M/s | 85.9 M msg/s |

#### queue/mpmc_seg_round

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 28.9 ns ±0 | 29.5 ns | 32.6 ns | 35.2 ns | 34.6 M/s | 34.6 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 32.5 ns ±0.1 | 31.7 ns | 37.8 ns | 469.6 ns | 30.7 M/s | 30.7 M msg/s |

#### queue/mpmc_seg_xthread4

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 2.5 ms ±212,053 | 2.5 ms | 3.8 ms | 3.8 ms | 0.4 K/s | 26.5 M msg/s |
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 2.8 ms ±571,093 | 2.8 ms | 8.3 ms | 8.3 ms | 0.4 K/s | 23.3 M msg/s |

#### queue/mpmc_xthread4_b1024

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 2.5 ms ±297,715 | 2.5 ms | 4.2 ms | 4.2 ms | 0.4 K/s | 26.1 M msg/s |
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 9.1 ms ±2,778,447 | 9.1 ms | 13.6 ms | 13.6 ms | 0.1 K/s | 7.2 M msg/s |

#### queue/one_round

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-one | hio_queue 0.1 · default · t0 · none | 1.8 ns ±0 | 1.6 ns | 2.7 ns | 2.8 ns | 551.3 M/s | 551.3 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 11.3 ns ±0 | 11.4 ns | 16.9 ns | 17.3 ns | 88.6 M/s | 88.6 M msg/s |

#### queue/spsc_round_b1024

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-spsc | hio_queue 0.1 · default · t0 · none | 4.2 ns ±0.3 | 4.7 ns | 4.7 ns | 5.4 ns | 236.2 M/s | 236.2 M msg/s |
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 4.3 ns ±0.1 | 4 ns | 78.8 ns | 79.4 ns | 230.9 M/s | 230.9 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 11.3 ns ±0 | 11.4 ns | 81.7 ns | 185.1 ns | 88.6 M/s | 88.6 M msg/s |

#### queue/spsc_seg_round

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 3.7 ns ±0 | 3.5 ns | 3.7 ns | 4.3 ns | 272.6 M/s | 272.6 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 32.6 ns ±0.1 | 32.6 ns | 38.2 ns | 39.4 ns | 30.7 M/s | 30.7 M msg/s |

#### queue/spsc_seg_xthread

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 1.8 ms ±77,484 | 1.8 ms | 2.6 ms | 2.6 ms | 0.6 K/s | 36.5 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 3.9 ms ±220,841 | 3.9 ms | 4.8 ms | 4.8 ms | 0.3 K/s | 16.7 M msg/s |

#### queue/spsc_xthread_b1024

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 1 ms ±115,154 | 1 ms | 1.3 ms | 1.3 ms | 1 K/s | 65.3 M msg/s |
| hio-spsc | hio_queue 0.1 · default · t0 · none | 1.2 ms ±112,169 | 1.2 ms | 1.9 ms | 1.9 ms | 0.8 K/s | 53 M msg/s |
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 2 ms ±525,826 | 2 ms | 2.6 ms | 2.6 ms | 0.5 K/s | 33.2 M msg/s |

#### req/http_body_64k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 71,360.5 ns ±4,109.5 | 1.1 ms | 1.4 ms | 1.4 ms | 14 K/s | 918.4 MB/s |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 77,196 ns ±4,879 | 1.1 ms | 2.2 ms | 3.2 ms | 13 K/s | 849 MB/s |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 93,726.5 ns ±4,275.3 | 931,522 ns | 1.2 ms | 1.3 ms | 10.7 K/s | 699.2 MB/s |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 108,134.8 ns ±5,049.5 | 1.1 ms | 1.4 ms | 1.5 ms | 9.2 K/s | 606.1 MB/s |

#### req/http_concurrent_16

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 6,637 ns ±65.2 | 115,529.3 ns | 201,417.6 ns | 235,298.8 ns | 150.7 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 12,303.6 ns ±485.7 | 87,165.9 ns | 181,357.2 ns | 196,346.3 ns | 81.3 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 13,948.7 ns ±619.5 | 106,402.9 ns | 225,419.1 ns | 240,008.8 ns | 71.7 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 27,163.4 ns ±775.1 | 102,608.3 ns | 229,367.1 ns | 239,606.8 ns | 36.8 K/s | - |

#### req/http_keepalive

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 43,977.9 ns ±2,393.1 | 1.1 ms | 4.8 ms | 5.4 ms | 22.7 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 45,788.8 ns ±2,593.9 | 1.1 ms | 1.3 ms | 1.4 ms | 21.8 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 49,426.2 ns ±1,793.5 | 1.1 ms | 1.3 ms | 1.3 ms | 20.2 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 75,249 ns ±3,538.9 | 921,653 ns | 1.6 ms | 1.6 ms | 13.3 K/s | - |

#### req/https_keepalive

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 51,612.3 ns ±3,812.8 | 1.1 ms | 2.1 ms | 2.2 ms | 19.4 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 55,476.1 ns ±2,235.7 | 1.1 ms | 2.8 ms | 3 ms | 18 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 63,664.5 ns ±4,170.4 | 1.1 ms | 1.9 ms | 2.4 ms | 15.7 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 81,018.6 ns ±5,311.4 | 1.1 ms | 1.4 ms | 1.5 ms | 12.3 K/s | - |

#### signal/recv_one

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_signal 0.1 · bench-signal · t1 · io_uring | 1,663.6 ns ±38.1 | 2,665 ns | 3,646 ns | 9,818 ns | 601.1 K/s | - |
| tokio | tokio 1.54 · bench-signal · t1 · epoll | 4,054.4 ns ±70.3 | 3,947 ns | 4,568 ns | 5,921 ns | 246.6 K/s | - |

#### slab/dense_insert_remove

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 2.8 ns ±0 | 2.6 ns | 3.6 ns | 3.7 ns | 352.8 M/s | - |
| hio-dense | hio_slab 0.1 · default · t0 · none | 5.4 ns ±0 | 5.4 ns | 6.4 ns | 8.5 ns | 185.8 M/s | - |

#### slab/dense_lookup_hot

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 1.2 ns ±0 | 1.3 ns | 2 ns | 2.1 ns | 820.1 M/s | - |
| hio-dense | hio_slab 0.1 · default · t0 · none | 1.2 ns ±0 | 1.3 ns | 2 ns | 2 ns | 817 M/s | - |

#### slab/gen_insert_remove

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 2.7 ns ±0 | 3 ns | 3.7 ns | 4.9 ns | 364.5 M/s | - |
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 3.2 ns ±0 | 2.6 ns | 3.6 ns | 3.6 ns | 315.3 M/s | - |
| hio-gen | hio_slab 0.1 · default · t0 · none | 6.9 ns ±0.2 | 6.2 ns | 6.2 ns | 6.4 ns | 144.7 M/s | - |

#### slab/gen_lookup_hot

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 1.2 ns ±0.1 | 1.1 ns | 1.1 ns | 1.5 ns | 827.7 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 1.2 ns ±0 | 1.2 ns | 1.9 ns | 4.6 ns | 817.5 M/s | - |
| hio-gen | hio_slab 0.1 · default · t0 · none | 1.6 ns ±0 | 1.4 ns | 1.5 ns | 1.7 ns | 629.5 M/s | - |

#### slab/insert_remove

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 2.8 ns ±0.1 | 2.6 ns | 3.4 ns | 38 ns | 358.1 M/s | - |
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 3.2 ns ±0 | 3.6 ns | 4.4 ns | 45 ns | 315.6 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 8.9 ns ±0.2 | 11.7 ns | 12.9 ns | 15 ns | 112.5 M/s | - |

#### slab/lookup_hot

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 1.2 ns ±0 | 1.1 ns | 1.8 ns | 1.9 ns | 855.2 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 1.3 ns ±0 | 1.2 ns | 1.2 ns | 1.4 ns | 796.2 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 2.4 ns ±0.1 | 2.1 ns | 2.1 ns | 2.5 ns | 422.3 M/s | - |

#### spawn/blocking_batch64

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · io_uring | 156,571.3 ns ±4,536.1 | 1,961.1 ns | 8,826.3 ns | 11,696 ns | 6.4 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 412,115.1 ns ±59,332.7 | 5,540.9 ns | 9,650.4 ns | 9,685.3 ns | 2.4 K/s | - |

#### spawn/blocking_round

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · io_uring | 20,384.5 ns ±1,144.9 | 23,473 ns | 65,692 ns | 118,560 ns | 49.1 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 31,123.5 ns ±1,212.2 | 37,680 ns | 1.1 ms | 1.4 ms | 32.1 K/s | - |

#### spawn/done

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 85.2 ns ±2.5 | 92.7 ns | 98.5 ns | 214.6 ns | 11.7 M/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 145.1 ns ±2 | 136 ns | 137.4 ns | 163.1 ns | 6.9 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 197 ns ±2.1 | 337.3 ns | 1,826.8 ns | 2,903.7 ns | 5.1 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 222.7 ns ±3.9 | 214.4 ns | 242.6 ns | 334.6 ns | 4.5 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 385.8 ns ±0.7 | 561 ns | 1,613 ns | 5,907.7 ns | 2.6 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 26,946.3 ns ±2,561 | 32,740 ns | 102,070 ns | 812,531 ns | 37.1 K/s | - |

#### spawn/many_batch

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 4,079 ns ±57.8 | 59.2 ns | 70.3 ns | 79.7 ns | 245.2 K/s | - |
| hio | hio 0.1 · default · t1 · hio_exec | 5,519.3 ns ±271.9 | 81.3 ns | 295.4 ns | 352.8 ns | 181.2 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 6,324.2 ns ±175.8 | 88.1 ns | 120.4 ns | 123.4 ns | 158.1 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 14,503.3 ns ±92.4 | 225.6 ns | 497.2 ns | 644.3 ns | 68.9 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 14,658.1 ns ±214.1 | 226.1 ns | 554 ns | 558.7 ns | 68.2 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 39,144.2 ns ±3,650.9 | 405 ns | 2,821.5 ns | 5,817.4 ns | 25.5 K/s | - |

#### spawn/remote_wake

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-mesh | hio-mesh · t1 · none | 39,102.2 ns ±4,069.9 | 7,343 ns | 34,303 ns | 34,866 ns | 25.6 K/s | - |

#### spawn/yield_rt

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 27.7 ns ±0.5 | 31.1 ns | 42.8 ns | 46.6 ns | 36.2 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 34.4 ns ±0.2 | 42.7 ns | 53.1 ns | 205.7 ns | 29 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 63.3 ns ±0.7 | 98.9 ns | 122.7 ns | 358.8 ns | 15.8 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 130.3 ns ±1.9 | 120.3 ns | 1,803.3 ns | 2,634.8 ns | 7.7 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 396.1 ns ±5.5 | 691.3 ns | 1,072 ns | 3,663.3 ns | 2.5 M/s | - |

#### sync/gate_round

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 0.7 ns ±0 | 0.8 ns | 1.2 ns | 6.5 ns | 1,459.6 M/s | - |

#### sync/mpsc_pair

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 17.8 ns ±0.2 | 23.2 ns | 25.1 ns | 102.5 ns | 56.1 M/s | 56.1 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 80.9 ns ±1 | 173.5 ns | 1,294.7 ns | 1,330.2 ns | 12.4 M/s | 12.4 M msg/s |

#### sync/mutex_lock

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 5.7 ns ±0.2 | 6.1 ns | 58.2 ns | 63.2 ns | 174.1 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 43.1 ns ±0.4 | 80.2 ns | 87.3 ns | 472.1 ns | 23.2 M/s | - |

#### sync/notify_pingpong

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 80.6 ns ±1.4 | 92.5 ns | 1,077.5 ns | 1,419.5 ns | 12.4 M/s | 12.4 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 196.4 ns ±1.6 | 365.7 ns | 2,735.2 ns | 4,508.3 ns | 5.1 M/s | 5.1 M msg/s |

#### sync/oneshot_rt

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 26.6 ns ±0.5 | 35.6 ns | 49.6 ns | 179.3 ns | 37.6 M/s | 37.6 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 43.8 ns ±0.1 | 82.3 ns | 96.3 ns | 527 ns | 22.8 M/s | 22.8 M msg/s |

#### sync/rwlock_read

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 6.1 ns ±0.1 | 6.6 ns | 6.8 ns | 31.1 ns | 164.8 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 38.8 ns ±0.2 | 82.8 ns | 190.8 ns | 384.6 ns | 25.8 M/s | - |

#### sync/rwlock_write

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 5.6 ns ±0.2 | 6 ns | 8.5 ns | 36.1 ns | 179.5 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 39.9 ns ±0.3 | 73.2 ns | 521 ns | 671.7 ns | 25.1 M/s | - |

#### sync/sem_round

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 7.9 ns ±0.4 | 9.2 ns | 12.5 ns | 44.7 ns | 126.3 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 42.8 ns ±0.1 | 93.5 ns | 201.6 ns | 442.5 ns | 23.3 M/s | - |

#### timer/arm_cancel

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 31.2 ns ±1 | 46.8 ns | 134.2 ns | 485.5 ns | 32 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 108 ns ±1.6 | 102.2 ns | 103.2 ns | 118.2 ns | 9.3 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 140.4 ns ±1.6 | 244.2 ns | 2,115.1 ns | 2,145.3 ns | 7.1 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 287.4 ns ±2 | 508.5 ns | 686.3 ns | 1,660.8 ns | 3.5 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 388.4 ns ±56.1 | 290.7 ns | 3,797.3 ns | 6,682.3 ns | 2.6 M/s | - |

#### timer/fire_batch

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| smol | smol 2.0 · bench-smol · t1 · epoll | 77,943 ns ±1,132 | 1,267.3 ns | 3,924.2 ns | 4,515.9 ns | 12.8 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 78,477.6 ns ±2,442.7 | 1,132 ns | 2,098.1 ns | 4,335.1 ns | 12.7 K/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 1.1 ms ±10,494.3 | 16,375.9 ns | 32,083.3 ns | 32,263.9 ns | 0.9 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 1.2 ms ±20,425.4 | 17,968.9 ns | 34,098.7 ns | 38,205.1 ns | 0.8 K/s | - |

#### timer/fire_batch_virtual

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 81,308.9 ns ±1,076.6 | 80.8 ns | 126.6 ns | 137.9 ns | 12.3 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 418,299.8 ns ±4,058.1 | 405.3 ns | 497.4 ns | 499.7 ns | 2.4 K/s | - |

#### timer/timeout_ready

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| compio | compio 0.19 · bench-compio · t1 · io_uring | 5.8 ns ±0.1 | 5.7 ns | 7.7 ns | 12.3 ns | 173.7 M/s | - |
| hio | hio 0.1 · default · t1 · hio_exec | 11.3 ns ±0.1 | 12.2 ns | 18.7 ns | 44.7 ns | 88.3 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 48 ns ±0.3 | 73.4 ns | 87.8 ns | 336.9 ns | 20.8 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 52.7 ns ±0.1 | 110.2 ns | 589.5 ns | 835.2 ns | 19 M/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 59.9 ns ±1.7 | 54.8 ns | 55.4 ns | 145 ns | 16.7 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 93.4 ns ±0.3 | 125.7 ns | 504.5 ns | 1,244.2 ns | 10.7 M/s | - |

#### tls/echo_4k

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 53,666.4 ns ±2,229.9 | 42,389 ns | 89,416 ns | 89,547 ns | 18.6 K/s | - |
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 59,367.9 ns ±3,441.8 | 42,058 ns | 98,824 ns | 126,625 ns | 16.8 K/s | - |

#### tls/handshake_full

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 525,741.3 ns ±19,157.6 | 611,026 ns | 1.3 ms | 1.8 ms | 1.9 K/s | - |
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 588,575.8 ns ±21,808.2 | 670,737 ns | 902,588 ns | 2.3 ms | 1.7 K/s | - |

#### tls/handshake_resume

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 518,828.4 ns ±19,753.2 | 626,314 ns | 1 ms | 1.5 ms | 1.9 K/s | - |
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 552,346.1 ns ±11,030.9 | 669,064 ns | 867,735 ns | 894,534 ns | 1.8 K/s | - |

#### tls/pipe_64k

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 12.6 ms ±220,290 | 12.6 ms | 16.5 ms | 16.5 ms | 0.1 K/s | 1.3 GB/s |
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 14.1 ms ±380,166 | 14.1 ms | 217.3 ms | 217.3 ms | 0.1 K/s | 1.2 GB/s |

### c1 (linux/x86_64, 8 wątków)

Odcisk `6bb0a9a510efe1e5`

#### buf/alloc_free_1m

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 30.2 ns ±0.6 | 31.5 ns | 31.5 ns | 35.6 ns | 33.1 M/s | - |
| vec | std · std · t0 · none | 31 ns ±0.6 | 31.6 ns | 34 ns | 286.9 ns | 32.3 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 33.4 ns ±0.8 | 32.4 ns | 43.4 ns | 59.5 ns | 30 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 56.4 ns ±0.8 | 54 ns | 67.9 ns | 68.5 ns | 17.7 M/s | - |

#### buf/alloc_free_4k

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 38.7 ns ±1 | 36.6 ns | 37.7 ns | 56.6 ns | 25.9 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 41.9 ns ±1.2 | 46.3 ns | 61.3 ns | 63 ns | 23.9 M/s | - |
| vec | std · std · t0 · none | 42.6 ns ±4.2 | 35.9 ns | 51.8 ns | 62.6 ns | 23.5 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 71.4 ns ±1.2 | 74.8 ns | 120.3 ns | 1,044.7 ns | 14 M/s | - |

#### buf/alloc_free_64b

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 8.9 ns ±0.2 | 10.1 ns | 13 ns | 13.4 ns | 112.1 M/s | - |
| vec | std · std · t0 · none | 9.3 ns ±0.2 | 8.8 ns | 11.3 ns | 12.6 ns | 107 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 12 ns ±0.2 | 11.8 ns | 141.5 ns | 227.6 ns | 83.6 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 93.8 ns ±1 | 109.4 ns | 1,209.5 ns | 2,436.4 ns | 10.7 M/s | - |

#### buf/alloc_free_64k

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 44.4 ns ±1.4 | 41 ns | 41.4 ns | 49.7 ns | 22.5 M/s | - |
| vec | std · std · t0 · none | 45.2 ns ±0.9 | 41 ns | 41.4 ns | 59.2 ns | 22.1 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 48.6 ns ±2.9 | 55.3 ns | 79.2 ns | 85.4 ns | 20.6 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 75.2 ns ±2.8 | 84.4 ns | 108.8 ns | 110.9 ns | 13.3 M/s | - |

#### buf/clone_handle

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 5.6 ns ±0.1 | 5.4 ns | 6.3 ns | 6.7 ns | 178.8 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 20.8 ns ±0.1 | 21.3 ns | 341.5 ns | 394 ns | 48 M/s | - |
| vec | std · std · t0 · none | 92.8 ns ±3.6 | 87.5 ns | 620.3 ns | 1,124.9 ns | 10.8 M/s | 44.2 GB/s |

#### buf/fill

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| bytes | bytes 1.12 · bench-bytes · t0 · none | 47.9 ns ±2.9 | 57.2 ns | 66.3 ns | 76.8 ns | 20.9 M/s | 85.4 GB/s |
| vec | std · std · t0 · none | 49.7 ns ±1 | 46.8 ns | 54.4 ns | 59.7 ns | 20.1 M/s | 82.3 GB/s |
| hio-local | hio_buf 0.1 · default · t0 · none | 50.7 ns ±0.4 | 48.1 ns | 48.1 ns | 55.1 ns | 19.7 M/s | 80.8 GB/s |

#### buf/pool_1m

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 2.4 ns ±0.1 | 3.2 ns | 3.9 ns | 48.2 ns | 419.3 M/s | - |

#### buf/pool_4k

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 34.9 ns ±0.2 | 35.9 ns | 38.3 ns | 44.9 ns | 28.7 M/s | - |

#### buf/pool_64b

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 33.6 ns ±0.1 | 34.7 ns | 37.1 ns | 42.8 ns | 29.8 M/s | - |

#### buf/pool_64k

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 36 ns ±0.2 | 36.9 ns | 44 ns | 46.5 ns | 27.7 M/s | - |

#### buf/split_view

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 5.3 ns ±0 | 5.4 ns | 5.6 ns | 6.3 ns | 188.6 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 22.9 ns ±0 | 23.5 ns | 23.5 ns | 28.5 ns | 43.6 M/s | - |

#### chan/async_spsc_b100

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 24.9 ns ±1.4 | 56 ns | 268.8 ns | 628.5 ns | 40.2 M/s | 40.2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 32.6 ns ±0.6 | 164.2 ns | 493.8 ns | 1,295.3 ns | 30.7 M/s | 30.7 M msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 33.6 ns ±1.4 | 72.1 ns | 516.6 ns | 1,043.6 ns | 29.7 M/s | 29.7 M msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 42.6 ns ±0.5 | 102.7 ns | 174.5 ns | 828.2 ns | 23.5 M/s | 23.5 M msg/s |
| async-channel | async-channel 2.5 · bench-chan · t1 · none | 87.1 ns ±0.5 | 224.6 ns | 277.2 ns | 1,330.8 ns | 11.5 M/s | 11.5 M msg/s |

#### chan/mpmc16_b100

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 167.3 ns ±10.1 | 21,109 ns | 113,660.1 ns | 120,724 ns | 6 M/s | 6 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 182.4 ns ±10.9 | 14,768.9 ns | 120,249.4 ns | 121,564.9 ns | 5.5 M/s | 5.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 219.5 ns ±3.9 | 14,749.6 ns | 31,065.1 ns | 39,538.6 ns | 4.6 M/s | 4.6 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 226.8 ns ±27.6 | 27,090.2 ns | 191,602.6 ns | 318,701.6 ns | 4.4 M/s | 4.4 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 355.9 ns ±4.8 | 22,464 ns | 29,830.4 ns | 32,524.1 ns | 2.8 M/s | 2.8 M msg/s |

#### chan/mpmc16_unbounded

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 33.7 ns ±3.3 | 14,440.8 ns | 161,749.1 ns | 168,659.5 ns | 29.7 M/s | 29.7 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 39.8 ns ±1.7 | 21,641.8 ns | 59,121.6 ns | 74,038.3 ns | 25.1 M/s | 25.1 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 42.8 ns ±3.3 | 17,370.7 ns | 37,111.6 ns | 45,668.8 ns | 23.4 M/s | 23.4 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 62.2 ns ±3.8 | 15,212.3 ns | 32,690.7 ns | 42,593.1 ns | 16.1 M/s | 16.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 357.9 ns ±19.5 | 28,408.3 ns | 47,354.5 ns | 48,211.1 ns | 2.8 M/s | 2.8 M msg/s |

#### chan/mpmc2_b100

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 75.6 ns ±7.1 | 5,164.7 ns | 14,244.6 ns | 23,805.4 ns | 13.2 M/s | 13.2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 103.8 ns ±19 | 5,136.7 ns | 38,293.8 ns | 51,337.3 ns | 9.6 M/s | 9.6 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 110 ns ±12.4 | 4,783.9 ns | 13,826 ns | 14,363.9 ns | 9.1 M/s | 9.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 192.5 ns ±4.8 | 8,708 ns | 81,750.2 ns | 201,235.8 ns | 5.2 M/s | 5.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 324.1 ns ±14.6 | 14,419.5 ns | 55,817.3 ns | 104,300.5 ns | 3.1 M/s | 3.1 M msg/s |

#### chan/mpmc2_unbounded

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 20.5 ns ±0.9 | 1,271.4 ns | 25,690.1 ns | 26,547.7 ns | 48.7 M/s | 48.7 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 56.1 ns ±10.2 | 4,810.2 ns | 26,318.2 ns | 40,681.3 ns | 17.8 M/s | 17.8 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 61.9 ns ±8.1 | 3,941.2 ns | 19,119 ns | 19,964.9 ns | 16.1 M/s | 16.1 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 71.7 ns ±13.8 | 4,105.6 ns | 20,452.7 ns | 25,679.6 ns | 13.9 M/s | 13.9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 182.9 ns ±12.2 | 10,132.5 ns | 31,723 ns | 37,542.2 ns | 5.5 M/s | 5.5 M msg/s |

#### chan/mpmc4_b100

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 144.6 ns ±10.7 | 17,921.3 ns | 69,678.3 ns | 70,985.8 ns | 6.9 M/s | 6.9 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 164.6 ns ±14.6 | 22,722.5 ns | 90,457.3 ns | 114,622.5 ns | 6.1 M/s | 6.1 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 174.4 ns ±13.7 | 18,837.8 ns | 39,048.3 ns | 44,523.5 ns | 5.7 M/s | 5.7 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 234.3 ns ±11.9 | 21,643 ns | 318,597.5 ns | 335,521.8 ns | 4.3 M/s | 4.3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 337.2 ns ±27.8 | 19,151 ns | 32,258 ns | 46,494.8 ns | 3 M/s | 3 M msg/s |

#### chan/mpmc4_unbounded

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 22.5 ns ±1.2 | 1,864.9 ns | 29,788.6 ns | 53,148.6 ns | 44.5 M/s | 44.5 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 36.2 ns ±3.1 | 2,470.4 ns | 5,662.8 ns | 5,734 ns | 27.7 M/s | 27.7 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 49.9 ns ±5.6 | 3,647.9 ns | 11,419.5 ns | 14,414.1 ns | 20.1 M/s | 20.1 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 89.3 ns ±26.2 | 5,664 ns | 20,440.9 ns | 21,806.8 ns | 11.2 M/s | 11.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 268.6 ns ±6.5 | 19,571.8 ns | 41,512.8 ns | 154,840.5 ns | 3.7 M/s | 3.7 M msg/s |

#### chan/mpmc8_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 201 ns ±16.6 | 17,785.8 ns | 31,581.8 ns | 71,449.1 ns | 5 M/s | 5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 201.9 ns ±8.6 | 23,325 ns | 67,000.6 ns | 97,110.9 ns | 5 M/s | 5 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 204.4 ns ±21.4 | 17,441.5 ns | 311,193.8 ns | 328,432.4 ns | 4.9 M/s | 4.9 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 205.7 ns ±32.3 | 17,287.4 ns | 45,370 ns | 49,022 ns | 4.9 M/s | 4.9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 324.1 ns ±24.5 | 18,179.1 ns | 71,808.5 ns | 111,163.6 ns | 3.1 M/s | 3.1 M msg/s |

#### chan/mpmc8_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 27 ns ±2.2 | 3,437.4 ns | 84,581.8 ns | 99,234.6 ns | 37.1 M/s | 37.1 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 40.4 ns ±3.2 | 10,437.9 ns | 37,396.4 ns | 38,282.6 ns | 24.8 M/s | 24.8 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 42.6 ns ±3.4 | 7,848 ns | 33,171 ns | 33,185.6 ns | 23.5 M/s | 23.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 63.2 ns ±1.9 | 11,613.8 ns | 31,155.3 ns | 53,030.8 ns | 15.8 M/s | 15.8 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 302.8 ns ±26.4 | 27,146 ns | 69,861 ns | 129,892.4 ns | 3.3 M/s | 3.3 M msg/s |

#### chan/mpsc16_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 184.4 ns ±20.3 | 7,112.1 ns | 17,541.7 ns | 19,440.9 ns | 5.4 M/s | 5.4 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 207.9 ns ±67.3 | 6,036.9 ns | 12,401.4 ns | 13,784.6 ns | 4.8 M/s | 4.8 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 213.4 ns ±19.3 | 6,730.8 ns | 13,720.1 ns | 17,084 ns | 4.7 M/s | 4.7 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 340.7 ns ±32 | 6,355 ns | 23,612.4 ns | 76,529.2 ns | 2.9 M/s | 2.9 M msg/s |
| std | std · std · t0 · none | 3,521.6 ns ±578.9 | 4,785.9 ns | 8,019.4 ns | 9,254.3 ns | 284 K/s | 283.9 K msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 4,345.6 ns ±430.5 | 4,755.2 ns | 12,245.4 ns | 27,390.1 ns | 230.1 K/s | 230.1 K msg/s |

#### chan/mpsc16_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 23.9 ns ±0.6 | 3,362.3 ns | 38,928.7 ns | 42,461.2 ns | 41.8 M/s | 41.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 24.6 ns ±1.6 | 2,861.9 ns | 6,422.4 ns | 7,899.8 ns | 40.6 M/s | 40.6 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 28.8 ns ±1.4 | 3,006.6 ns | 13,000 ns | 20,077 ns | 34.7 M/s | 34.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 65.5 ns ±3.4 | 8,299.3 ns | 32,564.2 ns | 48,790.9 ns | 15.3 M/s | 15.3 M msg/s |
| std | std · std · t0 · none | 117 ns ±6.3 | 8,130.3 ns | 29,718.3 ns | 43,762.8 ns | 8.5 M/s | 8.5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 174.1 ns ±12.7 | 6,684.4 ns | 24,762.8 ns | 32,313.8 ns | 5.7 M/s | 5.7 M msg/s |

#### chan/mpsc1_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 44.1 ns ±6.8 | 1,725.4 ns | 10,636.8 ns | 12,434.5 ns | 22.7 M/s | 22.7 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 67.1 ns ±30 | 3,465.8 ns | 10,008.1 ns | 12,747.9 ns | 14.9 M/s | 14.9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 171.7 ns ±10.6 | 6,712.7 ns | 18,568.2 ns | 22,253.3 ns | 5.8 M/s | 5.8 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 184.6 ns ±32 | 7,544.2 ns | 15,524 ns | 15,944.8 ns | 5.4 M/s | 5.4 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 253.5 ns ±20.3 | 14,777.8 ns | 36,959.3 ns | 50,995.5 ns | 3.9 M/s | 3.9 M msg/s |
| std | std · std · t0 · none | 283.2 ns ±24.5 | 12,538.5 ns | 34,727.5 ns | 105,758.3 ns | 3.5 M/s | 3.5 M msg/s |

#### chan/mpsc1_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 19.1 ns ±0.5 | 977.3 ns | 22,786.3 ns | 22,816.6 ns | 52.5 M/s | 52.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 30.2 ns ±2.3 | 1,040.8 ns | 2,943.8 ns | 5,094.2 ns | 33.1 M/s | 33.1 M msg/s |
| std | std · std · t0 · none | 51.5 ns ±4.9 | 2,476.7 ns | 10,465.2 ns | 10,489.2 ns | 19.4 M/s | 19.4 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 51.9 ns ±5.7 | 2,108.5 ns | 5,180.2 ns | 7,387.4 ns | 19.3 M/s | 19.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 54.5 ns ±3.6 | 2,166.7 ns | 6,058.3 ns | 6,517.5 ns | 18.4 M/s | 18.4 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 130.8 ns ±2.7 | 5,241.1 ns | 12,613.6 ns | 12,616.1 ns | 7.6 M/s | 7.6 M msg/s |

#### chan/mpsc2_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 63.3 ns ±1.4 | 2,461.4 ns | 5,922.9 ns | 6,341.8 ns | 15.8 M/s | 15.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 119.8 ns ±33.2 | 6,691.3 ns | 20,146.6 ns | 31,595.6 ns | 8.3 M/s | 8.3 M msg/s |
| std | std · std · t0 · none | 185.4 ns ±12.4 | 7,761.2 ns | 20,590.3 ns | 21,734 ns | 5.4 M/s | 5.4 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 204.9 ns ±20 | 11,271 ns | 37,996.3 ns | 290,094.3 ns | 4.9 M/s | 4.9 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 216.9 ns ±9.9 | 10,399.5 ns | 25,548 ns | 26,229.3 ns | 4.6 M/s | 4.6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 311.2 ns ±24.4 | 9,340 ns | 19,950 ns | 21,901 ns | 3.2 M/s | 3.2 M msg/s |

#### chan/mpsc2_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 25.1 ns ±2.4 | 2,245 ns | 85,167 ns | 128,225.8 ns | 39.9 M/s | 39.9 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 36.6 ns ±3.5 | 1,258.4 ns | 3,250.4 ns | 3,891.6 ns | 27.4 M/s | 27.4 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 40 ns ±17.6 | 1,832.3 ns | 5,821.7 ns | 13,083.4 ns | 25 M/s | 25 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 88.1 ns ±9.6 | 3,079.1 ns | 21,560.4 ns | 24,364.8 ns | 11.4 M/s | 11.4 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 97.5 ns ±2.7 | 4,540.5 ns | 13,500.3 ns | 13,810.9 ns | 10.3 M/s | 10.3 M msg/s |
| std | std · std · t0 · none | 108.3 ns ±14.2 | 5,807.9 ns | 14,194.7 ns | 15,097.4 ns | 9.2 M/s | 9.2 M msg/s |

#### chan/mpsc4_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 125.5 ns ±8.1 | 4,772.8 ns | 37,196.6 ns | 39,067.8 ns | 8 M/s | 8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 178.4 ns ±20.2 | 12,616 ns | 39,451.5 ns | 63,955 ns | 5.6 M/s | 5.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 182.9 ns ±22.2 | 10,590 ns | 49,946.3 ns | 55,621.8 ns | 5.5 M/s | 5.5 M msg/s |
| std | std · std · t0 · none | 243.4 ns ±19 | 13,898.5 ns | 43,348.8 ns | 44,185.3 ns | 4.1 M/s | 4.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 393.9 ns ±81.1 | 10,422 ns | 52,816.8 ns | 54,662.5 ns | 2.5 M/s | 2.5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 507 ns ±33.3 | 11,414 ns | 24,420.8 ns | 28,087.8 ns | 2 M/s | 2 M msg/s |

#### chan/mpsc4_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 19.8 ns ±0.9 | 920.5 ns | 24,932.6 ns | 25,152.6 ns | 50.4 M/s | 50.4 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 25.8 ns ±4 | 1,291.9 ns | 3,645.4 ns | 15,699.5 ns | 38.7 M/s | 38.7 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 42.6 ns ±9.8 | 2,081.8 ns | 5,824.3 ns | 8,941.4 ns | 23.5 M/s | 23.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 81.8 ns ±7.1 | 4,767.3 ns | 25,939.6 ns | 39,798.1 ns | 12.2 M/s | 12.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 144.7 ns ±6 | 9,735.8 ns | 65,192.5 ns | 92,200.5 ns | 6.9 M/s | 6.9 M msg/s |
| std | std · std · t0 · none | 145.8 ns ±9.4 | 12,749 ns | 25,620.5 ns | 36,115.3 ns | 6.9 M/s | 6.9 M msg/s |

#### chan/mpsc8_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 164.7 ns ±22.3 | 6,016.3 ns | 17,202.3 ns | 19,907.3 ns | 6.1 M/s | 6.1 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 203.5 ns ±20 | 8,840.4 ns | 20,663.8 ns | 34,471 ns | 4.9 M/s | 4.9 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 221 ns ±44.1 | 13,940 ns | 73,267.4 ns | 76,511.1 ns | 4.5 M/s | 4.5 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 290.9 ns ±26.2 | 6,970.5 ns | 29,018.1 ns | 149,864.9 ns | 3.4 M/s | 3.4 M msg/s |
| std | std · std · t0 · none | 371.6 ns ±34.5 | 41,501.5 ns | 201,551.9 ns | 217,064.6 ns | 2.7 M/s | 2.7 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 1,607.6 ns ±160.6 | 6,707.6 ns | 34,352 ns | 58,804 ns | 622 K/s | 622 K msg/s |

#### chan/mpsc8_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 22.8 ns ±0.6 | 1,566.9 ns | 30,602.9 ns | 30,955.8 ns | 43.8 M/s | 43.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 24.7 ns ±0.6 | 2,316.3 ns | 8,471.4 ns | 8,635.2 ns | 40.5 M/s | 40.5 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 41.9 ns ±10 | 3,359.6 ns | 9,106.7 ns | 11,094.6 ns | 23.8 M/s | 23.8 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 69.8 ns ±3.8 | 7,269.9 ns | 14,498.5 ns | 18,025.1 ns | 14.3 M/s | 14.3 M msg/s |
| std | std · std · t0 · none | 134.6 ns ±11.5 | 7,500.3 ns | 20,249.3 ns | 25,695.6 ns | 7.4 M/s | 7.4 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 203.3 ns ±8.4 | 7,452.8 ns | 16,399.5 ns | 23,135.9 ns | 4.9 M/s | 4.9 M msg/s |

#### chan/multiplex4

| Implementacja | Metadane | Średni czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 24.2 ns ±1.8 | 1,414.9 ns | 3,336.3 ns | 14,264 ns | 41.3 M/s | 41.3 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 26.4 ns ±1.4 | 1,036.1 ns | 2,883.2 ns | 4,565.5 ns | 37.8 M/s | 37.8 M msg/s |

#### chan/oneshot_rt

| Implementacja | Metadane | Średni czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 225.1 ns ±3.3 | 503 ns | 637.2 ns | 2,719 ns | 4.4 M/s | 4.4 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 240.1 ns ±4.8 | 414.8 ns | 557 ns | 2,627 ns | 4.2 M/s | 4.2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 254.6 ns ±3 | 478.3 ns | 536 ns | 2,502.3 ns | 3.9 M/s | 3.9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 300.1 ns ±3.7 | 526 ns | 626.3 ns | 2,590 ns | 3.3 M/s | 3.3 M msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 418.9 ns ±4.7 | 724.7 ns | 834.7 ns | 3,346.3 ns | 2.4 M/s | 2.4 M msg/s |

#### chan/rt_mpmc4_b100

| Implementacja | Metadane | Średni czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 33.2 ns ±0.8 | 124.5 ns | 142.4 ns | 558.2 ns | 30.1 M/s | 30.1 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 38.6 ns ±0.1 | 220.8 ns | 470.9 ns | 1,485.7 ns | 25.9 M/s | 25.9 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 93.5 ns ±0.5 | 439.6 ns | 2,338.1 ns | 3,914.9 ns | 10.7 M/s | 10.7 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none · tokio mpsc receiver is not cloneable | Nie dotyczy | - | - | - | - | - |

#### chan/rt_mpsc4_b100

| Implementacja | Metadane | Średni czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 29.1 ns ±0.4 | 86.4 ns | 168.1 ns | 517.5 ns | 34.4 M/s | 34.4 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 31.6 ns ±0.5 | 87.3 ns | 379.2 ns | 917 ns | 31.6 M/s | 31.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 35.7 ns ±0.4 | 157.1 ns | 328.5 ns | 1,063.4 ns | 28 M/s | 28 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 84.8 ns ±3.1 | 231.3 ns | 268 ns | 954.3 ns | 11.8 M/s | 11.8 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 89.3 ns ±0.8 | 263.8 ns | 1,122.1 ns | 2,197.5 ns | 11.2 M/s | 11.2 M msg/s |

#### chan/rt_multiplex4

| Implementacja | Metadane | Średni czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 36.9 ns ±0.4 | 131.3 ns | 388.6 ns | 626.2 ns | 27.1 M/s | 27.1 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 47.4 ns ±1.5 | 152.8 ns | 162.8 ns | 662.3 ns | 21.1 M/s | 21.1 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 86.8 ns ±2.4 | 268.8 ns | 288 ns | 1,192.3 ns | 11.5 M/s | 11.5 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 101.4 ns ±0.7 | 647.4 ns | 1,154.8 ns | 2,181.6 ns | 9.9 M/s | 9.9 M msg/s |

#### chan/rt_oneshot

| Implementacja | Metadane | Średni czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 162.6 ns ±2.8 | 176 ns | 183.3 ns | 279 ns | 6.2 M/s | 6.2 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 243 ns ±4.2 | 466.8 ns | 807.6 ns | 2,504.6 ns | 4.1 M/s | 4.1 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 340.7 ns ±13.3 | 631.3 ns | 4,171 ns | 8,105 ns | 2.9 M/s | 2.9 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 657.3 ns ±10.4 | 1,122.5 ns | 1,352.5 ns | 5,821 ns | 1.5 M/s | 1.5 M msg/s |

#### chan/rt_select4_rr

| Implementacja | Metadane | Średni czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 46.5 ns ±1.6 | 193.9 ns | 260.5 ns | 670.3 ns | 21.5 M/s | 21.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 82.8 ns ±2.9 | 373.3 ns | 505.1 ns | 2,257.5 ns | 12.1 M/s | 12.1 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 87.6 ns ±0.8 | 268.8 ns | 667.9 ns | 1,212.3 ns | 11.4 M/s | 11.4 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 100.7 ns ±0.6 | 559.8 ns | 2,061.4 ns | 4,523.5 ns | 9.9 M/s | 9.9 M msg/s |

#### chan/rt_spsc_b100

| Implementacja | Metadane | Średni czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 26.4 ns ±0.8 | 57.7 ns | 77.3 ns | 310.1 ns | 37.8 M/s | 37.8 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 30.7 ns ±0.7 | 93.2 ns | 123.5 ns | 495.2 ns | 32.6 M/s | 32.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 33.1 ns ±0.8 | 124.8 ns | 157.1 ns | 321.5 ns | 30.2 M/s | 30.2 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 77.8 ns ±1.3 | 173.4 ns | 257.4 ns | 1,116.7 ns | 12.8 M/s | 12.8 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 86.9 ns ±0.3 | 259.7 ns | 317.3 ns | 1,378.4 ns | 11.5 M/s | 11.5 M msg/s |

#### chan/select4_bias

| Implementacja | Metadane | Średni czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 76 ns ±4.1 | 3,166.8 ns | 13,412.7 ns | 13,729.8 ns | 13.2 M/s | 13.2 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 112 ns ±7 | 6,197.9 ns | 19,872.4 ns | 20,112.8 ns | 8.9 M/s | 8.9 M msg/s |

#### chan/select4_rand

| Implementacja | Metadane | Średni czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 144.7 ns ±18.2 | 13,462.8 ns | 113,012 ns | 222,592.5 ns | 6.9 M/s | 6.9 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 195.3 ns ±21 | 12,716.3 ns | 38,720 ns | 59,080.8 ns | 5.1 M/s | 5.1 M msg/s |

#### chan/select4_rr

| Implementacja | Metadane | Średni czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 131.6 ns ±27.4 | 4,191.5 ns | 11,286.1 ns | 13,178.5 ns | 7.6 M/s | 7.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 185.7 ns ±6.7 | 11,529.3 ns | 29,285.3 ns | 32,493.5 ns | 5.4 M/s | 5.4 M msg/s |

#### chan/spsc_b100

| Implementacja | Metadane | Średni czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 20.1 ns ±10.1 | 1,147.7 ns | 2,300.7 ns | 2,402.1 ns | 49.7 M/s | 49.7 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 58.2 ns ±11.9 | 3,702.5 ns | 33,388.2 ns | 43,950.7 ns | 17.2 M/s | 17.2 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 64.5 ns ±21.5 | 3,268 ns | 11,932.4 ns | 15,965.6 ns | 15.5 M/s | 15.5 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 185.6 ns ±10.6 | 9,487.8 ns | 34,574.8 ns | 42,125.7 ns | 5.4 M/s | 5.4 M msg/s |
| std | std · std · t0 · none | 261.1 ns ±15 | 11,912.3 ns | 23,258.5 ns | 24,693.8 ns | 3.8 M/s | 3.8 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 313.7 ns ±29.8 | 12,914.3 ns | 32,107.8 ns | 40,941.8 ns | 3.2 M/s | 3.2 M msg/s |

#### chan/spsc_one

| Implementacja | Metadane | Średni czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 207.9 ns ±31.6 | 12,936.2 ns | 54,257.6 ns | 86,680.6 ns | 4.8 M/s | 4.8 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 401.9 ns ±34.5 | 20,027.3 ns | 72,987 ns | 1.5 ms | 2.5 M/s | 2.5 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 433.8 ns ±23.2 | 14,096.7 ns | 33,138.7 ns | 47,786.7 ns | 2.3 M/s | 2.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 451.6 ns ±73.2 | 35,219.3 ns | 125,405.3 ns | 157,849.3 ns | 2.2 M/s | 2.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 8,709.7 ns ±619.3 | 42,260 ns | 115,016 ns | 250,049 ns | 114.8 K/s | 114.8 K msg/s |
| std | std · std · t0 · none | 26,286.8 ns ±1,564 | 34,736 ns | 80,170 ns | 83,287 ns | 38 K/s | 38 K msg/s |

#### chan/spsc_unbounded

| Implementacja | Metadane | Średni czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 18.6 ns ±1.1 | 790.9 ns | 10,252.6 ns | 66,846.1 ns | 53.8 M/s | 53.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 22 ns ±2 | 803.5 ns | 27,088.4 ns | 27,422.7 ns | 45.5 M/s | 45.5 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 38.1 ns ±12.2 | 1,840.9 ns | 7,373.9 ns | 8,007.6 ns | 26.3 M/s | 26.3 M msg/s |
| std | std · std · t0 · none | 40 ns ±3.1 | 1,960 ns | 7,330.6 ns | 8,106.8 ns | 25 M/s | 25 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 55.2 ns ±7 | 2,849 ns | 37,338.9 ns | 39,744.5 ns | 18.1 M/s | 18.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 121.3 ns ±10.4 | 5,081.7 ns | 19,439.8 ns | 23,569.9 ns | 8.2 M/s | 8.2 M msg/s |

#### chan/wg10k

| Implementacja | Metadane | Średni czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio-chan-inline | hio_chan 0.1 · bench-hiochan · t0 · none | 55,089.7 ns ±132.2 | 5.4 ns | 8.6 ns | 8.7 ns | 18.2 K/s | - |
| crossfire-inline | crossfire 3.1 · bench-chan · t0 · none | 57,446.2 ns ±171 | 5.6 ns | 9 ns | 420.7 ns | 17.4 K/s | - |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 113,868.7 ns ±285.3 | 11.2 ns | 13.9 ns | 14.2 ns | 8.8 K/s | - |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 129,340.6 ns ±652.2 | 12.2 ns | 15.5 ns | 15.8 ns | 7.7 K/s | - |

#### dns/cache_hit

| Implementacja | Metadane | Średni czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| tokio-table | tokio 1.54 · bench-dns · t1 · epoll | 15.3 ns ±1 | 15.8 ns | 15.8 ns | 50.1 ns | 65.3 M/s | - |
| hio | hio_dns 0.1 · bench-dns · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 54.8 ns ±0.3 | 58 ns | 251 ns | 1,451.7 ns | 18.2 M/s | - |

#### dns/codec_decode_reply_a4

| Implementacja | Metadane | Średni czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 146.5 ns ±4.1 | 156 ns | 191.7 ns | 204.6 ns | 6.8 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 851.9 ns ±16.1 | 791.5 ns | 1,127 ns | 1,262 ns | 1.2 M/s | - |

#### dns/codec_encode_query

| Implementacja | Metadane | Średni czas operacji | P50 | P99 | P999 | Przepustowość | Metryka wtórna |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 32.9 ns ±0.3 | 32.6 ns | 33.6 ns | 40.7 ns | 30.4 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 477.8 ns ±25.5 | 514.3 ns | 1,292.3 ns | 1,446.3 ns | 2.1 M/s | - |

#### dns/local_udp_query

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźniki drugorzędne |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 49,659.3 ns ±2,378.7 | 48,661 ns | 275,376 ns | 539,292 ns | 20.1 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · epoll | 58,754.3 ns ±2,518.1 | 63,319 ns | 228,869 ns | 332,313 ns | 17 K/s | - |

#### dns/singleflight_64

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźniki drugorzędne |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 101,883.7 ns ±10,140.9 | 1,329.2 ns | 9,368.8 ns | 9,537.3 ns | 9.8 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · epoll | 908,270.5 ns ±57,354.3 | 12,671.6 ns | 20,505.5 ns | 21,663.3 ns | 1.1 K/s | - |

#### fs/direct_rand_4k

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźniki drugorzędne |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · direct · balanced / page 4096B / interrupt / sq 256 / blk 8 | 120,956.9 ns ±10,951.5 | 141,656 ns | 198,312 ns | 199,424 ns | 8.3 K/s | 33.9 MB/s |

#### fs/direct_rand_4k_qd16

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźniki drugorzędne |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · direct · balanced / page 4096B / interrupt / sq 256 / blk 8 | 308,625.8 ns ±22,358 | 393,659 ns | 1.8 ms | 1.8 ms | 3.2 K/s | 212.3 MB/s |

#### fs/direct_rand_write_4k

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźniki drugorzędne |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · direct · balanced / page 4096B / interrupt / sq 256 / blk 8 | 150,574.1 ns ±7,048.1 | 149,871 ns | 293,811 ns | 453,631 ns | 6.6 K/s | 27.2 MB/s |

#### fs/open_close

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźniki drugorzędne |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 1,312 ns ±12.5 | 3,607 ns | 13,065 ns | 33,283 ns | 762.2 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 1,888.8 ns ±36.4 | 4,668 ns | 38,271 ns | 55,855 ns | 529.4 K/s | - |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 2,540 ns ±88.3 | 4,598 ns | 26,199 ns | 29,566 ns | 393.7 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 37,027.3 ns ±2,816.7 | 45,265 ns | 285,114 ns | 290,093 ns | 27 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 39,756.7 ns ±4,057.2 | 50,264 ns | 115,587 ns | 139,813 ns | 25.2 K/s | - |

#### fs/rand_read_4k

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźniki drugorzędne |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 862.3 ns ±50.3 | 1,903.5 ns | 11,792 ns | 22,467.5 ns | 1.2 M/s | 4.8 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 1,215.2 ns ±45.5 | 4,338 ns | 22,432 ns | 33,943 ns | 822.9 K/s | 3.4 GB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 1,415.8 ns ±46.5 | 6,102 ns | 32,861 ns | 51,256 ns | 706.3 K/s | 2.9 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 74,588.4 ns ±5,673.6 | 99,817 ns | 238,888 ns | 238,998 ns | 13.4 K/s | 54.9 MB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 174,635.1 ns ±5,716.8 | 163,086 ns | 303,589 ns | 319,209 ns | 5.7 K/s | 23.5 MB/s |

#### fs/seq_read_1m

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźniki drugorzędne |
|---|---|---|---|---|---|---|---|
| compio | compio 0.19 · bench-compio · t1 · io_uring | 15.8 ms ±179,897 | 15.8 ms | 17.9 ms | 17.9 ms | 0.1 K/s | 4.2 GB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 16.3 ms ±380,855 | 16.3 ms | 17.3 ms | 17.3 ms | 0.1 K/s | 4.1 GB/s |
| std | std · std · t0 · thread | 16.7 ms ±438,464 | 16.7 ms | 19.1 ms | 19.1 ms | 0.1 K/s | 4 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 17.7 ms ±473,268 | 17.7 ms | 26.5 ms | 26.5 ms | 0.1 K/s | 3.8 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 31.1 ms ±5,553,206 | 31.1 ms | 38.4 ms | 38.4 ms | 0 K/s | 2.2 GB/s |

#### fs/seq_write_1m

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźniki drugorzędne |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 45.3 ms ±1,137,855 | 45.3 ms | 48.2 ms | 48.2 ms | 0 K/s | 1.5 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 46.4 ms ±2,353,365 | 46.4 ms | 55.8 ms | 55.8 ms | 0 K/s | 1.4 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 47.6 ms ±3,268,661 | 47.6 ms | 88.7 ms | 88.7 ms | 0 K/s | 1.4 GB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 48.8 ms ±1,134,419 | 48.8 ms | 57.2 ms | 57.2 ms | 0 K/s | 1.4 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 69.3 ms ±3,850,343 | 69.3 ms | 109.5 ms | 109.5 ms | 0 K/s | 969 MB/s |

#### fs/writev_batch

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźniki drugorzędne |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 6,865 ns ±246 | 301,585 ns | 956,625 ns | 1.5 ms | 145.7 K/s | 2.4 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 7,390.8 ns ±386.9 | 264,938 ns | 757,361 ns | 2.1 ms | 135.3 K/s | 2.2 GB/s |
| std | std · std · t0 · thread | 8,310.8 ns ±765.2 | 580,218 ns | 2.5 ms | 4 ms | 120.3 K/s | 2 GB/s |

#### mock/chaos_echo_4k

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźniki drugorzędne |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 6,627.3 ns ±127.9 | 6,803 ns | 11,962 ns | 29,576 ns | 150.9 K/s | 618 MB/s |

#### mock/tcp_echo_4k

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźniki drugorzędne |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 6,223.8 ns ±201.1 | 5,470 ns | 11,461 ns | 29,355 ns | 160.7 K/s | 658.1 MB/s |

#### mock/wake_storm

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźniki drugorzędne |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 12.2 ns ±0.2 | 12.3 ns | 12.5 ns | 13.8 ns | 81.9 M/s | - |

#### net/tcp_conn_rate

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźniki drugorzędne |
|---|---|---|---|---|---|---|---|
| compio | compio 0.19 · bench-compio · t1 · io_uring | 63,775.4 ns ±3,117.7 | 69,620 ns | 182,963 ns | 240,672 ns | 15.7 K/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 63,810.9 ns ±2,677.5 | 66,915 ns | 236,143 ns | 534,903 ns | 15.7 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 70,270.3 ns ±2,097.9 | 182,883 ns | 313,658 ns | 474,530 ns | 14.2 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 71,058.4 ns ±2,341.3 | 79,139 ns | 217,418 ns | 306,235 ns | 14.1 K/s | - |
| std | std · std · t0 · thread | 98,256.5 ns ±8,297.3 | 192,040 ns | 388,368 ns | 413,787 ns | 10.2 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 122,492.3 ns ±5,780.2 | 107,953 ns | 284,463 ns | 361,909 ns | 8.2 K/s | - |

#### net/tcp_echo_64b

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźniki drugorzędne |
|---|---|---|---|---|---|---|---|
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 9,741.6 ns ±244.6 | 71,103 ns | 213,822 ns | 532,228 ns | 102.7 K/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 9,829.2 ns ±378.8 | 74,189 ns | 237,795 ns | 580,709 ns | 101.7 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 10,710.1 ns ±276.4 | 92,363 ns | 187,211 ns | 386,174 ns | 93.4 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 12,238.9 ns ±330.8 | 144,782 ns | 442,589 ns | 470,834 ns | 81.7 K/s | - |
| std | std · std · t0 · thread | 41,906 ns ±3,522.4 | 370,956 ns | 839,726 ns | 933,121 ns | 23.9 K/s | - |
| hio-napi | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / napi / busy 50us / cap napi / sq 256 / blk 8 | 47,908 ns ±3,313.8 | 37,440 ns | 83,897 ns | 93,024 ns | 20.9 K/s | - |
| hio-latency | hio_net 0.1 · bench · t1 · io_uring · latency / page 4096B / sq_poll 1000us / cap sqpoll / sq 256 / blk 8 | 50,296.1 ns ±3,735.3 | 46,397 ns | 105,698 ns | 120,707 ns | 19.9 K/s | - |
| hio-throughput | hio_net 0.1 · bench · t1 · io_uring · throughput / page 4096B / interrupt / sq 512 / blk 8 | 50,496.1 ns ±2,656.9 | 31,119 ns | 90,902 ns | 112,472 ns | 19.8 K/s | - |
| hio-lowmem | hio_net 0.1 · bench · t1 · io_uring · low_memory / page 4096B / interrupt / sq 128 / blk 4 | 52,103.5 ns ±3,414.4 | 46,727 ns | 133,750 ns | 185,508 ns | 19.2 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 52,405.1 ns ±2,243.7 | 39,835 ns | 76,985 ns | 77,946 ns | 19.1 K/s | - |

#### net/tcp_echo_mesh

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźniki drugorzędne |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · io_uring | 87,435.8 ns ±4,599.2 | 528,842 ns | 758,102.3 ns | 799,900.5 ns | 11.4 K/s | - |
| std | std · std · t0 · thread · multi-core mesh row is implemented for hio only | Nie dotyczy | - | - | - | - | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll · multi-core mesh row is implemented for hio only | Nie dotyczy | - | - | - | - | - |
| smol | smol 2.0 · bench-smol · t1 · epoll · multi-core mesh row is implemented for hio only | Nie dotyczy | - | - | - | - | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · multi-core mesh row is implemented for hio only | Nie dotyczy | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · multi-core mesh row is implemented for hio only | Nie dotyczy | - | - | - | - | - |

#### net/tcp_echo_multi_64

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźniki drugorzędne |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 179,635.5 ns ±10,180.5 | 159,258.9 ns | 219,192.1 ns | 227,946.2 ns | 5.6 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 558,363.6 ns ±127,536.8 | 6,587.5 ns | 20,517.9 ns | 21,040.1 ns | 1.8 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 674,920.1 ns ±21,786 | 62,406.6 ns | 98,334.2 ns | 103,198.9 ns | 1.5 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 1.1 ms ±99,167.7 | 60,816.9 ns | 91,181.7 ns | 94,794.5 ns | 0.9 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scene not implemented for compio | Nie dotyczy | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scene not implemented for monoio | Nie dotyczy | - | - | - | - | - |

#### net/tcp_pipe_64k

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźniki drugorzędne |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 22.1 ms ±1,267,408 | 22.1 ms | 29 ms | 29 ms | 0 K/s | 3 GB/s |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 22.7 ms ±972,544 | 22.7 ms | 25 ms | 25 ms | 0 K/s | 3 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 26.9 ms ±1,600,363 | 26.9 ms | 31.9 ms | 31.9 ms | 0 K/s | 2.5 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 28.4 ms ±2,068,662 | 28.4 ms | 39.3 ms | 39.3 ms | 0 K/s | 2.4 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 29.9 ms ±1,768,679 | 29.9 ms | 46.3 ms | 46.3 ms | 0 K/s | 2.2 GB/s |
| std | std · std · t0 · thread | 31.1 ms ±957,777 | 31.1 ms | 42.8 ms | 42.8 ms | 0 K/s | 2.2 GB/s |

#### net/tcp_proxy_4k

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 24,637.2 ns ±888.9 | 122,159 ns | 222,347 ns | 226,806 ns | 40.6 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 29,394.6 ns ±1,105.5 | 166,202 ns | 348,704 ns | 475,273 ns | 34 K/s | - |
| std | std · std · t0 · thread | 104,112.6 ns ±6,800.1 | 395,161 ns | 842,010 ns | 1 ms | 9.6 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 139,476.3 ns ±4,541.5 | 119,103 ns | 197,611 ns | 989,547 ns | 7.2 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scena nie zaimplementowana dla compio | Nie dotyczy | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scena nie zaimplementowana dla monoio | Nie dotyczy | - | - | - | - | - |

#### net/udp_batch_64

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 397,330.4 ns ±35,526.4 | 7,004.4 ns | 12,116.8 ns | 12,289.3 ns | 2.5 K/s | 161.1 K msg/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 415,324.1 ns ±7,124.4 | 6,601 ns | 9,289.9 ns | 9,404.4 ns | 2.4 K/s | 154.1 K msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 426,081.5 ns ±12,454.7 | 7,013.8 ns | 12,006 ns | 12,027.4 ns | 2.3 K/s | 150.2 K msg/s |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 555,102.1 ns ±43,489.8 | 9,942.7 ns | 12,288.4 ns | 12,335.5 ns | 1.8 K/s | 115.3 K msg/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scena nie zaimplementowana dla compio | Nie dotyczy | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scena nie zaimplementowana dla monoio | Nie dotyczy | - | - | - | - | - |

#### net/udp_managed_64

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| hio-classic | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 266,659.9 ns ±21,420.3 | 6,406.7 ns | 40,511.3 ns | 63,359.8 ns | 3.8 K/s | 120 K msg/s |
| hio-managed | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 281,404.9 ns ±26,235.3 | 7,716.4 ns | 10,761.1 ns | 13,160.3 ns | 3.6 K/s | 113.7 K msg/s |

#### net/udp_pingpong

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 8,575.2 ns ±214.4 | 18,615 ns | 73,407 ns | 98,475 ns | 116.6 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 9,941.4 ns ±173.4 | 21,009 ns | 64,931 ns | 84,699 ns | 100.6 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 10,328.9 ns ±429.7 | 30,968 ns | 104,306 ns | 155,542 ns | 96.8 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 11,002.3 ns ±220.1 | 60,664 ns | 188,473 ns | 188,915 ns | 90.9 K/s | - |
| std | std · std · t0 · thread | 43,176.9 ns ±2,801 | 174,728 ns | 685,685 ns | 1.2 ms | 23.2 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 47,357.6 ns ±2,238.8 | 30,147 ns | 68,880 ns | 114,505 ns | 21.1 K/s | - |

#### net/uds_echo_64k

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 12.7 ms ±448,651 | 12.7 ms | 13.3 ms | 13.3 ms | 0.1 K/s | 5.3 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 12.7 ms ±433,544 | 12.7 ms | 14.5 ms | 14.5 ms | 0.1 K/s | 5.3 GB/s |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 13.2 ms ±483,397 | 13.2 ms | 14.4 ms | 14.4 ms | 0.1 K/s | 5.1 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 18.6 ms ±562,896 | 18.6 ms | 20.2 ms | 20.2 ms | 0.1 K/s | 3.6 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 19.5 ms ±702,377 | 19.5 ms | 21.6 ms | 21.6 ms | 0.1 K/s | 3.4 GB/s |
| std | std · std · t0 · thread | 80.6 ms ±14,577,387 | 80.6 ms | 192.8 ms | 192.8 ms | 0 K/s | 832.7 MB/s |

#### queue/mpmc_round_b1024

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 11.6 ns ±0 | 11.6 ns | 14 ns | 17.9 ns | 86.4 M/s | 86.4 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 11.8 ns ±0.1 | 11.3 ns | 17.6 ns | 97.6 ns | 84.6 M/s | 84.6 M msg/s |

#### queue/mpmc_seg_round

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 28.6 ns ±0.1 | 28.3 ns | 28.9 ns | 32.6 ns | 35 M/s | 35 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 32.6 ns ±0.2 | 32.6 ns | 33 ns | 36.5 ns | 30.7 M/s | 30.7 M msg/s |

#### queue/mpmc_seg_xthread4

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 2.1 ms ±322,777 | 2.1 ms | 3.1 ms | 3.1 ms | 0.5 K/s | 30.8 M msg/s |
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 3.1 ms ±237,154 | 3.1 ms | 4.2 ms | 4.2 ms | 0.3 K/s | 21.5 M msg/s |

#### queue/mpmc_xthread4_b1024

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 3.3 ms ±704,351 | 3.3 ms | 5.4 ms | 5.4 ms | 0.3 K/s | 19.9 M msg/s |
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 8.2 ms ±2,717,778 | 8.2 ms | 16.4 ms | 16.4 ms | 0.1 K/s | 8 M msg/s |

#### queue/one_round

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| hio-one | hio_queue 0.1 · default · t0 · none | 1.7 ns ±0 | 1.6 ns | 1.6 ns | 1.9 ns | 576.7 M/s | 576.7 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 11.3 ns ±0.1 | 11.4 ns | 13.1 ns | 13.4 ns | 88.3 M/s | 88.3 M msg/s |

#### queue/spsc_round_b1024

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 4.1 ns ±0.1 | 4.1 ns | 6.6 ns | 7.5 ns | 245.4 M/s | 245.4 M msg/s |
| hio-spsc | hio_queue 0.1 · default · t0 · none | 4.8 ns ±0.1 | 5.8 ns | 5.9 ns | 6.5 ns | 207.5 M/s | 207.5 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 11.2 ns ±0 | 11.4 ns | 12.9 ns | 58.2 ns | 88.9 M/s | 88.9 M msg/s |

#### queue/spsc_seg_round

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 3.6 ns ±0.1 | 3.4 ns | 3.7 ns | 34.9 ns | 275.6 M/s | 275.6 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 32.4 ns ±0.1 | 32.6 ns | 35.2 ns | 36.2 ns | 30.9 M/s | 30.9 M msg/s |

#### queue/spsc_seg_xthread

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 1.1 ms ±68,458 | 1.1 ms | 3.4 ms | 3.4 ms | 0.9 K/s | 57.5 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 3.7 ms ±311,665 | 3.7 ms | 4.2 ms | 4.2 ms | 0.3 K/s | 17.6 M msg/s |

#### queue/spsc_xthread_b1024

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 729,347 ns ±75,994 | 729,347 ns | 1.4 ms | 1.4 ms | 1.4 K/s | 89.9 M msg/s |
| hio-spsc | hio_queue 0.1 · default · t0 · none | 1.6 ms ±198,702 | 1.6 ms | 2.2 ms | 2.2 ms | 0.6 K/s | 41.7 M msg/s |
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 1.6 ms ±296,496 | 1.6 ms | 2.4 ms | 2.4 ms | 0.6 K/s | 41.3 M msg/s |

#### req/http_body_64k

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 72,640.6 ns ±4,255.5 | 1.1 ms | 1.4 ms | 1.5 ms | 13.8 K/s | 902.2 MB/s |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 85,570.3 ns ±6,089.4 | 1.1 ms | 1.6 ms | 1.9 ms | 11.7 K/s | 765.9 MB/s |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 106,138.8 ns ±6,693.9 | 1.1 ms | 1.3 ms | 1.3 ms | 9.4 K/s | 617.5 MB/s |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 108,998.3 ns ±10,739.1 | 896,511 ns | 2 ms | 2.1 ms | 9.2 K/s | 601.3 MB/s |

#### req/http_concurrent_16

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 9,990.4 ns ±285.6 | 92,156.6 ns | 127,802.3 ns | 169,634.5 ns | 100.1 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 13,506.8 ns ±332.5 | 80,689.5 ns | 124,263.1 ns | 137,802.3 ns | 74 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 15,798.6 ns ±904.4 | 96,509.1 ns | 155,373.9 ns | 155,940 ns | 63.3 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 26,962.1 ns ±987.3 | 122,471.7 ns | 193,663.9 ns | 199,017.7 ns | 37.1 K/s | - |

#### req/http_keepalive

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 58,137.7 ns ±1,929.6 | 1.2 ms | 1.5 ms | 1.9 ms | 17.2 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 58,917.1 ns ±2,509.5 | 1.1 ms | 1.3 ms | 1.4 ms | 17 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 59,304.8 ns ±2,490.7 | 1.1 ms | 1.6 ms | 2 ms | 16.9 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 77,936.3 ns ±2,963.2 | 911,380 ns | 1.5 ms | 1.6 ms | 12.8 K/s | - |

#### req/https_keepalive

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 61,778.8 ns ±1,854.8 | 1.1 ms | 2.1 ms | 2.1 ms | 16.2 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 68,734.5 ns ±4,230.8 | 1.4 ms | 11.5 ms | 25.2 ms | 14.5 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 73,603.1 ns ±4,541.8 | 1.1 ms | 2.5 ms | 2.6 ms | 13.6 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 84,659.4 ns ±4,324.2 | 1.1 ms | 2.1 ms | 2.6 ms | 11.8 K/s | - |

#### signal/recv_one

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| hio | hio_signal 0.1 · bench-signal · t1 · io_uring | 1,713.3 ns ±31.4 | 2,174 ns | 4,197 ns | 12,513 ns | 583.7 K/s | - |
| tokio | tokio 1.54 · bench-signal · t1 · epoll | 4,406 ns ±116.6 | 3,938 ns | 5,661 ns | 24,947 ns | 227 K/s | - |

#### slab/dense_insert_remove

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 2.8 ns ±0.1 | 3.2 ns | 4.1 ns | 40.7 ns | 354.6 M/s | - |
| hio-dense | hio_slab 0.1 · default · t0 · none | 5.4 ns ±0 | 5.3 ns | 6.2 ns | 6.3 ns | 185.5 M/s | - |

#### slab/dense_lookup_hot

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 1.2 ns ±0 | 1.2 ns | 1.8 ns | 2.2 ns | 837.8 M/s | - |
| hio-dense | hio_slab 0.1 · default · t0 · none | 1.2 ns ±0 | 1.4 ns | 1.9 ns | 2 ns | 809.3 M/s | - |

#### slab/gen_insert_remove

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźniki wtórne |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 2.8 ns ±0.1 | 2.6 ns | 3.4 ns | 3.4 ns | 358.1 M/s | - |
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 3.1 ns ±0 | 2.6 ns | 2.6 ns | 3.5 ns | 317.7 M/s | - |
| hio-gen | hio_slab 0.1 · default · t0 · none | 6.7 ns ±0.3 | 6.1 ns | 9.6 ns | 10.8 ns | 148.7 M/s | - |

#### slab/gen_lookup_hot

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 1.1 ns ±0 | 1.1 ns | 1.1 ns | 1.4 ns | 876.2 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 1.2 ns ±0 | 1.2 ns | 1.6 ns | 23.5 ns | 828.9 M/s | - |
| hio-gen | hio_slab 0.1 · default · t0 · none | 1.5 ns ±0 | 1.4 ns | 1.4 ns | 1.7 ns | 645.3 M/s | - |

#### slab/insert_remove

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 2.8 ns ±0.1 | 2.6 ns | 2.6 ns | 3 ns | 356.6 M/s | - |
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 3.2 ns ±0.1 | 3.3 ns | 4.1 ns | 26.8 ns | 311.1 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 8.8 ns ±0.2 | 8.3 ns | 8.4 ns | 8.4 ns | 113.6 M/s | - |

#### slab/lookup_hot

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 1.1 ns ±0 | 1.1 ns | 1.1 ns | 1.4 ns | 892.5 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 1.3 ns ±0.1 | 1.2 ns | 1.4 ns | 1.5 ns | 757.5 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 2.3 ns ±0.1 | 2.1 ns | 3.1 ns | 27.3 ns | 440 M/s | - |

#### spawn/blocking_batch64

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · io_uring | 124,655.8 ns ±9,276.8 | 1,608 ns | 6,990.3 ns | 7,155.5 ns | 8 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 401,165.9 ns ±56,144 | 9,146.5 ns | 22,185.2 ns | 24,436.9 ns | 2.5 K/s | - |

#### spawn/blocking_round

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · io_uring | 21,929.4 ns ±2,053.3 | 12,734 ns | 46,787 ns | 53,871 ns | 45.6 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 35,870.3 ns ±3,576 | 22,953 ns | 53,510 ns | 186,250 ns | 27.9 K/s | - |

#### spawn/done

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 81.3 ns ±1.8 | 89.4 ns | 114.8 ns | 171.1 ns | 12.3 M/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 148.4 ns ±5 | 136 ns | 216.1 ns | 227.6 ns | 6.7 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 202.1 ns ±2.5 | 372.6 ns | 2,047.8 ns | 3,386.2 ns | 4.9 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 222.2 ns ±4.7 | 256.4 ns | 434.8 ns | 472.8 ns | 4.5 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 388.3 ns ±1.9 | 561 ns | 1,209 ns | 3,479.7 ns | 2.6 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 31,379.8 ns ±2,218.7 | 32,050 ns | 73,097 ns | 77,225 ns | 31.9 K/s | - |

#### spawn/many_batch

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 4,289.1 ns ±96.6 | 67.3 ns | 316.1 ns | 317.3 ns | 233.1 K/s | - |
| hio | hio 0.1 · default · t1 · hio_exec | 5,625.8 ns ±216 | 80 ns | 105.8 ns | 106.3 ns | 177.8 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 6,497 ns ±296 | 87.8 ns | 349.4 ns | 387 ns | 153.9 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 13,575.8 ns ±226.5 | 217.9 ns | 373 ns | 431.6 ns | 73.7 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 14,617.1 ns ±171.6 | 230.3 ns | 498.4 ns | 532.9 ns | 68.4 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 41,505 ns ±4,674.4 | 1,251.4 ns | 2,013.3 ns | 2,586.9 ns | 24.1 K/s | - |

#### spawn/remote_wake

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-mesh | hio-mesh · t1 · none | 39,033.8 ns ±3,915.6 | 10,550 ns | 45,285 ns | 46,106 ns | 25.6 K/s | - |

#### spawn/yield_rt

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 26.3 ns ±0.3 | 31.1 ns | 251.7 ns | 446.7 ns | 38 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 33.3 ns ±0.6 | 42.4 ns | 49.1 ns | 151.9 ns | 30.1 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 63.1 ns ±0.5 | 98.9 ns | 115.2 ns | 324.4 ns | 15.9 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 127.2 ns ±3.9 | 164.1 ns | 210.4 ns | 214.1 ns | 7.9 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 398.2 ns ±6.5 | 688 ns | 3,607 ns | 5,453.7 ns | 2.5 M/s | - |

#### sync/gate_round

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 0.7 ns ±0 | 0.8 ns | 0.9 ns | 4.9 ns | 1,517.3 M/s | - |

#### sync/mpsc_pair

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 18.1 ns ±0.2 | 23.4 ns | 58.5 ns | 97 ns | 55.1 M/s | 55.1 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 84.4 ns ±1.1 | 232.9 ns | 765.6 ns | 1,183.1 ns | 11.8 M/s | 11.8 M msg/s |

#### sync/mutex_lock

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 5.8 ns ±0.2 | 6.1 ns | 8.2 ns | 28.4 ns | 171.8 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 42.7 ns ±0.2 | 79.7 ns | 214.2 ns | 615.8 ns | 23.4 M/s | - |

#### sync/notify_pingpong

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 80.8 ns ±1.1 | 92.5 ns | 100.2 ns | 245.1 ns | 12.4 M/s | 12.4 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 204.4 ns ±3.7 | 488.8 ns | 567 ns | 3,256.2 ns | 4.9 M/s | 4.9 M msg/s |

#### sync/oneshot_rt

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 26.7 ns ±0.4 | 28.2 ns | 29.3 ns | 136.3 ns | 37.5 M/s | 37.5 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 45.4 ns ±0.2 | 83.7 ns | 204.3 ns | 527.1 ns | 22 M/s | 22 M msg/s |

#### sync/rwlock_read

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 6.1 ns ±0.1 | 6.7 ns | 30.7 ns | 105.6 ns | 165.3 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 38.6 ns ±0.2 | 91.3 ns | 117.9 ns | 599.2 ns | 25.9 M/s | - |

#### sync/rwlock_write

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 5.4 ns ±0.1 | 8 ns | 8.9 ns | 32.5 ns | 183.6 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 40 ns ±0.9 | 74.5 ns | 80.2 ns | 495.3 ns | 25 M/s | - |

#### sync/sem_round

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 7.6 ns ±0.5 | 8.3 ns | 36.4 ns | 114.8 ns | 131.6 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 42.4 ns ±0.1 | 90.6 ns | 237.1 ns | 669.6 ns | 23.6 M/s | - |

#### timer/arm_cancel

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 29.1 ns ±0.4 | 30.3 ns | 214.7 ns | 318.6 ns | 34.4 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 106.7 ns ±2.5 | 102.2 ns | 222.4 ns | 228.5 ns | 9.4 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 140.6 ns ±1.8 | 239.2 ns | 2,157.9 ns | 3,272.4 ns | 7.1 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 291.2 ns ±4.1 | 513.5 ns | 693.8 ns | 1,237.3 ns | 3.4 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 411.5 ns ±59.5 | 297.3 ns | 444 ns | 1,543 ns | 2.4 M/s | - |

#### timer/fire_batch

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| compio | compio 0.19 · bench-compio · t1 · io_uring | 77,526.1 ns ±1,434.8 | 1,140.7 ns | 1,678.8 ns | 1,818.4 ns | 12.9 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 83,814.3 ns ±2,036.4 | 1,350 ns | 3,957.4 ns | 3,967 ns | 11.9 K/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 1.1 ms ±13,964 | 16,387.1 ns | 32,809.2 ns | 33,490.6 ns | 0.9 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 1.2 ms ±18,062.3 | 18,461 ns | 21,287.3 ns | 21,645.1 ns | 0.8 K/s | - |

#### timer/fire_batch_virtual

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 77,729.1 ns ±1,832.8 | 97.6 ns | 131.4 ns | 138 ns | 12.9 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 411,836.4 ns ±5,791 | 414.1 ns | 494.2 ns | 496.6 ns | 2.4 K/s | - |

#### timer/timeout_ready

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| compio | compio 0.19 · bench-compio · t1 · io_uring | 6 ns ±0.1 | 6 ns | 10.6 ns | 11.4 ns | 168 M/s | - |
| hio | hio 0.1 · default · t1 · hio_exec | 11.6 ns ±0.3 | 12.2 ns | 18 ns | 42.7 ns | 86.6 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 47.7 ns ±0.5 | 73.5 ns | 397.9 ns | 450.4 ns | 21 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 53 ns ±0.3 | 104.4 ns | 255.2 ns | 568.9 ns | 18.9 M/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 59.5 ns ±0.8 | 67.2 ns | 80.8 ns | 146.2 ns | 16.8 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 92.1 ns ±0.4 | 127.5 ns | 152.1 ns | 445.4 ns | 10.9 M/s | - |

#### tls/echo_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 62,333.4 ns ±2,686.8 | 61,195 ns | 143,109 ns | 154,991 ns | 16 K/s | - |
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 77,234 ns ±3,921.7 | 64,932 ns | 129,323 ns | 130,555 ns | 12.9 K/s | - |

#### tls/handshake_full

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 552,670.1 ns ±17,211.1 | 625,182 ns | 845,276 ns | 845,546 ns | 1.8 K/s | - |
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 575,420.9 ns ±16,033.7 | 693,360 ns | 1.2 ms | 1.3 ms | 1.7 K/s | - |

#### tls/handshake_resume

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 547,423.8 ns ±15,680.7 | 575,229 ns | 715,021 ns | 721,694 ns | 1.8 K/s | - |
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 586,453.2 ns ±15,745.3 | 830,709 ns | 1.5 ms | 2.1 ms | 1.7 K/s | - |

#### tls/pipe_64k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 14.4 ms ±705,243 | 14.4 ms | 19.8 ms | 19.8 ms | 0.1 K/s | 1.2 GB/s |
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 220.4 ms ±7,343,846 | 220.4 ms | 636.6 ms | 636.6 ms | 0 K/s | 76.1 MB/s |

### winyx (windows/x86_64, 8 wątków)

Identyfikator `0bee0782382d4b10`

#### buf/alloc_free_1m

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio-aligned | hio_buf 0.1 · default · t0 · none | 8,618.4 ns ±164.2 | 8,000 ns | 21,600 ns | 46,000 ns | 116 K/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 8,829.5 ns ±184.6 | 7,500 ns | 21,000 ns | 36,800 ns | 113.3 K/s | - |
| vec | std · std · t0 · none | 8,831.5 ns ±218.6 | 8,400 ns | 13,600 ns | 14,500 ns | 113.2 K/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 8,935.7 ns ±56.5 | 11,900 ns | 39,100 ns | 46,900 ns | 111.9 K/s | - |

#### buf/alloc_free_4k

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio-aligned | hio_buf 0.1 · default · t0 · none | 38.3 ns ±0.9 | 40.7 ns | 40.7 ns | 44.4 ns | 26.1 M/s | - |
| vec | std · std · t0 · none | 38.3 ns ±1.1 | 37 ns | 40.7 ns | 40.7 ns | 26.1 M/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 39.8 ns ±1.3 | 42.3 ns | 42.3 ns | 42.3 ns | 25.1 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 41.2 ns ±0.8 | 36 ns | 40 ns | 44 ns | 24.3 M/s | - |

#### buf/alloc_free_64b

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio-aligned | hio_buf 0.1 · default · t0 · none | 38.1 ns ±0.8 | 40.7 ns | 44.4 ns | 48.1 ns | 26.2 M/s | - |
| vec | std · std · t0 · none | 38.5 ns ±1.4 | 38.5 ns | 42.3 ns | 42.3 ns | 26 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 39.7 ns ±1 | 38.5 ns | 42.3 ns | 230.8 ns | 25.2 M/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 41.9 ns ±1.7 | 41.7 ns | 75 ns | 925 ns | 23.8 M/s | - |

#### buf/alloc_free_64k

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio-aligned | hio_buf 0.1 · default · t0 · none | 129.2 ns ±3.2 | 137.5 ns | 137.5 ns | 137.5 ns | 7.7 M/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 147.1 ns ±2.5 | 157.1 ns | 157.1 ns | 171.4 ns | 6.8 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 149.7 ns ±6.9 | 157.1 ns | 171.4 ns | 185.7 ns | 6.7 M/s | - |
| vec | std · std · t0 · none | 158 ns ±0.8 | 142.9 ns | 157.1 ns | 157.1 ns | 6.3 M/s | - |

#### buf/clone_handle

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 3.1 ns ±0.1 | 3.1 ns | 4.6 ns | 4.6 ns | 323.7 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 16.5 ns ±0.2 | 16.4 ns | 18 ns | 21.3 ns | 60.7 M/s | - |
| vec | std · std · t0 · none | 80.8 ns ±1.8 | 76.9 ns | 84.6 ns | 100 ns | 12.4 M/s | 50.7 GB/s |

#### buf/fill

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| vec | std · std · t0 · none | 31.1 ns ±0.7 | 30.3 ns | 33.3 ns | 33.3 ns | 32.2 M/s | 131.8 GB/s |
| hio-local | hio_buf 0.1 · default · t0 · none | 33.2 ns ±0.8 | 35.5 ns | 35.5 ns | 45.2 ns | 30.1 M/s | 123.4 GB/s |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 33.7 ns ±1.5 | 36.7 ns | 36.7 ns | 36.7 ns | 29.7 M/s | 121.6 GB/s |

#### buf/pool_1m

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 1.9 ns ±0.1 | 1.9 ns | 1.9 ns | 2.1 ns | 519.9 M/s | - |

#### buf/pool_4k

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 21 ns ±0.1 | 20.8 ns | 22.9 ns | 22.9 ns | 47.6 M/s | - |

#### buf/pool_64b

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 21 ns ±0.3 | 20.8 ns | 20.8 ns | 22.9 ns | 47.7 M/s | - |

#### buf/pool_64k

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 22.4 ns ±0.4 | 22.2 ns | 22.2 ns | 22.2 ns | 44.6 M/s | - |

#### buf/split_view

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 2.5 ns ±0 | 2.8 ns | 3.1 ns | 3.3 ns | 392.9 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 17.9 ns ±0.2 | 16.1 ns | 17.9 ns | 19.6 ns | 55.8 M/s | - |

#### chan/async_spsc_b100

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 32.6 ns ±0.5 | 154.8 ns | 238.7 ns | 348.4 ns | 30.7 M/s | 30.7 M msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 33.2 ns ±0.5 | 141.9 ns | 316.1 ns | 764.5 ns | 30.1 M/s | 30.1 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 35.6 ns ±0.1 | 272.4 ns | 393.1 ns | 479.3 ns | 28.1 M/s | 28.1 M msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 61.1 ns ±4.3 | 341.2 ns | 629.4 ns | 776.5 ns | 16.4 M/s | 16.4 M msg/s |
| async-channel | async-channel 2.5 · bench-chan · t1 · none | 102.7 ns ±2.7 | 540 ns | 910 ns | 1,170 ns | 9.7 M/s | 9.7 M msg/s |

#### chan/mpmc16_b100

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 28.7 ns ±0.8 | 5,709.4 ns | 25,090.6 ns | 34,203.1 ns | 34.8 M/s | 34.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 35.4 ns ±1.3 | 15,387.5 ns | 23,343.8 ns | 26,606.3 ns | 28.2 M/s | 28.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 42.4 ns ±1.4 | 10,062.5 ns | 26,650 ns | 31,012.5 ns | 23.6 M/s | 23.6 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 142 ns ±9 | 10,893.8 ns | 16,137.5 ns | 105,300 ns | 7 M/s | 7 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 507.2 ns ±7.9 | 24,781.3 ns | 33,131.3 ns | 36,750 ns | 2 M/s | 2 M msg/s |

#### chan/mpmc16_unbounded

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 36.7 ns ±0.3 | 9,581.3 ns | 37,243.8 ns | 54,050 ns | 27.3 M/s | 27.3 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 39.8 ns ±0.3 | 12,531.3 ns | 30,631.3 ns | 35,312.5 ns | 25.1 M/s | 25.1 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 42 ns ±1.4 | 13,662.5 ns | 36,462.5 ns | 40,056.3 ns | 23.8 M/s | 23.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 47.3 ns ±3.6 | 8,918.8 ns | 14,637.5 ns | 107,606.3 ns | 21.1 M/s | 21.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 399.8 ns ±16.4 | 21,418.8 ns | 32,668.7 ns | 38,050 ns | 2.5 M/s | 2.5 M msg/s |

#### chan/mpmc2_b100

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 26.9 ns ±1.3 | 918.4 ns | 1,773.7 ns | 1,852.6 ns | 37.1 M/s | 37.1 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 33.4 ns ±1.8 | 1,163.3 ns | 3,660 ns | 3,810 ns | 29.9 M/s | 29.9 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 35.4 ns ±0.6 | 1,417.9 ns | 3,664.3 ns | 4,285.7 ns | 28.2 M/s | 28.2 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 102.9 ns ±11.3 | 2,930 ns | 10,000 ns | 11,270 ns | 9.7 M/s | 9.7 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 346.5 ns ±9.6 | 19,150 ns | 26,500 ns | 33,100 ns | 2.9 M/s | 2.9 M msg/s |

#### chan/mpmc2_unbounded

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 32.6 ns ±0.6 | 1,450 ns | 2,326.7 ns | 2,563.3 ns | 30.7 M/s | 30.7 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 32.7 ns ±3.1 | 870 ns | 3,246.7 ns | 4,133.3 ns | 30.6 M/s | 30.6 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 32.9 ns ±0.9 | 1,076.7 ns | 2,280 ns | 2,683.3 ns | 30.4 M/s | 30.4 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 33.6 ns ±1.3 | 1,286.7 ns | 3,583.3 ns | 5,036.7 ns | 29.7 M/s | 29.7 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 281 ns ±21.9 | 9,575 ns | 17,050 ns | 18,150 ns | 3.6 M/s | 3.6 M msg/s |

#### chan/mpmc4_b100

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 30.1 ns ±1.3 | 1,787.5 ns | 2,871.9 ns | 4,121.9 ns | 33.2 M/s | 33.2 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 31.9 ns ±0.4 | 1,850 ns | 3,281.3 ns | 3,631.3 ns | 31.3 M/s | 31.3 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 38.8 ns ±0.8 | 2,537.5 ns | 3,600 ns | 3,862.5 ns | 25.8 M/s | 25.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 114.5 ns ±3.6 | 5,025 ns | 11,975 ns | 16,500 ns | 8.7 M/s | 8.7 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 434.4 ns ±16.4 | 17,375 ns | 29,400 ns | 32,675 ns | 2.3 M/s | 2.3 M msg/s |

#### chan/mpmc4_unbounded

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 31.4 ns ±1.4 | 1,275 ns | 3,028.1 ns | 3,209.4 ns | 31.9 M/s | 31.9 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 36.1 ns ±0.4 | 2,057.1 ns | 4,117.9 ns | 8,067.9 ns | 27.7 M/s | 27.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 36.7 ns ±0.4 | 2,089.3 ns | 3,457.1 ns | 3,582.1 ns | 27.2 M/s | 27.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 36.9 ns ±0.5 | 2,267.9 ns | 4,303.6 ns | 6,435.7 ns | 27.1 M/s | 27.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 282.9 ns ±6.9 | 15,075 ns | 22,225 ns | 22,950 ns | 3.5 M/s | 3.5 M msg/s |

#### chan/mpmc8_b100

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 28.6 ns ±0.8 | 3,325 ns | 4,187.5 ns | 5,053.1 ns | 35 M/s | 35 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 33.6 ns ±0.8 | 5,475 ns | 8,416.7 ns | 8,450 ns | 29.8 M/s | 29.8 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 43.1 ns ±0.7 | 4,016.7 ns | 7,445.8 ns | 7,516.7 ns | 23.2 M/s | 23.2 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 139.6 ns ±9.1 | 10,250 ns | 14,650 ns | 18,650 ns | 7.2 M/s | 7.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 528.6 ns ±15.4 | 18,825 ns | 32,512.5 ns | 34,700 ns | 1.9 M/s | 1.9 M msg/s |

#### chan/mpmc8_unbounded

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik drugorzędny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 34.6 ns ±1.9 | 2,829.2 ns | 4,350 ns | 4,920.8 ns | 28.9 M/s | 28.9 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 36.9 ns ±0.5 | 3,862.5 ns | 6,450 ns | 21,441.7 ns | 27.1 M/s | 27.1 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 38.8 ns ±1.1 | 4,508.3 ns | 8,708.3 ns | 83,383.3 ns | 25.8 M/s | 25.8 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 40 ns ±1.3 | 4,620.8 ns | 6,133.3 ns | 10,733.3 ns | 25 M/s | 25 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 325.9 ns ±19.5 | 19,575 ns | 26,825 ns | 28,425 ns | 3.1 M/s | 3.1 M msg/s |

#### chan/mpsc16_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 52.5 ns ±1.8 | 5,950 ns | 8,075 ns | 8,112.5 ns | 19 M/s | 19 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 61.4 ns ±3.5 | 4,750 ns | 8,162.5 ns | 8,575 ns | 16.3 M/s | 16.3 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 90 ns ±4.2 | 5,268.8 ns | 7,287.5 ns | 8,331.3 ns | 11.1 M/s | 11.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 270.7 ns ±16.7 | 5,450 ns | 9,268.8 ns | 9,968.8 ns | 3.7 M/s | 3.7 M msg/s |
| std | std · std · t0 · none | 2,108.7 ns ±490.6 | 6,343.8 ns | 8,462.5 ns | 8,737.5 ns | 474.2 K/s | 474.2 K msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 3,223.4 ns ±171.7 | 6,256.3 ns | 8,150 ns | 8,556.3 ns | 310.2 K/s | 310.2 K msg/s |

#### chan/mpsc16_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 30.4 ns ±0.6 | 2,506.3 ns | 3,684.4 ns | 3,743.8 ns | 32.8 M/s | 32.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 35.1 ns ±1.4 | 3,406.3 ns | 7,381.3 ns | 10,106.3 ns | 28.5 M/s | 28.5 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 40.4 ns ±1.1 | 4,887.5 ns | 7,862.5 ns | 8,812.5 ns | 24.8 M/s | 24.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 47.4 ns ±0.9 | 4,356.3 ns | 12,537.5 ns | 12,950 ns | 21.1 M/s | 21.1 M msg/s |
| std | std · std · t0 · none | 124.4 ns ±5.1 | 5,737.5 ns | 7,893.8 ns | 8,712.5 ns | 8 M/s | 8 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 182.6 ns ±4.2 | 5,462.5 ns | 7,312.5 ns | 8,893.8 ns | 5.5 M/s | 5.5 M msg/s |

#### chan/mpsc1_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 18.9 ns ±0.4 | 537.7 ns | 1,522.6 ns | 1,541.5 ns | 52.8 M/s | 52.8 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 42.8 ns ±2.3 | 591.7 ns | 2,708.3 ns | 2,808.3 ns | 23.4 M/s | 23.4 M msg/s |
| std | std · std · t0 · none | 48.3 ns ±4.1 | 1,247.6 ns | 3,671.4 ns | 4,352.4 ns | 20.7 M/s | 20.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 71.8 ns ±2.8 | 1,907.1 ns | 5,750 ns | 5,771.4 ns | 13.9 M/s | 13.9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 108.2 ns ±13.6 | 1,870 ns | 7,550 ns | 9,940 ns | 9.2 M/s | 9.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 217.1 ns ±10.1 | 5,160 ns | 6,100 ns | 6,540 ns | 4.6 M/s | 4.6 M msg/s |

#### chan/mpsc1_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 32.2 ns ±1.5 | 675 ns | 2,756.3 ns | 3,096.9 ns | 31.1 M/s | 31.1 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 32.3 ns ±0.7 | 658.1 ns | 2,519.4 ns | 2,954.8 ns | 31 M/s | 31 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 32.5 ns ±0.9 | 864.5 ns | 2,674.2 ns | 3,487.1 ns | 30.7 M/s | 30.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 33.1 ns ±1.7 | 1,022.6 ns | 2,445.2 ns | 2,461.3 ns | 30.2 M/s | 30.2 M msg/s |
| std | std · std · t0 · none | 35.4 ns ±1.7 | 910.3 ns | 2,500 ns | 2,510.3 ns | 28.3 M/s | 28.3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 197.3 ns ±18.1 | 4,233.3 ns | 10,650 ns | 11,100 ns | 5.1 M/s | 5.1 M msg/s |

#### chan/mpsc2_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 25.3 ns ±1.3 | 762.5 ns | 1,782.5 ns | 1,832.5 ns | 39.5 M/s | 39.5 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 36.3 ns ±0.4 | 707.1 ns | 1,735.7 ns | 2,564.3 ns | 27.5 M/s | 27.5 M msg/s |
| std | std · std · t0 · none | 40.5 ns ±2.2 | 1,250 ns | 3,075 ns | 3,316.7 ns | 24.7 M/s | 24.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 65.7 ns ±4.8 | 1,131.3 ns | 6,131.3 ns | 7,387.5 ns | 15.2 M/s | 15.2 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 107.8 ns ±13.4 | 1,310 ns | 7,490 ns | 7,570 ns | 9.3 M/s | 9.3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 317.6 ns ±10.7 | 7,000 ns | 9,400 ns | 9,425 ns | 3.1 M/s | 3.1 M msg/s |

#### chan/mpsc2_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 29.9 ns ±0.6 | 829.4 ns | 3,476.5 ns | 3,538.2 ns | 33.4 M/s | 33.4 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 30.6 ns ±0.8 | 603.1 ns | 3,831.3 ns | 4,028.1 ns | 32.7 M/s | 32.7 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 30.6 ns ±1.1 | 687.5 ns | 3,403.1 ns | 3,603.1 ns | 32.7 M/s | 32.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 44.6 ns ±3 | 977.3 ns | 4,140.9 ns | 4,572.7 ns | 22.4 M/s | 22.4 M msg/s |
| std | std · std · t0 · none | 79.2 ns ±5.7 | 2,366.7 ns | 7,291.7 ns | 7,383.3 ns | 12.6 M/s | 12.6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 187.9 ns ±12 | 4,733.3 ns | 6,783.3 ns | 9,033.3 ns | 5.3 M/s | 5.3 M msg/s |

#### chan/mpsc4_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 37.9 ns ±1 | 1,216.7 ns | 2,433.3 ns | 2,729.2 ns | 26.4 M/s | 26.4 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 40.3 ns ±1.1 | 1,195.8 ns | 3,554.2 ns | 4,470.8 ns | 24.8 M/s | 24.8 M msg/s |
| std | std · std · t0 · none | 47.3 ns ±2.4 | 1,955 ns | 2,535 ns | 2,705 ns | 21.1 M/s | 21.1 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 71.1 ns ±1.6 | 2,325 ns | 4,241.7 ns | 4,275 ns | 14.1 M/s | 14.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 115.6 ns ±5.9 | 2,450 ns | 11,212.5 ns | 11,225 ns | 8.7 M/s | 8.7 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 514.9 ns ±20.3 | 10,500 ns | 14,625 ns | 23,000 ns | 1.9 M/s | 1.9 M msg/s |

#### chan/mpsc4_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 30.9 ns ±1.7 | 687.5 ns | 2,431.3 ns | 3,368.8 ns | 32.3 M/s | 32.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 32.6 ns ±1.4 | 996.4 ns | 2,503.6 ns | 3,417.9 ns | 30.7 M/s | 30.7 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 32.7 ns ±0.5 | 800 ns | 1,464.3 ns | 2,803.6 ns | 30.6 M/s | 30.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 32.8 ns ±1 | 1,025 ns | 1,807.1 ns | 2,000 ns | 30.5 M/s | 30.5 M msg/s |
| std | std · std · t0 · none | 111.3 ns ±7.1 | 5,100 ns | 8,350 ns | 12,587.5 ns | 9 M/s | 9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 196.3 ns ±13.5 | 8,525 ns | 16,475 ns | 17,350 ns | 5.1 M/s | 5.1 M msg/s |

#### chan/mpsc8_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 50.8 ns ±2.6 | 3,643.8 ns | 4,706.3 ns | 4,893.8 ns | 19.7 M/s | 19.7 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 51 ns ±2.3 | 2,800 ns | 5,181.3 ns | 6,668.8 ns | 19.6 M/s | 19.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 78.2 ns ±2.7 | 6,487.5 ns | 10,750 ns | 14,950 ns | 12.8 M/s | 12.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 135.1 ns ±7.7 | 4,075 ns | 9,900 ns | 11,062.5 ns | 7.4 M/s | 7.4 M msg/s |
| std | std · std · t0 · none | 144 ns ±18.3 | 7,787.5 ns | 10,525 ns | 12,025 ns | 6.9 M/s | 6.9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 1,464.4 ns ±81 | 7,862.5 ns | 14,725 ns | 15,000 ns | 682.9 K/s | 682.8 K msg/s |

#### chan/mpsc8_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 30.4 ns ±1.3 | 1,509.4 ns | 2,971.9 ns | 3,893.8 ns | 32.9 M/s | 32.9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 33.3 ns ±2.2 | 1,295.8 ns | 3,766.7 ns | 3,958.3 ns | 30.1 M/s | 30.1 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 36.2 ns ±1.1 | 2,008.3 ns | 4,712.5 ns | 4,758.3 ns | 27.6 M/s | 27.6 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 40.2 ns ±1.1 | 1,716.7 ns | 3,370.8 ns | 3,595.8 ns | 24.9 M/s | 24.9 M msg/s |
| std | std · std · t0 · none | 131 ns ±6.8 | 7,137.5 ns | 9,150 ns | 11,262.5 ns | 7.6 M/s | 7.6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 180.8 ns ±8.4 | 6,712.5 ns | 10,237.5 ns | 10,725 ns | 5.5 M/s | 5.5 M msg/s |

#### chan/multiplex4

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 18.8 ns ±1 | 648.1 ns | 1,436.5 ns | 2,036.5 ns | 53.3 M/s | 53.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 23 ns ±0.6 | 588.6 ns | 1,477.3 ns | 2,100 ns | 43.4 M/s | 43.4 M msg/s |

#### chan/oneshot_rt

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 426.3 ns ±5.2 | 1,433.3 ns | 1,500 ns | 2,600 ns | 2.3 M/s | 2.3 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 479.4 ns ±5.1 | 1,466.7 ns | 1,533.3 ns | 2,366.7 ns | 2.1 M/s | 2.1 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 483.8 ns ±6 | 1,633.3 ns | 2,500 ns | 2,733.3 ns | 2.1 M/s | 2.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 602.4 ns ±13.8 | 2,150 ns | 3,050 ns | 5,050 ns | 1.7 M/s | 1.7 M msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 987.3 ns ±76.4 | 2,300 ns | 3,800 ns | 5,850 ns | 1 M/s | 1 M msg/s |

#### chan/rt_mpmc4_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 39.9 ns ±0.5 | 237.5 ns | 333.3 ns | 370.8 ns | 25 M/s | 25 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 41.5 ns ±1.6 | 287.5 ns | 458.3 ns | 558.3 ns | 24.1 M/s | 24.1 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 107.2 ns ±0.2 | 912.5 ns | 1,437.5 ns | 1,687.5 ns | 9.3 M/s | 9.3 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none · tokio mpsc receiver is not cloneable | Nie dotyczy | - | - | - | - | - |

#### chan/rt_mpsc4_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 35.1 ns ±0.3 | 182.1 ns | 271.4 ns | 278.6 ns | 28.5 M/s | 28.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 36.9 ns ±0.4 | 171.4 ns | 232.1 ns | 239.3 ns | 27.1 M/s | 27.1 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 37.2 ns ±0.6 | 233.3 ns | 362.5 ns | 370.8 ns | 26.9 M/s | 26.9 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 103.3 ns ±0.6 | 737.5 ns | 1,162.5 ns | 1,487.5 ns | 9.7 M/s | 9.7 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 113.9 ns ±6.7 | 637.5 ns | 937.5 ns | 1,100 ns | 8.8 M/s | 8.8 M msg/s |

#### chan/rt_multiplex4

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 41.6 ns ±0.6 | 162.5 ns | 304.2 ns | 462.5 ns | 24 M/s | 24 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 93.1 ns ±0.5 | 875 ns | 2,475 ns | 2,812.5 ns | 10.7 M/s | 10.7 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 122.6 ns ±1.5 | 800 ns | 1,525 ns | 4,062.5 ns | 8.2 M/s | 8.2 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 151.5 ns ±2 | 2,325 ns | 3,800 ns | 4,000 ns | 6.6 M/s | 6.6 M msg/s |

#### chan/rt_oneshot

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 196.6 ns ±2.4 | 216.7 ns | 250 ns | 316.7 ns | 5.1 M/s | 5.1 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 402.6 ns ±4.4 | 1,300 ns | 2,000 ns | 2,166.7 ns | 2.5 M/s | 2.5 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 582.9 ns ±5.8 | 1,900 ns | 1,950 ns | 2,800 ns | 1.7 M/s | 1.7 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 1,053.7 ns ±3.7 | 3,800 ns | 6,300 ns | 14,100 ns | 949.1 K/s | 949.1 K msg/s |

#### chan/rt_select4_rr

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 79.3 ns ±1 | 391.7 ns | 666.7 ns | 666.7 ns | 12.6 M/s | 12.6 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 93.7 ns ±0.7 | 875 ns | 1,525 ns | 2,212.5 ns | 10.7 M/s | 10.7 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 118.9 ns ±1.4 | 812.5 ns | 925 ns | 1,262.5 ns | 8.4 M/s | 8.4 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 150 ns ±0.7 | 2,150 ns | 2,475 ns | 3,750 ns | 6.7 M/s | 6.7 M msg/s |

#### chan/rt_spsc_b100

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 32.9 ns ±0.2 | 161.3 ns | 229 ns | 335.5 ns | 30.4 M/s | 30.4 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 33.7 ns ±0.2 | 160 ns | 236.7 ns | 433.3 ns | 29.7 M/s | 29.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 38.7 ns ±1.4 | 176.9 ns | 219.2 ns | 246.2 ns | 25.8 M/s | 25.8 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 104.4 ns ±1.5 | 470 ns | 480 ns | 690 ns | 9.6 M/s | 9.6 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 105.8 ns ±5.4 | 510 ns | 1,110 ns | 1,630 ns | 9.5 M/s | 9.5 M msg/s |

#### chan/select4_bias

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 72.8 ns ±7.1 | 2,375 ns | 7,308.3 ns | 7,525 ns | 13.7 M/s | 13.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 79.5 ns ±1.7 | 2,800 ns | 7,616.7 ns | 7,825 ns | 12.6 M/s | 12.6 M msg/s |

#### chan/select4_rand

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 59.1 ns ±0.9 | 1,681.3 ns | 3,300 ns | 4,125 ns | 16.9 M/s | 16.9 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 64.8 ns ±1 | 1,956.3 ns | 3,337.5 ns | 4,081.3 ns | 15.4 M/s | 15.4 M msg/s |

#### chan/select4_rr

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 56.3 ns ±1.1 | 2,206.3 ns | 4,606.3 ns | 5,387.5 ns | 17.8 M/s | 17.8 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 66.9 ns ±0.8 | 2,608.3 ns | 6,333.3 ns | 6,775 ns | 14.9 M/s | 14.9 M msg/s |

#### chan/spsc_b100

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 6.7 ns ±0.2 | 202 ns | 658.7 ns | 659.3 ns | 149.8 M/s | 149.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 21.3 ns ±0.8 | 544.7 ns | 804.3 ns | 1,004.3 ns | 46.9 M/s | 46.9 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 33 ns ±1.6 | 387.1 ns | 2,432.3 ns | 2,958.1 ns | 30.3 M/s | 30.3 M msg/s |
| std | std · std · t0 · none | 36.2 ns ±1.8 | 796.4 ns | 2,521.4 ns | 2,867.9 ns | 27.7 M/s | 27.7 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 110.5 ns ±22.3 | 1,310 ns | 7,910 ns | 8,490 ns | 9.1 M/s | 9.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 214.7 ns ±15.3 | 5,120 ns | 13,940 ns | 13,940 ns | 4.7 M/s | 4.7 M msg/s |

#### chan/spsc_one

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 120.5 ns ±11.1 | 922.2 ns | 26,422.2 ns | 31,000 ns | 8.3 M/s | 8.3 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 127.9 ns ±4.2 | 1,262.5 ns | 17,725 ns | 29,175 ns | 7.8 M/s | 7.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 296.9 ns ±7 | 2,075 ns | 20,775 ns | 21,250 ns | 3.4 M/s | 3.4 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 308.5 ns ±16 | 2,700 ns | 33,075 ns | 36,725 ns | 3.2 M/s | 3.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 499.6 ns ±121.6 | 14,066.7 ns | 22,966.7 ns | 26,933.3 ns | 2 M/s | 2 M msg/s |
| std | std · std · t0 · none | 1,112.5 ns ±182.4 | 33,600 ns | 42,500 ns | 43,400 ns | 898.8 K/s | 898.8 K msg/s |

#### chan/spsc_unbounded

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 5.6 ns ±0.2 | 169.7 ns | 526.4 ns | 610.7 ns | 177.9 M/s | 177.9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 26.1 ns ±0.7 | 543.6 ns | 1,551.3 ns | 1,556.4 ns | 38.3 M/s | 38.3 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 31.1 ns ±1.1 | 1,015.2 ns | 2,081.8 ns | 2,687.9 ns | 32.2 M/s | 32.2 M msg/s |
| std | std · std · t0 · none | 31.3 ns ±1.2 | 778.1 ns | 2,031.2 ns | 3,068.8 ns | 31.9 M/s | 31.9 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 31.5 ns ±2.5 | 787.5 ns | 2,362.5 ns | 2,409.4 ns | 31.8 M/s | 31.8 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 187.5 ns ±14.4 | 4,233.3 ns | 13,066.7 ns | 18,366.7 ns | 5.3 M/s | 5.3 M msg/s |

#### chan/wg10k

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-chan-inline | hio_chan 0.1 · bench-hiochan · t0 · none | 73,792.5 ns ±236.2 | 8.7 ns | 10.4 ns | 11.2 ns | 13.6 K/s | - |
| crossfire-inline | crossfire 3.1 · bench-chan · t0 · none | 109,251.4 ns ±2,713.5 | 10.3 ns | 11.9 ns | 13.2 ns | 9.2 K/s | - |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 149,651.9 ns ±1,095.4 | 14.8 ns | 19.1 ns | 21.1 ns | 6.7 K/s | - |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 215,209.7 ns ±10,303.1 | 20.2 ns | 25.4 ns | 25.4 ns | 4.6 K/s | - |

#### dns/cache_hit

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| tokio-table | tokio 1.54 · bench-dns · t1 · iocp | 11.2 ns ±0.1 | 13.3 ns | 14.4 ns | 20 ns | 89.3 M/s | - |
| hio | hio_dns 0.1 · bench-dns · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 41.9 ns ±1.9 | 41.7 ns | 45.8 ns | 62.5 ns | 23.9 M/s | - |

#### dns/codec_decode_reply_a4

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 123.9 ns ±3.6 | 133.3 ns | 222.2 ns | 533.3 ns | 8.1 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 743.4 ns ±13 | 800 ns | 800 ns | 850 ns | 1.3 M/s | - |

#### dns/codec_encode_query

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 25.7 ns ±0.2 | 25.6 ns | 28.2 ns | 28.2 ns | 38.9 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 631.4 ns ±5.4 | 800 ns | 850 ns | 1,350 ns | 1.6 M/s | - |

#### dns/local_udp_query

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 154,553.8 ns ±12,214.7 | 63,700 ns | 297,800 ns | 302,400 ns | 6.5 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · iocp | 327,691.6 ns ±30,901.5 | 417,000 ns | 491,400 ns | 502,800 ns | 3.1 K/s | - |

#### dns/singleflight_64

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 134,592.7 ns ±11,149.4 | 2,043.8 ns | 5,564.1 ns | 5,992.2 ns | 7.4 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · iocp | 17.3 ms ±1,956,166.7 | 231,012.5 ns | 391,612.5 ns | 396,146.9 ns | 0.1 K/s | - |

#### fs/direct_rand_4k

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · iocp · direct · balanced / page 4096B / interrupt / sq 256 / blk 8 | 81,863 ns ±2,148.8 | 174,300 ns | 201,300 ns | 250,900 ns | 12.2 K/s | 50 MB/s |

#### fs/direct_rand_4k_qd16

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · iocp · direct · balanced / page 4096B / interrupt / sq 256 / blk 8 | 317,710.9 ns ±2,598.4 | 443,600 ns | 540,600 ns | 585,700 ns | 3.1 K/s | 206.3 MB/s |

#### fs/direct_rand_write_4k

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · iocp · direct · balanced / page 4096B / interrupt / sq 256 / blk 8 | 55,591.7 ns ±1,693.4 | 6.1 ms | 8.2 ms | 9.2 ms | 18 K/s | 73.7 MB/s |

#### fs/open_close

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 30,945.7 ns ±822.5 | 66,500 ns | 76,600 ns | 82,400 ns | 32.3 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · iocp | 64,045 ns ±743.5 | 109,600 ns | 130,600 ns | 151,900 ns | 15.6 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · iocp | 66,200.9 ns ±2,235.6 | 132,200 ns | 188,200 ns | 189,100 ns | 15.1 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 70,017.5 ns ±1,441.7 | 125,100 ns | 178,400 ns | 206,100 ns | 14.3 K/s | - |
| hio | hio_fs 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 72,477.6 ns ±5,563.2 | 118,800 ns | 143,500 ns | 199,100 ns | 13.8 K/s | - |

#### fs/rand_read_4k

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wtórny wskaźnik |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 4,627.8 ns ±98.6 | 85,100 ns | 173,800 ns | 180,300 ns | 216.1 K/s | 885.1 MB/s |
| compio | compio 0.19 · bench-compio · t1 · iocp | 7,671.2 ns ±47.4 | 115,100 ns | 191,200 ns | 258,000 ns | 130.4 K/s | 533.9 MB/s |
| hio | hio_fs 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 8,469.2 ns ±109.7 | 119,400 ns | 197,500 ns | 260,100 ns | 118.1 K/s | 483.6 MB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 47,598 ns ±1,295.8 | 180,900 ns | 238,400 ns | 293,400 ns | 21 K/s | 86.1 MB/s |
| smol | smol 2.0 · bench-smol · t1 · iocp | 130,558.4 ns ±1,464.2 | 198,200 ns | 263,900 ns | 275,600 ns | 7.7 K/s | 31.4 MB/s |

#### fs/seq_read_1m

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 11.8 ms ±112,000 | 11.8 ms | 12.2 ms | 12.2 ms | 0.1 K/s | 5.7 GB/s |
| compio | compio 0.19 · bench-compio · t1 · iocp | 13.3 ms ±137,800 | 13.3 ms | 13.7 ms | 13.7 ms | 0.1 K/s | 5.1 GB/s |
| hio | hio_fs 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 13.9 ms ±182,700 | 13.9 ms | 14.9 ms | 14.9 ms | 0.1 K/s | 4.8 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 18.2 ms ±487,300 | 18.2 ms | 19.1 ms | 19.1 ms | 0.1 K/s | 3.7 GB/s |
| smol | smol 2.0 · bench-smol · t1 · iocp | 22.4 ms ±180,800 | 22.4 ms | 23.3 ms | 23.3 ms | 0 K/s | 3 GB/s |

#### fs/seq_write_1m

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 24.1 ms ±118,600 | 24.1 ms | 28.8 ms | 28.8 ms | 0 K/s | 2.8 GB/s |
| compio | compio 0.19 · bench-compio · t1 · iocp | 24.3 ms ±157,500 | 24.3 ms | 28.2 ms | 28.2 ms | 0 K/s | 2.8 GB/s |
| std | std · std · t0 · thread | 29 ms ±1,598,800 | 29 ms | 33.3 ms | 33.3 ms | 0 K/s | 2.3 GB/s |
| smol | smol 2.0 · bench-smol · t1 · iocp | 29.9 ms ±290,800 | 29.9 ms | 31.2 ms | 31.2 ms | 0 K/s | 2.2 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 36.8 ms ±2,437,700 | 36.8 ms | 43.2 ms | 43.2 ms | 0 K/s | 1.8 GB/s |

#### fs/writev_batch

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 25,277 ns ±168.9 | 6.5 ms | 7.4 ms | 7.4 ms | 39.6 K/s | 648.2 MB/s |
| hio | hio_fs 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 37,220.5 ns ±368.4 | 519,200 ns | 7.2 ms | 7.2 ms | 26.9 K/s | 440.2 MB/s |
| compio | compio 0.19 · bench-compio · t1 · iocp | 44,555.6 ns ±1,115.9 | 6.6 ms | 8.5 ms | 9 ms | 22.4 K/s | 367.7 MB/s |

#### mock/chaos_echo_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 6,081 ns ±83.5 | 6,100 ns | 11,600 ns | 12,700 ns | 164.4 K/s | 673.6 MB/s |

#### mock/tcp_echo_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 5,591.5 ns ±146.1 | 5,600 ns | 5,700 ns | 6,000 ns | 178.8 K/s | 732.5 MB/s |

#### mock/wake_storm

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 14.3 ns ±0.3 | 14.3 ns | 15.7 ns | 17.1 ns | 69.8 M/s | - |

#### net/tcp_conn_rate

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 572,170 ns ±48,228 | 896,100 ns | 1.1 ms | 1.2 ms | 1.7 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 664,453.2 ns ±82,131.8 | 819,700 ns | 991,500 ns | 1 ms | 1.5 K/s | - |
| hio | hio_net 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 668,379.3 ns ±87,270.7 | 516,400 ns | 777,200 ns | 830,600 ns | 1.5 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · iocp | 680,213.9 ns ±50,437.5 | 768,200 ns | 898,600 ns | 920,900 ns | 1.5 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · iocp | 4.7 ms ±779,563.6 | 506,000 ns | 673,500 ns | 703,100 ns | 0.2 K/s | - |

#### net/tcp_echo_64b

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| smol | smol 2.0 · bench-smol · t1 · iocp | 51,617.3 ns ±721.4 | 579,000 ns | 837,600 ns | 1.1 ms | 19.4 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · iocp | 53,528.7 ns ±1,587.3 | 570,300 ns | 1.1 ms | 1.2 ms | 18.7 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 57,127.2 ns ±1,161.7 | 587,800 ns | 803,800 ns | 811,200 ns | 17.5 K/s | - |
| std | std · std · t0 · thread | 57,956.4 ns ±1,764.5 | 697,500 ns | 934,200 ns | 1 ms | 17.3 K/s | - |
| hio | hio_net 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 61,339.4 ns ±1,448.3 | 67,900 ns | 111,900 ns | 140,200 ns | 16.3 K/s | - |
| hio-lowmem | hio_net 0.1 · bench · t1 · iocp · low_memory / page 4096B / interrupt / sq 128 / blk 4 | 61,769.9 ns ±942.8 | 70,000 ns | 121,000 ns | 128,600 ns | 16.2 K/s | - |
| hio-throughput | hio_net 0.1 · bench · t1 · iocp · throughput / page 4096B / interrupt / sq 512 / blk 8 | 62,210.9 ns ±1,231.3 | 65,800 ns | 94,600 ns | 103,400 ns | 16.1 K/s | - |
| hio-latency | hio_net 0.1 · bench · t1 · iocp · latency / page 4096B / interrupt / sq 256 / blk 8 | 62,446.2 ns ±896.8 | 67,000 ns | 116,700 ns | 121,000 ns | 16 K/s | - |
| hio-napi | hio_net 0.1 · bench · t1 · iocp · NAPI requires Linux | Nie dotyczy | - | - | - | - | - |

#### net/tcp_echo_mesh

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · iocp | 123,362.9 ns ±11,474.8 | 607,375 ns | 713,500 ns | 4.1 ms | 8.1 K/s | - |
| std | std · std · t0 · thread · multi-core mesh row is implemented for hio only | Nie dotyczy | - | - | - | - | - |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp · multi-core mesh row is implemented for hio only | Nie dotyczy | - | - | - | - | - |
| smol | smol 2.0 · bench-smol · t1 · iocp · multi-core mesh row is implemented for hio only | Nie dotyczy | - | - | - | - | - |
| compio | compio 0.19 · bench-compio · t1 · iocp · multi-core mesh row is implemented for hio only | Nie dotyczy | - | - | - | - | - |

#### net/tcp_echo_multi_64

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 2.1 ms ±128,730 | 31,615.6 ns | 44,909.4 ns | 45,662.5 ns | 0.5 K/s | - |
| std | std · std · t0 · thread | 4 ms ±1,395,095.8 | 479,637.5 ns | 789,132.8 ns | 790,431.3 ns | 0.3 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · iocp | 10.4 ms ±1,825,712.5 | 613,667.2 ns | 822,014.1 ns | 831,434.4 ns | 0.1 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 14.6 ms ±2,496,675 | 670,689.1 ns | 905,368.8 ns | 935,170.3 ns | 0.1 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · iocp · scene not implemented for compio | Nie dotyczy | - | - | - | - | - |

#### net/tcp_pipe_64k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 35.5 ms ±242,100 | 35.5 ms | 36.6 ms | 36.6 ms | 0 K/s | 1.9 GB/s |
| hio | hio_net 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 36.7 ms ±1,133,200 | 36.7 ms | 37.9 ms | 37.9 ms | 0 K/s | 1.8 GB/s |
| smol | smol 2.0 · bench-smol · t1 · iocp | 38 ms ±253,200 | 38 ms | 38.5 ms | 38.5 ms | 0 K/s | 1.8 GB/s |
| compio | compio 0.19 · bench-compio · t1 · iocp | 44 ms ±235,900 | 44 ms | 46 ms | 46 ms | 0 K/s | 1.5 GB/s |
| std | std · std · t0 · thread | 46.8 ms ±1,244,000 | 46.8 ms | 66.1 ms | 66.1 ms | 0 K/s | 1.4 GB/s |

#### net/tcp_proxy_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| smol | smol 2.0 · bench-smol · t1 · iocp | 129,743 ns ±2,674.8 | 1.2 ms | 13.9 ms | 14.5 ms | 7.7 K/s | - |
| hio | hio_net 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 140,523 ns ±7,743.2 | 152,500 ns | 181,700 ns | 182,400 ns | 7.1 K/s | - |
| std | std · std · t0 · thread | 149,124.3 ns ±2,100 | 1.2 ms | 1.4 ms | 1.6 ms | 6.7 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp · tokio proxy scene hangs on Windows (issue 197) | Nie dotyczy | - | - | - | - | - |
| compio | compio 0.19 · bench-compio · t1 · iocp · scene not implemented for compio | Nie dotyczy | - | - | - | - | - |

#### net/udp_batch_64

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 1 ms ±14,002.3 | 24,335.9 ns | 28,673.4 ns | 28,690.6 ns | 1 K/s | 61.4 K msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 1.2 ms ±65,438.5 | 26,957.8 ns | 37,507.8 ns | 41,751.6 ns | 0.8 K/s | 53.8 K msg/s |
| smol | smol 2.0 · bench-smol · t1 · iocp | 1.2 ms ±71,358 | 27,159.4 ns | 34,114.1 ns | 38,726.6 ns | 0.8 K/s | 51.7 K msg/s |
| hio | hio_net 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 1.8 ms ±22,866.7 | 28,000 ns | 29,907.8 ns | 30,129.7 ns | 0.5 K/s | 34.8 K msg/s |
| compio | compio 0.19 · bench-compio · t1 · iocp · scene not implemented for compio | Nie dotyczy | - | - | - | - | - |

#### net/udp_managed_64

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio-managed | hio_net 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 511,697.7 ns ±8,306.9 | 15,940.6 ns | 18,865.6 ns | 19,053.1 ns | 2 K/s | 62.5 K msg/s |
| hio-classic | hio_net 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 543,850 ns ±24,440.4 | 15,162.5 ns | 19,500 ns | 19,737.5 ns | 1.8 K/s | 58.8 K msg/s |

#### net/udp_pingpong

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| smol | smol 2.0 · bench-smol · t1 · iocp | 23,806.1 ns ±304.3 | 287,700 ns | 628,200 ns | 647,000 ns | 42 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · iocp | 31,935 ns ±561 | 317,600 ns | 393,200 ns | 395,400 ns | 31.3 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 38,475.2 ns ±264.6 | 352,100 ns | 438,400 ns | 452,800 ns | 26 K/s | - |
| std | std · std · t0 · thread | 55,396.2 ns ±757.1 | 378,700 ns | 508,500 ns | 520,300 ns | 18.1 K/s | - |
| hio | hio_net 0.1 · bench · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 91,406.3 ns ±5,748.6 | 66,400 ns | 86,500 ns | 99,600 ns | 10.9 K/s | - |

#### queue/mpmc_round_b1024

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 12.5 ns ±0.2 | 12.5 ns | 13.8 ns | 176.3 ns | 79.7 M/s | 79.7 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 13 ns ±0.2 | 11.7 ns | 18.2 ns | 280.5 ns | 76.7 M/s | 76.7 M msg/s |

#### queue/mpmc_seg_round

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 27.6 ns ±0.8 | 35.1 ns | 37.8 ns | 40.5 ns | 36.3 M/s | 36.3 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 34.7 ns ±1.1 | 37.9 ns | 41.4 ns | 41.4 ns | 28.8 M/s | 28.8 M msg/s |

#### queue/mpmc_seg_xthread4

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 1.3 ms ±89,300 | 1.3 ms | 1.5 ms | 1.5 ms | 0.8 K/s | 52.3 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 1.4 ms ±50,800 | 1.4 ms | 1.5 ms | 1.5 ms | 0.7 K/s | 47.5 M msg/s |

#### queue/mpmc_xthread4_b1024

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 974,300 ns ±44,600 | 974,300 ns | 1.2 ms | 1.2 ms | 1 K/s | 67.3 M msg/s |
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 977,000 ns ±95,500 | 977,000 ns | 1.2 ms | 1.2 ms | 1 K/s | 67.1 M msg/s |

#### queue/one_round

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-one | hio_queue 0.1 · default · t0 · none | 1.4 ns ±0 | 1.4 ns | 1.4 ns | 1.5 ns | 724.1 M/s | 724.1 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 12.9 ns ±0.4 | 14.1 ns | 17.9 ns | 20.5 ns | 77.3 M/s | 77.3 M msg/s |

#### queue/spsc_round_b1024

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-spsc | hio_queue 0.1 · default · t0 · none | 3.4 ns ±0.1 | 3.4 ns | 3.7 ns | 3.7 ns | 293.9 M/s | 293.9 M msg/s |
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 4.6 ns ±0.2 | 4.2 ns | 4.6 ns | 4.6 ns | 215.9 M/s | 215.9 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 13.3 ns ±0.2 | 13.3 ns | 14.7 ns | 14.7 ns | 74.9 M/s | 74.9 M msg/s |

#### queue/spsc_seg_round

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 3.2 ns ±0.1 | 2.5 ns | 2.9 ns | 2.9 ns | 313.5 M/s | 313.5 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 34.8 ns ±1.1 | 34.5 ns | 37.9 ns | 44.8 ns | 28.8 M/s | 28.8 M msg/s |

#### queue/spsc_seg_xthread

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 408,300 ns ±33,600 | 408,300 ns | 444,300 ns | 444,300 ns | 2.4 K/s | 160.5 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 1.4 ms ±21,200 | 1.4 ms | 1.5 ms | 1.5 ms | 0.7 K/s | 46.5 M msg/s |

#### queue/spsc_xthread_b1024

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 228,800 ns ±43,600 | 228,800 ns | 382,900 ns | 382,900 ns | 4.4 K/s | 286.4 M msg/s |
| hio-spsc | hio_queue 0.1 · default · t0 · none | 352,700 ns ±140,500 | 352,700 ns | 653,900 ns | 653,900 ns | 2.8 K/s | 185.8 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 1 ms ±55,000 | 1 ms | 1.2 ms | 1.2 ms | 1 K/s | 62.8 M msg/s |

#### req/http_body_64k

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 101,338.4 ns ±4,954.6 | 1.7 ms | 2.4 ms | 2.6 ms | 9.9 K/s | 646.7 MB/s |
| hyper-mt | hyper 1.13 · bench-hyper · t4 · iocp | 105,113.9 ns ±3,863 | 1.6 ms | 3.6 ms | 15.5 ms | 9.5 K/s | 623.5 MB/s |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · iocp | 111,020 ns ±7,919.4 | 2.2 ms | 25.2 ms | 25.5 ms | 9 K/s | 590.3 MB/s |
| hio-req | hio_req 0.1 · bench-req · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 114,724.2 ns ±1,375.8 | 1.6 ms | 2.2 ms | 2.3 ms | 8.7 K/s | 571.2 MB/s |

#### req/http_concurrent_16

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · iocp | 36,025.3 ns ±2,485.5 | 361,431.3 ns | 1.6 ms | 1.7 ms | 27.8 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · iocp | 53,163.2 ns ±3,314.5 | 641,431.3 ns | 1.3 ms | 1.5 ms | 18.8 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 53,747.3 ns ±4,921.2 | 550,193.8 ns | 743,000 ns | 751,931.3 ns | 18.6 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 69,205.4 ns ±3,229.3 | 636,268.8 ns | 726,512.5 ns | 728,137.5 ns | 14.4 K/s | - |

#### req/http_keepalive

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · iocp | 65,933.7 ns ±3,395.9 | 1.7 ms | 2 ms | 16.4 ms | 15.2 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 68,175 ns ±2,462.8 | 1.6 ms | 2.2 ms | 2.2 ms | 14.7 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · iocp | 71,311.3 ns ±2,195.3 | 1.7 ms | 16.2 ms | 16.5 ms | 14 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 101,251 ns ±1,367.7 | 1.6 ms | 1.9 ms | 2.1 ms | 9.9 K/s | - |

#### req/https_keepalive

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-req | hio_req 0.1 · bench-req · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 78,157.9 ns ±1,488 | 1.5 ms | 2.8 ms | 3 ms | 12.8 K/s | - |
| hyper-mt | hyper 1.13 · bench-hyper · t4 · iocp | 78,849.9 ns ±1,164.4 | 1.5 ms | 1.7 ms | 1.8 ms | 12.7 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · iocp | 87,422.6 ns ±4,674.9 | 1.5 ms | 2.6 ms | 2.9 ms | 11.4 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 121,499.1 ns ±5,040 | 1.5 ms | 2.6 ms | 2.7 ms | 8.2 K/s | - |

#### slab/dense_insert_remove

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 2 ns ±0 | 1.8 ns | 2.2 ns | 28.3 ns | 490.4 M/s | - |
| hio-dense | hio_slab 0.1 · default · t0 · none | 2.5 ns ±0.1 | 2.3 ns | 34.8 ns | 130.5 ns | 393.7 M/s | - |

#### slab/dense_lookup_hot

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-dense | hio_slab 0.1 · default · t0 · none | 1 ns ±0 | 1.1 ns | 1.1 ns | 1.2 ns | 1,010.7 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 1.5 ns ±0 | 1.5 ns | 1.6 ns | 1.8 ns | 678.7 M/s | - |

#### slab/gen_insert_remove

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 2 ns ±0.1 | 2 ns | 2.2 ns | 2.2 ns | 495.4 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 2.1 ns ±0.1 | 2.1 ns | 2.1 ns | 2.3 ns | 482.4 M/s | - |
| hio-gen | hio_slab 0.1 · default · t0 · none | 5 ns ±0.1 | 5 ns | 9 ns | 74 ns | 199 M/s | - |

#### slab/gen_lookup_hot

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-gen | hio_slab 0.1 · default · t0 · none | 1.2 ns ±0 | 1.4 ns | 1.6 ns | 1.7 ns | 803.9 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 1.5 ns ±0 | 1.5 ns | 1.5 ns | 1.8 ns | 669.7 M/s | - |
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 1.5 ns ±0.1 | 2.3 ns | 2.6 ns | 2.8 ns | 647.3 M/s | - |

#### slab/insert_remove

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 2 ns ±0.1 | 2.2 ns | 2.2 ns | 2.6 ns | 494.4 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 2 ns ±0.1 | 1.8 ns | 1.8 ns | 2.2 ns | 493.1 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 7.5 ns ±0.2 | 8.2 ns | 9 ns | 10.4 ns | 133.6 M/s | - |

#### slab/lookup_hot

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 1.5 ns ±0 | 1.5 ns | 1.6 ns | 1.8 ns | 672.9 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 1.6 ns ±0 | 1.7 ns | 1.7 ns | 1.7 ns | 641.3 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 2.3 ns ±0 | 4.1 ns | 4.8 ns | 4.8 ns | 437.3 M/s | - |

#### spawn/blocking_batch64

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · iocp | 136,287.1 ns ±2,868.8 | 1,876.6 ns | 4,976.6 ns | 5,679.7 ns | 7.3 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 286,556.1 ns ±13,125.2 | 5,564.1 ns | 17,439.1 ns | 18,809.4 ns | 3.5 K/s | - |

#### spawn/blocking_round

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · iocp | 6,647.8 ns ±217.8 | 13,000 ns | 16,800 ns | 17,800 ns | 150.4 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · iocp | 13,509.1 ns ±149.4 | 17,800 ns | 27,100 ns | 37,400 ns | 74 K/s | - |

#### spawn/done

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 65.5 ns ±2.1 | 68.8 ns | 75 ns | 125 ns | 15.3 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · iocp | 158.9 ns ±6 | 171.4 ns | 228.6 ns | 1,200 ns | 6.3 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 309.3 ns ±10.5 | 950 ns | 975 ns | 1,450 ns | 3.2 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · iocp | 478.8 ns ±14.4 | 933.3 ns | 1,433.3 ns | 5,533.3 ns | 2.1 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · iocp | 10,779.5 ns ±1,281.3 | 16,900 ns | 31,900 ns | 33,200 ns | 92.8 K/s | - |

#### spawn/many_batch

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 5,153.1 ns ±100.8 | 79.7 ns | 81.3 ns | 84.4 ns | 194.1 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · iocp | 7,431.7 ns ±22.5 | 117.2 ns | 123.4 ns | 195.3 ns | 134.6 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 14,049.2 ns ±720.4 | 273.4 ns | 406.3 ns | 410.9 ns | 71.2 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · iocp | 15,004.8 ns ±251.2 | 239.1 ns | 334.4 ns | 435.9 ns | 66.6 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · iocp | 27,389.2 ns ±955.6 | 423.4 ns | 632.8 ns | 693.8 ns | 36.5 K/s | - |

#### spawn/remote_wake

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-mesh | hio-mesh · t1 · none | 24,002 ns ±5,095.1 | 7,000 ns | 20,000 ns | 33,600 ns | 41.7 K/s | - |

#### spawn/yield_rt

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 22.5 ns ±0.7 | 24.4 ns | 26.7 ns | 31.1 ns | 44.4 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · iocp | 35.5 ns ±0.7 | 51.7 ns | 58.6 ns | 75.9 ns | 28.1 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · iocp | 45 ns ±1.5 | 60.9 ns | 87 ns | 108.7 ns | 22.2 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · iocp | 72.6 ns ±0.6 | 128.6 ns | 142.9 ns | 307.1 ns | 13.8 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 1,719.9 ns ±18.5 | 4,100 ns | 7,600 ns | 12,700 ns | 581.4 K/s | - |

#### sync/gate_round

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 0.6 ns ±0 | 0.8 ns | 0.8 ns | 2.1 ns | 1,627.5 M/s | - |

#### sync/mpsc_pair

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 19 ns ±0.4 | 30.2 ns | 39.6 ns | 83 ns | 52.6 M/s | 52.6 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 113 ns ±1.1 | 466.7 ns | 733.3 ns | 822.2 ns | 8.8 M/s | 8.8 M msg/s |

#### sync/mutex_lock

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 5.4 ns ±0.2 | 5.9 ns | 6.5 ns | 12.9 ns | 185.4 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 59.8 ns ±0.7 | 200 ns | 305.9 ns | 370.6 ns | 16.7 M/s | - |

#### sync/notify_pingpong

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 69 ns ±0,6 | 86,7 ns | 100 ns | 206,7 ns | 14,5 M/s | 14,5 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 298,8 ns ±4,6 | 1 100 ns | 1 675 ns | 2 775 ns | 3,3 M/s | 3,3 M msg/s |

#### sync/oneshot_rt

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 61,1 ns ±1,3 | 76,5 ns | 88,2 ns | 170,6 ns | 16,4 M/s | 16,4 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 116,5 ns ±5,8 | 411,1 ns | 655,6 ns | 722,2 ns | 8,6 M/s | 8,6 M msg/s |

#### sync/rwlock_read

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 5,5 ns ±0,1 | 6 ns | 6,5 ns | 12 ns | 183,5 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 56,5 ns ±0,5 | 188,9 ns | 205,6 ns | 427,8 ns | 17,7 M/s | - |

#### sync/rwlock_write

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 5,4 ns ±0 | 5,9 ns | 7 ns | 13 ns | 184,6 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 60,4 ns ±0,5 | 223,5 ns | 235,3 ns | 423,5 ns | 16,6 M/s | - |

#### sync/sem_round

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 7,7 ns ±0,2 | 9,2 ns | 16,8 ns | 18,3 ns | 130,7 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 62,9 ns ±0,3 | 337,5 ns | 575 ns | 1 531,3 ns | 15,9 M/s | - |

#### timer/arm_cancel

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 26,9 ns ±0,5 | 31,6 ns | 34,2 ns | 55,3 ns | 37,2 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · iocp | 106,3 ns ±1,6 | 110 ns | 120 ns | 160 ns | 9,4 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · iocp | 170,5 ns ±2,1 | 233,3 ns | 300 ns | 533,3 ns | 5,9 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · iocp | 179,2 ns ±16,4 | 366,7 ns | 550 ns | 616,7 ns | 5,6 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 376,6 ns ±3,4 | 34 966,7 ns | 42 100 ns | 51 300 ns | 2,7 M/s | - |

#### timer/fire_batch

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| compio | compio 0.19 · bench-compio · t1 · iocp | 64 436,5 ns ±100,7 | 1 000 ns | 1 814,1 ns | 2 037,5 ns | 15,5 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · iocp | 15,9 ms ±85 233,3 | 250 131,2 ns | 263 932,8 ns | 266 746,9 ns | 0,1 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · iocp | 16 ms ±115 600 | 249 560,9 ns | 268 418,8 ns | 268 634,4 ns | 0,1 K/s | - |

#### timer/fire_batch_virtual

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 94 089 ns ±2 614,1 | 94,8 ns | 120,7 ns | 126,5 ns | 10,6 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 620 568,3 ns ±13 671,3 | 633,8 ns | 672 ns | 742,3 ns | 1,6 K/s | - |

#### timer/timeout_ready

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| compio | compio 0.19 · bench-compio · t1 · iocp | 4 ns ±0,1 | 4,4 ns | 6,4 ns | 8 ns | 249,8 M/s | - |
| hio | hio 0.1 · default · t1 · hio_exec | 9 ns ±0,1 | 10,7 ns | 11,6 ns | 21,4 ns | 111,4 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · iocp | 42,4 ns ±1,4 | 66,7 ns | 170,8 ns | 945,8 ns | 23,6 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · iocp | 49,8 ns ±0,7 | 190,5 ns | 342,9 ns | 457,1 ns | 20,1 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · iocp | 83,3 ns ±1,1 | 123,1 ns | 130,8 ns | 253,8 ns | 12 M/s | - |

#### tls/echo_4k

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_tls 0.1 · bench-tls · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 53 506,2 ns ±552,4 | 56 900 ns | 101 300 ns | 109 200 ns | 18,7 K/s | - |
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · iocp | 92 614,6 ns ±2 740,3 | 88 200 ns | 156 500 ns | 162 400 ns | 10,8 K/s | - |

#### tls/handshake_full

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_tls 0.1 · bench-tls · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 1,3 ms ±35 064,8 | 1,1 ms | 1,4 ms | 1,4 ms | 0,8 K/s | - |
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · iocp | 8,5 ms ±288 330,7 | 1,2 ms | 16,5 ms | 31,8 ms | 0,1 K/s | - |

#### tls/handshake_resume

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_tls 0.1 · bench-tls · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 760 030 ns ±40 773 | 893 400 ns | 967 000 ns | 1 ms | 1,3 K/s | - |
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · iocp | 6,7 ms ±629 911,3 | 1,2 ms | 25,5 ms | 27,8 ms | 0,1 K/s | - |

#### tls/pipe_64k

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · iocp | 16,1 ms ±187 300 | 16,1 ms | 16,7 ms | 16,7 ms | 0,1 K/s | 1 GB/s |
| hio | hio_tls 0.1 · bench-tls · t1 · iocp · balanced / page 4096B / interrupt / sq 256 / blk 8 | 23,3 ms ±351 800 | 23,3 ms | 47,5 ms | 47,5 ms | 0 K/s | 719,1 MB/s |

### 6t (linux/aarch64, 1 wątek)

Sygnatura `6bb0a9a510efe1e5`

#### buf/alloc_free_1m

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 35 680,2 ns ±964,4 | 20 833 ns | 429 844 ns | 433 959 ns | 28 K/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 36 089,8 ns ±717,9 | 20 781 ns | 341 511 ns | 496 511 ns | 27,7 K/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 36 179,4 ns ±858,3 | 25 000 ns | 431 667 ns | 434 844 ns | 27,6 K/s | - |
| vec | std · std · t0 · none | 36 444,4 ns ±1 253,6 | 24 479 ns | 396 041 ns | 431 198 ns | 27,4 K/s | - |

#### buf/alloc_free_4k

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| vec | std · std · t0 · none | 162,4 ns ±1,9 | 141,4 ns | 148,9 ns | 208,3 ns | 6,2 M/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 165,3 ns ±0,9 | 141,4 ns | 290,3 ns | 7 976,1 ns | 6 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 172,1 ns ±0,9 | 156,2 ns | 243,2 ns | 32 586,8 ns | 5,8 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 178,1 ns ±2,3 | 156,3 ns | 286,5 ns | 16 224 ns | 5,6 M/s | - |

#### buf/alloc_free_64b

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| vec | std · std · t0 · none | 163,4 ns ±3,1 | 141,4 ns | 252,9 ns | 11 480,6 ns | 6,1 M/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 165,8 ns ±1,5 | 141,4 ns | 11 406,3 ns | 11 741,1 ns | 6 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 172,8 ns ±1,2 | 156,3 ns | 9 878,5 ns | 18 506,8 ns | 5,8 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 177,6 ns ±2,2 | 156,3 ns | 9 296,8 ns | 21 527,8 ns | 5,6 M/s | - |

#### buf/alloc_free_64k

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| bytes | bytes 1.12 · bench-bytes · t0 · none | 35 733,8 ns ±866,4 | 21 146 ns | 212 448 ns | 375 208 ns | 28 K/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 36 091,4 ns ±1 245 | 20 677 ns | 228 698 ns | 335 886 ns | 27,7 K/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 36 407,4 ns ±2 085,3 | 20 886 ns | 331 250 ns | 332 240 ns | 27,5 K/s | - |
| vec | std · std · t0 · none | 37 148,2 ns ±2 547 | 20 781 ns | 355 573 ns | 356 459 ns | 26,9 K/s | - |

#### buf/clone_handle

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 21,2 ns ±0,2 | 18,5 ns | 1 616,8 ns | 2 279,7 ns | 47,1 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 80,8 ns ±0,9 | 72,2 ns | 6 129,8 ns | 7 740,4 ns | 12,4 M/s | - |
| vec | std · std · t0 · none | 1 184,3 ns ±14,6 | 990 ns | 1 875 ns | 61 198 ns | 844,4 K/s | 3,5 GB/s |

#### buf/fill

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| vec | std · std · t0 · none | 506,3 ns ±4,7 | 443 ns | 703,5 ns | 63 021 ns | 2 M/s | 8,1 GB/s |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 516,8 ns ±8,4 | 468,5 ns | 1 536,5 ns | 42 812,5 ns | 1,9 M/s | 7,9 GB/s |
| hio-local | hio_buf 0.1 · default · t0 · none | 519,5 ns ±6 | 443 ns | 547 ns | 16 823 ns | 1,9 M/s | 7,9 GB/s |

#### buf/pool_1m

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 23,3 ns ±0,2 | 20,6 ns | 21,8 ns | 36,3 ns | 42,9 M/s | - |

#### buf/pool_4k

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 138,4 ns ±1,9 | 123,6 ns | 260,4 ns | 17 291,6 ns | 7,2 M/s | - |

#### buf/pool_64b

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 136,1 ns ±1,2 | 117,3 ns | 397,3 ns | 13 964,9 ns | 7,3 M/s | - |

#### buf/pool_64k

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 141,5 ns ±2,5 | 123,8 ns | 416,8 ns | 14 140,6 ns | 7,1 M/s | - |

#### buf/split_view

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 16,8 ns ±0,1 | 14,8 ns | 891,5 ns | 1 249,1 ns | 59,6 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 89,2 ns ±1,4 | 78,2 ns | 151,9 ns | 316,8 ns | 11,2 M/s | - |

#### chan/async_spsc_b100

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 190,1 ns ±1,5 | 1 840,3 ns | 25 503,5 ns | 25 625 ns | 5,3 M/s | 5,3 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 253,1 ns ±3,5 | 3 320,3 ns | 50 911,5 ns | 65 716 ns | 4 M/s | 4 M msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 301,8 ns ±5,9 | 2 773,5 ns | 36 067,8 ns | 36 197,8 ns | 3,3 M/s | 3,3 M msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 348,8 ns ±3,2 | 3 923,7 ns | 83 420 ns | 87 187,7 ns | 2,9 M/s | 2,9 M msg/s |
| async-channel | async-channel 2.5 · bench-chan · t1 · none | 576,2 ns ±4,6 | 6 745 ns | 74 896 ns | 75 495 ns | 1,7 M/s | 1,7 M msg/s |

#### chan/mpmc16_b100

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| flume | flume 0.12 · bench-chan · t0 · none | 2 879,1 ns ±571,3 | 187 382,8 ns | 225 703,1 ns | 232 155 ns | 347,3 K/s | 347,3 K msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 3 254,8 ns ±645 | 164 746,1 ns | 200 598,9 ns | 222 659,5 ns | 307,2 K/s | 307 K msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 5 629,8 ns ±563,7 | 182 799,5 ns | 216 263,1 ns | 218 131,5 ns | 177,6 K/s | 177,6 K msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 9 337,7 ns ±3 191,7 | 197 630,2 ns | 253 909,5 ns | 268 899,8 ns | 107,1 K/s | 106,9 K msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 32,7 ms ±1 978 074 | 2,1 ms | 5,8 ms | 6 ms | 0 K/s | 0,5 K msg/s |

#### chan/mpmc16_unbounded

| Implementacja | Metadane | Czas na operację | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| flume | flume 0.12 · bench-chan · t0 · none | 175.2 ns ±2.7 | 180,794.3 ns | 214,593.1 ns | 387,154.9 ns | 5.7 M/s | 5.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 230.2 ns ±5.5 | 168,883.5 ns | 211,712.3 ns | 218,108.7 ns | 4.3 M/s | 4.3 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 926 ns ±502.3 | 186,396.5 ns | 208,613.3 ns | 232,399.1 ns | 1.1 M/s | 1.1 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 1,019.1 ns ±534.9 | 172,246.1 ns | 208,522.1 ns | 209,117.8 ns | 981.3 K/s | 981.2 K msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 33.8 ms ±21,903,646 | 2.1 ms | 5.8 ms | 6.6 ms | 0 K/s | 0.5 K msg/s |

#### chan/mpmc2_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 339.6 ns ±10.8 | 2 ms | 5.6 ms | 5.7 ms | 2.9 M/s | 2.9 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 351.7 ns ±36.4 | 134,453 ns | 337,838.5 ns | 359,218.5 ns | 2.8 M/s | 2.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 375.6 ns ±5.2 | 163,750 ns | 423,958 ns | 444,479.5 ns | 2.7 M/s | 2.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 432.3 ns ±7.6 | 134,167 ns | 361,588.5 ns | 444,193 ns | 2.3 M/s | 2.3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 877.9 ns ±21.1 | 218,125 ns | 416,484 ns | 418,541.5 ns | 1.1 M/s | 1.1 M msg/s |

#### chan/mpmc2_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 262.4 ns ±50.1 | 1.1 ms | 3.5 ms | 3.5 ms | 3.8 M/s | 3.8 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 284.9 ns ±37.3 | 72,578 ns | 227,057.3 ns | 285,208.5 ns | 3.5 M/s | 3.5 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 353.5 ns ±116.4 | 151,172 ns | 334,062.5 ns | 336,875 ns | 2.8 M/s | 2.8 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 439.4 ns ±123 | 154,922 ns | 317,760.5 ns | 422,786.5 ns | 2.3 M/s | 2.3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 3,752.7 ns ±3,574.6 | 121,432.5 ns | 372,213.5 ns | 424,557 ns | 266.5 K/s | 266.5 K msg/s |

#### chan/mpmc4_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 392.6 ns ±31.5 | 1.9 ms | 5.7 ms | 5.7 ms | 2.5 M/s | 2.5 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 420 ns ±32.7 | 227,877.5 ns | 301,145.8 ns | 304,075.5 ns | 2.4 M/s | 2.4 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 439.5 ns ±42.1 | 189,440 ns | 251,888 ns | 283,854.3 ns | 2.3 M/s | 2.3 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 487.7 ns ±23.5 | 160,599 ns | 262,330.8 ns | 303,815 ns | 2.1 M/s | 2.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 779.4 ns ±69.5 | 197,903.8 ns | 303,997.3 ns | 322,343.8 ns | 1.3 M/s | 1.3 M msg/s |

#### chan/mpmc4_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| flume | flume 0.12 · bench-chan · t0 · none | 169.1 ns ±5.2 | 177,226.5 ns | 438,294.3 ns | 452,500 ns | 5.9 M/s | 5.9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 176.6 ns ±17.2 | 2.2 ms | 7 ms | 7 ms | 5.7 M/s | 5.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 288.4 ns ±24.3 | 180,885.5 ns | 263,476.5 ns | 268,619.8 ns | 3.5 M/s | 3.5 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 348.9 ns ±71.7 | 184,192.8 ns | 317,682.3 ns | 329,453.3 ns | 2.9 M/s | 2.9 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 511 ns ±183.6 | 173,606.8 ns | 253,255.3 ns | 270,442.8 ns | 2 M/s | 2 M msg/s |

#### chan/mpmc8_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 511.3 ns ±31.4 | 204,778.8 ns | 252,643.3 ns | 264,329.5 ns | 2 M/s | 2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 630.6 ns ±70.3 | 172,994.9 ns | 229,270.9 ns | 238,600.3 ns | 1.6 M/s | 1.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 631.7 ns ±69.3 | 162,213.5 ns | 238,313.8 ns | 244,908.9 ns | 1.6 M/s | 1.6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 1,288.4 ns ±405.4 | 186,849 ns | 246,282.6 ns | 266,425.8 ns | 776.1 K/s | 776 K msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 26.2 ms ±15,002,656 | 2 ms | 5.4 ms | 5.6 ms | 0 K/s | 0.3 K msg/s |

#### chan/mpmc8_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| flume | flume 0.12 · bench-chan · t0 · none | 171.7 ns ±5.5 | 181,556 ns | 383,229.1 ns | 461,328.1 ns | 5.8 M/s | 5.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 994.3 ns ±217.2 | 171,640.6 ns | 236,556 ns | 264,296.9 ns | 1 M/s | 1 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 1,105.1 ns ±244.7 | 182,955.8 ns | 252,421.9 ns | 255,306 ns | 904.9 K/s | 904.9 K msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 1,115.6 ns ±889.7 | 173,294.3 ns | 239,257.8 ns | 242,923.3 ns | 896.4 K/s | 896.4 K msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 7.9 ms ±6,628,255 | 2.1 ms | 5.8 ms | 5.9 ms | 0.1 K/s | 0.5 K msg/s |

#### chan/mpsc16_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 36,388.3 ns ±2,218 | 69,345.7 ns | 116,715.5 ns | 121,230.5 ns | 27.5 K/s | 27.4 K msg/s |
| std | std · std · t0 · none | 54,609.6 ns ±454.6 | 65,725.9 ns | 102,327.4 ns | 112,893.9 ns | 18.3 K/s | 18.3 K msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 54,659.5 ns ±446.2 | 69,208.9 ns | 119,248.1 ns | 161,699.3 ns | 18.3 K/s | 18.2 K msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 76,050.9 ns ±636.3 | 68,593.8 ns | 142,779.9 ns | 160,065.1 ns | 13.1 K/s | 13 K msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 111,084 ns ±4,281.8 | 68,655.6 ns | 153,574.2 ns | 173,971.4 ns | 9 K/s | 9 K msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 111,213 ns ±2,339.5 | 65,524.1 ns | 111,686.2 ns | 118,655.6 ns | 9 K/s | 9 K msg/s |

#### chan/mpsc16_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 145.7 ns ±2.1 | 69,218.8 ns | 179,313.1 ns | 180,052.1 ns | 6.9 M/s | 6.9 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 176.6 ns ±3.4 | 68,671.9 ns | 119,528 ns | 124,814.4 ns | 5.7 M/s | 5.7 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 210.8 ns ±0.6 | 66,438.8 ns | 128,245.4 ns | 132,194 ns | 4.7 M/s | 4.7 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 339.5 ns ±1.9 | 68,346.3 ns | 122,640 ns | 124,554 ns | 2.9 M/s | 2.9 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 367.7 ns ±7.6 | 68,447.3 ns | 124,147.1 ns | 126,302.1 ns | 2.7 M/s | 2.7 M msg/s |
| std | std · std · t0 · none | 378.2 ns ±13.3 | 64,622.4 ns | 113,697.9 ns | 120,384.1 ns | 2.6 M/s | 2.6 M msg/s |

#### chan/mpsc1_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 287.5 ns ±2.2 | 18,932.5 ns | 63,229 ns | 64,687.5 ns | 3.5 M/s | 3.5 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 293.6 ns ±2.2 | 17,278.5 ns | 70,377.5 ns | 94,778.8 ns | 3.4 M/s | 3.4 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 463.2 ns ±13.2 | 37,118 ns | 103,715 ns | 186,059 ns | 2.2 M/s | 2.2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 2,091 ns ±118.1 | 80,625 ns | 200,469 ns | 288,125 ns | 478.2 K/s | 478.2 K msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 49,905.1 ns ±475.1 | 97,552 ns | 356,562 ns | 374,947 ns | 20 K/s | 20 K msg/s |
| std | std · std · t0 · none | 54,163.2 ns ±1,128.5 | 96,250 ns | 453,802 ns | 566,145 ns | 18.5 K/s | 18.5 K msg/s |

#### chan/mpsc1_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 156.4 ns ±3.3 | 10,044.7 ns | 43,072.9 ns | 46,227.7 ns | 6.4 M/s | 6.4 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 158.1 ns ±11.4 | 10,319.9 ns | 49,881 ns | 62,232.1 ns | 6.3 M/s | 6.3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 218.1 ns ±5.9 | 19,583.4 ns | 105,656.2 ns | 107,895.8 ns | 4.6 M/s | 4.6 M msg/s |
| std | std · std · t0 · none | 293.3 ns ±5.2 | 16,237 ns | 127,018.3 ns | 135,247.3 ns | 3.4 M/s | 3.4 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 306.5 ns ±13.9 | 16,054.8 ns | 123,815.3 ns | 140,260.5 ns | 3.3 M/s | 3.3 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 320 ns ±8.3 | 25,065 ns | 81,211 ns | 132,343.8 ns | 3.1 M/s | 3.1 M msg/s |

#### chan/mpsc2_b100

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 602.1 ns ±6.5 | 59,193 ns | 261,510.5 ns | 337,213.5 ns | 1.7 M/s | 1.7 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 639.6 ns ±5.9 | 80,937.5 ns | 143,958.5 ns | 157,291.5 ns | 1.6 M/s | 1.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 2,905.8 ns ±82.9 | 64,427 ns | 214,349 ns | 277,552 ns | 344.1 K/s | 344.1 K msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 3,176.6 ns ±154.2 | 81,067.5 ns | 214,323 ns | 351,822.5 ns | 314.8 K/s | 314.8 K msg/s |
| std | std · std · t0 · none | 50,866.5 ns ±495.9 | 70,000 ns | 191,120 ns | 226,145.5 ns | 19.7 K/s | 19.7 K msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 53,810.8 ns ±714.1 | 100,625 ns | 189,791.5 ns | 318,619.5 ns | 18.6 K/s | 18.6 K msg/s |

#### chan/mpsc2_unbounded

| Implementacja | Metadane | Czas jednostkowy | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 161.3 ns ±2.4 | 15,104.2 ns | 92,864.7 ns | 108,211.8 ns | 6.2 M/s | 6.2 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 188 ns ±18.5 | 24,149.3 ns | 68,533 ns | 85,677.2 ns | 5.3 M/s | 5.3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 212.3 ns ±5.1 | 37,122.5 ns | 120,755.3 ns | 139,427 ns | 4.7 M/s | 4.7 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 343 ns ±22.5 | 77,239.5 ns | 309,479 ns | 311,693 ns | 2.9 M/s | 2.9 M msg/s |
| std | std · std · t0 · none | 360.8 ns ±29.5 | 72,812.5 ns | 205,990 ns | 292,838.5 ns | 2.8 M/s | 2.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 408.9 ns ±21.5 | 80,182 ns | 164,505.5 ns | 184,583 ns | 2.4 M/s | 2.4 M msg/s |

#### chan/mpsc4_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 1,452.6 ns ±21 | 66,132.8 ns | 198,763 ns | 204,036.5 ns | 688.4 K/s | 688.4 K msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 2,448.9 ns ±6.7 | 70,065 ns | 149,883 ns | 178,203 ns | 408.3 K/s | 408.3 K msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 7,272.9 ns ±88.7 | 73,047 ns | 148,125 ns | 161,015.5 ns | 137.5 K/s | 137.5 K msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 53,690.3 ns ±739.6 | 59,271 ns | 163,554.8 ns | 177,982 ns | 18.6 K/s | 18.6 K msg/s |
| std | std · std · t0 · none | 54,900.5 ns ±1,160 | 75,989.5 ns | 199,231.8 ns | 222,617.3 ns | 18.2 K/s | 18.2 K msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 83,143.3 ns ±601.3 | 67,890.5 ns | 230,455.8 ns | 250,156.3 ns | 12 K/s | 12 K msg/s |

#### chan/mpsc4_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 144.5 ns ±3 | 45,104 ns | 180,117 ns | 188,359.3 ns | 6.9 M/s | 6.9 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 164.1 ns ±2.6 | 63,763 ns | 178,021 ns | 196,067.8 ns | 6.1 M/s | 6.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 218.3 ns ±5.7 | 75,872.3 ns | 220,026 ns | 257,383 ns | 4.6 M/s | 4.6 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 316.1 ns ±5.1 | 55,416.8 ns | 170,690.3 ns | 216,471.3 ns | 3.2 M/s | 3.2 M msg/s |
| std | std · std · t0 · none | 334.6 ns ±13.7 | 55,338.5 ns | 171,419.3 ns | 218,320.3 ns | 3 M/s | 3 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 337.7 ns ±10 | 44,856.8 ns | 169,466.3 ns | 179,492.3 ns | 3 M/s | 3 M msg/s |

#### chan/mpsc8_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 7,959 ns ±89.2 | 66,816.4 ns | 122,591.1 ns | 127,513 ns | 125.6 K/s | 125.6 K msg/s |
| std | std · std · t0 · none | 56,662.9 ns ±1,115.6 | 67,076.8 ns | 123,125 ns | 133,587.3 ns | 17.6 K/s | 17.6 K msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 56,781.3 ns ±911 | 74,023.5 ns | 176,510.5 ns | 177,239.5 ns | 17.6 K/s | 17.6 K msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 75,367.5 ns ±2,240.9 | 69,524.6 ns | 132,018.1 ns | 139,336 ns | 13.3 K/s | 13.2 K msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 83,858.4 ns ±2,336.7 | 78,001.3 ns | 136,588.5 ns | 147,037.8 ns | 11.9 K/s | 11.9 K msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 115,904.5 ns ±2,519.4 | 67,330.8 ns | 127,806 ns | 128,691.4 ns | 8.6 K/s | 8.6 K msg/s |

#### chan/mpsc8_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 141.6 ns ±1.1 | 66,660.1 ns | 132,083.4 ns | 139,668 ns | 7.1 M/s | 7.1 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 170.6 ns ±2 | 69,004 ns | 126,022.1 ns | 130,729.1 ns | 5.9 M/s | 5.9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 204.8 ns ±2.1 | 71,412.8 ns | 181,666.6 ns | 186,093.8 ns | 4.9 M/s | 4.9 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 326.3 ns ±1.9 | 75,859.4 ns | 119,231.8 ns | 124,726.5 ns | 3.1 M/s | 3.1 M msg/s |
| std | std · std · t0 · none | 352.7 ns ±11.4 | 70,839.9 ns | 125,429.8 ns | 128,554.6 ns | 2.8 M/s | 2.8 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 357.6 ns ±10.8 | 74,440.1 ns | 129,785.1 ns | 131,679.6 ns | 2.8 M/s | 2.8 M msg/s |

#### chan/multiplex4

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 1,989.1 ns ±34.1 | 69,895.8 ns | 150,976.8 ns | 170,924.5 ns | 502.7 K/s | 502.7 K msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 3,238 ns ±48.7 | 63,294.3 ns | 161,523.5 ns | 192,604.3 ns | 308.8 K/s | 308.8 K msg/s |

#### chan/oneshot_rt

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 1,878.7 ns ±32.5 | 9,323 ns | 162,813 ns | 320,052 ns | 532.3 K/s | 532.3 K msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 2,024.2 ns ±17.8 | 9,271 ns | 130,885 ns | 131,511 ns | 494 K/s | 494 K msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 2,103.6 ns ±19.9 | 9,375 ns | 202,865 ns | 610,416 ns | 475.4 K/s | 475.4 K msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 3,018.6 ns ±52.4 | 10,208 ns | 158,281 ns | 160,521 ns | 331.3 K/s | 331.3 K msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 4,062.7 ns ±64.6 | 11,354 ns | 130,365 ns | 291,979 ns | 246.1 K/s | 246.1 K msg/s |

#### chan/rt_mpmc4_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 278.6 ns ±3.2 | 2,838.5 ns | 39,570.3 ns | 76,653.5 ns | 3.6 M/s | 3.6 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 322.3 ns ±2.8 | 4,765.5 ns | 41,406.3 ns | 42,825.5 ns | 3.1 M/s | 3.1 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 643.9 ns ±4.5 | 5,338.5 ns | 54,857 ns | 118,255.3 ns | 1.6 M/s | 1.6 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none · receiver tokio mpsc nie jest klonowalny | Niedostępne | - | - | - | - | - |

#### chan/rt_mpsc4_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 239 ns ±2.3 | 3,593.8 ns | 41,562.5 ns | 44,192.8 ns | 4.2 M/s | 4.2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 280.8 ns ±2.8 | 1,783.8 ns | 31,432.2 ns | 47,122.5 ns | 3.6 M/s | 3.6 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 305.7 ns ±1.6 | 3,646 ns | 34,765.5 ns | 131,080.8 ns | 3.3 M/s | 3.3 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 576.1 ns ±7.3 | 3,880.3 ns | 65,846.3 ns | 94,205.5 ns | 1.7 M/s | 1.7 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 604.7 ns ±5.4 | 4,244.8 ns | 66,523.5 ns | 67,031.3 ns | 1.7 M/s | 1.7 M msg/s |

#### chan/rt_multiplex4

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 369 ns ±6.3 | 3,932.3 ns | 32,695.3 ns | 33,919.3 ns | 2.7 M/s | 2.7 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 516.8 ns ±4.8 | 4,257.8 ns | 66,146 ns | 66,549.5 ns | 1.9 M/s | 1.9 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 652.4 ns ±10.2 | 4,661.3 ns | 49,752.5 ns | 50,755.3 ns | 1.5 M/s | 1.5 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 799.8 ns ±5.6 | 6,510.5 ns | 88,593.8 ns | 115,807.3 ns | 1.3 M/s | 1.3 M msg/s |

#### chan/rt_oneshot

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 1,271.5 ns ±8.1 | 1,615 ns | 60,833 ns | 115,677 ns | 786.5 K/s | 786.5 K msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 2,033.2 ns ±37.3 | 9,479 ns | 119,323 ns | 128,073 ns | 491.8 K/s | 491.8 K msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 3,147.1 ns ±44.6 | 10,573 ns | 120,990 ns | 126,771 ns | 317.8 K/s | 317.8 K msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 5,481.3 ns ±91.5 | 12,239 ns | 200,938 ns | 204,167 ns | 182.4 K/s | 182.4 K msg/s |

#### chan/rt_select4_rr

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 529.3 ns ±7.6 | 4,414 ns | 42,044.3 ns | 108,190.3 ns | 1.9 M/s | 1.9 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 653.7 ns ±10.1 | 4,648.5 ns | 50,429.8 ns | 51,497.3 ns | 1.5 M/s | 1.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 665.6 ns ±11.3 | 5,117.3 ns | 40,299.5 ns | 40,664 ns | 1.5 M/s | 1.5 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 805.6 ns ±4.5 | 6,458.5 ns | 50,481.8 ns | 50,677.3 ns | 1.2 M/s | 1.2 M msg/s |

#### chan/rt_spsc_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 189.1 ns ±2.4 | 1,831.7 ns | 24,297 ns | 24,574.7 ns | 5.3 M/s | 5.3 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 245.1 ns ±1.9 | 875 ns | 17,510.4 ns | 42,729.2 ns | 4.1 M/s | 4.1 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 294.6 ns ±5.8 | 2,799.5 ns | 46,745 ns | 123,971.3 ns | 3.4 M/s | 3.4 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 559.9 ns ±7.1 | 5,937.5 ns | 64,192.5 ns | 65,755 ns | 1.8 M/s | 1.8 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 578.1 ns ±4.4 | 6,745 ns | 68,099 ns | 72,682.5 ns | 1.7 M/s | 1.7 M msg/s |

#### chan/select4_bias

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 1,416.5 ns ±14.3 | 78,828.3 ns | 199,427.3 ns | 242,838.5 ns | 705.9 K/s | 705.9 K msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 3,140.8 ns ±62.8 | 60,416.8 ns | 164,961 ns | 165,052 ns | 318.4 K/s | 318.4 K msg/s |

#### chan/select4_rand

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 3,234.7 ns ±67.4 | 70,338.5 ns | 223,463.5 ns | 277,109.5 ns | 309.1 K/s | 309.1 K msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 4,433.8 ns ±77.5 | 70,807.3 ns | 167,044.3 ns | 177,838.8 ns | 225.5 K/s | 225.5 K msg/s |

#### chan/select4_rr

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 2,790.5 ns ±78.1 | 79,778.8 ns | 189,166.8 ns | 195,013 ns | 358.4 K/s | 358.3 K msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 3,823.8 ns ±73.3 | 72,096.5 ns | 185,833.3 ns | 189,049.5 ns | 261.5 K/s | 261.5 K msg/s |

#### chan/spsc_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 243.7 ns ±4.3 | 15,197.8 ns | 44,625 ns | 45,833.2 ns | 4.1 M/s | 4.1 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 261 ns ±6.9 | 23,854.3 ns | 116,289 ns | 124,896 ns | 3.8 M/s | 3.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 294.5 ns ±2.8 | 19,205.8 ns | 55,547 ns | 55,898.5 ns | 3.4 M/s | 3.4 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 478.4 ns ±12.6 | 34,826.3 ns | 134,722.3 ns | 186,840 ns | 2.1 M/s | 2.1 M msg/s |
| std | std · std · t0 · none | 49,290.4 ns ±512.1 | 70,625 ns | 278,958 ns | 384,740 ns | 20.3 K/s | 20.3 K msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 50,026.9 ns ±933.3 | 93,229 ns | 367,969 ns | 415,886 ns | 20 K/s | 20 K msg/s |

#### chan/spsc_one

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 4,708.7 ns ±30.5 | 75,885 ns | 184,219 ns | 215,625 ns | 212.4 K/s | 212.4 K msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 15,465.3 ns ±250.6 | 97,448 ns | 355,052 ns | 362,396 ns | 64.7 K/s | 64.7 K msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 15,559.8 ns ±157.6 | 79,375 ns | 253,281 ns | 308,125 ns | 64.3 K/s | 64.3 K msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 17,250.7 ns ±265.6 | 76,198 ns | 275,520 ns | 298,802 ns | 58 K/s | 58 K msg/s |
| std | std · std · t0 · none | 54,188.6 ns ±510.4 | 70,729 ns | 310,677 ns | 420,989 ns | 18.5 K/s | 18.5 K msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 54,990.7 ns ±479.9 | 68,750 ns | 247,187 ns | 265,365 ns | 18.2 K/s | 18.2 K msg/s |

#### chan/spsc_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 111.7 ns ±7 | 10,486.1 ns | 62,175.9 ns | 71,076.4 ns | 9 M/s | 9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 151.9 ns ±2.8 | 9,367.6 ns | 48,154.7 ns | 90,751.6 ns | 6.6 M/s | 6.6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 219.7 ns ±6.4 | 22,312.4 ns | 84,916.6 ns | 108,895.8 ns | 4.6 M/s | 4.6 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 267.3 ns ±16.9 | 16,315.3 ns | 110,364.8 ns | 110,638 ns | 3.7 M/s | 3.7 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 292.3 ns ±14.8 | 17,278.5 ns | 121,015.5 ns | 135,507.8 ns | 3.4 M/s | 3.4 M msg/s |
| std | std · std · t0 · none | 303.4 ns ±13.3 | 27,734.3 ns | 82,421.8 ns | 83,411.3 ns | 3.3 M/s | 3.3 M msg/s |

#### chan/wg10k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio-chan-inline | hio_chan 0.1 · bench-hiochan · t0 · none | 231,635.9 ns ±1,250.4 | 22.6 ns | 44.9 ns | 47.5 ns | 4.3 K/s | - |
| crossfire-inline | crossfire 3.1 · bench-chan · t0 · none | 299,928.2 ns ±2,549.3 | 29.4 ns | 59.9 ns | 72.3 ns | 3.3 K/s | - |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 530,177.9 ns ±11,606.2 | 58.3 ns | 86.6 ns | 95.9 ns | 1.9 K/s | - |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 791,832 ns ±8,720.8 | 101.2 ns | 128.5 ns | 133.6 ns | 1.3 K/s | - |

#### dns/cache_hit

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| tokio-table | tokio 1.54 · bench-dns · t1 · epoll | 91.7 ns ±0.3 | 189.5 ns | 317.2 ns | 625 ns | 10.9 M/s | - |
| hio | hio_dns 0.1 · bench-dns · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 197.5 ns ±0.4 | 295.2 ns | 494.8 ns | 2,005.2 ns | 5.1 M/s | - |

#### dns/codec_decode_reply_a4

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 638.9 ns ±5.5 | 807 ns | 807.5 ns | 1,093.5 ns | 1.6 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 3,754.1 ns ±30 | 4,010 ns | 4,063 ns | 5,416 ns | 266.4 K/s | - |

#### dns/codec_encode_query

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 147.9 ns ±1.2 | 193.4 ns | 201 ns | 327.4 ns | 6.8 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 2,160.6 ns ±18.7 | 3,438 ns | 3,698 ns | 9,531 ns | 462.8 K/s | - |

#### dns/local_udp_query

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 128,886.4 ns ±1,230 | 119,687 ns | 222,031 ns | 232,188 ns | 7.8 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · epoll | 224,998.9 ns ±5,987.2 | 216,250 ns | 346,614 ns | 1.3 ms | 4.4 K/s | - |

#### dns/singleflight_64

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 8.4 ms ±104,344.6 | 130,277.5 ns | 156,215 ns | 161,384.3 ns | 0.1 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · epoll | 12.2 ms ±96,258.7 | 184,717.6 ns | 218,608.4 ns | 350,421.5 ns | 0.1 K/s | - |

#### fs/direct_rand_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · epoll · direct · balanced / page 4096B / interrupt / sq 64 / blk 1 | 225,484.3 ns ±1,271.3 | 344,323 ns | 386,928 ns | 568,125 ns | 4.4 K/s | 18.2 MB/s |

#### fs/direct_rand_4k_qd16

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · epoll · direct · balanced / page 4096B / interrupt / sq 64 / blk 1 | 3.1 ms ±13,494.8 | 3.3 ms | 4.1 ms | 7.1 ms | 0.3 K/s | 20.8 MB/s |

#### fs/direct_rand_write_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · epoll · direct · balanced / page 4096B / interrupt / sq 64 / blk 1 | 177,914.1 ns ±1,560.3 | 266,927 ns | 505,729 ns | 818,281 ns | 5.6 K/s | 23 MB/s |

#### fs/open_close

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 8,950.4 ns ±237.6 | 20,104 ns | 22,031 ns | 47,552 ns | 111.7 K/s | - |
| hio | hio_fs 0.1 · bench · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 44,276.7 ns ±418.2 | 64,323 ns | 84,948 ns | 112,344 ns | 22.6 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 54,022.6 ns ±806.3 | 75,573 ns | 97,240 ns | 166,771 ns | 18.5 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 60,017.2 ns ±1,126.5 | 87,865 ns | 118,385 ns | 192,344 ns | 16.7 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · io_uring unavailable | N/d | - | - | - | - | - |

#### fs/rand_read_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 7,532.1 ns ±268.4 | 25,104 ns | 30,781 ns | 191,563 ns | 132.8 K/s | 543.8 MB/s |
| hio | hio_fs 0.1 · bench · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 38,614.1 ns ±518.1 | 124,740 ns | 219,583 ns | 270,885 ns | 25.9 K/s | 106.1 MB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 103,874.1 ns ±3,175 | 195,937 ns | 296,667 ns | 499,062 ns | 9.6 K/s | 39.4 MB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 9 ms ±65,683.9 | 196,979 ns | 10.2 ms | 10.8 ms | 0.1 K/s | 0.5 MB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring · io_uring unavailable | N/d | - | - | - | - | - |

#### fs/seq_read_1m

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 46.5 ms ±283,334 | 46.5 ms | 57.2 ms | 57.2 ms | 0 K/s | 1.4 GB/s |
| hio | hio_fs 0.1 · bench · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 60.9 ms ±474,688 | 60.9 ms | 61.8 ms | 61.8 ms | 0 K/s | 1.1 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 69 ms ±817,709 | 69 ms | 80.4 ms | 80.4 ms | 0 K/s | 972.7 MB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 112.3 ms ±1,257,083 | 112.3 ms | 114.4 ms | 114.4 ms | 0 K/s | 597.5 MB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring · io_uring unavailable | N/d | - | - | - | - | - |

#### fs/seq_write_1m

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 97.4 ms ±385,833 | 97.4 ms | 98.3 ms | 98.3 ms | 0 K/s | 689.2 MB/s |
| std | std · std · t0 · thread | 97.4 ms ±734,428 | 97.4 ms | 99.3 ms | 99.3 ms | 0 K/s | 689.2 MB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 125.1 ms ±768,438 | 125.1 ms | 127.2 ms | 127.2 ms | 0 K/s | 536.3 MB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 163.5 ms ±649,166 | 163.5 ms | 174.4 ms | 174.4 ms | 0 K/s | 410.5 MB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring · io_uring unavailable | N/d | - | - | - | - | - |

#### fs/writev_batch

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 10,307.2 ns ±72.7 | 39,167 ns | 125,625 ns | 1.5 ms | 97 K/s | 1.6 GB/s |
| hio | hio_fs 0.1 · bench · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 44,984.1 ns ±788.9 | 149,114 ns | 263,698 ns | 2.1 ms | 22.2 K/s | 364.2 MB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring · io_uring unavailable | N/d | - | - | - | - | - |

#### mock/chaos_echo_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 16,358.3 ns ±120.7 | 16,979 ns | 29,427 ns | 39,219 ns | 61.1 K/s | 250.4 MB/s |

#### mock/tcp_echo_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 13,786.9 ns ±19.3 | 14,948 ns | 17,969 ns | 20,312 ns | 72.5 K/s | 297.1 MB/s |

#### mock/wake_storm

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 78.9 ns ±0.3 | 100.2 ns | 112.2 ns | 188.2 ns | 12.7 M/s | - |

#### net/tcp_conn_rate

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 748,109.5 ns ±10,696.8 | 1.2 ms | 1.6 ms | 1.9 ms | 1.3 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 912,296.2 ns ±16,153 | 1.1 ms | 1.8 ms | 2.1 ms | 1.1 K/s | - |
| hio | hio_net 0.1 · bench · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 1.1 ms ±16,022.9 | 1.1 ms | 2.4 ms | 2.6 ms | 0.9 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 1.2 ms ±88,894.2 | 1.5 ms | 2 ms | 2.2 ms | 0.9 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · io_uring unavailable | N/d | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · io_uring unavailable | N/d | - | - | - | - | - |

#### net/tcp_echo_64b

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik pomocniczy |
|---|---|---|---|---|---|---|---|
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 181,535.3 ns ±3,566.3 | 1.1 ms | 1.7 ms | 1.7 ms | 5.5 K/s | - |
| std | std · std · t0 · thread | 190,947 ns ±2,058.1 | 1.2 ms | 1.8 ms | 2 ms | 5.2 K/s | - |
| hio | hio_net 0.1 · bench · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 198,316.8 ns ±1,648.8 | 259,948 ns | 557,500 ns | 1.3 ms | 5 K/s | - |
| hio-latency | hio_net 0.1 · bench · t1 · epoll · latency / page 4096B / interrupt / sq 64 / blk 1 | 219,754.9 ns ±10,448.3 | 285,885 ns | 591,354 ns | 592,031 ns | 4.6 K/s | - |
| hio-throughput | hio_net 0.1 · bench · t1 · epoll · throughput / page 4096B / interrupt / sq 128 / blk 1 | 220,953.4 ns ±5,501.8 | 238,021 ns | 603,229 ns | 1.2 ms | 4.5 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 224,513.3 ns ±4,891.4 | 1.4 ms | 2 ms | 2 ms | 4.5 K/s | - |
| hio-lowmem | hio_net 0.1 · bench · t1 · epoll · low_memory / page 4096B / interrupt / sq 64 / blk 1 | 230,768.4 ns ±3,295.7 | 146,093 ns | 591,666 ns | 723,229 ns | 4.3 K/s | - |
| hio-napi | hio_net 0.1 · bench · t1 · epoll · NAPI unavailable or rejected | N/d | - | - | - | - | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · io_uring unavailable | N/d | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · io_uring unavailable | N/d | - | - | - | - | - |

#### net/tcp_echo_mesh

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · epoll | 265,159.7 ns ±5,611.8 | 10.1 ms | 14.3 ms | 23.2 ms | 3.8 K/s | - |
| std | std · std · t0 · thread · multi-core mesh row is implemented for hio only | N/d | - | - | - | - | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll · multi-core mesh row is implemented for hio only | N/d | - | - | - | - | - |
| smol | smol 2.0 · bench-smol · t1 · epoll · multi-core mesh row is implemented for hio only | N/d | - | - | - | - | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · multi-core mesh row is implemented for hio only | N/d | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · multi-core mesh row is implemented for hio only | N/d | - | - | - | - | - |

#### net/tcp_echo_multi_64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 15.5 ms ±359,001.7 | 241,573.9 ns | 313,183.6 ns | 396,827.8 ns | 0.1 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 61.2 ms ±2,878,438 | 1 ms | 1.2 ms | 1.2 ms | 0 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 88.3 ms ±3,286,928 | 1.5 ms | 1.7 ms | 1.7 ms | 0 K/s | - |
| std | std · std · t0 · thread | 103.8 ms ±6,344,896 | 1.6 ms | 3.7 ms | 3.8 ms | 0 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scene not implemented for compio | N/d | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scene not implemented for monoio | N/d | - | - | - | - | - |

#### net/tcp_pipe_64k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 150.2 ms ±1,874,114 | 150.2 ms | 156.8 ms | 156.8 ms | 0 K/s | 446.9 MB/s |
| hio | hio_net 0.1 · bench · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 213.4 ms ±7,752,760 | 213.4 ms | 226.3 ms | 226.3 ms | 0 K/s | 314.5 MB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 219.7 ms ±2,551,198 | 219.7 ms | 223.6 ms | 223.6 ms | 0 K/s | 305.5 MB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 224.6 ms ±2,382,708 | 224.6 ms | 242.4 ms | 242.4 ms | 0 K/s | 298.7 MB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring · io_uring unavailable | N/d | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · io_uring unavailable | N/d | - | - | - | - | - |

#### net/tcp_proxy_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 399,555.2 ns ±6,291 | 2 ms | 2.4 ms | 2.4 ms | 2.5 K/s | - |
| std | std · std · t0 · thread | 402,668 ns ±4,472 | 2.3 ms | 2.7 ms | 3.4 ms | 2.5 K/s | - |
| hio | hio_net 0.1 · bench · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 462,490.2 ns ±7,930.8 | 603,073 ns | 1.9 ms | 2.5 ms | 2.2 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 534,711.3 ns ±17,005.9 | 3.1 ms | 4.5 ms | 5 ms | 1.9 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scene not implemented for compio | N/d | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scene not implemented for monoio | N/d | - | - | - | - | - |

#### net/udp_batch_64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 8.2 ms ±213,051.3 | 138,011.1 ns | 175,587.6 ns | 178,597.8 ns | 0.1 K/s | 7.8 K msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 8.3 ms ±142,773.4 | 130,985.5 ns | 153,954.3 ns | 154,399.4 ns | 0.1 K/s | 7.7 K msg/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 8.7 ms ±252,604.1 | 132,598.5 ns | 154,459.6 ns | 156,725.3 ns | 0.1 K/s | 7.3 K msg/s |
| std | std · std · t0 · thread | 8.7 ms ±166,265.6 | 146,245.1 ns | 157,044.3 ns | 160,566.4 ns | 0.1 K/s | 7.3 K msg/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scene not implemented for compio | N/d | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scene not implemented for monoio | N/d | - | - | - | - | - |

#### net/udp_managed_64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-managed | hio_net 0.1 · bench · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 4.4 ms ±118,117.6 | 138,201.5 ns | 169,580.1 ns | 189,422.2 ns | 0.2 K/s | 7.2 K msg/s |
| hio-classic | hio_net 0.1 · bench · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 6.2 ms ±139,847 | 194,152 ns | 244,864.9 ns | 271,398.1 ns | 0.2 K/s | 5.2 K msg/s |

#### net/udp_pingpong

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 165,240.1 ns ±3,877.7 | 650,156 ns | 958,073 ns | 1 ms | 6.1 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 174,739.3 ns ±3,454.7 | 297,447 ns | 893,334 ns | 1.1 ms | 5.7 K/s | - |
| hio | hio_net 0.1 · bench · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 211,127.6 ns ±12,021.5 | 181,458 ns | 789,323 ns | 1.3 ms | 4.7 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 214,348.4 ns ±4,353.3 | 474,323 ns | 988,750 ns | 991,667 ns | 4.7 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · io_uring unavailable | N/d | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · io_uring unavailable | N/d | - | - | - | - | - |

#### net/uds_echo_64k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 78.2 ms ±446,041 | 78.2 ms | 79.1 ms | 79.1 ms | 0 K/s | 858.7 MB/s |
| hio | hio_net 0.1 · bench · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 83.1 ms ±1,771,094 | 83.1 ms | 92.2 ms | 92.2 ms | 0 K/s | 807.1 MB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 84.8 ms ±1,502,395 | 84.8 ms | 87.4 ms | 87.4 ms | 0 K/s | 791 MB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 94.7 ms ±2,731,666 | 94.7 ms | 105.5 ms | 105.5 ms | 0 K/s | 708.9 MB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring · io_uring unavailable | N/d | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · io_uring unavailable | N/d | - | - | - | - | - |

#### queue/mpmc_round_b1024

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 99.6 ns ±0.5 | 89.9 ns | 146.7 ns | 184.6 ns | 10 M/s | 10 M msg/s |
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 106.6 ns ±0.8 | 93.7 ns | 135.4 ns | 7,703.1 ns | 9.4 M/s | 9.4 M msg/s |

#### queue/mpmc_seg_round

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 174.6 ns ±2.3 | 147.7 ns | 208.3 ns | 321.2 ns | 5.7 M/s | 5.7 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 209 ns ±3.4 | 156.4 ns | 354.2 ns | 406.2 ns | 4.8 M/s | 4.8 M msg/s |

#### queue/mpmc_seg_xthread4

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 11.2 ms ±205,261 | 11.2 ms | 11.7 ms | 11.7 ms | 0.1 K/s | 5.9 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 13.3 ms ±120,885 | 13.3 ms | 14 ms | 14 ms | 0.1 K/s | 4.9 M msg/s |

#### queue/mpmc_xthread4_b1024

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 7.4 ms ±872,500 | 7.4 ms | 9.2 ms | 9.2 ms | 0.1 K/s | 8.8 M msg/s |
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 13.8 ms ±3,335,207 | 13.8 ms | 31.5 ms | 31.5 ms | 0.1 K/s | 4.7 M msg/s |

#### queue/one_round

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-one | hio_queue 0.1 · default · t0 · none | 36.6 ns ±0.5 | 31.6 ns | 33.5 ns | 135.8 ns | 27.3 M/s | 27.3 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 100.4 ns ±1.8 | 88.6 ns | 156.2 ns | 5,786.4 ns | 10 M/s | 10 M msg/s |

#### queue/spsc_round_b1024

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-spsc | hio_queue 0.1 · default · t0 · none | 52 ns ±0.9 | 44.3 ns | 54.7 ns | 85.9 ns | 19.2 M/s | 19.2 M msg/s |
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 63.8 ns ±1.2 | 55.3 ns | 58.6 ns | 153 ns | 15.7 M/s | 15.7 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 100 ns ±1.2 | 85.3 ns | 90 ns | 127.8 ns | 10 M/s | 10 M msg/s |

#### queue/spsc_seg_round

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 61.3 ns ±0.3 | 55.1 ns | 104.2 ns | 6,819.8 ns | 16.3 M/s | 16.3 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 207.7 ns ±3.1 | 156.4 ns | 333.4 ns | 427 ns | 4.8 M/s | 4.8 M msg/s |

#### queue/spsc_seg_xthread

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 4.1 ms ±278,594 | 4.1 ms | 4.5 ms | 4.5 ms | 0.2 K/s | 16.2 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 12.6 ms ±175,781 | 12.6 ms | 13.8 ms | 13.8 ms | 0.1 K/s | 5.2 M msg/s |

#### queue/spsc_xthread_b1024

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 4.1 ms ±88,958 | 4.1 ms | 4.4 ms | 4.4 ms | 0.2 K/s | 16 M msg/s |
| hio-spsc | hio_queue 0.1 · default · t0 · none | 4.9 ms ±155,989 | 4.9 ms | 5.1 ms | 5.1 ms | 0.2 K/s | 13.5 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 20.1 ms ±4,616,354 | 20.1 ms | 32.7 ms | 32.7 ms | 0 K/s | 3.3 M msg/s |

#### req/http_body_64k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 444,134.7 ns ±8,673.1 | 1.4 ms | 3 ms | 3.1 ms | 2.3 K/s | 147.6 MB/s |
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 543,947.4 ns ±7,105.5 | 1.4 ms | 2.7 ms | 3.2 ms | 1.8 K/s | 120.5 MB/s |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 588,612.9 ns ±23,293.4 | 3.1 ms | 5.2 ms | 6.4 ms | 1.7 K/s | 111.3 MB/s |
| hio-req | hio_req 0.1 · bench-req · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 740,807.7 ns ±17,049.8 | 1.5 ms | 2.5 ms | 8 ms | 1.3 K/s | 88.5 MB/s |

#### req/http_concurrent_16

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 201,049.3 ns ±3,884.4 | 905,797.5 ns | 1.1 ms | 2.1 ms | 5 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 224,037 ns ±5,307.6 | 1 ms | 1.6 ms | 4.9 ms | 4.5 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 259,558.5 ns ±5,409.4 | 1.2 ms | 2.2 ms | 5.8 ms | 3.9 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 390,737.2 ns ±16,002.1 | 1.3 ms | 2.4 ms | 2.5 ms | 2.6 K/s | - |

#### req/http_keepalive

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 170,567.3 ns ±1,009.9 | 1.2 ms | 2.1 ms | 3.3 ms | 5.9 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 187,738 ns ±2,216.2 | 1.2 ms | 2.5 ms | 2.8 ms | 5.3 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 237,497.4 ns ±2,602.9 | 1.2 ms | 1.6 ms | 1.7 ms | 4.2 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 311,530.1 ns ±5,363.3 | 2.1 ms | 3.9 ms | 4.6 ms | 3.2 K/s | - |

#### req/https_keepalive

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 195,841 ns ±1,401.9 | 3.8 ms | 5.6 ms | 6.4 ms | 5.1 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 212,943.5 ns ±2,766 | 4 ms | 5.9 ms | 15.4 ms | 4.7 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 273,277.8 ns ±5,035.7 | 4.7 ms | 6.7 ms | 13.1 ms | 3.7 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 345,817.8 ns ±7,972.6 | 4.6 ms | 6.3 ms | 7.8 ms | 2.9 K/s | - |

#### signal/recv_one

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_signal 0.1 · bench-signal · t1 · epoll | 8,383.7 ns ±50.5 | 13,542 ns | 18,750 ns | 26,041 ns | 119.3 K/s | - |
| tokio | tokio 1.54 · bench-signal · t1 · epoll | 22,511.9 ns ±162.2 | 24,844 ns | 38,125 ns | 105,312 ns | 44.4 K/s | - |

#### slab/dense_insert_remove

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 15 ns ±0.2 | 13.2 ns | 17.9 ns | 24.1 ns | 66.8 M/s | - |
| hio-dense | hio_slab 0.1 · default · t0 · none | 20.4 ns ±0 | 18.1 ns | 19.1 ns | 46.8 ns | 49 M/s | - |

#### slab/dense_lookup_hot

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-dense | hio_slab 0.1 · default · t0 · none | 10.6 ns ±0.1 | 9.3 ns | 642 ns | 842.1 ns | 94.7 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 10.7 ns ±0.1 | 9.4 ns | 589 ns | 823.9 ns | 93.2 M/s | - |

#### slab/gen_insert_remove

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 14.9 ns ±0.1 | 13 ns | 1,096 ns | 1,430 ns | 67.1 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 14.9 ns ±0.2 | 13.2 ns | 14 ns | 27.2 ns | 67 M/s | - |
| hio-gen | hio_slab 0.1 · default · t0 · none | 53.6 ns ±0.9 | 46.6 ns | 104.2 ns | 3,097.6 ns | 18.6 M/s | - |

#### slab/gen_lookup_hot

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 10.6 ns ±0.1 | 9.3 ns | 25.8 ns | 1,147.5 ns | 94.6 M/s | - |
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 12.5 ns ±0.1 | 10.9 ns | 28.3 ns | 2,735.3 ns | 80.1 M/s | - |
| hio-gen | hio_slab 0.1 · default · t0 · none | 18.4 ns ±0.1 | 16.1 ns | 66.3 ns | 1,120.3 ns | 54.2 M/s | - |

#### slab/insert_remove

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 14.9 ns ±0.1 | 13.2 ns | 14 ns | 21 ns | 67 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 15.3 ns ±0.3 | 13.4 ns | 25.3 ns | 491.6 ns | 65.4 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 57.3 ns ±0.3 | 52.1 ns | 3,532.9 ns | 5,813.1 ns | 17.5 M/s | - |

#### slab/lookup_hot

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 10.6 ns ±0.1 | 9.3 ns | 40.6 ns | 862.9 ns | 94.7 M/s | - |
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 12.4 ns ±0.1 | 10.9 ns | 692.5 ns | 1,241.6 ns | 80.3 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 25.5 ns ±0.4 | 20.8 ns | 1,364.6 ns | 2,782.6 ns | 39.2 M/s | - |

#### spawn/blocking_batch64

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 4.6 ms ±74,101.6 | 74,856 ns | 87,668.5 ns | 89,618.3 ns | 0.2 K/s | - |
| hio | hio 0.1 · default · t1 · epoll | 5.3 ms ±68,953.1 | 78,724 ns | 87,264 ns | 89,139.8 ns | 0.2 K/s | - |

#### spawn/blocking_round

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 69,081.2 ns ±835.4 | 55,417 ns | 288,125 ns | 355,157 ns | 14.5 K/s | - |
| hio | hio 0.1 · default · t1 · epoll | 78,564.6 ns ±1,080.2 | 49,115 ns | 343,333 ns | 357,552 ns | 12.7 K/s | - |

#### spawn/done

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 648.4 ns ±5.5 | 781.5 ns | 1,432 ns | 2,708.5 ns | 1.5 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 1,675.7 ns ±22.4 | 8,386 ns | 196,667 ns | 202,187 ns | 596.8 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 2,699.5 ns ±64.7 | 4,636 ns | 122,396 ns | 165,156 ns | 370.4 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 71,043.3 ns ±445.2 | 52,916 ns | 291,406 ns | 353,958 ns | 14.1 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · io_uring unavailable | Nie dotyczy | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · io_uring unavailable | Nie dotyczy | - | - | - | - | - |

#### spawn/many_batch

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 44,826.5 ns ±676.5 | 422.4 ns | 3,344.7 ns | 6,660.2 ns | 22.3 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 70,461.6 ns ±564.1 | 813.8 ns | 3,107.9 ns | 3,846.8 ns | 14.2 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 90,163 ns ±1,449 | 879.7 ns | 5,529.8 ns | 8,389.5 ns | 11.1 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 360,558 ns ±27,619.1 | 5,659.2 ns | 60,183.9 ns | 60,407.7 ns | 2.8 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · io_uring unavailable | Nie dotyczy | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · io_uring unavailable | Nie dotyczy | - | - | - | - | - |

#### spawn/remote_wake

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-mesh | hio-mesh · t1 · none | 73,295.5 ns ±2,446.4 | 35,052 ns | 158,750 ns | 174,063 ns | 13.6 K/s | - |

#### spawn/yield_rt

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 213.3 ns ±1.1 | 281.2 ns | 22,312.4 ns | 25,437.6 ns | 4.7 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 334.4 ns ±2.7 | 816 ns | 27,448 ns | 27,569.3 ns | 3 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 489 ns ±3.5 | 1,389 ns | 28,350.7 ns | 29,601 ns | 2 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 4,783.9 ns ±64.6 | 10,364 ns | 129,375 ns | 132,916 ns | 209 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · io_uring unavailable | Nie dotyczy | - | - | - | - | - |

#### sync/gate_round

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 2.8 ns ±0 | 4.2 ns | 16.7 ns | 163.8 ns | 357.4 M/s | - |

#### sync/mpsc_pair

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 152.6 ns ±1.9 | 334.9 ns | 9,665.1 ns | 17,901.7 ns | 6.6 M/s | 6.6 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 582 ns ±11.7 | 5,755.5 ns | 79,349 ns | 80,547 ns | 1.7 M/s | 1.7 M msg/s |

#### sync/mutex_lock

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 39.3 ns ±0.2 | 58.1 ns | 162.3 ns | 6,931.1 ns | 25.5 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 309.3 ns ±2.3 | 2,096.3 ns | 29,622.5 ns | 48,802 ns | 3.2 M/s | - |

#### sync/notify_pingpong

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 609.2 ns ±7.1 | 1,068 ns | 44,427 ns | 45,963.5 ns | 1.6 M/s | 1.6 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 1,661.3 ns ±9.4 | 10,000 ns | 144,792 ns | 149,531 ns | 601.9 K/s | 601.9 K msg/s |

#### sync/oneshot_rt

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 246.9 ns ±2.2 | 322.8 ns | 1,562.6 ns | 11,552 ns | 4.1 M/s | 4.1 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 408 ns ±2.3 | 2,760.3 ns | 31,215.3 ns | 62,031.3 ns | 2.5 M/s | 2.5 M msg/s |

#### sync/rwlock_read

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 38.3 ns ±0.5 | 56 ns | 144.7 ns | 237.3 ns | 26.1 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 298.7 ns ±2.3 | 2,174.5 ns | 29,271 ns | 30,599 ns | 3.3 M/s | - |

#### sync/rwlock_write

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 37 ns ±0.3 | 54 ns | 2,124.3 ns | 5,420.4 ns | 27 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 311 ns ±6.4 | 2,148.5 ns | 32,955.8 ns | 39,296.8 ns | 3.2 M/s | - |

#### sync/sem_round

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 67 ns ±0.4 | 104.2 ns | 7,878.5 ns | 7,913.2 ns | 14.9 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 295.9 ns ±2.4 | 2,044.3 ns | 40,677 ns | 53,632.8 ns | 3.4 M/s | - |

#### timer/arm_cancel

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 234.4 ns ±3.1 | 291.8 ns | 958.4 ns | 22,604.2 ns | 4.3 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 1,554.4 ns ±9.1 | 2,761 ns | 82,292 ns | 135,937 ns | 643.4 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 2,935.5 ns ±139.3 | 3,802 ns | 178,073 ns | 223,906 ns | 340.7 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 3,240.1 ns ±60.6 | 9,479 ns | 124,739 ns | 125,260 ns | 308.6 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · io_uring unavailable | Nie dotyczy | - | - | - | - | - |

#### timer/fire_batch

| Implementacja | Metadane | Czas na wywołanie | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| smol | smol 2.0 · bench-smol · t1 · epoll | 193,666 ns ±3,848.3 | 3,130.7 ns | 6,400.5 ns | 6,901.9 ns | 5.2 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 1.5 ms ±52,515.2 | 20,183.9 ns | 36,732.6 ns | 47,254.2 ns | 0.7 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · io_uring unavailable | Niedostępne | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · io_uring unavailable | Niedostępne | - | - | - | - | - |

#### timer/fire_batch_virtual

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 560,144.9 ns ±7,613.2 | 551 ns | 830.9 ns | 908.3 ns | 1.8 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 4.1 ms ±56,742.6 | 4,272 ns | 4,594.5 ns | 5,050.4 ns | 0.2 K/s | - |

#### timer/timeout_ready

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 58.9 ns ±0.9 | 85.8 ns | 3,210.8 ns | 4,470 ns | 17 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 329 ns ±2.2 | 2,005.3 ns | 61,822.8 ns | 68,047 ns | 3 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 490.2 ns ±7.7 | 1,423.7 ns | 28,697.7 ns | 48,194.3 ns | 2 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 869.4 ns ±11.2 | 1,588.5 ns | 6,901 ns | 43,645.5 ns | 1.2 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · io_uring unavailable | Niedostępne | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · io_uring unavailable | Niedostępne | - | - | - | - | - |

#### tls/echo_4k

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio | hio_tls 0.1 · bench-tls · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 198,226.4 ns ±792.7 | 228,750 ns | 283,073 ns | 1.2 ms | 5 K/s | - |
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 228,901.5 ns ±665.8 | 269,479 ns | 363,854 ns | 412,604 ns | 4.4 K/s | - |

#### tls/handshake_full

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 2.9 ms ±25,805.7 | 2.9 ms | 9.1 ms | 9.9 ms | 0.3 K/s | - |
| hio | hio_tls 0.1 · bench-tls · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 3.2 ms ±13,727.4 | 3.2 ms | 4.6 ms | 4.7 ms | 0.3 K/s | - |

#### tls/handshake_resume

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 2.9 ms ±10,223.7 | 2.9 ms | 3.8 ms | 4.3 ms | 0.3 K/s | - |
| hio | hio_tls 0.1 · bench-tls · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 3.2 ms ±11,944.4 | 3.2 ms | 5.1 ms | 6.4 ms | 0.3 K/s | - |

#### tls/pipe_64k

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 111.8 ms ±2,630,626 | 111.8 ms | 116.9 ms | 116.9 ms | 0 K/s | 150 MB/s |
| hio | hio_tls 0.1 · bench-tls · t1 · epoll · balanced / page 4096B / interrupt / sq 64 / blk 1 | 169.4 ms ±1,293,906 | 169.4 ms | 176.5 ms | 176.5 ms | 0 K/s | 99 MB/s |

### n1 (linux/aarch64, 6 wątków)

Odcisk `6bb0a9a510efe1e5`

#### buf/alloc_free_1m

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| vec | std · std · t0 · none | 59.9 ns ±1.6 | 51.8 ns | 51.8 ns | 63.5 ns | 16.7 M/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 60.7 ns ±2.1 | 51.8 ns | 54.1 ns | 63.5 ns | 16.5 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 61 ns ±1 | 51.8 ns | 54.1 ns | 63.5 ns | 16.4 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 95.7 ns ±6 | 83.6 ns | 83.6 ns | 94.5 ns | 10.5 M/s | - |

#### buf/alloc_free_4k

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 68.5 ns ±0.4 | 64 ns | 66.7 ns | 88 ns | 14.6 M/s | - |
| vec | std · std · t0 · none | 72.8 ns ±1.7 | 62.9 ns | 65.7 ns | 71.4 ns | 13.7 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 73.1 ns ±1.6 | 62.9 ns | 65.7 ns | 65.7 ns | 13.7 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 104.6 ns ±0.9 | 96 ns | 96 ns | 96 ns | 9.6 M/s | - |

#### buf/alloc_free_64b

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| vec | std · std · t0 · none | 19.4 ns ±0.6 | 19.2 ns | 19.3 ns | 22.3 ns | 51.7 M/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 20.7 ns ±1.7 | 19.6 ns | 22 ns | 22 ns | 48.3 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 22.3 ns ±0.5 | 19.6 ns | 24 ns | 132.4 ns | 44.8 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 198.7 ns ±3.6 | 173.3 ns | 193.3 ns | 833.3 ns | 5 M/s | - |

#### buf/alloc_free_64k

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 76 ns ±0.5 | 68.6 ns | 77.1 ns | 85.7 ns | 13.2 M/s | - |
| vec | std · std · t0 · none | 78 ns ±5 | 70.8 ns | 73.8 ns | 83.1 ns | 12.8 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 78.8 ns ±2.4 | 70.8 ns | 70.8 ns | 95.4 ns | 12.7 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 119.7 ns ±3.5 | 102.2 ns | 111.1 ns | 115.6 ns | 8.4 M/s | - |

#### buf/clone_handle

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 5 ns ±0.4 | 4.8 ns | 5.2 ns | 6.4 ns | 200.3 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 21.9 ns ±0.7 | 19.1 ns | 22.6 ns | 173 ns | 45.7 M/s | - |
| vec | std · std · t0 · none | 173.4 ns ±9.7 | 153.3 ns | 193.3 ns | 986.7 ns | 5.8 M/s | 23.6 GB/s |

#### buf/fill

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 101.9 ns ±1.1 | 92 ns | 96 ns | 96 ns | 9.8 M/s | 40.2 GB/s |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 106.9 ns ±1.9 | 92 ns | 96 ns | 108 ns | 9.4 M/s | 38.3 GB/s |
| vec | std · std · t0 · none | 107 ns ±2.9 | 96 ns | 96 ns | 96 ns | 9.3 M/s | 38.3 GB/s |

#### buf/pool_1m

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 3.5 ns ±0.3 | 3.1 ns | 3.2 ns | 4.2 ns | 286.3 M/s | - |

#### buf/pool_4k

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 41 ns ±0.7 | 36.8 ns | 40 ns | 48 ns | 24.4 M/s | - |

#### buf/pool_64b

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 41.4 ns ±0.9 | 35.2 ns | 38.4 ns | 38.4 ns | 24.2 M/s | - |

#### buf/pool_64k

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 42.4 ns ±1.1 | 36.7 ns | 45 ns | 50 ns | 23.6 M/s | - |

#### buf/split_view

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 4.5 ns ±0.3 | 4.1 ns | 4.3 ns | 4.6 ns | 223 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 23.9 ns ±1.3 | 21 ns | 21.9 ns | 23.8 ns | 41.8 M/s | - |

#### chan/async_spsc_b100

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 35.7 ns ±3.2 | 99.3 ns | 456.6 ns | 604.1 ns | 28 M/s | 28 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 50.2 ns ±0.6 | 192 ns | 536 ns | 970 ns | 19.9 M/s | 19.9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 51.1 ns ±2.3 | 146 ns | 512 ns | 932 ns | 19.6 M/s | 19.6 M msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 59.8 ns ±0.3 | 200 ns | 1,567.1 ns | 2,590.6 ns | 16.7 M/s | 16.7 M msg/s |
| async-channel | async-channel 2.5 · bench-chan · t1 · none | 133.1 ns ±3.9 | 460 ns | 3,820 ns | 5,375 ns | 7.5 M/s | 7.5 M msg/s |

#### chan/mpmc16_b100

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 116.2 ns ±9.8 | 19,070.1 ns | 103,680.3 ns | 104,520.3 ns | 8.6 M/s | 8.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 136.4 ns ±4.5 | 17,342.6 ns | 78,940.3 ns | 79,837.8 ns | 7.3 M/s | 7.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 140.8 ns ±21.4 | 44,430.1 ns | 261,315.8 ns | 371,745.9 ns | 7.1 M/s | 7.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 301.1 ns ±80.9 | 113,570.3 ns | 250,493.2 ns | 308,678.3 ns | 3.3 M/s | 3.3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 782.6 ns ±92.2 | 61,965.1 ns | 380,741 ns | 405,681.1 ns | 1.3 M/s | 1.3 M msg/s |

#### chan/mpmc16_unbounded

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 38.1 ns ±3.1 | 70,232.7 ns | 316,545.8 ns | 529,168.9 ns | 26.3 M/s | 26.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 51.2 ns ±3.9 | 29,265.1 ns | 154,062.9 ns | 273,113.3 ns | 19.5 M/s | 19.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 61.8 ns ±4.4 | 21,200.1 ns | 215,293.1 ns | 1.4 ms | 16.2 M/s | 16.2 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 64.2 ns ±3.4 | 131,590.4 ns | 324,018.3 ns | 340,135.9 ns | 15.6 M/s | 15.6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 465.2 ns ±38.3 | 23,407.6 ns | 114,392.8 ns | 180,730.4 ns | 2.1 M/s | 2.1 M msg/s |

#### chan/mpmc2_b100

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 86.8 ns ±4.3 | 6,686.7 ns | 162,803.8 ns | 486,464.6 ns | 11.5 M/s | 11.5 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 89.7 ns ±11.1 | 11,743.3 ns | 231,140.6 ns | 239,407.3 ns | 11.2 M/s | 11.2 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 100.5 ns ±9 | 11,564 ns | 85,956.2 ns | 146,052.4 ns | 9.9 M/s | 9.9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 322.3 ns ±26.5 | 22,630.3 ns | 233,040.5 ns | 517,751.5 ns | 3.1 M/s | 3.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 4,729.9 ns ±983.6 | 70,040 ns | 812,802.5 ns | 1.2 ms | 211.4 K/s | 211.4 K msg/s |

#### chan/mpmc2_unbounded

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 35.5 ns ±1.1 | 3,910 ns | 32,595.8 ns | 36,752.9 ns | 28.1 M/s | 28.1 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 35.8 ns ±0.8 | 4,261.4 ns | 72,378.8 ns | 97,131.7 ns | 27.9 M/s | 27.9 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 40.3 ns ±0.8 | 5,326.7 ns | 64,345.2 ns | 78,523.5 ns | 24.8 M/s | 24.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 52.7 ns ±2.1 | 6,724.4 ns | 137,104.8 ns | 170,500.4 ns | 19 M/s | 19 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 165.9 ns ±15 | 27,020 ns | 267,227.3 ns | 288,547.3 ns | 6 M/s | 6 M msg/s |

#### chan/mpmc4_b100

| Implementacja | Metadane | Czas jedn. | P50 | P99 | P999 | Przepustowość | Drugorzędny wskaźnik |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 117.8 ns ±11.4 | 11,610 ns | 172,520.5 ns | 278,560.8 ns | 8.5 M/s | 8.5 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 136.7 ns ±18 | 31,950.1 ns | 339,750.9 ns | 698,931.9 ns | 7.3 M/s | 7.3 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 158.1 ns ±7.4 | 27,140 ns | 268,220.8 ns | 329,881 ns | 6.3 M/s | 6.3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 384.8 ns ±15.2 | 38,840 ns | 244,010.5 ns | 285,150.8 ns | 2.6 M/s | 2.6 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 2,432.3 ns ±360.9 | 63,020 ns | 647,291.8 ns | 843,392.3 ns | 411.1 K/s | 411.1 K msg/s |

#### chan/mpmc4_unbounded

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 37 ns ±1.1 | 4,408.6 ns | 54,930.1 ns | 74,945.9 ns | 27.1 M/s | 27.1 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 40.9 ns ±2.7 | 6,678.3 ns | 94,410.3 ns | 109,880.3 ns | 24.4 M/s | 24.4 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 44.5 ns ±0.8 | 7,630 ns | 168,518.5 ns | 2.1 ms | 22.4 M/s | 22.4 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 58 ns ±2.9 | 22,282.6 ns | 179,870.5 ns | 189,158 ns | 17.2 M/s | 17.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 248.9 ns ±16.2 | 26,070 ns | 110,130.3 ns | 178,430.5 ns | 4 M/s | 4 M msg/s |

#### chan/mpmc8_b100

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 123.9 ns ±10.8 | 19,315.1 ns | 106,055.3 ns | 139,025.4 ns | 8.1 M/s | 8.1 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 127.8 ns ±9.4 | 47,920.1 ns | 415,666.1 ns | 507,371.4 ns | 7.8 M/s | 7.8 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 143.5 ns ±7.3 | 20,500 ns | 155,005.5 ns | 158,730.5 ns | 7 M/s | 7 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 450.4 ns ±257.8 | 50,970.1 ns | 513,571.4 ns | 538,331.5 ns | 2.2 M/s | 2.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 554 ns ±44.1 | 36,255 ns | 259,625.6 ns | 283,250.8 ns | 1.8 M/s | 1.8 M msg/s |

#### chan/mpmc8_unbounded

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 40.4 ns ±2 | 15,220 ns | 161,512.1 ns | 161,927.1 ns | 24.8 M/s | 24.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 43.5 ns ±3.8 | 16,400 ns | 157,720.4 ns | 158,577.9 ns | 23 M/s | 23 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 54.1 ns ±3.9 | 13,270 ns | 134,912.9 ns | 1.3 ms | 18.5 M/s | 18.5 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 59.1 ns ±2.1 | 93,082.8 ns | 283,683.3 ns | 324,968.4 ns | 16.9 M/s | 16.9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 346.8 ns ±23.2 | 22,485.1 ns | 40,445.1 ns | 44,015.1 ns | 2.9 M/s | 2.9 M msg/s |

#### chan/mpsc16_b100

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 225.2 ns ±8.8 | 7,775 ns | 25,302.6 ns | 28,140.1 ns | 4.4 M/s | 4.4 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 266.4 ns ±18.6 | 9,350 ns | 48,235.1 ns | 81,675.2 ns | 3.8 M/s | 3.8 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 278.2 ns ±23.7 | 11,705.1 ns | 117,865.3 ns | 120,222.8 ns | 3.6 M/s | 3.6 M msg/s |
| std | std · std · t0 · none | 465.6 ns ±77 | 9,982.6 ns | 117,695.3 ns | 135,200.4 ns | 2.1 M/s | 2.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 1,441 ns ±234.6 | 13,047.6 ns | 128,850.4 ns | 138,052.9 ns | 694 K/s | 693.9 K msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 4,560.3 ns ±773 | 24,427.6 ns | 184,943 ns | 195,478 ns | 219.3 K/s | 219.3 K msg/s |

#### chan/mpsc16_unbounded

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 42.8 ns ±2.8 | 7,182.5 ns | 31,072.6 ns | 33,732.6 ns | 23.4 M/s | 23.4 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 44.3 ns ±2.3 | 10,040 ns | 58,210.2 ns | 79,717.7 ns | 22.6 M/s | 22.6 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 51.2 ns ±1.8 | 14,117.6 ns | 122,630.3 ns | 164,550.4 ns | 19.5 M/s | 19.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 80.4 ns ±4.2 | 9,132.5 ns | 115,750.3 ns | 204,388.1 ns | 12.4 M/s | 12.4 M msg/s |
| std | std · std · t0 · none | 85.7 ns ±5.8 | 11,695 ns | 91,312.8 ns | 114,620.3 ns | 11.7 M/s | 11.7 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 147.8 ns ±10.1 | 11,890 ns | 106,975.3 ns | 123,242.8 ns | 6.8 M/s | 6.8 M msg/s |

#### chan/mpsc1_b100

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 95.9 ns ±8.3 | 4,323.6 ns | 46,767.4 ns | 70,316.5 ns | 10.4 M/s | 10.4 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 217 ns ±16.1 | 10,376.2 ns | 143,800.4 ns | 157,400.4 ns | 4.6 M/s | 4.6 M msg/s |
| std | std · std · t0 · none | 229.5 ns ±28.1 | 11,360 ns | 123,120.4 ns | 358,569 ns | 4.4 M/s | 4.4 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 239 ns ±31.9 | 10,520 ns | 77,648.2 ns | 221,736.6 ns | 4.2 M/s | 4.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 438.3 ns ±34.9 | 19,013.3 ns | 213,960.7 ns | 255,747.3 ns | 2.3 M/s | 2.3 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 3,538.9 ns ±801.1 | 76,560 ns | 1.3 ms | 1.4 ms | 282.6 K/s | 282.6 K msg/s |

#### chan/mpsc1_unbounded

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 30.5 ns ±1.7 | 1,923.7 ns | 27,887.3 ns | 117,125.2 ns | 32.8 M/s | 32.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 43 ns ±1.5 | 2,406.7 ns | 63,463.5 ns | 69,273.5 ns | 23.2 M/s | 23.2 M msg/s |
| std | std · std · t0 · none | 49.3 ns ±2.6 | 2,801.9 ns | 21,994.3 ns | 31,598.2 ns | 20.3 M/s | 20.3 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 52 ns ±3.8 | 2,834 ns | 11,404 ns | 13,916 ns | 19.2 M/s | 19.2 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 56.3 ns ±4.1 | 4,397.8 ns | 117,293.6 ns | 121,658.1 ns | 17.8 M/s | 17.8 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 150 ns ±9.3 | 7,257.3 ns | 203,000.6 ns | 243,555 ns | 6.7 M/s | 6.7 M msg/s |

#### chan/mpsc2_b100

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 155 ns ±9.1 | 10,860.2 ns | 112,980.3 ns | 195,107.2 ns | 6.5 M/s | 6.5 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 196.2 ns ±10.7 | 14,393.3 ns | 326,154.2 ns | 385,867.8 ns | 5.1 M/s | 5.1 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 207.5 ns ±11.2 | 16,610 ns | 388,331 ns | 503,641.2 ns | 4.8 M/s | 4.8 M msg/s |
| std | std · std · t0 · none | 217.3 ns ±16.7 | 21,730 ns | 246,330.8 ns | 465,351.3 ns | 4.6 M/s | 4.6 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 367.1 ns ±21.5 | 40,100 ns | 1.1 ms | 1.3 ms | 2.7 M/s | 2.7 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 8,713.9 ns ±757.3 | 45,240.5 ns | 360,161 ns | 940,042.5 ns | 114.8 K/s | 114.8 K msg/s |

#### chan/mpsc2_unbounded

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 36.2 ns ±1.4 | 1,957.2 ns | 26,094.4 ns | 26,624.4 ns | 27.6 M/s | 27.6 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 36.4 ns ±1.2 | 2,085.7 ns | 15,515.8 ns | 28,941.5 ns | 27.5 M/s | 27.5 M msg/s |
| std | std · std · t0 · none | 49.5 ns ±2.1 | 3,698 ns | 67,744.2 ns | 80,836.2 ns | 20.2 M/s | 20.2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 53.1 ns ±8.9 | 3,740 ns | 93,409.2 ns | 1.3 ms | 18.8 M/s | 18.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 53.5 ns ±3.3 | 5,464.5 ns | 98,646.9 ns | 146,547.1 ns | 18.7 M/s | 18.7 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 115 ns ±11.8 | 7,315 ns | 77,175.1 ns | 85,180.3 ns | 8.7 M/s | 8.7 M msg/s |

#### chan/mpsc4_b100

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 219 ns ±4.7 | 20,800 ns | 668,321.8 ns | 2.3 ms | 4.6 M/s | 4.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 236.4 ns ±5.3 | 27,590 ns | 385,191 ns | 576,091.5 ns | 4.2 M/s | 4.2 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 240.6 ns ±7.9 | 33,070 ns | 502,081.3 ns | 606,901.5 ns | 4.2 M/s | 4.2 M msg/s |
| std | std · std · t0 · none | 246.5 ns ±12.5 | 27,920.3 ns | 399,491 ns | 665,491.8 ns | 4.1 M/s | 4.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 446.1 ns ±36.7 | 22,980 ns | 475,501.3 ns | 499,231.3 ns | 2.2 M/s | 2.2 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 7,814.9 ns ±1,269.8 | 38,160 ns | 476,781.3 ns | 714,301.8 ns | 128 K/s | 128 K msg/s |

#### chan/mpsc4_unbounded

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 34.8 ns ±0.9 | 2,825.7 ns | 49,615.9 ns | 85,015.9 ns | 28.7 M/s | 28.7 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 37.3 ns ±1.3 | 3,783.3 ns | 31,610.1 ns | 33,671.8 ns | 26.8 M/s | 26.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 51.1 ns ±2.1 | 5,916 ns | 67,460.2 ns | 99,622.3 ns | 19.6 M/s | 19.6 M msg/s |
| std | std · std · t0 · none | 72.7 ns ±11.4 | 6,640 ns | 45,546.8 ns | 46,903.5 ns | 13.7 M/s | 13.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 78.1 ns ±10.1 | 8,883.3 ns | 180,750.5 ns | 2 ms | 12.8 M/s | 12.8 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 132.2 ns ±15.9 | 12,220 ns | 110,040.3 ns | 112,055.3 ns | 7.6 M/s | 7.6 M msg/s |

#### chan/mpsc8_b100

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 215.9 ns ±17.2 | 12,155 ns | 57,665.1 ns | 58,045.1 ns | 4.6 M/s | 4.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 237.4 ns ±18.3 | 14,965 ns | 189,405.5 ns | 213,785.6 ns | 4.2 M/s | 4.2 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 256.3 ns ±15.4 | 19,515.1 ns | 292,730.8 ns | 332,855.9 ns | 3.9 M/s | 3.9 M msg/s |
| std | std · std · t0 · none | 263.7 ns ±23 | 10,740 ns | 71,370.3 ns | 131,895.3 ns | 3.8 M/s | 3.8 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 553.9 ns ±49.3 | 18,025 ns | 224,480.6 ns | 230,395.6 ns | 1.8 M/s | 1.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 6,073.6 ns ±413.1 | 14,965.1 ns | 120,070.4 ns | 167,050.5 ns | 164.6 K/s | 164.6 K msg/s |

#### chan/mpsc8_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 38.9 ns ±1.7 | 6,553.4 ns | 85,078.5 ns | 123,203.7 ns | 25.7 M/s | 25.7 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 40.3 ns ±2.3 | 5,090 ns | 47,770.1 ns | 82,645.2 ns | 24.8 M/s | 24.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 49.8 ns ±1.4 | 9,927.5 ns | 130,545.4 ns | 231,018.1 ns | 20.1 M/s | 20.1 M msg/s |
| std | std · std · t0 · none | 83.2 ns ±4.1 | 10,290 ns | 82,860.3 ns | 254,370.8 ns | 12 M/s | 12 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 90.1 ns ±8 | 24,320.1 ns | 158,150.5 ns | 159,240.4 ns | 11.1 M/s | 11.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 155.8 ns ±7.6 | 12,405 ns | 58,810.1 ns | 59,155.1 ns | 6.4 M/s | 6.4 M msg/s |

#### chan/multiplex4

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 29.4 ns ±2.5 | 2,883.8 ns | 98,652.8 ns | 164,804.2 ns | 34 M/s | 34 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 45.5 ns ±3.7 | 3,786 ns | 46,996.2 ns | 84,854.2 ns | 22 M/s | 22 M msg/s |

#### chan/oneshot_rt

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 436.7 ns ±21.5 | 946.7 ns | 8,733.3 ns | 11,693.3 ns | 2.3 M/s | 2.3 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 457.8 ns ±36.4 | 960 ns | 3,186.7 ns | 6,813.3 ns | 2.2 M/s | 2.2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 470.8 ns ±14.7 | 960 ns | 3,480 ns | 6,080 ns | 2.1 M/s | 2.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 580.4 ns ±5.8 | 1,380 ns | 5,620 ns | 8,340 ns | 1.7 M/s | 1.7 M msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 715.5 ns ±6.7 | 1,600 ns | 5,560 ns | 7,860 ns | 1.4 M/s | 1.4 M msg/s |

#### chan/rt_mpmc4_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 55.6 ns ±1.9 | 355 ns | 1,762.5 ns | 2,517.5 ns | 18 M/s | 18 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 59.3 ns ±0.5 | 257.5 ns | 615 ns | 705.1 ns | 16.9 M/s | 16.9 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 140.8 ns ±2.8 | 795 ns | 2,580.1 ns | 4,350.1 ns | 7.1 M/s | 7.1 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none · tokio mpsc receiver is not cloneable | N/d | - | - | - | - | - |

#### chan/rt_mpsc4_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 49.1 ns ±1.6 | 214 ns | 412 ns | 1,592 ns | 20.4 M/s | 20.4 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 49.2 ns ±0.2 | 216 ns | 774 ns | 1,142 ns | 20.3 M/s | 20.3 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 53 ns ±0.6 | 180 ns | 570 ns | 622.5 ns | 18.9 M/s | 18.9 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 123.4 ns ±0.8 | 585 ns | 1,560 ns | 3,060 ns | 8.1 M/s | 8.1 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 126.4 ns ±6.1 | 495 ns | 1,590 ns | 3,085 ns | 7.9 M/s | 7.9 M msg/s |

#### chan/rt_multiplex4

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 60.3 ns ±0.2 | 290 ns | 720 ns | 732.5 ns | 16.6 M/s | 16.6 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 71.6 ns ±0.7 | 406.7 ns | 1,426.7 ns | 2,123.3 ns | 14 M/s | 14 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 135.7 ns ±4.5 | 555 ns | 1,570 ns | 2,465 ns | 7.4 M/s | 7.4 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 153.3 ns ±1.9 | 1,870 ns | 4,140 ns | 7,530 ns | 6.5 M/s | 6.5 M msg/s |

#### chan/rt_oneshot

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 203.2 ns ±19.5 | 216 ns | 272 ns | 288 ns | 4.9 M/s | 4.9 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 468.9 ns ±10.9 | 960 ns | 3,280 ns | 6,213.3 ns | 2.1 M/s | 2.1 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 633.4 ns ±11.2 | 1,400 ns | 8,080 ns | 8,900 ns | 1.6 M/s | 1.6 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 1,136.6 ns ±61.1 | 2,640 ns | 3,400 ns | 17,000 ns | 879.8 K/s | 879.8 K msg/s |

#### chan/rt_select4_rr

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 77.3 ns ±1.6 | 393.3 ns | 1,133.3 ns | 1,930 ns | 12.9 M/s | 12.9 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 90.5 ns ±0.2 | 493.3 ns | 946.7 ns | 970 ns | 11.1 M/s | 11.1 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 119.4 ns ±5.5 | 560 ns | 1,415 ns | 2,655 ns | 8.4 M/s | 8.4 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 153.3 ns ±4.7 | 1,860 ns | 4,030 ns | 7,150 ns | 6.5 M/s | 6.5 M msg/s |

#### chan/rt_spsc_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 37 ns ±0.7 | 112.6 ns | 351.1 ns | 841.5 ns | 27 M/s | 27 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 46.1 ns ±0.4 | 101.8 ns | 109.1 ns | 278.2 ns | 21.7 M/s | 21.7 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 48 ns ±1.4 | 148.6 ns | 171.4 ns | 921.9 ns | 20.8 M/s | 20.8 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 119.8 ns ±11 | 413.3 ns | 1,368.9 ns | 2,400 ns | 8.3 M/s | 8.3 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 122.6 ns ±2.9 | 342.2 ns | 1,457.8 ns | 2,484.4 ns | 8.2 M/s | 8.2 M msg/s |

#### chan/select4_bias

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 159.1 ns ±11.8 | 22,680.3 ns | 391,381 ns | 456,571 ns | 6.3 M/s | 6.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 191.2 ns ±20.5 | 26,900 ns | 557,491.5 ns | 558,591.5 ns | 5.2 M/s | 5.2 M msg/s |

#### chan/select4_rand

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 113.3 ns ±6.9 | 10,590 ns | 131,310.4 ns | 174,885.5 ns | 8.8 M/s | 8.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 114 ns ±17.6 | 9,920 ns | 249,300.6 ns | 254,955.8 ns | 8.8 M/s | 8.8 M msg/s |

#### chan/select4_rr

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 91.5 ns ±9.1 | 12,015.1 ns | 229,865.6 ns | 284,060.8 ns | 10.9 M/s | 10.9 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 122 ns ±7.7 | 10,075 ns | 157,255.5 ns | 970,307.5 ns | 8.2 M/s | 8.2 M msg/s |

#### chan/spsc_b100

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 99.4 ns ±10.8 | 5,250.9 ns | 145,931.3 ns | 180,706 ns | 10.1 M/s | 10.1 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 175.9 ns ±15.8 | 9,393.5 ns | 91,220.2 ns | 91,473.7 ns | 5.7 M/s | 5.7 M msg/s |
| std | std · std · t0 · none | 258.8 ns ±38.5 | 13,000 ns | 169,460.3 ns | 239,660.5 ns | 3.9 M/s | 3.9 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 306 ns ±43.8 | 18,350 ns | 284,430.8 ns | 315,440.8 ns | 3.3 M/s | 3.3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 484.8 ns ±33.4 | 20,826.7 ns | 189,400.3 ns | 210,280.7 ns | 2.1 M/s | 2.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 9,237.1 ns ±589.4 | 78,200 ns | 1.7 ms | 2 ms | 108.3 K/s | 108.3 K msg/s |

#### chan/spsc_one

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 367.9 ns ±33.8 | 34,226.7 ns | 463,627.7 ns | 722,228.3 ns | 2.7 M/s | 2.7 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 1,897.1 ns ±172.4 | 78,040 ns | 1.9 ms | 2.1 ms | 527.1 K/s | 527.1 K msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 7,445.6 ns ±1,353.9 | 61,480 ns | 795,482 ns | 1.1 ms | 134.3 K/s | 134.3 K msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 10,580 ns ±2,970.8 | 56,360 ns | 398,761 ns | 612,562 ns | 94.5 K/s | 94.5 K msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 21,012.2 ns ±3,210.1 | 83,721 ns | 1.8 ms | 2 ms | 47.6 K/s | 47.6 K msg/s |
| std | std · std · t0 · none | 49,929 ns ±4,805.2 | 63,920 ns | 1.1 ms | 1.6 ms | 20 K/s | 20 K msg/s |

#### chan/spsc_unbounded

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 33.4 ns ±2.4 | 2,041.3 ns | 25,990.7 ns | 56,838.8 ns | 30 M/s | 30 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 47.3 ns ±2.8 | 2,596.4 ns | 23,831 ns | 27,785.5 ns | 21.1 M/s | 21.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 52.2 ns ±4.2 | 3,092 ns | 107,866.3 ns | 114,614.3 ns | 19.2 M/s | 19.2 M msg/s |
| std | std · std · t0 · none | 52.4 ns ±2.7 | 2,714 ns | 25,316.1 ns | 66,960.2 ns | 19.1 M/s | 19.1 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 52.8 ns ±2.9 | 3,343.2 ns | 81,579.2 ns | 108,972.9 ns | 18.9 M/s | 18.9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 120.9 ns ±15.8 | 7,355.6 ns | 72,818 ns | 106,409.1 ns | 8.3 M/s | 8.3 M msg/s |

#### chan/wg10k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan-inline | hio_chan 0.1 · bench-hiochan · t0 · none | 73,800.4 ns ±6,272.2 | 6.7 ns | 7.5 ns | 7.6 ns | 13.6 K/s | - |
| crossfire-inline | crossfire 3.1 · bench-chan · t0 · none | 82,068.2 ns ±1,162.1 | 8 ns | 12.5 ns | 18.5 ns | 12.2 K/s | - |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 172,600.9 ns ±5,201.6 | 14.2 ns | 17.9 ns | 19.5 ns | 5.8 K/s | - |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 202,281.1 ns ±8,175.3 | 17.5 ns | 21.6 ns | 22 ns | 4.9 K/s | - |

#### dns/cache_hit

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio-table | tokio 1.54 · bench-dns · t1 · epoll | 19.8 ns ±1.3 | 22 ns | 57.3 ns | 120.8 ns | 50.6 M/s | - |
| hio | hio_dns 0.1 · bench-dns · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 63.5 ns ±0.1 | 62.5 ns | 65 ns | 322.5 ns | 15.7 M/s | - |

#### dns/codec_decode_reply_a4

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Miernik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 176.9 ns ±2.6 | 153.3 ns | 160 ns | 193.3 ns | 5.7 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 811.4 ns ±2.6 | 720 ns | 760 ns | 760 ns | 1.2 M/s | - |

#### dns/codec_encode_query

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Miernik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 51.5 ns ±0 | 46 ns | 70 ns | 248 ns | 19.4 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 550.9 ns ±0.7 | 620 ns | 680 ns | 2,420 ns | 1.8 M/s | - |

#### dns/local_udp_query

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Miernik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 132,571.8 ns ±6,804.8 | 90,961 ns | 1.3 ms | 1.5 ms | 7.5 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · epoll | 158,251.3 ns ±26,979.2 | 104,481 ns | 281,841 ns | 435,921 ns | 6.3 K/s | - |

#### dns/singleflight_64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Miernik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 214,154.2 ns ±18,508.7 | 2,441.3 ns | 7,451.3 ns | 7,570 ns | 4.7 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · epoll | 2.5 ms ±251,773.3 | 37,140.1 ns | 170,709.8 ns | 171,724.8 ns | 0.4 K/s | - |

#### fs/direct_rand_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Miernik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · direct · balanced / page 4096B / interrupt / sq 256 / blk 6 | 423,061.7 ns ±32,648.8 | 419,361 ns | 2 ms | 2.7 ms | 2.4 K/s | 9.7 MB/s |

#### fs/direct_rand_4k_qd16

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Miernik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · direct · balanced / page 4096B / interrupt / sq 256 / blk 6 | 777,578.6 ns ±62,947.5 | 781,082 ns | 2.5 ms | 3 ms | 1.3 K/s | 84.3 MB/s |

#### fs/direct_rand_write_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Miernik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · direct · balanced / page 4096B / interrupt / sq 256 / blk 6 | 429,680.5 ns ±61,014 | 354,721 ns | 1.1 ms | 1.6 ms | 2.3 K/s | 9.5 MB/s |

#### fs/open_close

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Miernik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 1,974.3 ns ±20.5 | 4,040 ns | 22,240 ns | 30,200 ns | 506.5 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 2,834.5 ns ±52.4 | 4,840 ns | 14,640 ns | 20,240 ns | 352.8 K/s | - |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 3,753.3 ns ±312.4 | 6,080 ns | 32,640 ns | 35,000 ns | 266.4 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 50,170.8 ns ±6,073.8 | 46,081 ns | 79,080 ns | 107,800 ns | 19.9 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 141,283.6 ns ±17,315.2 | 74,921 ns | 729,842 ns | 836,522 ns | 7.1 K/s | - |

#### fs/rand_read_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Miernik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 2,420.4 ns ±155.4 | 5,520 ns | 33,081 ns | 63,040 ns | 413.2 K/s | 1.7 GB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 3,126.2 ns ±91.4 | 9,240 ns | 24,160 ns | 62,320 ns | 319.9 K/s | 1.3 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 3,289.7 ns ±219 | 6,680 ns | 26,680 ns | 64,520 ns | 304 K/s | 1.2 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 161,736.6 ns ±25,167.8 | 264,201 ns | 2.6 ms | 3 ms | 6.2 K/s | 25.3 MB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 332,326.2 ns ±42,189.2 | 308,001 ns | 2.6 ms | 2.8 ms | 3 K/s | 12.3 MB/s |

#### fs/seq_read_1m

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Miernik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 14.4 ms ±549,242 | 14.4 ms | 22 ms | 22 ms | 0.1 K/s | 4.7 GB/s |
| std | std · std · t0 · thread | 15.2 ms ±908,563 | 15.2 ms | 27.7 ms | 27.7 ms | 0.1 K/s | 4.4 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 16.7 ms ±933,242 | 16.7 ms | 25.5 ms | 25.5 ms | 0.1 K/s | 4 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 29.8 ms ±2,471,326 | 29.8 ms | 34.8 ms | 34.8 ms | 0 K/s | 2.2 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 39.4 ms ±2,483,487 | 39.4 ms | 45.7 ms | 45.7 ms | 0 K/s | 1.7 GB/s |

#### fs/seq_write_1m

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Miernik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 111.6 ms ±3,876,290 | 111.6 ms | 125.8 ms | 125.8 ms | 0 K/s | 601.3 MB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 112.2 ms ±9,221,824 | 112.2 ms | 129.3 ms | 129.3 ms | 0 K/s | 598.4 MB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 137.3 ms ±3,810,290 | 137.3 ms | 219.3 ms | 219.3 ms | 0 K/s | 488.9 MB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 137.8 ms ±10,314,507 | 137.8 ms | 155.9 ms | 155.9 ms | 0 K/s | 487.1 MB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 152.6 ms ±18,052,368 | 152.6 ms | 207.8 ms | 207.8 ms | 0 K/s | 439.7 MB/s |

#### fs/writev_batch

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Miernik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 9,398.2 ns ±351.5 | 1.1 ms | 3.6 ms | 14.5 ms | 106.4 K/s | 1.7 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 83,304.1 ns ±7,377.8 | 1.2 ms | 4.1 ms | 10 ms | 12 K/s | 196.7 MB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 108,174.8 ns ±13,667.7 | 995,363 ns | 4.3 ms | 22 ms | 9.2 K/s | 151.5 MB/s |

#### mock/chaos_echo_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Miernik wtórny |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 5,768.2 ns ±62.8 | 4,520 ns | 20,720 ns | 23,200 ns | 173.4 K/s | 710.1 MB/s |

#### mock/tcp_echo_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Miernik wtórny |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 3,846 ns ±67.6 | 4,000 ns | 13,240 ns | 15,640 ns | 260 K/s | 1.1 GB/s |

#### mock/wake_storm

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Miernik wtórny |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 21.7 ns ±1.6 | 19.6 ns | 19.6 ns | 24.7 ns | 46.1 M/s | - |

#### net/tcp_conn_rate

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Miernik wtórny |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 117,709 ns ±1,107.8 | 110,560 ns | 321,401 ns | 362,401 ns | 8.5 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 126,303.4 ns ±2,108.1 | 301,321 ns | 1.4 ms | 8.2 ms | 7.9 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 145,977.9 ns ±2,030.1 | 138,840 ns | 342,161 ns | 454,801 ns | 6.9 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 147,598.6 ns ±10,377 | 229,201 ns | 748,042 ns | 918,362 ns | 6.8 K/s | - |
| std | std · std · t0 · thread | 256,634.5 ns ±47,342.1 | 388,641 ns | 1.4 ms | 2.8 ms | 3.9 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 1.9 ms ±151,509.1 | 2.8 ms | 7 ms | 7.6 ms | 0.5 K/s | - |

#### net/tcp_echo_64b

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Miernik wtórny |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 18,923.6 ns ±733.4 | 116,401 ns | 269,321 ns | 388,281 ns | 52.8 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 24,229.2 ns ±327.2 | 364,601 ns | 1.2 ms | 1.3 ms | 41.3 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 28,716.8 ns ±749.7 | 148,640 ns | 644,721 ns | 789,522 ns | 34.8 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 30,381.9 ns ±330.3 | 206,041 ns | 335,041 ns | 416,161 ns | 32.9 K/s | - |
| hio-latency | hio_net 0.1 · bench · t1 · io_uring · latency / page 4096B / busy_poll 50us / sq 256 / blk 6 | 95,982.4 ns ±4,901.3 | 71,840 ns | 587,042 ns | 667,322 ns | 10.4 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 105,423.8 ns ±7,831.7 | 84,960 ns | 169,121 ns | 178,840 ns | 9.5 K/s | - |
| hio-lowmem | hio_net 0.1 · bench · t1 · io_uring · low_memory / page 4096B / interrupt / sq 128 / blk 3 | 115,051.5 ns ±12,759.5 | 84,880 ns | 222,041 ns | 981,682 ns | 8.7 K/s | - |
| hio-throughput | hio_net 0.1 · bench · t1 · io_uring · throughput / page 4096B / interrupt / sq 512 / blk 6 | 129,189.5 ns ±11,227.2 | 123,241 ns | 1.5 ms | 1.6 ms | 7.7 K/s | - |
| std | std · std · t0 · thread | 194,296.9 ns ±17,723.6 | 715,842 ns | 3.2 ms | 4.1 ms | 5.1 K/s | - |
| hio-napi | hio_net 0.1 · bench · t1 · io_uring · NAPI niedostępne lub odrzucone | n/d | - | - | - | - | - |

#### net/tcp_echo_mesh

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Miernik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · io_uring | 184,114.8 ns ±29,763.8 | 1.8 ms | 3.6 ms | 4 ms | 5.4 K/s | - |
| std | std · std · t0 · thread · wiersz mesh wielordzeniowy zaimplementowany tylko dla hio | n/d | - | - | - | - | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll · wiersz mesh wielordzeniowy zaimplementowany tylko dla hio | n/d | - | - | - | - | - |
| smol | smol 2.0 · bench-smol · t1 · epoll · wiersz mesh wielordzeniowy zaimplementowany tylko dla hio | n/d | - | - | - | - | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · wiersz mesh wielordzeniowy zaimplementowany tylko dla hio | n/d | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · wiersz mesh wielordzeniowy zaimplementowany tylko dla hio | n/d | - | - | - | - | - |

#### net/tcp_echo_multi_64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Miernik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 690,287.6 ns ±15,062.4 | 11,759.4 ns | 41,017.6 ns | 99,490.9 ns | 1.4 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 2.2 ms ±137,681.7 | 135,509.1 ns | 303,398.9 ns | 305,930.8 ns | 0.5 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 2.4 ms ±170,188.5 | 141,347.9 ns | 305,132.1 ns | 346,487.8 ns | 0.4 K/s | - |
| std | std · std · t0 · thread | 7.7 ms ±1,127,963 | 647,206.7 ns | 977,162 ns | 1.2 ms | 0.1 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scena nie zaimplementowana dla compio | n/d | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scena nie zaimplementowana dla monoio | n/d | - | - | - | - | - |

#### net/tcp_pipe_64k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Miernik wtórny |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 25.6 ms ±872,643 | 25.6 ms | 38.2 ms | 38.2 ms | 0 K/s | 2.6 GB/s |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 27.4 ms ±974,881 | 27.4 ms | 39.5 ms | 39.5 ms | 0 K/s | 2.4 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 28.1 ms ±992,002 | 28.1 ms | 37.7 ms | 37.7 ms | 0 K/s | 2.4 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 32.8 ms ±1,084,482 | 32.8 ms | 43.7 ms | 43.7 ms | 0 K/s | 2 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 36.3 ms ±3,334,489 | 36.3 ms | 47.7 ms | 47.7 ms | 0 K/s | 1.8 GB/s |
| std | std · std · t0 · thread | 36.6 ms ±1,539,644 | 36.6 ms | 49.4 ms | 49.4 ms | 0 K/s | 1.8 GB/s |

#### net/tcp_proxy_4k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| smol | smol 2.0 · bench-smol · t1 · epoll | 63,889.1 ns ±2,643.1 | 361,321 ns | 1.1 ms | 8.5 ms | 15.7 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 65,967 ns ±3,235.9 | 261,321 ns | 411,321 ns | 459,041 ns | 15.2 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 266,132.1 ns ±33,534.4 | 311,481 ns | 1.3 ms | 1.4 ms | 3.8 K/s | - |
| std | std · std · t0 · thread | 384,166.4 ns ±59,188.3 | 1.3 ms | 3.9 ms | 4.9 ms | 2.6 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scene not implemented for compio | N/d | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scene not implemented for monoio | N/d | - | - | - | - | - |

#### net/udp_batch_64

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 518,651.2 ns ±14,998.1 | 8,180.7 ns | 16,170 ns | 21,910 ns | 1.9 K/s | 123.4 K msg/s |
| std | std · std · t0 · thread | 603,639.2 ns ±60,064.2 | 13,484.4 ns | 49,580.1 ns | 51,233.9 ns | 1.7 K/s | 106 K msg/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 725,920.2 ns ±17,627.9 | 11,460.7 ns | 23,468.8 ns | 170,478.6 ns | 1.4 K/s | 88.2 K msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 895,475 ns ±13,459.2 | 14,500 ns | 17,778.8 ns | 184,233 ns | 1.1 K/s | 71.5 K msg/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scene not implemented for compio | N/d | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scene not implemented for monoio | N/d | - | - | - | - | - |

#### net/udp_managed_64

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-classic | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 417,061.1 ns ±17,330 | 11,702.5 ns | 15,867.5 ns | 17,570 ns | 2.4 K/s | 76.7 K msg/s |
| hio-managed | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 502,144 ns ±32,930.2 | 13,266.3 ns | 19,837.6 ns | 22,232.6 ns | 2 K/s | 63.7 K msg/s |

#### net/udp_pingpong

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 17,426.3 ns ±662.5 | 38,240 ns | 150,521 ns | 163,120 ns | 57.4 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 18,362.9 ns ±1,837.9 | 178,201 ns | 2.1 ms | 3.7 ms | 54.5 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 24,548.5 ns ±1,713.4 | 52,400 ns | 166,001 ns | 209,360 ns | 40.7 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 26,324.1 ns ±447.8 | 111,081 ns | 610,282 ns | 635,561 ns | 38 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 112,469.2 ns ±13,140.2 | 72,640 ns | 394,081 ns | 759,362 ns | 8.9 K/s | - |
| std | std · std · t0 · thread | 113,086.7 ns ±20,571.9 | 318,961 ns | 1.5 ms | 2.2 ms | 8.8 K/s | - |

#### net/uds_echo_64k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 13.3 ms ±248,360 | 13.3 ms | 22.1 ms | 22.1 ms | 0.1 K/s | 5 GB/s |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 13.9 ms ±210,121 | 13.9 ms | 23.9 ms | 23.9 ms | 0.1 K/s | 4.8 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 14.9 ms ±209,241 | 14.9 ms | 23.2 ms | 23.2 ms | 0.1 K/s | 4.5 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 15 ms ±453,480 | 15 ms | 24 ms | 24 ms | 0.1 K/s | 4.5 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 17.3 ms ±615,602 | 17.3 ms | 27.5 ms | 27.5 ms | 0.1 K/s | 3.9 GB/s |
| std | std · std · t0 · thread | 19.1 ms ±1,682,844 | 19.1 ms | 35.9 ms | 35.9 ms | 0.1 K/s | 3.5 GB/s |

#### queue/mpmc_round_b1024

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 32.2 ns ±3.1 | 28.8 ns | 28.8 ns | 28.8 ns | 31.1 M/s | 31.1 M msg/s |
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 33.6 ns ±0.9 | 29.3 ns | 36 ns | 221.3 ns | 29.7 M/s | 29.7 M msg/s |

#### queue/mpmc_seg_round

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 48.4 ns ±0.9 | 41.9 ns | 45.7 ns | 66.7 ns | 20.7 M/s | 20.7 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 49.2 ns ±1.5 | 43.8 ns | 43.9 ns | 49.5 ns | 20.3 M/s | 20.3 M msg/s |

#### queue/mpmc_seg_xthread4

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 3.2 ms ±283,281 | 3.2 ms | 5.1 ms | 5.1 ms | 0.3 K/s | 20.3 M msg/s |
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 3.6 ms ±424,361 | 3.6 ms | 5 ms | 5 ms | 0.3 K/s | 18.3 M msg/s |

#### queue/mpmc_xthread4_b1024

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 4 ms ±514,842 | 4 ms | 5.9 ms | 5.9 ms | 0.3 K/s | 16.5 M msg/s |
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 5.6 ms ±696,242 | 5.6 ms | 10.2 ms | 10.2 ms | 0.2 K/s | 11.6 M msg/s |

#### queue/one_round

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-one | hio_queue 0.1 · default · t0 · none | 18.6 ns ±0.3 | 15.6 ns | 18.5 ns | 71.9 ns | 53.8 M/s | 53.8 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 32.9 ns ±1.9 | 28.4 ns | 29.7 ns | 29.7 ns | 30.4 M/s | 30.4 M msg/s |

#### queue/spsc_round_b1024

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-spsc | hio_queue 0.1 · default · t0 · none | 10.4 ns ±0.4 | 9.2 ns | 11.7 ns | 62.5 ns | 95.9 M/s | 95.9 M msg/s |
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 10.7 ns ±0.1 | 9.8 ns | 11.1 ns | 72.8 ns | 93.4 M/s | 93.4 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 28 ns ±0.1 | 28.9 ns | 32.2 ns | 147.8 ns | 35.7 M/s | 35.7 M msg/s |

#### queue/spsc_seg_round

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 12.7 ns ±0.1 | 11.6 ns | 12.2 ns | 14.7 ns | 78.7 M/s | 78.7 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 46.9 ns ±0.4 | 43.6 ns | 43.6 ns | 47.3 ns | 21.3 M/s | 21.3 M msg/s |

#### queue/spsc_seg_xthread

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 1.7 ms ±520,082 | 1.7 ms | 3.4 ms | 3.4 ms | 0.6 K/s | 38.5 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 4.8 ms ±596,081 | 4.8 ms | 6.9 ms | 6.9 ms | 0.2 K/s | 13.5 M msg/s |

#### queue/spsc_xthread_b1024

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 695,202 ns ±225,200 | 695,202 ns | 5.8 ms | 5.8 ms | 1.4 K/s | 94.3 M msg/s |
| hio-spsc | hio_queue 0.1 · default · t0 · none | 773,642 ns ±34,920 | 773,642 ns | 1.3 ms | 1.3 ms | 1.3 K/s | 84.7 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 5.4 ms ±1,780,884 | 5.4 ms | 9.1 ms | 9.1 ms | 0.2 K/s | 12 M msg/s |

#### req/http_body_64k

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 233,963.2 ns ±21,934.5 | 1.3 ms | 4.4 ms | 10.9 ms | 4.3 K/s | 280.1 MB/s |
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 252,388.4 ns ±34,719.2 | 1.7 ms | 4.7 ms | 4.8 ms | 4 K/s | 259.7 MB/s |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 262,245.1 ns ±39,981.9 | 1.5 ms | 3.9 ms | 4.4 ms | 3.8 K/s | 249.9 MB/s |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 307,725 ns ±54,936.1 | 1.3 ms | 3.1 ms | 3.3 ms | 3.2 K/s | 213 MB/s |

#### req/http_concurrent_16

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 18,665.5 ns ±1,864.7 | 262,710.7 ns | 677,531.8 ns | 891,462.4 ns | 53.6 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 20,332.5 ns ±1,305.5 | 233,855.6 ns | 590,931.6 ns | 674,091.8 ns | 49.2 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 31,831.1 ns ±2,423.4 | 250,445.6 ns | 550,174 ns | 561,819 ns | 31.4 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 55,254.9 ns ±1,869.2 | 252,745.6 ns | 672,324.3 ns | 793,812.1 ns | 18.1 K/s | - |

#### req/http_keepalive

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 128,680.1 ns ±13,920.7 | 1.4 ms | 3.4 ms | 4.5 ms | 7.8 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 160,375.3 ns ±16,196.7 | 1.2 ms | 3.3 ms | 3.7 ms | 6.2 K/s | - |
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 174,653.9 ns ±15,789.7 | 1.8 ms | 4.3 ms | 4.3 ms | 5.7 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 237,055.9 ns ±33,159.6 | 1.4 ms | 3.3 ms | 4 ms | 4.2 K/s | - |

#### req/https_keepalive

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 175,301.3 ns ±13,783.1 | 3.2 ms | 6.9 ms | 7.4 ms | 5.7 K/s | - |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 181,025.1 ns ±17,338.6 | 3.2 ms | 6 ms | 6.3 ms | 5.5 K/s | - |
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 214,530.7 ns ±10,295 | 3.4 ms | 6.7 ms | 7.3 ms | 4.7 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 244,083.4 ns ±17,920.3 | 2.5 ms | 5 ms | 5.9 ms | 4.1 K/s | - |

#### signal/recv_one

| Implementacja | Metadane | Czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_signal 0.1 · bench-signal · t1 · io_uring | 2,992.6 ns ±102 | 3,440 ns | 3,960 ns | 11,400 ns | 334.2 K/s | - |
| tokio | tokio 1.54 · bench-signal · t1 · epoll | 7,682.1 ns ±91.2 | 7,040 ns | 12,560 ns | 13,080 ns | 130.2 K/s | - |

#### slab/dense_insert_remove

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 4.1 ns ±0.1 | 3.6 ns | 4 ns | 23.2 ns | 246 M/s | - |
| hio-dense | hio_slab 0.1 · default · t0 · none | 6.4 ns ±0.1 | 6.4 ns | 7.6 ns | 33.9 ns | 156.4 M/s | - |

#### slab/dense_lookup_hot

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio-dense | hio_slab 0.1 · default · t0 · none | 1.6 ns ±0 | 1.4 ns | 1.5 ns | 1.6 ns | 632.3 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 1.6 ns ±0 | 1.4 ns | 1.7 ns | 11.5 ns | 620.8 M/s | - |

#### slab/gen_insert_remove

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 3.1 ns ±0.1 | 2.8 ns | 3.6 ns | 12.8 ns | 318.7 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 4.2 ns ±0.1 | 3.7 ns | 3.7 ns | 4.2 ns | 238.4 M/s | - |
| hio-gen | hio_slab 0.1 · default · t0 · none | 10.2 ns ±0.5 | 8.9 ns | 9.3 ns | 10.1 ns | 98.2 M/s | - |

#### slab/gen_lookup_hot

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 1.6 ns ±0 | 1.4 ns | 15.1 ns | 47.1 ns | 628.7 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 1.6 ns ±0 | 1.4 ns | 1.4 ns | 1.8 ns | 621.3 M/s | - |
| hio-gen | hio_slab 0.1 · default · t0 · none | 2.1 ns ±0.1 | 1.8 ns | 1.9 ns | 1.9 ns | 480.7 M/s | - |

#### slab/insert_remove

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 3.1 ns ±0.2 | 2.7 ns | 2.8 ns | 4.6 ns | 323.8 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 4.2 ns ±0.1 | 3.7 ns | 5.2 ns | 29.5 ns | 238.5 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 12.2 ns ±0.3 | 10.6 ns | 11.1 ns | 15.9 ns | 82.1 M/s | - |

#### slab/lookup_hot

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 1.6 ns ±0.1 | 1.4 ns | 1.4 ns | 1.4 ns | 642.1 M/s | - |
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 1.6 ns ±0 | 1.4 ns | 1.6 ns | 1.8 ns | 628.9 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 2.8 ns ±0 | 2.3 ns | 3.9 ns | 18.4 ns | 357.5 M/s | - |

#### spawn/blocking_batch64

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · io_uring | 167,436.7 ns ±12,180.5 | 1,385.6 ns | 30,397 ns | 37,659.5 ns | 6 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 629,295.9 ns ±38,528.6 | 8,042.5 ns | 33,558.8 ns | 41,487 ns | 1.6 K/s | - |

#### spawn/blocking_round

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · io_uring | 21,194.1 ns ±2,103.7 | 34,600 ns | 577,241 ns | 1.3 ms | 47.2 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 84,739.8 ns ±11,197.8 | 42,840 ns | 1.5 ms | 1.6 ms | 11.8 K/s | - |

#### spawn/done

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 92.4 ns ±7.2 | 98.2 ns | 130.9 ns | 1,101.8 ns | 10.8 M/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 316 ns ±2.9 | 280 ns | 360 ns | 360 ns | 3.2 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 347.6 ns ±3 | 813.3 ns | 3,040 ns | 4,600 ns | 2.9 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 451.5 ns ±8.8 | 386.7 ns | 493.3 ns | 613.3 ns | 2.2 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 577.9 ns ±31.6 | 840 ns | 960 ns | 3,120 ns | 1.7 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 81,130.8 ns ±9,806.9 | 55,920 ns | 2 ms | 2 ms | 12.3 K/s | - |

#### spawn/many_batch

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 5,407.4 ns ±15.8 | 85.6 ns | 98.8 ns | 185 ns | 184.9 K/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 5,550.9 ns ±30.4 | 83.8 ns | 125.6 ns | 258.1 ns | 180.2 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 8,475.9 ns ±122.2 | 128.8 ns | 216.3 ns | 253.8 ns | 118 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 17,093.5 ns ±228.6 | 286.9 ns | 509.4 ns | 1,481.9 ns | 58.5 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 19,079.5 ns ±566 | 321.9 ns | 420 ns | 422.5 ns | 52.4 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 136,294.1 ns ±10,407.3 | 1,851.9 ns | 39,328.2 ns | 67,805.8 ns | 7.3 K/s | - |

#### spawn/remote_wake

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio-mesh | hio-mesh · t1 · none | 124,595.3 ns ±11,585.2 | 8,880 ns | 344,041 ns | 543,921 ns | 8 K/s | - |

#### spawn/yield_rt

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 28.8 ns ±0.6 | 27.4 ns | 28.6 ns | 40 ns | 34.7 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 55.8 ns ±0.7 | 77.8 ns | 222.2 ns | 286.7 ns | 17.9 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 93.2 ns ±1.8 | 149.1 ns | 160 ns | 596.4 ns | 10.7 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 285.5 ns ±1.7 | 250 ns | 330 ns | 330 ns | 3.5 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 636.2 ns ±3.3 | 1,320 ns | 1,620 ns | 8,140 ns | 1.6 M/s | - |

#### sync/gate_round

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 0.7 ns ±0.1 | 0.9 ns | 1 ns | 2 ns | 1,375.9 M/s | - |

#### sync/mpsc_pair

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 18.5 ns ±0 | 25.2 ns | 27.4 ns | 74.1 ns | 53.9 M/s | 53.9 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 126.9 ns ±4.2 | 380 ns | 1,365 ns | 2,670 ns | 7.9 M/s | 7.9 M msg/s |

#### sync/mutex_lock

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 7.3 ns ±0.4 | 7.6 ns | 8.8 ns | 22.2 ns | 136.5 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 64.7 ns ±0.1 | 147.5 ns | 210 ns | 1,010 ns | 15.5 M/s | - |

#### sync/notify_pingpong

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 86.3 ns ±0.2 | 103.3 ns | 110 ns | 293.3 ns | 11.6 M/s | 11.6 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 307.4 ns ±14.2 | 720 ns | 980 ns | 6,530 ns | 3.3 M/s | 3.3 M msg/s |

#### sync/oneshot_rt

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 33.3 ns ±2.5 | 33.5 ns | 34.8 ns | 130.3 ns | 30.1 M/s | 30.1 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 85.9 ns ±4.8 | 196.7 ns | 756.7 ns | 1,120 ns | 11.6 M/s | 11.6 M msg/s |

#### sync/rwlock_read

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 6.5 ns ±0.4 | 6.5 ns | 20 ns | 43.9 ns | 153.2 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 62.6 ns ±0.4 | 150 ns | 897.5 ns | 905 ns | 16 M/s | - |

#### sync/rwlock_write

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 6.4 ns ±0 | 6.9 ns | 41.5 ns | 62.4 ns | 156.6 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 58.4 ns ±0.2 | 135.6 ns | 608.9 ns | 1,231.1 ns | 17.1 M/s | - |

#### sync/sem_round

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 9.9 ns ±0.1 | 9.8 ns | 11 ns | 25.9 ns | 101.3 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 63 ns ±2.4 | 150 ns | 337.5 ns | 1,032.5 ns | 15.9 M/s | - |

#### timer/arm_cancel

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 36.1 ns ±2.2 | 35.7 ns | 117.1 ns | 271.4 ns | 27.7 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 117.8 ns ±7.1 | 106.7 ns | 111.1 ns | 137.8 ns | 8.5 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 234.8 ns ±5.4 | 424 ns | 2,392 ns | 5,048 ns | 4.3 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 286.2 ns ±17.3 | 330 ns | 530 ns | 2,200 ns | 3.5 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 531.4 ns ±17 | 1,340 ns | 4,340 ns | 5,360 ns | 1.9 M/s | - |

#### timer/fire_batch

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| smol | smol 2.0 · bench-smol · t1 · epoll | 84,898.8 ns ±4,819.5 | 1,365.6 ns | 7,571.3 ns | 25,200.1 ns | 11.8 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 92,080.5 ns ±4,766.1 | 1,168.1 ns | 2,733.1 ns | 13,023.2 ns | 10.9 K/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 1.2 ms ±21,466.4 | 17,201.3 ns | 29,502.6 ns | 57,199.5 ns | 0.8 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 1.4 ms ±51,006 | 19,990.7 ns | 37,965.7 ns | 44,729.5 ns | 0.7 K/s | - |

#### timer/fire_batch_virtual

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 129,105.7 ns ±6,677.2 | 108.6 ns | 203.7 ns | 360.1 ns | 7.7 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 679,304.3 ns ±3,161.8 | 615.3 ns | 686.7 ns | 11,154.1 ns | 1.5 K/s | - |

#### timer/timeout_ready

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| compio | compio 0.19 · bench-compio · t1 · io_uring | 5.7 ns ±0.3 | 5.9 ns | 6.4 ns | 9.1 ns | 175.4 M/s | - |
| hio | hio 0.1 · default · t1 · hio_exec | 13.4 ns ±0.9 | 13.9 ns | 14.4 ns | 36.3 ns | 74.6 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 46.1 ns ±0.3 | 72.7 ns | 76.4 ns | 227.3 ns | 21.7 M/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 58.2 ns ±0.5 | 53.3 ns | 53.4 ns | 113.3 ns | 17.2 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 69.9 ns ±0.7 | 162.7 ns | 250.7 ns | 853.3 ns | 14.3 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 118.3 ns ±1.4 | 155.6 ns | 177.8 ns | 693.3 ns | 8.5 M/s | - |

#### tls/echo_4k

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 180,801.6 ns ±20,282.8 | 136,600 ns | 408,321 ns | 442,041 ns | 5.5 K/s | - |
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 182,151.7 ns ±16,855 | 188,121 ns | 801,322 ns | 911,002 ns | 5.5 K/s | - |

#### tls/handshake_full

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 1.7 ms ±85,042.4 | 1.7 ms | 3.3 ms | 3.6 ms | 0.6 K/s | - |
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 1.9 ms ±167,257.8 | 1.9 ms | 4.3 ms | 5.1 ms | 0.5 K/s | - |

#### tls/handshake_resume

| Implementacja | Metadane | Czas jednej operacji | P50 | P99 | P999 | Przepustowość | Wskaźniki dodatkowe |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 1.7 ms ±118,500.3 | 2.1 ms | 4.2 ms | 4.7 ms | 0.6 K/s | - |
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 1.8 ms ±78,489.4 | 2 ms | 3.2 ms | 4.2 ms | 0.6 K/s | - |

#### tls/pipe_64k

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik poboczny |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 18.1 ms ±508,401 | 18.1 ms | 27.7 ms | 27.7 ms | 0.1 K/s | 927.4 MB/s |
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 6 | 21.3 ms ±881,122 | 21.3 ms | 27.9 ms | 27.9 ms | 0 K/s | 788.8 MB/s |

### c2 (linux/x86_64, 8 wątków)

Odcisk palca `6bb0a9a510efe1e5`

#### buf/alloc_free_1m

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik poboczny |
|---|---|---|---|---|---|---|---|
| vec | std · std · t0 · none | 45.1 ns ±2.4 | 37 ns | 56.2 ns | 71.9 ns | 22.2 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 47.4 ns ±4.5 | 43.7 ns | 56.9 ns | 65.6 ns | 21.1 M/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 47.9 ns ±3.5 | 39.6 ns | 51.6 ns | 58.2 ns | 20.9 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 81.2 ns ±5.1 | 82.5 ns | 107.8 ns | 122.5 ns | 12.3 M/s | - |

#### buf/alloc_free_4k

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik poboczny |
|---|---|---|---|---|---|---|---|
| vec | std · std · t0 · none | 58.8 ns ±5.2 | 52.3 ns | 61.2 ns | 74.6 ns | 17 M/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 61 ns ±3.8 | 47.1 ns | 61.9 ns | 63.1 ns | 16.4 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 61.2 ns ±2.7 | 55.4 ns | 69.5 ns | 76.1 ns | 16.3 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 94.2 ns ±7.1 | 81 ns | 107.5 ns | 119.4 ns | 10.6 M/s | - |

#### buf/alloc_free_64b

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik poboczny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 12.3 ns ±0.7 | 9.8 ns | 10.4 ns | 11.9 ns | 81.1 M/s | - |
| vec | std · std · t0 · none | 14 ns ±1.2 | 13.9 ns | 15.3 ns | 16.4 ns | 71.6 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 17.1 ns ±2.1 | 18.5 ns | 20.7 ns | 22.6 ns | 58.6 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 148.8 ns ±9.7 | 120.1 ns | 163.1 ns | 229 ns | 6.7 M/s | - |

#### buf/alloc_free_64k

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik poboczny |
|---|---|---|---|---|---|---|---|
| bytes | bytes 1.12 · bench-bytes · t0 · none | 67.4 ns ±3.7 | 71.5 ns | 83.5 ns | 152.2 ns | 14.8 M/s | - |
| hio-local | hio_buf 0.1 · default · t0 · none | 68.7 ns ±5.2 | 74.1 ns | 79.5 ns | 101.5 ns | 14.6 M/s | - |
| vec | std · std · t0 · none | 73.6 ns ±4.8 | 57.2 ns | 114.5 ns | 124.5 ns | 13.6 M/s | - |
| hio-aligned | hio_buf 0.1 · default · t0 · none | 81.7 ns ±6.5 | 82.5 ns | 108.7 ns | 1,860.3 ns | 12.2 M/s | - |

#### buf/clone_handle

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik poboczny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 6.1 ns ±0.3 | 5.6 ns | 6.4 ns | 6.7 ns | 164 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 26.9 ns ±2.1 | 21.1 ns | 22.9 ns | 35.3 ns | 37.2 M/s | - |
| vec | std · std · t0 · none | 139.5 ns ±17.3 | 140.3 ns | 177.8 ns | 2,313.1 ns | 7.2 M/s | 29.4 GB/s |

#### buf/fill

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik poboczny |
|---|---|---|---|---|---|---|---|
| vec | std · std · t0 · none | 63.1 ns ±3.7 | 60.1 ns | 85.8 ns | 685 ns | 15.8 M/s | 64.9 GB/s |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 66.2 ns ±5.2 | 55.7 ns | 70.1 ns | 110.2 ns | 15.1 M/s | 61.8 GB/s |
| hio-local | hio_buf 0.1 · default · t0 · none | 67.4 ns ±2.4 | 61.4 ns | 90.2 ns | 1,095.3 ns | 14.8 M/s | 60.8 GB/s |

#### buf/pool_1m

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik poboczny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 3.5 ns ±0.2 | 3.5 ns | 4.1 ns | 4.9 ns | 289.4 M/s | - |

#### buf/pool_4k

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik poboczny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 38.5 ns ±2 | 34.7 ns | 39.7 ns | 44.7 ns | 26 M/s | - |

#### buf/pool_64b

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik poboczny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 35.5 ns ±1.8 | 32.5 ns | 37 ns | 41.8 ns | 28.2 M/s | - |

#### buf/pool_64k

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik poboczny |
|---|---|---|---|---|---|---|---|
| hio-pool | hio_buf 0.1 · default · t0 · none | 38.8 ns ±3.2 | 34.7 ns | 590.7 ns | 863.5 ns | 25.8 M/s | - |

#### buf/split_view

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik poboczny |
|---|---|---|---|---|---|---|---|
| hio-local | hio_buf 0.1 · default · t0 · none | 5.7 ns ±0.2 | 5.5 ns | 5.6 ns | 6.4 ns | 174.6 M/s | - |
| bytes | bytes 1.12 · bench-bytes · t0 · none | 26.3 ns ±1.2 | 24.1 ns | 430 ns | 619.1 ns | 38 M/s | - |

#### chan/async_spsc_b100

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik poboczny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 29.5 ns ±0.9 | 81.6 ns | 178.6 ns | 604.4 ns | 33.9 M/s | 33.9 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 41.6 ns ±2.4 | 246.9 ns | 1,060 ns | 1,359 ns | 24 M/s | 24 M msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 43.9 ns ±3.4 | 111.5 ns | 287.5 ns | 586.3 ns | 22.8 M/s | 22.8 M msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 53 ns ±1.6 | 154.5 ns | 782 ns | 2,920.7 ns | 18.9 M/s | 18.9 M msg/s |
| async-channel | async-channel 2.5 · bench-chan · t1 · none | 94.5 ns ±4.5 | 293.3 ns | 2,292.5 ns | 2,837.1 ns | 10.6 M/s | 10.6 M msg/s |

#### chan/mpmc16_b100

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik poboczny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 132.4 ns ±51.4 | 157,578.6 ns | 1.8 ms | 2.2 ms | 7.6 M/s | 7.6 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 153.1 ns ±11.8 | 215,354.9 ns | 829,510.1 ns | 1.1 ms | 6.5 M/s | 6.5 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 164.4 ns ±24.8 | 182,270.1 ns | 1.7 ms | 3.3 ms | 6.1 M/s | 6.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 730.1 ns ±146 | 202,556.7 ns | 4.5 ms | 6.7 ms | 1.4 M/s | 1.4 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 15,190.3 ns ±5,810.4 | 130,714.1 ns | 1.9 ms | 2 ms | 65.8 K/s | 65.3 K msg/s |

#### chan/mpmc16_unbounded

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik poboczny |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan · t0 · none | 37 ns ±3.7 | 182,650.8 ns | 847,782.3 ns | 1.1 ms | 27.1 M/s | 27.1 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 47.9 ns ±7.1 | 108,209.1 ns | 747,200.5 ns | 10.6 ms | 20.9 M/s | 20.9 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 59 ns ±14.3 | 118,433.8 ns | 1.8 ms | 2.2 ms | 17 M/s | 17 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 65.2 ns ±6.9 | 210,065.6 ns | 4.7 ms | 4.9 ms | 15.3 M/s | 15.3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 179.9 ns ±18.3 | 148,270.6 ns | 1.7 ms | 7.9 ms | 5.6 M/s | 5.6 M msg/s |

#### chan/mpmc2_b100

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik poboczny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 77.7 ns ±29.7 | 47,050.9 ns | 696,438.9 ns | 754,919.5 ns | 12.9 M/s | 12.9 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 111.8 ns ±25.6 | 50,088.4 ns | 498,212.9 ns | 578,711.8 ns | 8.9 M/s | 8.9 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 131.1 ns ±36.6 | 57,429.6 ns | 499,952.5 ns | 849,086.6 ns | 7.6 M/s | 7.6 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 448.3 ns ±140.5 | 172,361.5 ns | 1.6 ms | 1.7 ms | 2.2 M/s | 2.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 1,694.1 ns ±566.4 | 197,979 ns | 1 ms | 1.8 ms | 590.3 K/s | 590.3 K msg/s |

#### chan/mpmc2_unbounded

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik poboczny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 42.4 ns ±7.9 | 22,659.3 ns | 535,251.5 ns | 669,311.3 ns | 23.6 M/s | 23.6 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 44.9 ns ±7.1 | 18,247.1 ns | 142,079.6 ns | 165,374.9 ns | 22.3 M/s | 22.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 46.3 ns ±4.2 | 18,394.2 ns | 99,427.9 ns | 119,591.4 ns | 21.6 M/s | 21.6 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 48.1 ns ±10.3 | 57,512.2 ns | 431,022.8 ns | 560,667.8 ns | 20.8 M/s | 20.8 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 71.1 ns ±7.8 | 37,585.7 ns | 282,292.3 ns | 1.2 ms | 14.1 M/s | 14.1 M msg/s |

#### chan/mpmc4_b100

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik poboczny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 155.6 ns ±16.2 | 230,807.5 ns | 12 ms | 12.1 ms | 6.4 M/s | 6.4 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 156.7 ns ±29.6 | 191,471.8 ns | 947,594.8 ns | 2.8 ms | 6.4 M/s | 6.4 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 225.8 ns ±33.4 | 231,982 ns | 1.5 ms | 1.6 ms | 4.4 M/s | 4.4 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 315.8 ns ±93 | 169,448 ns | 3.3 ms | 3.8 ms | 3.2 M/s | 3.2 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 744 ns ±233.2 | 208,866.8 ns | 1.4 ms | 1.8 ms | 1.3 M/s | 1.3 M msg/s |

#### chan/mpmc4_unbounded

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik poboczny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 44.5 ns ±9 | 37,781.9 ns | 401,782.4 ns | 1.2 ms | 22.5 M/s | 22.5 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 46.6 ns ±10.9 | 33,592.1 ns | 159,019.7 ns | 201,721.7 ns | 21.5 M/s | 21.5 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 49.4 ns ±11.8 | 66,311 ns | 355,311.4 ns | 660,378.6 ns | 20.2 M/s | 20.2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 57.4 ns ±5.6 | 37,444.2 ns | 1.3 ms | 5 ms | 17.4 M/s | 17.4 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 107.7 ns ±13.2 | 210,328.1 ns | 4.6 ms | 6.3 ms | 9.3 M/s | 9.3 M msg/s |

#### chan/mpmc8_b100

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik poboczny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 137.8 ns ±45.5 | 152,150.9 ns | 929,036.6 ns | 1.1 ms | 7.3 M/s | 7.3 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 146.2 ns ±10.5 | 287,955.3 ns | 1.2 ms | 2.3 ms | 6.8 M/s | 6.8 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 184.3 ns ±75.4 | 127,429.9 ns | 806,230.5 ns | 1.4 ms | 5.4 M/s | 5.4 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 323.1 ns ±146.2 | 141,343.3 ns | 2.9 ms | 3.1 ms | 3.1 M/s | 3.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 664.9 ns ±178.4 | 157,072.5 ns | 876,351.3 ns | 1 ms | 1.5 M/s | 1.5 M msg/s |

#### chan/mpmc8_unbounded

| Implementacja | Metadane | Czas jednokrotny | P50 | P99 | P999 | Przepustowość | Wskaźnik poboczny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 44.6 ns ±10.6 | 62,391.9 ns | 520,279.7 ns | 620,677.9 ns | 22.4 M/s | 22.4 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 51.9 ns ±15.8 | 117,197.1 ns | 753,618.1 ns | 1 ms | 19.2 M/s | 19.2 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 54.4 ns ±7.3 | 75,013.5 ns | 817,250.9 ns | 1.4 ms | 18.4 M/s | 18.4 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 62 ns ±9.5 | 125,262.6 ns | 1.3 ms | 1.6 ms | 16.1 M/s | 16.1 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 118.9 ns ±21.8 | 119,512.6 ns | 1.3 ms | 2.3 ms | 8.4 M/s | 8.4 M msg/s |

#### chan/mpsc16_b100

| Implementacja | Metadane | Śr. czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 128 ns ±25.1 | 37,153 ns | 312,046.2 ns | 313,756.9 ns | 7.8 M/s | 7.8 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 169.3 ns ±65.2 | 56,439.5 ns | 3.9 ms | 8.3 ms | 5.9 M/s | 5.9 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 445.3 ns ±83 | 45,974.3 ns | 234,660.8 ns | 288,811.1 ns | 2.2 M/s | 2.2 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 668.9 ns ±36.2 | 66,505.1 ns | 594,469.8 ns | 840,995.9 ns | 1.5 M/s | 1.5 M msg/s |
| std | std · std · t0 · none | 784.7 ns ±177 | 66,120.1 ns | 725,819.4 ns | 818,710 ns | 1.3 M/s | 1.3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 2,910.7 ns ±665.3 | 51,251.7 ns | 246,176 ns | 259,932.3 ns | 343.6 K/s | 343.4 K msg/s |

#### chan/mpsc16_unbounded

| Implementacja | Metadane | Śr. czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 30.7 ns ±3.2 | 21,636.2 ns | 434,715.9 ns | 493,157.7 ns | 32.6 M/s | 32.6 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 31.2 ns ±1.7 | 27,157.8 ns | 290,916.9 ns | 459,769.2 ns | 32.1 M/s | 32.1 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 34.3 ns ±9.9 | 50,980.6 ns | 385,366.6 ns | 637,894.4 ns | 29.1 M/s | 29.1 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 80.3 ns ±6.5 | 69,670.3 ns | 1.1 ms | 1.3 ms | 12.5 M/s | 12.5 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 84 ns ±14.3 | 77,253.3 ns | 1.4 ms | 1.8 ms | 11.9 M/s | 11.9 M msg/s |
| std | std · std · t0 · none | 92.9 ns ±37.6 | 34,591.9 ns | 565,773.8 ns | 1.2 ms | 10.8 M/s | 10.8 M msg/s |

#### chan/mpsc1_b100

| Implementacja | Metadane | Śr. czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 134.2 ns ±77 | 21,253.4 ns | 176,788.1 ns | 229,302.3 ns | 7.5 M/s | 7.5 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 443.7 ns ±404.7 | 68,614.7 ns | 272,204 ns | 398,933 ns | 2.3 M/s | 2.3 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 707.8 ns ±444.4 | 66,749 ns | 564,010.5 ns | 570,577.5 ns | 1.4 M/s | 1.4 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 1,211.3 ns ±398.6 | 144,700 ns | 2.2 ms | 6.1 ms | 825.5 K/s | 825.5 K msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 2,126.9 ns ±223.7 | 163,114 ns | 2 ms | 4.2 ms | 470.2 K/s | 470.2 K msg/s |
| std | std · std · t0 · none | 2,991.8 ns ±700.3 | 215,632 ns | 2.9 ms | 3.4 ms | 334.2 K/s | 334.2 K msg/s |

#### chan/mpsc1_unbounded

| Implementacja | Metadane | Śr. czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 24.7 ns ±5.2 | 7,063.2 ns | 145,839.7 ns | 459,052.6 ns | 40.6 M/s | 40.6 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 25.9 ns ±4.3 | 13,501.8 ns | 150,838.1 ns | 846,071.6 ns | 38.7 M/s | 38.7 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 33.4 ns ±4.6 | 4,476.4 ns | 27,512.9 ns | 41,295.2 ns | 29.9 M/s | 29.9 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 37.8 ns ±8.2 | 7,904 ns | 40,497.6 ns | 45,528.6 ns | 26.4 M/s | 26.4 M msg/s |
| std | std · std · t0 · none | 45.7 ns ±11.3 | 6,739 ns | 48,122.9 ns | 55,491.5 ns | 21.9 M/s | 21.9 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 57.3 ns ±3.3 | 14,359 ns | 364,012.5 ns | 404,561.3 ns | 17.5 M/s | 17.5 M msg/s |

#### chan/mpsc2_b100

| Implementacja | Metadane | Śr. czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 124.4 ns ±19.1 | 31,641.4 ns | 175,150 ns | 199,385.1 ns | 8 M/s | 8 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 136.1 ns ±55.6 | 45,091.6 ns | 407,125.9 ns | 638,083.5 ns | 7.3 M/s | 7.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 336.5 ns ±177.5 | 169,881 ns | 1.5 ms | 1.7 ms | 3 M/s | 3 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 1,029 ns ±370.7 | 205,888 ns | 1.1 ms | 1.8 ms | 971.9 K/s | 971.9 K msg/s |
| std | std · std · t0 · none | 1,679 ns ±658.5 | 98,378.5 ns | 903,317.5 ns | 1.3 ms | 595.6 K/s | 595.6 K msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 2,075.6 ns ±445 | 220,210 ns | 9.9 ms | 40.6 ms | 481.8 K/s | 481.8 K msg/s |

#### chan/mpsc2_unbounded

| Implementacja | Metadane | Śr. czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 28.5 ns ±1.9 | 6,495.7 ns | 40,445.6 ns | 86,557.9 ns | 35.1 M/s | 35.1 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 33.8 ns ±6.6 | 13,559.2 ns | 79,836.4 ns | 103,867.1 ns | 29.6 M/s | 29.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 34.7 ns ±5.5 | 8,952.7 ns | 74,688.8 ns | 122,698.9 ns | 28.8 M/s | 28.8 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 34.7 ns ±5.5 | 7,605.3 ns | 73,330.5 ns | 290,517.2 ns | 28.8 M/s | 28.8 M msg/s |
| std | std · std · t0 · none | 34.8 ns ±4.1 | 7,699.7 ns | 63,651.4 ns | 75,755 ns | 28.7 M/s | 28.7 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 62.9 ns ±6.4 | 12,153.3 ns | 118,043 ns | 172,901.4 ns | 15.9 M/s | 15.9 M msg/s |

#### chan/mpsc4_b100

| Implementacja | Metadane | Śr. czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 114.8 ns ±22.2 | 44,753.4 ns | 352,201 ns | 538,603.3 ns | 8.7 M/s | 8.7 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 167.9 ns ±33.5 | 112,454.3 ns | 1.4 ms | 1.5 ms | 6 M/s | 6 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 218.5 ns ±77.7 | 67,200 ns | 257,978 ns | 307,117 ns | 4.6 M/s | 4.6 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 822 ns ±251 | 116,619.8 ns | 3.7 ms | 4.7 ms | 1.2 M/s | 1.2 M msg/s |
| std | std · std · t0 · none | 1,485.3 ns ±492.8 | 189,770.8 ns | 3.3 ms | 4 ms | 673.3 K/s | 673.3 K msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 3,705.8 ns ±544.9 | 163,837.8 ns | 1.9 ms | 4 ms | 269.8 K/s | 269.8 K msg/s |

#### chan/mpsc4_unbounded

| Implementacja | Metadane | Śr. czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 30 ns ±4.2 | 10,296.7 ns | 37,461 ns | 40,506.4 ns | 33.3 M/s | 33.3 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 33.8 ns ±4 | 19,021.5 ns | 87,934.9 ns | 117,495.3 ns | 29.6 M/s | 29.6 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 38.8 ns ±9.5 | 14,557.1 ns | 63,216.5 ns | 100,433.3 ns | 25.8 M/s | 25.8 M msg/s |
| std | std · std · t0 · none | 54.8 ns ±8.6 | 23,280.3 ns | 346,993.8 ns | 363,154.6 ns | 18.3 M/s | 18.3 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 64.2 ns ±6.7 | 24,979.1 ns | 243,651.3 ns | 373,550.8 ns | 15.6 M/s | 15.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 86.8 ns ±11.4 | 34,773.1 ns | 269,669.8 ns | 617,501 ns | 11.5 M/s | 11.5 M msg/s |

#### chan/mpsc8_b100

| Implementacja | Metadane | Śr. czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 149.6 ns ±77.3 | 84,282 ns | 885,421.8 ns | 997,320.3 ns | 6.7 M/s | 6.7 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 151.2 ns ±46.8 | 90,449.8 ns | 519,725.5 ns | 550,993.8 ns | 6.6 M/s | 6.6 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 489.9 ns ±126.3 | 76,108 ns | 433,606.3 ns | 441,706.5 ns | 2 M/s | 2 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 680.3 ns ±145.6 | 155,587.3 ns | 4.4 ms | 5.9 ms | 1.5 M/s | 1.5 M msg/s |
| std | std · std · t0 · none | 1,885.8 ns ±634.5 | 99,009.4 ns | 2.6 ms | 5.7 ms | 530.3 K/s | 530.1 K msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 2,954.9 ns ±592.6 | 108,990.5 ns | 544,942.5 ns | 1.1 ms | 338.4 K/s | 338.4 K msg/s |

#### chan/mpsc8_unbounded

| Implementacja | Metadane | Śr. czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 29 ns ±2.6 | 30,135.2 ns | 1.1 ms | 7.1 ms | 34.5 M/s | 34.5 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 39.4 ns ±7.8 | 21,920 ns | 85,144.9 ns | 246,075.8 ns | 25.4 M/s | 25.4 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 40 ns ±6.5 | 28,218 ns | 188,233.5 ns | 275,311.1 ns | 25 M/s | 25 M msg/s |
| std | std · std · t0 · none | 57.3 ns ±6.2 | 47,380.1 ns | 495,983.2 ns | 1.8 ms | 17.4 M/s | 17.4 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 69.8 ns ±8.8 | 92,776.5 ns | 256,361.3 ns | 309,426.4 ns | 14.3 M/s | 14.3 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 77.3 ns ±18.7 | 70,914.6 ns | 734,702.3 ns | 1.6 ms | 12.9 M/s | 12.9 M msg/s |

#### chan/multiplex4

| Implementacja | Metadane | Śr. czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 90.6 ns ±65.1 | 51,889.2 ns | 1.7 ms | 1.9 ms | 11 M/s | 11 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 118.1 ns ±96.9 | 37,029 ns | 809,827.1 ns | 853,375.9 ns | 8.5 M/s | 8.5 M msg/s |

#### chan/oneshot_rt

| Implementacja | Metadane | Śr. czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio | tokio 1.54 · bench-tokio · t1 · none | 292 ns ±19.1 | 538.5 ns | 27,779.3 ns | 54,794.5 ns | 3.4 M/s | 3.4 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 309.2 ns ±49 | 528.5 ns | 583.8 ns | 3,464 ns | 3.2 M/s | 3.2 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · none | 341.6 ns ±30.6 | 788 ns | 4,922.7 ns | 11,164.3 ns | 2.9 M/s | 2.9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t1 · none | 387.5 ns ±22.4 | 627.7 ns | 918.3 ns | 4,775.3 ns | 2.6 M/s | 2.6 M msg/s |
| flume | flume 0.12 · bench-chan · t1 · none | 547.3 ns ±36.9 | 1,207.5 ns | 3,226 ns | 8,756 ns | 1.8 M/s | 1.8 M msg/s |

#### chan/rt_mpmc4_b100

| Implementacja | Metadane | Śr. czas operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 41.8 ns ±1.6 | 282.2 ns | 702.2 ns | 956 ns | 23.9 M/s | 23.9 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 47.5 ns ±2.3 | 217.9 ns | 11,488 ns | 21,269.6 ns | 21.1 M/s | 21.1 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 102.3 ns ±5.1 | 592.4 ns | 2,867.8 ns | 3,857.3 ns | 9.8 M/s | 9.8 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none · tokio mpsc receiver is not cloneable | N/d | - | - | - | - | - |

#### chan/rt_mpsc4_b100

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 36.3 ns ±1.8 | 128.1 ns | 622.2 ns | 713.8 ns | 27.5 M/s | 27.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 41.6 ns ±1.5 | 228.3 ns | 328.5 ns | 483.8 ns | 24.1 M/s | 24.1 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 44.9 ns ±1.9 | 174.3 ns | 891.7 ns | 1,030 ns | 22.3 M/s | 22.3 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 99.9 ns ±5.5 | 454.5 ns | 2,424.5 ns | 4,743.9 ns | 10 M/s | 10 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 108.5 ns ±5.1 | 393.1 ns | 2,930.5 ns | 3,345 ns | 9.2 M/s | 9.2 M msg/s |

#### chan/rt_multiplex4

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 43.2 ns ±1.6 | 183.3 ns | 559.4 ns | 759.8 ns | 23.2 M/s | 23.2 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 61 ns ±1.2 | 244.2 ns | 569.2 ns | 2,170.3 ns | 16.4 M/s | 16.4 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 113.1 ns ±3.6 | 480.9 ns | 3,546.6 ns | 13,387.4 ns | 8.8 M/s | 8.8 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 118.5 ns ±4.8 | 716.4 ns | 3,437.6 ns | 11,858.4 ns | 8.4 M/s | 8.4 M msg/s |

#### chan/rt_oneshot

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 204.2 ns ±3.9 | 232.6 ns | 422.8 ns | 5,380.2 ns | 4.9 M/s | 4.9 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 279.3 ns ±9.8 | 570.8 ns | 819 ns | 4,355.5 ns | 3.6 M/s | 3.6 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 384.9 ns ±17.8 | 821.7 ns | 915 ns | 5,460.3 ns | 2.6 M/s | 2.6 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 807.5 ns ±65.5 | 1,292.5 ns | 6,727.5 ns | 11,802 ns | 1.2 M/s | 1.2 M msg/s |

#### chan/rt_select4_rr

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 74.3 ns ±3.4 | 227.9 ns | 2,915.4 ns | 7,965.6 ns | 13.5 M/s | 13.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 101.9 ns ±0.7 | 675.1 ns | 1,797 ns | 2,124 ns | 9.8 M/s | 9.8 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 114.6 ns ±4.9 | 502.3 ns | 9,455 ns | 12,123.9 ns | 8.7 M/s | 8.7 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 114.8 ns ±4 | 557.3 ns | 2,340.6 ns | 2,628.6 ns | 8.7 M/s | 8.7 M msg/s |

#### chan/rt_spsc_b100

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t1 · none | 29.2 ns ±1.2 | 85.3 ns | 97.3 ns | 472.9 ns | 34.3 M/s | 34.3 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan/rt · t1 · hio_exec | 42.6 ns ±2 | 157 ns | 421.6 ns | 4,722.5 ns | 23.5 M/s | 23.5 M msg/s |
| kanal | kanal 0.1 · bench-chan/rt-poll · t1 · none | 44.9 ns ±2.6 | 105 ns | 318 ns | 765.3 ns | 22.3 M/s | 22.3 M msg/s |
| async-channel | async-channel 2.5 · bench-chan/rt-poll · t1 · none | 106.5 ns ±10.2 | 320.6 ns | 1,835.5 ns | 2,762.2 ns | 9.4 M/s | 9.4 M msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · none | 108.2 ns ±6.2 | 264.5 ns | 1,795.4 ns | 1,864.5 ns | 9.2 M/s | 9.2 M msg/s |

#### chan/select4_bias

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 86.4 ns ±12.9 | 44,382.8 ns | 1.5 ms | 4 ms | 11.6 M/s | 11.6 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 548.7 ns ±232.7 | 120,046 ns | 1 ms | 1.6 ms | 1.8 M/s | 1.8 M msg/s |

#### chan/select4_rand

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 175.9 ns ±31.8 | 80,560.3 ns | 735,715.5 ns | 787,825 ns | 5.7 M/s | 5.7 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 940.9 ns ±681.3 | 98,926.8 ns | 10.9 ms | 17.4 ms | 1.1 M/s | 1.1 M msg/s |

#### chan/select4_rr

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 287.5 ns ±78.1 | 197,352.8 ns | 1.2 ms | 1.5 ms | 3.5 M/s | 3.5 M msg/s |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 338 ns ±151.1 | 69,131.3 ns | 1.7 ms | 2.4 ms | 3 M/s | 3 M msg/s |

#### chan/spsc_b100

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 16.1 ns ±5.1 | 4,073.1 ns | 47,136 ns | 52,288.2 ns | 62 M/s | 62 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 204 ns ±128.7 | 32,035.8 ns | 103,280.4 ns | 114,535.4 ns | 4.9 M/s | 4.9 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 1,336.9 ns ±431.8 | 144,719 ns | 1.6 ms | 3.7 ms | 748 K/s | 748 K msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 2,138.6 ns ±712.6 | 181,989 ns | 1.8 ms | 3.4 ms | 467.6 K/s | 467.6 K msg/s |
| std | std · std · t0 · none | 2,563.9 ns ±477.5 | 171,229 ns | 1.3 ms | 1.4 ms | 390 K/s | 390 K msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 2,937.4 ns ±974.5 | 171,910 ns | 1.1 ms | 1.7 ms | 340.4 K/s | 340.4 K msg/s |

#### chan/spsc_one

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 239 ns ±109.6 | 78,446 ns | 2.1 ms | 2.1 ms | 4.2 M/s | 4.2 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 1,006 ns ±349.1 | 217,736 ns | 7.4 ms | 8 ms | 994 K/s | 994 K msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 3,413.2 ns ±2,681.7 | 194,331 ns | 1.8 ms | 6.8 ms | 293 K/s | 293 K msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 47,713.8 ns ±33,704.8 | 148,566 ns | 927,077 ns | 933,800 ns | 21 K/s | 21 K msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 100,384.7 ns ±8,010.2 | 176,980 ns | 2 ms | 2.3 ms | 10 K/s | 10 K msg/s |
| std | std · std · t0 · none | 181,848.8 ns ±34,920.3 | 204,832 ns | 4.2 ms | 9.7 ms | 5.5 K/s | 5.5 K msg/s |

#### chan/spsc_unbounded

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 19.2 ns ±7.2 | 4,162.3 ns | 87,784.8 ns | 236,718.3 ns | 52 M/s | 52 M msg/s |
| kanal | kanal 0.1 · bench-chan · t0 · none | 28.7 ns ±3.6 | 6,540.8 ns | 132,192.8 ns | 509,770.9 ns | 34.8 M/s | 34.8 M msg/s |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 34 ns ±2.8 | 7,242.2 ns | 92,410.1 ns | 110,833.8 ns | 29.4 M/s | 29.4 M msg/s |
| std | std · std · t0 · none | 42.9 ns ±8.5 | 10,009 ns | 126,587 ns | 317,455.9 ns | 23.3 M/s | 23.3 M msg/s |
| crossbeam | crossbeam-channel 0.5 · bench-chan · t0 · none | 49.9 ns ±5.4 | 6,594.2 ns | 75,388 ns | 127,942.6 ns | 20 M/s | 20 M msg/s |
| flume | flume 0.12 · bench-chan · t0 · none | 60.6 ns ±9.7 | 9,957.4 ns | 159,759.3 ns | 252,027.6 ns | 16.5 M/s | 16.5 M msg/s |

#### chan/wg10k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-chan-inline | hio_chan 0.1 · bench-hiochan · t0 · none | 59,390.4 ns ±2,483.1 | 5.4 ns | 26.8 ns | 31.1 ns | 16.8 K/s | - |
| crossfire-inline | crossfire 3.1 · bench-chan · t0 · none | 61,997 ns ±3,484.6 | 5.5 ns | 7.9 ns | 14.1 ns | 16.1 K/s | - |
| hio-chan | hio_chan 0.1 · bench-hiochan · t0 · none | 125,268.7 ns ±7,112.5 | 11 ns | 21.5 ns | 60.9 ns | 8 K/s | - |
| crossfire | crossfire 3.1 · bench-chan · t0 · none | 133,502.8 ns ±2,145.5 | 13 ns | 15.2 ns | 15.2 ns | 7.5 K/s | - |

#### dns/cache_hit

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| tokio-table | tokio 1.54 · bench-dns · t1 · epoll | 20.6 ns ±0.5 | 24.3 ns | 25.2 ns | 70.6 ns | 48.5 M/s | - |
| hio | hio_dns 0.1 · bench-dns · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 71.6 ns ±4.7 | 68 ns | 125.2 ns | 515.3 ns | 14 M/s | - |

#### dns/codec_decode_reply_a4

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 177.4 ns ±7.1 | 163.7 ns | 267.2 ns | 3,054 ns | 5.6 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 1,096.3 ns ±61.5 | 922 ns | 1,102 ns | 2,875 ns | 912.2 K/s | - |

#### dns/codec_encode_query

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t0 · none | 51.8 ns ±0.9 | 51.6 ns | 54.7 ns | 96.2 ns | 19.3 M/s | - |
| hickory | hickory-proto 0.25 · bench-dns · t0 · none | 635.7 ns ±39 | 801.5 ns | 2,244 ns | 37,615 ns | 1.6 M/s | - |

#### dns/local_udp_query

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 389,088.8 ns ±36,878.9 | 190,284 ns | 2.1 ms | 8.4 ms | 2.6 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · epoll | 438,775.3 ns ±167,260.1 | 300,660 ns | 2.3 ms | 2.4 ms | 2.3 K/s | - |

#### dns/singleflight_64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_dns 0.1 · bench-dns · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 610,768.4 ns ±133,827.2 | 5,044.9 ns | 29,842.5 ns | 33,107.9 ns | 1.6 K/s | - |
| tokio-udp | tokio 1.54 · bench-dns · t1 · epoll | 2.8 ms ±704,747.2 | 28,317.4 ns | 214,623.7 ns | 239,302.5 ns | 0.4 K/s | - |

#### fs/direct_rand_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · direct · balanced / page 4096B / interrupt / sq 256 / blk 8 | 272,210.5 ns ±19,055.1 | 81,682 ns | 387,762 ns | 429,259 ns | 3.7 K/s | 15 MB/s |

#### fs/direct_rand_4k_qd16

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · direct · balanced / page 4096B / interrupt / sq 256 / blk 8 | 361,860.9 ns ±28,576.3 | 278,699 ns | 901,570 ns | 944,109 ns | 2.8 K/s | 181.1 MB/s |

#### fs/direct_rand_write_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · direct · balanced / page 4096B / interrupt / sq 256 / blk 8 | 1 ms ±234,240.5 | 754,475 ns | 7.4 ms | 8.5 ms | 1 K/s | 4 MB/s |

#### fs/open_close

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 1,856.2 ns ±43.2 | 4,288 ns | 26,639 ns | 114,864 ns | 538.7 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 2,960.8 ns ±131 | 4,929 ns | 22,812 ns | 29,023 ns | 337.7 K/s | - |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 3,669.2 ns ±135.4 | 5,972 ns | 33,672 ns | 38,301 ns | 272.5 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 162,751.3 ns ±32,728.9 | 193,631 ns | 2.1 ms | 3.3 ms | 6.1 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 600,727.4 ns ±130,434.7 | 197,638 ns | 6.7 ms | 15 ms | 1.7 K/s | - |

#### fs/rand_read_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| std | std · std · t0 · thread | 1,618 ns ±95.5 | 5,099 ns | 62,576 ns | 83,826 ns | 618.1 K/s | 2.5 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 2,459.6 ns ±192.6 | 6,982 ns | 59,281 ns | 83,335 ns | 406.6 K/s | 1.7 GB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 2,514.9 ns ±168.7 | 8,536 ns | 79,207 ns | 84,207 ns | 397.6 K/s | 1.6 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 579,894.2 ns ±79,175.7 | 1 ms | 4 ms | 4.9 ms | 1.7 K/s | 7.1 MB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 1.4 ms ±312,142.4 | 827,041 ns | 6.1 ms | 6.7 ms | 0.7 K/s | 2.9 MB/s |

#### fs/seq_read_1m

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| compio | compio 0.19 · bench-compio · t1 · io_uring | 23.6 ms ±432,196 | 23.6 ms | 27.6 ms | 27.6 ms | 0 K/s | 2.8 GB/s |
| std | std · std · t0 · thread | 23.7 ms ±1,195,567 | 23.7 ms | 30 ms | 30 ms | 0 K/s | 2.8 GB/s |
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 25.2 ms ±772,258 | 25.2 ms | 29.3 ms | 29.3 ms | 0 K/s | 2.7 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 42.7 ms ±5,563,022 | 42.7 ms | 69.9 ms | 69.9 ms | 0 K/s | 1.6 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 82.2 ms ±13,911,353 | 82.2 ms | 111 ms | 111 ms | 0 K/s | 816.5 MB/s |

#### fs/seq_write_1m

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 58.9 ms ±2,732,671 | 58.9 ms | 72.6 ms | 72.6 ms | 0 K/s | 1.1 GB/s |
| std | std · std · t0 · thread | 61.1 ms ±2,119,668 | 61.1 ms | 170.3 ms | 170.3 ms | 0 K/s | 1.1 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 69.4 ms ±7,346,204 | 69.4 ms | 132.4 ms | 132.4 ms | 0 K/s | 967.5 MB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 106.9 ms ±14,757,149 | 106.9 ms | 184.2 ms | 184.2 ms | 0 K/s | 628 MB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 241.1 ms ±50,071,449 | 241.1 ms | 349.9 ms | 349.9 ms | 0 K/s | 278.4 MB/s |

#### fs/writev_batch

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_fs 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 10,246.7 ns ±562.5 | 935,683 ns | 6.7 ms | 9.3 ms | 97.6 K/s | 1.6 GB/s |
| std | std · std · t0 · thread | 11,168.1 ns ±519.4 | 1 ms | 5.3 ms | 6.5 ms | 89.5 K/s | 1.5 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 20,569.5 ns ±4,477.1 | 1.2 ms | 14.5 ms | 16.6 ms | 48.6 K/s | 796.5 MB/s |

#### mock/chaos_echo_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 9,334.9 ns ±517.4 | 9,278 ns | 61,705 ns | 72,535 ns | 107.1 K/s | 438.8 MB/s |

#### mock/tcp_echo_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 8,086.8 ns ±667.8 | 6,543 ns | 29,455 ns | 125,625 ns | 123.7 K/s | 506.5 MB/s |

#### mock/wake_storm

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| mock | mock · t1 · none | 13.1 ns ±0.2 | 13.1 ns | 18.6 ns | 19 ns | 76.1 M/s | - |

#### net/tcp_conn_rate

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 105,606 ns ±4,884.9 | 110,546 ns | 1.7 ms | 9.3 ms | 9.5 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 109,187.4 ns ±7,794.2 | 109,184 ns | 613,062 ns | 1.3 ms | 9.2 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 134,446.6 ns ±19,112 | 127,367 ns | 277,357 ns | 308,905 ns | 7.4 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 144,238.2 ns ±32,955.5 | 157,493 ns | 6.4 ms | 9.7 ms | 6.9 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 832,905.1 ns ±238,370.8 | 642,337 ns | 13.5 ms | 15.9 ms | 1.2 K/s | - |
| std | std · std · t0 · thread | 878,710.9 ns ±147,153.7 | 554,583 ns | 4.3 ms | 6.5 ms | 1.1 K/s | - |

#### net/tcp_echo_64b

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 15,328.1 ns ±590.9 | 83,585 ns | 255,686 ns | 281,856 ns | 65.2 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 17,256.4 ns ±465 | 116,999 ns | 715,924 ns | 796,474 ns | 57.9 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 17,728.9 ns ±2,147.8 | 117,468 ns | 310,318 ns | 317,361 ns | 56.4 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 21,378.4 ns ±1,781.1 | 195,424 ns | 6.6 ms | 7.2 ms | 46.8 K/s | - |
| std | std · std · t0 · thread | 401,043.3 ns ±32,949.1 | 1.5 ms | 11 ms | 15.9 ms | 2.5 K/s | - |
| hio-throughput | hio_net 0.1 · bench · t1 · io_uring · throughput / page 4096B / interrupt / sq 512 / blk 8 | 681,701.3 ns ±180,806.2 | 532,452 ns | 6 ms | 6.9 ms | 1.5 K/s | - |
| hio-napi | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / napi / busy 50us / cap napi / sq 256 / blk 8 | 695,695.5 ns ±89,871.6 | 237,463 ns | 1.3 ms | 2 ms | 1.4 K/s | - |
| hio-lowmem | hio_net 0.1 · bench · t1 · io_uring · low_memory / page 4096B / interrupt / sq 128 / blk 4 | 832,056.1 ns ±112,427 | 458,104 ns | 2.1 ms | 3.8 ms | 1.2 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 912,378.1 ns ±126,615.3 | 455,630 ns | 6.6 ms | 7.2 ms | 1.1 K/s | - |
| hio-latency | hio_net 0.1 · bench · t1 · io_uring · latency / page 4096B / sq_poll 1000us / cap sqpoll / sq 256 / blk 8 | 1.2 ms ±494,806.2 | 120,134 ns | 4.5 ms | 6.2 ms | 0.8 K/s | - |

#### net/tcp_echo_mesh

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · io_uring | 472,202 ns ±59,236.1 | 2.8 ms | 17 ms | 17.6 ms | 2.1 K/s | - |
| std | std · std · t0 · thread · multi-core mesh row is implemented for hio only | Nie dotyczy | - | - | - | - | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll · multi-core mesh row is implemented for hio only | Nie dotyczy | - | - | - | - | - |
| smol | smol 2.0 · bench-smol · t1 · epoll · multi-core mesh row is implemented for hio only | Nie dotyczy | - | - | - | - | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · multi-core mesh row is implemented for hio only | Nie dotyczy | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · multi-core mesh row is implemented for hio only | Nie dotyczy | - | - | - | - | - |

#### net/tcp_echo_multi_64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 979,404.6 ns ±126,888.8 | 17,247.6 ns | 85,554.8 ns | 105,437.3 ns | 1 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 1.1 ms ±59,521.5 | 111,037.5 ns | 402,043 ns | 721,128.9 ns | 0.9 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 1.5 ms ±254,416.3 | 150,176.8 ns | 911,534.8 ns | 933,920.1 ns | 0.7 K/s | - |
| std | std · std · t0 · thread | 74.3 ms ±17,928,435 | 1.6 ms | 5.8 ms | 6.7 ms | 0 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scene not implemented for compio | Nie dotyczy | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scene not implemented for monoio | Nie dotyczy | - | - | - | - | - |

#### net/tcp_pipe_64k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 32.3 ms ±1,737,317 | 32.3 ms | 39.3 ms | 39.3 ms | 0 K/s | 2.1 GB/s |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 33.7 ms ±1,092,687 | 33.7 ms | 36.7 ms | 36.7 ms | 0 K/s | 2 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 35.9 ms ±3,371,721 | 35.9 ms | 50.1 ms | 50.1 ms | 0 K/s | 1.9 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 43.7 ms ±3,117,119 | 43.7 ms | 58.1 ms | 58.1 ms | 0 K/s | 1.5 GB/s |
| std | std · std · t0 · thread | 65.1 ms ±4,924,953 | 65.1 ms | 131.9 ms | 131.9 ms | 0 K/s | 1 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 65.4 ms ±11,298,616 | 65.4 ms | 113.9 ms | 113.9 ms | 0 K/s | 1 GB/s |

#### net/tcp_proxy_4k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 37,745.8 ns ±4,531.2 | 230,539 ns | 8.4 ms | 11.7 ms | 26.5 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 44,287.2 ns ±2,451.7 | 356,614 ns | 5.3 ms | 6.8 ms | 22.6 K/s | - |
| std | std · std · t0 · thread | 875,406.4 ns ±90,043 | 2 ms | 25.9 ms | 38.5 ms | 1.1 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 1.3 ms ±278,164.8 | 851,107 ns | 2.4 ms | 2.7 ms | 0.8 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scene not implemented for compio | Nie dotyczy | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scene not implemented for monoio | Nie dotyczy | - | - | - | - | - |

#### net/udp_batch_64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| smol | smol 2.0 · bench-smol · t1 · epoll | 682,290.4 ns ±42,009.4 | 14,181.3 ns | 251,001.6 ns | 297,497.9 ns | 1.5 K/s | 93.8 K msg/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 698,504.8 ns ±54,988.4 | 10,562.8 ns | 108,159.6 ns | 157,528.8 ns | 1.4 K/s | 91.6 K msg/s |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 1.4 ms ±334,284.5 | 15,013.4 ns | 145,869.4 ns | 183,637.5 ns | 0.7 K/s | 44.2 K msg/s |
| std | std · std · t0 · thread | 1.9 ms ±688,875.8 | 35,768.7 ns | 538,471.6 ns | 564,816.5 ns | 0.5 K/s | 33.6 K msg/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring · scene not implemented for compio | Nie dotyczy | - | - | - | - | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring · scene not implemented for monoio | Nie dotyczy | - | - | - | - | - |

#### net/udp_managed_64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-managed | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 986,162.6 ns ±117,089.8 | 13,203.7 ns | 78,757.7 ns | 90,086.5 ns | 1 K/s | 32.4 K msg/s |
| hio-classic | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 1.2 ms ±215,016.5 | 15,328.6 ns | 214,024.6 ns | 234,601.3 ns | 0.8 K/s | 26 K msg/s |

#### net/udp_pingpong

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 13,762.9 ns ±546.7 | 27,881 ns | 128,239 ns | 253,792 ns | 72.7 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 15,069.4 ns ±1,553.2 | 45,034 ns | 301,321 ns | 2.1 ms | 66.4 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 16,992.5 ns ±2,074.8 | 53,941 ns | 968,565 ns | 18.9 ms | 58.8 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 20,412.5 ns ±1,632 | 58,841 ns | 29.2 ms | 76.3 ms | 49 K/s | - |
| std | std · std · t0 · thread | 356,378 ns ±31,364.8 | 630,054 ns | 2.1 ms | 2.9 ms | 2.8 K/s | - |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 527,851.8 ns ±106,646.5 | 175,728 ns | 2.7 ms | 4.1 ms | 1.9 K/s | - |

#### net/uds_echo_64k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 18.3 ms ±480,585 | 18.3 ms | 23.2 ms | 23.2 ms | 0.1 K/s | 3.7 GB/s |
| hio | hio_net 0.1 · bench · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 20.4 ms ±2,348,504 | 20.4 ms | 24.1 ms | 24.1 ms | 0 K/s | 3.3 GB/s |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 20.7 ms ±1,876,916 | 20.7 ms | 25.9 ms | 25.9 ms | 0 K/s | 3.2 GB/s |
| smol | smol 2.0 · bench-smol · t1 · epoll | 24.9 ms ±1,998,774 | 24.9 ms | 50 ms | 50 ms | 0 K/s | 2.7 GB/s |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 43.1 ms ±16,475,348 | 43.1 ms | 152.2 ms | 152.2 ms | 0 K/s | 1.6 GB/s |
| std | std · std · t0 · thread | 200.8 ms ±40,000,048 | 200.8 ms | 473.4 ms | 473.4 ms | 0 K/s | 334.2 MB/s |

#### queue/mpmc_round_b1024

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 12 ns ±0.4 | 12 ns | 16.8 ns | 201.6 ns | 83 M/s | 83 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 12.6 ns ±1.1 | 11.4 ns | 142.9 ns | 164.5 ns | 79.1 M/s | 79.1 M msg/s |

#### queue/mpmc_seg_round

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 29.9 ns ±1.1 | 30.1 ns | 30.9 ns | 32.1 ns | 33.4 M/s | 33.4 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 35.5 ns ±2 | 32.8 ns | 57.7 ns | 58 ns | 28.2 M/s | 28.2 M msg/s |

#### queue/mpmc_seg_xthread4

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-mpmc-seg | hio_queue 0.1 · default · t0 · none | 2.3 ms ±264,503 | 2.3 ms | 5 ms | 5 ms | 0.4 K/s | 28.6 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 2.7 ms ±345,844 | 2.7 ms | 12 ms | 12 ms | 0.4 K/s | 24.2 M msg/s |

#### queue/mpmc_xthread4_b1024

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 3.4 ms ±1,062,519 | 3.4 ms | 6.5 ms | 6.5 ms | 0.3 K/s | 19.1 M msg/s |
| hio-mpmc | hio_queue 0.1 · default · t0 · none | 5.2 ms ±1,397,953 | 5.2 ms | 13.2 ms | 13.2 ms | 0.2 K/s | 12.6 M msg/s |

#### queue/one_round

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-one | hio_queue 0.1 · default · t0 · none | 2.5 ns ±0.1 | 2.5 ns | 3.7 ns | 4.1 ns | 392.6 M/s | 392.6 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 11.8 ns ±0.3 | 11.5 ns | 12.1 ns | 15.3 ns | 84.4 M/s | 84.4 M msg/s |

#### queue/spsc_round_b1024

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-spsc | hio_queue 0.1 · default · t0 · none | 6.1 ns ±0.3 | 5.8 ns | 6.7 ns | 7.2 ns | 164.1 M/s | 164.1 M msg/s |
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 6.6 ns ±0.4 | 5.7 ns | 6.5 ns | 7 ns | 151.4 M/s | 151.4 M msg/s |
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 12.4 ns ±0.6 | 11.5 ns | 12.5 ns | 16.2 ns | 80.6 M/s | 80.6 M msg/s |

#### queue/spsc_seg_round

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 4.7 ns ±0.2 | 5.1 ns | 6.2 ns | 6.6 ns | 213.7 M/s | 213.7 M msg/s |
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 34.1 ns ±1.2 | 35.4 ns | 36.4 ns | 40.1 ns | 29.3 M/s | 29.3 M msg/s |

#### queue/spsc_seg_xthread

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam-seg | crossbeam-queue 0.3 · bench-queue · t0 · none | 3.4 ms ±1,683,276 | 3.4 ms | 10.7 ms | 10.7 ms | 0.3 K/s | 19.2 M msg/s |
| hio-spsc-seg | hio_queue 0.1 · default · t0 · none | 6 ms ±3,545,323 | 6 ms | 25.8 ms | 25.8 ms | 0.2 K/s | 10.9 M msg/s |

#### queue/spsc_xthread_b1024

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| crossbeam | crossbeam-queue 0.3 · bench-queue · t0 · none | 2.1 ms ±846,566 | 2.1 ms | 5.4 ms | 5.4 ms | 0.5 K/s | 31.9 M msg/s |
| hio-spsc | hio_queue 0.1 · default · t0 · none | 2.4 ms ±1,163,927 | 2.4 ms | 14.3 ms | 14.3 ms | 0.4 K/s | 26.9 M msg/s |
| rtrb | rtrb 0.4 · bench-rtrb · t0 · none | 2.7 ms ±1,204,954 | 2.7 ms | 11.5 ms | 11.5 ms | 0.4 K/s | 24.3 M msg/s |

#### req/http_body_64k

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 405,205.6 ns ±53,513.5 | 1.9 ms | 4.3 ms | 4.7 ms | 2.5 K/s | 161.7 MB/s |
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 521,990.8 ns ±103,892.6 | 2.1 ms | 24.4 ms | 37.7 ms | 1.9 K/s | 125.6 MB/s |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 775,264.8 ns ±106,943.6 | 1.8 ms | 6.2 ms | 11.4 ms | 1.3 K/s | 84.5 MB/s |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 858,020.5 ns ±195,476.8 | 1.6 ms | 13.8 ms | 27.3 ms | 1.2 K/s | 76.4 MB/s |

#### req/http_concurrent_16

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 41,854.5 ns ±4,360.5 | 325,222.1 ns | 942,066.1 ns | 1 ms | 23.9 K/s | - |
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 43,722.8 ns ±12,147.2 | 338,749.8 ns | 1.7 ms | 3.2 ms | 22.9 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 47,467.8 ns ±10,050.2 | 477,688.6 ns | 2.4 ms | 3.7 ms | 21.1 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 92,075.2 ns ±25,145.9 | 381,872.6 ns | 1.2 ms | 2.5 ms | 10.9 K/s | - |

#### req/http_keepalive

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 602,279.6 ns ±52,368 | 1.5 ms | 4.4 ms | 4.5 ms | 1.7 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 642,640.6 ns ±85,950.1 | 1.8 ms | 12.7 ms | 59.5 ms | 1.6 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 815,299.5 ns ±184,266.3 | 1.6 ms | 4 ms | 13.8 ms | 1.2 K/s | - |
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 950,411.2 ns ±97,358 | 2.4 ms | 51.3 ms | 65.2 ms | 1.1 K/s | - |

#### req/https_keepalive

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hyper-ct | hyper 1.13 · bench-hyper · t1 · epoll | 361,972.4 ns ±63,957.4 | 2.6 ms | 4.7 ms | 5.3 ms | 2.8 K/s | - |
| hio-req | hio_req 0.1 · bench-req · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 474,200.8 ns ±91,117.2 | 3.5 ms | 19.9 ms | 20.6 ms | 2.1 K/s | - |
| hyper-mt | hyper 1.13 · bench-hyper · t4 · epoll | 742,705.2 ns ±147,614.5 | 4.3 ms | 18.4 ms | 21.8 ms | 1.3 K/s | - |
| reqwest | reqwest 0.13 · bench-req · t0 · thread | 851,365.2 ns ±96,842.9 | 3.2 ms | 13 ms | 13.1 ms | 1.2 K/s | - |

#### signal/recv_one

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio_signal 0.1 · bench-signal · t1 · io_uring | 2,117.9 ns ±50.4 | 2,965 ns | 13,686 ns | 17,582 ns | 472.2 K/s | - |
| tokio | tokio 1.54 · bench-signal · t1 · epoll | 5,449.9 ns ±157.6 | 5,611 ns | 18,484 ns | 31,890 ns | 183.5 K/s | - |

#### slab/dense_insert_remove

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 3.5 ns ±0.1 | 3.2 ns | 4.9 ns | 22.2 ns | 288.9 M/s | - |
| hio-dense | hio_slab 0.1 · default · t0 · none | 5.4 ns ±0.3 | 4.8 ns | 5.4 ns | 7.4 ns | 185 M/s | - |

#### slab/dense_lookup_hot

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio-dense | hio_slab 0.1 · default · t0 · none | 1.5 ns ±0.1 | 1.4 ns | 1.8 ns | 2.2 ns | 650.9 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 1.8 ns ±0.1 | 1.4 ns | 2.4 ns | 2.7 ns | 541.2 M/s | - |

#### slab/gen_insert_remove

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 3.5 ns ±0.2 | 3.2 ns | 3.5 ns | 4.5 ns | 285.6 M/s | - |
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 4 ns ±0.4 | 3.4 ns | 97.7 ns | 326.2 ns | 251.3 M/s | - |
| hio-gen | hio_slab 0.1 · default · t0 · none | 9.4 ns ±0.4 | 9.5 ns | 9.9 ns | 11 ns | 106.1 M/s | - |

#### slab/gen_lookup_hot

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 1.6 ns ±0.1 | 1.3 ns | 2 ns | 2.1 ns | 639.9 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 1.6 ns ±0.1 | 1.6 ns | 1.9 ns | 1.9 ns | 624.8 M/s | - |
| hio-gen | hio_slab 0.1 · default · t0 · none | 2.3 ns ±0.2 | 1.9 ns | 2.9 ns | 3.1 ns | 431.4 M/s | - |

#### slab/insert_remove

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slab | slab 0.4 · bench-slab · t0 · none | 3.7 ns ±0.2 | 3.8 ns | 3.9 ns | 4.4 ns | 271 M/s | - |
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 3.7 ns ±0.2 | 3.4 ns | 4.1 ns | 62 ns | 268 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 12.5 ns ±1.1 | 10.5 ns | 19.4 ns | 20.3 ns | 80.2 M/s | - |

#### slab/lookup_hot

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| slotmap | slotmap 1.1 · bench-slotmap · t0 · none | 1.6 ns ±0.1 | 1.3 ns | 1.5 ns | 306.7 ns | 642.7 M/s | - |
| slab | slab 0.4 · bench-slab · t0 · none | 1.6 ns ±0.1 | 1.9 ns | 2 ns | 2.2 ns | 614.4 M/s | - |
| hio-slab | hio_slab 0.1 · default · t0 · none | 3 ns ±0.2 | 3 ns | 4.7 ns | 26.1 ns | 335.7 M/s | - |

#### spawn/blocking_batch64

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 1.5 ms ±479,501.4 | 7,256.7 ns | 164,064.5 ns | 223,051.1 ns | 0.7 K/s | - |
| hio | hio 0.1 · default · t1 · io_uring | 1.6 ms ±480,057.9 | 4,369.9 ns | 296,585.4 ns | 636,565.9 ns | 0.6 K/s | - |

#### spawn/blocking_round

| Implementacja | Metadane | Czas pojedynczej operacji | P50 | P99 | P999 | Przepustowość | Wskaźnik wtórny |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · io_uring | 154,171.1 ns ±26,584.7 | 38,782 ns | 13 ms | 36 ms | 6.5 K/s | - |
| tokio | tokio 1.54 · bench-tokio · t1 · epoll | 547,463.8 ns ±28,625.9 | 399,193 ns | 1.7 ms | 9.1 ms | 1.8 K/s | - |

#### spawn/done

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 104.4 ns ±2.3 | 125.2 ns | 158.3 ns | 228.4 ns | 9.6 M/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 187.8 ns ±11.7 | 133.7 ns | 238.7 ns | 3,508 ns | 5.3 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 233.3 ns ±5 | 474.8 ns | 695.4 ns | 4,039.6 ns | 4.3 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 293.6 ns ±18.3 | 315.5 ns | 330.8 ns | 501 ns | 3.4 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 403.5 ns ±34.9 | 578 ns | 701.3 ns | 2,150.7 ns | 2.5 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 315,918.9 ns ±62,563 | 373,997 ns | 3.7 ms | 7.7 ms | 3.2 K/s | - |

#### spawn/many_batch

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 5,157.3 ns ±480.1 | 74.8 ns | 411.7 ns | 591.9 ns | 193.9 K/s | - |
| hio | hio 0.1 · default · t1 · hio_exec | 7,088.2 ns ±547 | 114.6 ns | 355.5 ns | 503.4 ns | 141.1 K/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 8,611.8 ns ±132.2 | 114.6 ns | 335.8 ns | 580 ns | 116.1 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 16,056.5 ns ±465.6 | 234.7 ns | 1,750.1 ns | 2,421.1 ns | 62.3 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 19,495.5 ns ±880.1 | 292.6 ns | 910.6 ns | 1,007 ns | 51.3 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 462,831.3 ns ±99,301.6 | 2,699.4 ns | 18,589.8 ns | 23,911 ns | 2.2 K/s | - |

#### spawn/remote_wake

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio-mesh | hio-mesh · t1 · none | 846,625 ns ±191,553.8 | 12,263 ns | 1 ms | 1.2 ms | 1.2 K/s | - |

#### spawn/yield_rt

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 33.7 ns ±1.8 | 37.1 ns | 104.2 ns | 138.9 ns | 29.6 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 42.6 ns ±1.7 | 54.3 ns | 63.5 ns | 183.3 ns | 23.5 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 69.2 ns ±2.4 | 116.3 ns | 126.2 ns | 381.4 ns | 14.5 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 162.6 ns ±5 | 123.1 ns | 176.1 ns | 24,195 ns | 6.1 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 477.8 ns ±13.3 | 961.7 ns | 2,154 ns | 6,258.3 ns | 2.1 M/s | - |

#### sync/gate_round

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 0.8 ns ±0.1 | 0.9 ns | 1.2 ns | 5.2 ns | 1,193.3 M/s | - |

#### sync/mpsc_pair

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 23.5 ns ±2 | 28.4 ns | 78.3 ns | 112.3 ns | 42.6 M/s | 42.6 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 101.1 ns ±3.8 | 245.4 ns | 258.5 ns | 1,504.7 ns | 9.9 M/s | 9.9 M msg/s |

#### sync/mutex_lock

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 8.6 ns ±0.8 | 10.6 ns | 16.7 ns | 46.7 ns | 116 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 47.6 ns ±1 | 103 ns | 767.6 ns | 878.3 ns | 21 M/s | - |

#### sync/notify_pingpong

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 92.8 ns ±3.1 | 135.7 ns | 151.2 ns | 420.8 ns | 10.8 M/s | 10.8 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 248.6 ns ±18.5 | 414.8 ns | 2,853.2 ns | 3,171.8 ns | 4 M/s | 4 M msg/s |

#### sync/oneshot_rt

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 37.1 ns ±1.8 | 39 ns | 86.4 ns | 244.9 ns | 26.9 M/s | 26.9 M msg/s |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 50.8 ns ±3.2 | 112.3 ns | 876.6 ns | 1,574.5 ns | 19.7 M/s | 19.7 M msg/s |

#### sync/rwlock_read

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 7.9 ns ±0.4 | 6.9 ns | 42.5 ns | 158.9 ns | 126.8 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 41.5 ns ±0.6 | 91.8 ns | 603.1 ns | 17,790.8 ns | 24.1 M/s | - |

#### sync/rwlock_write

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 7.6 ns ±0.2 | 8.6 ns | 12.1 ns | 42.3 ns | 131.7 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 45 ns ±2.3 | 93.2 ns | 230.9 ns | 816.3 ns | 22.2 M/s | - |

#### sync/sem_round

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio_sync 0.1 · bench-hiosync · t1 · hio_exec | 10.6 ns ±0.3 | 11.8 ns | 67.7 ns | 100.4 ns | 94.3 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 48.2 ns ±2.8 | 98.3 ns | 1,260.9 ns | 3,964.5 ns | 20.8 M/s | - |

#### timer/arm_cancel

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 39.2 ns ±1.2 | 43.2 ns | 52.4 ns | 156.1 ns | 25.5 M/s | - |
| compio | compio 0.19 · bench-compio · t1 · io_uring | 134.1 ns ±5.6 | 152.8 ns | 209.1 ns | 245.5 ns | 7.5 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 226.6 ns ±19.6 | 254.4 ns | 4,468.4 ns | 17,957.6 ns | 4.4 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 343.5 ns ±21.1 | 320.7 ns | 1,756.7 ns | 6,265 ns | 2.9 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 374.3 ns ±12.2 | 851.3 ns | 1,132 ns | 2,150.7 ns | 2.7 M/s | - |

#### timer/fire_batch

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| compio | compio 0.19 · bench-compio · t1 · io_uring | 219,744 ns ±25,389.7 | 2,619.6 ns | 17,356.9 ns | 23,071.1 ns | 4.6 K/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 341,303 ns ±65,935.9 | 4,441.4 ns | 78,490.7 ns | 109,344.6 ns | 2.9 K/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 1.5 ms ±126,218.1 | 20,218.4 ns | 131,619.2 ns | 337,366.5 ns | 0.7 K/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 1.9 ms ±149,589.2 | 24,169.5 ns | 164,001.1 ns | 194,851.4 ns | 0.5 K/s | - |

#### timer/fire_batch_virtual

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| hio | hio 0.1 · default · t1 · hio_exec | 97,096.8 ns ±3,447.1 | 99.5 ns | 150.8 ns | 156.7 ns | 10.3 K/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 516,933.1 ns ±24,706.2 | 463.6 ns | 827.5 ns | 909.8 ns | 1.9 K/s | - |

#### timer/timeout_ready

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| compio | compio 0.19 · bench-compio · t1 · io_uring | 7 ns ±0.5 | 7.5 ns | 7.6 ns | 14.1 ns | 142.6 M/s | - |
| hio | hio 0.1 · default · t1 · hio_exec | 15.9 ns ±0.6 | 17.8 ns | 19.1 ns | 77.1 ns | 62.9 M/s | - |
| smol | smol 2.0 · bench-smol · t1 · epoll | 54.8 ns ±2.5 | 94.3 ns | 96 ns | 425.5 ns | 18.2 M/s | - |
| tokio-ct | tokio 1.54 · bench-tokio · t1 · epoll | 55 ns ±2.1 | 117.6 ns | 3,662.6 ns | 13,034.3 ns | 18.2 M/s | - |
| monoio | monoio 0.2 · bench-monoio · t1 · io_uring | 73.8 ns ±1.2 | 55.9 ns | 56.6 ns | 147.4 ns | 13.6 M/s | - |
| tokio-mt | tokio 1.54 · bench-tokio · t4 · epoll | 95.4 ns ±2 | 128.4 ns | 597.5 ns | 1,856.1 ns | 10.5 M/s | - |

#### tls/echo_4k

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 514,060.5 ns ±72,168.4 | 194,772 ns | 889,487 ns | 1.5 ms | 1.9 K/s | - |
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 613,537.1 ns ±159,720.6 | 364,198 ns | 4.9 ms | 5.5 ms | 1.6 K/s | - |

#### tls/handshake_full

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 1.3 ms ±158,818.4 | 1.5 ms | 5.5 ms | 6.5 ms | 0.8 K/s | - |
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 1.5 ms ±177,798.4 | 2.2 ms | 13.1 ms | 17.3 ms | 0.7 K/s | - |

#### tls/handshake_resume

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 1.8 ms ±336,871.6 | 2.3 ms | 23.8 ms | 35.3 ms | 0.6 K/s | - |
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 2.1 ms ±124,528.4 | 2 ms | 7.8 ms | 9.7 ms | 0.5 K/s | - |

#### tls/pipe_64k

| Implementacja | Metadane | Czas pojedynczego wywołania | P50 | P99 | P999 | Przepustowość | Wskaźnik dodatkowy |
|---|---|---|---|---|---|---|---|
| tokio-rustls | tokio-rustls 0.26 · bench-tls · t1 · epoll | 22.6 ms ±1,790,975 | 22.6 ms | 27.6 ms | 27.6 ms | 0 K/s | 743.9 MB/s |
| hio | hio_tls 0.1 · bench-tls · t1 · io_uring · balanced / page 4096B / interrupt / sq 256 / blk 8 | 33.9 ms ±2,983,628 | 33.9 ms | 270.9 ms | 270.9 ms | 0 K/s | 494.5 MB/s |