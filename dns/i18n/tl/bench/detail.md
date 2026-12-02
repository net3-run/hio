### Linux x86_64

#### Linux x86_64 · 4 core

Event reactor: io_uring. Unit ng latensya: nanosegundo (ns); Ratio ng pagpapabilis = Medyan na latensya ng kalabang solusyon / Medyan na latensya ng hio.

| Scenario | Pinakamabilis na implementation ng hio | Medyan na latensya ng hio | Pinakamahusay na kalabang solusyon | Medyan na latensya ng kalabang solusyon | Ratio ng pagpapabilis |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 18.8 | tokio-table | 13.4 | 0.7 |
| dns/codec_decode_reply_a4 | hio | 156.6 | hickory | 816.8 | 5.2 |
| dns/codec_encode_query | hio | 34.8 | hickory | 527.8 | 15.2 |
| dns/local_udp_query | hio | 62,894.3 | tokio-udp | 90,138.7 | 1.4 |
| dns/singleflight_64 | hio | 115,628.2 | tokio-udp | 1,921,079.1 | 16.6 |

#### Linux x86_64 · 8 core

Event reactor: io_uring. Unit ng latensya: nanosegundo (ns); Ratio ng pagpapabilis = Medyan na latensya ng kalabang solusyon / Medyan na latensya ng hio.

| Scenario | Pinakamabilis na implementation ng hio | Medyan na latensya ng hio | Pinakamahusay na kalabang solusyon | Medyan na latensya ng kalabang solusyon | Ratio ng pagpapabilis |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 55.1 | tokio-table | 14.1 | 0.3 |
| dns/codec_decode_reply_a4 | hio | 137.9 | hickory | 837.2 | 6.1 |
| dns/codec_encode_query | hio | 31.9 | hickory | 452.7 | 14.2 |
| dns/local_udp_query | hio | 39,482.6 | tokio-udp | 48,031.4 | 1.2 |
| dns/singleflight_64 | hio | 87,411.2 | tokio-udp | 859,398 | 9.8 |

#### Linux x86_64 · 8 core

Event reactor: io_uring. Unit ng latensya: nanosegundo (ns); Ratio ng pagpapabilis = Medyan na latensya ng kalabang solusyon / Medyan na latensya ng hio.

| Scenario | Pinakamabilis na implementation ng hio | Medyan na latensya ng hio | Pinakamahusay na kalabang solusyon | Medyan na latensya ng kalabang solusyon | Ratio ng pagpapabilis |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 20.4 | tokio-table | 20.9 | 1 |
| dns/codec_decode_reply_a4 | hio | 182.7 | hickory | 960.2 | 5.3 |
| dns/codec_encode_query | hio | 51.2 | hickory | 613.2 | 12 |
| dns/local_udp_query | hio | 437,236.7 | tokio-udp | 584,632 | 1.3 |
| dns/singleflight_64 | hio | 695,965.7 | tokio-udp | 2,201,190.3 | 3.2 |

#### Linux x86_64 · 4 core

Event reactor: io_uring. Unit ng latensya: nanosegundo (ns); Ratio ng pagpapabilis = Medyan na latensya ng kalabang solusyon / Medyan na latensya ng hio.

| Scenario | Pinakamabilis na implementation ng hio | Medyan na latensya ng hio | Pinakamahusay na kalabang solusyon | Medyan na latensya ng kalabang solusyon | Ratio ng pagpapabilis |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 46.8 | tokio-table | 15.3 | 0.3 |
| dns/codec_decode_reply_a4 | hio | 124.2 | hickory | 1,166.7 | 9.4 |
| dns/codec_encode_query | hio | 55 | hickory | 762 | 13.9 |
| dns/local_udp_query | hio | 31,300.5 | tokio-udp | 36,116 | 1.2 |
| dns/singleflight_64 | hio | 114,547.7 | tokio-udp | 803,587.3 | 7 |

#### Linux x86_64 · 8 core

Event reactor: io_uring. Unit ng latensya: nanosegundo (ns); Ratio ng pagpapabilis = Medyan na latensya ng kalabang solusyon / Medyan na latensya ng hio.

| Scenario | Pinakamabilis na implementation ng hio | Medyan na latensya ng hio | Pinakamahusay na kalabang solusyon | Medyan na latensya ng kalabang solusyon | Ratio ng pagpapabilis |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 14.6 | tokio-table | 14 | 1 |
| dns/codec_decode_reply_a4 | hio | 136.7 | hickory | 822.4 | 6 |
| dns/codec_encode_query | hio | 36.4 | hickory | 456.4 | 12.5 |
| dns/local_udp_query | hio | 46,211.9 | tokio-udp | 49,873 | 1.1 |
| dns/singleflight_64 | hio | 85,681.2 | tokio-udp | 911,673 | 10.6 |

### Linux aarch64

#### Linux aarch64 · 6 core

Event reactor: io_uring. Unit ng latensya: nanosegundo (ns); Ratio ng pagpapabilis = Medyan na latensya ng kalabang solusyon / Medyan na latensya ng hio.

