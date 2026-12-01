hio_sync covers 7 comparable scenarios with a geometric mean speedup of ×6.6.

| Competitor | Scenarios | Geometric Mean Speedup |
| --- | ---: | ---: |
| tokio | 7 | 6.6 |

> A ratio > 1 means hio is faster. Details below.

### Linux x86_64

#### Linux x86_64 · 4 cores

Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.8 | - | - | - |
| sync/mpsc_pair | hio | 18.9 | tokio-ct | 121 | 6.4 |
| sync/mutex_lock | hio | 6.1 | tokio-ct | 66.1 | 10.8 |
| sync/notify_pingpong | hio | 70 | tokio-ct | 318.8 | 4.6 |
| sync/oneshot_rt | hio | 25.1 | tokio-ct | 68.9 | 2.7 |
| sync/rwlock_read | hio | 6.3 | tokio-ct | 62.2 | 9.9 |
| sync/rwlock_write | hio | 6 | tokio-ct | 61 | 10.2 |
| sync/sem_round | hio | 7.8 | tokio-ct | 65.1 | 8.3 |

#### Linux x86_64 · 8 cores

Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.7 | - | - | - |
| sync/mpsc_pair | hio | 17.8 | tokio-ct | 80.9 | 4.5 |
| sync/mutex_lock | hio | 5.7 | tokio-ct | 43.1 | 7.5 |
| sync/notify_pingpong | hio | 80.6 | tokio-ct | 196.4 | 2.4 |
| sync/oneshot_rt | hio | 26.6 | tokio-ct | 43.8 | 1.6 |
| sync/rwlock_read | hio | 6.1 | tokio-ct | 38.8 | 6.4 |
| sync/rwlock_write | hio | 5.6 | tokio-ct | 39.9 | 7.2 |
| sync/sem_round | hio | 7.9 | tokio-ct | 42.8 | 5.4 |

#### Linux x86_64 · 8 cores

Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.8 | - | - | - |
| sync/mpsc_pair | hio | 21.5 | tokio-ct | 104.8 | 4.9 |
| sync/mutex_lock | hio | 8.6 | tokio-ct | 48.8 | 5.7 |
| sync/notify_pingpong | hio | 95.9 | tokio-ct | 229.6 | 2.4 |
| sync/oneshot_rt | hio | 32.5 | tokio-ct | 49.7 | 1.5 |
| sync/rwlock_read | hio | 7.7 | tokio-ct | 44.9 | 5.8 |
| sync/rwlock_write | hio | 7.4 | tokio-ct | 45.8 | 6.2 |
| sync/sem_round | hio | 13.7 | tokio-ct | 44.8 | 3.3 |

#### Linux x86_64 · 4 cores

Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.6 | - | - | - |
| sync/mpsc_pair | hio | 18.2 | tokio-ct | 73.9 | 4.1 |
| sync/mutex_lock | hio | 5.4 | tokio-ct | 37.9 | 7.1 |
| sync/notify_pingpong | hio | 74.7 | tokio-ct | 191.7 | 2.6 |
| sync/oneshot_rt | hio | 58.1 | tokio-ct | 65 | 1.1 |
| sync/rwlock_read | hio | 5.5 | tokio-ct | 35.6 | 6.4 |
| sync/rwlock_write | hio | 4.9 | tokio-ct | 35.8 | 7.3 |
| sync/sem_round | hio | 7.8 | tokio-ct | 40.7 | 5.2 |

#### Linux x86_64 · 8 cores

Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.7 | - | - | - |
| sync/mpsc_pair | hio | 18.1 | tokio-ct | 84.4 | 4.7 |
| sync/mutex_lock | hio | 5.8 | tokio-ct | 42.7 | 7.3 |
| sync/notify_pingpong | hio | 80.8 | tokio-ct | 204.4 | 2.5 |
| sync/oneshot_rt | hio | 26.7 | tokio-ct | 45.4 | 1.7 |
| sync/rwlock_read | hio | 6.1 | tokio-ct | 38.6 | 6.4 |
| sync/rwlock_write | hio | 5.4 | tokio-ct | 40 | 7.3 |
| sync/sem_round | hio | 7.6 | tokio-ct | 42.4 | 5.6 |

### Linux aarch64

