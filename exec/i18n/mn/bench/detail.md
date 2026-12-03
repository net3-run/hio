### Linux x86_64

#### Linux x86_64 · 4 цөм

Үйл явдлын реактор: io_uring. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 238,401.1 | tokio | 1,084,643.1 | 4.5 |
| spawn/blocking_round | hio | 19,295.9 | tokio | 46,167.4 | 2.4 |
| spawn/done | hio | 68.3 | tokio-ct | 299.1 | 4.4 |
| spawn/many_batch | hio | 3,402.5 | monoio | 8,127.5 | 2.4 |
| spawn/remote_wake | hio-mesh | 47,889 | - | - | - |
| spawn/yield_rt | hio | 25 | tokio-mt | 59.6 | 2.4 |
| timer/arm_cancel | hio | 36.9 | compio | 106.5 | 2.9 |
| timer/fire_batch | - | - | compio | 74,902.3 | - |
| timer/fire_batch_virtual | hio | 48,842.5 | tokio-ct | 1,111,895.3 | 22.8 |
| timer/timeout_ready | hio | 5 | compio | 5.5 | 1.1 |

#### Linux x86_64 · 8 цөм

Үйл явдлын реактор: io_uring. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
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

#### Linux x86_64 · 8 цөм

Үйл явдлын реактор: io_uring. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 2,348,372.7 | tokio | 477,003.5 | 0.2 |
| spawn/blocking_round | hio | 227,233.7 | tokio | 498,992.6 | 2.2 |
| spawn/done | hio | 90.6 | monoio | 194.9 | 2.2 |
| spawn/many_batch | hio | 3,800.4 | monoio | 5,770.3 | 1.5 |
| spawn/remote_wake | hio-mesh | 328,847.4 | - | - | - |
| spawn/yield_rt | hio | 37.6 | tokio-mt | 45.1 | 1.2 |
| timer/arm_cancel | hio | 42.3 | compio | 128.9 | 3 |
| timer/fire_batch | - | - | smol | 312,765 | - |
| timer/fire_batch_virtual | hio | 49,278.8 | tokio-ct | 454,429.1 | 9.2 |
| timer/timeout_ready | hio | 6.1 | compio | 6.8 | 1.1 |

#### Linux x86_64 · 4 цөм

Үйл явдлын реактор: io_uring. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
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

#### Linux x86_64 · 8 цөм

Үйл явдлын реактор: io_uring. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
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

#### Linux aarch64 · 6 цөм

Үйл явдлын реактор: io_uring. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 251,525.7 | tokio | 862,500.5 | 3.4 |
| spawn/blocking_round | hio | 23,981.7 | tokio | 127,692.7 | 5.3 |
| spawn/done | hio | 72.3 | monoio | 312.5 | 4.3 |
| spawn/many_batch | hio | 2,770.7 | monoio | 5,616.4 | 2 |
| spawn/remote_wake | hio-mesh | 102,963.9 | - | - | - |
| spawn/yield_rt | hio | 27.8 | tokio-mt | 61.8 | 2.2 |
| timer/arm_cancel | hio | 36.6 | compio | 112.4 | 3.1 |
| timer/fire_batch | - | - | compio | 75,479.6 | - |
| timer/fire_batch_virtual | hio | 43,280.4 | tokio-ct | 630,908.8 | 14.6 |
| timer/timeout_ready | hio | 5.4 | compio | 5.5 | 1 |

#### Linux aarch64 · 1 цөм

Үйл явдлын реактор: epoll. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 5,309,044.3 | tokio | 4,778,046.9 | 0.9 |
| spawn/blocking_round | hio | 84,559.5 | tokio | 69,038.2 | 0.8 |
| spawn/done | hio | 570.6 | tokio-ct | 1,685.6 | 3 |
| spawn/many_batch | hio | 21,877.7 | smol | 93,027.4 | 4.3 |
| spawn/remote_wake | hio-mesh | 76,298 | - | - | - |
| spawn/yield_rt | hio | 216.3 | tokio-mt | 343.8 | 1.6 |
| timer/arm_cancel | hio | 241.1 | tokio-mt | 1,581.3 | 6.6 |
| timer/fire_batch | - | - | smol | 187,276.2 | - |
| timer/fire_batch_virtual | hio | 315,191.5 | tokio-ct | 3,974,467.2 | 12.6 |
| timer/timeout_ready | hio | 19.9 | tokio-ct | 336.9 | 16.9 |

### macOS aarch64

#### macOS aarch64 · 12 цөм

Үйл явдлын реактор: kqueue. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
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

#### macOS aarch64 · 12 цөм

Үйл явдлын реактор: kqueue. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 148,568.1 | tokio | 494,011.3 | 3.3 |
| spawn/blocking_round | hio | 3,625.3 | tokio | 6,609.5 | 1.8 |
| spawn/done | hio | 36.3 | tokio-ct | 537 | 14.8 |
| spawn/many_batch | hio | 1,395.6 | smol | 9,573.9 | 6.9 |
| spawn/remote_wake | hio-mesh | 7,014.4 | - | - | - |
| spawn/yield_rt | hio | 15.3 | tokio-mt | 33.4 | 2.2 |
| timer/arm_cancel | hio | 13 | compio | 41.9 | 3.2 |
| timer/fire_batch | - | - | compio | 58,502.5 | - |
| timer/fire_batch_virtual | hio | 17,644.2 | tokio-ct | 428,216.4 | 24.3 |
| timer/timeout_ready | hio | 1.9 | compio | 2 | 1 |

### Windows x86_64

#### Windows x86_64 · 8 цөм

Үйл явдлын реактор: iocp. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 380,669.4 | tokio | 664,920.6 | 1.7 |
| spawn/blocking_round | hio | 14,013.7 | tokio | 26,947.7 | 1.9 |
| spawn/done | hio | 69.8 | compio | 182 | 2.6 |
| spawn/many_batch | hio | 2,669.2 | compio | 7,949.8 | 3 |
| spawn/remote_wake | hio-mesh | 19,144.1 | - | - | - |
| spawn/yield_rt | hio | 26.6 | compio | 40.4 | 1.5 |
| timer/arm_cancel | hio | 39.6 | compio | 123.5 | 3.1 |
| timer/fire_batch | - | - | compio | 61,764.2 | - |
| timer/fire_batch_virtual | hio | 45,566.8 | tokio-ct | 708,878.9 | 15.6 |
| timer/timeout_ready | hio | 3.9 | compio | 4.4 | 1.1 |

### Windows aarch64

#### Windows aarch64 · 8 цөм

Үйл явдлын реактор: iocp. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 42,765.8 | tokio | 2,817,425 | 65.9 |
| spawn/blocking_round | hio | 12,856.8 | tokio | 39,017.4 | 3 |
| spawn/done | hio | 354.4 | compio | 1,083 | 3.1 |
| spawn/many_batch | hio | 14,793.7 | compio | 51,546.3 | 3.5 |
| spawn/remote_wake | hio-mesh | 30,890.6 | - | - | - |
| spawn/yield_rt | hio | 139.4 | compio | 160 | 1.1 |
| timer/arm_cancel | hio | 155.9 | compio | 427.1 | 2.7 |
| timer/fire_batch | - | - | smol | 90,219.6 | - |
| timer/fire_batch_virtual | hio | 205,389.1 | tokio-ct | 2,847,013.3 | 13.9 |
| timer/timeout_ready | hio | 13.3 | compio | 18.6 | 1.4 |
