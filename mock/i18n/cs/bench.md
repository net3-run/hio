Tři scénáře hio_mock jsou řešeny vlastními deterministickými simulačními implementacemi hio, bez externích konkurentů; slouží jako regresní základna. Tabulka níže uvádí mediální trvání nejrychlejší implementace na 11 hostitelských strojích.

### Linux x86_64

#### Linux x86_64 · 4 jádra

Jednotkou trvání je nanosekunda (ns); slouží pouze jako regresní základna, neprovádí se srovnání s konkurencí.

| Scénář | Implementace | Mediální trvání |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 7,903.4 |
| mock/tcp_echo_4k | mock | 7,025.4 |
| mock/wake_storm | mock | 20.6 |

#### Linux x86_64 · 8 jader

Jednotkou trvání je nanosekunda (ns); slouží pouze jako regresní základna, neprovádí se srovnání s konkurencí.

| Scénář | Implementace | Mediální trvání |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 6,562.8 |
| mock/tcp_echo_4k | mock | 5,955.2 |
| mock/wake_storm | mock | 12.3 |

#### Linux x86_64 · 8 jader

Jednotkou trvání je nanosekunda (ns); slouží pouze jako regresní základna, neprovádí se srovnání s konkurencí.

| Scénář | Implementace | Mediální trvání |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 9,567.9 |
| mock/tcp_echo_4k | mock | 7,589.2 |
| mock/wake_storm | mock | 15 |

#### Linux x86_64 · 4 jádra

Jednotkou trvání je nanosekunda (ns); slouží pouze jako regresní základna, neprovádí se srovnání s konkurencí.

| Scénář | Implementace | Mediální trvání |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 5,800.6 |
| mock/tcp_echo_4k | mock | 5,080.6 |
| mock/wake_storm | mock | 11.6 |

#### Linux x86_64 · 8 jader

Jednotkou trvání je nanosekunda (ns); slouží pouze jako regresní základna, neprovádí se srovnání s konkurencí.

| Scénář | Implementace | Mediální trvání |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 6,627.3 |
| mock/tcp_echo_4k | mock | 6,223.8 |
| mock/wake_storm | mock | 12.2 |

### Linux aarch64

#### Linux aarch64 · 6 jader

Jednotkou trvání je nanosekunda (ns); slouží pouze jako regresní základna, neprovádí se srovnání s konkurencí.

| Scénář | Implementace | Mediální trvání |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 5,720.6 |
| mock/tcp_echo_4k | mock | 4,369.3 |
| mock/wake_storm | mock | 21.1 |

#### Linux aarch64 · 1 jádro

Jednotkou trvání je nanosekunda (ns); slouží pouze jako regresní základna, neprovádí se srovnání s konkurencí.

| Scénář | Implementace | Mediální trvání |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 17,196 |
| mock/tcp_echo_4k | mock | 14,444.6 |
| mock/wake_storm | mock | 78.3 |

### macOS aarch64

#### macOS aarch64 · 12 jader

Jednotkou trvání je nanosekunda (ns); slouží pouze jako regresní základna, neprovádí se srovnání s konkurencí.

| Scénář | Implementace | Mediální trvání |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 2,375 |
| mock/tcp_echo_4k | mock | 2,099.9 |
| mock/wake_storm | mock | 4.4 |

#### macOS aarch64 · 12 jader

Jednotkou trvání je nanosekunda (ns); slouží pouze jako regresní základna, neprovádí se srovnání s konkurencí.

| Scénář | Implementace | Mediální trvání |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 2,413.4 |
| mock/tcp_echo_4k | mock | 2,121.2 |
| mock/wake_storm | mock | 4.5 |

### Windows x86_64

#### Windows x86_64 · 8 jader

Jednotkou trvání je nanosekunda (ns); slouží pouze jako regresní základna, neprovádí se srovnání s konkurencí.

| Scénář | Implementace | Mediální trvání |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 8,466.8 |
| mock/tcp_echo_4k | mock | 8,221.3 |
| mock/wake_storm | mock | 15.7 |

### Windows aarch64

#### Windows aarch64 · 8 jader

Jednotkou trvání je nanosekunda (ns); slouží pouze jako regresní základna, neprovádí se srovnání s konkurencí.

| Scénář | Implementace | Mediální trvání |
| --- | --- | ---: |
| mock/chaos_echo_4k | mock | 19,365.9 |
| mock/tcp_echo_4k | mock | 15,536.2 |
| mock/wake_storm | mock | 79.4 |

Původní data naleznete v `bench/bench/data/*.json`.
