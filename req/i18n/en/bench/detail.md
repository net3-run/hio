### Linux x86_64

#### Linux x86_64 · 4 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competing product median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competing product | Competing product median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 132,179.7 | hyper-mt | 121,027.7 | 0.9 |
| req/http_concurrent_16 | hio-req | 19,417.9 | hyper-mt | 14,991.7 | 0.8 |
| req/http_keepalive | hio-req | 77,676.8 | hyper-ct | 77,142.9 | 1 |
| req/https_keepalive | hio-req | 102,190.4 | hyper-mt | 84,016.2 | 0.8 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competing product median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competing product | Competing product median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 108,134.8 | hyper-mt | 71,360.5 | 0.7 |
| req/http_concurrent_16 | hio-req | 12,303.6 | hyper-mt | 6,637 | 0.5 |
| req/http_keepalive | hio-req | 49,426.2 | hyper-mt | 43,977.9 | 0.9 |
| req/https_keepalive | hio-req | 63,664.5 | hyper-mt | 51,612.3 | 0.8 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competing product median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competing product | Competing product median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 883,268.6 | hyper-mt | 960,266.7 | 1.1 |
| req/http_concurrent_16 | hio-req | 58,942 | hyper-mt | 86,787.2 | 1.5 |
| req/http_keepalive | hio-req | 601,823.7 | hyper-ct | 710,504.7 | 1.2 |
| req/https_keepalive | hio-req | 912,585 | reqwest | 688,133.7 | 0.8 |

#### Linux x86_64 · 4 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competing product median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competing product | Competing product median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 176,664 | hyper-mt | 100,149.2 | 0.6 |
| req/http_concurrent_16 | hio-req | 11,834.9 | hyper-mt | 8,622.1 | 0.7 |
| req/http_keepalive | hio-req | 52,927.9 | hyper-ct | 35,006.8 | 0.7 |
| req/https_keepalive | hio-req | 57,342.7 | hyper-mt | 40,266.2 | 0.7 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competing product median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competing product | Competing product median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 90,030.6 | hyper-mt | 73,811 | 0.8 |
| req/http_concurrent_16 | hio-req | 13,263 | hyper-mt | 9,369.7 | 0.7 |
| req/http_keepalive | hio-req | 55,565.7 | hyper-ct | 52,108.2 | 0.9 |
| req/https_keepalive | hio-req | 66,428.2 | hyper-ct | 59,277 | 0.9 |

### Linux aarch64

#### Linux aarch64 · 6 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competing product median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competing product | Competing product median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 226,396.6 | hyper-ct | 213,676.3 | 0.9 |
| req/http_concurrent_16 | hio-req | 20,658.3 | hyper-mt | 15,840 | 0.8 |
| req/http_keepalive | hio-req | 154,074.1 | hyper-mt | 137,391.4 | 0.9 |
| req/https_keepalive | hio-req | 216,776.7 | hyper-ct | 190,207.9 | 0.9 |

#### Linux aarch64 · 1 core

Event reactor: epoll. Latency unit: nanoseconds (ns); speedup = competing product median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competing product | Competing product median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 701,675.8 | hyper-ct | 425,121 | 0.6 |
| req/http_concurrent_16 | hio-req | 287,432.1 | hyper-mt | 211,638.7 | 0.7 |
| req/http_keepalive | hio-req | 237,934.8 | hyper-mt | 174,055.2 | 0.7 |
| req/https_keepalive | hio-req | 284,302.9 | hyper-mt | 200,192.6 | 0.7 |

### macOS aarch64

#### macOS aarch64 · 12 cores

Event reactor: kqueue. Latency unit: nanoseconds (ns); speedup = competing product median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competing product | Competing product median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 47,726.4 | hyper-mt | 39,549.5 | 0.8 |
| req/http_concurrent_16 | hio-req | 12,389.5 | hyper-ct | 10,826 | 0.9 |
| req/http_keepalive | hio-req | 25,139.2 | hyper-ct | 25,250.1 | 1 |
| req/https_keepalive | hio-req | 26,190 | hyper-ct | 24,744.9 | 0.9 |

#### macOS aarch64 · 12 cores

Event reactor: kqueue. Latency unit: nanoseconds (ns); speedup = competing product median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competing product | Competing product median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 27,635.1 | hyper-ct | 29,935.8 | 1.1 |
| req/http_concurrent_16 | hio-req | 8,282 | hyper-mt | 6,908.4 | 0.8 |
| req/http_keepalive | hio-req | 19,634.2 | hyper-mt | 20,361.1 | 1 |
| req/https_keepalive | hio-req | 20,378.2 | hyper-mt | 21,371.3 | 1 |

### Windows x86_64

#### Windows x86_64 · 8 cores

Event reactor: iocp. Latency unit: nanoseconds (ns); speedup = competing product median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competing product | Competing product median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 89,308.9 | hyper-mt | 109,688.1 | 1.2 |
| req/http_concurrent_16 | hio-req | 58,051.2 | hyper-mt | 32,807 | 0.6 |
| req/http_keepalive | hio-req | 75,238 | hyper-mt | 72,888 | 1 |
| req/https_keepalive | hio-req | 91,271 | hyper-ct | 79,949.5 | 0.9 |

### Windows aarch64

#### Windows aarch64 · 8 cores

Event reactor: iocp. Latency unit: nanoseconds (ns); speedup = competing product median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competing product | Competing product median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 193,847.3 | hyper-mt | 169,273.6 | 0.9 |
| req/http_concurrent_16 | hio-req | 110,675.7 | hyper-mt | 37,077.3 | 0.3 |
| req/http_keepalive | hio-req | 90,806.4 | hyper-mt | 117,801.3 | 1.3 |
| req/https_keepalive | hio-req | 123,800.3 | hyper-mt | 133,773.7 | 1.1 |
