## Tomhas Coitchead

Deuchainn chompilaidh tùsail air 11 dh'òstair fìor; faighar na leabharlannan is na runtime a bha an sàs anns a' choimeas san earrann mion-sonra. Tha an t-astar meadhanach geoimeatraidh thar nan 103 suidheachadh coimeasail aig ×1.4, cuimsichte a rèir roinn mar a leanas; tha gach suidheachadh air a chunntadh aon uair a-mhàin, gus nach eugmaich roinnean le barrachd suidheachadh roinnean eile.

### Foir-shealladh air a' chuibheasachd iomaireach

| Roinn | Àireamh shuidheachaidhean | Cuibheasachd iomaireach an luathachaidh |
| --- | ---: | ---: |
| Uile | 103 | 1.4 |
| sync | 7 | 6.6 |
| dns | 5 | 4.4 |
| timer | 3 | 3.8 |
| signal | 2 | 3 |
| spawn | 7 | 2.6 |
| queue | 9 | 1.5 |
| buf | 7 | 1.4 |
| tls | 4 | 1.1 |
| fs | 5 | 1.1 |
| chan | 36 | 1 |
| net | 8 | 1 |
| req | 4 | 1 |
| slab | 6 | 0.7 |

### Ìrean àrd-ùrlair

#### Linux x86_64 (5 innealan)

| Roinn | Àireamh shuidheachaidhean | Cuibheasachd iomaireach an luathachaidh |
| --- | ---: | ---: |
| Uile | 103 | 1.3 |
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

#### Linux aarch64 (2 òstairean)

| Roinn | Àireamh shuidheachaidhean | Cuibheasachd iomaireach an luathachaidh |
| --- | ---: | ---: |
| Uile | 99 | 1.4 |
| timer | 3 | 6.9 |
| sync | 7 | 5.3 |
| dns | 5 | 3.1 |
| signal | 1 | 2.7 |
| spawn | 5 | 2.6 |
| buf | 7 | 1.5 |
| queue | 9 | 1.3 |
| chan | 36 | 1.1 |
| fs | 5 | 1.1 |
| net | 7 | 1 |
| req | 4 | 0.9 |
| tls | 4 | 0.9 |
| slab | 6 | 0.7 |

#### macOS aarch64 (2 innealan)

| Roinn | Àireamh shuidheachaidhean | Cuibheasachd iomaireach an luathachaidh |
| --- | ---: | ---: |
| Uile | 103 | 1.7 |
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

#### Windows x86_64 (1 òstair)

| Roinn | Àireamh shuidheachaidhean | Cuibheasachd iomaireach an luathachaidh |
| --- | ---: | ---: |
| Uile | 97 | 1.7 |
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

#### Windows aarch64 (1 òstair)

| Roinn | Àireamh shuidheachaidhean | Cuibheasachd iomaireach an luathachaidh |
| --- | ---: | ---: |
| Uile | 97 | 1.6 |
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

### Geàrr-chunntas nan suidheachaidhean

Tha an clàr gu h-ìosal a' liostadh a' bhuileachaidh hio as luaithe agus an co-fharpaiseach as fheàrr anns gach suidheachadh. Thèid an cuibheasachd iomaireach luathachaidh a thomhas a rèir bhuidhnean cothromachaidh: chan eil ach na sreathan far a bheil am modh cache-duilleig (buffered / direct), àireamh nan snàithean aig àm ruith agus an ìre bathar-cruaidh (preset, meud na duilleige, ro-innleachd ceasnachaidh, NAPI, doimhneachd na fàinne, an t-amar blocaidh) uile co-ionann a' dol a-steach don aon bhuidheann; tha e toirmisgte cuibheasachadh thar bhuidhnean. Nuair a thèid òstairean a chur còmhla, gabhar an ùine a ghabh mar chuibheasachd iomaireach de mheadhan gach òstair; cumaidh ainmean nam buileachaidhean an leabharlann a bhuannaich gu fìrinneach air gach òstair; tha aonadan na h-ùine agus a' cho-mheas luathachaidh mar a tha sa chlàr gu h-àrd.

