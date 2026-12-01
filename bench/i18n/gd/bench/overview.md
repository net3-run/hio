## Tomhas Coitchead

Mion-sgrùdadh cothromachaidh tùsail air 11 innealan fìor; faic an t-earrann mion-fhiosrachaidh airson na leabhraichean is nan ruith-adhair a tha an sàs anns a' choimeas. Is e ×1.3 an luathsachd ginoimeachd mheadhanaich air fad 103 sealladh coimheasach, air a chruinneachadh a rèir roinne mar a leanas; chan eil gach sealladh air a chunntadh ach aon uair, gus nach bi roinn le àireamh mhòr shealladh a' cuimseachad nam roinnean eile.

### Foir-shealladh air a' chuibheasachd iomaireach

| Roinn | Àireamh shuidheachaidhean | Cuibheasachd iomaireach an luathachaidh |
| --- | ---: | ---: |
| Uile | 103 | 1.3 |
| sync | 7 | 6.6 |
| dns | 5 | 4.4 |
| timer | 3 | 3.5 |
| signal | 2 | 3 |
| spawn | 7 | 2.7 |
| buf | 7 | 1.4 |
| queue | 9 | 1.4 |
| tls | 4 | 1.2 |
| fs | 5 | 1 |
| req | 4 | 1 |
| net | 8 | 0.9 |
| chan | 36 | 0.8 |
| slab | 6 | 0.6 |

### Ìrean àrd-ùrlair

#### Linux x86_64 (5 innealan)

| Roinn | Àireamh shuidheachaidhean | Cuibheasachd iomaireach an luathachaidh |
| --- | ---: | ---: |
| Uile | 103 | 1.1 |
| sync | 7 | 4.6 |
| dns | 5 | 3.4 |
| timer | 3 | 2.7 |
| signal | 2 | 2.4 |
| spawn | 7 | 1.9 |
| buf | 7 | 1.5 |
| queue | 9 | 1.3 |
| tls | 4 | 1.2 |
| req | 4 | 1 |
| fs | 5 | 0.9 |
| net | 8 | 0.7 |
| chan | 36 | 0.7 |
| slab | 6 | 0.6 |

#### Linux aarch64 (2 òstairean)

| Roinn | Àireamh shuidheachaidhean | Cuibheasachd iomaireach an luathachaidh |
| --- | ---: | ---: |
| Uile | 99 | 1.3 |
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

#### macOS aarch64 (2 innealan)

| Roinn | Àireamh shuidheachaidhean | Cuibheasachd iomaireach an luathachaidh |
| --- | ---: | ---: |
| Uile | 103 | 1.6 |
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

#### Windows x86_64 (1 òstair)

| Roinn | Àireamh shuidheachaidhean | Cuibheasachd iomaireach an luathachaidh |
| --- | ---: | ---: |
| Uile | 97 | 1.6 |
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

#### Windows aarch64 (1 òstair)

| Roinn | Àireamh shuidheachaidhean | Cuibheasachd iomaireach an luathachaidh |
| --- | ---: | ---: |
| Uile | 97 | 1.5 |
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

### Geàrr-chunntas nan suidheachaidhean

Tha an clàr gu h-ìosal a' liostadh a' bhuileachaidh hio as luaithe agus an co-fharpaiseach as fheàrr anns gach suidheachadh. Thèid an cuibheasachd iomaireach luathachaidh a thomhas a rèir bhuidhnean cothromachaidh: chan eil ach na sreathan far a bheil am modh cache-duilleig (buffered / direct), àireamh nan snàithean aig àm ruith agus an ìre bathar-cruaidh (preset, meud na duilleige, ro-innleachd ceasnachaidh, NAPI, doimhneachd na fàinne, an t-amar blocaidh) uile co-ionann a' dol a-steach don aon bhuidheann; tha e toirmisgte cuibheasachadh thar bhuidhnean. Nuair a thèid òstairean a chur còmhla, gabhar an ùine a ghabh mar chuibheasachd iomaireach de mheadhan gach òstair; cumaidh ainmean nam buileachaidhean an leabharlann a bhuannaich gu fìrinneach air gach òstair; tha aonadan na h-ùine agus a' cho-mheas luathachaidh mar a tha sa chlàr gu h-àrd.

