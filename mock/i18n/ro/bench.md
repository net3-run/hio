Cei 3 scenarii din hio_mock sunt acoperiți de implementarea de simulare deterministă proprie a hio, fără concurenți externi, și pot servi ca linie de bază pentru regresie; tabelul de mai jos listează timpul median de execuție al celei mai rapide implementări pe 11 mașini.

### Linux x86_64

#### Linux x86_64 · 4 nuclee

Timpul de execuție este exprimat în nanosecunde (ns), servind doar ca linie de bază pentru regresie, fără comparație cu concurenții.

| Scenariu | Implementare | Timp median de execuție |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 7,903.4 |
| mock/tcp_echo_4k | mock | 7,025.4 |
| mock/wake_storm | mock | 20.6 |

#### Linux x86_64 · 8 nuclee

Timpul de execuție este exprimat în nanosecunde (ns), servind doar ca linie de bază pentru regresie, fără comparație cu concurenții.

| Scenariu | Implementare | Timp median de execuție |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 6,562.8 |
| mock/tcp_echo_4k | mock | 5,955.2 |
| mock/wake_storm | mock | 12.3 |

#### Linux x86_64 · 8 nuclee

Timpul de execuție este exprimat în nanosecunde (ns), servind doar ca linie de bază pentru regresie, fără comparație cu concurenții.

| Scenariu | Implementare | Timp median de execuție |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 9,567.9 |
| mock/tcp_echo_4k | mock | 7,589.2 |
| mock/wake_storm | mock | 15 |

#### Linux x86_64 · 4 nuclee

Timpul de execuție este exprimat în nanosecunde (ns), servind doar ca linie de bază pentru regresie, fără comparație cu concurenții.

| Scenariu | Implementare | Timp median de execuție |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 5,800.6 |
| mock/tcp_echo_4k | mock | 5,080.6 |
| mock/wake_storm | mock | 11.6 |

#### Linux x86_64 · 8 nuclee

Timpul de execuție este exprimat în nanosecunde (ns), servind doar ca linie de bază pentru regresie, fără comparație cu concurenții.

| Scenariu | Implementare | Timp median de execuție |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 6,627.3 |
| mock/tcp_echo_4k | mock | 6,223.8 |
| mock/wake_storm | mock | 12.2 |

### Linux aarch64

#### Linux aarch64 · 6 nuclee

Timpul de execuție este exprimat în nanosecunde (ns), servind doar ca linie de bază pentru regresie, fără comparație cu concurenții.

| Scenariu | Implementare | Timp median de execuție |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 5,720.6 |
| mock/tcp_echo_4k | mock | 4,369.3 |
| mock/wake_storm | mock | 21.1 |

#### Linux aarch64 · 1 nucleu

Timpul de execuție este exprimat în nanosecunde (ns), servind doar ca linie de bază pentru regresie, fără comparație cu concurenții.

| Scenariu | Implementare | Timp median de execuție |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 17,196 |
| mock/tcp_echo_4k | mock | 14,444.6 |
| mock/wake_storm | mock | 78.3 |

### macOS aarch64

#### macOS aarch64 · 12 nuclee

Timpul de execuție este exprimat în nanosecunde (ns), servind doar ca linie de bază pentru regresie, fără comparație cu concurenții.

| Scenariu | Implementare | Timp median de execuție |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 2,375 |
| mock/tcp_echo_4k | mock | 2,099.9 |
| mock/wake_storm | mock | 4.4 |

#### macOS aarch64 · 12 nuclee

Timpul de execuție este exprimat în nanosecunde (ns), servind doar ca linie de bază pentru regresie, fără comparație cu concurenții.

| Scenariu | Implementare | Timp median de execuție |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 2,413.4 |
| mock/tcp_echo_4k | mock | 2,121.2 |
| mock/wake_storm | mock | 4.5 |

### Windows x86_64

#### Windows x86_64 · 8 nuclee

Timpul de execuție este exprimat în nanosecunde (ns), servind doar ca linie de bază pentru regresie, fără comparație cu concurenții.

| Scenariu | Implementare | Timp median de execuție |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 8,466.8 |
| mock/tcp_echo_4k | mock | 8,221.3 |
| mock/wake_storm | mock | 15.7 |

### Windows aarch64

#### Windows aarch64 · 8 nuclee

Timpul de execuție este exprimat în nanosecunde (ns), servind doar ca linie de bază pentru regresie, fără comparație cu concurenții.

| Scenariu | Implementare | Timp median de execuție |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 19,365.9 |
| mock/tcp_echo_4k | mock | 15,536.2 |
| mock/wake_storm | mock | 79.4 |

Datele brute se găsesc în `bench/bench/data/*.json`.
