### Linux x86_64

#### Linux x86_64 · 4 cores

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.8 | - | - | - |
| sync/mpsc_pair | hio | 20.8 | tokio-ct | 136.3 | 6.5 |
| sync/mutex_lock | hio | 6.3 | tokio-ct | 63.2 | 10.1 |
| sync/notify_pingpong | hio | 78.8 | tokio-ct | 313.2 | 4 |
| sync/oneshot_rt | hio | 25.4 | tokio-ct | 85.6 | 3.4 |
| sync/rwlock_read | hio | 6.3 | tokio-ct | 72.1 | 11.4 |
| sync/rwlock_write | hio | 6.1 | tokio-ct | 74.9 | 12.3 |
| sync/sem_round | hio | 8.2 | tokio-ct | 79.2 | 9.7 |

#### Linux x86_64 · 8 cores

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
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

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 1.5 | - | - | - |
| sync/mpsc_pair | hio | 26.5 | tokio-ct | 110.7 | 4.2 |
| sync/mutex_lock | hio | 9 | tokio-ct | 52.2 | 5.8 |
| sync/notify_pingpong | hio | 109.6 | tokio-ct | 244.8 | 2.2 |
| sync/oneshot_rt | hio | 37 | tokio-ct | 47.3 | 1.3 |
| sync/rwlock_read | hio | 8.3 | tokio-ct | 41.5 | 5 |
| sync/rwlock_write | hio | 8.1 | tokio-ct | 45.5 | 5.6 |
| sync/sem_round | hio | 11.8 | tokio-ct | 46 | 3.9 |

#### Linux x86_64 · 4 cores

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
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

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.7 | - | - | - |
| sync/mpsc_pair | hio | 21.4 | tokio-ct | 82.2 | 3.8 |
| sync/mutex_lock | hio | 5.9 | tokio-ct | 42.6 | 7.2 |
| sync/notify_pingpong | hio | 74.3 | tokio-ct | 204.8 | 2.8 |
| sync/oneshot_rt | hio | 26.1 | tokio-ct | 44.1 | 1.7 |
| sync/rwlock_read | hio | 6 | tokio-ct | 38.4 | 6.4 |
| sync/rwlock_write | hio | 5.6 | tokio-ct | 39.8 | 7.1 |
| sync/sem_round | hio | 8.5 | tokio-ct | 42.5 | 5 |

### Linux aarch64

#### Linux aarch64 · 6 cores

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.7 | - | - | - |
| sync/mpsc_pair | hio | 20.2 | tokio-ct | 115.3 | 5.7 |
| sync/mutex_lock | hio | 7.3 | tokio-ct | 65 | 8.9 |
| sync/notify_pingpong | hio | 83.6 | tokio-ct | 310.3 | 3.7 |
| sync/oneshot_rt | hio | 33.7 | tokio-ct | 90.7 | 2.7 |
| sync/rwlock_read | hio | 6.9 | tokio-ct | 58.9 | 8.5 |
| sync/rwlock_write | hio | 6.3 | tokio-ct | 56 | 8.9 |
| sync/sem_round | hio | 9.5 | tokio-ct | 63.7 | 6.7 |

#### Linux aarch64 · 1 core

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 2.8 | - | - | - |
| sync/mpsc_pair | hio | 134.8 | tokio-ct | 597.2 | 4.4 |
| sync/mutex_lock | hio | 39.8 | tokio-ct | 315.5 | 7.9 |
| sync/notify_pingpong | hio | 589.7 | tokio-ct | 1,675.5 | 2.8 |
| sync/oneshot_rt | hio | 186.3 | tokio-ct | 348.6 | 1.9 |
| sync/rwlock_read | hio | 40.6 | tokio-ct | 304.5 | 7.5 |
| sync/rwlock_write | hio | 37.2 | tokio-ct | 311.4 | 8.4 |
| sync/sem_round | hio | 65.3 | tokio-ct | 303.4 | 4.6 |

### macOS aarch64

#### macOS aarch64 · 12 cores

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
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

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.3 | - | - | - |
| sync/mpsc_pair | hio | 7 | tokio-ct | 137.4 | 19.6 |
| sync/mutex_lock | hio | 2.7 | tokio-ct | 116 | 43.2 |
| sync/notify_pingpong | hio | 45.8 | tokio-ct | 519.4 | 11.3 |
| sync/oneshot_rt | hio | 15.5 | tokio-ct | 115.8 | 7.5 |
| sync/rwlock_read | hio | 3.9 | tokio-ct | 116.3 | 29.6 |
| sync/rwlock_write | hio | 2.7 | tokio-ct | 114.3 | 42.7 |
| sync/sem_round | hio | 4.2 | tokio-ct | 116.5 | 28 |

### Windows x86_64

#### Windows x86_64 · 8 cores

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.7 | - | - | - |
| sync/mpsc_pair | hio | 19.4 | tokio-ct | 116.8 | 6 |
| sync/mutex_lock | hio | 5.3 | tokio-ct | 68.3 | 12.9 |
| sync/notify_pingpong | hio | 67.4 | tokio-ct | 304.4 | 4.5 |
| sync/oneshot_rt | hio | 62.8 | tokio-ct | 102.1 | 1.6 |
| sync/rwlock_read | hio | 6.5 | tokio-ct | 59.6 | 9.2 |
| sync/rwlock_write | hio | 6 | tokio-ct | 58.5 | 9.8 |
| sync/sem_round | hio | 8.6 | tokio-ct | 64.3 | 7.5 |

### Windows aarch64

#### Windows aarch64 · 8 cores

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 1.7 | - | - | - |
| sync/mpsc_pair | hio | 92.8 | tokio-ct | 436.3 | 4.7 |
| sync/mutex_lock | hio | 26 | tokio-ct | 253.7 | 9.8 |
| sync/notify_pingpong | hio | 384.8 | tokio-ct | 1,226.6 | 3.2 |
| sync/oneshot_rt | hio | 524.6 | tokio-ct | 667.9 | 1.3 |
| sync/rwlock_read | hio | 26.5 | tokio-ct | 243.8 | 9.2 |
| sync/rwlock_write | hio | 24.3 | tokio-ct | 247.3 | 10.2 |
| sync/sem_round | hio | 43.1 | tokio-ct | 246.4 | 5.7 |
