## 性能评测

11 台主机真机原生编译评测，参与对比的库与运行时见明细章节。全部 103 个可对比场景的几何平均加速比为 ×1.4，按类别汇总如下；每个场景只计一次，避免场景多的类别压过其他类别。

### 几何平均概述

| 类别 | 场景数 | 几何平均加速比 |
| --- | ---: | ---: |
| 全部 | 103 | 1.4 |
| sync | 7 | 6.6 |
| dns | 5 | 4.4 |
| timer | 3 | 3.8 |
| signal | 2 | 3 |
| spawn | 7 | 2.6 |
| queue | 9 | 1.5 |
| buf | 7 | 1.4 |
| tls | 4 | 1.1 |
| fs | 5 | 1.1 |
| net | 8 | 1 |
| chan | 36 | 1 |
| req | 4 | 1 |
| slab | 6 | 0.6 |

### 平台分档

#### Linux x86_64（5 台主机）

| 类别 | 场景数 | 几何平均加速比 |
| --- | ---: | ---: |
| 全部 | 103 | 1.3 |
| sync | 7 | 4.6 |
| dns | 5 | 3.5 |
| timer | 3 | 3 |
| signal | 2 | 2.4 |
| spawn | 7 | 2.1 |
| buf | 7 | 1.5 |
| queue | 9 | 1.4 |
| tls | 4 | 1.1 |
| fs | 5 | 1 |
| req | 4 | 0.9 |
| chan | 36 | 0.9 |
| net | 8 | 0.8 |
| slab | 6 | 0.6 |

#### Linux aarch64（2 台主机）

| 类别 | 场景数 | 几何平均加速比 |
| --- | ---: | ---: |
| 全部 | 99 | 1.3 |
| timer | 3 | 6.6 |
| sync | 7 | 5.2 |
| dns | 5 | 3.3 |
| signal | 1 | 2.7 |
| spawn | 5 | 2.6 |
| buf | 7 | 1.5 |
| queue | 9 | 1.3 |
| fs | 5 | 1 |
| net | 7 | 1 |
| chan | 36 | 1 |
| req | 4 | 0.9 |
| tls | 4 | 0.9 |
| slab | 6 | 0.7 |

#### macOS aarch64（2 台主机）

| 类别 | 场景数 | 几何平均加速比 |
| --- | ---: | ---: |
| 全部 | 103 | 1.7 |
| sync | 7 | 23.1 |
| signal | 2 | 6.1 |
| dns | 5 | 6 |
| timer | 3 | 3.4 |
| spawn | 7 | 3.3 |
| queue | 9 | 1.5 |
| chan | 36 | 1.2 |
| net | 8 | 1.1 |
| buf | 7 | 1 |
| fs | 5 | 1 |
| req | 4 | 1 |
| tls | 4 | 1 |
| slab | 6 | 0.6 |

#### Windows x86_64（1 台主机）

| 类别 | 场景数 | 几何平均加速比 |
| --- | ---: | ---: |
| 全部 | 97 | 1.7 |
| dns | 5 | 9 |
| sync | 7 | 6.3 |
| timer | 3 | 4.2 |
| tls | 4 | 2.8 |
| spawn | 5 | 2.5 |
| queue | 9 | 1.9 |
| buf | 7 | 1.6 |
| chan | 36 | 1.2 |
| net | 6 | 1.1 |
| req | 4 | 1.1 |
| fs | 5 | 1.1 |
| slab | 6 | 0.8 |

#### Windows aarch64（1 台主机）

| 类别 | 场景数 | 几何平均加速比 |
| --- | ---: | ---: |
| 全部 | 97 | 1.6 |
| dns | 5 | 7 |
| sync | 7 | 5.2 |
| spawn | 5 | 5.1 |
| timer | 3 | 3.8 |
| queue | 9 | 1.6 |
| buf | 7 | 1.5 |
| fs | 5 | 1.3 |
| net | 6 | 1.2 |
| chan | 36 | 1.2 |
| req | 4 | 1.2 |
| tls | 4 | 1 |
| slab | 6 | 0.7 |

### 场景汇总

下表列出每个场景中最快的 hio 实现与最优竞品。加速比按公平性分组计算：只有页缓存模式（buffered / direct）、运行时线程数与硬件档位（preset、页大小、轮询策略、NAPI、环深度、阻塞池）全部相同的行才进入同一组，禁止跨组求平均。跨主机合并时，耗时取各主机中位数的几何平均，实现名保留各主机上实际胜出的库；耗时与加速比单位同上表。

