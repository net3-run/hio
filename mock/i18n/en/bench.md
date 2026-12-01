The 3 scenarios of hio_mock are covered by hio's own deterministic simulation with no external competitors, making it suitable as a regression baseline; the table below lists the median latency of the fastest implementation across 11 hosts.

### Linux x86_64

#### Linux x86_64 · 4 cores

Latency is in nanoseconds (ns); regression baseline only, no competitor comparison.

| Scenario | Implementation | Median Latency |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 7,903.4 |
| mock/tcp_echo_4k | mock | 7,025.4 |
| mock/wake_storm | mock | 20.6 |

#### Linux x86_64 · 8 cores

Latency is in nanoseconds (ns); regression baseline only, no competitor comparison.

| Scenario | Implementation | Median Latency |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 6,562.8 |
| mock/tcp_echo_4k | mock | 5,955.2 |
| mock/wake_storm | mock | 12.3 |

#### Linux x86_64 · 8 cores

Latency is in nanoseconds (ns); regression baseline only, no competitor comparison.

| Scenario | Implementation | Median Latency |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 9,567.9 |
| mock/tcp_echo_4k | mock | 7,589.2 |
| mock/wake_storm | mock | 15 |

#### Linux x86_64 · 4 cores

Latency is in nanoseconds (ns); regression baseline only, no competitor comparison.

| Scenario | Implementation | Median Latency |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 5,800.6 |
| mock/tcp_echo_4k | mock | 5,080.6 |
| mock/wake_storm | mock | 11.6 |

#### Linux x86_64 · 8 cores

Latency is in nanoseconds (ns); regression baseline only, no competitor comparison.

| Scenario | Implementation | Median Latency |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 6,627.3 |
| mock/tcp_echo_4k | mock | 6,223.8 |
| mock/wake_storm | mock | 12.2 |

### Linux aarch64

#### Linux aarch64 · 6 cores

Latency is in nanoseconds (ns); regression baseline only, no competitor comparison.

| Scenario | Implementation | Median Latency |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 5,720.6 |
| mock/tcp_echo_4k | mock | 4,369.3 |
| mock/wake_storm | mock | 21.1 |

#### Linux aarch64 · 1 core

Latency is in nanoseconds (ns); regression baseline only, no competitor comparison.

| Scenario | Implementation | Median Latency |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 17,196 |
| mock/tcp_echo_4k | mock | 14,444.6 |
| mock/wake_storm | mock | 78.3 |

### macOS aarch64

#### macOS aarch64 · 12 cores

Latency is in nanoseconds (ns); regression baseline only, no competitor comparison.

| Scenario | Implementation | Median Latency |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 2,375 |
| mock/tcp_echo_4k | mock | 2,099.9 |
| mock/wake_storm | mock | 4.4 |

#### macOS aarch64 · 12 cores

Latency is in nanoseconds (ns); regression baseline only, no competitor comparison.

| Scenario | Implementation | Median Latency |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 2,413.4 |
| mock/tcp_echo_4k | mock | 2,121.2 |
| mock/wake_storm | mock | 4.5 |

### Windows x86_64

#### Windows x86_64 · 8 cores

Latency is in nanoseconds (ns); regression baseline only, no competitor comparison.

| Scenario | Implementation | Median Latency |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 8,466.8 |
| mock/tcp_echo_4k | mock | 8,221.3 |
| mock/wake_storm | mock | 15.7 |

### Windows aarch64

#### Windows aarch64 · 8 cores

Latency is in nanoseconds (ns); regression baseline only, no competitor comparison.

| Scenario | Implementation | Median Latency |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 19,365.9 |
| mock/tcp_echo_4k | mock | 15,536.2 |
| mock/wake_storm | mock | 79.4 |

Raw data in `bench/bench/data/*.json`.
