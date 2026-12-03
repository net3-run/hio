### Linux x86_64

#### Linux x86_64 · 4 core

Event reactor: io_uring. Unit ng latensya: nanosegundo (ns); Ratio ng pagpapabilis = Medyan na latensya ng kalabang solusyon / Medyan na latensya ng hio.

| Scenario | Pinakamabilis na implementation ng hio | Medyan na latensya ng hio | Pinakamahusay na kalabang solusyon | Medyan na latensya ng kalabang solusyon | Ratio ng pagpapabilis |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 12.6 | tokio-table | 13.5 | 1.1 |
| dns/codec_decode_reply_a4 | hio | 162.6 | hickory | 817.7 | 5 |
| dns/codec_encode_query | hio | 33.1 | hickory | 507.6 | 15.3 |
| dns/local_udp_query | hio | 60,537.8 | tokio-udp | 78,403.1 | 1.3 |
| dns/singleflight_64 | hio | 101,328.9 | tokio-udp | 1,774,758.3 | 17.5 |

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
| dns/cache_hit | hio | 22.3 | tokio-table | 20.9 | 0.9 |
| dns/codec_decode_reply_a4 | hio | 184.2 | hickory | 951.6 | 5.2 |
| dns/codec_encode_query | hio | 44.6 | hickory | 613.4 | 13.8 |
| dns/local_udp_query | hio | 403,999 | tokio-udp | 967,306.9 | 2.4 |
| dns/singleflight_64 | hio | 498,376.9 | tokio-udp | 2,980,398.7 | 6 |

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
| dns/cache_hit | hio | 14.5 | tokio-table | 13.9 | 1 |
| dns/codec_decode_reply_a4 | hio | 137 | hickory | 808.3 | 5.9 |
| dns/codec_encode_query | hio | 28 | hickory | 480.3 | 17.1 |
| dns/local_udp_query | hio | 41,126.9 | tokio-udp | 56,215.6 | 1.4 |
| dns/singleflight_64 | hio | 84,247.7 | tokio-udp | 912,184.6 | 10.8 |

### Linux aarch64

#### Linux aarch64 · 6 core

Event reactor: io_uring. Unit ng latensya: nanosegundo (ns); Ratio ng pagpapabilis = Medyan na latensya ng kalabang solusyon / Medyan na latensya ng hio.

| Scenario | Pinakamabilis na implementation ng hio | Medyan na latensya ng hio | Pinakamahusay na kalabang solusyon | Medyan na latensya ng kalabang solusyon | Ratio ng pagpapabilis |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 17 | tokio-table | 19.4 | 1.1 |
| dns/codec_decode_reply_a4 | hio | 175.6 | hickory | 759 | 4.3 |
| dns/codec_encode_query | hio | 45.3 | hickory | 555.8 | 12.3 |
| dns/local_udp_query | hio | 133,696 | tokio-udp | 177,021 | 1.3 |
| dns/singleflight_64 | hio | 248,021.5 | tokio-udp | 2,773,426.3 | 11.2 |

#### Linux aarch64 · 1 core

Event reactor: epoll. Unit ng latensya: nanosegundo (ns); Ratio ng pagpapabilis = Medyan na latensya ng kalabang solusyon / Medyan na latensya ng hio.

| Scenario | Pinakamabilis na implementation ng hio | Medyan na latensya ng hio | Pinakamahusay na kalabang solusyon | Medyan na latensya ng kalabang solusyon | Ratio ng pagpapabilis |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 65.5 | tokio-table | 68.5 | 1 |
| dns/codec_decode_reply_a4 | hio | 633.3 | hickory | 3,190.6 | 5 |
| dns/codec_encode_query | hio | 156.3 | hickory | 2,094.4 | 13.4 |
| dns/local_udp_query | hio | 133,279.5 | tokio-udp | 223,706.6 | 1.7 |
| dns/singleflight_64 | hio | 8,621,310.7 | tokio-udp | 13,018,784.7 | 1.5 |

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
| dns/cache_hit | hio | 5.7 | tokio-table | 6 | 1.1 |
| dns/codec_decode_reply_a4 | hio | 88.4 | hickory | 404.8 | 4.6 |
| dns/codec_encode_query | hio | 22.6 | hickory | 263.1 | 11.6 |
| dns/local_udp_query | hio | 36,623.2 | tokio-udp | 74,509.3 | 2 |
| dns/singleflight_64 | hio | 48,274.4 | tokio-udp | 4,699,845.8 | 97.4 |

### Windows x86_64

#### Windows x86_64 · 8 core

Event reactor: iocp. Unit ng latensya: nanosegundo (ns); Ratio ng pagpapabilis = Medyan na latensya ng kalabang solusyon / Medyan na latensya ng hio.

| Scenario | Pinakamabilis na implementation ng hio | Medyan na latensya ng hio | Pinakamahusay na kalabang solusyon | Medyan na latensya ng kalabang solusyon | Ratio ng pagpapabilis |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 17.8 | tokio-table | 16.1 | 0.9 |
| dns/codec_decode_reply_a4 | hio | 121.6 | hickory | 849.6 | 7 |
| dns/codec_encode_query | hio | 29.7 | hickory | 815.6 | 27.5 |
| dns/local_udp_query | hio | 121,862 | tokio-udp | 402,415.6 | 3.3 |
| dns/singleflight_64 | hio | 152,237.9 | tokio-udp | 25,498,700 | 167.5 |

### Windows aarch64

#### Windows aarch64 · 8 core

Event reactor: iocp. Unit ng latensya: nanosegundo (ns); Ratio ng pagpapabilis = Medyan na latensya ng kalabang solusyon / Medyan na latensya ng hio.

| Scenario | Pinakamabilis na implementation ng hio | Medyan na latensya ng hio | Pinakamahusay na kalabang solusyon | Medyan na latensya ng kalabang solusyon | Ratio ng pagpapabilis |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 91.4 | tokio-table | 94.4 | 1 |
| dns/codec_decode_reply_a4 | hio | 616.5 | hickory | 4,204.4 | 6.8 |
| dns/codec_encode_query | hio | 159.8 | hickory | 6,127.4 | 38.4 |
| dns/local_udp_query | hio | 146,425 | tokio-udp | 394,186 | 2.7 |
| dns/singleflight_64 | hio | 739,278.1 | tokio-udp | 29,087,350 | 39.3 |
