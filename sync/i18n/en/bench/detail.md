### Linux x86_64

#### Linux x86_64 · 4 cores

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.8 | - | - | - |
| sync/mpsc_pair | hio | 18.6 | tokio-ct | 133.8 | 7.2 |
| sync/mutex_lock | hio | 6.3 | tokio-ct | 63 | 10 |
| sync/notify_pingpong | hio | 69.7 | tokio-ct | 316.5 | 4.5 |
| sync/oneshot_rt | hio | 25.4 | tokio-ct | 77.3 | 3 |
| sync/rwlock_read | hio | 6.5 | tokio-ct | 59.7 | 9.2 |
| sync/rwlock_write | hio | 6.2 | tokio-ct | 60.4 | 9.7 |
| sync/sem_round | hio | 7.8 | tokio-ct | 67.1 | 8.6 |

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
| sync/gate_round | hio | 0.9 | - | - | - |
| sync/mpsc_pair | hio | 21.8 | tokio-ct | 100.8 | 4.6 |
| sync/mutex_lock | hio | 8.6 | tokio-ct | 47.7 | 5.5 |
| sync/notify_pingpong | hio | 90.5 | tokio-ct | 241 | 2.7 |
| sync/oneshot_rt | hio | 37.3 | tokio-ct | 48.9 | 1.3 |
| sync/rwlock_read | hio | 7.7 | tokio-ct | 43.4 | 5.6 |
| sync/rwlock_write | hio | 7.9 | tokio-ct | 45.6 | 5.8 |
| sync/sem_round | hio | 12.7 | tokio-ct | 45.4 | 3.6 |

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
| sync/gate_round | hio | 1 | - | - | - |
| sync/mpsc_pair | hio | 18.3 | tokio-ct | 123.9 | 6.8 |
| sync/mutex_lock | hio | 9.3 | tokio-ct | 66 | 7.1 |
| sync/notify_pingpong | hio | 92.3 | tokio-ct | 307.9 | 3.3 |
| sync/oneshot_rt | hio | 34.2 | tokio-ct | 91.1 | 2.7 |
| sync/rwlock_read | hio | 8.1 | tokio-ct | 60.3 | 7.4 |
| sync/rwlock_write | hio | 6.7 | tokio-ct | 64.1 | 9.6 |
| sync/sem_round | hio | 8.6 | tokio-ct | 63.9 | 7.4 |

#### Linux aarch64 · 1 core

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 3.8 | - | - | - |
| sync/mpsc_pair | hio | 134.2 | tokio-ct | 584.7 | 4.4 |
| sync/mutex_lock | hio | 40.9 | tokio-ct | 311.8 | 7.6 |
| sync/notify_pingpong | hio | 611.7 | tokio-ct | 1,666.6 | 2.7 |
| sync/oneshot_rt | hio | 189.7 | tokio-ct | 348.2 | 1.8 |
| sync/rwlock_read | hio | 38.4 | tokio-ct | 302.2 | 7.9 |
| sync/rwlock_write | hio | 37.4 | tokio-ct | 304.9 | 8.2 |
| sync/sem_round | hio | 63.7 | tokio-ct | 311.8 | 4.9 |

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
| sync/mpsc_pair | hio | 7.2 | tokio-ct | 157.1 | 21.9 |
| sync/mutex_lock | hio | 2.7 | tokio-ct | 119.1 | 43.7 |
| sync/notify_pingpong | hio | 46.1 | tokio-ct | 629.4 | 13.7 |
| sync/oneshot_rt | hio | 16.4 | tokio-ct | 135.9 | 8.3 |
| sync/rwlock_read | hio | 4 | tokio-ct | 117.1 | 29.3 |
| sync/rwlock_write | hio | 2.7 | tokio-ct | 118.4 | 43.4 |
| sync/sem_round | hio | 4.2 | tokio-ct | 115.9 | 27.6 |

### Windows x86_64

#### Windows x86_64 · 8 cores

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 0.6 | - | - | - |
| sync/mpsc_pair | hio | 19 | tokio-ct | 119.8 | 6.3 |
| sync/mutex_lock | hio | 5.3 | tokio-ct | 63.2 | 11.9 |
| sync/notify_pingpong | hio | 67.4 | tokio-ct | 289.3 | 4.3 |
| sync/oneshot_rt | hio | 67.9 | tokio-ct | 109.2 | 1.6 |
| sync/rwlock_read | hio | 5.5 | tokio-ct | 69.2 | 12.7 |
| sync/rwlock_write | hio | 6.9 | tokio-ct | 63.2 | 9.1 |
| sync/sem_round | hio | 9.8 | tokio-ct | 62.1 | 6.4 |

### Windows aarch64

#### Windows aarch64 · 8 cores

Time unit: nanoseconds (ns); Speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| sync/gate_round | hio | 1.7 | - | - | - |
| sync/mpsc_pair | hio | 94 | tokio-ct | 437.3 | 4.7 |
| sync/mutex_lock | hio | 26.1 | tokio-ct | 250.6 | 9.6 |
| sync/notify_pingpong | hio | 387.9 | tokio-ct | 1,232.3 | 3.2 |
| sync/oneshot_rt | hio | 528.4 | tokio-ct | 684.1 | 1.3 |
| sync/rwlock_read | hio | 26.7 | tokio-ct | 243.4 | 9.1 |
| sync/rwlock_write | hio | 24.4 | tokio-ct | 244.8 | 10 |
| sync/sem_round | hio | 43.4 | tokio-ct | 245.4 | 5.7 |
