hio_mock 的 3 个场景由 hio 自身的确定性模拟实现参与，没有外部竞品，可作回归基线；下表列出 11 台主机上最快实现的中位耗时。

### Linux x86_64

#### Linux x86_64 · 4 核

耗时单位为纳秒（ns），仅作回归基线，不与竞品比较。

| 场景 | 实现 | 中位耗时 |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 7,903.4 |
| mock/tcp_echo_4k | mock | 7,025.4 |
| mock/wake_storm | mock | 20.6 |

#### Linux x86_64 · 8 核

耗时单位为纳秒（ns），仅作回归基线，不与竞品比较。

| 场景 | 实现 | 中位耗时 |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 6,562.8 |
| mock/tcp_echo_4k | mock | 5,955.2 |
| mock/wake_storm | mock | 12.3 |

#### Linux x86_64 · 8 核

耗时单位为纳秒（ns），仅作回归基线，不与竞品比较。

| 场景 | 实现 | 中位耗时 |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 9,567.9 |
| mock/tcp_echo_4k | mock | 7,589.2 |
| mock/wake_storm | mock | 15 |

#### Linux x86_64 · 4 核

耗时单位为纳秒（ns），仅作回归基线，不与竞品比较。

| 场景 | 实现 | 中位耗时 |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 5,800.6 |
| mock/tcp_echo_4k | mock | 5,080.6 |
| mock/wake_storm | mock | 11.6 |

#### Linux x86_64 · 8 核

耗时单位为纳秒（ns），仅作回归基线，不与竞品比较。

| 场景 | 实现 | 中位耗时 |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 6,627.3 |
| mock/tcp_echo_4k | mock | 6,223.8 |
| mock/wake_storm | mock | 12.2 |

### Linux aarch64

#### Linux aarch64 · 6 核

耗时单位为纳秒（ns），仅作回归基线，不与竞品比较。

| 场景 | 实现 | 中位耗时 |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 5,720.6 |
| mock/tcp_echo_4k | mock | 4,369.3 |
| mock/wake_storm | mock | 21.1 |

#### Linux aarch64 · 1 核

耗时单位为纳秒（ns），仅作回归基线，不与竞品比较。

| 场景 | 实现 | 中位耗时 |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 17,196 |
| mock/tcp_echo_4k | mock | 14,444.6 |
| mock/wake_storm | mock | 78.3 |

### macOS aarch64

#### macOS aarch64 · 12 核

耗时单位为纳秒（ns），仅作回归基线，不与竞品比较。

| 场景 | 实现 | 中位耗时 |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 2,375 |
| mock/tcp_echo_4k | mock | 2,099.9 |
| mock/wake_storm | mock | 4.4 |

#### macOS aarch64 · 12 核

耗时单位为纳秒（ns），仅作回归基线，不与竞品比较。

| 场景 | 实现 | 中位耗时 |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 2,413.4 |
| mock/tcp_echo_4k | mock | 2,121.2 |
| mock/wake_storm | mock | 4.5 |

### Windows x86_64

#### Windows x86_64 · 8 核

耗时单位为纳秒（ns），仅作回归基线，不与竞品比较。

| 场景 | 实现 | 中位耗时 |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 8,466.8 |
| mock/tcp_echo_4k | mock | 8,221.3 |
| mock/wake_storm | mock | 15.7 |

### Windows aarch64

#### Windows aarch64 · 8 核

耗时单位为纳秒（ns），仅作回归基线，不与竞品比较。

| 场景 | 实现 | 中位耗时 |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 19,365.9 |
| mock/tcp_echo_4k | mock | 15,536.2 |
| mock/wake_storm | mock | 79.4 |

原始数据见 `bench/bench/data/*.json`。
