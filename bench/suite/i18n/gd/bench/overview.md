## Tomhas Coitchead

Deuchainn de cho-chruinneachadh dùthchasach air fìor-innealan thar 11 òstairean. Chithear na leabharlannan agus na h-ùine-ruithe a thathar a' coimeas anns an earrann mhion-fhiosrachaidh. Tha meadhan geoimeatrach an luathachaidh thar nan 103 suidheachadh coimeasach gu lèir aig ×1.5, air a gheàrr-chunntas a rèir roinne mar a leanas; cunntar gach suidheachadh aon turas a-mhàin gus nach faigh roinnean le barrachd shuidheachaidhean làmh an uachdair air roinnean eile.

### Foir-shealladh air a' chuibheasachd iomaireach

| Roinn | Àireamh shuidheachaidhean | Cuibheasachd iomaireach an luathachaidh |
| --- | ---: | ---: |
| Gu lèir | 103 | 1.5 |
| sync | 7 | 6.6 |
| dns | 5 | 4.7 |
| timer | 3 | 3.7 |
| signal | 2 | 3.1 |
| spawn | 7 | 2.5 |
| queue | 9 | 1.5 |
| buf | 7 | 1.4 |
| fs | 5 | 1.2 |
| tls | 4 | 1.1 |
| chan | 36 | 1 |
| net | 8 | 1 |
| req | 4 | 1 |
| slab | 6 | 0.6 |

### Ìrean àrd-ùrlair

#### Linux x86_64 (5 innealan)

| Roinn | Àireamh shuidheachaidhean | Cuibheasachd iomaireach an luathachaidh |
| --- | ---: | ---: |
| Uile | 103 | 1.3 |
| sync | 7 | 4.6 |
| dns | 5 | 3.8 |
| timer | 3 | 3 |
| signal | 2 | 2.4 |
| spawn | 7 | 2 |
| queue | 9 | 1.6 |
| buf | 7 | 1.5 |
| fs | 5 | 1.2 |
| tls | 4 | 1.1 |
| req | 4 | 1 |
| net | 8 | 0.9 |
| chan | 36 | 0.8 |
| slab | 6 | 0.6 |

#### Linux aarch64 (2 òstairean)

| Roinn | Àireamh shuidheachaidhean | Cuibheasachd iomaireach an luathachaidh |
| --- | ---: | ---: |
| Gu lèir | 99 | 1.5 |
| timer | 3 | 7 |
| sync | 7 | 5.2 |
| dns | 5 | 3.3 |
| signal | 1 | 2.9 |
| spawn | 5 | 2.5 |
| fs | 5 | 2 |
| buf | 7 | 1.5 |
| queue | 9 | 1.4 |
| chan | 36 | 1.1 |
| tls | 4 | 1 |
| net | 7 | 1 |
| req | 4 | 0.8 |
| slab | 6 | 0.7 |

#### macOS aarch64 (2 innealan)

| Roinn | Àireamh shuidheachaidhean | Cuibheasachd iomaireach an luathachaidh |
| --- | ---: | ---: |
| Uile | 103 | 1.7 |
| sync | 7 | 23.7 |
| signal | 2 | 6.1 |
| dns | 5 | 6 |
| spawn | 7 | 3.5 |
| timer | 3 | 3.4 |
| queue | 9 | 1.5 |
| chan | 36 | 1.2 |
| net | 8 | 1.1 |
| buf | 7 | 1 |
| fs | 5 | 1 |
| req | 4 | 1 |
| tls | 4 | 0.9 |
| slab | 6 | 0.6 |

#### Windows x86_64 (1 òstair)

| Roinn | Àireamh shuidheachaidhean | Cuibheasachd iomaireach an luathachaidh |
| --- | ---: | ---: |
| Uile | 97 | 1.6 |
| dns | 5 | 9.9 |
| sync | 7 | 6.3 |
| timer | 3 | 3.8 |
| tls | 4 | 2.7 |
| spawn | 5 | 2.1 |
| queue | 9 | 1.7 |
| buf | 7 | 1.6 |
| chan | 36 | 1.2 |
| req | 4 | 1.2 |
| fs | 5 | 1 |
| net | 6 | 1 |
| slab | 6 | 0.6 |