#### Linux aarch64 · 6 cores

Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.8 | - | - | - |
| sync/mpsc_pair | hio | 19.8 | tokio-ct | 120.6 | 6.1 |
| sync/mutex_lock | hio | 7.1 | tokio-ct | 67.9 | 9.6 |
| sync/notify_pingpong | hio | 89.5 | tokio-ct | 313.3 | 3.5 |
| sync/oneshot_rt | hio | 31.7 | tokio-ct | 81.8 | 2.6 |
| sync/rwlock_read | hio | 6.6 | tokio-ct | 58.9 | 9 |
| sync/rwlock_write | hio | 6.6 | tokio-ct | 62.8 | 9.6 |
| sync/sem_round | hio | 9.4 | tokio-ct | 61.3 | 6.6 |

#### Linux aarch64 · 1 core

Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 2.8 | - | - | - |
| sync/mpsc_pair | hio | 133.7 | tokio-ct | 592.1 | 4.4 |
| sync/mutex_lock | hio | 39.7 | tokio-ct | 308.2 | 7.8 |
| sync/notify_pingpong | hio | 586.6 | tokio-ct | 1,656.5 | 2.8 |
| sync/oneshot_rt | hio | 412.9 | tokio-ct | 607.7 | 1.5 |
| sync/rwlock_read | hio | 39 | tokio-ct | 295.2 | 7.6 |
| sync/rwlock_write | hio | 36.2 | tokio-ct | 304.8 | 8.4 |
| sync/sem_round | hio | 63.6 | tokio-ct | 303.5 | 4.8 |

### macOS aarch64

#### macOS aarch64 · 12 cores

Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.3 | - | - | - |
| sync/mpsc_pair | hio | 7 | tokio-ct | 144.1 | 20.7 |
| sync/mutex_lock | hio | 2.6 | tokio-ct | 123.9 | 47.9 |
| sync/notify_pingpong | hio | 44.5 | tokio-ct | 566.2 | 12.7 |
| sync/oneshot_rt | hio | 15.7 | tokio-ct | 125.3 | 8 |
| sync/rwlock_read | hio | 3.7 | tokio-ct | 123.4 | 33.5 |
| sync/rwlock_write | hio | 2.6 | tokio-ct | 123.7 | 47.2 |
| sync/sem_round | hio | 4.2 | tokio-ct | 123.9 | 29.5 |

#### macOS aarch64 · 12 cores

Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.3 | - | - | - |
| sync/mpsc_pair | hio | 7.2 | tokio-ct | 137.6 | 19.2 |
| sync/mutex_lock | hio | 2.7 | tokio-ct | 117.3 | 43 |
| sync/notify_pingpong | hio | 47.6 | tokio-ct | 531.5 | 11.2 |
| sync/oneshot_rt | hio | 21.7 | tokio-ct | 124.4 | 5.7 |
| sync/rwlock_read | hio | 3.9 | tokio-ct | 116.9 | 29.7 |
| sync/rwlock_write | hio | 2.7 | tokio-ct | 117.1 | 42.8 |
| sync/sem_round | hio | 4.2 | tokio-ct | 117.4 | 28 |

### Windows x86_64

#### Windows x86_64 · 8 cores

Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.6 | - | - | - |
| sync/mpsc_pair | hio | 19.6 | tokio-ct | 134.7 | 6.9 |
| sync/mutex_lock | hio | 5.7 | tokio-ct | 71 | 12.5 |
| sync/notify_pingpong | hio | 66.5 | tokio-ct | 301.9 | 4.5 |
| sync/oneshot_rt | hio | 64.9 | tokio-ct | 103.5 | 1.6 |
| sync/rwlock_read | hio | 6.4 | tokio-ct | 58.8 | 9.1 |
| sync/rwlock_write | hio | 5.8 | tokio-ct | 61.2 | 10.6 |
| sync/sem_round | hio | 7.9 | tokio-ct | 64.3 | 8.1 |

### Windows aarch64

#### Windows aarch64 · 8 cores

Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio Fastest Implementation | hio Median Latency | Best Competitor | Competitor Median Latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 1.7 | - | - | - |
| sync/mpsc_pair | hio | 94 | tokio-ct | 433.1 | 4.6 |
| sync/mutex_lock | hio | 25.9 | tokio-ct | 250.1 | 9.7 |
| sync/notify_pingpong | hio | 385.9 | tokio-ct | 1,232 | 3.2 |
| sync/oneshot_rt | hio | 524.3 | tokio-ct | 665.7 | 1.3 |
| sync/rwlock_read | hio | 26.5 | tokio-ct | 241.7 | 9.1 |
| sync/rwlock_write | hio | 24.2 | tokio-ct | 244.7 | 10.1 |
| sync/sem_round | hio | 43.2 | tokio-ct | 244.9 | 5.7 |
