### Linux x86_64

#### Linux x86_64 · 4 цөм

Үйл явдлын реактор: io_uring. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 311,458.5 | tokio | 979,943.7 | 3.1 |
| spawn/blocking_round | hio | 16,111.1 | tokio | 42,022.1 | 2.6 |
| spawn/done | hio | 62 | tokio-ct | 317.2 | 5.1 |
| spawn/many_batch | hio | 3,094.8 | monoio | 7,372.9 | 2.4 |
| spawn/remote_wake | hio-mesh | 40,927.5 | - | - | - |
| spawn/yield_rt | hio | 25.9 | tokio-mt | 58.8 | 2.3 |
| timer/arm_cancel | hio | 36.5 | compio | 101.2 | 2.8 |
| timer/fire_batch | - | - | compio | 72,644.8 | - |
| timer/fire_batch_virtual | hio | 48,201.3 | tokio-ct | 1,136,207 | 23.6 |
| timer/timeout_ready | hio | 5 | compio | 5.3 | 1.1 |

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
| spawn/blocking_batch64 | hio | 3,087,382.7 | tokio | 1,023,256.1 | 0.3 |
| spawn/blocking_round | hio | 179,443.4 | tokio | 462,146.2 | 2.6 |
| spawn/done | hio | 90.2 | monoio | 191.9 | 2.1 |
| spawn/many_batch | hio | 4,176 | monoio | 4,902.4 | 1.2 |
| spawn/remote_wake | hio-mesh | 1,284,302.4 | - | - | - |
| spawn/yield_rt | hio | 36.5 | tokio-mt | 42.7 | 1.2 |
| timer/arm_cancel | hio | 44.4 | compio | 133.9 | 3 |
| timer/fire_batch | - | - | compio | 316,373.5 | - |
| timer/fire_batch_virtual | hio | 48,671.1 | tokio-ct | 474,297 | 9.7 |
| timer/timeout_ready | hio | 6.3 | compio | 7.1 | 1.1 |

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
| spawn/blocking_batch64 | hio | 124,655.8 | tokio | 401,165.9 | 3.2 |
| spawn/blocking_round | hio | 21,929.4 | tokio | 35,870.3 | 1.6 |
| spawn/done | hio | 81.3 | monoio | 148.4 | 1.8 |
| spawn/many_batch | hio | 5,625.8 | monoio | 4,289.1 | 0.8 |
| spawn/remote_wake | hio-mesh | 39,033.8 | - | - | - |
| spawn/yield_rt | hio | 26.3 | tokio-mt | 33.3 | 1.3 |
| timer/arm_cancel | hio | 29.1 | compio | 106.7 | 3.7 |
| timer/fire_batch | - | - | compio | 77,526.1 | - |
| timer/fire_batch_virtual | hio | 77,729.1 | tokio-ct | 411,836.4 | 5.3 |
| timer/timeout_ready | hio | 11.6 | compio | 6 | 0.5 |

### Linux aarch64

#### Linux aarch64 · 6 цөм

Үйл явдлын реактор: io_uring. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 158,813.3 | tokio | 1,154,853.7 | 7.3 |
| spawn/blocking_round | hio | 36,491.3 | tokio | 108,557.5 | 3 |
| spawn/done | hio | 67.2 | tokio-ct | 292.5 | 4.4 |
| spawn/many_batch | hio | 2,779.8 | monoio | 5,545.2 | 2 |
| spawn/remote_wake | hio-mesh | 187,419.8 | - | - | - |
| spawn/yield_rt | hio | 27.7 | tokio-mt | 71.1 | 2.6 |
| timer/arm_cancel | hio | 36.3 | compio | 108.8 | 3 |
| timer/fire_batch | - | - | compio | 84,167.4 | - |
| timer/fire_batch_virtual | hio | 47,166.1 | tokio-ct | 654,576 | 13.9 |
| timer/timeout_ready | hio | 5.3 | compio | 5.7 | 1.1 |

#### Linux aarch64 · 1 цөм

