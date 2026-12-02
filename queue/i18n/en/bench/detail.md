### Linux x86_64

#### Linux x86_64 · 4 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 22.1 | crossbeam | 20.8 | 0.9 |
| queue/mpmc_seg_round | hio-mpmc-seg | 43.5 | crossbeam-seg | 51.6 | 1.2 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 5,471,562 | crossbeam-seg | 7,006,028 | 1.3 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 9,061,667 | crossbeam | 5,569,025 | 0.6 |
| queue/one_round | hio-one | 2.1 | crossbeam | 21.4 | 10.3 |
| queue/spsc_round_b1024 | hio-spsc | 4 | rtrb | 6.2 | 1.5 |
| queue/spsc_seg_round | hio-spsc-seg | 4.2 | crossbeam-seg | 51.5 | 12.3 |
| queue/spsc_seg_xthread | hio-spsc-seg | 1,032,246 | crossbeam-seg | 4,487,716 | 4.3 |
| queue/spsc_xthread_b1024 | hio-spsc | 1,100,610 | rtrb | 541,086 | 0.5 |

#### Linux x86_64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 11.6 | crossbeam | 11.3 | 1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 28.9 | crossbeam-seg | 32.5 | 1.1 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 2,809,855 | crossbeam-seg | 2,469,190 | 0.9 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 9,146,637 | crossbeam | 2,514,035 | 0.3 |
| queue/one_round | hio-one | 1.8 | crossbeam | 11.3 | 6.2 |
| queue/spsc_round_b1024 | hio-spsc | 4.2 | rtrb | 4.3 | 1 |
| queue/spsc_seg_round | hio-spsc-seg | 3.7 | crossbeam-seg | 32.6 | 8.9 |
| queue/spsc_seg_xthread | hio-spsc-seg | 1,795,919 | crossbeam-seg | 3,913,346 | 2.2 |
| queue/spsc_xthread_b1024 | hio-spsc | 1,235,568 | crossbeam | 1,003,806 | 0.8 |

#### Linux x86_64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 12.8 | crossbeam | 12.5 | 1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 30 | crossbeam-seg | 35.8 | 1.2 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 5,922,090 | crossbeam-seg | 3,408,939 | 0.6 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 12,706,325 | crossbeam | 7,810,897 | 0.6 |
| queue/one_round | hio-one | 2.9 | crossbeam | 11.9 | 4.1 |
| queue/spsc_round_b1024 | hio-spsc | 4.7 | rtrb | 6.9 | 1.5 |
| queue/spsc_seg_round | hio-spsc-seg | 5.1 | crossbeam-seg | 39.4 | 7.7 |
| queue/spsc_seg_xthread | hio-spsc-seg | 1,139,794 | crossbeam-seg | 2,962,528 | 2.6 |
| queue/spsc_xthread_b1024 | hio-spsc | 8,384,095 | crossbeam | 1,260,789 | 0.2 |

#### Linux x86_64 · 4 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 11.2 | crossbeam | 11 | 1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 27.7 | crossbeam-seg | 33.5 | 1.2 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 2,211,268 | crossbeam-seg | 1,983,639 | 0.9 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 5,283,009 | crossbeam | 644,585 | 0.1 |
| queue/one_round | hio-one | 1.5 | crossbeam | 10.9 | 7.2 |
| queue/spsc_round_b1024 | hio-spsc | 3.5 | rtrb | 3.6 | 1 |
| queue/spsc_seg_round | hio-spsc-seg | 3.2 | crossbeam-seg | 33.4 | 10.4 |
| queue/spsc_seg_xthread | hio-spsc-seg | 1,131,492 | crossbeam-seg | 1,898,479 | 1.7 |
| queue/spsc_xthread_b1024 | hio-spsc | 2,593,328 | rtrb | 208,293 | 0.1 |

#### Linux x86_64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 12 | crossbeam | 11.2 | 0.9 |
| queue/mpmc_seg_round | hio-mpmc-seg | 28.1 | crossbeam-seg | 32.6 | 1.2 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 2,841,693 | crossbeam-seg | 2,806,065 | 1 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 8,026,561 | crossbeam | 3,010,268 | 0.4 |
| queue/one_round | hio-one | 1.7 | crossbeam | 11.2 | 6.6 |
| queue/spsc_round_b1024 | hio-spsc | 3.4 | rtrb | 4.1 | 1.2 |
| queue/spsc_seg_round | hio-spsc-seg | 3.5 | crossbeam-seg | 32.5 | 9.2 |
| queue/spsc_seg_xthread | hio-spsc-seg | 1,156,791 | crossbeam-seg | 3,737,763 | 3.2 |
| queue/spsc_xthread_b1024 | hio-spsc | 2,502,785 | crossbeam | 1,057,924 | 0.4 |

### Linux aarch64

