hio_buf cobreix 7 escenaris comparables, amb una ràtio mitjana geomètrica d'acceleració de ×1,4.

![Ràtio mitjana geomètrica d'acceleració de hio_buf respecte a cada competidor](https://x-0.kdns.fr/yHlJoxjz-rmAnUWDi4iAfqUo7dfdpqg_fV5YoWABoKg)

| Competidor | Nombre d'escenaris | Ràtio mitjana geomètrica d'acceleració |
| --- | ---: | ---: |
| bytes | 7 | 1.4 |
| vec | 5 | 1 |

> Un valor superior a 1 indica que hio és més ràpid. Detalls a continuació.

### Linux x86_64

#### Linux x86_64 · 4 nuclis

Unitat de temps d'execució: nanosegons (ns); ràtio d'acceleració = temps d'execució mediana del competidor / temps d'execució mediana de hio.

| Escenari | Implementació més ràpida de hio | Temps d'execució mediana de hio | Millor competidor | Temps d'execució mediana del competidor | Ràtio d'acceleració |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 63 | bytes | 62.3 | 1 |
| buf/alloc_free_4k | hio-local | 75.6 | bytes | 72.2 | 1 |
| buf/alloc_free_64b | hio-local | 9.4 | vec | 10.3 | 1.1 |
| buf/alloc_free_64k | hio-local | 63 | bytes | 62.4 | 1 |
| buf/clone_handle | hio-local | 5.1 | bytes | 28.5 | 5.5 |
| buf/fill | hio-local | 44.9 | vec | 41.6 | 0.9 |
| buf/pool_1m | hio-pool | 2.9 | - | - | - |
| buf/pool_4k | hio-pool | 35.6 | - | - | - |
| buf/pool_64b | hio-pool | 35.8 | - | - | - |
| buf/pool_64k | hio-pool | 36.1 | - | - | - |
| buf/split_view | hio-local | 4.2 | bytes | 30.6 | 7.2 |

#### Linux x86_64 · 8 nuclis

Unitat de temps d'execució: nanosegons (ns); ràtio d'acceleració = temps d'execució mediana del competidor / temps d'execució mediana de hio.

| Escenari | Implementació més ràpida de hio | Temps d'execució mediana de hio | Millor competidor | Temps d'execució mediana del competidor | Ràtio d'acceleració |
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

#### Linux x86_64 · 8 nuclis

Unitat de temps d'execució: nanosegons (ns); ràtio d'acceleració = temps d'execució mediana del competidor / temps d'execució mediana de hio.

| Escenari | Implementació més ràpida de hio | Temps d'execució mediana de hio | Millor competidor | Temps d'execució mediana del competidor | Ràtio d'acceleració |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 67.9 | bytes | 68.4 | 1 |
| buf/alloc_free_4k | hio-local | 54.3 | bytes | 60.2 | 1.1 |
| buf/alloc_free_64b | hio-local | 13.3 | vec | 12.3 | 0.9 |
| buf/alloc_free_64k | hio-local | 69.6 | vec | 69.8 | 1 |
| buf/clone_handle | hio-local | 6.1 | bytes | 22.6 | 3.7 |
| buf/fill | hio-local | 71.7 | vec | 61.8 | 0.9 |
| buf/pool_1m | hio-pool | 3.5 | - | - | - |
| buf/pool_4k | hio-pool | 41.6 | - | - | - |
| buf/pool_64b | hio-pool | 39.9 | - | - | - |
| buf/pool_64k | hio-pool | 42.5 | - | - | - |
| buf/split_view | hio-local | 5.7 | bytes | 23.1 | 4 |

#### Linux x86_64 · 4 nuclis

Unitat de temps d'execució: nanosegons (ns); ràtio d'acceleració = temps d'execució mediana del competidor / temps d'execució mediana de hio.

| Escenari | Implementació més ràpida de hio | Temps d'execució mediana de hio | Millor competidor | Temps d'execució mediana del competidor | Ràtio d'acceleració |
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

#### Linux x86_64 · 8 nuclis

Unitat de temps d'execució: nanosegons (ns); ràtio d'acceleració = temps d'execució mediana del competidor / temps d'execució mediana de hio.

| Escenari | Implementació més ràpida de hio | Temps d'execució mediana de hio | Millor competidor | Temps d'execució mediana del competidor | Ràtio d'acceleració |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 30.2 | vec | 31 | 1 |
| buf/alloc_free_4k | hio-local | 38.7 | bytes | 41.9 | 1.1 |
| buf/alloc_free_64b | hio-local | 8.9 | vec | 9.3 | 1 |
| buf/alloc_free_64k | hio-local | 44.4 | vec | 45.2 | 1 |
| buf/clone_handle | hio-local | 5.6 | bytes | 20.8 | 3.7 |
| buf/fill | hio-local | 50.7 | bytes | 47.9 | 0.9 |
| buf/pool_1m | hio-pool | 2.4 | - | - | - |
| buf/pool_4k | hio-pool | 34.9 | - | - | - |
| buf/pool_64b | hio-pool | 33.6 | - | - | - |
| buf/pool_64k | hio-pool | 36 | - | - | - |
| buf/split_view | hio-local | 5.3 | bytes | 22.9 | 4.3 |

### Linux aarch64

#### Linux aarch64 · 6 nuclis

Unitat de temps d'execució: nanosegons (ns); ràtio d'acceleració = temps d'execució mediana del competidor / temps d'execució mediana de hio.

| Escenari | Implementació més ràpida de hio | Temps d'execució mediana de hio | Millor competidor | Temps d'execució mediana del competidor | Ràtio d'acceleració |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 58.8 | vec | 55.2 | 0.9 |
| buf/alloc_free_4k | hio-local | 73.7 | bytes | 69.5 | 0.9 |
| buf/alloc_free_64b | hio-local | 20.1 | vec | 19.4 | 1 |
| buf/alloc_free_64k | hio-local | 79.6 | vec | 79.7 | 1 |
| buf/clone_handle | hio-local | 5.1 | bytes | 19.7 | 3.9 |
| buf/fill | hio-local | 102.7 | bytes | 102.2 | 1 |
| buf/pool_1m | hio-pool | 3.8 | - | - | - |
| buf/pool_4k | hio-pool | 39.3 | - | - | - |
| buf/pool_64b | hio-pool | 41.4 | - | - | - |
| buf/pool_64k | hio-pool | 41.8 | - | - | - |
| buf/split_view | hio-local | 4.5 | bytes | 34.6 | 7.7 |

#### Linux aarch64 · 1 nucli

Unitat de temps d'execució: nanosegons (ns); ràtio d'acceleració = temps d'execució mediana del competidor / temps d'execució mediana de hio.

| Escenari | Implementació més ràpida de hio | Temps d'execució mediana de hio | Millor competidor | Temps d'execució mediana del competidor | Ràtio d'acceleració |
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

#### macOS aarch64 · 12 nuclis

Unitat de temps d'execució: nanosegons (ns); ràtio d'acceleració = temps d'execució mediana del competidor / temps d'execució mediana de hio.

| Escenari | Implementació més ràpida de hio | Temps d'execució mediana de hio | Millor competidor | Temps d'execució mediana del competidor | Ràtio d'acceleració |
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

#### macOS aarch64 · 12 nuclis

Unitat de temps d'execució: nanosegons (ns); ràtio d'acceleració = temps d'execució mediana del competidor / temps d'execució mediana de hio.

| Escenari | Implementació més ràpida de hio | Temps d'execució mediana de hio | Millor competidor | Temps d'execució mediana del competidor | Ràtio d'acceleració |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-local | 74.2 | vec | 69.5 | 0.9 |
| buf/alloc_free_4k | hio-local | 17.6 | vec | 15.3 | 0.9 |
| buf/alloc_free_64b | hio-local | 16.6 | bytes | 17.6 | 1.1 |
| buf/alloc_free_64k | hio-local | 97.8 | bytes | 98.4 | 1 |
| buf/clone_handle | hio-local | 4 | bytes | 4 | 1 |
| buf/fill | hio-local | 40.3 | bytes | 39.6 | 1 |
| buf/pool_1m | hio-pool | 1.8 | - | - | - |
| buf/pool_4k | hio-pool | 10.7 | - | - | - |
| buf/pool_64b | hio-pool | 10.8 | - | - | - |
| buf/pool_64k | hio-pool | 11 | - | - | - |
| buf/split_view | hio-local | 4.1 | bytes | 6.3 | 1.6 |

### Windows x86_64

#### Windows x86_64 · 8 nuclis

Unitat de temps d'execució: nanosegons (ns); ràtio d'acceleració = temps d'execució mediana del competidor / temps d'execució mediana de hio.

| Escenari | Implementació més ràpida de hio | Temps d'execució mediana de hio | Millor competidor | Temps d'execució mediana del competidor | Ràtio d'acceleració |
| --- | --- | ---: | --- | ---: | ---: |
| buf/alloc_free_1m | hio-aligned | 11,105.5 | bytes | 11,138.5 | 1 |
| buf/alloc_free_4k | hio-aligned | 50.7 | vec | 51.1 | 1 |
| buf/alloc_free_64b | hio-aligned | 48.7 | bytes | 58.4 | 1.2 |
| buf/alloc_free_64k | hio-aligned | 233.2 | vec | 232.2 | 1 |
| buf/clone_handle | hio-local | 3.8 | bytes | 21.7 | 5.8 |
| buf/fill | hio-local | 74.5 | bytes | 46.2 | 0.6 |
| buf/pool_1m | hio-pool | 2.5 | - | - | - |
| buf/pool_4k | hio-pool | 31.6 | - | - | - |
| buf/pool_64b | hio-pool | 30 | - | - | - |
| buf/pool_64k | hio-pool | 32.4 | - | - | - |
| buf/split_view | hio-local | 3.1 | bytes | 23.5 | 7.5 |

### Windows aarch64

#### Windows aarch64 · 8 nuclis

Unitat de temps d'execució: nanosegons (ns); ràtio d'acceleració = temps d'execució mediana del competidor / temps d'execució mediana de hio.

| Escenari | Implementació més ràpida de hio | Temps d'execució mediana de hio | Millor competidor | Temps d'execució mediana del competidor | Ràtio d'acceleració |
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