Үйл явдлын реактор: epoll. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 5,223,632.8 | tokio | 4,865,107.1 | 0.9 |
| spawn/blocking_round | hio | 80,246.2 | tokio | 70,007 | 0.9 |
| spawn/done | hio | 551.4 | tokio-ct | 2,097.7 | 3.8 |
| spawn/many_batch | hio | 22,061.9 | smol | 99,205.1 | 4.5 |
| spawn/remote_wake | hio-mesh | 75,501 | - | - | - |
| spawn/yield_rt | hio | 210 | tokio-mt | 333.3 | 1.6 |
| timer/arm_cancel | hio | 243.1 | tokio-mt | 1,537.3 | 6.3 |
| timer/fire_batch | - | - | smol | 183,341.6 | - |
| timer/fire_batch_virtual | hio | 440,711.8 | tokio-ct | 4,118,373.6 | 9.3 |
| timer/timeout_ready | hio | 19.6 | tokio-ct | 329 | 16.7 |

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
| spawn/blocking_batch64 | hio | 126,345.9 | tokio | 485,792.4 | 3.8 |
| spawn/blocking_round | hio | 4,308.7 | tokio | 6,214.9 | 1.4 |
| spawn/done | hio | 36 | smol | 235.3 | 6.5 |
| spawn/many_batch | hio | 1,413.8 | smol | 9,975.2 | 7.1 |
| spawn/remote_wake | hio-mesh | 7,030.2 | - | - | - |
| spawn/yield_rt | hio | 14.8 | tokio-mt | 31.1 | 2.1 |
| timer/arm_cancel | hio | 12.9 | compio | 41.8 | 3.2 |
| timer/fire_batch | - | - | compio | 58,367.2 | - |
| timer/fire_batch_virtual | hio | 17,601.1 | tokio-ct | 401,135 | 22.8 |
| timer/timeout_ready | hio | 2 | compio | 2 | 1 |

### Windows x86_64

#### Windows x86_64 · 8 цөм

Үйл явдлын реактор: iocp. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 284,146.9 | tokio | 1,854,167.2 | 6.5 |
| spawn/blocking_round | hio | 11,704.6 | tokio | 22,126.2 | 1.9 |
| spawn/done | hio | 69.8 | compio | 183.9 | 2.6 |
| spawn/many_batch | hio | 2,553.3 | compio | 9,098.3 | 3.6 |
| spawn/remote_wake | hio-mesh | 17,612.9 | - | - | - |
| spawn/yield_rt | hio | 25.4 | compio | 37.1 | 1.5 |
| timer/arm_cancel | hio | 33.5 | compio | 113.7 | 3.4 |
| timer/fire_batch | - | - | compio | 61,692.2 | - |
| timer/fire_batch_virtual | hio | 43,893.8 | tokio-ct | 637,246.8 | 14.5 |
| timer/timeout_ready | hio | 3.8 | compio | 4.9 | 1.3 |

### Windows aarch64

#### Windows aarch64 · 8 цөм

Үйл явдлын реактор: iocp. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
| --- | --- | ---: | --- | ---: | ---: |
| spawn/blocking_batch64 | hio | 38,242 | tokio | 16,759,154.5 | 438.2 |
| spawn/blocking_round | hio | 11,779.2 | tokio | 45,491.2 | 3.9 |
| spawn/done | hio | 347.5 | compio | 1,106.1 | 3.2 |
| spawn/many_batch | hio | 14,721.3 | compio | 50,818.1 | 3.5 |
| spawn/remote_wake | hio-mesh | 35,161 | - | - | - |
| spawn/yield_rt | hio | 139 | compio | 157.2 | 1.1 |
| timer/arm_cancel | hio | 154.7 | compio | 427.9 | 2.8 |
| timer/fire_batch | - | - | compio | 101,258 | - |
| timer/fire_batch_virtual | hio | 202,589.2 | tokio-ct | 2,901,081.3 | 14.3 |
| timer/timeout_ready | hio | 13.3 | compio | 18.4 | 1.4 |
