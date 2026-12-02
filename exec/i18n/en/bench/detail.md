### Linux x86_64

#### Linux x86_64 · 4 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 326,056.3 | tokio | 1,334,206.4 | 4.1 |
| spawn/blocking_round | hio | 22,934.1 | tokio | 47,320.9 | 2.1 |
| spawn/done | hio | 70.3 | tokio-ct | 316.2 | 4.5 |
| spawn/many_batch | hio | 3,042.6 | monoio | 7,639.1 | 2.5 |
| spawn/remote_wake | hio-mesh | 45,065.6 | - | - | - |
| spawn/yield_rt | hio | 23.2 | tokio-mt | 61.4 | 2.6 |
| timer/arm_cancel | hio | 36.4 | compio | 94.8 | 2.6 |
| timer/fire_batch | - | - | compio | 80,421.1 | - |
| timer/fire_batch_virtual | hio | 47,147.4 | tokio-ct | 1,094,308.9 | 23.2 |
| timer/timeout_ready | hio | 4.9 | compio | 5.8 | 1.2 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 156,571.3 | tokio | 412,115.1 | 2.6 |
| spawn/blocking_round | hio | 20,384.5 | tokio | 31,123.5 | 1.5 |
| spawn/done | hio | 85.2 | monoio | 145.1 | 1.7 |
| spawn/many_batch | hio | 5,519.3 | monoio | 4,079 | 0.7 |
| spawn/remote_wake | hio-mesh | 39,102.2 | - | - | - |
| spawn/yield_rt | hio | 27.7 | tokio-mt | 34.4 | 1.2 |
| timer/arm_cancel | hio | 31.2 | compio | 108 | 3.5 |
| timer/fire_batch | - | - | smol | 77,943 | - |
| timer/fire_batch_virtual | hio | 81,308.9 | tokio-ct | 418,299.8 | 5.1 |
| timer/timeout_ready | hio | 11.3 | compio | 5.8 | 0.5 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 2,574,574.2 | tokio | 1,380,313.9 | 0.5 |
| spawn/blocking_round | hio | 246,061.4 | tokio | 565,250.1 | 2.3 |
| spawn/done | hio | 88.2 | monoio | 191.9 | 2.2 |
| spawn/many_batch | hio | 3,873.7 | monoio | 4,797.6 | 1.2 |
| spawn/remote_wake | hio-mesh | 995,121 | - | - | - |
| spawn/yield_rt | hio | 34.1 | tokio-mt | 44.8 | 1.3 |
| timer/arm_cancel | hio | 40.4 | compio | 150.4 | 3.7 |
| timer/fire_batch | - | - | compio | 269,805 | - |
| timer/fire_batch_virtual | hio | 48,897.3 | tokio-ct | 458,652.9 | 9.4 |
| timer/timeout_ready | hio | 6.3 | compio | 7.3 | 1.2 |

#### Linux x86_64 · 4 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 97,194.6 | tokio | 507,787.1 | 5.2 |
| spawn/blocking_round | hio | 21,113 | tokio | 26,168.1 | 1.2 |
| spawn/done | hio | 73.8 | monoio | 165.1 | 2.2 |
| spawn/many_batch | hio | 4,931.1 | monoio | 4,124.7 | 0.8 |
| spawn/remote_wake | hio-mesh | 17,697.1 | - | - | - |
| spawn/yield_rt | hio | 22.3 | tokio-mt | 33 | 1.5 |
| timer/arm_cancel | hio | 26.3 | compio | 112.5 | 4.3 |
| timer/fire_batch | - | - | compio | 65,634.2 | - |
| timer/fire_batch_virtual | hio | 94,095.5 | tokio-ct | 696,041.5 | 7.4 |
| timer/timeout_ready | hio | 10.1 | compio | 5.2 | 0.5 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 152,159.5 | tokio | 546,116.2 | 3.6 |
| spawn/blocking_round | hio | 23,228.3 | tokio | 28,905.5 | 1.2 |
| spawn/done | hio | 62.1 | monoio | 147.8 | 2.4 |
| spawn/many_batch | hio | 2,793.9 | monoio | 4,422.9 | 1.6 |
| spawn/remote_wake | hio-mesh | 41,107.4 | - | - | - |
| spawn/yield_rt | hio | 22.8 | tokio-mt | 34.6 | 1.5 |
| timer/arm_cancel | hio | 26.9 | compio | 109.4 | 4.1 |
| timer/fire_batch | - | - | compio | 73,867.9 | - |
| timer/fire_batch_virtual | hio | 36,425.6 | tokio-ct | 356,562.4 | 9.8 |
| timer/timeout_ready | hio | 5.4 | compio | 5.6 | 1 |

### Linux aarch64

#### Linux aarch64 · 6 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 114,205.9 | tokio | 572,443.7 | 5 |
| spawn/blocking_round | hio | 26,637.6 | tokio | 89,148.5 | 3.3 |
| spawn/done | hio | 71.9 | monoio | 314.8 | 4.4 |
| spawn/many_batch | hio | 2,775.2 | monoio | 5,406.2 | 1.9 |
| spawn/remote_wake | hio-mesh | 111,565.1 | - | - | - |
| spawn/yield_rt | hio | 27.8 | tokio-mt | 62.2 | 2.2 |
| timer/arm_cancel | hio | 37.4 | compio | 108.2 | 2.9 |
| timer/fire_batch | - | - | compio | 79,603.2 | - |
| timer/fire_batch_virtual | hio | 47,249 | tokio-ct | 606,312.3 | 12.8 |
| timer/timeout_ready | hio | 5.2 | compio | 6.4 | 1.2 |