#### Windows aarch64 (1 òstair)

| Roinn | Àireamh shuidheachaidhean | Cuibheasachd iomaireach an luathachaidh |
| --- | ---: | ---: |
| Uile | 97 | 1.7 |
| dns | 5 | 7.8 |
| sync | 7 | 5.1 |
| spawn | 5 | 4.8 |
| timer | 3 | 3.8 |
| queue | 9 | 1.6 |
| buf | 7 | 1.5 |
| fs | 5 | 1.4 |
| req | 4 | 1.2 |
| net | 6 | 1.2 |
| chan | 36 | 1.2 |
| tls | 4 | 1 |
| slab | 6 | 0.7 |

### Geàrr-chunntas nan suidheachaidhean

Tha an clàr gu h-ìosal a' liostadh a' bhuileachaidh hio as luaithe agus an co-fharpaiseach as fheàrr anns gach suidheachadh. Thèid an cuibheasachd iomaireach luathachaidh a thomhas a rèir bhuidhnean cothromachaidh: chan eil ach na sreathan far a bheil am modh cache-duilleig (buffered / direct), àireamh nan snàithean aig àm ruith agus an ìre bathar-cruaidh (preset, meud na duilleige, ro-innleachd ceasnachaidh, NAPI, doimhneachd na fàinne, an t-amar blocaidh) uile co-ionann a' dol a-steach don aon bhuidheann; tha e toirmisgte cuibheasachadh thar bhuidhnean. Nuair a thèid òstairean a chur còmhla, gabhar an ùine a ghabh mar chuibheasachd iomaireach de mheadhan gach òstair; cumaidh ainmean nam buileachaidhean an leabharlann a bhuannaich gu fìrinneach air gach òstair; tha aonadan na h-ùine agus a' cho-mheas luathachaidh mar a tha sa chlàr gu h-àrd.

