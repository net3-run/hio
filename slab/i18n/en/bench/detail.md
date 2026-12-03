### Linux x86_64

#### Linux x86_64 · 4 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 3.8 | slab | 3.1 | 0.8 |
| slab/dense_lookup_hot | hio-dense | 1.4 | slab | 1.5 | 1.1 |
| slab/gen_insert_remove | hio-gen | 4 | slotmap | 3.1 | 0.8 |
| slab/gen_lookup_hot | hio-gen | 1.5 | slotmap | 1.3 | 0.9 |
| slab/insert_remove | hio-slab | 8.7 | slotmap | 3.1 | 0.4 |
| slab/lookup_hot | hio-slab | 2.4 | slotmap | 1.4 | 0.6 |

#### Linux x86_64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 5.4 | slab | 2.8 | 0.5 |
| slab/dense_lookup_hot | hio-dense | 1.2 | slab | 1.2 | 1 |
| slab/gen_insert_remove | hio-gen | 6.9 | slab | 2.7 | 0.4 |
| slab/gen_lookup_hot | hio-gen | 1.6 | slotmap | 1.2 | 0.8 |
| slab/insert_remove | hio-slab | 8.9 | slab | 2.8 | 0.3 |
| slab/lookup_hot | hio-slab | 2.4 | slotmap | 1.2 | 0.5 |

#### Linux x86_64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 4.5 | slab | 3.7 | 0.8 |
| slab/dense_lookup_hot | hio-dense | 1.6 | slab | 1.7 | 1 |
| slab/gen_insert_remove | hio-gen | 4.6 | slab | 3.9 | 0.8 |
| slab/gen_lookup_hot | hio-gen | 1.6 | slab | 1.7 | 1 |
| slab/insert_remove | hio-slab | 10.6 | slab | 3.4 | 0.3 |
| slab/lookup_hot | hio-slab | 3 | slotmap | 1.5 | 0.5 |

#### Linux x86_64 · 4 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 3.4 | slab | 2.5 | 0.7 |
| slab/dense_lookup_hot | hio-dense | 1.1 | slab | 1.1 | 1 |
| slab/gen_insert_remove | hio-gen | 5.9 | slab | 2.5 | 0.4 |
| slab/gen_lookup_hot | hio-gen | 1.4 | slotmap | 1 | 0.8 |
| slab/insert_remove | hio-slab | 8.2 | slab | 2.5 | 0.3 |
| slab/lookup_hot | hio-slab | 2 | slotmap | 1 | 0.5 |

#### Linux x86_64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 3.5 | slab | 2.6 | 0.7 |
| slab/dense_lookup_hot | hio-dense | 1.2 | slab | 1.2 | 1 |
| slab/gen_insert_remove | hio-gen | 3.6 | slab | 2.7 | 0.8 |
| slab/gen_lookup_hot | hio-gen | 1.6 | slotmap | 1.4 | 0.8 |
| slab/insert_remove | hio-slab | 8.9 | slab | 2.8 | 0.3 |
| slab/lookup_hot | hio-slab | 2 | slotmap | 1.2 | 0.6 |

### Linux aarch64

#### Linux aarch64 · 6 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 3.5 | slab | 3.9 | 1.1 |
| slab/dense_lookup_hot | hio-dense | 1.6 | slab | 1.7 | 1 |
| slab/gen_insert_remove | hio-gen | 4 | slotmap | 3.1 | 0.8 |
| slab/gen_lookup_hot | hio-gen | 2.2 | slab | 1.6 | 0.7 |
| slab/insert_remove | hio-slab | 8.6 | slotmap | 3.1 | 0.4 |
| slab/lookup_hot | hio-slab | 2.9 | slotmap | 1.6 | 0.5 |

#### Linux aarch64 · 1 core

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 14 | slab | 15.4 | 1.1 |
| slab/dense_lookup_hot | hio-dense | 10.6 | slab | 10.9 | 1 |
| slab/gen_insert_remove | hio-gen | 17.8 | slotmap | 15.1 | 0.8 |
| slab/gen_lookup_hot | hio-gen | 14.6 | slab | 10.8 | 0.7 |
| slab/insert_remove | hio-slab | 43.2 | slab | 14.9 | 0.3 |
| slab/lookup_hot | hio-slab | 23.8 | slab | 11 | 0.5 |

### macOS aarch64

#### macOS aarch64 · 12 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 4 | slab | 1.5 | 0.4 |
| slab/dense_lookup_hot | hio-dense | 0.6 | slab | 0.6 | 1 |
| slab/gen_insert_remove | hio-gen | 3.9 | slab | 1.5 | 0.4 |
| slab/gen_lookup_hot | hio-gen | 0.8 | slab | 0.6 | 0.7 |
| slab/insert_remove | hio-slab | 6.1 | slab | 1.5 | 0.3 |
| slab/lookup_hot | hio-slab | 1.1 | slab | 0.6 | 0.5 |

#### macOS aarch64 · 12 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 1.7 | slab | 1.7 | 1 |
| slab/dense_lookup_hot | hio-dense | 0.6 | slab | 0.6 | 1 |
| slab/gen_insert_remove | hio-gen | 2.3 | slab | 1.7 | 0.7 |
| slab/gen_lookup_hot | hio-gen | 0.7 | slab | 0.6 | 0.9 |
| slab/insert_remove | hio-slab | 5.8 | slab | 1.7 | 0.3 |
| slab/lookup_hot | hio-slab | 1.1 | slab | 0.6 | 0.6 |

### Windows x86_64

#### Windows x86_64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 2.8 | slab | 2.5 | 0.9 |
| slab/dense_lookup_hot | hio-dense | 1.6 | slab | 1.1 | 0.7 |
| slab/gen_insert_remove | hio-gen | 2.9 | slotmap | 2.4 | 0.8 |
| slab/gen_lookup_hot | hio-gen | 2.1 | slab | 1.1 | 0.5 |
| slab/insert_remove | hio-slab | 7.2 | slab | 2.5 | 0.3 |
| slab/lookup_hot | hio-slab | 1.8 | slotmap | 1.2 | 0.6 |

### Windows aarch64

#### Windows aarch64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest implementation | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 8.7 | slab | 9.3 | 1.1 |
| slab/dense_lookup_hot | hio-dense | 6.4 | slab | 6.4 | 1 |
| slab/gen_insert_remove | hio-gen | 11 | slab | 9.3 | 0.8 |
| slab/gen_lookup_hot | hio-gen | 8.8 | slab | 6.4 | 0.7 |
| slab/insert_remove | hio-slab | 26.7 | slab | 9.2 | 0.3 |
| slab/lookup_hot | hio-slab | 14.3 | slab | 6.4 | 0.4 |