#### Linux aarch64 · 1 core

Event reactor: epoll. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 5,465,471.6 | tokio | 4,745,494.8 | 0.9 |
| spawn/blocking_round | hio | 84,524.4 | tokio | 69,053.4 | 0.8 |
| spawn/done | hio | 552.2 | tokio-ct | 2,668.8 | 4.8 |
| spawn/many_batch | hio | 21,770.7 | smol | 93,181.9 | 4.3 |
| spawn/remote_wake | hio-mesh | 76,728 | - | - | - |
| spawn/yield_rt | hio | 211.4 | tokio-mt | 337.1 | 1.6 |
| timer/arm_cancel | hio | 251.3 | tokio-mt | 1,585.2 | 6.3 |
| timer/fire_batch | - | - | smol | 191,851.2 | - |
| timer/fire_batch_virtual | hio | 326,670.8 | tokio-ct | 3,943,483.1 | 12.1 |
| timer/timeout_ready | hio | 20 | tokio-ct | 338.9 | 17 |

### macOS aarch64

#### macOS aarch64 · 12 cores

Event reactor: kqueue. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 131,650.6 | tokio | 475,593 | 3.6 |
| spawn/blocking_round | hio | 3,449 | tokio | 7,075.5 | 2.1 |
| spawn/done | hio | 42.7 | tokio-ct | 559.6 | 13.1 |
| spawn/many_batch | hio | 2,950 | smol | 8,561 | 2.9 |
| spawn/remote_wake | hio-mesh | 7,562 | - | - | - |
| spawn/yield_rt | hio | 15.8 | tokio-mt | 28.5 | 1.8 |
| timer/arm_cancel | hio | 11.9 | compio | 39.2 | 3.3 |
| timer/fire_batch | - | - | compio | 63,505.2 | - |
| timer/fire_batch_virtual | hio | 30,483.2 | tokio-ct | 390,849.2 | 12.8 |
| timer/timeout_ready | hio | 4.4 | compio | 1.9 | 0.4 |

#### macOS aarch64 · 12 cores

Event reactor: kqueue. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 136,037.9 | tokio | 506,360.5 | 3.7 |
| spawn/blocking_round | hio | 3,573.9 | tokio | 5,951.6 | 1.7 |
| spawn/done | hio | 35.7 | smol | 223.6 | 6.3 |
| spawn/many_batch | hio | 1,355 | smol | 9,584.7 | 7.1 |
| spawn/remote_wake | hio-mesh | 6,867.3 | - | - | - |
| spawn/yield_rt | hio | 15.1 | tokio-mt | 30.9 | 2.1 |
| timer/arm_cancel | hio | 12.7 | compio | 42 | 3.3 |
| timer/fire_batch | - | - | compio | 62,084.6 | - |
| timer/fire_batch_virtual | hio | 17,540.4 | tokio-ct | 400,973.6 | 22.9 |
| timer/timeout_ready | hio | 1.9 | compio | 2 | 1.1 |

### Windows x86_64

#### Windows x86_64 · 8 cores

Event reactor: iocp. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 286,454.8 | tokio | 712,872 | 2.5 |
| spawn/blocking_round | hio | 9,826.1 | tokio | 23,532.1 | 2.4 |
| spawn/done | hio | 63.5 | compio | 177.8 | 2.8 |
| spawn/many_batch | hio | 2,462.9 | compio | 9,128.9 | 3.7 |
| spawn/remote_wake | hio-mesh | 17,424.6 | - | - | - |
| spawn/yield_rt | hio | 25.8 | compio | 37.9 | 1.5 |
| timer/arm_cancel | hio | 35.5 | compio | 119.9 | 3.4 |
| timer/fire_batch | - | - | compio | 61,860.4 | - |
| timer/fire_batch_virtual | hio | 43,485.3 | tokio-ct | 793,205.8 | 18.2 |
| timer/timeout_ready | hio | 3.6 | compio | 4.4 | 1.2 |

### Windows aarch64

#### Windows aarch64 · 8 cores

Event reactor: iocp. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 43,034.2 | tokio | 3,087,964.6 | 71.8 |
| spawn/blocking_round | hio | 12,403.7 | tokio | 45,870.3 | 3.7 |
| spawn/done | hio | 348.1 | compio | 1,087 | 3.1 |
| spawn/many_batch | hio | 14,547 | compio | 51,179.9 | 3.5 |
| spawn/remote_wake | hio-mesh | 36,221.7 | - | - | - |
| spawn/yield_rt | hio | 138.9 | compio | 157.5 | 1.1 |
| timer/arm_cancel | hio | 154.7 | compio | 435 | 2.8 |
| timer/fire_batch | - | - | smol | 93,723.4 | - |
| timer/fire_batch_virtual | hio | 203,535.2 | tokio-ct | 2,904,073.3 | 14.3 |
| timer/timeout_ready | hio | 13.2 | compio | 18.5 | 1.4 |