| Suidheachadh | Buidheann | Buileachadh hio | Co-fharpaiseach as fheàrr | Ùine meadhanach hio | Ùine meadhanach a' cho-fharpaiseach | Co-mheas luathachaidh |
| --- | --- | --- | --- | ---: | ---: | ---: |
| dns/singleflight_64 | buffered / t1 / p:balanced interrupt | hio | tokio-udp | 208,529.3 | 3,649,470.8 | 17.5 |
| dns/codec_encode_query | buffered / t0 / p:legacy | hio | hickory | 46.1 | 726.5 | 15.8 |
| sync/mutex_lock | buffered / t1 / p:legacy | hio | tokio-ct | 7.2 | 82.6 | 11.4 |
| sync/rwlock_write | buffered / t1 / p:legacy | hio | tokio-ct | 6.9 | 78.1 | 11.4 |
| timer/fire_batch_virtual | buffered / t1 / p:legacy | hio | tokio-ct | 67,764.5 | 762,271.8 | 11.2 |
| sync/rwlock_read | buffered / t1 / p:legacy | hio | tokio-ct | 7.8 | 76.6 | 9.9 |
| sync/sem_round | buffered / t1 / p:legacy | hio | tokio-ct | 10.6 | 80.5 | 7.6 |
| sync/mpsc_pair | buffered / t1 / p:legacy | hio | tokio-ct | 22 | 143.4 | 6.5 |
| queue/spsc_seg_round | buffered / t0 / p:legacy | hio-spsc-seg | crossbeam-seg | 6.9 | 42 | 6.1 |
| dns/codec_decode_reply_a4 | buffered / t0 / p:legacy | hio | hickory | 173.3 | 978.7 | 5.6 |
| spawn/blocking_batch64 | buffered / t1 / p:balanced interrupt | hio | tokio | 377,633.6 | 1,886,536.5 | 5 |
| buf/split_view | buffered / t0 / p:legacy | hio-local | bytes | 5.5 | 23.1 | 4.2 |
| queue/one_round | buffered / t0 / p:legacy | hio-one | crossbeam | 4.9 | 20.4 | 4.1 |
| sync/notify_pingpong | buffered / t1 / p:legacy | hio | tokio-ct | 99.4 | 391.1 | 3.9 |
| timer/arm_cancel | buffered / t1 / p:legacy | hio | compio/smol | 38.5 | 141 | 3.7 |
| spawn/blocking_batch64 | buffered / t1 / p:legacy | hio | tokio | 125,710.8 | 447,007.6 | 3.6 |
| spawn/done | buffered / t1 / p:legacy | hio | tokio-ct/monoio/compio/smol | 91.9 | 319.6 | 3.5 |
| buf/clone_handle | buffered / t0 / p:legacy | hio-local | bytes | 6 | 19.7 | 3.3 |
| signal/recv_one | buffered / t1 / p:legacy | hio | tokio | 1,307.1 | 3,916.9 | 3 |
| signal/recv_one | buffered / t1 / p:balanced interrupt | hio | tokio | 2,675.5 | 7,855.5 | 2.9 |
| queue/spsc_seg_xthread | buffered / t0 / p:legacy | hio-spsc-seg | crossbeam-seg | 1,092,672.5 | 3,121,459.7 | 2.9 |
| chan/rt_oneshot | buffered / t1 / p:legacy | hio-chan | tokio/kanal | 212.5 | 518.6 | 2.4 |
| spawn/yield_rt | buffered / t1 / p:legacy | hio | smol/compio | 34.1 | 76.6 | 2.2 |
| sync/oneshot_rt | buffered / t1 / p:legacy | hio | tokio-ct | 50.2 | 108.1 | 2.2 |
| spawn/blocking_round | buffered / t1 / p:balanced interrupt | hio | tokio | 24,317.9 | 51,207.4 | 2.1 |
| spawn/many_batch | buffered / t1 / p:legacy | hio | monoio/compio/smol | 4,589.4 | 9,496.6 | 2.1 |
| chan/rt_multiplex4 | buffered / t1 / p:legacy | hio-chan | kanal/tokio | 47.6 | 85.9 | 1.8 |
| dns/local_udp_query | buffered / t1 / p:balanced interrupt | hio | tokio-udp | 78,604.8 | 134,482.2 | 1.7 |
| chan/spsc_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 17.6 | 29.4 | 1.7 |
| spawn/blocking_round | buffered / t1 / p:legacy | hio | tokio | 13,432.1 | 21,322.5 | 1.6 |
| chan/spsc_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/std/crossbeam | 41.6 | 64.6 | 1.6 |
| net/tcp_echo_multi_64 | buffered / t1 / p:balanced interrupt | hio | tokio | 386,126.9 | 574,524.6 | 1.5 |
| tls/pipe_64k | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 23,201,352.6 | 33,336,139.7 | 1.4 |
| fs/writev_batch | buffered / t1 / p:balanced interrupt | hio | compio | 24,019.6 | 29,779.2 | 1.2 |
| chan/wg10k | buffered / t0 / p:legacy | hio-chan-inline | crossfire-inline | 70,636.4 | 82,461.7 | 1.2 |
| req/http_concurrent_16 | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct/reqwest | 28,173.4 | 32,222.9 | 1.1 |
| fs/rand_read_4k | buffered / t1 / p:balanced interrupt | hio | compio/tokio | 4,540.5 | 5,096.6 | 1.1 |
| tls/handshake_full | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 965,703 | 1,082,276.8 | 1.1 |
| tls/handshake_resume | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 932,725.2 | 1,037,992.3 | 1.1 |
| queue/mpmc_seg_round | buffered / t0 / p:legacy | hio-mpmc-seg | crossbeam-seg | 38.2 | 42.3 | 1.1 |
| tls/echo_4k | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 86,296.2 | 93,908.9 | 1.1 |
| timer/timeout_ready | buffered / t1 / p:legacy | hio | compio/tokio-ct | 7 | 7.5 | 1.1 |
| chan/select4_bias | buffered / t0 / p:legacy | hio-chan | crossfire | 116.3 | 124.8 | 1.1 |
| chan/multiplex4 | buffered / t0 / p:legacy | hio-chan | crossfire | 38.8 | 41.5 | 1.1 |
| net/udp_batch_64 | buffered / t1 / p:balanced interrupt | hio | smol/tokio | 909,964.2 | 959,632.3 | 1.1 |
| queue/spsc_round_b1024 | buffered / t0 / p:legacy | hio-spsc | rtrb | 7.3 | 7.6 | 1 |
| slab/dense_lookup_hot | buffered / t0 / p:legacy | hio-dense | slab | 1.6 | 1.6 | 1 |
| chan/mpsc16_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/crossfire | 33.2 | 33.9 | 1 |
| buf/alloc_free_64b | buffered / t0 / p:legacy | hio-local/hio-aligned | vec/bytes | 28.1 | 28.7 | 1 |
| net/tcp_pipe_64k | buffered / t1 / p:balanced interrupt | hio | monoio/tokio/smol/compio | 30,944,940.3 | 31,550,231.7 | 1 |
| buf/alloc_free_64k | buffered / t0 / p:legacy | hio-local/hio-aligned | bytes/vec | 274 | 277.5 | 1 |
| buf/alloc_free_4k | buffered / t0 / p:legacy | hio-local/hio-aligned | bytes/vec | 63.9 | 63.6 | 1 |
| buf/alloc_free_1m | buffered / t0 / p:legacy | hio-local/hio-aligned | bytes/vec | 372.1 | 370.1 | 1 |
| queue/mpmc_round_b1024 | buffered / t0 / p:legacy | hio-mpmc | crossbeam | 19.8 | 19.7 | 1 |
| chan/mpsc8_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 33.4 | 32.8 | 1 |
| req/http_keepalive | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct/reqwest | 84,642.2 | 82,322.1 | 1 |
| net/uds_echo_64k | buffered / t1 / p:balanced interrupt | hio | monoio/smol/tokio | 18,004,438.4 | 17,499,639.4 | 1 |
| chan/spsc_one | buffered / t0 / p:legacy | hio-chan | crossbeam/crossfire/kanal | 388 | 376.1 | 1 |
| req/https_keepalive | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct/reqwest | 98,609.9 | 94,408.3 | 1 |
| fs/open_close | buffered / t1 / p:balanced interrupt | hio | compio/smol/tokio | 9,125.9 | 8,708.3 | 1 |
| chan/rt_mpmc4_b100 | buffered / t1 / p:legacy | hio-chan | kanal | 57.6 | 54.9 | 1 |
| fs/seq_read_1m | buffered / t1 / p:balanced interrupt | hio | compio/tokio | 15,718,701.8 | 14,824,444.2 | 0.9 |
| queue/mpmc_seg_xthread4 | buffered / t0 / p:legacy | hio-mpmc-seg | crossbeam-seg | 3,504,060.3 | 3,279,802 | 0.9 |
| buf/fill | buffered / t0 / p:legacy | hio-local | vec/bytes | 74.3 | 68.5 | 0.9 |
| chan/mpsc4_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 31.2 | 28.4 | 0.9 |
| chan/mpsc2_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 33.8 | 29.7 | 0.9 |
| req/http_body_64k | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct/reqwest | 165,896.7 | 145,639.3 | 0.9 |
| chan/select4_rr | buffered / t0 / p:legacy | hio-chan | crossfire | 155 | 133.7 | 0.9 |
| chan/mpmc16_unbounded | buffered / t0 / p:legacy | hio-chan | crossbeam/kanal/crossfire/flume | 51.9 | 44.5 | 0.9 |
| chan/oneshot_rt | buffered / t1 / p:legacy | hio-chan | crossfire/kanal/tokio | 577.8 | 495.1 | 0.9 |
| net/tcp_conn_rate | buffered / t1 / p:balanced interrupt | hio | compio/tokio | 180,302.8 | 154,103.2 | 0.9 |
| chan/rt_mpsc4_b100 | buffered / t1 / p:legacy | hio-chan | kanal/crossfire | 56.9 | 47.4 | 0.8 |
| chan/rt_select4_rr | buffered / t1 / p:legacy | hio-chan | kanal/tokio | 101.4 | 84.1 | 0.8 |
| chan/mpsc1_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam/std | 35.1 | 28.9 | 0.8 |
| chan/select4_rand | buffered / t0 / p:legacy | hio-chan | crossfire | 161.1 | 130.7 | 0.8 |
| fs/seq_write_1m | buffered / t1 / p:balanced interrupt | hio | smol/compio/tokio | 53,246,012.8 | 43,034,636.1 | 0.8 |
| chan/mpmc2_b100 | buffered / t0 / p:legacy | hio-chan | crossbeam/crossfire/kanal | 91.7 | 73.8 | 0.8 |
| slab/dense_insert_remove | buffered / t0 / p:legacy | hio-dense | slab | 4.3 | 3.4 | 0.8 |
| slab/gen_lookup_hot | buffered / t0 / p:legacy | hio-gen | slotmap/slab | 2.1 | 1.6 | 0.8 |
| chan/mpmc4_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 125.2 | 95.8 | 0.8 |
| chan/rt_spsc_b100 | buffered / t1 / p:legacy | hio-chan | crossfire | 48.2 | 35.3 | 0.7 |
| chan/mpmc8_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/crossfire/flume | 51.6 | 36.8 | 0.7 |
| chan/rt_spsc_park | buffered / t1 / p:legacy | hio-chan | kanal | 280.9 | 194.6 | 0.7 |
| net/udp_pingpong | buffered / t1 / p:balanced interrupt | hio | monoio/compio/smol/tokio | 35,614.3 | 23,135.5 | 0.6 |
| chan/mpmc8_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam | 150.9 | 97.6 | 0.6 |
| net/tcp_proxy_4k | buffered / t1 / p:balanced interrupt | hio | compio/tokio/monoio | 89,284 | 57,717.1 | 0.6 |
| net/tcp_echo_64b | buffered / t1 / p:balanced interrupt | hio | monoio/tokio/compio/smol | 39,010.2 | 25,149.2 | 0.6 |
| chan/async_spsc_b100 | buffered / t1 / p:legacy | hio-chan | crossfire | 54.3 | 34.8 | 0.6 |
| chan/mpmc2_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam/flume | 49 | 31.2 | 0.6 |
| dns/cache_hit | buffered / t1 / p:balanced interrupt | hio | tokio-table | 27.6 | 17.6 | 0.6 |
| chan/rt_mpsc4_park | buffered / t1 / p:legacy | hio-chan | kanal | 349.4 | 220.7 | 0.6 |
| chan/mpsc4_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 202.6 | 121.8 | 0.6 |
| chan/mpmc4_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam/flume | 53.1 | 31.4 | 0.6 |
| chan/mpsc8_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 300 | 176.1 | 0.6 |
| queue/spsc_xthread_b1024 | buffered / t0 / p:legacy | hio-spsc | rtrb/crossbeam | 1,374,642.8 | 754,066.8 | 0.5 |
| queue/mpmc_xthread4_b1024 | buffered / t0 / p:legacy | hio-mpmc | crossbeam | 6,286,830.3 | 3,401,037.2 | 0.5 |
| slab/gen_insert_remove | buffered / t0 / p:legacy | hio-gen | slotmap/slab | 6.2 | 3.3 | 0.5 |
| slab/lookup_hot | buffered / t0 / p:legacy | hio-slab | slotmap/slab | 3.2 | 1.6 | 0.5 |
| chan/mpsc2_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 179.7 | 84.9 | 0.5 |
| chan/mpsc1_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/std/kanal | 148.6 | 68.5 | 0.5 |
| chan/mpsc16_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 530.9 | 191.5 | 0.4 |
| chan/mpmc16_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/kanal/crossbeam/flume | 357.4 | 114.3 | 0.3 |
| slab/insert_remove | buffered / t0 / p:legacy | hio-slab | slab/slotmap | 12.1 | 3.4 | 0.3 |

![Luathsachd ginoimeachd mheadhanaich hio an coimeas ris an farraigeas as fheàrr](https://x-0.kdns.fr/NaFFNfwPlp65d1zMgihO_3XxlpNAkNDt9rpaPrl3_Yw)


Chaidh an dàta a chruinneachadh le `./bench/bench.js` tro cho-chruinneachadh dùthchasach air gach òstair, agus gabhar meadhan nan sampall; ma tha claonadh iomlan sampail nas àirde na 10% den mheadhan, no ma tha P95 nas àirde na 1.5 uair a' mheadhan, nìthear ath-thomhas, gabhar a' bhuidheann le sgapadh nas lugha agus clàrar an àireamh ath-thomhasan. Tha an dàta amh iomlan airson nan sreathan a chaidh a leigeil seachad agus nan sreathan eile air a chumail ann an `bench/bench/data/*.json`, agus chan eil e air a ghabhail a-steach ann an cuibheasachadh sam bith.