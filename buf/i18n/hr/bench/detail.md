### Linux x86_64

#### Linux x86_64 · 4 jezgre

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 69.6 | vec | 68.5 | 1 |
| buf/alloc_free_4k | hio-local | 74.6 | vec | 72.7 | 1 |
| buf/alloc_free_64b | hio-local | 10.7 | vec | 10.6 | 1 |
| buf/alloc_free_64k | hio-local | 64 | bytes | 63 | 1 |
| buf/clone_handle | hio-local | 4.9 | bytes | 27.2 | 5.6 |
| buf/fill | hio-local | 41 | vec | 40.8 | 1 |
| buf/pool_1m | hio-pool | 2.5 | - | - | - |
| buf/pool_4k | hio-pool | 37.9 | - | - | - |
| buf/pool_64b | hio-pool | 35.9 | - | - | - |
| buf/pool_64k | hio-pool | 38.7 | - | - | - |
| buf/split_view | hio-local | 4.3 | bytes | 31 | 7.3 |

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
| buf/alloc_free_1m | hio-local | 45 | bytes | 49.2 | 1.1 |
| buf/alloc_free_4k | hio-local | 39.9 | vec | 39.3 | 1 |
| buf/alloc_free_64b | hio-local | 11.9 | vec | 13.3 | 1.1 |
| buf/alloc_free_64k | hio-local | 44 | vec | 43.6 | 1 |
| buf/clone_handle | hio-local | 6.1 | bytes | 24.7 | 4.1 |
| buf/fill | hio-local | 63.4 | vec | 58.4 | 0.9 |
| buf/pool_1m | hio-pool | 5 | - | - | - |
| buf/pool_4k | hio-pool | 38.2 | - | - | - |
| buf/pool_64b | hio-pool | 34.5 | - | - | - |
| buf/pool_64k | hio-pool | 38.2 | - | - | - |
| buf/split_view | hio-local | 5.6 | bytes | 23.6 | 4.2 |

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
| buf/alloc_free_1m | hio-local | 31.8 | vec | 30.7 | 1 |
| buf/alloc_free_4k | hio-local | 39.8 | vec | 37.2 | 0.9 |
| buf/alloc_free_64b | hio-local | 12.3 | vec | 9.1 | 0.7 |
| buf/alloc_free_64k | hio-local | 33.6 | vec | 32.1 | 1 |
| buf/clone_handle | hio-local | 5.5 | bytes | 20.9 | 3.8 |
| buf/fill | hio-local | 45.5 | vec | 47.1 | 1 |
| buf/pool_1m | hio-pool | 2.8 | - | - | - |
| buf/pool_4k | hio-pool | 36.2 | - | - | - |
| buf/pool_64b | hio-pool | 33.2 | - | - | - |
| buf/pool_64k | hio-pool | 37.7 | - | - | - |
| buf/split_view | hio-local | 5.6 | bytes | 23.1 | 4.2 |

### Linux aarch64

#### Linux aarch64 · 6 jezgri

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 60.7 | bytes | 61.1 | 1 |
| buf/alloc_free_4k | hio-local | 67 | vec | 71 | 1.1 |
| buf/alloc_free_64b | hio-local | 22.2 | bytes | 23.4 | 1.1 |
| buf/alloc_free_64k | hio-local | 83.9 | vec | 78.7 | 0.9 |
| buf/clone_handle | hio-local | 5 | bytes | 20.7 | 4.2 |
| buf/fill | hio-local | 109.7 | bytes | 105.9 | 1 |
| buf/pool_1m | hio-pool | 3.3 | - | - | - |
| buf/pool_4k | hio-pool | 40.5 | - | - | - |
| buf/pool_64b | hio-pool | 41 | - | - | - |
| buf/pool_64k | hio-pool | 40.5 | - | - | - |
| buf/split_view | hio-local | 5.3 | bytes | 22.1 | 4.2 |

