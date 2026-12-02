### Linux x86_64

#### Linux x86_64 · 4 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 90,228.1 | tokio-rustls | 108,440.9 | 1.2 |
| tls/handshake_full | hio | 798,471.1 | tokio-rustls | 778,372.7 | 1 |
| tls/handshake_resume | hio | 806,593.6 | tokio-rustls | 809,573 | 1 |
| tls/pipe_64k | hio | 20,406,139 | tokio-rustls | 23,808,540 | 1.2 |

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
| tls/echo_4k | hio | 749,202.7 | tokio-rustls | 656,781.1 | 0.9 |
| tls/handshake_full | hio | 3,957,177.1 | tokio-rustls | 1,748,752.6 | 0.4 |
| tls/handshake_resume | hio | 3,187,223 | tokio-rustls | 3,995,842.6 | 1.3 |
| tls/pipe_64k | hio | 35,154,373 | tokio-rustls | 24,160,238 | 0.7 |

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
| tls/echo_4k | hio | 170,851.3 | tokio-rustls | 150,833.4 | 0.9 |
| tls/handshake_full | hio | 1,598,950.2 | tokio-rustls | 1,716,777.4 | 1.1 |
| tls/handshake_resume | hio | 1,711,472.1 | tokio-rustls | 1,717,824.6 | 1 |
| tls/pipe_64k | hio | 39,441,104 | tokio-rustls | 18,702,289 | 0.5 |

#### Linux aarch64 · 1 core

Event reactor: epoll. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 204,637 | tokio-rustls | 205,010.5 | 1 |
| tls/handshake_full | hio | 3,016,897.6 | tokio-rustls | 2,809,614 | 0.9 |
| tls/handshake_resume | hio | 3,090,638 | tokio-rustls | 2,840,568 | 0.9 |
| tls/pipe_64k | hio | 163,309,271 | tokio-rustls | 115,533,750 | 0.7 |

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
| tls/echo_4k | hio | 24,412.7 | tokio-rustls | 25,502.3 | 1 |
| tls/handshake_full | hio | 326,980.6 | - | - | - |
| tls/handshake_resume | hio | 336,729.7 | tokio-rustls | 300,772.7 | 0.9 |
| tls/pipe_64k | hio | 6,222,500 | tokio-rustls | 6,852,667 | 1.1 |

### Windows x86_64

#### Windows x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 56,765.1 | tokio-rustls | 88,028.2 | 1.6 |
| tls/handshake_full | hio | 1,147,248.9 | tokio-rustls | 7,379,685.2 | 6.4 |
| tls/handshake_resume | hio | 759,556.3 | tokio-rustls | 6,644,015.8 | 8.7 |
| tls/pipe_64k | hio | 23,806,800 | tokio-rustls | 16,812,100 | 0.7 |

### Windows aarch64

#### Windows aarch64 · 8 cores

Event reactor: iocp. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest impl. | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| tls/echo_4k | hio | 134,511.8 | tokio-rustls | 144,165.2 | 1.1 |
| tls/handshake_full | hio | 1,376,246.8 | tokio-rustls | 1,343,030.9 | 1 |
| tls/handshake_resume | hio | 1,368,957.8 | tokio-rustls | 1,361,916.7 | 1 |
| tls/pipe_64k | hio | 83,419,700 | tokio-rustls | 72,987,100 | 0.9 |