| Scenario | Pinakamabilis na implementation ng hio | Medyan na latensya ng hio | Pinakamahusay na kalabang solusyon | Medyan na latensya ng kalabang solusyon | Ratio ng pagpapabilis |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 18.4 | tokio-table | 19.5 | 1.1 |
| dns/codec_decode_reply_a4 | hio | 175.2 | hickory | 762 | 4.3 |
| dns/codec_encode_query | hio | 55.4 | hickory | 550.1 | 9.9 |
| dns/local_udp_query | hio | 156,307.6 | tokio-udp | 176,273.8 | 1.1 |
| dns/singleflight_64 | hio | 212,380.4 | tokio-udp | 2,422,633.1 | 11.4 |

#### Linux aarch64 · 1 core

Event reactor: epoll. Unit ng latensya: nanosegundo (ns); Ratio ng pagpapabilis = Medyan na latensya ng kalabang solusyon / Medyan na latensya ng hio.

| Scenario | Pinakamabilis na implementation ng hio | Medyan na latensya ng hio | Pinakamahusay na kalabang solusyon | Medyan na latensya ng kalabang solusyon | Ratio ng pagpapabilis |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 100.3 | tokio-table | 92.4 | 0.9 |
| dns/codec_decode_reply_a4 | hio | 635.5 | hickory | 3,246.7 | 5.1 |
| dns/codec_encode_query | hio | 148.6 | hickory | 3,138.5 | 21.1 |
| dns/local_udp_query | hio | 133,455 | tokio-udp | 221,349.3 | 1.7 |
| dns/singleflight_64 | hio | 8,569,921.9 | tokio-udp | 12,823,975.7 | 1.5 |

### macOS aarch64

#### macOS aarch64 · 12 core

Event reactor: kqueue. Unit ng latensya: nanosegundo (ns); Ratio ng pagpapabilis = Medyan na latensya ng kalabang solusyon / Medyan na latensya ng hio.

| Scenario | Pinakamabilis na implementation ng hio | Medyan na latensya ng hio | Pinakamahusay na kalabang solusyon | Medyan na latensya ng kalabang solusyon | Ratio ng pagpapabilis |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 14.9 | tokio-table | 5.7 | 0.4 |
| dns/codec_decode_reply_a4 | hio | 89.7 | hickory | 414.9 | 4.6 |
| dns/codec_encode_query | hio | 23.1 | hickory | 263.3 | 11.4 |
| dns/local_udp_query | hio | 34,104.4 | tokio-udp | 80,086.5 | 2.3 |
| dns/singleflight_64 | hio | 48,808.2 | tokio-udp | 5,427,783.5 | 111.2 |

#### macOS aarch64 · 12 core

Event reactor: kqueue. Unit ng latensya: nanosegundo (ns); Ratio ng pagpapabilis = Medyan na latensya ng kalabang solusyon / Medyan na latensya ng hio.

| Scenario | Pinakamabilis na implementation ng hio | Medyan na latensya ng hio | Pinakamahusay na kalabang solusyon | Medyan na latensya ng kalabang solusyon | Ratio ng pagpapabilis |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 6 | tokio-table | 5.7 | 0.9 |
| dns/codec_decode_reply_a4 | hio | 88.1 | hickory | 357.1 | 4.1 |
| dns/codec_encode_query | hio | 23 | hickory | 265.5 | 11.6 |
| dns/local_udp_query | hio | 31,733.2 | tokio-udp | 95,382.3 | 3 |
| dns/singleflight_64 | hio | 46,269.9 | tokio-udp | 3,834,812.5 | 82.9 |

### Windows x86_64

#### Windows x86_64 · 8 core

Event reactor: iocp. Unit ng latensya: nanosegundo (ns); Ratio ng pagpapabilis = Medyan na latensya ng kalabang solusyon / Medyan na latensya ng hio.

| Scenario | Pinakamabilis na implementation ng hio | Medyan na latensya ng hio | Pinakamahusay na kalabang solusyon | Medyan na latensya ng kalabang solusyon | Ratio ng pagpapabilis |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 17.3 | tokio-table | 16.1 | 0.9 |
| dns/codec_decode_reply_a4 | hio | 127.8 | hickory | 854.1 | 6.7 |
| dns/codec_encode_query | hio | 31.5 | hickory | 763.2 | 24.2 |
| dns/local_udp_query | hio | 136,218.4 | tokio-udp | 393,406.3 | 2.9 |
| dns/singleflight_64 | hio | 148,056.7 | tokio-udp | 19,987,075 | 135 |

### Windows aarch64

#### Windows aarch64 · 8 core

Event reactor: iocp. Unit ng latensya: nanosegundo (ns); Ratio ng pagpapabilis = Medyan na latensya ng kalabang solusyon / Medyan na latensya ng hio.

| Scenario | Pinakamabilis na implementation ng hio | Medyan na latensya ng hio | Pinakamahusay na kalabang solusyon | Medyan na latensya ng kalabang solusyon | Ratio ng pagpapabilis |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 75.5 | tokio-table | 68 | 0.9 |
| dns/codec_decode_reply_a4 | hio | 646.4 | hickory | 4,316.8 | 6.7 |
| dns/codec_encode_query | hio | 162.2 | hickory | 6,058.8 | 37.4 |
| dns/local_udp_query | hio | 147,436.3 | tokio-udp | 398,433.3 | 2.7 |
| dns/singleflight_64 | hio | 575,268.9 | tokio-udp | 30,441,650 | 52.9 |
