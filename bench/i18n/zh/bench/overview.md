## 性能评测

11 台主机真机原生编译评测，参与对比的库与运行时见明细章节。全部 103 个可对比场景的几何平均加速比为 ×1.3，按类别汇总如下；每个场景只计一次，避免场景多的类别压过其他类别。

### 几何平均概述

| 类别 | 场景数 | 几何平均加速比 |
| --- | ---: | ---: |
| 全部 | 103 | 1.3 |
| sync | 7 | 6.5 |
| dns | 5 | 4.5 |
| timer | 3 | 3.7 |
| signal | 2 | 3 |
| spawn | 7 | 2.7 |
| buf | 7 | 1.4 |
| queue | 9 | 1.4 |
| tls | 4 | 1.1 |
| fs | 5 | 1 |
| req | 4 | 1 |
| net | 8 | 0.9 |
| chan | 36 | 0.9 |
| slab | 6 | 0.6 |

### 平台分档

#### Linux x86_64（5 台主机）

| 类别 | 场景数 | 几何平均加速比 |
| --- | ---: | ---: |
| 全部 | 103 | 1.2 |
| sync | 7 | 4.6 |
| dns | 5 | 3.6 |
| timer | 3 | 3 |
| signal | 2 | 2.4 |
| spawn | 7 | 2 |
| buf | 7 | 1.5 |
| queue | 9 | 1.3 |
| tls | 4 | 1 |
| req | 4 | 1 |
| fs | 5 | 0.9 |
| net | 8 | 0.8 |
| chan | 36 | 0.8 |
| slab | 6 | 0.6 |

#### Linux aarch64（2 台主机）

| 类别 | 场景数 | 几何平均加速比 |
| --- | ---: | ---: |
| 全部 | 99 | 1.3 |
| timer | 3 | 6.6 |
| sync | 7 | 5.3 |
| dns | 5 | 3.4 |
| spawn | 5 | 2.7 |
| signal | 1 | 2.7 |
| buf | 7 | 1.6 |
| queue | 9 | 1.3 |
| fs | 5 | 1.2 |
| net | 7 | 1 |
| tls | 4 | 1 |
| req | 4 | 0.9 |
| chan | 36 | 0.8 |
| slab | 6 | 0.6 |

#### macOS aarch64（2 台主机）

| 类别 | 场景数 | 几何平均加速比 |
| --- | ---: | ---: |
| 全部 | 103 | 1.6 |
| sync | 7 | 22.6 |
| dns | 5 | 6.1 |
| signal | 2 | 5.4 |
| timer | 3 | 3.3 |
| spawn | 7 | 3.2 |
| queue | 9 | 1.6 |
| net | 8 | 1.1 |
| chan | 36 | 1.1 |
| buf | 7 | 1 |
| tls | 4 | 1 |
| fs | 5 | 0.9 |
| req | 4 | 0.9 |
| slab | 6 | 0.6 |

#### Windows x86_64（1 台主机）

| 类别 | 场景数 | 几何平均加速比 |
| --- | ---: | ---: |
| 全部 | 97 | 1.6 |
| dns | 5 | 8.8 |
| sync | 7 | 6.5 |
| timer | 3 | 4 |
| tls | 4 | 2.9 |
| spawn | 5 | 2.8 |
| queue | 9 | 1.9 |
| buf | 7 | 1.6 |
| chan | 36 | 1.1 |
| fs | 5 | 1.1 |
| req | 4 | 1 |
| net | 6 | 1 |
| slab | 6 | 0.7 |

#### Windows aarch64（1 台主机）

| 类别 | 场景数 | 几何平均加速比 |
| --- | ---: | ---: |
| 全部 | 97 | 1.5 |
| dns | 5 | 8 |
| spawn | 5 | 7.3 |
| sync | 7 | 5.1 |
| timer | 3 | 3.8 |
| buf | 7 | 1.5 |
| queue | 9 | 1.4 |
| fs | 5 | 1.3 |
| req | 4 | 1.1 |
| net | 6 | 1.1 |
| chan | 36 | 1 |
| tls | 4 | 1 |
| slab | 6 | 0.6 |