#### Linux aarch64 · 1 jezgra

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 384.7 | vec | 389.4 | 1 |
| buf/alloc_free_4k | hio-local | 497.3 | vec | 491.2 | 1 |
| buf/alloc_free_64b | hio-local | 98.4 | vec | 96.2 | 1 |
| buf/alloc_free_64k | hio-local | 402.9 | vec | 408.3 | 1 |
| buf/clone_handle | hio-local | 20.7 | bytes | 81.7 | 3.9 |
| buf/fill | hio-local | 325.3 | vec | 315.2 | 1 |
| buf/pool_1m | hio-pool | 24.1 | - | - | - |
| buf/pool_4k | hio-pool | 144.4 | - | - | - |
| buf/pool_64b | hio-pool | 143.9 | - | - | - |
| buf/pool_64k | hio-pool | 152 | - | - | - |
| buf/split_view | hio-local | 17.3 | bytes | 90 | 5.2 |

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
| buf/alloc_free_1m | hio-aligned | 75.4 | vec | 79.5 | 1.1 |
| buf/alloc_free_4k | hio-local | 15.8 | vec | 15.6 | 1 |
| buf/alloc_free_64b | hio-local | 10.5 | vec | 10.2 | 1 |
| buf/alloc_free_64k | hio-local | 99.6 | vec | 99.8 | 1 |
| buf/clone_handle | hio-local | 3.8 | bytes | 4 | 1 |
| buf/fill | hio-local | 39.5 | vec | 38.8 | 1 |
| buf/pool_1m | hio-pool | 1.8 | - | - | - |
| buf/pool_4k | hio-pool | 10.2 | - | - | - |
| buf/pool_64b | hio-pool | 10.2 | - | - | - |
| buf/pool_64k | hio-pool | 10.4 | - | - | - |
| buf/split_view | hio-local | 3.8 | bytes | 4.9 | 1.3 |

### Windows x86_64

#### Windows x86_64 · 8 jezgri

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-aligned | 9,205.1 | vec | 8,936.5 | 1 |
| buf/alloc_free_4k | hio-local | 49.1 | vec | 50.5 | 1 |
| buf/alloc_free_64b | hio-aligned | 50.5 | bytes | 57.9 | 1.1 |
| buf/alloc_free_64k | hio-aligned | 197.7 | vec | 200.1 | 1 |
| buf/clone_handle | hio-local | 3.8 | bytes | 20.8 | 5.4 |
| buf/fill | hio-local | 67.3 | bytes | 45 | 0.7 |
| buf/pool_1m | hio-pool | 3.1 | - | - | - |
| buf/pool_4k | hio-pool | 29.9 | - | - | - |
| buf/pool_64b | hio-pool | 35.3 | - | - | - |
| buf/pool_64k | hio-pool | 31.8 | - | - | - |
| buf/split_view | hio-local | 3.5 | bytes | 22.1 | 6.3 |

### Windows aarch64

#### Windows aarch64 · 8 jezgri

Jedinica vremena izvođenja: nanosekunda (ns); omjer ubrzanja = medijalno vrijeme izvođenja konkurentskog proizvoda / medijalno vrijeme izvođenja hio.

| Scenarij | Najbrža implementacija hio | Medijalno vrijeme izvođenja hio | Najbolji konkurentski proizvod | Medijalno vrijeme izvođenja konkurentskog proizvoda | Omjer ubrzanja |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 1,160.4 | bytes | 1,153 | 1 |
| buf/alloc_free_4k | hio-local | 640 | vec | 636.8 | 1 |
| buf/alloc_free_64b | hio-local | 445.3 | vec | 445.8 | 1 |
| buf/alloc_free_64k | hio-aligned | 2,839.5 | bytes | 2,834.3 | 1 |
| buf/clone_handle | hio-local | 12.8 | bytes | 49.6 | 3.9 |
| buf/fill | hio-local | 203.6 | vec | 199.5 | 1 |
| buf/pool_1m | hio-pool | 15.1 | - | - | - |
| buf/pool_4k | hio-pool | 93.3 | - | - | - |
| buf/pool_64b | hio-pool | 92.6 | - | - | - |
| buf/pool_64k | hio-pool | 94.1 | - | - | - |
| buf/split_view | hio-local | 11 | bytes | 56.2 | 5.1 |