| 场景 | 分组 | hio 实现 | 最优竞品 | hio 中位耗时 | 竞品中位耗时 | 加速比 |
| --- | --- | --- | --- | ---: | ---: | ---: |
| dns/singleflight_64 | buffered / t1 / p:balanced interrupt | hio | tokio-udp | 210,524.4 | 3,507,847.6 | 16.7 |
| dns/codec_encode_query | buffered / t0 / p:legacy | hio | hickory | 45.9 | 723.5 | 15.8 |
| timer/fire_batch_virtual | buffered / t1 / p:legacy | hio | tokio-ct | 63,115.4 | 757,280.2 | 12 |
| sync/mutex_lock | buffered / t1 / p:legacy | hio | tokio-ct | 7.2 | 82.1 | 11.4 |
| sync/rwlock_write | buffered / t1 / p:legacy | hio | tokio-ct | 6.9 | 78.3 | 11.3 |
| sync/rwlock_read | buffered / t1 / p:legacy | hio | tokio-ct | 7.9 | 77.1 | 9.8 |
| sync/sem_round | buffered / t1 / p:legacy | hio | tokio-ct | 10.6 | 82.4 | 7.8 |
| sync/mpsc_pair | buffered / t1 / p:legacy | hio | tokio-ct | 22.9 | 143 | 6.2 |
| queue/spsc_seg_round | buffered / t0 / p:legacy | hio-spsc-seg | crossbeam-seg | 7 | 42.9 | 6.1 |
| dns/codec_decode_reply_a4 | buffered / t0 / p:legacy | hio | hickory | 175.5 | 982.8 | 5.6 |
| queue/one_round | buffered / t0 / p:legacy | hio-one | crossbeam | 5 | 20.5 | 4.1 |
| buf/split_view | buffered / t0 / p:legacy | hio-local | bytes | 5.5 | 22 | 4 |
| sync/notify_pingpong | buffered / t1 / p:legacy | hio | tokio-ct | 100 | 391.8 | 3.9 |
| timer/arm_cancel | buffered / t1 / p:legacy | hio | compio/smol | 38.1 | 142.9 | 3.8 |
| spawn/blocking_batch64 | buffered / t1 / p:legacy | hio | tokio | 126,064.4 | 463,424 | 3.7 |
| spawn/blocking_batch64 | buffered / t1 / p:balanced interrupt | hio | tokio | 326,070.1 | 1,152,940.4 | 3.5 |
| spawn/done | buffered / t1 / p:legacy | hio | tokio-ct/monoio/compio/smol | 90.2 | 318.6 | 3.5 |
| buf/clone_handle | buffered / t0 / p:legacy | hio-local | bytes | 5.9 | 20.2 | 3.4 |
| signal/recv_one | buffered / t1 / p:legacy | hio | tokio | 1,194.4 | 3,766.2 | 3.2 |
| queue/spsc_seg_xthread | buffered / t0 / p:legacy | hio-spsc-seg | crossbeam-seg | 947,440 | 2,941,366 | 3.1 |
| signal/recv_one | buffered / t1 / p:balanced interrupt | hio | tokio | 2,459.3 | 7,197.6 | 2.9 |
| chan/rt_oneshot | buffered / t1 / p:legacy | hio-chan | tokio | 190.2 | 513.5 | 2.7 |
| spawn/yield_rt | buffered / t1 / p:legacy | hio | smol/compio | 33.3 | 76.9 | 2.3 |
| spawn/many_batch | buffered / t1 / p:legacy | hio | monoio/compio/smol | 4,234.9 | 9,487.7 | 2.2 |
| sync/oneshot_rt | buffered / t1 / p:legacy | hio | tokio-ct | 49.3 | 109.7 | 2.2 |
| chan/rt_multiplex4 | buffered / t1 / p:legacy | hio-chan | kanal/tokio | 39.4 | 82.4 | 2.1 |
| spawn/blocking_round | buffered / t1 / p:balanced interrupt | hio | tokio | 24,311.8 | 48,575.8 | 2 |
| chan/spsc_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 17 | 28.6 | 1.7 |
| dns/local_udp_query | buffered / t1 / p:balanced interrupt | hio | tokio-udp | 77,812.7 | 130,843 | 1.7 |
| net/tcp_echo_multi_64 | buffered / t1 / p:balanced interrupt | hio | tokio | 341,455.7 | 544,495.2 | 1.6 |
| spawn/blocking_round | buffered / t1 / p:legacy | hio | tokio | 11,407.3 | 17,928.3 | 1.6 |
| chan/mpsc16_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/crossfire | 23.8 | 33.7 | 1.4 |
| chan/mpsc4_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 23.3 | 28.5 | 1.2 |
| net/udp_batch_64 | buffered / t1 / p:balanced interrupt | hio | monoio/tokio/smol/compio | 795,104 | 971,068 | 1.2 |
| chan/mpsc8_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 26.5 | 32.2 | 1.2 |
| fs/writev_batch | buffered / t1 / p:balanced interrupt | hio | compio | 24,347.4 | 29,563.7 | 1.2 |
| tls/handshake_resume | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 882,133.4 | 1,060,366.1 | 1.2 |
| chan/rt_mpsc4_b100 | buffered / t1 / p:legacy | hio-chan | kanal/crossfire | 38.1 | 45.4 | 1.2 |
| chan/wg10k | buffered / t0 / p:legacy | hio-chan-inline | crossfire-inline | 69,980.8 | 82,871.1 | 1.2 |
| timer/timeout_ready | buffered / t1 / p:legacy | hio | compio/tokio-ct | 6.4 | 7.6 | 1.2 |
| chan/rt_mpmc4_b100 | buffered / t1 / p:legacy | hio-chan | kanal | 44.3 | 52 | 1.2 |
| chan/mpmc16_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/flume | 35.2 | 41.2 | 1.2 |
| net/uds_echo_64k | buffered / t1 / p:balanced interrupt | hio | monoio/smol/tokio | 14,705,685.6 | 16,958,639.7 | 1.2 |
| chan/rt_spsc_b100 | buffered / t1 / p:legacy | hio-chan | crossfire | 30.3 | 34.8 | 1.1 |
| queue/spsc_round_b1024 | buffered / t0 / p:legacy | hio-spsc | rtrb | 6.7 | 7.7 | 1.1 |
| fs/rand_read_4k | buffered / t1 / p:balanced interrupt | hio | compio/tokio | 4,430.8 | 4,993.3 | 1.1 |
| fs/open_close | buffered / t1 / p:balanced interrupt | hio | compio/smol/tokio | 8,081.3 | 9,005.8 | 1.1 |
| queue/mpmc_seg_round | buffered / t0 / p:legacy | hio-mpmc-seg | crossbeam-seg | 38 | 42.3 | 1.1 |
| tls/pipe_64k | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 23,237,124.8 | 25,658,473.3 | 1.1 |
| chan/mpsc2_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 26.4 | 29.1 | 1.1 |
| chan/rt_select4_rr | buffered / t1 / p:legacy | hio-chan | kanal/tokio | 77.1 | 83.1 | 1.1 |
| tls/handshake_full | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 1,039,517.6 | 1,115,609.3 | 1.1 |
| req/http_concurrent_16 | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct/reqwest | 28,146.4 | 30,180.8 | 1.1 |
| queue/mpmc_seg_xthread4 | buffered / t0 / p:legacy | hio-mpmc-seg | crossbeam-seg | 3,084,096.5 | 3,271,242.5 | 1.1 |
| chan/select4_bias | buffered / t0 / p:legacy | hio-chan | crossfire | 112.3 | 118.2 | 1.1 |
| tls/echo_4k | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 86,511.3 | 90,605.1 | 1 |
| chan/mpmc8_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/flume | 36.1 | 37.2 | 1 |
| slab/dense_lookup_hot | buffered / t0 / p:legacy | hio-dense | slab | 1.7 | 1.7 | 1 |
| net/tcp_pipe_64k | buffered / t1 / p:balanced interrupt | hio | compio/monoio/smol/tokio | 31,118,160.6 | 31,447,741.6 | 1 |
| chan/async_spsc_b100 | buffered / t1 / p:legacy | hio-chan | crossfire | 34.5 | 34.6 | 1 |
| buf/alloc_free_64k | buffered / t0 / p:legacy | hio-local/hio-aligned | bytes/vec | 263.1 | 259.9 | 1 |
| req/http_keepalive | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct | 79,967.7 | 78,887.6 | 1 |
| queue/mpmc_round_b1024 | buffered / t0 / p:legacy | hio-mpmc | crossbeam | 20.1 | 19.7 | 1 |
| buf/alloc_free_1m | buffered / t0 / p:legacy | hio-local | bytes/vec | 358.7 | 351.6 | 1 |
| buf/alloc_free_4k | buffered / t0 / p:legacy | hio-local | bytes/vec | 64.8 | 62.3 | 1 |
| chan/spsc_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/std/crossbeam | 60.7 | 57.8 | 1 |
| buf/alloc_free_64b | buffered / t0 / p:legacy | hio-local/hio-aligned | vec/bytes | 29.1 | 27.6 | 0.9 |
| buf/fill | buffered / t0 / p:legacy | hio-local | vec/bytes | 71.9 | 67.9 | 0.9 |
| chan/oneshot_rt | buffered / t1 / p:legacy | hio-chan | crossfire/tokio | 519 | 486.5 | 0.9 |
| chan/mpmc4_b100 | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 103.5 | 96.1 | 0.9 |
| req/http_body_64k | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct/reqwest | 144,439.2 | 134,028.4 | 0.9 |
| fs/seq_read_1m | buffered / t1 / p:balanced interrupt | hio | compio/tokio | 15,373,843.3 | 14,217,841.5 | 0.9 |
| fs/seq_write_1m | buffered / t1 / p:balanced interrupt | hio | smol/compio/tokio | 45,787,296.6 | 42,341,005.9 | 0.9 |
| net/tcp_conn_rate | buffered / t1 / p:balanced interrupt | hio | compio/tokio/monoio | 165,873.3 | 147,781.7 | 0.9 |
| req/https_keepalive | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct/reqwest | 99,687.9 | 88,553.1 | 0.9 |
| chan/mpmc8_b100 | buffered / t0 / p:legacy | hio-chan | crossbeam/crossfire/kanal | 113.9 | 98.4 | 0.9 |
| chan/spsc_one | buffered / t0 / p:legacy | hio-chan | crossbeam/kanal/crossfire | 383.1 | 330.2 | 0.9 |
| chan/mpsc1_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 34.2 | 29.3 | 0.9 |
| chan/multiplex4 | buffered / t0 / p:legacy | hio-chan | crossfire | 44.4 | 38 | 0.9 |
| slab/gen_lookup_hot | buffered / t0 / p:legacy | hio-gen | slotmap/slab | 1.9 | 1.6 | 0.8 |
| chan/mpsc8_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 203.5 | 169.2 | 0.8 |
| chan/mpsc2_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 106.3 | 87.1 | 0.8 |
| chan/mpsc4_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 148.8 | 119.9 | 0.8 |
| chan/mpmc16_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/kanal/crossbeam/flume | 147.4 | 117.4 | 0.8 |
| chan/mpmc4_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam/flume | 40.2 | 32 | 0.8 |
| slab/dense_insert_remove | buffered / t0 / p:legacy | hio-dense | slab | 4.4 | 3.5 | 0.8 |
| net/udp_pingpong | buffered / t1 / p:balanced interrupt | hio | monoio/compio/tokio/smol | 29,156.3 | 22,857.8 | 0.8 |
| chan/select4_rand | buffered / t0 / p:legacy | hio-chan | crossfire | 172.3 | 134.6 | 0.8 |
| chan/rt_spsc_park | buffered / t1 / p:legacy | hio-chan | kanal | 216.2 | 167.7 | 0.8 |
| chan/mpmc2_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/kanal/crossbeam | 88.7 | 67.4 | 0.8 |
| chan/mpsc16_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 260.7 | 194.8 | 0.7 |
| net/tcp_echo_64b | buffered / t1 / p:balanced interrupt | hio | compio/tokio/smol/monoio | 33,192.7 | 24,727.8 | 0.7 |
| net/tcp_proxy_4k | buffered / t1 / p:balanced interrupt | hio | monoio/tokio/compio | 77,356.4 | 56,680.9 | 0.7 |
| dns/cache_hit | buffered / t1 / p:balanced interrupt | hio | tokio-table | 26.2 | 18.2 | 0.7 |
| chan/select4_rr | buffered / t0 / p:legacy | hio-chan | crossfire | 176.5 | 121.1 | 0.7 |
| chan/rt_mpsc4_park | buffered / t1 / p:legacy | hio-chan | kanal | 285.6 | 188 | 0.7 |
| slab/gen_insert_remove | buffered / t0 / p:legacy | hio-gen | slotmap/slab | 5.2 | 3.3 | 0.6 |
| chan/mpmc2_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/flume/crossbeam | 47.8 | 29.6 | 0.6 |
| queue/mpmc_xthread4_b1024 | buffered / t0 / p:legacy | hio-mpmc | crossbeam | 6,225,841.1 | 3,527,792.8 | 0.6 |
| chan/mpsc1_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/std/kanal | 105.3 | 58.9 | 0.6 |
| queue/spsc_xthread_b1024 | buffered / t0 / p:legacy | hio-spsc | rtrb/crossbeam | 1,401,346.5 | 770,660.4 | 0.5 |
| slab/lookup_hot | buffered / t0 / p:legacy | hio-slab | slotmap/slab | 3 | 1.6 | 0.5 |
| slab/insert_remove | buffered / t0 / p:legacy | hio-slab | slotmap/slab | 11 | 3.3 | 0.3 |

![hio 相对最优竞品的几何平均加速比](https://x-0.kdns.fr/_S_8dvyXAP2Wpqs792r98LSodYGohlbaSgrQr4Sp-CY)


数据由 `./bench/bench.js` 在各主机原生编译采集，样本取中位数；样本绝对偏差超过中位数 10%，或 P95 超过中位数 1.5 倍时重测，取离散度较小的一组并记录重测次数。跳过与其余行的完整原始数据保留在 `bench/bench/data/*.json`，不参与任何平均。