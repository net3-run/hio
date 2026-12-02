### Linux x86_64

#### Linux x86_64 · 4 jezgre

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 65.6 | bytes | 61.4 | 0.9 |
| buf/alloc_free_4k | hio-local | 76.4 | bytes | 72.8 | 1 |
| buf/alloc_free_64b | hio-local | 10.3 | vec | 10.1 | 1 |
| buf/alloc_free_64k | hio-local | 64.2 | bytes | 58.8 | 0.9 |
| buf/clone_handle | hio-local | 4.7 | bytes | 26.6 | 5.6 |
| buf/fill | hio-local | 43.8 | vec | 37.4 | 0.9 |
| buf/pool_1m | hio-pool | 2.4 | - | - | - |
| buf/pool_4k | hio-pool | 37 | - | - | - |
| buf/pool_64b | hio-pool | 36.1 | - | - | - |
| buf/pool_64k | hio-pool | 37.8 | - | - | - |
| buf/split_view | hio-local | 4.2 | bytes | 33.1 | 8 |

#### Linux x86_64 · 8 jezgri

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 31.6 | vec | 36.3 | 1.1 |
| buf/alloc_free_4k | hio-local | 39.1 | vec | 40.4 | 1 |
| buf/alloc_free_64b | hio-local | 9 | vec | 9.1 | 1 |
| buf/alloc_free_64k | hio-local | 32.2 | vec | 36.9 | 1.1 |
| buf/clone_handle | hio-local | 5.4 | bytes | 23.7 | 4.4 |
| buf/fill | hio-local | 50.7 | bytes | 46.6 | 0.9 |
| buf/pool_1m | hio-pool | 2.4 | - | - | - |
| buf/pool_4k | hio-pool | 32.8 | - | - | - |
| buf/pool_64b | hio-pool | 31.6 | - | - | - |
| buf/pool_64k | hio-pool | 33.2 | - | - | - |
| buf/split_view | hio-local | 5.3 | bytes | 23.1 | 4.4 |

#### Linux x86_64 · 8 jezgri

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 48.1 | vec | 45.5 | 0.9 |
| buf/alloc_free_4k | hio-local | 72.5 | vec | 59.7 | 0.8 |
| buf/alloc_free_64b | hio-local | 15.8 | vec | 14.8 | 0.9 |
| buf/alloc_free_64k | hio-local | 64.8 | vec | 58 | 0.9 |
| buf/clone_handle | hio-local | 5.8 | bytes | 28.3 | 4.9 |
| buf/fill | hio-local | 58.9 | vec | 56.8 | 1 |
| buf/pool_1m | hio-pool | 4.5 | - | - | - |
| buf/pool_4k | hio-pool | 41 | - | - | - |
| buf/pool_64b | hio-pool | 35 | - | - | - |
| buf/pool_64k | hio-pool | 38.8 | - | - | - |
| buf/split_view | hio-local | 5.7 | bytes | 24.2 | 4.2 |

#### Linux x86_64 · 4 jezgre

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 5,345.2 | bytes | 5,049.7 | 0.9 |
| buf/alloc_free_4k | hio-local | 48.4 | vec | 48.7 | 1 |
| buf/alloc_free_64b | hio-local | 43.4 | vec | 43.3 | 1 |
| buf/alloc_free_64k | hio-aligned | 5,956.6 | vec | 5,871.4 | 1 |
| buf/clone_handle | hio-local | 5.1 | bytes | 19.9 | 3.9 |
| buf/fill | hio-local | 60.8 | vec | 64.5 | 1.1 |
| buf/pool_1m | hio-pool | 2.7 | - | - | - |
| buf/pool_4k | hio-pool | 30.6 | - | - | - |
| buf/pool_64b | hio-pool | 30.1 | - | - | - |
| buf/pool_64k | hio-pool | 32 | - | - | - |
| buf/split_view | hio-local | 5 | bytes | 22 | 4.4 |

#### Linux x86_64 · 8 jezgri

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 29 | vec | 29.4 | 1 |
| buf/alloc_free_4k | hio-local | 37.4 | vec | 37.7 | 1 |
| buf/alloc_free_64b | hio-local | 8.4 | vec | 10.5 | 1.3 |
| buf/alloc_free_64k | hio-local | 30.6 | vec | 31.1 | 1 |
| buf/clone_handle | hio-local | 5.5 | bytes | 23.6 | 4.3 |
| buf/fill | hio-local | 46.8 | vec | 43.2 | 0.9 |
| buf/pool_1m | hio-pool | 2.2 | - | - | - |
| buf/pool_4k | hio-pool | 33.5 | - | - | - |
| buf/pool_64b | hio-pool | 30.9 | - | - | - |
| buf/pool_64k | hio-pool | 33.7 | - | - | - |
| buf/split_view | hio-local | 5.3 | bytes | 23.1 | 4.4 |

### Linux aarch64

