## Өндүрүмдүүлүктү баалоо

11 хостто реалдуу машиналарда нативдик компиляциялоо аркылуу баалоо жүргүзүлдү, салыштырууга катышкан китепканалар жана аткаруу чөйрөлөрү толук маалыматтар бөлүмүндө келтирилген. Салыштырууга болгон 100 сценарийдин баарынын геометриялык орточо ылдамдатуу коэффициенти ×1.2 болду; категориялар боюнча жыйынтык төмөндө келтирилген. Ар бир сценарий бир гана жолу эске алынат, ошентип сценарийлери көп категориялардын таасири башка категориялардыкынан ашып кетпейт.

### Геометриялык орточо мааниге сереп

| Категория | Сценарийлердин саны | Геометриялык орточо ылдамдатуу коэффициенти |
| --- | ---: | ---: |
| Баары | 100 | 1.2 |
| sync | 7 | 6 |
| dns | 5 | 3.7 |
| signal | 1 | 2.7 |
| timer | 3 | 2.5 |
| spawn | 5 | 2.3 |
| buf | 7 | 1.6 |
| queue | 9 | 1.5 |
| tls | 4 | 1.1 |
| fs | 5 | 1 |
| req | 4 | 0.9 |
| chan | 36 | 0.8 |
| net | 8 | 0.7 |
| slab | 6 | 0.5 |

### Платформалар боюнча топтор

#### Linux x86_64（6 хост）

| Категория | Сценарийлердин саны | Геометриялык орточо ылдамдатуу коэффициенти |
| --- | ---: | ---: |
| Баары | 98 | 1.1 |
| sync | 7 | 5 |
| dns | 5 | 3.1 |
| signal | 1 | 2.5 |
| timer | 3 | 2.2 |
| spawn | 5 | 2 |
| buf | 7 | 1.7 |
| queue | 9 | 1.5 |
| tls | 4 | 1.2 |
| fs | 5 | 1 |
| req | 4 | 0.9 |
| chan | 34 | 0.7 |
| slab | 6 | 0.6 |
| net | 8 | 0.5 |

#### Linux aarch64（2 хост）

| Категория | Сценарийлердин саны | Геометриялык орточо ылдамдатуу коэффициенти |
| --- | ---: | ---: |
| Баары | 98 | 1.2 |
| sync | 7 | 5.3 |
| timer | 3 | 3.9 |
| dns | 5 | 2.7 |
| signal | 1 | 2.6 |
| spawn | 5 | 2 |
| buf | 7 | 1.6 |
| queue | 9 | 1.4 |
| fs | 5 | 1.1 |
| tls | 4 | 0.9 |
| req | 4 | 0.9 |
| chan | 34 | 0.8 |
| net | 8 | 0.7 |
| slab | 6 | 0.5 |

#### macOS aarch64（1 хост）

| Категория | Сценарийлердин саны | Геометриялык орточо ылдамдатуу коэффициенти |
| --- | ---: | ---: |
| Баары | 98 | 1.4 |
| sync | 7 | 24.1 |
| dns | 5 | 5.6 |
| signal | 1 | 5.3 |
| spawn | 5 | 3.5 |
| timer | 3 | 2.6 |
| queue | 9 | 1.4 |
| net | 8 | 1.1 |
| buf | 7 | 1 |
| tls | 4 | 0.9 |
| fs | 5 | 0.9 |
| req | 4 | 0.9 |
| chan | 34 | 0.8 |
| slab | 6 | 0.5 |

#### Windows x86_64（1 хост）

| Категория | Сценарийлердин саны | Геометриялык орточо ылдамдатуу коэффициенти |
| --- | ---: | ---: |
| Баары | 98 | 1.6 |
| sync | 7 | 6.9 |
| dns | 5 | 5.8 |
| timer | 3 | 2.4 |
| queue | 9 | 2.3 |
| buf | 7 | 1.7 |
| spawn | 5 | 1.7 |
| req | 4 | 1.2 |
| net | 7 | 1.2 |
| chan | 36 | 1.1 |
| tls | 4 | 1.1 |
| fs | 5 | 1 |
| slab | 6 | 0.6 |

