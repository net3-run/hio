### Linux x86_64

#### Linux x86_64 · 4 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 20 | crossbeam | 20.7 | 1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 39.2 | crossbeam-seg | 54.2 | 1.4 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 6,972,444 | crossbeam-seg | 5,348,520 | 0.8 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 5,715,826 | crossbeam | 6,818,759 | 1.2 |
| queue/one_round | hio-one | 1.9 | crossbeam | 21 | 11 |
| queue/spsc_round_b1024 | hio-spsc | 3.6 | rtrb | 5.8 | 1.6 |
| queue/spsc_seg_round | hio-spsc-seg | 3.8 | crossbeam-seg | 54.3 | 14.4 |
| queue/spsc_seg_xthread | hio-spsc-seg | 1,100,132 | crossbeam-seg | 5,100,544 | 4.6 |
| queue/spsc_xthread_b1024 | hio-spsc | 1,167,294 | rtrb | 661,659 | 0.6 |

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
| queue/mpmc_round_b1024 | hio-mpmc | 11.3 | crossbeam | 12.2 | 1.1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 29.5 | crossbeam-seg | 37.4 | 1.3 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 6,049,286 | crossbeam-seg | 3,030,712 | 0.5 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 7,441,791 | crossbeam | 13,041,740 | 1.8 |
| queue/one_round | hio-one | 2.7 | crossbeam | 12.9 | 4.8 |
| queue/spsc_round_b1024 | hio-spsc | 5.3 | rtrb | 5.9 | 1.1 |
| queue/spsc_seg_round | hio-spsc-seg | 4.7 | crossbeam-seg | 36 | 7.7 |
| queue/spsc_seg_xthread | hio-spsc-seg | 3,054,259 | crossbeam-seg | 6,893,024 | 2.3 |
| queue/spsc_xthread_b1024 | hio-spsc | 769,974 | crossbeam | 1,350,265 | 1.8 |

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
| queue/mpmc_seg_round | hio-mpmc-seg | 28 | crossbeam-seg | 32.3 | 1.2 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 2,412,346 | crossbeam-seg | 4,405,126 | 1.8 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 9,382,254 | crossbeam | 6,361,206 | 0.7 |
| queue/one_round | hio-one | 1.8 | crossbeam | 11.3 | 6.3 |
| queue/spsc_round_b1024 | hio-spsc | 3.3 | rtrb | 4.1 | 1.2 |
| queue/spsc_seg_round | hio-spsc-seg | 3.5 | crossbeam-seg | 32.4 | 9.4 |
| queue/spsc_seg_xthread | hio-spsc-seg | 1,286,323 | crossbeam-seg | 3,590,456 | 2.8 |
| queue/spsc_xthread_b1024 | hio-spsc | 2,429,078 | crossbeam | 1,018,871 | 0.4 |

### Linux aarch64

#### Linux aarch64 · 6 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 31.7 | crossbeam | 31.9 | 1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 45.5 | crossbeam-seg | 49.6 | 1.1 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 3,535,049 | crossbeam-seg | 4,560,972 | 1.3 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 5,775,735 | crossbeam | 5,611,575 | 1 |
| queue/one_round | hio-one | 17.6 | crossbeam | 31.1 | 1.8 |
| queue/spsc_round_b1024 | hio-spsc | 10.6 | rtrb | 10.3 | 1 |
| queue/spsc_seg_round | hio-spsc-seg | 12.4 | crossbeam-seg | 49.4 | 4 |
| queue/spsc_seg_xthread | hio-spsc-seg | 1,344,564 | crossbeam-seg | 5,146,253 | 3.8 |
| queue/spsc_xthread_b1024 | hio-spsc | 1,486,444 | rtrb | 700,802 | 0.5 |

#### Linux aarch64 · 1 core

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 107.3 | crossbeam | 99.3 | 0.9 |
| queue/mpmc_seg_round | hio-mpmc-seg | 173.2 | crossbeam-seg | 176 | 1 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 12,320,885 | crossbeam-seg | 14,972,187 | 1.2 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 39,732,604 | crossbeam | 25,093,802 | 0.6 |
| queue/one_round | hio-one | 36.3 | crossbeam | 98.7 | 2.7 |
| queue/spsc_round_b1024 | hio-spsc | 46.3 | rtrb | 63.2 | 1.4 |
| queue/spsc_seg_round | hio-spsc-seg | 59.5 | crossbeam-seg | 180.4 | 3 |
| queue/spsc_seg_xthread | hio-spsc-seg | 5,360,677 | crossbeam-seg | 12,232,344 | 2.3 |
| queue/spsc_xthread_b1024 | hio-spsc | 4,306,510 | rtrb | 4,109,167 | 1 |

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
| queue/mpmc_round_b1024 | hio-mpmc | 12.7 | crossbeam | 12.6 | 1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 17.6 | crossbeam-seg | 15.9 | 0.9 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 1,454,125 | crossbeam-seg | 1,435,292 | 1 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 1,705,792 | crossbeam | 3,009,625 | 1.8 |
| queue/one_round | hio-one | 8.9 | crossbeam | 16.3 | 1.8 |
| queue/spsc_round_b1024 | hio-spsc | 5.5 | rtrb | 5.6 | 1 |
| queue/spsc_seg_round | hio-spsc-seg | 5 | crossbeam-seg | 16.1 | 3.3 |
| queue/spsc_seg_xthread | hio-spsc-seg | 175,125 | crossbeam-seg | 898,291 | 5.1 |
| queue/spsc_xthread_b1024 | hio-spsc | 236,416 | crossbeam | 727,833 | 3.1 |

### Windows x86_64

#### Windows x86_64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 20.7 | crossbeam | 15.1 | 0.7 |
| queue/mpmc_seg_round | hio-mpmc-seg | 32.7 | crossbeam-seg | 40.1 | 1.2 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 1,579,300 | crossbeam-seg | 1,595,100 | 1 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 1,064,700 | crossbeam | 1,311,800 | 1.2 |
| queue/one_round | hio-one | 1.6 | crossbeam | 17.8 | 10.8 |
| queue/spsc_round_b1024 | hio-spsc | 4.7 | rtrb | 4.2 | 0.9 |
| queue/spsc_seg_round | hio-spsc-seg | 3.6 | crossbeam-seg | 41.2 | 11.3 |
| queue/spsc_seg_xthread | hio-spsc-seg | 464,400 | crossbeam-seg | 1,518,300 | 3.3 |
| queue/spsc_xthread_b1024 | hio-spsc | 870,600 | rtrb | 251,600 | 0.3 |

### Windows aarch64

#### Windows aarch64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 61.6 | crossbeam | 64.1 | 1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 111.4 | crossbeam-seg | 134.4 | 1.2 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 4,440,000 | crossbeam-seg | 5,433,800 | 1.2 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 3,769,000 | crossbeam | 3,215,300 | 0.9 |
| queue/one_round | hio-one | 22.8 | crossbeam | 63.8 | 2.8 |
| queue/spsc_round_b1024 | hio-spsc | 27 | rtrb | 34.3 | 1.3 |
| queue/spsc_seg_round | hio-spsc-seg | 34.1 | crossbeam-seg | 134.4 | 3.9 |
| queue/spsc_seg_xthread | hio-spsc-seg | 1,961,900 | crossbeam-seg | 5,016,800 | 2.6 |
| queue/spsc_xthread_b1024 | hio-spsc | 1,840,800 | crossbeam | 3,105,600 | 1.7 |