| Suidheachadh | Buidheann | Buileachadh hio | Co-fharpaiseach as fheàrr | Ùine meadhanach hio | Ùine meadhanach a' cho-fharpaiseach | Co-mheas luathachaidh |
| --- | --- | --- | --- | ---: | ---: | ---: |
| dns/singleflight_64 | buffered / t1 / p:balanced interrupt | hio | tokio-udp | 210,627.6 | 3,511,690.6 | 16.7 |
| dns/codec_encode_query | buffered / t0 / p:legacy | hio | hickory | 46.1 | 697.8 | 15.1 |
| timer/fire_batch_virtual | buffered / t1 / p:legacy | hio | tokio-ct | 61,420.4 | 754,298.7 | 12.3 |
| sync/mutex_lock | buffered / t1 / p:legacy | hio | tokio-ct | 7.2 | 82.3 | 11.4 |
| sync/rwlock_write | buffered / t1 / p:legacy | hio | tokio-ct | 6.9 | 78.4 | 11.3 |
| sync/rwlock_read | buffered / t1 / p:legacy | hio | tokio-ct | 7.9 | 77.4 | 9.8 |
| sync/sem_round | buffered / t1 / p:legacy | hio | tokio-ct | 10.7 | 82.4 | 7.7 |
| sync/mpsc_pair | buffered / t1 / p:legacy | hio | tokio-ct | 22.9 | 143.1 | 6.2 |
| queue/spsc_seg_round | buffered / t0 / p:legacy | hio-spsc-seg | crossbeam-seg | 7 | 42.7 | 6.1 |
| dns/codec_decode_reply_a4 | buffered / t0 / p:legacy | hio | hickory | 175.6 | 980 | 5.6 |
| queue/one_round | buffered / t0 / p:legacy | hio-one | crossbeam | 5 | 20.5 | 4.1 |
| buf/split_view | buffered / t0 / p:legacy | hio-local | bytes | 5.5 | 22.1 | 4 |
| sync/notify_pingpong | buffered / t1 / p:legacy | hio | tokio-ct | 100.1 | 392.2 | 3.9 |
| timer/arm_cancel | buffered / t1 / p:legacy | hio | compio/smol | 38.2 | 143.2 | 3.7 |
| spawn/blocking_batch64 | buffered / t1 / p:legacy | hio | tokio | 126,064.4 | 463,424 | 3.7 |
| spawn/done | buffered / t1 / p:legacy | hio | tokio-ct/monoio/compio/smol | 90.3 | 325.7 | 3.6 |
| spawn/blocking_batch64 | buffered / t1 / p:balanced interrupt | hio | tokio | 327,919.9 | 1,149,358.4 | 3.5 |
| buf/clone_handle | buffered / t0 / p:legacy | hio-local | bytes | 5.9 | 20.2 | 3.4 |
| signal/recv_one | buffered / t1 / p:legacy | hio | tokio | 1,194.4 | 3,766.2 | 3.2 |
| queue/spsc_seg_xthread | buffered / t0 / p:legacy | hio-spsc-seg | crossbeam-seg | 952,281.9 | 2,972,176.9 | 3.1 |
| signal/recv_one | buffered / t1 / p:balanced interrupt | hio | tokio | 2,459.8 | 7,222.3 | 2.9 |
| chan/rt_oneshot | buffered / t1 / p:legacy | hio-chan | tokio | 185.1 | 514.9 | 2.8 |
| spawn/yield_rt | buffered / t1 / p:legacy | hio | smol/compio | 33.3 | 77.1 | 2.3 |
| sync/oneshot_rt | buffered / t1 / p:legacy | hio | tokio-ct | 45.9 | 104.3 | 2.3 |
| spawn/many_batch | buffered / t1 / p:legacy | hio | monoio/compio/smol | 4,229.8 | 9,433.8 | 2.2 |
| chan/rt_multiplex4 | buffered / t1 / p:legacy | hio-chan | kanal/tokio | 38.9 | 79.8 | 2.1 |
| spawn/blocking_round | buffered / t1 / p:balanced interrupt | hio | tokio | 24,470.2 | 48,492.6 | 2 |
| chan/spsc_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 16.6 | 28.5 | 1.7 |
| dns/local_udp_query | buffered / t1 / p:balanced interrupt | hio | tokio-udp | 77,906.5 | 130,889.2 | 1.7 |
| net/tcp_echo_multi_64 | buffered / t1 / p:balanced interrupt | hio | tokio | 341,455.7 | 544,495.2 | 1.6 |
| spawn/blocking_round | buffered / t1 / p:legacy | hio | tokio | 11,407.3 | 17,928.3 | 1.6 |
| chan/mpsc16_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/crossfire | 23.4 | 33.5 | 1.4 |
| chan/rt_mpsc4_b100 | buffered / t1 / p:legacy | hio-chan | kanal/crossfire | 36.3 | 45.1 | 1.2 |
| chan/mpsc4_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 23 | 28.4 | 1.2 |
| net/udp_batch_64 | buffered / t1 / p:balanced interrupt | hio | monoio/tokio/smol/compio | 790,195.4 | 971,155.9 | 1.2 |
| chan/mpsc8_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 26.1 | 32.1 | 1.2 |
| chan/rt_spsc_b100 | buffered / t1 / p:legacy | hio-chan | crossfire | 28.5 | 34.7 | 1.2 |
| fs/writev_batch | buffered / t1 / p:balanced interrupt | hio | compio | 24,347.4 | 29,563.7 | 1.2 |
| chan/mpmc16_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/flume | 34.1 | 41.2 | 1.2 |
| tls/handshake_resume | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 880,695.1 | 1,059,626.7 | 1.2 |
| chan/wg10k | buffered / t0 / p:legacy | hio-chan-inline | crossfire-inline | 70,254 | 83,000.3 | 1.2 |
| chan/rt_mpmc4_b100 | buffered / t1 / p:legacy | hio-chan | kanal | 43.6 | 51.5 | 1.2 |
| timer/timeout_ready | buffered / t1 / p:legacy | hio | compio/tokio-ct | 6.4 | 7.6 | 1.2 |
| queue/spsc_round_b1024 | buffered / t0 / p:legacy | hio-spsc | rtrb | 6.7 | 7.7 | 1.2 |
| net/uds_echo_64k | buffered / t1 / p:balanced interrupt | hio | monoio/smol/tokio | 14,785,871.4 | 17,031,172 | 1.2 |
| chan/mpsc2_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 25.9 | 29.4 | 1.1 |
| fs/rand_read_4k | buffered / t1 / p:balanced interrupt | hio | compio/tokio | 4,439.9 | 5,009.8 | 1.1 |
| fs/open_close | buffered / t1 / p:balanced interrupt | hio | compio/smol/tokio | 8,086.2 | 8,997.1 | 1.1 |
| queue/mpmc_seg_round | buffered / t0 / p:legacy | hio-mpmc-seg | crossbeam-seg | 38 | 42.1 | 1.1 |
| chan/select4_bias | buffered / t0 / p:legacy | hio-chan | crossfire | 106.9 | 117.8 | 1.1 |
| tls/pipe_64k | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 23,520,197.9 | 25,752,296.3 | 1.1 |
| tls/handshake_full | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 1,037,185.9 | 1,115,648.5 | 1.1 |
| queue/mpmc_seg_xthread4 | buffered / t0 / p:legacy | hio-mpmc-seg | crossbeam-seg | 3,078,827.7 | 3,311,215.5 | 1.1 |
| req/http_concurrent_16 | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct/reqwest | 28,299.6 | 30,429.8 | 1.1 |
| chan/async_spsc_b100 | buffered / t1 / p:legacy | hio-chan | crossfire | 32.4 | 34.5 | 1.1 |
| chan/rt_select4_rr | buffered / t1 / p:legacy | hio-chan | kanal/tokio | 76.1 | 80.3 | 1.1 |
| tls/echo_4k | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 86,775.5 | 90,565.8 | 1 |
| slab/dense_lookup_hot | buffered / t0 / p:legacy | hio-dense | slab | 1.7 | 1.7 | 1 |
| net/tcp_pipe_64k | buffered / t1 / p:balanced interrupt | hio | compio/monoio/smol/tokio | 31,074,661.4 | 31,404,735.6 | 1 |
| chan/mpmc8_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/flume | 36.9 | 36.9 | 1 |
| buf/alloc_free_64k | buffered / t0 / p:legacy | hio-local/hio-aligned | bytes/vec | 175.9 | 173.5 | 1 |
| queue/mpmc_round_b1024 | buffered / t0 / p:legacy | hio-mpmc | crossbeam | 20.1 | 19.8 | 1 |
| req/http_keepalive | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct | 80,166.4 | 78,857.3 | 1 |
| buf/alloc_free_1m | buffered / t0 / p:legacy | hio-local | bytes/vec | 207.8 | 203.2 | 1 |
| req/http_body_64k | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct/reqwest | 137,617.1 | 132,840 | 1 |
| buf/alloc_free_4k | buffered / t0 / p:legacy | hio-local | bytes/vec | 65.8 | 63.3 | 1 |
| chan/spsc_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/std/crossbeam | 60.4 | 57.7 | 1 |
| chan/mpsc2_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 91.6 | 86.8 | 0.9 |
| chan/oneshot_rt | buffered / t1 / p:legacy | hio-chan | crossfire/tokio | 518.7 | 490.7 | 0.9 |
| buf/fill | buffered / t0 / p:legacy | hio-local | vec/bytes | 72.1 | 68.2 | 0.9 |
| fs/seq_read_1m | buffered / t1 / p:balanced interrupt | hio | compio/tokio | 15,142,626 | 14,267,070 | 0.9 |
| buf/alloc_free_64b | buffered / t0 / p:legacy | hio-local/hio-aligned | vec/bytes | 26.7 | 25.1 | 0.9 |
| chan/mpmc4_b100 | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 102.9 | 96.4 | 0.9 |
| chan/mpsc4_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 129.7 | 121.3 | 0.9 |
| chan/multiplex4 | buffered / t0 / p:legacy | hio-chan | crossfire | 40.8 | 38.2 | 0.9 |
| fs/seq_write_1m | buffered / t1 / p:balanced interrupt | hio | smol/compio/tokio | 45,291,115.9 | 42,108,485.3 | 0.9 |
| net/tcp_conn_rate | buffered / t1 / p:balanced interrupt | hio | compio/tokio/monoio | 166,337.5 | 148,631.9 | 0.9 |
| req/https_keepalive | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct/reqwest | 99,913.9 | 88,853.5 | 0.9 |
| chan/mpsc1_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 33.5 | 29.4 | 0.9 |
| chan/mpsc8_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 195.7 | 170.6 | 0.9 |
| chan/spsc_one | buffered / t0 / p:legacy | hio-chan | crossbeam/kanal/crossfire | 385.3 | 331 | 0.9 |
| chan/mpmc8_b100 | buffered / t0 / p:legacy | hio-chan | crossbeam/crossfire/kanal | 113.6 | 96.7 | 0.9 |
| slab/gen_lookup_hot | buffered / t0 / p:legacy | hio-gen | slotmap/slab | 1.9 | 1.6 | 0.8 |
| slab/dense_insert_remove | buffered / t0 / p:legacy | hio-dense | slab | 4.3 | 3.5 | 0.8 |
| chan/rt_spsc_park | buffered / t1 / p:legacy | hio-chan | kanal | 209.4 | 166.9 | 0.8 |
| chan/mpmc16_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/kanal/crossbeam/flume | 149.1 | 117.3 | 0.8 |
| chan/mpmc4_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam/flume | 40.7 | 31.8 | 0.8 |
| net/udp_pingpong | buffered / t1 / p:balanced interrupt | hio | monoio/compio/tokio/smol | 29,268.9 | 22,886.4 | 0.8 |
| chan/select4_rand | buffered / t0 / p:legacy | hio-chan | crossfire | 175.1 | 135.7 | 0.8 |
| chan/mpmc2_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/kanal/crossbeam | 88.1 | 67.6 | 0.8 |
| net/tcp_echo_64b | buffered / t1 / p:balanced interrupt | hio | compio/tokio/smol/monoio | 33,391.7 | 24,768.9 | 0.7 |
| net/tcp_proxy_4k | buffered / t1 / p:balanced interrupt | hio | monoio/tokio/compio | 77,531.6 | 57,161.8 | 0.7 |
| chan/mpsc16_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 269.1 | 193.1 | 0.7 |
| dns/cache_hit | buffered / t1 / p:balanced interrupt | hio | tokio-table | 25.4 | 17.7 | 0.7 |
| chan/rt_mpsc4_park | buffered / t1 / p:legacy | hio-chan | kanal | 280.5 | 187.4 | 0.7 |
| chan/mpsc1_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/std | 88.3 | 58.9 | 0.7 |
| slab/gen_insert_remove | buffered / t0 / p:legacy | hio-gen | slotmap/slab | 5 | 3.3 | 0.7 |
| chan/select4_rr | buffered / t0 / p:legacy | hio-chan | crossfire | 169.2 | 112 | 0.7 |
| chan/mpmc2_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/flume/crossbeam | 47.4 | 29.5 | 0.6 |
| queue/spsc_xthread_b1024 | buffered / t0 / p:legacy | hio-spsc | rtrb/crossbeam | 1,387,951.8 | 771,398.8 | 0.6 |
| queue/mpmc_xthread4_b1024 | buffered / t0 / p:legacy | hio-mpmc | crossbeam | 6,191,734 | 3,381,403.5 | 0.5 |
| slab/lookup_hot | buffered / t0 / p:legacy | hio-slab | slotmap/slab | 3 | 1.6 | 0.5 |
| slab/insert_remove | buffered / t0 / p:legacy | hio-slab | slotmap/slab | 10.9 | 3.4 | 0.3 |

![Co-mheas luaidh meadhanach geoimeatrach aig hio, an coimeas ris a' fhar-aise as fheàrr](https://x-0.kdns.fr/PT00APp9pkAUn1tulSAQaOCgYPEaKm3ZWVxUd6uJG0s)


Chaidh an dàta a chruinneachadh le `./bench/bench.js` tro cho-chruinneachadh dùthchasach air gach òstair, agus gabhar meadhan nan sampall; ma tha claonadh iomlan sampail nas àirde na 10% den mheadhan, no ma tha P95 nas àirde na 1.5 uair a' mheadhan, nìthear ath-thomhas, gabhar a' bhuidheann le sgapadh nas lugha agus clàrar an àireamh ath-thomhasan. Tha an dàta amh iomlan airson nan sreathan a chaidh a leigeil seachad agus nan sreathan eile air a chumail ann an `bench/bench/data/*.json`, agus chan eil e air a ghabhail a-steach ann an cuibheasachadh sam bith.