#### Windows aarch64（1 хост）

| Категория | Сценарийлердин саны | Геометриялык орточо ылдамдатуу коэффициенти |
| --- | ---: | ---: |
| Баары | 96 | 1.5 |
| dns | 5 | 7.2 |
| sync | 7 | 5.2 |
| spawn | 5 | 4.8 |
| net | 7 | 2 |
| timer | 3 | 1.8 |
| buf | 7 | 1.5 |
| tls | 4 | 1.4 |
| queue | 9 | 1.4 |
| fs | 5 | 1.2 |
| req | 4 | 1.1 |
| chan | 34 | 1 |
| slab | 6 | 0.5 |

### Сценарийлердин жыйынтыгы

Төмөнкү таблицада ар бир сценарийдеги эң ылдам hio ишке ашыруусу жана эң мыкты атаандаш көрсөтүлгөн. Ылдамдатуу коэффициенти адилеттик топтору боюнча эсептелет: баракча кэшинин режими（buffered / direct）、аткаруу чөйрөсүндөгү агымдардын саны жана аппараттык конфигурация（preset、баракчанын өлчөмү、сурамжылоо стратегиясы、NAPI、шакектин тереңдиги、бөгөттөө пулу）толугу менен бирдей болгон саптар гана бир топко кирет, топтордун арасынан орточо маани алууга тыюу салынат. Хосттордун натыйжалары бириктирилгенде, аткаруу убактысы үчүн ар бир хосттун медианасынын геометриялык орточо мааниси алынат, ишке ашыруунун аталышы катары ар бир хостто иш жүзүндө жеңген китепкананын аталышы калтырылат; аткаруу убактысынын жана ылдамдатуу коэффициентинин бирдиктери жогорудагы таблицадагыдай.

