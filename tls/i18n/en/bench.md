hio_tls covers 4 comparable scenarios, with a geometric mean speedup of ×1.2.

| Competitor | Scenarios | Geometric Mean Speedup |
| --- | ---: | ---: |
| tokio | 4 | 1.2 |

> A value greater than 1 indicates hio is faster. Details are as follows.

### Linux x86_64

#### Linux x86_64 · 4 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 90,421.4 | tokio-rustls | 88,476.3 | 1 |
| tls/handshake_full | hio | 798,198.7 | tokio-rustls | 757,245.5 | 0.9 |
| tls/handshake_resume | hio | 809,041.5 | tokio-rustls | 786,802.7 | 1 |
| tls/pipe_64k | hio | 20,659,663 | tokio-rustls | 17,586,407 | 0.9 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 59,367.9 | tokio-rustls | 53,666.4 | 0.9 |
| tls/handshake_full | hio | 588,575.8 | tokio-rustls | 525,741.3 | 0.9 |
| tls/handshake_resume | hio | 552,346.1 | tokio-rustls | 518,828.4 | 0.9 |
| tls/pipe_64k | hio | 14,137,817 | tokio-rustls | 12,550,747 | 0.9 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 576,524.6 | tokio-rustls | 603,778.6 | 1 |
| tls/handshake_full | hio | 4,718,163.8 | tokio-rustls | 3,497,134.2 | 0.7 |
| tls/handshake_resume | hio | 4,295,728.3 | tokio-rustls | 2,288,028.3 | 0.5 |
| tls/pipe_64k | hio | 42,592,800 | tokio-rustls | 32,540,006 | 0.8 |

#### Linux x86_64 · 4 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 44,200.6 | tokio-rustls | 50,293.2 | 1.1 |
| tls/handshake_full | hio | 528,252.4 | tokio-rustls | 517,639.5 | 1 |
| tls/handshake_resume | hio | 529,629.6 | tokio-rustls | 543,826 | 1 |
| tls/pipe_64k | hio | 16,205,816 | tokio-rustls | 221,284,843 | 13.7 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 62,333.4 | tokio-rustls | 77,234 | 1.2 |
| tls/handshake_full | hio | 575,420.9 | tokio-rustls | 552,670.1 | 1 |
| tls/handshake_resume | hio | 586,453.2 | tokio-rustls | 547,423.8 | 0.9 |
| tls/pipe_64k | hio | 14,445,579 | tokio-rustls | 220,429,330 | 15.3 |

### Linux aarch64

#### Linux aarch64 · 6 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 219,129.6 | tokio-rustls | 203,016.5 | 0.9 |
| tls/handshake_full | hio | 1,849,388.8 | tokio-rustls | 2,113,923.7 | 1.1 |
| tls/handshake_resume | hio | 2,023,634 | tokio-rustls | 1,995,463.8 | 1 |
| tls/pipe_64k | hio | 25,510,988 | tokio-rustls | 29,519,399 | 1.2 |

#### Linux aarch64 · 1 core

Event reactor: epoll. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 197,887.1 | tokio-rustls | 205,992.5 | 1 |
| tls/handshake_full | hio | 3,085,408 | tokio-rustls | 2,808,626.3 | 0.9 |
| tls/handshake_resume | hio | 3,146,612.8 | tokio-rustls | 2,862,447.9 | 0.9 |
| tls/pipe_64k | hio | 142,944,167 | tokio-rustls | 110,987,031 | 0.8 |

### macOS aarch64

#### macOS aarch64 · 12 cores

Event reactor: kqueue. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 29,089.8 | tokio-rustls | 30,232.1 | 1 |
| tls/handshake_full | hio | 334,417.3 | tokio-rustls | 304,089.9 | 0.9 |
| tls/handshake_resume | hio | 326,777.5 | tokio-rustls | 296,811.4 | 0.9 |
| tls/pipe_64k | hio | 6,866,000 | tokio-rustls | 6,257,417 | 0.9 |

#### macOS aarch64 · 12 cores

Event reactor: kqueue. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 27,657.8 | tokio-rustls | 30,801.9 | 1.1 |
| tls/handshake_full | hio | 334,739.6 | tokio-rustls | 323,079.9 | 1 |
| tls/handshake_resume | hio | 339,571.7 | tokio-rustls | 314,965.1 | 0.9 |
| tls/pipe_64k | hio | 7,406,959 | tokio-rustls | 6,581,375 | 0.9 |

### Windows x86_64

#### Windows x86_64 · 8 cores

Event reactor: iocp. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 53,993 | tokio-rustls | 92,218.2 | 1.7 |
| tls/handshake_full | hio | 1,128,989 | tokio-rustls | 7,408,560 | 6.6 |
| tls/handshake_resume | hio | 786,651.2 | tokio-rustls | 7,251,570.9 | 9.2 |
| tls/pipe_64k | hio | 23,611,700 | tokio-rustls | 16,713,300 | 0.7 |

### Windows aarch64

#### Windows aarch64 · 8 cores

Event reactor: iocp. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 123,056.8 | tokio-rustls | 125,258.2 | 1 |
| tls/handshake_full | hio | 1,401,972.7 | tokio-rustls | 1,386,366.7 | 1 |
| tls/handshake_resume | hio | 1,402,572 | tokio-rustls | 1,399,730.3 | 1 |
| tls/pipe_64k | hio | 82,230,700 | tokio-rustls | 71,520,300 | 0.9 |