#### Linux aarch64 · 6 jezgri

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 61.4 | vec | 57.2 | 0.9 |
| buf/alloc_free_4k | hio-local | 76.5 | vec | 75 | 1 |
| buf/alloc_free_64b | hio-local | 21.6 | vec | 19.1 | 0.9 |
| buf/alloc_free_64k | hio-local | 82.6 | vec | 79.3 | 1 |
| buf/clone_handle | hio-local | 4.8 | bytes | 23 | 4.8 |
| buf/fill | hio-local | 102.5 | bytes | 106.1 | 1 |
| buf/pool_1m | hio-pool | 3.8 | - | - | - |
| buf/pool_4k | hio-pool | 42.7 | - | - | - |
| buf/pool_64b | hio-pool | 39.7 | - | - | - |
| buf/pool_64k | hio-pool | 43.6 | - | - | - |
| buf/split_view | hio-local | 5.1 | bytes | 23.3 | 4.6 |

#### Linux aarch64 · 1 jezgra

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 160,368.4 | vec | 159,266.2 | 1 |
| buf/alloc_free_4k | hio-local | 394.2 | vec | 387.6 | 1 |
| buf/alloc_free_64b | hio-local | 274.7 | vec | 273.5 | 1 |
| buf/alloc_free_64k | hio-local | 34,586.4 | bytes | 34,892.3 | 1 |
| buf/clone_handle | hio-local | 20.5 | bytes | 81.3 | 4 |
| buf/fill | hio-local | 323.9 | vec | 311.4 | 1 |
| buf/pool_1m | hio-pool | 23.3 | - | - | - |
| buf/pool_4k | hio-pool | 140.4 | - | - | - |
| buf/pool_64b | hio-pool | 136 | - | - | - |
| buf/pool_64k | hio-pool | 139 | - | - | - |
| buf/split_view | hio-local | 16.7 | bytes | 89.6 | 5.4 |

### macOS aarch64

#### macOS aarch64 · 12 jezgri

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 97.1 | vec | 95.1 | 1 |
| buf/alloc_free_4k | hio-local | 15 | vec | 14.8 | 1 |
| buf/alloc_free_64b | hio-local | 10.1 | vec | 9.7 | 1 |
| buf/alloc_free_64k | hio-aligned | 94.3 | vec | 94.1 | 1 |
| buf/clone_handle | hio-local | 3.8 | bytes | 3.9 | 1 |
| buf/fill | hio-local | 37 | bytes | 36.4 | 1 |
| buf/pool_1m | hio-pool | 1.7 | - | - | - |
| buf/pool_4k | hio-pool | 10 | - | - | - |
| buf/pool_64b | hio-pool | 10 | - | - | - |
| buf/pool_64k | hio-pool | 10 | - | - | - |
| buf/split_view | hio-local | 3.8 | bytes | 4.7 | 1.2 |

#### macOS aarch64 · 12 jezgri

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 73.8 | bytes | 71.1 | 1 |
| buf/alloc_free_4k | hio-local | 16 | vec | 15.3 | 1 |
| buf/alloc_free_64b | hio-local | 10.6 | vec | 10.3 | 1 |
| buf/alloc_free_64k | hio-aligned | 97.8 | vec | 100.3 | 1 |
| buf/clone_handle | hio-local | 3.8 | bytes | 4 | 1 |
| buf/fill | hio-local | 39.8 | bytes | 38.9 | 1 |
| buf/pool_1m | hio-pool | 1.8 | - | - | - |
| buf/pool_4k | hio-pool | 10.9 | - | - | - |
| buf/pool_64b | hio-pool | 10.5 | - | - | - |
| buf/pool_64k | hio-pool | 11.1 | - | - | - |
| buf/split_view | hio-local | 3.7 | bytes | 5.5 | 1.5 |

### Windows x86_64

#### Windows x86_64 · 8 jezgri

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 9,037.8 | bytes | 9,059.9 | 1 |
| buf/alloc_free_4k | hio-local | 50.1 | vec | 48.4 | 1 |
| buf/alloc_free_64b | hio-aligned | 52.8 | bytes | 53.5 | 1 |
| buf/alloc_free_64k | hio-local | 203.3 | bytes | 204.3 | 1 |
| buf/clone_handle | hio-local | 3.7 | bytes | 21.7 | 5.9 |
| buf/fill | hio-local | 74.2 | bytes | 51 | 0.7 |
| buf/pool_1m | hio-pool | 2.7 | - | - | - |
| buf/pool_4k | hio-pool | 29.9 | - | - | - |
| buf/pool_64b | hio-pool | 30.2 | - | - | - |
| buf/pool_64k | hio-pool | 30.1 | - | - | - |
| buf/split_view | hio-local | 3.1 | bytes | 21.4 | 7 |

### Windows aarch64

#### Windows aarch64 · 8 jezgri

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 1,152.6 | vec | 1,141.1 | 1 |
| buf/alloc_free_4k | hio-local | 624.5 | vec | 619.1 | 1 |
| buf/alloc_free_64b | hio-local | 439.7 | vec | 435 | 1 |
| buf/alloc_free_64k | hio-local | 2,947.9 | vec | 2,945.9 | 1 |
| buf/clone_handle | hio-local | 12.7 | bytes | 49.7 | 3.9 |
| buf/fill | hio-local | 203.9 | vec | 198.3 | 1 |
| buf/pool_1m | hio-pool | 15 | - | - | - |
| buf/pool_4k | hio-pool | 87.3 | - | - | - |
| buf/pool_64b | hio-pool | 85.8 | - | - | - |
| buf/pool_64k | hio-pool | 88.3 | - | - | - |
| buf/split_view | hio-local | 11 | bytes | 55.9 | 5.1 |
