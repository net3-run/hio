hio_slab covers 6 comparable scenarios with a geometric mean speedup of ×0.6.

![hio_slab geometric mean speedup vs. each competitor](https://x-0.kdns.fr/pOijldevIMlPlnKKUTVcfx90ncLT3R068hnmqR6WjcU)

| Competitor | Scenarios | Geometric Mean Speedup |
| --- | ---: | ---: |
| slab | 6 | 0.6 |
| slotmap | 4 | 0.5 |

> A value greater than 1 means hio is faster. Details are as follows.

### Linux x86_64

#### Linux x86_64 · 4 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio Fastest Implementation | hio Median Time | Best Competitor | Competitor Median Time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 3.1 | slab | 3.2 | 1 |
| slab/dense_lookup_hot | hio-dense | 1.4 | slab | 1.6 | 1.1 |
| slab/gen_insert_remove | hio-gen | 4.5 | slotmap | 3.1 | 0.7 |
| slab/gen_lookup_hot | hio-gen | 1.7 | slotmap | 1.4 | 0.8 |
| slab/insert_remove | hio-slab | 13.1 | slab | 3.5 | 0.3 |
| slab/lookup_hot | hio-slab | 2.8 | slotmap | 1.4 | 0.5 |

#### Linux x86_64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio Fastest Implementation | hio Median Time | Best Competitor | Competitor Median Time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 5.4 | slab | 2.8 | 0.5 |
| slab/dense_lookup_hot | hio-dense | 1.2 | slab | 1.2 | 1 |
| slab/gen_insert_remove | hio-gen | 6.9 | slab | 2.7 | 0.4 |
| slab/gen_lookup_hot | hio-gen | 1.6 | slotmap | 1.2 | 0.8 |
| slab/insert_remove | hio-slab | 8.9 | slab | 2.8 | 0.3 |
| slab/lookup_hot | hio-slab | 2.4 | slotmap | 1.2 | 0.5 |

#### Linux x86_64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio Fastest Implementation | hio Median Time | Best Competitor | Competitor Median Time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 3.9 | slab | 3.8 | 1 |
| slab/dense_lookup_hot | hio-dense | 1.5 | slab | 1.7 | 1.1 |
| slab/gen_insert_remove | hio-gen | 5.2 | slab | 3.4 | 0.7 |
| slab/gen_lookup_hot | hio-gen | 1.9 | slotmap | 1.7 | 0.9 |
| slab/insert_remove | hio-slab | 12.4 | slab | 3.6 | 0.3 |
| slab/lookup_hot | hio-slab | 3 | slab | 1.6 | 0.5 |

#### Linux x86_64 · 4 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio Fastest Implementation | hio Median Time | Best Competitor | Competitor Median Time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 3.4 | slab | 2.5 | 0.7 |
| slab/dense_lookup_hot | hio-dense | 1.1 | slab | 1.1 | 1 |
| slab/gen_insert_remove | hio-gen | 5.9 | slab | 2.5 | 0.4 |
| slab/gen_lookup_hot | hio-gen | 1.4 | slotmap | 1 | 0.8 |
| slab/insert_remove | hio-slab | 8.2 | slab | 2.5 | 0.3 |
| slab/lookup_hot | hio-slab | 2 | slotmap | 1 | 0.5 |

#### Linux x86_64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio Fastest Implementation | hio Median Time | Best Competitor | Competitor Median Time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 5.4 | slab | 2.8 | 0.5 |
| slab/dense_lookup_hot | hio-dense | 1.2 | slab | 1.2 | 1 |
| slab/gen_insert_remove | hio-gen | 6.7 | slab | 2.8 | 0.4 |
| slab/gen_lookup_hot | hio-gen | 1.5 | slotmap | 1.1 | 0.7 |
| slab/insert_remove | hio-slab | 8.8 | slab | 2.8 | 0.3 |
| slab/lookup_hot | hio-slab | 2.3 | slotmap | 1.1 | 0.5 |

### Linux aarch64

#### Linux aarch64 · 6 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio Fastest Implementation | hio Median Time | Best Competitor | Competitor Median Time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 3.1 | slab | 3.8 | 1.2 |
| slab/dense_lookup_hot | hio-dense | 1.6 | slab | 1.4 | 0.9 |
| slab/gen_insert_remove | hio-gen | 4.8 | slotmap | 3.1 | 0.7 |
| slab/gen_lookup_hot | hio-gen | 1.9 | slab | 1.4 | 0.7 |
| slab/insert_remove | hio-slab | 10.7 | slotmap | 3 | 0.3 |
| slab/lookup_hot | hio-slab | 2.9 | slab | 1.5 | 0.5 |

#### Linux aarch64 · 1 core

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio Fastest Implementation | hio Median Time | Best Competitor | Competitor Median Time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 15.8 | slab | 14.8 | 0.9 |
| slab/dense_lookup_hot | hio-dense | 10.5 | slab | 10.4 | 1 |
| slab/gen_insert_remove | hio-gen | 25.9 | slab | 14.8 | 0.6 |
| slab/gen_lookup_hot | hio-gen | 15.2 | slab | 10.5 | 0.7 |
| slab/insert_remove | hio-slab | 55.4 | slab | 14.8 | 0.3 |
| slab/lookup_hot | hio-slab | 25.8 | slab | 10.5 | 0.4 |

### macOS aarch64

#### macOS aarch64 · 12 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio Fastest Implementation | hio Median Time | Best Competitor | Competitor Median Time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 4 | slab | 1.5 | 0.4 |
| slab/dense_lookup_hot | hio-dense | 0.6 | slab | 0.6 | 1 |
| slab/gen_insert_remove | hio-gen | 3.9 | slab | 1.5 | 0.4 |
| slab/gen_lookup_hot | hio-gen | 0.8 | slab | 0.6 | 0.7 |
| slab/insert_remove | hio-slab | 6.1 | slab | 1.5 | 0.3 |
| slab/lookup_hot | hio-slab | 1.1 | slab | 0.6 | 0.5 |

#### macOS aarch64 · 12 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio Fastest Implementation | hio Median Time | Best Competitor | Competitor Median Time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 1.7 | slab | 1.7 | 1 |
| slab/dense_lookup_hot | hio-dense | 0.6 | slab | 0.6 | 1 |
| slab/gen_insert_remove | hio-gen | 2.5 | slab | 1.7 | 0.7 |
| slab/gen_lookup_hot | hio-gen | 1 | slab | 0.6 | 0.6 |
| slab/insert_remove | hio-slab | 6.2 | slab | 1.7 | 0.3 |
| slab/lookup_hot | hio-slab | 1.2 | slab | 0.6 | 0.5 |

### Windows x86_64

#### Windows x86_64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio Fastest Implementation | hio Median Time | Best Competitor | Competitor Median Time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 2.4 | slab | 2.5 | 1 |
| slab/dense_lookup_hot | hio-dense | 1.5 | slab | 1.8 | 1.2 |
| slab/gen_insert_remove | hio-gen | 3.9 | slotmap | 2.3 | 0.6 |
| slab/gen_lookup_hot | hio-gen | 1.3 | slotmap | 1.8 | 1.3 |
| slab/insert_remove | hio-slab | 9.7 | slab | 2.5 | 0.3 |
| slab/lookup_hot | hio-slab | 2.6 | slab | 1.7 | 0.7 |

### Windows aarch64

#### Windows aarch64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio Fastest Implementation | hio Median Time | Best Competitor | Competitor Median Time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| slab/dense_insert_remove | hio-dense | 9.8 | slab | 9.2 | 0.9 |
| slab/dense_lookup_hot | hio-dense | 6.4 | slab | 6.3 | 1 |
| slab/gen_insert_remove | hio-gen | 16.1 | slab | 9.2 | 0.6 |
| slab/gen_lookup_hot | hio-gen | 9.3 | slab | 6.4 | 0.7 |
| slab/insert_remove | hio-slab | 35.8 | slab | 9.2 | 0.3 |
| slab/lookup_hot | hio-slab | 14.6 | slab | 6.4 | 0.4 |
