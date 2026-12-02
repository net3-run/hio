### Linux x86_64

#### Linux x86_64 · 4 цөм

Үйл явдлын реактор: io_uring. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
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
| spawn/blocking_batch64 | hio | 175,793.1 | tokio | 405,116.5 | 2.3 |
| spawn/blocking_round | hio | 23,612 | tokio | 26,652.9 | 1.1 |
| spawn/done | hio | 69.3 | monoio | 136.2 | 2 |
| spawn/many_batch | hio | 2,679.1 | monoio | 3,828.5 | 1.4 |
| spawn/remote_wake | hio-mesh | 31,087.9 | - | - | - |
| spawn/yield_rt | hio | 24.1 | tokio-mt | 33.4 | 1.4 |
| timer/arm_cancel | hio | 28.5 | compio | 101.4 | 3.6 |
| timer/fire_batch | - | - | compio | 70,378.7 | - |
| timer/fire_batch_virtual | hio | 33,554.7 | tokio-ct | 354,257.8 | 10.6 |
| timer/timeout_ready | hio | 5.3 | compio | 5.6 | 1 |

### Linux aarch64

#### Linux aarch64 · 6 цөм

Үйл явдлын реактор: io_uring. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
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

#### Windows x86_64 · 8 цөм

Үйл явдлын реактор: iocp. Зарцуулсан хугацааны нэгж: наносекунд (ns); хурдатгалын харьцаа = өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа / hio-ийн медиан зарцуулсан хугацаа.

| Нөхцөл байдал | hio-ийн хамгийн хурдан хэрэгжүүлэлт | hio-ийн медиан зарцуулсан хугацаа | Шилдэг өрсөлдөгч бүтээгдэхүүн | Өрсөлдөгч бүтээгдэхүүний медиан зарцуулсан хугацаа | Хурдатгалын харьцаа |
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
