### Linux x86_64

#### Linux x86_64 · 4 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competing product median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competing product | Competing product median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 136,100.5 | hyper-mt | 115,783.1 | 0.9 |
| req/http_concurrent_16 | hio-req | 20,580.1 | hyper-mt | 13,638.6 | 0.7 |
| req/http_keepalive | hio-req | 75,971.4 | hyper-mt | 64,183.8 | 0.8 |
| req/https_keepalive | hio-req | 84,919.3 | hyper-mt | 71,982.5 | 0.8 |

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
| req/http_body_64k | hio-req | 879,900.9 | hyper-ct | 876,082.4 | 1 |
| req/http_concurrent_16 | hio-req | 71,941.5 | hyper-ct | 101,309.8 | 1.4 |
| req/http_keepalive | hio-req | 641,352.5 | reqwest | 789,882 | 1.2 |
| req/https_keepalive | hio-req | 694,150.6 | reqwest | 932,098.7 | 1.3 |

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
| req/http_body_64k | hio-req | 85,946.3 | hyper-mt | 74,748.7 | 0.9 |
| req/http_concurrent_16 | hio-req | 13,901.3 | hyper-mt | 8,171.6 | 0.6 |
| req/http_keepalive | hio-req | 54,837.8 | hyper-mt | 51,491.2 | 0.9 |
| req/https_keepalive | hio-req | 67,190.5 | hyper-ct | 58,952.3 | 0.9 |

### Linux aarch64

#### Linux aarch64 · 6 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competing product median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competing product | Competing product median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 310,529.6 | hyper-ct | 203,758.1 | 0.7 |
| req/http_concurrent_16 | hio-req | 26,174.4 | hyper-ct | 29,339.4 | 1.1 |
| req/http_keepalive | hio-req | 210,206.9 | hyper-ct | 162,746.9 | 0.8 |
| req/https_keepalive | hio-req | 286,453.7 | hyper-ct | 196,743 | 0.7 |

#### Linux aarch64 · 1 core

Event reactor: epoll. Latency unit: nanoseconds (ns); speedup = competing product median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competing product | Competing product median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 441,624.5 | hyper-mt | 376,196.2 | 0.9 |
| req/http_concurrent_16 | hio-req | 243,851.4 | hyper-mt | 202,514.8 | 0.8 |
| req/http_keepalive | hio-req | 238,054.6 | hyper-mt | 174,089.1 | 0.7 |
| req/https_keepalive | hio-req | 286,723.1 | hyper-mt | 209,637.6 | 0.7 |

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
| req/http_body_64k | hio-req | 39,601.6 | hyper-ct | 39,239.7 | 1 |
| req/http_concurrent_16 | hio-req | 10,819.3 | hyper-mt | 10,846.6 | 1 |
| req/http_keepalive | hio-req | 22,759.6 | hyper-ct | 23,992.4 | 1.1 |
| req/https_keepalive | hio-req | 24,115 | hyper-ct | 23,658.5 | 1 |

### Windows x86_64

#### Windows x86_64 · 8 cores

Event reactor: iocp. Latency unit: nanoseconds (ns); speedup = competing product median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competing product | Competing product median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 85,678.8 | hyper-mt | 102,543.4 | 1.2 |
| req/http_concurrent_16 | hio-req | 52,958.4 | hyper-mt | 32,993.8 | 0.6 |
| req/http_keepalive | hio-req | 81,104.9 | hyper-mt | 89,912.4 | 1.1 |
| req/https_keepalive | hio-req | 79,461.1 | hyper-ct | 79,772.9 | 1 |

### Windows aarch64

#### Windows aarch64 · 8 cores

Event reactor: iocp. Latency unit: nanoseconds (ns); speedup = competing product median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competing product | Competing product median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| req/http_body_64k | hio-req | 157,588.9 | hyper-mt | 176,342.4 | 1.1 |
| req/http_concurrent_16 | hio-req | 98,139.9 | hyper-mt | 42,498.3 | 0.4 |
| req/http_keepalive | hio-req | 95,810.5 | hyper-mt | 126,527.7 | 1.3 |
| req/https_keepalive | hio-req | 137,848 | hyper-mt | 141,501.6 | 1 |