| Suidheachadh | Buidheann | Buileachadh hio | Co-fharpaiseach as fheàrr | Ùine meadhanach hio | Ùine meadhanach a' cho-fharpaiseach | Co-mheas luathachaidh |
| --- | --- | --- | --- | ---: | ---: | ---: |
| dns/singleflight_64 | buffered / t1 / p:balanced interrupt | hio | tokio-udp | 203,023.4 | 3,783,823.1 | 18.6 |
| dns/codec_encode_query | buffered / t0 / p:legacy | hio | hickory | 44.2 | 703.2 | 15.9 |
| timer/fire_batch_virtual | buffered / t1 / p:legacy | hio | tokio-ct | 61,316.2 | 753,460.9 | 12.3 |
| sync/rwlock_write | buffered / t1 / p:legacy | hio | tokio-ct | 7.1 | 78.4 | 11.1 |
| sync/mutex_lock | buffered / t1 / p:legacy | hio | tokio-ct | 7.4 | 81.2 | 11 |
| sync/rwlock_read | buffered / t1 / p:legacy | hio | tokio-ct | 7.8 | 77.5 | 9.9 |
| sync/sem_round | buffered / t1 / p:legacy | hio | tokio-ct | 10.7 | 81 | 7.6 |
| sync/mpsc_pair | buffered / t1 / p:legacy | hio | tokio-ct | 22.1 | 144.4 | 6.5 |
| queue/spsc_seg_round | buffered / t0 / p:legacy | hio-spsc-seg | crossbeam-seg | 6.8 | 42.5 | 6.2 |
| dns/codec_decode_reply_a4 | buffered / t0 / p:legacy | hio | hickory | 174.8 | 989.7 | 5.7 |
| queue/one_round | buffered / t0 / p:legacy | hio-one | crossbeam | 5 | 20.9 | 4.2 |
| sync/notify_pingpong | buffered / t1 / p:legacy | hio | tokio-ct | 98.6 | 396.8 | 4 |
| buf/split_view | buffered / t0 / p:legacy | hio-local | bytes | 5.6 | 21.6 | 3.9 |
| timer/arm_cancel | buffered / t1 / p:legacy | hio | compio/smol | 38.7 | 143.6 | 3.7 |
| spawn/done | buffered / t1 / p:legacy | hio | tokio-ct/monoio/compio | 91.6 | 337.4 | 3.7 |
| spawn/blocking_batch64 | buffered / t1 / p:legacy | hio | tokio | 126,064.4 | 463,424 | 3.7 |
| buf/clone_handle | buffered / t0 / p:legacy | hio-local | bytes | 5.9 | 19.8 | 3.3 |
| signal/recv_one | buffered / t1 / p:legacy | hio | tokio | 1,194.4 | 3,766.2 | 3.2 |
| queue/spsc_seg_xthread | buffered / t0 / p:legacy | hio-spsc-seg | crossbeam-seg | 1,046,103.3 | 3,203,437.9 | 3.1 |
| signal/recv_one | buffered / t1 / p:balanced interrupt | hio | tokio | 2,570.3 | 7,845.8 | 3.1 |
| spawn/blocking_batch64 | buffered / t1 / p:balanced interrupt | hio | tokio | 358,874.8 | 1,009,387.2 | 2.8 |
| chan/rt_oneshot | buffered / t1 / p:legacy | hio-chan | tokio | 186.4 | 490.1 | 2.6 |
| sync/oneshot_rt | buffered / t1 / p:legacy | hio | tokio-ct | 46.7 | 106.1 | 2.3 |
| spawn/yield_rt | buffered / t1 / p:legacy | hio | smol/compio | 34 | 77.1 | 2.3 |
| spawn/many_batch | buffered / t1 / p:legacy | hio | monoio/compio/smol | 4,316.4 | 9,564 | 2.2 |
| chan/rt_multiplex4 | buffered / t1 / p:legacy | hio-chan | kanal/tokio | 39.1 | 80.1 | 2 |
| spawn/blocking_round | buffered / t1 / p:balanced interrupt | hio | tokio | 24,618 | 50,272.1 | 2 |
| fs/writev_batch | buffered / t1 / p:balanced interrupt | hio | compio | 15,152.3 | 30,325.1 | 2 |
| dns/local_udp_query | buffered / t1 / p:balanced interrupt | hio | tokio-udp | 76,071.2 | 135,259 | 1.8 |
| chan/spsc_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/std/crossbeam | 17.7 | 28.7 | 1.6 |
| net/tcp_echo_multi_64 | buffered / t1 / p:balanced interrupt | hio | tokio | 341,455.7 | 544,495.2 | 1.6 |
| spawn/blocking_round | buffered / t1 / p:legacy | hio | tokio | 11,407.3 | 17,928.3 | 1.6 |
| chan/mpsc16_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/crossfire | 23.5 | 34 | 1.4 |
| chan/mpsc8_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 22.8 | 32.5 | 1.4 |
| chan/mpsc4_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 22 | 28.3 | 1.3 |
| chan/rt_spsc_b100 | buffered / t1 / p:legacy | hio-chan | kanal/crossfire | 28 | 35.5 | 1.3 |
| chan/rt_mpsc4_b100 | buffered / t1 / p:legacy | hio-chan | kanal/crossfire | 36.2 | 45.1 | 1.2 |
| fs/open_close | buffered / t1 / p:balanced interrupt | hio | compio/smol | 7,296.6 | 8,920.4 | 1.2 |
| net/udp_batch_64 | buffered / t1 / p:balanced interrupt | hio | monoio/tokio/smol | 796,262.8 | 972,465.5 | 1.2 |
| tls/handshake_resume | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 842,787.1 | 1,026,501.8 | 1.2 |
| fs/rand_read_4k | buffered / t1 / p:balanced interrupt | hio | compio/tokio | 4,325.5 | 5,182.1 | 1.2 |
| chan/rt_mpmc4_b100 | buffered / t1 / p:legacy | hio-chan | kanal | 43 | 51.2 | 1.2 |
| net/uds_echo_64k | buffered / t1 / p:balanced interrupt | hio | tokio/monoio/smol | 15,103,252.7 | 17,989,342.7 | 1.2 |
| tls/handshake_full | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 999,597.1 | 1,160,776 | 1.2 |
| chan/wg10k | buffered / t0 / p:legacy | hio-chan-inline | crossfire-inline | 71,386 | 82,872.2 | 1.2 |
| chan/select4_bias | buffered / t0 / p:legacy | hio-chan | crossfire | 107.8 | 123.3 | 1.1 |
| timer/timeout_ready | buffered / t1 / p:legacy | hio | compio/tokio-ct | 6.5 | 7.4 | 1.1 |
| tls/pipe_64k | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 22,794,440.3 | 25,745,814.2 | 1.1 |
| queue/spsc_round_b1024 | buffered / t0 / p:legacy | hio-spsc | rtrb | 6.8 | 7.7 | 1.1 |
| queue/mpmc_seg_round | buffered / t0 / p:legacy | hio-mpmc-seg | crossbeam-seg | 37.7 | 42.5 | 1.1 |
| chan/mpsc2_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 26.4 | 29.4 | 1.1 |
| chan/async_spsc_b100 | buffered / t1 / p:legacy | hio-chan | crossfire/kanal | 32.2 | 35.6 | 1.1 |
| req/http_concurrent_16 | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct | 29,233.7 | 31,168.9 | 1.1 |
| chan/mpmc16_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/crossfire/flume | 36.9 | 39 | 1.1 |
| chan/rt_select4_rr | buffered / t1 / p:legacy | hio-chan | kanal/tokio | 76.3 | 79.9 | 1 |
| net/tcp_pipe_64k | buffered / t1 / p:balanced interrupt | hio | monoio/smol/tokio | 31,571,763.2 | 32,405,630.5 | 1 |
| buf/alloc_free_1m | buffered / t0 / p:legacy | hio-local/hio-aligned | vec/bytes | 207.5 | 210.1 | 1 |
| queue/mpmc_seg_xthread4 | buffered / t0 / p:legacy | hio-mpmc-seg | crossbeam-seg | 3,226,426.7 | 3,256,354.7 | 1 |
| tls/echo_4k | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 89,890.7 | 90,119.8 | 1 |
| buf/alloc_free_64k | buffered / t0 / p:legacy | hio-local/hio-aligned | bytes/vec | 169.1 | 169.3 | 1 |
| buf/alloc_free_4k | buffered / t0 / p:legacy | hio-local | vec | 62.4 | 62.3 | 1 |
| buf/alloc_free_64b | buffered / t0 / p:legacy | hio-local/hio-aligned | vec/bytes | 25.7 | 25.5 | 1 |
| chan/mpmc4_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 97.1 | 95.7 | 1 |
| req/http_keepalive | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct/reqwest | 84,435.4 | 83,187.5 | 1 |
| slab/dense_lookup_hot | buffered / t0 / p:legacy | hio-dense | slab | 1.6 | 1.6 | 1 |
| fs/seq_read_1m | buffered / t1 / p:balanced interrupt | hio | compio/tokio | 15,967,201 | 15,559,686.6 | 1 |
| queue/mpmc_round_b1024 | buffered / t0 / p:legacy | hio-mpmc | crossbeam | 20.3 | 19.6 | 1 |
| fs/seq_write_1m | buffered / t1 / p:balanced interrupt | hio | smol/compio/tokio | 43,953,092.3 | 41,782,183.8 | 1 |
| chan/multiplex4 | buffered / t0 / p:legacy | hio-chan | crossfire | 40.2 | 38.2 | 0.9 |
| buf/fill | buffered / t0 / p:legacy | hio-local | vec/bytes | 71.8 | 68 | 0.9 |
| chan/oneshot_rt | buffered / t1 / p:legacy | hio-chan | crossfire/tokio | 499.6 | 467.7 | 0.9 |
| req/https_keepalive | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct/reqwest | 98,229 | 90,672.8 | 0.9 |
| chan/mpmc8_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/flume | 38.6 | 35.5 | 0.9 |
| chan/mpmc4_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam/flume | 35.3 | 32.4 | 0.9 |
| net/tcp_conn_rate | buffered / t1 / p:balanced interrupt | hio | compio/tokio/monoio | 172,599.5 | 156,518.1 | 0.9 |
| chan/mpsc8_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 188.9 | 170.9 | 0.9 |
| req/http_body_64k | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct/reqwest | 146,913 | 132,760.1 | 0.9 |
| chan/spsc_one | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 375.2 | 333.3 | 0.9 |
| chan/mpsc4_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 133.1 | 114 | 0.9 |
| chan/spsc_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/std/crossbeam | 64.6 | 54.6 | 0.8 |
| chan/mpmc8_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 117.7 | 96.6 | 0.8 |
| chan/mpmc2_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/kanal/crossbeam | 84.2 | 69 | 0.8 |
| chan/mpsc1_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/std | 35.1 | 28.7 | 0.8 |
| slab/dense_insert_remove | buffered / t0 / p:legacy | hio-dense | slab | 4.3 | 3.4 | 0.8 |
| chan/rt_spsc_park | buffered / t1 / p:legacy | hio-chan | kanal | 209.4 | 166.2 | 0.8 |
| chan/mpsc2_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 105.7 | 83.6 | 0.8 |
| chan/mpmc16_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/kanal/crossbeam/flume | 152.3 | 118.7 | 0.8 |
| chan/select4_rr | buffered / t0 / p:legacy | hio-chan | crossfire | 152.9 | 117.5 | 0.8 |
| slab/gen_lookup_hot | buffered / t0 / p:legacy | hio-gen | slotmap/slab | 2.1 | 1.6 | 0.8 |
| net/tcp_proxy_4k | buffered / t1 / p:balanced interrupt | hio | compio/tokio/monoio | 78,135.5 | 59,192.2 | 0.8 |
| net/udp_pingpong | buffered / t1 / p:balanced interrupt | hio | monoio/compio/tokio/smol | 31,061.5 | 23,376.4 | 0.8 |
| dns/cache_hit | buffered / t1 / p:balanced interrupt | hio | tokio-table | 24.1 | 17.9 | 0.7 |
| net/tcp_echo_64b | buffered / t1 / p:balanced interrupt | hio | compio/tokio/monoio/smol | 35,102.4 | 25,767.8 | 0.7 |
| chan/mpsc1_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/std | 88.1 | 64.6 | 0.7 |
| queue/spsc_xthread_b1024 | buffered / t0 / p:legacy | hio-spsc | rtrb/crossbeam | 1,122,607.5 | 801,599.7 | 0.7 |
| queue/mpmc_xthread4_b1024 | buffered / t0 / p:legacy | hio-mpmc | crossbeam | 5,977,265.4 | 4,181,019.4 | 0.7 |
| chan/rt_mpsc4_park | buffered / t1 / p:legacy | hio-chan | kanal | 278.5 | 188.7 | 0.7 |
| slab/gen_insert_remove | buffered / t0 / p:legacy | hio-gen | slotmap/slab | 5 | 3.3 | 0.7 |
| chan/mpmc2_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/flume/crossbeam | 46.6 | 29.9 | 0.6 |
| chan/mpsc16_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 266.2 | 169.8 | 0.6 |
| chan/select4_rand | buffered / t0 / p:legacy | hio-chan | crossfire | 171.6 | 106.8 | 0.6 |
| slab/lookup_hot | buffered / t0 / p:legacy | hio-slab | slotmap/slab | 2.9 | 1.6 | 0.5 |
| slab/insert_remove | buffered / t0 / p:legacy | hio-slab | slotmap/slab | 10.4 | 3.3 | 0.3 |

![Meadhan geoimeatrach luathachaidh hio an coimeas ris a’ cho-fharpaiseach as fheàrr](https://x-0.kdns.fr/0vsZkNMA3zQj4yIAPV_QJqKPww7TjbFdG9vgXtpQKwU)


Chaidh an dàta a chruinneachadh le `./bench/bench.js` tro cho-chruinneachadh dùthchasach air gach òstair, agus gabhar meadhan nan sampall; ma tha claonadh iomlan sampail nas àirde na 10% den mheadhan, no ma tha P95 nas àirde na 1.5 uair a' mheadhan, nìthear ath-thomhas, gabhar a' bhuidheann le sgapadh nas lugha agus clàrar an àireamh ath-thomhasan. Tha an dàta amh iomlan airson nan sreathan a chaidh a leigeil seachad agus nan sreathan eile air a chumail ann an `bench/bench/data/*.json`, agus chan eil e air a ghabhail a-steach ann an cuibheasachadh sam bith.