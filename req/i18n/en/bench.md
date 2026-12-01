hio_req covers 4 comparable scenarios with a geometric mean speedup of ×1.

![hio_req geometric mean speedup vs. each competitor](https://x-0.kdns.fr/d0q-XTsdPKLED6CrAofpKpgi_5MVg6S-xw9AGm-t2xw)

| Competitor | # of Scenarios | Geometric Mean Speedup |
| --- | ---: | ---: |
| hyper | 4 | 1 |
| reqwest | 4 | 1 |

> A value greater than 1 means hio is faster. Details below.

### Linux x86_64

#### Linux x86_64 · 4 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 140,950.8 | hyper-mt | 118,008.5 | 0.8 |
| req/http_concurrent_16 | hio-req | 17,213.6 | hyper-mt | 14,223.7 | 0.8 |
| req/http_keepalive | hio-req | 67,423.4 | hyper-mt | 64,613.7 | 1 |
| req/https_keepalive | hio-req | 78,307.3 | hyper-mt | 75,539.5 | 1 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 108,134.8 | hyper-mt | 71,360.5 | 0.7 |
| req/http_concurrent_16 | hio-req | 12,303.6 | hyper-mt | 6,637 | 0.5 |
| req/http_keepalive | hio-req | 49,426.2 | hyper-mt | 43,977.9 | 0.9 |
| req/https_keepalive | hio-req | 63,664.5 | hyper-mt | 51,612.3 | 0.8 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 914,066.5 | hyper-mt | 864,742.8 | 0.9 |
| req/http_concurrent_16 | hio-req | 42,009.8 | hyper-mt | 63,499.9 | 1.5 |
| req/http_keepalive | hio-req | 813,007.5 | reqwest | 765,246 | 0.9 |
| req/https_keepalive | hio-req | 627,213.2 | hyper-ct | 856,740.6 | 1.4 |

#### Linux x86_64 · 4 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 176,664 | hyper-mt | 100,149.2 | 0.6 |
| req/http_concurrent_16 | hio-req | 11,834.9 | hyper-mt | 8,622.1 | 0.7 |
| req/http_keepalive | hio-req | 52,927.9 | hyper-ct | 35,006.8 | 0.7 |
| req/https_keepalive | hio-req | 57,342.7 | hyper-mt | 40,266.2 | 0.7 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 106,138.8 | hyper-mt | 72,640.6 | 0.7 |
| req/http_concurrent_16 | hio-req | 13,506.8 | hyper-mt | 9,990.4 | 0.7 |
| req/http_keepalive | hio-req | 58,917.1 | hyper-mt | 58,137.7 | 1 |
| req/https_keepalive | hio-req | 73,603.1 | hyper-mt | 61,778.8 | 0.8 |

### Linux aarch64

#### Linux aarch64 · 6 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 352,617 | hyper-mt | 347,263 | 1 |
| req/http_concurrent_16 | hio-req | 21,891.6 | hyper-mt | 33,860 | 1.5 |
| req/http_keepalive | hio-req | 190,036.6 | hyper-ct | 215,139.5 | 1.1 |
| req/https_keepalive | hio-req | 322,847.4 | hyper-mt | 201,296.6 | 0.6 |

#### Linux aarch64 · 1 core

Event reactor: epoll. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 701,675.8 | hyper-ct | 425,121 | 0.6 |
| req/http_concurrent_16 | hio-req | 287,432.1 | hyper-mt | 211,638.7 | 0.7 |
| req/http_keepalive | hio-req | 237,934.8 | hyper-mt | 174,055.2 | 0.7 |
| req/https_keepalive | hio-req | 284,302.9 | hyper-mt | 200,192.6 | 0.7 |

### macOS aarch64

#### macOS aarch64 · 12 cores

Event reactor: kqueue. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 47,726.4 | hyper-mt | 39,549.5 | 0.8 |
| req/http_concurrent_16 | hio-req | 12,389.5 | hyper-ct | 10,826 | 0.9 |
| req/http_keepalive | hio-req | 25,139.2 | hyper-ct | 25,250.1 | 1 |
| req/https_keepalive | hio-req | 26,190 | hyper-ct | 24,744.9 | 0.9 |

#### macOS aarch64 · 12 cores

Event reactor: kqueue. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 47,460.6 | hyper-ct | 40,033.9 | 0.8 |
| req/http_concurrent_16 | hio-req | 11,884.9 | hyper-mt | 10,088.9 | 0.8 |
| req/http_keepalive | hio-req | 23,965.3 | hyper-ct | 23,503.1 | 1 |
| req/https_keepalive | hio-req | 25,722.1 | hyper-mt | 24,508 | 1 |

### Windows x86_64

#### Windows x86_64 · 8 cores

Event reactor: iocp. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 92,297.3 | hyper-ct | 120,488.2 | 1.3 |
| req/http_concurrent_16 | hio-req | 60,861.8 | hyper-mt | 37,940.8 | 0.6 |
| req/http_keepalive | hio-req | 76,440.2 | hyper-mt | 66,413.3 | 0.9 |
| req/https_keepalive | hio-req | 84,858.7 | hyper-ct | 88,053.2 | 1 |

### Windows aarch64

#### Windows aarch64 · 8 cores

Event reactor: iocp. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 193,847.3 | hyper-mt | 169,273.6 | 0.9 |
| req/http_concurrent_16 | hio-req | 110,675.7 | hyper-mt | 37,077.3 | 0.3 |
| req/http_keepalive | hio-req | 90,806.4 | hyper-mt | 117,801.3 | 1.3 |
| req/https_keepalive | hio-req | 123,800.3 | hyper-mt | 133,773.7 | 1.1 |