#### Linux aarch64 · 6 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 31.6 | crossbeam | 33.6 | 1.1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 47.6 | crossbeam-seg | 49.5 | 1 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 3,241,769 | crossbeam-seg | 3,501,169 | 1.1 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 4,342,492 | crossbeam | 3,934,250 | 0.9 |
| queue/one_round | hio-one | 18.6 | crossbeam | 30.6 | 1.6 |
| queue/spsc_round_b1024 | hio-spsc | 10.3 | rtrb | 10.6 | 1 |
| queue/spsc_seg_round | hio-spsc-seg | 13 | crossbeam-seg | 47.2 | 3.6 |
| queue/spsc_seg_xthread | hio-spsc-seg | 1,520,604 | crossbeam-seg | 4,961,893 | 3.3 |
| queue/spsc_xthread_b1024 | hio-spsc | 1,171,883 | rtrb | 693,842 | 0.6 |

#### Linux aarch64 · 1 core

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 106.4 | crossbeam | 99.7 | 0.9 |
| queue/mpmc_seg_round | hio-mpmc-seg | 172.1 | crossbeam-seg | 188.7 | 1.1 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 12,263,021 | crossbeam-seg | 13,162,969 | 1.1 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 27,172,604 | crossbeam | 12,555,781 | 0.5 |
| queue/one_round | hio-one | 36.4 | crossbeam | 97.4 | 2.7 |
| queue/spsc_round_b1024 | hio-spsc | 51.9 | rtrb | 60.9 | 1.2 |
| queue/spsc_seg_round | hio-spsc-seg | 61.5 | crossbeam-seg | 189.1 | 3.1 |
| queue/spsc_seg_xthread | hio-spsc-seg | 5,337,969 | crossbeam-seg | 12,320,313 | 2.3 |
| queue/spsc_xthread_b1024 | hio-spsc | 4,800,052 | rtrb | 4,081,719 | 0.9 |

### macOS aarch64

#### macOS aarch64 · 12 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 12.1 | crossbeam | 11.8 | 1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 16.6 | crossbeam-seg | 15.1 | 0.9 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 1,404,750 | crossbeam-seg | 1,469,334 | 1 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 11,486,500 | crossbeam | 4,165,042 | 0.4 |
| queue/one_round | hio-one | 8.3 | crossbeam | 15.3 | 1.8 |
| queue/spsc_round_b1024 | hio-spsc | 4.7 | rtrb | 4.8 | 1 |
| queue/spsc_seg_round | hio-spsc-seg | 4.7 | crossbeam-seg | 15.1 | 3.2 |
| queue/spsc_seg_xthread | hio-spsc-seg | 162,541 | crossbeam-seg | 902,500 | 5.6 |
| queue/spsc_xthread_b1024 | hio-spsc | 210,334 | rtrb | 281,708 | 1.3 |

#### macOS aarch64 · 12 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 12.6 | crossbeam | 12.4 | 1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 17.4 | crossbeam-seg | 15.9 | 0.9 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 1,418,708 | crossbeam-seg | 1,445,250 | 1 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 2,154,083 | crossbeam | 2,813,500 | 1.3 |
| queue/one_round | hio-one | 8.7 | crossbeam | 15.9 | 1.8 |
| queue/spsc_round_b1024 | hio-spsc | 5.3 | rtrb | 5.1 | 1 |
| queue/spsc_seg_round | hio-spsc-seg | 4.9 | crossbeam-seg | 15.6 | 3.2 |
| queue/spsc_seg_xthread | hio-spsc-seg | 179,417 | crossbeam-seg | 886,709 | 4.9 |
| queue/spsc_xthread_b1024 | hio-spsc | 268,958 | crossbeam | 671,375 | 2.5 |

### Windows x86_64

#### Windows x86_64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 16 | crossbeam | 15.9 | 1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 30.7 | crossbeam-seg | 40 | 1.3 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 1,364,800 | crossbeam-seg | 1,728,800 | 1.3 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 1,017,800 | crossbeam | 1,226,700 | 1.2 |
| queue/one_round | hio-one | 1.4 | crossbeam | 16.3 | 11.8 |
| queue/spsc_round_b1024 | hio-spsc | 4 | rtrb | 4 | 1 |
| queue/spsc_seg_round | hio-spsc-seg | 3.7 | crossbeam-seg | 44.4 | 12.1 |
| queue/spsc_seg_xthread | hio-spsc-seg | 355,400 | crossbeam-seg | 1,641,900 | 4.6 |
| queue/spsc_xthread_b1024 | hio-spsc | 991,800 | rtrb | 214,300 | 0.2 |

### Windows aarch64

#### Windows aarch64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 62.4 | crossbeam | 63.5 | 1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 110.4 | crossbeam-seg | 133.2 | 1.2 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 4,286,100 | crossbeam-seg | 5,208,600 | 1.2 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 3,706,500 | crossbeam | 3,080,800 | 0.8 |
| queue/one_round | hio-one | 22.4 | crossbeam | 63.4 | 2.8 |
| queue/spsc_round_b1024 | hio-spsc | 28.9 | rtrb | 34.6 | 1.2 |
| queue/spsc_seg_round | hio-spsc-seg | 35.5 | crossbeam-seg | 132.6 | 3.7 |
| queue/spsc_seg_xthread | hio-spsc-seg | 1,945,600 | crossbeam-seg | 5,009,600 | 2.6 |
| queue/spsc_xthread_b1024 | hio-spsc | 4,589,400 | crossbeam | 3,215,100 | 0.7 |