| Сценарий | Топ | hio ишке ашыруусу | Эң мыкты атаандаш | hio үчүн медианалык аткаруу убактысы | Атаандаштын медианалык аткаруу убактысы | Ылдамдатуу коэффициенти |
| --- | --- | --- | --- | ---: | ---: | ---: |
| dns/codec_encode_query | buffered / t0 / p:legacy | hio | hickory | 49.3 | 744.8 | 15.1 |
| dns/singleflight_64 | buffered / t1 / p:balanced interrupt | hio | tokio-udp | 211,043 | 3,004,803.2 | 14.2 |
| sync/rwlock_write | buffered / t1 / p:legacy | hio | tokio-ct | 6.9 | 69.9 | 10.2 |
| sync/mutex_lock | buffered / t1 / p:legacy | hio | tokio-ct | 7.2 | 73.3 | 10.2 |
| sync/rwlock_read | buffered / t1 / p:legacy | hio | tokio-ct | 7.3 | 68.7 | 9.4 |
| queue/spsc_seg_round | buffered / t0 / p:legacy | hio-spsc-seg | crossbeam-seg | 6.2 | 45.6 | 7.4 |
| sync/sem_round | buffered / t1 / p:legacy | hio | tokio-ct | 10.2 | 73.6 | 7.2 |
| dns/codec_decode_reply_a4 | buffered / t0 / p:legacy | hio | hickory | 168.2 | 1,135.7 | 6.8 |
| timer/fire_batch_virtual | buffered / t1 / p:legacy | hio | tokio-ct | 120,187.4 | 798,582.3 | 6.6 |
| sync/mpsc_pair | buffered / t1 / p:legacy | hio | tokio-ct | 23 | 131 | 5.7 |
| queue/one_round | buffered / t0 / p:legacy | hio-one | crossbeam | 3.9 | 20 | 5.2 |
| buf/split_view | buffered / t0 / p:legacy | hio-local | bytes | 4.8 | 24.9 | 5.2 |
| buf/clone_handle | buffered / t0 / p:legacy | hio-local | bytes | 5.2 | 23.1 | 4.4 |
| timer/arm_cancel | buffered / t1 / p:legacy | hio | compio/smol | 38.9 | 151.3 | 3.9 |
| spawn/blocking_batch64 | buffered / t1 / p:legacy | hio | tokio | 219,513.9 | 845,490.6 | 3.9 |
| sync/notify_pingpong | buffered / t1 / p:legacy | hio | tokio-ct | 100.6 | 353.9 | 3.5 |
| spawn/done | buffered / t1 / p:legacy | hio | tokio-ct/monoio/compio | 101.7 | 293 | 2.9 |
| queue/spsc_seg_xthread | buffered / t0 / p:legacy | hio-spsc-seg | crossbeam-seg | 1,141,081.1 | 3,191,554.1 | 2.8 |
| signal/recv_one | buffered / t1 / p:legacy | hio | tokio | 1,975.8 | 5,392 | 2.7 |
| net/tcp_echo_multi_64 | buffered / t1 / p:balanced interrupt | hio | tokio | 907,387.4 | 2,182,445.6 | 2.4 |
| spawn/yield_rt | buffered / t1 / p:legacy | hio | smol/compio | 34.5 | 80.2 | 2.3 |
| chan/rt_oneshot | buffered / t1 / p:legacy | hio-chan | tokio | 228.9 | 470.2 | 2.1 |
| chan/spsc_unbounded | buffered / t0 / p:legacy | hio-chan | crossfire/kanal/crossbeam | 15.2 | 30.4 | 2 |
| chan/spsc_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/std/crossbeam | 26.9 | 53.8 | 2 |
| sync/oneshot_rt | buffered / t1 / p:legacy | hio | tokio-ct | 50.2 | 98.8 | 2 |
| spawn/blocking_round | buffered / t1 / p:legacy | hio | tokio | 18,717 | 34,837.9 | 1.9 |
| chan/rt_multiplex4 | buffered / t1 / p:legacy | hio-chan | kanal/tokio | 49.9 | 83.1 | 1.7 |
| dns/local_udp_query | buffered / t1 / p:balanced interrupt | hio | tokio-udp | 69,030.5 | 104,871.1 | 1.5 |
| tls/pipe_64k | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 22,618,849.4 | 31,051,760.4 | 1.4 |
| fs/writev_batch | buffered / t1 / p:balanced interrupt | hio | compio | 22,568.2 | 28,302.7 | 1.3 |
| spawn/many_batch | buffered / t1 / p:legacy | hio | monoio/compio/tokio-ct/smol | 6,885 | 8,432.2 | 1.2 |
| chan/spsc_one | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 291.7 | 343.4 | 1.2 |
| chan/wg10k | buffered / t0 / p:legacy | hio-chan-inline | crossfire-inline | 70,534.5 | 81,968.2 | 1.2 |
| queue/mpmc_seg_round | buffered / t0 / p:legacy | hio-mpmc-seg | crossbeam-seg | 39.8 | 46 | 1.2 |
| tls/handshake_resume | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 880,778.5 | 1,000,082 | 1.1 |
| req/http_concurrent_16 | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct | 25,611.3 | 28,008.1 | 1.1 |
| chan/select4_bias | buffered / t0 / p:legacy | hio-chan | crossfire | 115.1 | 124.9 | 1.1 |
| queue/spsc_round_b1024 | buffered / t0 / p:legacy | hio-spsc | rtrb | 6.7 | 7 | 1.1 |
| tls/echo_4k | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 80,871.3 | 84,522.1 | 1 |
| buf/alloc_free_64b | buffered / t0 / p:legacy | hio-local/hio-aligned | vec/bytes | 28.5 | 29.7 | 1 |
| buf/alloc_free_4k | buffered / t0 / p:legacy | hio-local/hio-aligned | vec/bytes | 61.9 | 64.5 | 1 |
| chan/rt_mpmc4_b100 | buffered / t1 / p:legacy | hio-chan | kanal | 51.5 | 53.5 | 1 |
| fs/rand_read_4k | buffered / t1 / p:balanced interrupt | hio | compio/tokio | 3,945.6 | 4,086.2 | 1 |
| queue/mpmc_seg_xthread4 | buffered / t0 / p:legacy | hio-mpmc-seg | crossbeam-seg | 3,292,275.5 | 3,406,295.2 | 1 |
| buf/alloc_free_64k | buffered / t0 / p:legacy | hio-aligned/hio-local | vec/bytes | 379.7 | 391.4 | 1 |
| net/tcp_pipe_64k | buffered / t1 / p:balanced interrupt | hio | monoio/smol/compio/tokio | 30,730,242.1 | 31,244,860.7 | 1 |
| queue/mpmc_round_b1024 | buffered / t0 / p:legacy | hio-mpmc | crossbeam | 19.6 | 19.8 | 1 |
| buf/alloc_free_1m | buffered / t0 / p:legacy | hio-local/hio-aligned | bytes/vec | 684 | 691.9 | 1 |
| fs/seq_write_1m | buffered / t1 / p:balanced interrupt | hio | smol/compio/tokio | 40,636,869.7 | 40,701,631.3 | 1 |
| slab/dense_lookup_hot | buffered / t0 / p:legacy | hio-dense | slab | 1.6 | 1.6 | 1 |
| net/uds_echo_64k | buffered / t1 / p:balanced interrupt | hio | monoio/smol/tokio | 14,683,109.6 | 14,415,138.3 | 1 |
| tls/handshake_full | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 880,540.4 | 852,204.9 | 1 |
| req/https_keepalive | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct | 84,993.6 | 82,078.7 | 1 |
| fs/seq_read_1m | buffered / t1 / p:balanced interrupt | hio | compio/tokio | 14,923,023.1 | 14,405,073.2 | 1 |
| req/http_keepalive | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct | 76,885.4 | 73,903.6 | 1 |
| chan/rt_mpsc4_b100 | buffered / t1 / p:legacy | hio-chan | crossfire/kanal | 46.9 | 44.1 | 0.9 |
| buf/fill | buffered / t0 / p:legacy | hio-local | vec/bytes | 69.3 | 65.1 | 0.9 |
| chan/mpmc4_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 113.1 | 104.2 | 0.9 |
| chan/multiplex4 | buffered / t0 / p:legacy | hio-chan | crossfire | 44 | 40.1 | 0.9 |
| chan/oneshot_rt | buffered / t1 / p:legacy | hio-chan | crossfire/tokio | 499.6 | 454.1 | 0.9 |
| chan/rt_select4_rr | buffered / t1 / p:legacy | hio-chan | kanal/tokio | 99.6 | 87.4 | 0.9 |
| chan/rt_spsc_b100 | buffered / t1 / p:legacy | hio-chan | crossfire | 41.5 | 36 | 0.9 |
| net/udp_batch_64 | buffered / t1 / p:balanced interrupt | hio | smol/tokio | 989,961.3 | 844,827.8 | 0.9 |
| chan/mpsc1_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire | 34.9 | 29.3 | 0.8 |
| fs/open_close | buffered / t1 / p:balanced interrupt | hio | compio/smol/tokio | 8,285.8 | 6,855.7 | 0.8 |
| chan/mpmc2_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 82.7 | 68.3 | 0.8 |
| chan/async_spsc_b100 | buffered / t1 / p:legacy | hio-chan | crossfire/kanal | 43.7 | 35.7 | 0.8 |
| chan/mpmc8_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 139.4 | 107.2 | 0.8 |
| chan/select4_rand | buffered / t0 / p:legacy | hio-chan | crossfire | 174.7 | 127.1 | 0.7 |
| chan/mpmc16_unbounded | buffered / t0 / p:legacy | hio-chan | crossbeam/kanal/flume | 61.1 | 44 | 0.7 |
| req/http_body_64k | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct | 171,061.9 | 122,088.6 | 0.7 |
| slab/gen_lookup_hot | buffered / t0 / p:legacy | hio-gen | slotmap/slab | 2.2 | 1.6 | 0.7 |
| slab/dense_insert_remove | buffered / t0 / p:legacy | hio-dense | slab | 5.1 | 3.4 | 0.7 |
| chan/mpsc4_b100 | buffered / t0 / p:legacy | hio-chan | crossbeam/crossfire/kanal | 182.3 | 116.5 | 0.6 |
| chan/rt_spsc_park | buffered / t1 / p:legacy | hio-chan | kanal | 212.4 | 135.1 | 0.6 |
| chan/select4_rr | buffered / t0 / p:legacy | hio-chan | crossfire | 177.1 | 111.6 | 0.6 |
| chan/mpmc2_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 52.3 | 32.9 | 0.6 |
| chan/mpsc2_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 51.4 | 31.7 | 0.6 |
| chan/mpmc4_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/flume/crossbeam | 56.5 | 34.4 | 0.6 |
| chan/mpsc16_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 316 | 190.5 | 0.6 |
| chan/mpsc16_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/crossfire | 60.1 | 35.8 | 0.6 |
| queue/spsc_xthread_b1024 | buffered / t0 / p:legacy | hio-spsc | rtrb/crossbeam | 1,234,766.2 | 734,788.4 | 0.6 |
| timer/timeout_ready | buffered / t1 / p:legacy | hio | compio/tokio-ct | 12.4 | 7.4 | 0.6 |
| chan/mpmc8_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/crossfire/flume | 64.5 | 37.8 | 0.6 |
| chan/mpsc8_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 59.8 | 33.6 | 0.6 |
| net/tcp_conn_rate | buffered / t1 / p:balanced interrupt | hio | monoio/tokio/compio | 241,045.8 | 134,919.9 | 0.6 |
| chan/rt_mpsc4_park | buffered / t1 / p:legacy | hio-chan | kanal | 261.2 | 143.8 | 0.6 |
| queue/mpmc_xthread4_b1024 | buffered / t0 / p:legacy | hio-mpmc | crossbeam | 6,435,561.2 | 3,528,425.2 | 0.5 |
| chan/mpsc8_b100 | buffered / t0 / p:legacy | hio-chan | crossbeam/crossfire/kanal | 286.1 | 149.9 | 0.5 |
| chan/mpsc4_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 58 | 30.1 | 0.5 |
| chan/mpmc16_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/kanal/crossbeam/flume | 248.3 | 124 | 0.5 |
| slab/lookup_hot | buffered / t0 / p:legacy | hio-slab | slab/slotmap | 3.2 | 1.6 | 0.5 |
| chan/mpsc2_b100 | buffered / t0 / p:legacy | hio-chan | crossbeam/crossfire/kanal/std | 162.4 | 77 | 0.5 |
| chan/mpsc1_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/std | 161.5 | 63 | 0.4 |
| slab/gen_insert_remove | buffered / t0 / p:legacy | hio-gen | slotmap/slab | 8.6 | 3.2 | 0.4 |
| net/tcp_proxy_4k | buffered / t1 / p:balanced interrupt | hio | tokio/smol | 149,259.9 | 54,290.7 | 0.4 |
| net/tcp_echo_64b | buffered / t1 / p:balanced interrupt | hio | monoio/tokio/compio | 62,332.4 | 21,397.5 | 0.3 |
| net/udp_pingpong | buffered / t1 / p:balanced interrupt | hio | monoio/compio/tokio | 61,800.8 | 20,622.6 | 0.3 |
| dns/cache_hit | buffered / t1 / p:balanced interrupt | hio | tokio-table | 59 | 17.9 | 0.3 |
| slab/insert_remove | buffered / t0 / p:legacy | hio-slab | slotmap/slab | 11.8 | 3.2 | 0.3 |

![Эң мыкты атаандашка салыштырганда hio үчүн геометриялык орточо ылдамдатуу коэффициенти](https://x-0.kdns.fr/FQAV-4BpkWgor0EmBb1VptOLXjGYco25qVmvSrEkvj8)


Маалыматтар `./bench/bench.js` аркылуу ар бир хостто нативдик компиляциялоо менен чогултулган, тандалмалар үчүн медиана алынган; тандалмалардын абсолюттук ауыткуусу медиананын 10% дан ашса же P95 медианадан 1.5 эсеге ашса, кайра өлчөө жүргүзүлүп, чачыраңкылыгы аз топ алынат жана кайра өлчөөнүн саны катталат. Өткөрүлүп жиберилген жана калган саптардын толук баштапкы маалыматтары `bench/bench/data/*.json` ичинде сакталат жана эч кандай орточо маанини эсептөөгө катышпайт.