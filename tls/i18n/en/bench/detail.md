### Linux x86_64

#### Linux x86_64 · 4 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 86,008.7 | tokio-rustls | 90,462 | 1.1 |
| tls/handshake_full | hio | 723,947.9 | tokio-rustls | 759,383.7 | 1 |
| tls/handshake_resume | hio | 810,513 | tokio-rustls | 767,373 | 0.9 |
| tls/pipe_64k | hio | 23,317,148 | tokio-rustls | 20,678,946 | 0.9 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 59,367.9 | tokio-rustls | 53,666.4 | 0.9 |
| tls/handshake_full | hio | 588,575.8 | tokio-rustls | 525,741.3 | 0.9 |
| tls/handshake_resume | hio | 552,346.1 | tokio-rustls | 518,828.4 | 0.9 |
| tls/pipe_64k | hio | 14,137,817 | tokio-rustls | 12,550,747 | 0.9 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 716,540.3 | tokio-rustls | 440,582.4 | 0.6 |
| tls/handshake_full | hio | 3,004,702.1 | tokio-rustls | 2,180,481.9 | 0.7 |
| tls/handshake_resume | hio | 2,024,425.6 | tokio-rustls | 2,431,608.8 | 1.2 |
| tls/pipe_64k | hio | 32,094,574 | tokio-rustls | 26,551,411 | 0.8 |

#### Linux x86_64 · 4 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 44,200.6 | tokio-rustls | 50,293.2 | 1.1 |
| tls/handshake_full | hio | 528,252.4 | tokio-rustls | 517,639.5 | 1 |
| tls/handshake_resume | hio | 529,629.6 | tokio-rustls | 543,826 | 1 |
| tls/pipe_64k | hio | 16,205,816 | tokio-rustls | 221,284,843 | 13.7 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 62,466.4 | tokio-rustls | 57,806.5 | 0.9 |
| tls/handshake_full | hio | 575,757.4 | tokio-rustls | 554,717.5 | 1 |
| tls/handshake_resume | hio | 543,162 | tokio-rustls | 525,593.1 | 1 |
| tls/pipe_64k | hio | 13,566,224 | tokio-rustls | 18,188,376 | 1.3 |

### Linux aarch64

#### Linux aarch64 · 6 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 214,540.8 | tokio-rustls | 239,130.2 | 1.1 |
| tls/handshake_full | hio | 1,900,990.4 | tokio-rustls | 1,954,563.2 | 1 |
| tls/handshake_resume | hio | 1,893,187.5 | tokio-rustls | 1,907,137.7 | 1 |
| tls/pipe_64k | hio | 20,276,254 | tokio-rustls | 21,065,936 | 1 |

#### Linux aarch64 · 1 core

Event reactor: epoll. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 200,486.4 | tokio-rustls | 206,690.9 | 1 |
| tls/handshake_full | hio | 2,808,295.1 | tokio-rustls | 2,830,253.9 | 1 |
| tls/handshake_resume | hio | 2,868,279.7 | tokio-rustls | 2,919,147.1 | 1 |
| tls/pipe_64k | hio | 164,333,907 | tokio-rustls | 110,907,708 | 0.7 |

### macOS aarch64

#### macOS aarch64 · 12 cores

Event reactor: kqueue. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 29,089.8 | tokio-rustls | 30,232.1 | 1 |
| tls/handshake_full | hio | 334,417.3 | tokio-rustls | 304,089.9 | 0.9 |
| tls/handshake_resume | hio | 326,777.5 | tokio-rustls | 296,811.4 | 0.9 |
| tls/pipe_64k | hio | 6,866,000 | tokio-rustls | 6,257,417 | 0.9 |

#### macOS aarch64 · 12 cores

Event reactor: kqueue. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 28,800 | tokio-rustls | 30,040 | 1 |
| tls/handshake_full | hio | 314,348.9 | - | - | - |
| tls/handshake_resume | hio | 320,397.2 | tokio-rustls | 323,580.4 | 1 |
| tls/pipe_64k | hio | 8,065,417 | tokio-rustls | 6,699,333 | 0.8 |

### Windows x86_64

#### Windows x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 62,325.8 | tokio-rustls | 81,960.3 | 1.3 |
| tls/handshake_full | hio | 1,070,096.5 | tokio-rustls | 7,566,823.1 | 7.1 |
| tls/handshake_resume | hio | 763,644.4 | tokio-rustls | 6,562,871.9 | 8.6 |
| tls/pipe_64k | hio | 23,750,800 | tokio-rustls | 16,840,200 | 0.7 |

### Windows aarch64

#### Windows aarch64 · 8 cores

Event reactor: iocp. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 136,476 | tokio-rustls | 139,192 | 1 |
| tls/handshake_full | hio | 1,338,823.4 | tokio-rustls | 1,395,751.6 | 1 |
| tls/handshake_resume | hio | 1,346,092.6 | tokio-rustls | 1,373,183.3 | 1 |
| tls/pipe_64k | hio | 84,678,900 | tokio-rustls | 72,015,400 | 0.9 |
