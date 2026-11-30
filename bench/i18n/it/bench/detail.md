## Dettagli del benchmark delle prestazioni

![Confronto della durata del singolo task per host nello scenario spawn](https://x-0.kdns.fr/Y_CJ05SZE82SHpkVjdnyHYfFombBDx9UEDgiBtAgIKM)

### sea (linux/x86_64, 4 core)

Impronta `3057efb4e4a6cb86`

#### buf/alloc_free_1m

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| hio-pool | 3.1 ns ±0 | 325.2 M/s | 341,015.9 GB/s |
| bytes | 63.8 ns ±0.3 | 15.7 M/s | 16,441.8 GB/s |
| vec | 64.6 ns ±0.6 | 15.5 M/s | 16,235.5 GB/s |
| hio-local | 65.4 ns ±0.6 | 15.3 M/s | 16,024.4 GB/s |
| hio-aligned | 91.9 ns ±0.5 | 10.9 M/s | 11,410.2 GB/s |

#### buf/alloc_free_4k

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| hio-pool | 20.1 ns ±0.5 | 49.8 M/s | 204 GB/s |
| bytes | 84 ns ±1.6 | 11.9 M/s | 48.8 GB/s |
| vec | 84.3 ns ±1.1 | 11.9 M/s | 48.6 GB/s |
| hio-local | 93.5 ns ±2.6 | 10.7 M/s | 43.8 GB/s |
| hio-aligned | 127 ns ±2.6 | 7.9 M/s | 32.2 GB/s |

#### buf/alloc_free_64b

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| vec | 9.7 ns ±0 | 102.9 M/s | 6.6 GB/s |
| hio-local | 11.1 ns ±0.3 | 90.4 M/s | 5.8 GB/s |
| bytes | 11.3 ns ±0.1 | 88.7 M/s | 5.7 GB/s |
| hio-aligned | 16.5 ns ±0.4 | 60.7 M/s | 3.9 GB/s |
| hio-pool | 18.3 ns ±0.2 | 54.6 M/s | 3.5 GB/s |

#### buf/alloc_free_64k

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| hio-pool | 18.6 ns ±0.7 | 53.9 M/s | 3,530.3 GB/s |
| hio-local | 65.1 ns ±0.2 | 15.4 M/s | 1,007.4 GB/s |
| vec | 67.1 ns ±0.5 | 14.9 M/s | 976.3 GB/s |
| bytes | 67.8 ns ±0.6 | 14.8 M/s | 967 GB/s |
| hio-aligned | 94.1 ns ±2 | 10.6 M/s | 696.3 GB/s |

#### buf/clone_handle

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| hio-local | 4.5 ns ±0 | 221.2 M/s | 906.2 GB/s |
| bytes | 25.7 ns ±0 | 38.9 M/s | 159.5 GB/s |
| vec | 127.7 ns ±0.6 | 7.8 M/s | 32.1 GB/s |

#### buf/fill

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| vec | 38 ns ±0 | 26.3 M/s | 107.9 GB/s |
| hio-local | 38.5 ns ±0.3 | 26 M/s | 106.3 GB/s |
| bytes | 39.5 ns ±0 | 25.3 M/s | 103.7 GB/s |

#### buf/split_view

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| hio-local | 4.1 ns ±0 | 245.1 M/s | 752.9 GB/s |
| bytes | 27.5 ns ±0 | 36.3 M/s | 111.6 GB/s |

#### chan/async_spsc_b100

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| hio-chan | 31.4 ns ±0.3 | 31.9 M/s | 31.9 MB/s |
| crossfire | 33.8 ns ±0.5 | 29.6 M/s | 29.6 MB/s |
| kanal | 39.6 ns ±0.3 | 25.3 M/s | 25.3 MB/s |
| flume | 60.3 ns ±0.6 | 16.6 M/s | 16.6 MB/s |
| async-channel | 112.4 ns ±0.7 | 8.9 M/s | 8.9 MB/s |

#### chan/mpmc16_b100

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| hio-chan | 113.5 ns ±5.6 | 8.8 M/s | 8.8 MB/s |
| crossfire | 176.3 ns ±20.8 | 5.7 M/s | 5.7 MB/s |
| crossbeam | 263.6 ns ±30.5 | 3.8 M/s | 3.8 MB/s |
| kanal | 301.2 ns ±40.9 | 3.3 M/s | 3.3 MB/s |
| flume | 1,014.5 ns ±90.1 | 985.7 K/s | 1 MB/s |

#### chan/mpmc16_unbounded

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| kanal | 65.7 ns ±18.5 | 15.2 M/s | 15.2 MB/s |
| crossfire | 120.1 ns ±29.9 | 8.3 M/s | 8.3 MB/s |
| hio-chan | 121.6 ns ±16.7 | 8.2 M/s | 8.2 MB/s |
| crossbeam | 126.8 ns ±8.9 | 7.9 M/s | 7.9 MB/s |
| flume | 296.6 ns ±32.6 | 3.4 M/s | 3.4 MB/s |

#### chan/mpmc2_b100

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| hio-chan | 97.7 ns ±11.1 | 10.2 M/s | 10.2 MB/s |
| crossfire | 160.8 ns ±18.9 | 6.2 M/s | 6.2 MB/s |
| crossbeam | 246 ns ±25 | 4.1 M/s | 4.1 MB/s |
| flume | 493.3 ns ±23.3 | 2 M/s | 2 MB/s |
| kanal | 994.3 ns ±609.4 | 1 M/s | 1 MB/s |

#### chan/mpmc2_unbounded

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| kanal | 36.2 ns ±1.9 | 27.6 M/s | 27.6 MB/s |
| crossbeam | 60.9 ns ±7.8 | 16.4 M/s | 16.4 MB/s |
| hio-chan | 72 ns ±11.8 | 13.9 M/s | 13.9 MB/s |
| crossfire | 80.5 ns ±11.2 | 12.4 M/s | 12.4 MB/s |
| flume | 207 ns ±11.5 | 4.8 M/s | 4.8 MB/s |

#### chan/mpmc4_b100

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| hio-chan | 98.2 ns ±10.8 | 10.2 M/s | 10.2 MB/s |
| crossfire | 194.5 ns ±8.4 | 5.1 M/s | 5.1 MB/s |
| crossbeam | 250.6 ns ±37.5 | 4 M/s | 4 MB/s |
| kanal | 370.7 ns ±43.9 | 2.7 M/s | 2.7 MB/s |
| flume | 685.8 ns ±36.5 | 1.5 M/s | 1.5 MB/s |

#### chan/mpmc4_unbounded

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| kanal | 34.1 ns ±2.2 | 29.4 M/s | 29.4 MB/s |
| hio-chan | 104.6 ns ±14.7 | 9.6 M/s | 9.6 MB/s |
| crossfire | 111.1 ns ±18.2 | 9 M/s | 9 MB/s |
| crossbeam | 125.2 ns ±19.2 | 8 M/s | 8 MB/s |
| flume | 221.1 ns ±33.4 | 4.5 M/s | 4.5 MB/s |

#### chan/mpmc8_b100

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| hio-chan | 121.6 ns ±15.7 | 8.2 M/s | 8.2 MB/s |
| crossfire | 199.4 ns ±25.3 | 5 M/s | 5 MB/s |
| crossbeam | 270.3 ns ±38.5 | 3.7 M/s | 3.7 MB/s |
| kanal | 288.5 ns ±24.5 | 3.5 M/s | 3.5 MB/s |
| flume | 858.6 ns ±55.8 | 1.2 M/s | 1.2 MB/s |

#### chan/mpmc8_unbounded

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| kanal | 64 ns ±16.6 | 15.6 M/s | 15.6 MB/s |
| hio-chan | 105.6 ns ±12.6 | 9.5 M/s | 9.5 MB/s |
| crossfire | 111.5 ns ±11 | 9 M/s | 9 MB/s |
| crossbeam | 139.2 ns ±11.2 | 7.2 M/s | 7.2 MB/s |
| flume | 252.9 ns ±11.6 | 4 M/s | 4 MB/s |

#### chan/mpsc16_b100

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| crossfire | 213.9 ns ±14.2 | 4.7 M/s | 4.7 MB/s |
| crossbeam | 393.3 ns ±18.2 | 2.5 M/s | 2.5 MB/s |
| hio-chan | 843.8 ns ±305.5 | 1.2 M/s | 1.2 MB/s |
| kanal | 2,111.2 ns ±754 | 473.7 K/s | 0.5 MB/s |
| std | 3,778.4 ns ±480 | 264.7 K/s | 0.3 MB/s |
| flume | 5,895.9 ns ±475.9 | 169.6 K/s | 0.2 MB/s |

#### chan/mpsc16_unbounded

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| kanal | 36.7 ns ±1.8 | 27.2 M/s | 27.2 MB/s |
| crossbeam | 61.5 ns ±4.8 | 16.3 M/s | 16.3 MB/s |
| hio-chan | 70.1 ns ±6.3 | 14.3 M/s | 14.3 MB/s |
| crossfire | 72 ns ±8.6 | 13.9 M/s | 13.9 MB/s |
| flume | 134.6 ns ±4.1 | 7.4 M/s | 7.4 MB/s |
| std | 183.3 ns ±54.9 | 5.5 M/s | 5.5 MB/s |

#### chan/mpsc1_b100

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| crossfire | 92.9 ns ±26 | 10.8 M/s | 10.8 MB/s |
| hio-chan | 96.2 ns ±16.1 | 10.4 M/s | 10.4 MB/s |
| crossbeam | 164.7 ns ±69.8 | 6.1 M/s | 6.1 MB/s |
| std | 279.5 ns ±35.2 | 3.6 M/s | 3.6 MB/s |
| kanal | 492.6 ns ±260.8 | 2 M/s | 2 MB/s |
| flume | 493.4 ns ±66.7 | 2 M/s | 2 MB/s |

#### chan/mpsc1_unbounded

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| kanal | 34.6 ns ±2.6 | 28.9 M/s | 28.9 MB/s |
| std | 48.9 ns ±2.4 | 20.5 M/s | 20.5 MB/s |
| hio-chan | 56.6 ns ±6.5 | 17.7 M/s | 17.7 MB/s |
| crossfire | 63.7 ns ±10.2 | 15.7 M/s | 15.7 MB/s |
| crossbeam | 76.5 ns ±12.4 | 13.1 M/s | 13.1 MB/s |
| flume | 148.5 ns ±13.5 | 6.7 M/s | 6.7 MB/s |

#### chan/mpsc2_b100

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| hio-chan | 102.4 ns ±11.5 | 9.8 M/s | 9.8 MB/s |
| crossfire | 169 ns ±36.2 | 5.9 M/s | 5.9 MB/s |
| crossbeam | 257.3 ns ±41.5 | 3.9 M/s | 3.9 MB/s |
| std | 293.4 ns ±17.4 | 3.4 M/s | 3.4 MB/s |
| flume | 516.1 ns ±72.1 | 1.9 M/s | 1.9 MB/s |
| kanal | 2,522.1 ns ±1,803.3 | 396.5 K/s | 0.4 MB/s |

#### chan/mpsc2_unbounded

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| kanal | 34.5 ns ±2.8 | 29 M/s | 29 MB/s |
| crossfire | 59.1 ns ±4.4 | 16.9 M/s | 16.9 MB/s |
| hio-chan | 60.3 ns ±19.5 | 16.6 M/s | 16.6 MB/s |
| std | 82.8 ns ±17.1 | 12.1 M/s | 12.1 MB/s |
| crossbeam | 114 ns ±20.6 | 8.8 M/s | 8.8 MB/s |
| flume | 146.9 ns ±18 | 6.8 M/s | 6.8 MB/s |

#### chan/mpsc4_b100

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| hio-chan | 165.6 ns ±30.5 | 6 M/s | 6 MB/s |
| crossfire | 174.1 ns ±20 | 5.7 M/s | 5.7 MB/s |
| crossbeam | 269.1 ns ±23.2 | 3.7 M/s | 3.7 MB/s |
| std | 543.7 ns ±120.1 | 1.8 M/s | 1.8 MB/s |
| flume | 974.3 ns ±178.6 | 1 M/s | 1 MB/s |
| kanal | 1,727.9 ns ±616.6 | 578.7 K/s | 0.6 MB/s |

#### chan/mpsc4_unbounded

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| kanal | 31.7 ns ±2 | 31.6 M/s | 31.6 MB/s |
| hio-chan | 49.9 ns ±7.8 | 20 M/s | 20 MB/s |
| crossfire | 65 ns ±11.8 | 15.4 M/s | 15.4 MB/s |
| crossbeam | 77.5 ns ±7.6 | 12.9 M/s | 12.9 MB/s |
| std | 113.4 ns ±11.7 | 8.8 M/s | 8.8 MB/s |
| flume | 147.7 ns ±10 | 6.8 M/s | 6.8 MB/s |

#### chan/mpsc8_b100

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| crossfire | 192.7 ns ±12.9 | 5.2 M/s | 5.2 MB/s |
| crossbeam | 351.6 ns ±15.2 | 2.8 M/s | 2.8 MB/s |
| hio-chan | 436.8 ns ±126.2 | 2.3 M/s | 2.3 MB/s |
| kanal | 1,304.2 ns ±88.8 | 766.8 K/s | 0.8 MB/s |
| std | 1,390.1 ns ±123.2 | 719.4 K/s | 0.7 MB/s |
| flume | 3,500.1 ns ±1,029.9 | 285.7 K/s | 0.3 MB/s |

#### chan/mpsc8_unbounded

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| kanal | 36.9 ns ±3.3 | 27.1 M/s | 27.1 MB/s |
| hio-chan | 50.7 ns ±6.9 | 19.7 M/s | 19.7 MB/s |
| crossbeam | 63.3 ns ±8.4 | 15.8 M/s | 15.8 MB/s |
| crossfire | 66.1 ns ±5.6 | 15.1 M/s | 15.1 MB/s |
| flume | 148 ns ±8 | 6.8 M/s | 6.8 MB/s |
| std | 151.2 ns ±21.9 | 6.6 M/s | 6.6 MB/s |

#### chan/multiplex4

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| hio-chan | 56.8 ns ±5.4 | 17.6 M/s | 17.6 MB/s |
| crossfire | 80.9 ns ±13.2 | 12.4 M/s | 12.4 MB/s |

#### chan/oneshot_rt

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| crossfire | 23.9 ns ±0.1 | 41.8 M/s | 41.8 MB/s |
| hio-chan | 27.9 ns ±0.2 | 35.8 M/s | 35.8 MB/s |
| tokio | 71.5 ns ±1.5 | 14 M/s | 14 MB/s |
| kanal | 114.5 ns ±0.7 | 8.7 M/s | 8.7 MB/s |
| flume | 242.4 ns ±1.8 | 4.1 M/s | 4.1 MB/s |

#### chan/select4_bias

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| hio-chan | 71.9 ns ±6.2 | 13.9 M/s | 13.9 MB/s |
| crossfire | 102.9 ns ±17.3 | 9.7 M/s | 9.7 MB/s |

#### chan/select4_rand

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| hio-chan | 82.5 ns ±4.4 | 12.1 M/s | 12.1 MB/s |
| crossfire | 115 ns ±7.4 | 8.7 M/s | 8.7 MB/s |

#### chan/select4_rr

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| hio-chan | 78.1 ns ±7 | 12.8 M/s | 12.8 MB/s |
| crossfire | 97.8 ns ±8.2 | 10.2 M/s | 10.2 MB/s |

#### chan/spsc_b100

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| hio-chan | 22.4 ns ±4.3 | 44.7 M/s | 44.7 MB/s |
| crossfire | 67.5 ns ±16.6 | 14.8 M/s | 14.8 MB/s |
| crossbeam | 71.6 ns ±19.4 | 14 M/s | 14 MB/s |
| std | 270.4 ns ±64.3 | 3.7 M/s | 3.7 MB/s |
| flume | 335.5 ns ±33 | 3 M/s | 3 MB/s |
| kanal | 1,688.4 ns ±808 | 592.3 K/s | 0.6 MB/s |

#### chan/spsc_one

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| crossbeam | 480 ns ±70.2 | 2.1 M/s | 2.1 MB/s |
| hio-chan | 496.3 ns ±48.1 | 2 M/s | 2 MB/s |
| kanal | 621.9 ns ±70.8 | 1.6 M/s | 1.6 MB/s |
| crossfire | 637.7 ns ±293.8 | 1.6 M/s | 1.6 MB/s |
| flume | 11,589.1 ns ±1,083.2 | 86.3 K/s | 0.1 MB/s |
| std | 33,164.5 ns ±2,087.4 | 30.2 K/s | 0 MB/s |

#### chan/spsc_unbounded

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| hio-chan | 7 ns ±1.4 | 142.4 M/s | 142.4 MB/s |
| kanal | 32.8 ns ±2.7 | 30.5 M/s | 30.5 MB/s |
| crossfire | 49.2 ns ±6.3 | 20.3 M/s | 20.3 MB/s |
| std | 73.9 ns ±8.6 | 13.5 M/s | 13.5 MB/s |
| crossbeam | 82.1 ns ±3.5 | 12.2 M/s | 12.2 MB/s |
| flume | 195.4 ns ±34 | 5.1 M/s | 5.1 MB/s |

#### chan/wg10k

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| hio-chan-inline | 93,752.5 ns ±212 | 10.7 K/s | - |
| crossfire-inline | 132,481.9 ns ±222.8 | 7.5 K/s | - |
| hio-chan | 187,973.3 ns ±334.6 | 5.3 K/s | - |
| crossfire | 239,089.6 ns ±916.7 | 4.2 K/s | - |

#### fs/direct_rand_4k

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| hio | 721,048.4 ns ±11,662.5 | 1.4 K/s | 5.7 MB/s |

#### fs/open_close

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| std | 2,505.2 ns ±39.3 | 399.2 K/s | - |
| hio | 3,847.1 ns ±36 | 259.9 K/s | - |
| compio | 3,893.2 ns ±376.5 | 256.9 K/s | - |
| tokio | 46,811.3 ns ±3,980.9 | 21.4 K/s | - |

#### fs/rand_read_4k

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| std | 2,047.8 ns ±40.5 | 488.3 K/s | 2 GB/s |
| compio | 2,216.2 ns ±32.3 | 451.2 K/s | 1.8 GB/s |
| hio | 2,306.7 ns ±72 | 433.5 K/s | 1.8 GB/s |
| tokio | 86,326.9 ns ±8,739.1 | 11.6 K/s | 47.4 MB/s |

#### fs/seq_read_1m

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| std | 10.7 ms ±358,510 | 0.1 K/s | 6.3 GB/s |
| hio | 11.9 ms ±580,996 | 0.1 K/s | 5.6 GB/s |
| compio | 13.8 ms ±274,279 | 0.1 K/s | 4.9 GB/s |
| tokio | 39.4 ms ±2,119,975 | 0 K/s | 1.7 GB/s |

#### fs/seq_write_1m

| Implementazione | Durata per operaz. | Throughput | Banda |
|---|---|---|---|
| std | 35.6 ms ±590,266 | 0 K/s | 1.9 GB/s |
| hio | 49.7 ms ±4,109,358 | 0 K/s | 1.4 GB/s |
| compio | 71 ms ±3,436,150 | 0 K/s | 944.9 MB/s |
| tokio | 72.1 ms ±4,308,252 | 0 K/s | 930.6 MB/s |

#### fs/writev_batch

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 8,265.9 ns ±880.6 | 121 K/s | 2 GB/s |
| hio | 41,372.4 ns ±2,301.5 | 24.2 K/s | 396 MB/s |

#### mock/chaos_echo_4k

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| mock | 5,813.4 ns ±153.8 | 172 K/s | 704.6 MB/s |

#### mock/tcp_echo_4k

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| mock | 4,939.6 ns ±75.1 | 202.4 K/s | 829.2 MB/s |

#### mock/wake_storm

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| mock | 19.1 ns ±0.1 | 52.4 M/s | - |

#### net/tcp_conn_rate

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| compio | 78,222.2 ns ±3,677.7 | 12.8 K/s | - |
| hio | 88,894.3 ns ±3,555 | 11.2 K/s | - |
| monoio | 89,854.3 ns ±6,184.1 | 11.1 K/s | - |
| tokio | 90,683.5 ns ±1,915 | 11 K/s | - |
| std | 120,813.6 ns ±9,059.3 | 8.3 K/s | - |

#### net/tcp_echo_64b

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| monoio | 13,815.6 ns ±278.4 | 72.4 K/s | - |
| compio | 15,396.6 ns ±828.3 | 64.9 K/s | - |
| hio | 15,555.5 ns ±306 | 64.3 K/s | - |
| tokio | 17,345.6 ns ±173.3 | 57.7 K/s | - |
| std | 57,104.9 ns ±6,832 | 17.5 K/s | - |

#### net/tcp_pipe_64k

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 26.3 ms ±1,077,999 | 0 K/s | 2.6 GB/s |
| compio | 29.4 ms ±1,021,383 | 0 K/s | 2.3 GB/s |
| monoio | 30.5 ms ±816,184 | 0 K/s | 2.2 GB/s |
| tokio | 34.9 ms ±2,252,817 | 0 K/s | 1.9 GB/s |
| std | 41.6 ms ±6,345,494 | 0 K/s | 1.6 GB/s |

#### net/udp_pingpong

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 11,746.1 ns ±21.2 | 85.1 K/s | - |
| compio | 12,718.6 ns ±152.1 | 78.6 K/s | - |
| tokio | 16,370.9 ns ±1,003 | 61.1 K/s | - |
| std | 52,277.9 ns ±6,140.3 | 19.1 K/s | - |

#### net/uds_echo_64k

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 12.6 ms ±302,999 | 0.1 K/s | 5.3 GB/s |
| tokio | 16.8 ms ±618,444 | 0.1 K/s | 4 GB/s |
| std | 34.4 ms ±5,587,777 | 0 K/s | 1.9 GB/s |

#### slab/insert_remove

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| slab | 3.1 ns ±0 | 326 M/s | - |
| hio-ready | 3.9 ns ±0 | 257.2 M/s | - |

#### slab/lookup_hot

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| slab | 1.4 ns ±0 | 735.6 M/s | - |
| hio-ready | 1.9 ns ±0 | 523.2 M/s | - |

#### slab/ready_mark

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-ready | 3.1 ns ±0 | 326.4 M/s | - |

#### spawn/done

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 76.3 ns ±1.8 | 13.1 M/s | - |
| tokio-mt | 232.3 ns ±1.1 | 4.3 M/s | - |
| tokio-ct | 293.7 ns ±16 | 3.4 M/s | - |
| smol | 577.7 ns ±4.9 | 1.7 M/s | - |
| monoio | 695.1 ns ±4.1 | 1.4 M/s | - |
| compio | 794.6 ns ±5.9 | 1.3 M/s | - |

#### spawn/yield_rt

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 16.5 ns ±0.1 | 60.7 M/s | - |
| tokio-mt | 60.8 ns ±0.4 | 16.5 M/s | - |
| smol | 105.3 ns ±0.7 | 9.5 M/s | - |
| compio | 686.2 ns ±24.1 | 1.5 M/s | - |
| tokio-ct | 1,237.2 ns ±6.2 | 808.3 K/s | - |

#### sync/gate_round

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 0.4 ns ±0 | 2,544 M/s | - |

#### sync/mpsc_pair

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 16.7 ns ±0.1 | 59.8 M/s | 173,196.5 GB/s |
| tokio-ct | 106 ns ±0.4 | 9.4 M/s | 2,250.8 GB/s |

#### sync/mutex_lock

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 6.1 ns ±0.2 | 163.4 M/s | - |
| tokio-ct | 55.4 ns ±0.1 | 18.1 M/s | - |

#### sync/notify_pingpong

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 69.3 ns ±0.3 | 14.4 M/s | 14.4 MB/s |
| tokio-ct | 299.1 ns ±1.6 | 3.3 M/s | 3.3 MB/s |

#### sync/oneshot_rt

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 12.1 ns ±0.3 | 82.8 M/s | 348,378.1 GB/s |
| tokio-ct | 70 ns ±0.4 | 14.3 M/s | 8,546.8 GB/s |

#### sync/sem_round

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 8.9 ns ±0.3 | 112.6 M/s | - |
| tokio-ct | 53.8 ns ±0.3 | 18.6 M/s | - |

#### timer/arm_cancel

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 26.4 ns ±0.1 | 37.9 M/s | - |
| compio | 86.7 ns ±0.3 | 11.5 M/s | - |
| smol | 168.7 ns ±6 | 5.9 M/s | - |
| tokio-mt | 321.6 ns ±41.1 | 3.1 M/s | - |
| tokio-ct | 1,014.5 ns ±18.1 | 985.7 K/s | - |

#### timer/fire_batch

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 190,593.7 ns ±1,036.3 | 5.2 K/s | - |
| tokio-ct | 632,108.3 ns ±7,316.8 | 1.6 K/s | - |

### winyx (windows/x86_64, 8 core)

Impronta `846d5d70673d8685`

#### buf/alloc_free_1m

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-pool | 2.8 ns ±0.1 | 354.8 M/s | 372,064.9 GB/s |
| vec | 11,086.3 ns ±274 | 90.2 K/s | 94.6 GB/s |
| hio-aligned | 11,171.4 ns ±205.4 | 89.5 K/s | 93.9 GB/s |
| hio-local | 11,183.3 ns ±120.5 | 89.4 K/s | 93.8 GB/s |
| bytes | 11,278.9 ns ±242.5 | 88.7 K/s | 93 GB/s |

#### buf/alloc_free_4k

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-pool | 13.1 ns ±0 | 76.5 M/s | 313.4 GB/s |
| hio-aligned | 51.7 ns ±0.3 | 19.3 M/s | 79.2 GB/s |
| vec | 51.8 ns ±1.1 | 19.3 M/s | 79.1 GB/s |
| hio-local | 52.4 ns ±0.5 | 19.1 M/s | 78.2 GB/s |
| bytes | 54 ns ±0.8 | 18.5 M/s | 75.9 GB/s |

#### buf/alloc_free_64b

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-pool | 13.3 ns ±0.1 | 75.4 M/s | 4.8 GB/s |
| vec | 47.3 ns ±2.9 | 21.1 M/s | 1.4 GB/s |
| bytes | 47.4 ns ±2 | 21.1 M/s | 1.4 GB/s |
| hio-aligned | 50.9 ns ±0.3 | 19.6 M/s | 1.3 GB/s |
| hio-local | 52.2 ns ±0.8 | 19.1 M/s | 1.2 GB/s |

#### buf/alloc_free_64k

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-pool | 14.8 ns ±0.2 | 67.7 M/s | 4,433.6 GB/s |
| hio-local | 168.4 ns ±0.8 | 5.9 M/s | 389.1 GB/s |
| vec | 169.5 ns ±1.7 | 5.9 M/s | 386.6 GB/s |
| bytes | 173.6 ns ±4.3 | 5.8 M/s | 377.5 GB/s |
| hio-aligned | 180 ns ±0.7 | 5.6 M/s | 364.2 GB/s |

#### buf/clone_handle

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-local | 3.7 ns ±0 | 273.1 M/s | 1,118.5 GB/s |
| bytes | 22.1 ns ±0 | 45.2 M/s | 185 GB/s |
| vec | 129.3 ns ±0.4 | 7.7 M/s | 31.7 GB/s |

#### buf/fill

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| vec | 49.3 ns ±0.3 | 20.3 M/s | 83.1 GB/s |
| hio-local | 74.7 ns ±0.6 | 13.4 M/s | 54.8 GB/s |
| bytes | 75.4 ns ±0.2 | 13.3 M/s | 54.3 GB/s |

#### buf/split_view

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-local | 3.3 ns ±0 | 300.1 M/s | 922 GB/s |
| bytes | 23.3 ns ±0.1 | 43 M/s | 131.9 GB/s |

#### chan/async_spsc_b100

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 16.7 ns ±0.3 | 60 M/s | 60 MB/s |
| crossfire | 29.5 ns ±0.3 | 33.9 M/s | 33.9 MB/s |
| kanal | 33.8 ns ±1.4 | 29.6 M/s | 29.6 MB/s |
| flume | 59.8 ns ±4.7 | 16.7 M/s | 16.7 MB/s |
| async-channel | 89.7 ns ±0.5 | 11.1 M/s | 11.1 MB/s |

#### chan/mpmc16_b100

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 24.9 ns ±0.7 | 40.2 M/s | 40.2 MB/s |
| crossfire | 26.3 ns ±0.6 | 38 M/s | 38 MB/s |
| crossbeam | 31.2 ns ±0.7 | 32.1 M/s | 32.1 MB/s |
| kanal | 131.4 ns ±13.6 | 7.6 M/s | 7.6 MB/s |
| flume | 370 ns ±10.9 | 2.7 M/s | 2.7 MB/s |

#### chan/mpmc16_unbounded

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossbeam | 26 ns ±0.2 | 38.5 M/s | 38.5 MB/s |
| hio-chan | 34 ns ±3.9 | 29.4 M/s | 29.4 MB/s |
| crossfire | 46 ns ±8.1 | 21.7 M/s | 21.7 MB/s |
| kanal | 85.7 ns ±3.6 | 11.7 M/s | 11.7 MB/s |
| flume | 235.4 ns ±14.1 | 4.2 M/s | 4.2 MB/s |

#### chan/mpmc2_b100

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 23.4 ns ±0.7 | 42.8 M/s | 42.8 MB/s |
| crossfire | 26.2 ns ±1.7 | 38.1 M/s | 38.1 MB/s |
| crossbeam | 28.6 ns ±1.7 | 34.9 M/s | 34.9 MB/s |
| kanal | 151.9 ns ±35 | 6.6 M/s | 6.6 MB/s |
| flume | 297.5 ns ±34.4 | 3.4 M/s | 3.4 MB/s |

#### chan/mpmc2_unbounded

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 24.4 ns ±0.6 | 41.1 M/s | 41.1 MB/s |
| crossbeam | 25.6 ns ±1.3 | 39 M/s | 39 MB/s |
| hio-chan | 26.9 ns ±0.4 | 37.2 M/s | 37.2 MB/s |
| kanal | 57.6 ns ±2.5 | 17.4 M/s | 17.4 MB/s |
| flume | 326.9 ns ±62.2 | 3.1 M/s | 3.1 MB/s |

#### chan/mpmc4_b100

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 24.1 ns ±1.3 | 41.6 M/s | 41.6 MB/s |
| crossfire | 25 ns ±0.9 | 40.1 M/s | 40.1 MB/s |
| crossbeam | 30.1 ns ±0.7 | 33.3 M/s | 33.3 MB/s |
| kanal | 194.5 ns ±14.8 | 5.1 M/s | 5.1 MB/s |
| flume | 309.7 ns ±2.2 | 3.2 M/s | 3.2 MB/s |

#### chan/mpmc4_unbounded

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossbeam | 25.7 ns ±0.4 | 38.9 M/s | 38.9 MB/s |
| crossfire | 26.5 ns ±0.3 | 37.7 M/s | 37.7 MB/s |
| hio-chan | 28.7 ns ±0.2 | 34.8 M/s | 34.8 MB/s |
| kanal | 35.9 ns ±5 | 27.8 M/s | 27.8 MB/s |
| flume | 241.2 ns ±17.9 | 4.1 M/s | 4.1 MB/s |

#### chan/mpmc8_b100

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 24.7 ns ±1.2 | 40.5 M/s | 40.5 MB/s |
| crossfire | 25.2 ns ±0.5 | 39.7 M/s | 39.7 MB/s |
| crossbeam | 29.8 ns ±0.4 | 33.6 M/s | 33.6 MB/s |
| kanal | 233.8 ns ±48.5 | 4.3 M/s | 4.3 MB/s |
| flume | 339.5 ns ±7.8 | 2.9 M/s | 2.9 MB/s |

#### chan/mpmc8_unbounded

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossbeam | 25.6 ns ±0.1 | 39 M/s | 39 MB/s |
| crossfire | 28.6 ns ±0.8 | 34.9 M/s | 34.9 MB/s |
| hio-chan | 29.8 ns ±0.2 | 33.5 M/s | 33.5 MB/s |
| kanal | 70.1 ns ±8.9 | 14.3 M/s | 14.3 MB/s |
| flume | 234.2 ns ±12.2 | 4.3 M/s | 4.3 MB/s |

#### chan/mpsc16_b100

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 27.4 ns ±1.2 | 36.6 M/s | 36.6 MB/s |
| crossfire | 38.9 ns ±1.2 | 25.7 M/s | 25.7 MB/s |
| crossbeam | 45.1 ns ±5.8 | 22.2 M/s | 22.2 MB/s |
| kanal | 228.4 ns ±42.1 | 4.4 M/s | 4.4 MB/s |
| std | 1,636.8 ns ±338 | 611 K/s | 0.6 MB/s |
| flume | 2,123.4 ns ±50.6 | 471 K/s | 0.5 MB/s |

#### chan/mpsc16_unbounded

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 23.7 ns ±0.1 | 42.3 M/s | 42.3 MB/s |
| crossbeam | 26.7 ns ±0.7 | 37.4 M/s | 37.4 MB/s |
| crossfire | 33.6 ns ±1.2 | 29.8 M/s | 29.8 MB/s |
| kanal | 59.1 ns ±8.8 | 16.9 M/s | 16.9 MB/s |
| std | 100.5 ns ±2.3 | 9.9 M/s | 9.9 MB/s |
| flume | 140.9 ns ±2.8 | 7.1 M/s | 7.1 MB/s |

#### chan/mpsc1_b100

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 18.3 ns ±1.3 | 54.8 M/s | 54.8 MB/s |
| hio-chan | 24.1 ns ±7 | 41.6 M/s | 41.6 MB/s |
| crossbeam | 26.9 ns ±2.8 | 37.1 M/s | 37.1 MB/s |
| std | 49.2 ns ±8.8 | 20.3 M/s | 20.3 MB/s |
| kanal | 141.6 ns ±22.2 | 7.1 M/s | 7.1 MB/s |
| flume | 164.4 ns ±42.4 | 6.1 M/s | 6.1 MB/s |

#### chan/mpsc1_unbounded

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 18.4 ns ±1.9 | 54.3 M/s | 54.3 MB/s |
| crossfire | 26.5 ns ±1.8 | 37.8 M/s | 37.8 MB/s |
| kanal | 26.5 ns ±0.4 | 37.7 M/s | 37.7 MB/s |
| crossbeam | 26.8 ns ±0.7 | 37.3 M/s | 37.3 MB/s |
| std | 27.3 ns ±1.8 | 36.6 M/s | 36.6 MB/s |
| flume | 71.8 ns ±9.4 | 13.9 M/s | 13.9 MB/s |

#### chan/mpsc2_b100

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 21 ns ±0.6 | 47.7 M/s | 47.7 MB/s |
| hio-chan | 22.2 ns ±1.3 | 45.1 M/s | 45.1 MB/s |
| std | 24.5 ns ±1.5 | 40.8 M/s | 40.8 MB/s |
| crossbeam | 25.2 ns ±1.1 | 39.7 M/s | 39.7 MB/s |
| kanal | 155.3 ns ±39.4 | 6.4 M/s | 6.4 MB/s |
| flume | 224.8 ns ±14.1 | 4.4 M/s | 4.4 MB/s |

#### chan/mpsc2_unbounded

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 21.3 ns ±0.5 | 47.1 M/s | 47.1 MB/s |
| crossbeam | 26.2 ns ±0.7 | 38.2 M/s | 38.2 MB/s |
| crossfire | 26.5 ns ±1.1 | 37.7 M/s | 37.7 MB/s |
| std | 34.5 ns ±1.9 | 29 M/s | 29 MB/s |
| kanal | 37.5 ns ±6.2 | 26.7 M/s | 26.7 MB/s |
| flume | 165.1 ns ±5.3 | 6.1 M/s | 6.1 MB/s |

#### chan/mpsc4_b100

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossbeam | 26.5 ns ±0.5 | 37.8 M/s | 37.8 MB/s |
| hio-chan | 27.4 ns ±2.2 | 36.5 M/s | 36.5 MB/s |
| crossfire | 29.4 ns ±0.4 | 34 M/s | 34 MB/s |
| std | 42.4 ns ±1.9 | 23.6 M/s | 23.6 MB/s |
| kanal | 177 ns ±37.2 | 5.6 M/s | 5.6 MB/s |
| flume | 398.5 ns ±10.1 | 2.5 M/s | 2.5 MB/s |

#### chan/mpsc4_unbounded

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 22.7 ns ±0.3 | 44.1 M/s | 44.1 MB/s |
| crossfire | 24.5 ns ±0.3 | 40.9 M/s | 40.9 MB/s |
| crossbeam | 28.1 ns ±2.1 | 35.6 M/s | 35.6 MB/s |
| kanal | 45 ns ±5.6 | 22.2 M/s | 22.2 MB/s |
| std | 82.7 ns ±1.7 | 12.1 M/s | 12.1 MB/s |
| flume | 161.6 ns ±3.1 | 6.2 M/s | 6.2 MB/s |

#### chan/mpsc8_b100

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 27 ns ±1.2 | 37 M/s | 37 MB/s |
| crossbeam | 33.6 ns ±2.3 | 29.8 M/s | 29.8 MB/s |
| crossfire | 41.4 ns ±0.8 | 24.1 M/s | 24.1 MB/s |
| std | 110.8 ns ±18.9 | 9 M/s | 9 MB/s |
| kanal | 166 ns ±39.6 | 6 M/s | 6 MB/s |
| flume | 873.2 ns ±105.2 | 1.1 M/s | 1.1 MB/s |

#### chan/mpsc8_unbounded

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 24 ns ±0.2 | 41.6 M/s | 41.6 MB/s |
| crossbeam | 27.4 ns ±1.2 | 36.4 M/s | 36.4 MB/s |
| crossfire | 29.1 ns ±0.6 | 34.4 M/s | 34.4 MB/s |
| kanal | 52 ns ±2.6 | 19.2 M/s | 19.2 MB/s |
| std | 94 ns ±8.3 | 10.6 M/s | 10.6 MB/s |
| flume | 145.3 ns ±2.7 | 6.9 M/s | 6.9 MB/s |

#### chan/multiplex4

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 15 ns ±1.9 | 66.6 M/s | 66.6 MB/s |
| crossfire | 17 ns ±0.1 | 58.7 M/s | 58.7 MB/s |

#### chan/oneshot_rt

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 63.9 ns ±0.8 | 15.6 M/s | 15.6 MB/s |
| hio-chan | 67.2 ns ±0.6 | 14.9 M/s | 14.9 MB/s |
| tokio | 110.2 ns ±5.1 | 9.1 M/s | 9.1 MB/s |
| kanal | 224.4 ns ±3.8 | 4.5 M/s | 4.5 MB/s |
| flume | 271.7 ns ±2.3 | 3.7 M/s | 3.7 MB/s |

#### chan/select4_bias

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 25.7 ns ±1.9 | 38.9 M/s | 38.9 MB/s |
| crossfire | 68 ns ±13.6 | 14.7 M/s | 14.7 MB/s |

#### chan/select4_rand

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 33.6 ns ±0.4 | 29.8 M/s | 29.8 MB/s |
| crossfire | 44.5 ns ±0.4 | 22.5 M/s | 22.5 MB/s |

#### chan/select4_rr

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 36.3 ns ±0.7 | 27.5 M/s | 27.5 MB/s |
| crossfire | 36.8 ns ±1.1 | 27.2 M/s | 27.2 MB/s |

#### chan/spsc_b100

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 7.9 ns ±1.2 | 126.4 M/s | 126.4 MB/s |
| crossfire | 22.4 ns ±4.9 | 44.7 M/s | 44.7 MB/s |
| crossbeam | 25.5 ns ±1.8 | 39.1 M/s | 39.1 MB/s |
| std | 37.4 ns ±12.9 | 26.8 M/s | 26.8 MB/s |
| kanal | 126.6 ns ±21.9 | 7.9 M/s | 7.9 MB/s |
| flume | 143.6 ns ±29.3 | 7 M/s | 7 MB/s |

#### chan/spsc_one

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 103.5 ns ±18.8 | 9.7 M/s | 9.7 MB/s |
| kanal | 121.9 ns ±25.6 | 8.2 M/s | 8.2 MB/s |
| crossbeam | 186.3 ns ±20.7 | 5.4 M/s | 5.4 MB/s |
| crossfire | 247.6 ns ±10.4 | 4 M/s | 4 MB/s |
| flume | 264.4 ns ±55.2 | 3.8 M/s | 3.8 MB/s |
| std | 447.7 ns ±59.5 | 2.2 M/s | 2.2 MB/s |

#### chan/spsc_unbounded

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 4.6 ns ±0.6 | 217.4 M/s | 217.4 MB/s |
| std | 25.7 ns ±1.2 | 38.9 M/s | 38.9 MB/s |
| crossbeam | 26.5 ns ±1.1 | 37.7 M/s | 37.7 MB/s |
| crossfire | 28.5 ns ±0.9 | 35 M/s | 35 MB/s |
| kanal | 38.9 ns ±11.5 | 25.7 M/s | 25.7 MB/s |
| flume | 73.4 ns ±7.1 | 13.6 M/s | 13.6 MB/s |

#### chan/wg10k

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan-inline | 75,682.2 ns ±211.3 | 13.2 K/s | - |
| crossfire-inline | 107,347.3 ns ±850.3 | 9.3 K/s | - |
| hio-chan | 152,275.6 ns ±1,396.2 | 6.6 K/s | - |
| crossfire | 198,386.2 ns ±12,966.7 | 5 K/s | - |

#### fs/direct_rand_4k

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 87,170 ns ±979.7 | 11.5 K/s | 47 MB/s |

#### fs/open_close

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 31,630.8 ns ±545.2 | 31.6 K/s | - |
| tokio | 129,745.8 ns ±2,786.1 | 7.7 K/s | - |
| hio | 130,236.1 ns ±1,605.3 | 7.7 K/s | - |
| compio | 135,362.2 ns ±1,702.6 | 7.4 K/s | - |

#### fs/rand_read_4k

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 5,030.7 ns ±276.5 | 198.8 K/s | 814.2 MB/s |
| compio | 9,388.5 ns ±642.8 | 106.5 K/s | 436.3 MB/s |
| hio | 10,931 ns ±478.4 | 91.5 K/s | 374.7 MB/s |
| tokio | 103,581.4 ns ±1,056.6 | 9.7 K/s | 39.5 MB/s |

#### fs/seq_read_1m

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 13.9 ms ±104,700 | 0.1 K/s | 4.8 GB/s |
| hio | 16.4 ms ±320,300 | 0.1 K/s | 4.1 GB/s |
| tokio | 31.8 ms ±2,130,700 | 0 K/s | 2.1 GB/s |
| compio | 35.5 ms ±1,032,100 | 0 K/s | 1.9 GB/s |

#### fs/seq_write_1m

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 32.2 ms ±2,047,900 | 0 K/s | 2.1 GB/s |
| hio | 45.3 ms ±4,224,100 | 0 K/s | 1.5 GB/s |
| tokio | 45.9 ms ±7,593,100 | 0 K/s | 1.5 GB/s |
| compio | 46.1 ms ±1,877,000 | 0 K/s | 1.5 GB/s |

#### fs/writev_batch

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 56,201.3 ns ±6,442 | 17.8 K/s | 291.5 MB/s |
| std | 109,730.3 ns ±3,197.8 | 9.1 K/s | 149.3 MB/s |

#### mock/chaos_echo_4k

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| mock | 4,784.1 ns ±65.5 | 209 K/s | 856.2 MB/s |

#### mock/tcp_echo_4k

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| mock | 4,348.6 ns ±173.2 | 230 K/s | 941.9 MB/s |

#### mock/wake_storm

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| mock | 15.5 ns ±0.5 | 64.4 M/s | - |

#### net/tcp_conn_rate

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 467,177 ns ±83,369.3 | 2.1 K/s | - |
| tokio | 497,713.3 ns ±22,008 | 2 K/s | - |
| hio | 543,006.7 ns ±61,508.5 | 1.8 K/s | - |
| compio | 558,694.2 ns ±88,839 | 1.8 K/s | - |

#### net/tcp_echo_64b

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 47,536 ns ±1,530.8 | 21 K/s | - |
| hio | 48,073.3 ns ±547.7 | 20.8 K/s | - |
| compio | 54,386.6 ns ±1,877.9 | 18.4 K/s | - |
| tokio | 57,973 ns ±1,359.1 | 17.2 K/s | - |

#### net/tcp_pipe_64k

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 36.6 ms ±900,800 | 0 K/s | 1.8 GB/s |
| tokio | 36.8 ms ±331,600 | 0 K/s | 1.8 GB/s |
| std | 42.5 ms ±869,400 | 0 K/s | 1.6 GB/s |
| compio | 46.5 ms ±4,862,200 | 0 K/s | 1.4 GB/s |

#### net/udp_pingpong

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| tokio | 41,055.4 ns ±890.3 | 24.4 K/s | - |
| hio | 51,238.1 ns ±8,900.9 | 19.5 K/s | - |
| std | 52,954.3 ns ±1,737.4 | 18.9 K/s | - |
| compio | 63,926.5 ns ±4,978.9 | 15.6 K/s | - |

#### slab/insert_remove

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| slab | 2.5 ns ±0 | 403.3 M/s | - |
| hio-ready | 3.1 ns ±0 | 317.5 M/s | - |

#### slab/lookup_hot

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| slab | 1.2 ns ±0 | 809.1 M/s | - |
| hio-ready | 1.9 ns ±0 | 530.9 M/s | - |

#### slab/ready_mark

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-ready | 3.1 ns ±0 | 318.6 M/s | - |

#### spawn/done

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 118.9 ns ±1 | 8.4 M/s | - |
| compio | 186.2 ns ±5.5 | 5.4 M/s | - |
| tokio-mt | 228.5 ns ±0.7 | 4.4 M/s | - |
| tokio-ct | 309.1 ns ±2.7 | 3.2 M/s | - |
| smol | 506.4 ns ±11.7 | 2 M/s | - |

#### spawn/yield_rt

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 17.9 ns ±0.5 | 55.8 M/s | - |
| compio | 40.2 ns ±2.5 | 24.9 M/s | - |
| tokio-mt | 50.7 ns ±2 | 19.7 M/s | - |
| smol | 83 ns ±1.2 | 12 M/s | - |
| tokio-ct | 1,955.9 ns ±6.1 | 511.3 K/s | - |

#### sync/gate_round

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 0.3 ns ±0 | 3,260.7 M/s | - |

#### sync/mpsc_pair

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 14.2 ns ±0.3 | 70.4 M/s | 211,524.6 GB/s |
| tokio-ct | 101.5 ns ±1.8 | 9.8 M/s | 4,431.1 GB/s |

#### sync/mutex_lock

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 5 ns ±0.1 | 200.6 M/s | - |
| tokio-ct | 60.7 ns ±0.9 | 16.5 M/s | - |

#### sync/notify_pingpong

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 60.2 ns ±1.1 | 16.6 M/s | 16.6 MB/s |
| tokio-ct | 295.3 ns ±5.2 | 3.4 M/s | 3.4 MB/s |

#### sync/oneshot_rt

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 54 ns ±1.3 | 18.5 M/s | 17,119.2 GB/s |
| tokio-ct | 112.2 ns ±4 | 8.9 M/s | 3,798.1 GB/s |

#### sync/sem_round

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 7.6 ns ±0.2 | 131.2 M/s | - |
| tokio-ct | 54.5 ns ±0.2 | 18.3 M/s | - |

#### timer/arm_cancel

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 24 ns ±0 | 41.6 M/s | - |
| compio | 110.3 ns ±0.4 | 9.1 M/s | - |
| smol | 166.9 ns ±7.3 | 6 M/s | - |
| tokio-mt | 277.4 ns ±12.7 | 3.6 M/s | - |
| tokio-ct | 433.8 ns ±2 | 2.3 M/s | - |

#### timer/fire_batch

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 182,560.1 ns ±845.5 | 5.5 K/s | - |
| tokio-ct | 601,931.2 ns ±35,229.7 | 1.7 K/s | - |

### n1 (linux/aarch64, 6 core)

Impronta digitale `3057efb4e4a6cb86`

#### buf/alloc_free_1m

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-pool | 3.7 ns ±0 | 273.9 M/s | 287,230.1 GB/s |
| bytes | 56.4 ns ±0.4 | 17.7 M/s | 18,604.1 GB/s |
| vec | 59.8 ns ±2.6 | 16.7 M/s | 17,521.3 GB/s |
| hio-local | 60.1 ns ±1.7 | 16.6 M/s | 17,456.3 GB/s |
| hio-aligned | 95.1 ns ±3.7 | 10.5 M/s | 11,027 GB/s |

#### buf/alloc_free_4k

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-pool | 20.2 ns ±0.3 | 49.4 M/s | 202.4 GB/s |
| vec | 73.3 ns ±4.7 | 13.6 M/s | 55.9 GB/s |
| hio-local | 75.7 ns ±1.9 | 13.2 M/s | 54.1 GB/s |
| bytes | 76.8 ns ±3.8 | 13 M/s | 53.3 GB/s |
| hio-aligned | 100.1 ns ±9.4 | 10 M/s | 40.9 GB/s |

#### buf/alloc_free_64b

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| bytes | 19.4 ns ±0.1 | 51.5 M/s | 3.3 GB/s |
| vec | 19.6 ns ±0.3 | 51 M/s | 3.3 GB/s |
| hio-pool | 20.5 ns ±0.2 | 48.7 M/s | 3.1 GB/s |
| hio-local | 20.9 ns ±0.8 | 47.8 M/s | 3.1 GB/s |
| hio-aligned | 25.2 ns ±1.3 | 39.7 M/s | 2.5 GB/s |

#### buf/alloc_free_64k

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-pool | 20.5 ns ±0.7 | 48.7 M/s | 3,194.7 GB/s |
| hio-local | 56.8 ns ±0.1 | 17.6 M/s | 1,154.5 GB/s |
| vec | 58.9 ns ±2.2 | 17 M/s | 1,112 GB/s |
| bytes | 60.1 ns ±2.9 | 16.6 M/s | 1,089.8 GB/s |
| hio-aligned | 87.3 ns ±10.4 | 11.5 M/s | 750.7 GB/s |

#### buf/clone_handle

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-local | 5.1 ns ±0.1 | 197.8 M/s | 810.3 GB/s |
| bytes | 18.4 ns ±0.3 | 54.4 M/s | 222.7 GB/s |
| vec | 162 ns ±2.4 | 6.2 M/s | 25.3 GB/s |

#### buf/fill

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| vec | 101.9 ns ±0.2 | 9.8 M/s | 40.2 GB/s |
| bytes | 102.1 ns ±0.1 | 9.8 M/s | 40.1 GB/s |
| hio-local | 102.9 ns ±0.1 | 9.7 M/s | 39.8 GB/s |

#### buf/split_view

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-local | 4.3 ns ±0 | 231.9 M/s | 712.3 GB/s |
| bytes | 19.1 ns ±0.1 | 52.2 M/s | 160.4 GB/s |

#### chan/async_spsc_b100

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 32.9 ns ±1.2 | 30.4 M/s | 30.4 MB/s |
| kanal | 49.3 ns ±0.9 | 20.3 M/s | 20.3 MB/s |
| hio-chan | 50.1 ns ±1.1 | 19.9 M/s | 19.9 MB/s |
| flume | 61.8 ns ±1.1 | 16.2 M/s | 16.2 MB/s |
| async-channel | 97 ns ±1 | 10.3 M/s | 10.3 MB/s |

#### chan/mpmc16_b100

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 99 ns ±15.7 | 10.1 M/s | 10.1 MB/s |
| crossbeam | 232.1 ns ±25.7 | 4.3 M/s | 4.3 MB/s |
| crossfire | 241.2 ns ±15.3 | 4.1 M/s | 4.1 MB/s |
| kanal | 257.3 ns ±19.6 | 3.9 M/s | 3.9 MB/s |
| flume | 1,080.6 ns ±27.1 | 925.4 K/s | 0.9 MB/s |

#### chan/mpmc16_unbounded

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 46.6 ns ±3.6 | 21.5 M/s | 21.5 MB/s |
| kanal | 76.7 ns ±21.5 | 13 M/s | 13 MB/s |
| crossfire | 89.5 ns ±4 | 11.2 M/s | 11.2 MB/s |
| crossbeam | 89.8 ns ±13.1 | 11.1 M/s | 11.1 MB/s |
| flume | 544 ns ±79.5 | 1.8 M/s | 1.8 MB/s |

#### chan/mpmc2_b100

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 68.2 ns ±7.2 | 14.7 M/s | 14.7 MB/s |
| crossfire | 134.9 ns ±10.3 | 7.4 M/s | 7.4 MB/s |
| crossbeam | 172.8 ns ±17.2 | 5.8 M/s | 5.8 MB/s |
| flume | 474.4 ns ±40.1 | 2.1 M/s | 2.1 MB/s |
| kanal | 1,990.4 ns ±449.6 | 502.4 K/s | 0.5 MB/s |

#### chan/mpmc2_unbounded

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 32.6 ns ±2.7 | 30.7 M/s | 30.7 MB/s |
| kanal | 40.6 ns ±4.6 | 24.6 M/s | 24.6 MB/s |
| crossbeam | 56.4 ns ±6.5 | 17.7 M/s | 17.7 MB/s |
| crossfire | 57.8 ns ±3.9 | 17.3 M/s | 17.3 MB/s |
| flume | 201.5 ns ±15.8 | 5 M/s | 5 MB/s |

#### chan/mpmc4_b100

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 82 ns ±9.7 | 12.2 M/s | 12.2 MB/s |
| crossbeam | 207.5 ns ±27.1 | 4.8 M/s | 4.8 MB/s |
| crossfire | 231.5 ns ±29.5 | 4.3 M/s | 4.3 MB/s |
| flume | 437.6 ns ±39.2 | 2.3 M/s | 2.3 MB/s |
| kanal | 917.5 ns ±116.3 | 1.1 M/s | 1.1 MB/s |

#### chan/mpmc4_unbounded

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 66.6 ns ±14.1 | 15 M/s | 15 MB/s |
| hio-chan | 70.9 ns ±6.8 | 14.1 M/s | 14.1 MB/s |
| crossfire | 80.3 ns ±8.2 | 12.5 M/s | 12.5 MB/s |
| crossbeam | 82.7 ns ±4.8 | 12.1 M/s | 12.1 MB/s |
| flume | 250.9 ns ±19.3 | 4 M/s | 4 MB/s |

#### chan/mpmc8_b100

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 83.9 ns ±11.4 | 11.9 M/s | 11.9 MB/s |
| crossbeam | 197.6 ns ±13.2 | 5.1 M/s | 5.1 MB/s |
| crossfire | 261.9 ns ±21.8 | 3.8 M/s | 3.8 MB/s |
| kanal | 417.7 ns ±105.9 | 2.4 M/s | 2.4 MB/s |
| flume | 654.7 ns ±62.3 | 1.5 M/s | 1.5 MB/s |

#### chan/mpmc8_unbounded

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 54.8 ns ±7.4 | 18.2 M/s | 18.2 MB/s |
| kanal | 61.4 ns ±10.3 | 16.3 M/s | 16.3 MB/s |
| crossfire | 78.8 ns ±4.2 | 12.7 M/s | 12.7 MB/s |
| crossbeam | 99.1 ns ±12.7 | 10.1 M/s | 10.1 MB/s |
| flume | 312.5 ns ±49.9 | 3.2 M/s | 3.2 MB/s |

#### chan/mpsc16_b100

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 148 ns ±12.1 | 6.8 M/s | 6.8 MB/s |
| crossfire | 253.1 ns ±19.3 | 4 M/s | 4 MB/s |
| crossbeam | 319.5 ns ±42.4 | 3.1 M/s | 3.1 MB/s |
| std | 522.9 ns ±119.8 | 1.9 M/s | 1.9 MB/s |
| flume | 1,028.8 ns ±274 | 972 K/s | 1 MB/s |
| kanal | 3,274.7 ns ±451.3 | 305.4 K/s | 0.3 MB/s |

#### chan/mpsc16_unbounded

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 37.1 ns ±2.1 | 26.9 M/s | 26.9 MB/s |
| crossbeam | 55 ns ±7.2 | 18.2 M/s | 18.2 MB/s |
| crossfire | 74.1 ns ±9.2 | 13.5 M/s | 13.5 MB/s |
| hio-chan | 85.2 ns ±8.9 | 11.7 M/s | 11.7 MB/s |
| std | 114.8 ns ±5.8 | 8.7 M/s | 8.7 MB/s |
| flume | 160.3 ns ±22.1 | 6.2 M/s | 6.2 MB/s |

#### chan/mpsc1_b100

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 73.3 ns ±7.5 | 13.7 M/s | 13.7 MB/s |
| crossbeam | 86.3 ns ±12 | 11.6 M/s | 11.6 MB/s |
| crossfire | 223.3 ns ±32.2 | 4.5 M/s | 4.5 MB/s |
| std | 250.3 ns ±16.6 | 4 M/s | 4 MB/s |
| flume | 574.6 ns ±61.2 | 1.7 M/s | 1.7 MB/s |
| kanal | 3,685.3 ns ±911.8 | 271.3 K/s | 0.3 MB/s |

#### chan/mpsc1_unbounded

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 40.1 ns ±4.5 | 24.9 M/s | 24.9 MB/s |
| crossbeam | 42 ns ±2.1 | 23.8 M/s | 23.8 MB/s |
| crossfire | 45.1 ns ±2.9 | 22.2 M/s | 22.2 MB/s |
| std | 45.5 ns ±4 | 22 M/s | 22 MB/s |
| hio-chan | 60 ns ±11.1 | 16.7 M/s | 16.7 MB/s |
| flume | 143.8 ns ±21.2 | 7 M/s | 7 MB/s |

#### chan/mpsc2_b100

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 81 ns ±7.8 | 12.3 M/s | 12.3 MB/s |
| crossbeam | 156.4 ns ±20.2 | 6.4 M/s | 6.4 MB/s |
| crossfire | 185.3 ns ±12.6 | 5.4 M/s | 5.4 MB/s |
| std | 217.7 ns ±26.9 | 4.6 M/s | 4.6 MB/s |
| flume | 565.1 ns ±95.4 | 1.8 M/s | 1.8 MB/s |
| kanal | 4,194.6 ns ±1,231.1 | 238.4 K/s | 0.2 MB/s |

#### chan/mpsc2_unbounded

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 36.4 ns ±1.6 | 27.4 M/s | 27.4 MB/s |
| crossbeam | 38.1 ns ±1.3 | 26.2 M/s | 26.2 MB/s |
| crossfire | 39.6 ns ±2.3 | 25.2 M/s | 25.2 MB/s |
| std | 55.7 ns ±4.2 | 17.9 M/s | 17.9 MB/s |
| hio-chan | 71.4 ns ±12.2 | 14 M/s | 14 MB/s |
| flume | 134 ns ±17.4 | 7.5 M/s | 7.5 MB/s |

#### chan/mpsc4_b100

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 107.8 ns ±6.9 | 9.3 M/s | 9.3 MB/s |
| crossfire | 220.8 ns ±17.2 | 4.5 M/s | 4.5 MB/s |
| crossbeam | 258.5 ns ±12.9 | 3.9 M/s | 3.9 MB/s |
| std | 287.7 ns ±27.3 | 3.5 M/s | 3.5 MB/s |
| flume | 589.4 ns ±101.5 | 1.7 M/s | 1.7 MB/s |
| kanal | 3,697.2 ns ±740.1 | 270.5 K/s | 0.3 MB/s |

#### chan/mpsc4_unbounded

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 38.3 ns ±3 | 26.1 M/s | 26.1 MB/s |
| crossfire | 50.9 ns ±3.2 | 19.6 M/s | 19.6 MB/s |
| crossbeam | 59.5 ns ±3.8 | 16.8 M/s | 16.8 MB/s |
| hio-chan | 72.4 ns ±5.9 | 13.8 M/s | 13.8 MB/s |
| std | 102.2 ns ±12.1 | 9.8 M/s | 9.8 MB/s |
| flume | 149.2 ns ±10.6 | 6.7 M/s | 6.7 MB/s |

#### chan/mpsc8_b100

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 167.2 ns ±33.6 | 6 M/s | 6 MB/s |
| crossfire | 239.4 ns ±8.5 | 4.2 M/s | 4.2 MB/s |
| crossbeam | 296 ns ±29.6 | 3.4 M/s | 3.4 MB/s |
| std | 341.9 ns ±32.5 | 2.9 M/s | 2.9 MB/s |
| flume | 744.4 ns ±160.2 | 1.3 M/s | 1.3 MB/s |
| kanal | 2,801.5 ns ±371.1 | 357 K/s | 0.4 MB/s |

#### chan/mpsc8_unbounded

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 38.3 ns ±2.6 | 26.1 M/s | 26.1 MB/s |
| hio-chan | 71.7 ns ±10.9 | 13.9 M/s | 13.9 MB/s |
| crossfire | 90.6 ns ±7.4 | 11 M/s | 11 MB/s |
| crossbeam | 93.5 ns ±15.4 | 10.7 M/s | 10.7 MB/s |
| std | 117.3 ns ±4.8 | 8.5 M/s | 8.5 MB/s |
| flume | 141.8 ns ±16 | 7.1 M/s | 7.1 MB/s |

#### chan/multiplex4

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 28.8 ns ±5.3 | 34.7 M/s | 34.7 MB/s |
| hio-chan | 88.8 ns ±17.9 | 11.3 M/s | 11.3 MB/s |

#### chan/oneshot_rt

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 35.7 ns ±0.3 | 28 M/s | 28 MB/s |
| hio-chan | 36.5 ns ±0.8 | 27.4 M/s | 27.4 MB/s |
| tokio | 67.6 ns ±0.2 | 14.8 M/s | 14.8 MB/s |
| kanal | 152.5 ns ±0.6 | 6.6 M/s | 6.6 MB/s |
| flume | 246.2 ns ±3 | 4.1 M/s | 4.1 MB/s |

#### chan/select4_bias

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 68.6 ns ±8 | 14.6 M/s | 14.6 MB/s |
| crossfire | 201.5 ns ±16.3 | 5 M/s | 5 MB/s |

#### chan/select4_rand

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 94.9 ns ±4.2 | 10.5 M/s | 10.5 MB/s |
| hio-chan | 149 ns ±30.2 | 6.7 M/s | 6.7 MB/s |

#### chan/select4_rr

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 90 ns ±8.2 | 11.1 M/s | 11.1 MB/s |
| hio-chan | 138.8 ns ±26.8 | 7.2 M/s | 7.2 MB/s |

#### chan/spsc_b100

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 56.7 ns ±5.1 | 17.6 M/s | 17.6 MB/s |
| crossbeam | 90.5 ns ±10.2 | 11 M/s | 11 MB/s |
| crossfire | 226.4 ns ±25.8 | 4.4 M/s | 4.4 MB/s |
| std | 249.9 ns ±34.7 | 4 M/s | 4 MB/s |
| flume | 476.4 ns ±51.4 | 2.1 M/s | 2.1 MB/s |
| kanal | 6,657.5 ns ±1,654.5 | 150.2 K/s | 0.2 MB/s |

#### chan/spsc_one

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 1,058.6 ns ±276.2 | 944.7 K/s | 0.9 MB/s |
| kanal | 1,137 ns ±122.6 | 879.5 K/s | 0.9 MB/s |
| crossbeam | 4,036.2 ns ±485.8 | 247.8 K/s | 0.2 MB/s |
| crossfire | 5,103.4 ns ±1,486.2 | 195.9 K/s | 0.2 MB/s |
| flume | 17,862.9 ns ±3,063.6 | 56 K/s | 0.1 MB/s |
| std | 45,640.3 ns ±5,069.1 | 21.9 K/s | 0 MB/s |

#### chan/spsc_unbounded

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 37.4 ns ±2.4 | 26.7 M/s | 26.7 MB/s |
| kanal | 39.3 ns ±5.2 | 25.5 M/s | 25.5 MB/s |
| crossfire | 43.9 ns ±2.8 | 22.8 M/s | 22.8 MB/s |
| crossbeam | 51.4 ns ±5.2 | 19.4 M/s | 19.4 MB/s |
| std | 51.7 ns ±1.8 | 19.4 M/s | 19.4 MB/s |
| flume | 204 ns ±12.1 | 4.9 M/s | 4.9 MB/s |

#### chan/wg10k

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan-inline | 68,553.6 ns ±321.5 | 14.6 K/s | - |
| crossfire-inline | 108,118.1 ns ±589.8 | 9.2 K/s | - |
| hio-chan | 123,361.4 ns ±189.8 | 8.1 K/s | - |
| crossfire | 174,299.4 ns ±909.2 | 5.7 K/s | - |

#### fs/direct_rand_4k

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 413,960.9 ns ±22,264.4 | 2.4 K/s | 9.9 MB/s |

#### fs/open_close

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 1,944.8 ns ±30.9 | 514.2 K/s | - |
| compio | 2,902.8 ns ±152.9 | 344.5 K/s | - |
| hio | 3,556 ns ±28.5 | 281.2 K/s | - |
| tokio | 142,244.5 ns ±18,382.1 | 7 K/s | - |

#### fs/rand_read_4k

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 2,518 ns ±137.7 | 397.1 K/s | 1.6 GB/s |
| hio | 3,215.3 ns ±144 | 311 K/s | 1.3 GB/s |
| compio | 3,305.3 ns ±73.8 | 302.5 K/s | 1.2 GB/s |
| tokio | 120,875.7 ns ±22,860.1 | 8.3 K/s | 33.9 MB/s |

#### fs/seq_read_1m

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 15.8 ms ±541,761 | 0.1 K/s | 4.2 GB/s |
| hio | 17.9 ms ±1,177,283 | 0.1 K/s | 3.7 GB/s |
| compio | 19.3 ms ±621,201 | 0.1 K/s | 3.5 GB/s |
| tokio | 49.4 ms ±4,102,291 | 0 K/s | 1.4 GB/s |

#### fs/seq_write_1m

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 104.2 ms ±5,251,294 | 0 K/s | 643.8 MB/s |
| tokio | 148.1 ms ±16,562,563 | 0 K/s | 453.1 MB/s |
| compio | 151.7 ms ±16,753,284 | 0 K/s | 442.4 MB/s |
| hio | 164.3 ms ±11,341,110 | 0 K/s | 408.6 MB/s |

#### fs/writev_batch

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 7,994.3 ns ±550.9 | 125.1 K/s | 2 GB/s |
| hio | 62,203.4 ns ±5,343.5 | 16.1 K/s | 263.4 MB/s |

#### mock/chaos_echo_4k

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| mock | 5,469 ns ±59.9 | 182.8 K/s | 748.9 MB/s |

#### mock/tcp_echo_4k

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| mock | 4,664.9 ns ±236.8 | 214.4 K/s | 878.1 MB/s |

#### mock/wake_storm

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| mock | 14.8 ns ±0.3 | 67.7 M/s | - |

#### net/tcp_conn_rate

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 100,289 ns ±1,724.4 | 10 K/s | - |
| monoio | 100,994.7 ns ±6,245.1 | 9.9 K/s | - |
| compio | 103,498.7 ns ±2,628.8 | 9.7 K/s | - |
| tokio | 118,623.1 ns ±12,530.7 | 8.4 K/s | - |
| std | 201,023.8 ns ±27,522.8 | 5 K/s | - |

#### net/tcp_echo_64b

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| monoio | 17,049.4 ns ±759.1 | 58.7 K/s | - |
| hio | 17,459.9 ns ±676.7 | 57.3 K/s | - |
| compio | 17,707.9 ns ±225.7 | 56.5 K/s | - |
| tokio | 20,692.9 ns ±369.5 | 48.3 K/s | - |
| std | 125,110 ns ±9,833.8 | 8 K/s | - |

#### net/tcp_pipe_64k

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 26.3 ms ±891,443 | 0 K/s | 2.6 GB/s |
| std | 27.1 ms ±3,538,489 | 0 K/s | 2.5 GB/s |
| monoio | 29.9 ms ±1,308,643 | 0 K/s | 2.2 GB/s |
| compio | 30.6 ms ±727,681 | 0 K/s | 2.2 GB/s |
| tokio | 33.4 ms ±2,409,446 | 0 K/s | 2 GB/s |

#### net/udp_pingpong

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| tokio | 14,764.1 ns ±63.7 | 67.7 K/s | - |
| compio | 15,029.7 ns ±201.2 | 66.5 K/s | - |
| hio | 15,150.9 ns ±824.6 | 66 K/s | - |
| std | 82,060.8 ns ±8,324.2 | 12.2 K/s | - |

#### net/uds_echo_64k

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 14 ms ±178,001 | 0.1 K/s | 4.8 GB/s |
| tokio | 15.1 ms ±570,321 | 0.1 K/s | 4.5 GB/s |
| std | 26.8 ms ±3,519,770 | 0 K/s | 2.5 GB/s |

#### slab/insert_remove

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| slab | 4 ns ±0 | 250.1 M/s | - |
| hio-ready | 4.5 ns ±0.4 | 223.9 M/s | - |

#### slab/lookup_hot

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| slab | 1.6 ns ±0 | 628.2 M/s | - |
| hio-ready | 2.2 ns ±0 | 446.2 M/s | - |

#### slab/ready_mark

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-ready | 3.3 ns ±0.1 | 306.9 M/s | - |

#### spawn/done

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 95.1 ns ±5.2 | 10.5 M/s | - |
| tokio-mt | 216 ns ±12.9 | 4.6 M/s | - |
| tokio-ct | 241.4 ns ±4.3 | 4.1 M/s | - |
| monoio | 306.9 ns ±0.8 | 3.3 M/s | - |
| compio | 401.7 ns ±2.4 | 2.5 M/s | - |
| smol | 527.8 ns ±0.8 | 1.9 M/s | - |

#### spawn/yield_rt

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 19.7 ns ±1.5 | 50.7 M/s | - |
| tokio-mt | 58.4 ns ±0.5 | 17.1 M/s | - |
| smol | 94.2 ns ±0.5 | 10.6 M/s | - |
| compio | 273.1 ns ±1 | 3.7 M/s | - |
| tokio-ct | 628.6 ns ±24.3 | 1.6 M/s | - |

#### sync/gate_round

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 0.5 ns ±0 | 1,971.3 M/s | - |

#### sync/mpsc_pair

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 18.6 ns ±0.3 | 53.8 M/s | 84,720.5 GB/s |
| tokio-ct | 99.7 ns ±8 | 10 M/s | 2,645.9 GB/s |

#### sync/mutex_lock

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 7.6 ns ±0.3 | 131.1 M/s | - |
| tokio-ct | 55.1 ns ±0.2 | 18.2 M/s | - |

#### sync/notify_pingpong

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 96 ns ±0.5 | 10.4 M/s | 10.4 MB/s |
| tokio-ct | 263.5 ns ±1.2 | 3.8 M/s | 3.8 MB/s |

#### sync/oneshot_rt

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 22.6 ns ±0.5 | 44.2 M/s | 57,706.6 GB/s |
| tokio-ct | 66.6 ns ±5.2 | 15 M/s | 6,043.3 GB/s |

#### sync/sem_round

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 8.9 ns ±0 | 112 M/s | - |
| tokio-ct | 55.6 ns ±2.9 | 18 M/s | - |

#### timer/arm_cancel

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 29.2 ns ±2.3 | 34.2 M/s | - |
| compio | 103.7 ns ±0.5 | 9.6 M/s | - |
| smol | 171.4 ns ±7.5 | 5.8 M/s | - |
| tokio-ct | 456.8 ns ±1.8 | 2.2 M/s | - |
| tokio-mt | 623.4 ns ±97.8 | 1.6 M/s | - |

#### timer/fire_batch

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 235,184 ns ±6,653.4 | 4.3 K/s | - |
| tokio-ct | 526,047 ns ±10,192 | 1.9 K/s | - |

### 6t (linux/aarch64, 1 core)

Impronta `3057efb4e4a6cb86`

#### buf/alloc_free_1m

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-pool | 14.1 ns ±0 | 71.1 M/s | 74,600.2 GB/s |
| bytes | 95,174 ns ±143.9 | 10.5 K/s | 11 GB/s |
| hio-local | 95,640.6 ns ±570 | 10.5 K/s | 11 GB/s |
| vec | 95,940.8 ns ±1,178.2 | 10.4 K/s | 10.9 GB/s |
| hio-aligned | 96,283.1 ns ±852.6 | 10.4 K/s | 10.9 GB/s |

#### buf/alloc_free_4k

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-pool | 76.8 ns ±0.2 | 13 M/s | 53.4 GB/s |
| vec | 238.9 ns ±0.8 | 4.2 M/s | 17.1 GB/s |
| hio-local | 241.7 ns ±0.4 | 4.1 M/s | 16.9 GB/s |
| bytes | 244.5 ns ±0.5 | 4.1 M/s | 16.8 GB/s |
| hio-aligned | 743.2 ns ±2.1 | 1.3 M/s | 5.5 GB/s |

#### buf/alloc_free_64b

| Implementazione | Latenza singola | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-pool | 75.9 ns ±0.2 | 13.2 M/s | 843 MB/s |
| vec | 167.2 ns ±0.5 | 6 M/s | 382.8 MB/s |
| hio-local | 168.6 ns ±0.5 | 5.9 M/s | 379.5 MB/s |
| bytes | 171.5 ns ±0.5 | 5.8 M/s | 373.3 MB/s |
| hio-aligned | 325.1 ns ±0.6 | 3.1 M/s | 196.9 MB/s |

#### buf/alloc_free_64k

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-pool | 83.5 ns ±0.2 | 12 M/s | 785 GB/s |
| vec | 20,226.3 ns ±130.1 | 49.4 K/s | 3.2 GB/s |
| hio-local | 20,247.9 ns ±114.5 | 49.4 K/s | 3.2 GB/s |
| bytes | 20,381.6 ns ±62.5 | 49.1 K/s | 3.2 GB/s |
| hio-aligned | 21,041.8 ns ±91.4 | 47.5 K/s | 3.1 GB/s |

#### buf/clone_handle

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-local | 11.5 ns ±0.1 | 86.8 M/s | 355.7 GB/s |
| bytes | 90.1 ns ±0.5 | 11.1 M/s | 45.5 GB/s |
| vec | 649.5 ns ±3 | 1.5 M/s | 6.3 GB/s |

#### buf/fill

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| vec | 194.8 ns ±1.2 | 5.1 M/s | 21 GB/s |
| bytes | 197 ns ±1 | 5.1 M/s | 20.8 GB/s |
| hio-local | 203.4 ns ±2.5 | 4.9 M/s | 20.1 GB/s |

#### buf/split_view

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-local | 11.5 ns ±0.1 | 86.7 M/s | 266.4 GB/s |
| bytes | 97 ns ±0.4 | 10.3 M/s | 31.7 GB/s |

#### chan/async_spsc_b100

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 82 ns ±0.1 | 12.2 M/s | 12.2 MB/s |
| hio-chan | 117.8 ns ±0 | 8.5 M/s | 8.5 MB/s |
| kanal | 143.3 ns ±0.1 | 7 M/s | 7 MB/s |
| flume | 194 ns ±0.1 | 5.2 M/s | 5.2 MB/s |
| async-channel | 300.3 ns ±0.1 | 3.3 M/s | 3.3 MB/s |

#### chan/mpmc16_b100

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 439 ns ±56.5 | 2.3 M/s | 2.3 MB/s |
| crossbeam | 464 ns ±9.6 | 2.2 M/s | 2.2 MB/s |
| hio-chan | 496.4 ns ±27.7 | 2 M/s | 2 MB/s |
| crossfire | 513.6 ns ±33 | 1.9 M/s | 1.9 MB/s |
| flume | 926.6 ns ±47.5 | 1.1 M/s | 1.1 MB/s |

#### chan/mpmc16_unbounded

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 119.9 ns ±1.3 | 8.3 M/s | 8.3 MB/s |
| flume | 141.7 ns ±1.7 | 7.1 M/s | 7.1 MB/s |
| crossfire | 186 ns ±9 | 5.4 M/s | 5.4 MB/s |
| crossbeam | 204.9 ns ±11.1 | 4.9 M/s | 4.9 MB/s |
| hio-chan | 243.8 ns ±10.6 | 4.1 M/s | 4.1 MB/s |

#### chan/mpmc2_b100

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 188.8 ns ±4.1 | 5.3 M/s | 5.3 MB/s |
| crossfire | 217 ns ±5.1 | 4.6 M/s | 4.6 MB/s |
| hio-chan | 223.6 ns ±1 | 4.5 M/s | 4.5 MB/s |
| crossbeam | 253.1 ns ±1.7 | 4 M/s | 4 MB/s |
| flume | 490.7 ns ±5.3 | 2 M/s | 2 MB/s |

#### chan/mpmc2_unbounded

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 125.4 ns ±19.9 | 8 M/s | 8 MB/s |
| flume | 129.4 ns ±2 | 7.7 M/s | 7.7 MB/s |
| crossfire | 169.4 ns ±3.5 | 5.9 M/s | 5.9 MB/s |
| crossbeam | 186.5 ns ±2.6 | 5.4 M/s | 5.4 MB/s |
| hio-chan | 224.2 ns ±6.3 | 4.5 M/s | 4.5 MB/s |

#### chan/mpmc4_b100

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 262.9 ns ±10.1 | 3.8 M/s | 3.8 MB/s |
| hio-chan | 307.5 ns ±3.3 | 3.3 M/s | 3.3 MB/s |
| crossbeam | 314.3 ns ±8.8 | 3.2 M/s | 3.2 MB/s |
| crossfire | 337.4 ns ±11.7 | 3 M/s | 3 MB/s |
| flume | 561.5 ns ±10.4 | 1.8 M/s | 1.8 MB/s |

#### chan/mpmc4_unbounded

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| flume | 136.7 ns ±0.4 | 7.3 M/s | 7.3 MB/s |
| kanal | 156.8 ns ±18.1 | 6.4 M/s | 6.4 MB/s |
| crossfire | 181.3 ns ±10.9 | 5.5 M/s | 5.5 MB/s |
| crossbeam | 193.2 ns ±6.6 | 5.2 M/s | 5.2 MB/s |
| hio-chan | 311.5 ns ±33.1 | 3.2 M/s | 3.2 MB/s |

#### chan/mpmc8_b100

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossbeam | 346.6 ns ±12.2 | 2.9 M/s | 2.9 MB/s |
| hio-chan | 371.8 ns ±5.5 | 2.7 M/s | 2.7 MB/s |
| crossfire | 404.8 ns ±11.6 | 2.5 M/s | 2.5 MB/s |
| kanal | 443.6 ns ±14.1 | 2.3 M/s | 2.3 MB/s |
| flume | 728.3 ns ±16 | 1.4 M/s | 1.4 MB/s |

#### chan/mpmc8_unbounded

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| flume | 142.1 ns ±6.9 | 7 M/s | 7 MB/s |
| crossfire | 195.8 ns ±16.1 | 5.1 M/s | 5.1 MB/s |
| kanal | 218.8 ns ±33.7 | 4.6 M/s | 4.6 MB/s |
| crossbeam | 223.9 ns ±32.2 | 4.5 M/s | 4.5 MB/s |
| hio-chan | 325.8 ns ±72.2 | 3.1 M/s | 3.1 MB/s |

#### chan/mpsc16_b100

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossbeam | 821.9 ns ±54.6 | 1.2 M/s | 1.2 MB/s |
| kanal | 969.9 ns ±12.8 | 1 M/s | 1 MB/s |
| crossfire | 1,012.6 ns ±9.5 | 987.6 K/s | 1 MB/s |
| flume | 1,369.3 ns ±12.6 | 730.3 K/s | 0.7 MB/s |
| hio-chan | 1,946.2 ns ±69.6 | 513.8 K/s | 0.5 MB/s |
| std | 28,076.9 ns ±2,031.4 | 35.6 K/s | 0 MB/s |

#### chan/mpsc16_unbounded

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 104.9 ns ±3.9 | 9.5 M/s | 9.5 MB/s |
| flume | 137.8 ns ±0.9 | 7.3 M/s | 7.3 MB/s |
| hio-chan | 170.3 ns ±1.6 | 5.9 M/s | 5.9 MB/s |
| crossfire | 186.2 ns ±3.3 | 5.4 M/s | 5.4 MB/s |
| std | 499.2 ns ±46.2 | 2 M/s | 2 MB/s |
| crossbeam | 623,544.9 ns ±4,078.8 | 1.6 K/s | 0 MB/s |

#### chan/mpsc1_b100

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 170.8 ns ±1.8 | 5.9 M/s | 5.9 MB/s |
| crossfire | 178.8 ns ±0.7 | 5.6 M/s | 5.6 MB/s |
| hio-chan | 188.6 ns ±0.7 | 5.3 M/s | 5.3 MB/s |
| flume | 34,658.7 ns ±116.1 | 28.9 K/s | 0 MB/s |
| std | 67,592.1 ns ±1,953.4 | 14.8 K/s | 0 MB/s |
| crossbeam | 1.3 ms ±61,068 | 0.8 K/s | 0 MB/s |

#### chan/mpsc1_unbounded

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 97.2 ns ±0.9 | 10.3 M/s | 10.3 MB/s |
| hio-chan | 136.2 ns ±0.5 | 7.3 M/s | 7.3 MB/s |
| crossfire | 169.9 ns ±4 | 5.9 M/s | 5.9 MB/s |
| crossbeam | 618.2 ns ±204.3 | 1.6 M/s | 1.6 MB/s |
| flume | 17,391.4 ns ±125.2 | 57.5 K/s | 0.1 MB/s |
| std | 78,619.1 ns ±4,562.6 | 12.7 K/s | 0 MB/s |

#### chan/mpsc2_b100

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 213.7 ns ±1.1 | 4.7 M/s | 4.7 MB/s |
| kanal | 233.5 ns ±2.1 | 4.3 M/s | 4.3 MB/s |
| hio-chan | 299.1 ns ±17.1 | 3.3 M/s | 3.3 MB/s |
| flume | 11,849.5 ns ±307.9 | 84.4 K/s | 0.1 MB/s |
| std | 20,233.3 ns ±948.2 | 49.4 K/s | 0 MB/s |
| crossbeam | 497,232.2 ns ±11,367.6 | 2 K/s | 0 MB/s |

#### chan/mpsc2_unbounded

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 98.5 ns ±4.3 | 10.1 M/s | 10.1 MB/s |
| hio-chan | 139.8 ns ±4.6 | 7.2 M/s | 7.2 MB/s |
| flume | 154.5 ns ±1.4 | 6.5 M/s | 6.5 MB/s |
| crossfire | 182.4 ns ±4.4 | 5.5 M/s | 5.5 MB/s |
| std | 361.6 ns ±16.3 | 2.8 M/s | 2.8 MB/s |
| crossbeam | 293,971.9 ns ±32,892.8 | 3.4 K/s | 0 MB/s |

#### chan/mpsc4_b100

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 337.7 ns ±3.1 | 3 M/s | 3 MB/s |
| kanal | 341.5 ns ±7.2 | 2.9 M/s | 2.9 MB/s |
| hio-chan | 438 ns ±23.2 | 2.3 M/s | 2.3 MB/s |
| std | 4,581.6 ns ±2,900.1 | 218.3 K/s | 0.2 MB/s |
| flume | 23,939.5 ns ±202.8 | 41.8 K/s | 0 MB/s |
| crossbeam | 446,814.1 ns ±25,406 | 2.2 K/s | 0 MB/s |

#### chan/mpsc4_unbounded

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 109.5 ns ±8.9 | 9.1 M/s | 9.1 MB/s |
| flume | 143.5 ns ±1.3 | 7 M/s | 7 MB/s |
| hio-chan | 173.9 ns ±21.2 | 5.8 M/s | 5.8 MB/s |
| crossfire | 181.6 ns ±6.9 | 5.5 M/s | 5.5 MB/s |
| std | 18,201.9 ns ±3,936.1 | 54.9 K/s | 0.1 MB/s |
| crossbeam | 110,634.8 ns ±9,921.9 | 9 K/s | 0 MB/s |

#### chan/mpsc8_b100

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 597.5 ns ±6 | 1.7 M/s | 1.7 MB/s |
| kanal | 648.8 ns ±14 | 1.5 M/s | 1.5 MB/s |
| hio-chan | 892.7 ns ±31.4 | 1.1 M/s | 1.1 MB/s |
| flume | 27,174.4 ns ±346.1 | 36.8 K/s | 0 MB/s |
| std | 38,996.8 ns ±902.4 | 25.6 K/s | 0 MB/s |
| crossbeam | 484,754.5 ns ±17,637.1 | 2.1 K/s | 0 MB/s |

#### chan/mpsc8_unbounded

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 99.5 ns ±2 | 10 M/s | 10 MB/s |
| flume | 144.7 ns ±0.8 | 6.9 M/s | 6.9 MB/s |
| hio-chan | 150.7 ns ±3.4 | 6.6 M/s | 6.6 MB/s |
| crossfire | 197.8 ns ±8.4 | 5.1 M/s | 5.1 MB/s |
| crossbeam | 412.2 ns ±21.3 | 2.4 M/s | 2.4 MB/s |
| std | 10,333.7 ns ±682.8 | 96.8 K/s | 0.1 MB/s |

#### chan/multiplex4

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 209.8 ns ±1.2 | 4.8 M/s | 4.8 MB/s |
| hio-chan | 460.3 ns ±37.6 | 2.2 M/s | 2.2 MB/s |

#### chan/oneshot_rt

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 217.4 ns ±0.3 | 4.6 M/s | 4.6 MB/s |
| hio-chan | 277.1 ns ±0.3 | 3.6 M/s | 3.6 MB/s |
| tokio | 316.6 ns ±0.5 | 3.2 M/s | 3.2 MB/s |
| kanal | 885.5 ns ±0.3 | 1.1 M/s | 1.1 MB/s |
| flume | 934.2 ns ±1.9 | 1.1 M/s | 1.1 MB/s |

#### chan/select4_bias

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 476.8 ns ±2.2 | 2.1 M/s | 2.1 MB/s |
| hio-chan | 604.9 ns ±2.2 | 1.7 M/s | 1.7 MB/s |

#### chan/select4_rand

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 437.9 ns ±1.2 | 2.3 M/s | 2.3 MB/s |
| hio-chan | 664.4 ns ±3.8 | 1.5 M/s | 1.5 MB/s |

#### chan/select4_rr

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 358 ns ±0.6 | 2.8 M/s | 2.8 MB/s |
| hio-chan | 659 ns ±3.2 | 1.5 M/s | 1.5 MB/s |

#### chan/spsc_b100

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 416.7 ns ±12.7 | 2.4 M/s | 2.4 MB/s |
| crossfire | 474.6 ns ±39.1 | 2.1 M/s | 2.1 MB/s |
| crossbeam | 478.1 ns ±12.4 | 2.1 M/s | 2.1 MB/s |
| flume | 32,950 ns ±427 | 30.3 K/s | 0 MB/s |
| std | 64,977.4 ns ±1,661.8 | 15.4 K/s | 0 MB/s |
| kanal | 3.7 ms ±528,541 | 0.3 K/s | 0 MB/s |

#### chan/spsc_one

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 9,835.9 ns ±482.6 | 101.7 K/s | 0.1 MB/s |
| crossfire | 23,578 ns ±1,174.1 | 42.4 K/s | 0 MB/s |
| crossbeam | 28,780.8 ns ±871.9 | 34.7 K/s | 0 MB/s |
| flume | 32,719.4 ns ±501.1 | 30.6 K/s | 0 MB/s |
| hio-chan | 32,938.3 ns ±7,197.9 | 30.4 K/s | 0 MB/s |
| std | 64,627.8 ns ±1,006.8 | 15.5 K/s | 0 MB/s |

#### chan/spsc_unbounded

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 204.2 ns ±11.1 | 4.9 M/s | 4.9 MB/s |
| hio-chan | 210.7 ns ±21.8 | 4.7 M/s | 4.7 MB/s |
| crossbeam | 224.3 ns ±14.6 | 4.5 M/s | 4.5 MB/s |
| kanal | 225.6 ns ±86.3 | 4.4 M/s | 4.4 MB/s |
| flume | 34,003.7 ns ±1,149.1 | 29.4 K/s | 0 MB/s |
| std | 66,192.8 ns ±1,346.9 | 15.1 K/s | 0 MB/s |

#### chan/wg10k

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan-inline | 138,397.7 ns ±1,831.2 | 7.2 K/s | - |
| crossfire-inline | 205,509.1 ns ±59.8 | 4.9 K/s | - |
| hio-chan | 654,305.4 ns ±4,142.3 | 1.5 K/s | - |
| crossfire | 663,739 ns ±1,621.9 | 1.5 K/s | - |

#### fs/open_close

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 8,320.4 ns ±175.3 | 120.2 K/s | - |
| tokio | 61,027.9 ns ±102.3 | 16.4 K/s | - |

#### fs/rand_read_4k

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 7,611.9 ns ±347.6 | 131.4 K/s | 538.1 MB/s |
| tokio | 104,903.3 ns ±564.3 | 9.5 K/s | 39 MB/s |

#### fs/seq_read_1m

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 45.5 ms ±186,406 | 0 K/s | 1.5 GB/s |
| tokio | 64.5 ms ±288,594 | 0 K/s | 1 GB/s |

#### fs/seq_write_1m

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 81.1 ms ±508,750 | 0 K/s | 827 MB/s |
| tokio | 108.4 ms ±2,665,104 | 0 K/s | 618.8 MB/s |

#### fs/writev_batch

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 10,199.7 ns ±95.4 | 98 K/s | 1.6 GB/s |

#### mock/chaos_echo_4k

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| mock | 16,753.4 ns ±22.7 | 59.7 K/s | 244.5 MB/s |

#### mock/tcp_echo_4k

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| mock | 13,769.7 ns ±19.7 | 72.6 K/s | 297.5 MB/s |

#### mock/wake_storm

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| mock | 105.8 ns ±0.1 | 9.4 M/s | - |

#### net/tcp_conn_rate

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 515,234.4 ns ±3,104.7 | 1.9 K/s | - |
| tokio | 547,096.2 ns ±971.2 | 1.8 K/s | - |

#### net/tcp_echo_64b

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| tokio | 103,266.8 ns ±90.1 | 9.7 K/s | - |
| std | 110,296.7 ns ±559.6 | 9.1 K/s | - |

#### net/tcp_pipe_64k

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 94.4 ms ±1,212,135 | 0 K/s | 710.8 MB/s |
| tokio | 95.2 ms ±1,017,083 | 0 K/s | 704.8 MB/s |

#### net/udp_pingpong

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| tokio | 97,032.5 ns ±219 | 10.3 K/s | - |
| std | 101,396.6 ns ±216 | 9.9 K/s | - |

#### net/uds_echo_64k

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| tokio | 44.8 ms ±304,531 | 0 K/s | 1.5 GB/s |
| std | 48.2 ms ±384,010 | 0 K/s | 1.4 GB/s |

#### slab/insert_remove

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| slab | 9.4 ns ±0.1 | 106.8 M/s | - |
| hio-ready | 14.4 ns ±0.1 | 69.4 M/s | - |

#### slab/lookup_hot

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| slab | 6.4 ns ±0.1 | 156.9 M/s | - |
| hio-ready | 11.2 ns ±0.1 | 89.5 M/s | - |

#### slab/ready_mark

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-ready | 11 ns ±0.1 | 91.2 M/s | - |

#### spawn/done

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 552.1 ns ±2.8 | 1.8 M/s | - |
| tokio-ct | 1,236.1 ns ±1.7 | 809 K/s | - |
| tokio-mt | 2,277 ns ±56.9 | 439.2 K/s | - |
| smol | 3,733.8 ns ±119.1 | 267.8 K/s | - |

#### spawn/yield_rt

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 98.5 ns ±0.7 | 10.2 M/s | - |
| tokio-mt | 408.2 ns ±35.3 | 2.4 M/s | - |
| smol | 739.8 ns ±51.7 | 1.4 M/s | - |
| tokio-ct | 2,742.6 ns ±7.3 | 364.6 K/s | - |

#### sync/gate_round

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 1.7 ns ±0 | 577.6 M/s | - |

#### sync/mpsc_pair

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 79 ns ±0.2 | 12.7 M/s | 7,540.4 GB/s |
| tokio-ct | 292 ns ±0.4 | 3.4 M/s | 532.2 GB/s |

#### sync/mutex_lock

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 22.1 ns ±0.1 | 45.2 M/s | - |
| tokio-ct | 168.1 ns ±0.4 | 5.9 M/s | - |

#### sync/notify_pingpong

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 350.4 ns ±0.7 | 2.9 M/s | 2.9 MB/s |
| tokio-ct | 934.8 ns ±1.2 | 1.1 M/s | 1.1 MB/s |

#### sync/oneshot_rt

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 188.7 ns ±0.2 | 5.3 M/s | 1,389 GB/s |
| tokio-ct | 315.3 ns ±0.3 | 3.2 M/s | 474.6 GB/s |

#### sync/sem_round

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 37.4 ns ±0.1 | 26.7 M/s | - |
| tokio-ct | 166.2 ns ±0.2 | 6 M/s | - |

#### timer/arm_cancel

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 128.6 ns ±0.4 | 7.8 M/s | - |
| tokio-mt | 1,903.8 ns ±58.7 | 525.3 K/s | - |
| smol | 3,391.6 ns ±613.9 | 294.8 K/s | - |
| tokio-ct | 3,799.2 ns ±529 | 263.2 K/s | - |

#### timer/fire_batch

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 1.4 ms ±4,341.1 | 0.7 K/s | - |
| tokio-ct | 5.5 ms ±322,092.5 | 0.2 K/s | - |

### local (macos/aarch64, 12 core)

Impronta digitale `f44a7bc28e6996db`

#### buf/alloc_free_1m

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-pool | 1.8 ns ±0 | 555.8 M/s | 582,840.7 GB/s |
| hio-local | 101.6 ns ±0.4 | 9.8 M/s | 10,323.1 GB/s |
| vec | 101.7 ns ±0.6 | 9.8 M/s | 10,311 GB/s |
| bytes | 102.5 ns ±0.5 | 9.8 M/s | 10,228.2 GB/s |
| hio-aligned | 103.3 ns ±0.3 | 9.7 M/s | 10,146.5 GB/s |

#### buf/alloc_free_4k

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-pool | 10.6 ns ±0.1 | 94.5 M/s | 387.1 GB/s |
| hio-local | 15.3 ns ±0 | 65.4 M/s | 268 GB/s |
| bytes | 16 ns ±0.1 | 62.7 M/s | 256.7 GB/s |
| vec | 17.4 ns ±0.1 | 57.6 M/s | 235.9 GB/s |
| hio-aligned | 22.7 ns ±0.1 | 44.1 M/s | 180.5 GB/s |

#### buf/alloc_free_64b

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-pool | 11.1 ns ±0.1 | 90.2 M/s | 5.8 GB/s |
| vec | 16.9 ns ±0 | 59.2 M/s | 3.8 GB/s |
| hio-local | 17.2 ns ±0.3 | 58.2 M/s | 3.7 GB/s |
| bytes | 18 ns ±0.1 | 55.7 M/s | 3.6 GB/s |
| hio-aligned | 22.7 ns ±0.1 | 44 M/s | 2.8 GB/s |

#### buf/alloc_free_64k

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-pool | 10.6 ns ±0.1 | 94.1 M/s | 6,167.5 GB/s |
| hio-local | 96.4 ns ±0.5 | 10.4 M/s | 679.7 GB/s |
| hio-aligned | 100.8 ns ±0.5 | 9.9 M/s | 650.4 GB/s |
| bytes | 103.3 ns ±3.2 | 9.7 M/s | 634.3 GB/s |
| vec | 106.8 ns ±1.7 | 9.4 M/s | 613.6 GB/s |

#### buf/clone_handle

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-local | 4 ns ±0 | 251.3 M/s | 1,029.2 GB/s |
| bytes | 4.1 ns ±0 | 245 M/s | 1,003.5 GB/s |
| vec | 68.4 ns ±2.6 | 14.6 M/s | 59.9 GB/s |

#### buf/fill

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| bytes | 43.9 ns ±1.2 | 22.8 M/s | 93.2 GB/s |
| vec | 44.6 ns ±3.1 | 22.4 M/s | 91.9 GB/s |
| hio-local | 45.6 ns ±1.3 | 21.9 M/s | 89.8 GB/s |

#### buf/split_view

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-local | 3.9 ns ±0 | 258.3 M/s | 793.6 GB/s |
| bytes | 4.8 ns ±0.2 | 209.1 M/s | 642.2 GB/s |

#### chan/async_spsc_b100

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 13 ns ±0.2 | 76.7 M/s | 76.7 MB/s |
| crossfire | 14.9 ns ±0.1 | 67.3 M/s | 67.3 MB/s |
| kanal | 23.5 ns ±0.3 | 42.6 M/s | 42.6 MB/s |
| flume | 29.9 ns ±0.1 | 33.5 M/s | 33.5 MB/s |
| async-channel | 44.3 ns ±0.3 | 22.6 M/s | 22.6 MB/s |

#### chan/mpmc16_b100

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 34.9 ns ±1.4 | 28.7 M/s | 28.7 MB/s |
| crossbeam | 47.2 ns ±0.8 | 21.2 M/s | 21.2 MB/s |
| crossfire | 76.9 ns ±9.1 | 13 M/s | 13 MB/s |
| kanal | 131.8 ns ±6.8 | 7.6 M/s | 7.6 MB/s |
| flume | 476.8 ns ±24.6 | 2.1 M/s | 2.1 MB/s |

#### chan/mpmc16_unbounded

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossbeam | 18.4 ns ±0.3 | 54.2 M/s | 54.2 MB/s |
| crossfire | 23 ns ±1.3 | 43.5 M/s | 43.5 MB/s |
| kanal | 24.4 ns ±3.9 | 41 M/s | 41 MB/s |
| hio-chan | 25.8 ns ±1 | 38.7 M/s | 38.7 MB/s |
| flume | 79.4 ns ±9.5 | 12.6 M/s | 12.6 MB/s |

#### chan/mpmc2_b100

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 18.4 ns ±1.4 | 54.3 M/s | 54.3 MB/s |
| crossbeam | 41.9 ns ±4.1 | 23.9 M/s | 23.9 MB/s |
| crossfire | 50 ns ±0.8 | 20 M/s | 20 MB/s |
| kanal | 100.7 ns ±3.3 | 9.9 M/s | 9.9 MB/s |
| flume | 173.4 ns ±6.1 | 5.8 M/s | 5.8 MB/s |

#### chan/mpmc2_unbounded

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 12.7 ns ±0.5 | 78.8 M/s | 78.8 MB/s |
| crossbeam | 13.5 ns ±1.1 | 74.1 M/s | 74.1 MB/s |
| hio-chan | 15.9 ns ±0.5 | 63.1 M/s | 63.1 MB/s |
| crossfire | 17.3 ns ±1.4 | 57.8 M/s | 57.8 MB/s |
| flume | 58.3 ns ±0.7 | 17.2 M/s | 17.2 MB/s |

#### chan/mpmc4_b100

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 24.4 ns ±1.5 | 41 M/s | 41 MB/s |
| crossbeam | 50.6 ns ±1.6 | 19.8 M/s | 19.8 MB/s |
| crossfire | 81.8 ns ±3.3 | 12.2 M/s | 12.2 MB/s |
| kanal | 109.1 ns ±7.9 | 9.2 M/s | 9.2 MB/s |
| flume | 306.6 ns ±11.4 | 3.3 M/s | 3.3 MB/s |

#### chan/mpmc4_unbounded

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 13.2 ns ±0.4 | 75.5 M/s | 75.5 MB/s |
| crossbeam | 14 ns ±1 | 71.5 M/s | 71.5 MB/s |
| crossfire | 15.8 ns ±0.3 | 63.3 M/s | 63.3 MB/s |
| hio-chan | 23.1 ns ±1.5 | 43.3 M/s | 43.3 MB/s |
| flume | 51.6 ns ±0.9 | 19.4 M/s | 19.4 MB/s |

#### chan/mpmc8_b100

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 28.2 ns ±2 | 35.5 M/s | 35.5 MB/s |
| crossbeam | 49.2 ns ±0.8 | 20.3 M/s | 20.3 MB/s |
| crossfire | 80.5 ns ±18.4 | 12.4 M/s | 12.4 MB/s |
| kanal | 117 ns ±9.5 | 8.5 M/s | 8.5 MB/s |
| flume | 345.4 ns ±17.1 | 2.9 M/s | 2.9 MB/s |

#### chan/mpmc8_unbounded

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 14.5 ns ±0.3 | 69 M/s | 69 MB/s |
| crossbeam | 16.2 ns ±0.5 | 61.7 M/s | 61.7 MB/s |
| crossfire | 20.3 ns ±1.6 | 49.2 M/s | 49.2 MB/s |
| hio-chan | 25.3 ns ±1 | 39.5 M/s | 39.5 MB/s |
| flume | 52.9 ns ±3.9 | 18.9 M/s | 18.9 MB/s |

#### chan/mpsc16_b100

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 45.6 ns ±3.5 | 21.9 M/s | 21.9 MB/s |
| crossbeam | 80.2 ns ±7.1 | 12.5 M/s | 12.5 MB/s |
| crossfire | 104.1 ns ±10.6 | 9.6 M/s | 9.6 MB/s |
| kanal | 534.6 ns ±63.5 | 1.9 M/s | 1.9 MB/s |
| std | 2,425.3 ns ±452.4 | 412.3 K/s | 0.4 MB/s |
| flume | 4,488.4 ns ±759.4 | 222.8 K/s | 0.2 MB/s |

#### chan/mpsc16_unbounded

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 12.4 ns ±0.5 | 80.9 M/s | 80.9 MB/s |
| crossfire | 25.2 ns ±3.1 | 39.6 M/s | 39.6 MB/s |
| crossbeam | 33.5 ns ±3.9 | 29.8 M/s | 29.8 MB/s |
| flume | 35.4 ns ±1.1 | 28.2 M/s | 28.2 MB/s |
| hio-chan | 36.6 ns ±3.9 | 27.3 M/s | 27.3 MB/s |
| std | 96.7 ns ±7 | 10.3 M/s | 10.3 MB/s |

#### chan/mpsc1_b100

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 16.8 ns ±3 | 59.6 M/s | 59.6 MB/s |
| crossbeam | 35.1 ns ±2.2 | 28.4 M/s | 28.4 MB/s |
| crossfire | 49.7 ns ±1.7 | 20.1 M/s | 20.1 MB/s |
| std | 53.4 ns ±5.2 | 18.7 M/s | 18.7 MB/s |
| flume | 63 ns ±0.5 | 15.9 M/s | 15.9 MB/s |
| kanal | 98.7 ns ±6 | 10.1 M/s | 10.1 MB/s |

#### chan/mpsc1_unbounded

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 10 ns ±0.3 | 100 M/s | 100 MB/s |
| crossbeam | 10.1 ns ±0.6 | 99.1 M/s | 99.1 MB/s |
| kanal | 10.8 ns ±0.4 | 92.7 M/s | 92.7 MB/s |
| crossfire | 11.6 ns ±0.5 | 86.2 M/s | 86.2 MB/s |
| hio-chan | 27.3 ns ±2.6 | 36.6 M/s | 36.6 MB/s |
| flume | 29 ns ±0.4 | 34.4 M/s | 34.4 MB/s |

#### chan/mpsc2_b100

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 17.1 ns ±0.4 | 58.4 M/s | 58.4 MB/s |
| std | 47.6 ns ±1.5 | 21 M/s | 21 MB/s |
| crossbeam | 48.8 ns ±3.4 | 20.5 M/s | 20.5 MB/s |
| crossfire | 89.8 ns ±3.9 | 11.1 M/s | 11.1 MB/s |
| flume | 94.5 ns ±0.9 | 10.6 M/s | 10.6 MB/s |
| kanal | 111.7 ns ±5.3 | 9 M/s | 9 MB/s |

#### chan/mpsc2_unbounded

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 10.9 ns ±0.2 | 91.8 M/s | 91.8 MB/s |
| crossbeam | 12.9 ns ±1.3 | 77.7 M/s | 77.7 MB/s |
| crossfire | 18 ns ±1.6 | 55.5 M/s | 55.5 MB/s |
| hio-chan | 26.9 ns ±1.8 | 37.2 M/s | 37.2 MB/s |
| std | 40.7 ns ±1 | 24.6 M/s | 24.6 MB/s |
| flume | 50.2 ns ±0.5 | 19.9 M/s | 19.9 MB/s |

#### chan/mpsc4_b100

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 19.8 ns ±0.6 | 50.6 M/s | 50.6 MB/s |
| crossbeam | 74.2 ns ±2.5 | 13.5 M/s | 13.5 MB/s |
| crossfire | 110.5 ns ±6.6 | 9 M/s | 9 MB/s |
| std | 117.3 ns ±2.2 | 8.5 M/s | 8.5 MB/s |
| kanal | 171.5 ns ±25.2 | 5.8 M/s | 5.8 MB/s |
| flume | 266.5 ns ±6.4 | 3.8 M/s | 3.8 MB/s |

#### chan/mpsc4_unbounded

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 11.2 ns ±0.2 | 89.7 M/s | 89.7 MB/s |
| crossbeam | 24.8 ns ±1.8 | 40.3 M/s | 40.3 MB/s |
| crossfire | 24.9 ns ±3.5 | 40.2 M/s | 40.2 MB/s |
| hio-chan | 28.4 ns ±0.8 | 35.2 M/s | 35.2 MB/s |
| flume | 48.1 ns ±0.4 | 20.8 M/s | 20.8 MB/s |
| std | 78.4 ns ±2.4 | 12.8 M/s | 12.8 MB/s |

#### chan/mpsc8_b100

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 34.4 ns ±1.4 | 29.1 M/s | 29.1 MB/s |
| crossbeam | 75.8 ns ±6.1 | 13.2 M/s | 13.2 MB/s |
| crossfire | 119.1 ns ±6 | 8.4 M/s | 8.4 MB/s |
| kanal | 295.9 ns ±32.3 | 3.4 M/s | 3.4 MB/s |
| std | 832.9 ns ±72.3 | 1.2 M/s | 1.2 MB/s |
| flume | 1,367.1 ns ±58.9 | 731.5 K/s | 0.7 MB/s |

#### chan/mpsc8_unbounded

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| kanal | 12.1 ns ±0.5 | 82.7 M/s | 82.7 MB/s |
| crossfire | 20.3 ns ±2.1 | 49.3 M/s | 49.3 MB/s |
| crossbeam | 35.4 ns ±2.1 | 28.2 M/s | 28.2 MB/s |
| hio-chan | 37.2 ns ±3 | 26.9 M/s | 26.9 MB/s |
| flume | 37.4 ns ±1.1 | 26.7 M/s | 26.7 MB/s |
| std | 97.9 ns ±3.7 | 10.2 M/s | 10.2 MB/s |

#### chan/multiplex4

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 9.1 ns ±0.6 | 109.8 M/s | 109.8 MB/s |
| hio-chan | 21 ns ±0.5 | 47.5 M/s | 47.5 MB/s |

#### chan/oneshot_rt

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 21.7 ns ±0.2 | 46 M/s | 46 MB/s |
| crossfire | 26.3 ns ±1 | 38 M/s | 38 MB/s |
| kanal | 85.7 ns ±1.2 | 11.7 M/s | 11.7 MB/s |
| flume | 130 ns ±2.9 | 7.7 M/s | 7.7 MB/s |
| tokio | 131.1 ns ±0.8 | 7.6 M/s | 7.6 MB/s |

#### chan/select4_bias

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 18.2 ns ±1.2 | 54.9 M/s | 54.9 MB/s |
| crossfire | 49.2 ns ±1.8 | 20.3 M/s | 20.3 MB/s |

#### chan/select4_rand

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 43 ns ±1.3 | 23.3 M/s | 23.3 MB/s |
| hio-chan | 51.8 ns ±2.7 | 19.3 M/s | 19.3 MB/s |

#### chan/select4_rr

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire | 47.8 ns ±3.5 | 20.9 M/s | 20.9 MB/s |
| hio-chan | 58.9 ns ±2.7 | 17 M/s | 17 MB/s |

#### chan/spsc_b100

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 8 ns ±0.4 | 125.1 M/s | 125.1 MB/s |
| crossfire | 15.8 ns ±0.9 | 63.5 M/s | 63.5 MB/s |
| crossbeam | 26.7 ns ±1.7 | 37.5 M/s | 37.5 MB/s |
| std | 57.1 ns ±3 | 17.5 M/s | 17.5 MB/s |
| flume | 64.8 ns ±2.8 | 15.4 M/s | 15.4 MB/s |
| kanal | 119.9 ns ±12 | 8.3 M/s | 8.3 MB/s |

#### chan/spsc_one

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 124.7 ns ±5.7 | 8 M/s | 8 MB/s |
| crossfire | 128 ns ±4.1 | 7.8 M/s | 7.8 MB/s |
| kanal | 195.8 ns ±8.7 | 5.1 M/s | 5.1 MB/s |
| crossbeam | 202.9 ns ±31.8 | 4.9 M/s | 4.9 MB/s |
| flume | 1,884.8 ns ±168.6 | 530.6 K/s | 0.5 MB/s |
| std | 3,757.7 ns ±77.9 | 266.1 K/s | 0.3 MB/s |

#### chan/spsc_unbounded

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-chan | 9.2 ns ±0.3 | 108.8 M/s | 108.8 MB/s |
| std | 11.2 ns ±0.3 | 89.6 M/s | 89.6 MB/s |
| kanal | 11.5 ns ±0.6 | 87 M/s | 87 MB/s |
| crossbeam | 12.1 ns ±0.7 | 82.7 M/s | 82.7 MB/s |
| crossfire | 15.1 ns ±0.5 | 66.4 M/s | 66.4 MB/s |
| flume | 29.8 ns ±0.4 | 33.5 M/s | 33.5 MB/s |

#### chan/wg10k

| Implementazione | Tempo per operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| crossfire-inline | 39,057.6 ns ±157.9 | 25.6 K/s | - |
| hio-chan-inline | 39,458.4 ns ±273.7 | 25.3 K/s | - |
| hio-chan | 59,253.2 ns ±175.6 | 16.9 K/s | - |
| crossfire | 61,720.2 ns ±378.8 | 16.2 K/s | - |

#### fs/direct_rand_4k

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 9,307 ns ±172.2 | 107.4 K/s | 440.1 MB/s |

#### fs/open_close

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 7,463 ns ±84.2 | 134 K/s | - |
| tokio | 18,926.9 ns ±365 | 52.8 K/s | - |
| compio | 19,889.2 ns ±1,074.5 | 50.3 K/s | - |
| hio | 26,985.2 ns ±725.8 | 37.1 K/s | - |

#### fs/rand_read_4k

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 1,073.6 ns ±20.8 | 931.5 K/s | 3.8 GB/s |
| compio | 7,940 ns ±339.3 | 125.9 K/s | 515.9 MB/s |
| hio | 10,089.7 ns ±392.8 | 99.1 K/s | 406 MB/s |
| tokio | 15,618.1 ns ±326.9 | 64 K/s | 262.3 MB/s |

#### fs/seq_read_1m

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 4 ms ±66,251 | 0.3 K/s | 16.9 GB/s |
| compio | 5.4 ms ±171,584 | 0.2 K/s | 12.5 GB/s |
| hio | 5.6 ms ±120,292 | 0.2 K/s | 11.9 GB/s |
| tokio | 6.6 ms ±292,749 | 0.2 K/s | 10.1 GB/s |

#### fs/seq_write_1m

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| tokio | 9.1 ms ±448,917 | 0.1 K/s | 7.4 GB/s |
| std | 9.1 ms ±37,041 | 0.1 K/s | 7.4 GB/s |
| hio | 9.3 ms ±106,500 | 0.1 K/s | 7.2 GB/s |
| compio | 9.8 ms ±282,875 | 0.1 K/s | 6.8 GB/s |

#### fs/writev_batch

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 2,244.6 ns ±72.4 | 445.5 K/s | 7.3 GB/s |
| hio | 10,899.7 ns ±358.3 | 91.7 K/s | 1.5 GB/s |

#### mock/chaos_echo_4k

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| mock | 2,442 ns ±28.1 | 409.5 K/s | 1.7 GB/s |

#### mock/tcp_echo_4k

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| mock | 2,165.6 ns ±24.7 | 461.8 K/s | 1.9 GB/s |

#### mock/wake_storm

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| mock | 4 ns ±0 | 252.4 M/s | - |

#### net/tcp_conn_rate

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 81,930.1 ns ±1,876.7 | 12.2 K/s | - |
| tokio | 98,625.7 ns ±3,283.7 | 10.1 K/s | - |
| hio | 100,298.6 ns ±5,470.3 | 10 K/s | - |
| compio | 109,869.8 ns ±2,308.3 | 9.1 K/s | - |

#### net/tcp_echo_64b

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 24,951.2 ns ±563.4 | 40.1 K/s | - |
| tokio | 26,382.2 ns ±937.2 | 37.9 K/s | - |
| hio | 27,080.9 ns ±1,303.1 | 36.9 K/s | - |
| compio | 31,404 ns ±706.1 | 31.8 K/s | - |

#### net/tcp_pipe_64k

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| tokio | 13.6 ms ±805,000 | 0.1 K/s | 4.9 GB/s |
| hio | 14.5 ms ±2,102,333 | 0.1 K/s | 4.6 GB/s |
| std | 17.1 ms ±997,125 | 0.1 K/s | 3.9 GB/s |
| compio | 21.3 ms ±1,263,166 | 0 K/s | 3.1 GB/s |

#### net/udp_pingpong

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| std | 28,894.9 ns ±630.8 | 34.6 K/s | - |
| hio | 34,753.7 ns ±772.5 | 28.8 K/s | - |
| tokio | 35,377.4 ns ±422.3 | 28.3 K/s | - |
| compio | 35,501 ns ±687.9 | 28.2 K/s | - |

#### net/uds_echo_64k

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| tokio | 17.5 ms ±252,291 | 0.1 K/s | 3.8 GB/s |
| hio | 19.2 ms ±123,541 | 0.1 K/s | 3.5 GB/s |
| std | 47.3 ms ±1,622,375 | 0 K/s | 1.4 GB/s |

#### req/http_keepalive

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-req | 33,946.9 ns ±1,551.2 | 29.5 K/s | - |
| reqwest | 60,384.2 ns ±4,477.8 | 16.6 K/s | - |

#### req/https_keepalive

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-req | 27,946.1 ns ±1,344.1 | 35.8 K/s | - |
| reqwest | 45,827.4 ns ±705.3 | 21.8 K/s | - |

#### slab/insert_remove

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| slab | 1.7 ns ±0 | 588.2 M/s | - |
| hio-ready | 1.9 ns ±0 | 515.3 M/s | - |

#### slab/lookup_hot

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| slab | 0.6 ns ±0 | 1,628.2 M/s | - |
| hio-ready | 0.8 ns ±0 | 1,303.6 M/s | - |

#### slab/ready_mark

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio-ready | 2 ns ±0 | 505.9 M/s | - |

#### spawn/done

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 73.6 ns ±0.4 | 13.6 M/s | - |
| tokio-mt | 116.2 ns ±1.3 | 8.6 M/s | - |
| smol | 234.9 ns ±7.5 | 4.3 M/s | - |
| tokio-ct | 554.1 ns ±7.6 | 1.8 M/s | - |
| compio | 12,928.7 ns ±184.2 | 77.3 K/s | - |

#### spawn/yield_rt

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 13.7 ns ±0.1 | 72.9 M/s | - |
| tokio-mt | 31.1 ns ±0.1 | 32.2 M/s | - |
| smol | 35.2 ns ±0.2 | 28.4 M/s | - |
| tokio-ct | 12,998.3 ns ±54.9 | 76.9 K/s | - |
| compio | 14,249.2 ns ±87.8 | 70.2 K/s | - |

#### sync/gate_round

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 0.3 ns ±0 | 3,233.4 M/s | - |

#### sync/mpsc_pair

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 7.8 ns ±0 | 128.4 M/s | 775,094.6 GB/s |
| tokio-ct | 141.5 ns ±2 | 7.1 M/s | 1,290.4 GB/s |

#### sync/mutex_lock

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 2.7 ns ±0 | 369.3 M/s | - |
| tokio-ct | 121.8 ns ±1 | 8.2 M/s | - |

#### sync/notify_pingpong

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 47.8 ns ±0.2 | 20.9 M/s | 20.9 MB/s |
| tokio-ct | 541.1 ns ±2.9 | 1.8 M/s | 1.8 MB/s |

#### sync/oneshot_rt

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 21.8 ns ±0.3 | 45.9 M/s | 52,419.1 GB/s |
| tokio-ct | 126.4 ns ±1.4 | 7.9 M/s | 1,620 GB/s |

#### sync/sem_round

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 4.3 ns ±0.1 | 233.4 M/s | - |
| tokio-ct | 119.6 ns ±1.4 | 8.4 M/s | - |

#### timer/arm_cancel

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 11.2 ns ±0 | 89.3 M/s | - |
| compio | 43.3 ns ±2 | 23.1 M/s | - |
| smol | 90.7 ns ±1 | 11 M/s | - |
| tokio-mt | 96.5 ns ±1.4 | 10.4 M/s | - |
| tokio-ct | 249.8 ns ±2.2 | 4 M/s | - |

#### timer/fire_batch

| Implementazione | Tempo per singola operazione | Throughput | Larghezza di banda |
|---|---|---|---|
| hio | 95,185.6 ns ±249.9 | 10.5 K/s | - |
| tokio-ct | 715,266 ns ±4,934.2 | 1.4 K/s | - |