### 场景汇总

下表列出每个场景中最快的 hio 实现与最优竞品。加速比按公平性分组计算：只有页缓存模式（buffered / direct）、运行时线程数与硬件档位（preset、页大小、轮询策略、NAPI、环深度、阻塞池）全部相同的行才进入同一组，禁止跨组求平均。跨主机合并时，耗时取各主机中位数的几何平均，实现名保留各主机上实际胜出的库；耗时与加速比单位同上表。

| 场景 | 分组 | hio 实现 | 最优竞品 | hio 中位耗时 | 竞品中位耗时 | 加速比 |
| --- | --- | --- | --- | ---: | ---: | ---: |
| dns/singleflight_64 | buffered / t1 / p:balanced interrupt | hio | tokio-udp | 204,832.9 | 3,645,867.7 | 17.8 |
| dns/codec_encode_query | buffered / t0 / p:legacy | hio | hickory | 46.2 | 727.2 | 15.7 |
| timer/fire_batch_virtual | buffered / t1 / p:legacy | hio | tokio-ct | 62,923.8 | 755,444 | 12 |
| sync/mutex_lock | buffered / t1 / p:legacy | hio | tokio-ct | 7.3 | 82.8 | 11.4 |
| sync/rwlock_write | buffered / t1 / p:legacy | hio | tokio-ct | 6.9 | 77.3 | 11.2 |
| sync/rwlock_read | buffered / t1 / p:legacy | hio | tokio-ct | 7.8 | 75.8 | 9.7 |
| sync/sem_round | buffered / t1 / p:legacy | hio | tokio-ct | 10.6 | 80.2 | 7.5 |
| sync/mpsc_pair | buffered / t1 / p:legacy | hio | tokio-ct | 21.9 | 143 | 6.5 |
| queue/spsc_seg_round | buffered / t0 / p:legacy | hio-spsc-seg | crossbeam-seg | 6.9 | 42.1 | 6.1 |
| dns/codec_decode_reply_a4 | buffered / t0 / p:legacy | hio | hickory | 172 | 979.4 | 5.7 |
| spawn/blocking_batch64 | buffered / t1 / p:balanced interrupt | hio | tokio | 324,308.8 | 1,613,438.3 | 5 |
| buf/split_view | buffered / t0 / p:legacy | hio-local | bytes | 5.5 | 23.1 | 4.2 |
| queue/one_round | buffered / t0 / p:legacy | hio-one | crossbeam | 5 | 20.4 | 4.1 |
| sync/notify_pingpong | buffered / t1 / p:legacy | hio | tokio-ct | 99.9 | 389.8 | 3.9 |
| spawn/blocking_batch64 | buffered / t1 / p:legacy | hio | tokio | 126,064.4 | 463,424 | 3.7 |
| timer/arm_cancel | buffered / t1 / p:legacy | hio | compio/smol | 38.3 | 140.9 | 3.7 |
| spawn/done | buffered / t1 / p:legacy | hio | monoio/tokio-ct/smol/compio | 91.6 | 320.9 | 3.5 |
| buf/clone_handle | buffered / t0 / p:legacy | hio-local | bytes | 6 | 19.7 | 3.3 |
| signal/recv_one | buffered / t1 / p:legacy | hio | tokio | 1,194.4 | 3,766.2 | 3.2 |
| queue/spsc_seg_xthread | buffered / t0 / p:legacy | hio-spsc-seg | crossbeam-seg | 1,093,896.3 | 3,151,155.7 | 2.9 |
| signal/recv_one | buffered / t1 / p:balanced interrupt | hio | tokio | 2,492.3 | 7,052.8 | 2.8 |
| chan/rt_oneshot | buffered / t1 / p:legacy | hio-chan | tokio/kanal | 206 | 516.2 | 2.5 |
| spawn/yield_rt | buffered / t1 / p:legacy | hio | smol/compio | 33.7 | 76.6 | 2.3 |
| spawn/many_batch | buffered / t1 / p:legacy | hio | monoio/smol/compio | 4,331.6 | 9,458.7 | 2.2 |
| sync/oneshot_rt | buffered / t1 / p:legacy | hio | tokio-ct | 50 | 108.2 | 2.2 |
| spawn/blocking_round | buffered / t1 / p:balanced interrupt | hio | tokio | 24,257.1 | 49,144.4 | 2 |
| chan/rt_multiplex4 | buffered / t1 / p:legacy | hio-chan | kanal/tokio | 46 | 86.1 | 1.9 |
| dns/local_udp_query | buffered / t1 / p:balanced interrupt | hio | tokio-udp | 78,247.8 | 132,834.9 | 1.7 |
| chan/spsc_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/crossfire | 17.3 | 29.2 | 1.7 |
| net/tcp_echo_multi_64 | buffered / t1 / p:balanced interrupt | hio | tokio | 341,455.7 | 544,495.2 | 1.6 |
| spawn/blocking_round | buffered / t1 / p:legacy | hio | tokio | 11,407.3 | 17,928.3 | 1.6 |
| chan/spsc_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/std | 43.4 | 62.7 | 1.4 |
| chan/mpsc16_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 27.7 | 34 | 1.2 |
| fs/writev_batch | buffered / t1 / p:balanced interrupt | hio | compio | 24,288.1 | 29,722.7 | 1.2 |
| chan/mpsc8_unbounded | buffered / t0 / p:legacy | hio-chan | crossfire/kanal/crossbeam | 27.5 | 33 | 1.2 |
| chan/wg10k | buffered / t0 / p:legacy | hio-chan-inline | crossfire-inline | 70,640 | 82,479.3 | 1.2 |
| fs/rand_read_4k | buffered / t1 / p:balanced interrupt | hio | compio/tokio | 4,334.1 | 5,053 | 1.2 |
| timer/timeout_ready | buffered / t1 / p:legacy | hio | compio/tokio-ct | 6.5 | 7.5 | 1.2 |
| req/http_concurrent_16 | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct/reqwest | 28,269.1 | 32,099 | 1.1 |
| chan/mpsc4_unbounded | buffered / t0 / p:legacy | hio-chan | crossfire/kanal/crossbeam | 25.5 | 28.7 | 1.1 |
| tls/handshake_full | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 967,792.7 | 1,078,919 | 1.1 |
| queue/mpmc_seg_round | buffered / t0 / p:legacy | hio-mpmc-seg | crossbeam-seg | 38.2 | 42.3 | 1.1 |
| tls/handshake_resume | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 939,856.5 | 1,036,822.3 | 1.1 |
| net/udp_batch_64 | buffered / t1 / p:balanced interrupt | hio | tokio/smol | 879,708.1 | 960,150.8 | 1.1 |
| tls/pipe_64k | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 23,871,477.8 | 26,020,110.9 | 1.1 |
| chan/multiplex4 | buffered / t0 / p:legacy | hio-chan | crossfire | 37.9 | 41.2 | 1.1 |
| queue/spsc_round_b1024 | buffered / t0 / p:legacy | hio-spsc | rtrb | 7.1 | 7.7 | 1.1 |
| chan/mpsc2_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/crossfire | 27.6 | 29.5 | 1.1 |
| tls/echo_4k | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 85,945.9 | 91,652 | 1.1 |
| chan/select4_bias | buffered / t0 / p:legacy | hio-chan | crossfire | 114.8 | 122.1 | 1.1 |
| slab/dense_lookup_hot | buffered / t0 / p:legacy | hio-dense | slab | 1.6 | 1.7 | 1 |
| buf/alloc_free_64b | buffered / t0 / p:legacy | hio-local/hio-aligned | vec/bytes | 28.1 | 28.7 | 1 |
| buf/alloc_free_64k | buffered / t0 / p:legacy | hio-local/hio-aligned | vec/bytes | 265 | 269.2 | 1 |
| net/tcp_pipe_64k | buffered / t1 / p:balanced interrupt | hio | monoio/tokio/smol/compio | 31,173,042.3 | 31,447,288.1 | 1 |
| buf/alloc_free_1m | buffered / t0 / p:legacy | hio-local/hio-aligned | vec/bytes | 372.3 | 370.2 | 1 |
| fs/open_close | buffered / t1 / p:balanced interrupt | hio | compio/smol/tokio | 8,771.2 | 8,715.2 | 1 |
| queue/mpmc_round_b1024 | buffered / t0 / p:legacy | hio-mpmc | crossbeam | 19.9 | 19.7 | 1 |
| net/uds_echo_64k | buffered / t1 / p:balanced interrupt | hio | monoio/tokio/smol | 17,685,469 | 17,378,285.9 | 1 |
| chan/spsc_one | buffered / t0 / p:legacy | hio-chan | crossbeam/crossfire/kanal | 391 | 383.3 | 1 |
| req/http_keepalive | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct/reqwest | 83,901.1 | 81,274 | 1 |
| buf/alloc_free_4k | buffered / t0 / p:legacy | hio-local/hio-aligned | vec/bytes | 65.3 | 63 | 1 |
| req/https_keepalive | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct/reqwest | 98,039.5 | 94,411.8 | 1 |
| chan/rt_mpmc4_b100 | buffered / t1 / p:legacy | hio-chan | kanal | 56.6 | 54.4 | 1 |
| chan/mpmc16_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/flume/crossfire | 47 | 44.6 | 0.9 |
| fs/seq_read_1m | buffered / t1 / p:balanced interrupt | hio | compio/tokio | 15,679,611.5 | 14,837,716.8 | 0.9 |
| buf/fill | buffered / t0 / p:legacy | hio-local | bytes/vec | 73.6 | 68 | 0.9 |
| chan/select4_rr | buffered / t0 / p:legacy | hio-chan | crossfire | 148.8 | 134.8 | 0.9 |
| queue/mpmc_seg_xthread4 | buffered / t0 / p:legacy | hio-mpmc-seg | crossbeam-seg | 3,695,067.1 | 3,340,844.5 | 0.9 |
| net/tcp_conn_rate | buffered / t1 / p:balanced interrupt | hio | tokio/compio | 171,368.5 | 154,149.1 | 0.9 |
| req/http_body_64k | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct/reqwest | 162,396 | 144,393.3 | 0.9 |
| chan/oneshot_rt | buffered / t1 / p:legacy | hio-chan | crossfire/tokio/kanal | 572 | 494.9 | 0.9 |
| chan/rt_select4_rr | buffered / t1 / p:legacy | hio-chan | kanal/tokio | 98 | 84.6 | 0.9 |
| chan/rt_mpsc4_b100 | buffered / t1 / p:legacy | hio-chan | crossfire/kanal | 55.2 | 47.3 | 0.9 |
| chan/mpsc1_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/std/crossbeam | 34.5 | 29.1 | 0.8 |
| chan/select4_rand | buffered / t0 / p:legacy | hio-chan | crossfire | 157.5 | 130.7 | 0.8 |
| slab/dense_insert_remove | buffered / t0 / p:legacy | hio-dense | slab | 4.1 | 3.4 | 0.8 |
| fs/seq_write_1m | buffered / t1 / p:balanced interrupt | hio | smol/tokio/compio | 53,049,415.9 | 42,877,238.4 | 0.8 |
| chan/mpmc8_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/flume/crossfire | 46.8 | 36.9 | 0.8 |
| chan/mpmc2_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 94 | 73.7 | 0.8 |
| slab/gen_lookup_hot | buffered / t0 / p:legacy | hio-gen | slotmap/slab | 2 | 1.6 | 0.8 |
| chan/rt_spsc_b100 | buffered / t1 / p:legacy | hio-chan | crossfire | 45.9 | 34.9 | 0.8 |
| chan/mpmc4_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 126.5 | 96.2 | 0.8 |
| net/tcp_proxy_4k | buffered / t1 / p:balanced interrupt | hio | tokio/compio/monoio | 76,373.4 | 57,559.4 | 0.8 |
| net/udp_pingpong | buffered / t1 / p:balanced interrupt | hio | monoio/tokio/compio/smol | 30,797.1 | 23,138.5 | 0.8 |
| net/tcp_echo_64b | buffered / t1 / p:balanced interrupt | hio | tokio/monoio/smol/compio | 33,676.6 | 25,045.9 | 0.7 |
| dns/cache_hit | buffered / t1 / p:balanced interrupt | hio | tokio-table | 24.4 | 17.4 | 0.7 |
| chan/rt_spsc_park | buffered / t1 / p:legacy | hio-chan | kanal | 253.1 | 169.8 | 0.7 |
| chan/mpsc4_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 188.6 | 124.1 | 0.7 |
| chan/async_spsc_b100 | buffered / t1 / p:legacy | hio-chan | crossfire | 53.2 | 34.6 | 0.7 |
| chan/mpmc4_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/flume/crossfire | 49.4 | 32 | 0.6 |
| chan/mpmc8_b100 | buffered / t0 / p:legacy | hio-chan | crossbeam/crossfire/kanal | 151.8 | 97.1 | 0.6 |
| chan/mpmc2_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/crossfire/flume | 49.7 | 31.6 | 0.6 |
| chan/mpsc8_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 283.2 | 175.9 | 0.6 |
| chan/rt_mpsc4_park | buffered / t1 / p:legacy | hio-chan | kanal | 317.4 | 194.9 | 0.6 |
| slab/gen_insert_remove | buffered / t0 / p:legacy | hio-gen | slab/slotmap | 5.8 | 3.3 | 0.6 |
| queue/mpmc_xthread4_b1024 | buffered / t0 / p:legacy | hio-mpmc | crossbeam | 6,238,145.2 | 3,420,492.8 | 0.5 |
| queue/spsc_xthread_b1024 | buffered / t0 / p:legacy | hio-spsc | crossbeam/rtrb | 1,452,010.4 | 758,200.5 | 0.5 |
| chan/mpsc2_b100 | buffered / t0 / p:legacy | hio-chan | crossbeam/kanal/crossfire | 166.4 | 85.6 | 0.5 |
| slab/lookup_hot | buffered / t0 / p:legacy | hio-slab | slotmap/slab | 3.1 | 1.6 | 0.5 |
| chan/mpsc1_b100 | buffered / t0 / p:legacy | hio-chan | crossbeam/kanal/crossfire/std | 139.3 | 67.2 | 0.5 |
| chan/mpsc16_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 502.3 | 190.7 | 0.4 |
| chan/mpmc16_b100 | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/crossfire/flume | 357.9 | 115.3 | 0.3 |
| slab/insert_remove | buffered / t0 / p:legacy | hio-slab | slab/slotmap | 12 | 3.4 | 0.3 |

![hio 相对最优竞品的几何平均加速比](https://x-0.kdns.fr/NaFFNfwPlp65d1zMgihO_3XxlpNAkNDt9rpaPrl3_Yw)


数据由 `./bench/bench.js` 在各主机原生编译采集，样本取中位数；样本绝对偏差超过中位数 10%，或 P95 超过中位数 1.5 倍时重测，取离散度较小的一组并记录重测次数。跳过与其余行的完整原始数据保留在 `bench/bench/data/*.json`，不参与任何平均。