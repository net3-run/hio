hio_signal covers 1 comparable scenario, with a geometric mean speedup of ×3.

| Competitor | Scenarios | Geometric mean speedup |
| --- | ---: | ---: |
| tokio | 1 | 3 |

> A value greater than 1 indicates hio is faster. Details below.

### Linux x86_64

#### Linux x86_64 · 4 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); Speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 3,933.7 | tokio | 8,552.3 | 2.2 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); Speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 1,663.6 | tokio | 4,054.4 | 2.4 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); Speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 2,280.9 | tokio | 5,934.8 | 2.6 |

#### Linux x86_64 · 4 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); Speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 1,475.8 | tokio | 3,583.6 | 2.4 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); Speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 1,713.3 | tokio | 4,406 | 2.6 |

### Linux aarch64

#### Linux aarch64 · 6 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); Speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 2,958.5 | tokio | 7,584.6 | 2.6 |

#### Linux aarch64 · 1 core

Event reactor: epoll. Latency unit: nanoseconds (ns); Speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 7,889.1 | tokio | 21,887.5 | 2.8 |

### macOS aarch64

#### macOS aarch64 · 12 cores

Event reactor: kqueue. Latency unit: nanoseconds (ns); Speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 693.9 | tokio | 3,676.9 | 5.3 |

#### macOS aarch64 · 12 cores

Event reactor: kqueue. Latency unit: nanoseconds (ns); Speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| signal/recv_one | hio | 654.7 | tokio | 3,550.2 | 5.4 |
