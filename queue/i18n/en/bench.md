hio_queue covers 9 comparable scenarios, with a geometric mean speedup of ×1.4.

![Geometric mean speedup of hio_queue vs. each competitor](https://x-0.kdns.fr/QUZsFeCk0OLnJ7JQkkCIEIcTaAsEQIClcfRT8TMMRcg)

| Competitor | Scenarios | Geometric mean speedup |
| --- | ---: | ---: |
| crossbeam | 8 | 1.5 |
| rtrb | 2 | 0.8 |

> A value greater than 1 indicates hio is faster. Details below.

### Linux x86_64

#### Linux x86_64 · 4 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl. | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 20.2 | crossbeam | 20.7 | 1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 41.7 | crossbeam-seg | 52.8 | 1.3 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 6,891,135 | crossbeam-seg | 5,233,004 | 0.8 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 8,424,621 | crossbeam | 6,700,482 | 0.8 |
| queue/one_round | hio-one | 2.1 | crossbeam | 20.7 | 10.1 |
| queue/spsc_round_b1024 | hio-spsc | 5.2 | rtrb | 5.2 | 1 |
| queue/spsc_seg_round | hio-spsc-seg | 3.9 | crossbeam-seg | 52.9 | 13.6 |
| queue/spsc_seg_xthread | hio-spsc-seg | 1,044,063 | crossbeam-seg | 3,422,414 | 3.3 |
| queue/spsc_xthread_b1024 | hio-spsc | 1,041,331 | rtrb | 842,495 | 0.8 |

#### Linux x86_64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl. | hio median time | Best competitor | Competitor median time | Speedup |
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

| Scenario | hio fastest impl. | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 13 | crossbeam | 12.1 | 0.9 |
| queue/mpmc_seg_round | hio-mpmc-seg | 31 | crossbeam-seg | 33.1 | 1.1 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 10,703,947 | crossbeam-seg | 10,319,731 | 1 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 15,843,168 | crossbeam | 8,733,747 | 0.6 |
| queue/one_round | hio-one | 2.8 | crossbeam | 11.8 | 4.2 |
| queue/spsc_round_b1024 | hio-spsc | 6.5 | rtrb | 6.5 | 1 |
| queue/spsc_seg_round | hio-spsc-seg | 4.4 | crossbeam-seg | 34.8 | 7.9 |
| queue/spsc_seg_xthread | hio-spsc-seg | 5,174,448 | crossbeam-seg | 4,494,552 | 0.9 |
| queue/spsc_xthread_b1024 | hio-spsc | 13,143,991 | crossbeam | 715,523 | 0.1 |

#### Linux x86_64 · 4 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl. | hio median time | Best competitor | Competitor median time | Speedup |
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

| Scenario | hio fastest impl. | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 11.6 | crossbeam | 11.8 | 1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 28.6 | crossbeam-seg | 32.6 | 1.1 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 3,054,630 | crossbeam-seg | 2,125,487 | 0.7 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 8,188,141 | crossbeam | 3,295,631 | 0.4 |
| queue/one_round | hio-one | 1.7 | crossbeam | 11.3 | 6.5 |
| queue/spsc_round_b1024 | hio-spsc | 4.8 | rtrb | 4.1 | 0.8 |
| queue/spsc_seg_round | hio-spsc-seg | 3.6 | crossbeam-seg | 32.4 | 8.9 |
| queue/spsc_seg_xthread | hio-spsc-seg | 1,139,397 | crossbeam-seg | 3,716,882 | 3.3 |
| queue/spsc_xthread_b1024 | hio-spsc | 1,569,915 | crossbeam | 729,347 | 0.5 |

### Linux aarch64

#### Linux aarch64 · 6 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl. | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 31.2 | crossbeam | 32.3 | 1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 46.8 | crossbeam-seg | 49.2 | 1.1 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 4,213,451 | crossbeam-seg | 3,262,889 | 0.8 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 4,831,453 | crossbeam | 5,463,895 | 1.1 |
| queue/one_round | hio-one | 18.4 | crossbeam | 32 | 1.7 |
| queue/spsc_round_b1024 | hio-spsc | 10.5 | rtrb | 10.8 | 1 |
| queue/spsc_seg_round | hio-spsc-seg | 12.3 | crossbeam-seg | 47.1 | 3.8 |
| queue/spsc_seg_xthread | hio-spsc-seg | 1,694,285 | crossbeam-seg | 4,498,372 | 2.7 |
| queue/spsc_xthread_b1024 | hio-spsc | 781,162 | rtrb | 726,362 | 0.9 |

#### Linux aarch64 · 1 core

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl. | hio median time | Best competitor | Competitor median time | Speedup |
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

| Scenario | hio fastest impl. | hio median time | Best competitor | Competitor median time | Speedup |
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

| Scenario | hio fastest impl. | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 12.7 | crossbeam | 12.3 | 1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 18.2 | crossbeam-seg | 16.8 | 0.9 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 1,428,209 | crossbeam-seg | 1,582,625 | 1.1 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 2,081,166 | crossbeam | 2,264,875 | 1.1 |
| queue/one_round | hio-one | 8.8 | crossbeam | 16.1 | 1.8 |
| queue/spsc_round_b1024 | hio-spsc | 5.1 | rtrb | 5.3 | 1 |
| queue/spsc_seg_round | hio-spsc-seg | 5.1 | crossbeam-seg | 16 | 3.1 |
| queue/spsc_seg_xthread | hio-spsc-seg | 170,458 | crossbeam-seg | 1,563,542 | 9.2 |
| queue/spsc_xthread_b1024 | hio-spsc | 242,250 | crossbeam | 759,750 | 3.1 |

### Windows x86_64

#### Windows x86_64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl. | hio median time | Best competitor | Competitor median time | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| queue/mpmc_round_b1024 | hio-mpmc | 14.6 | crossbeam | 15.5 | 1.1 |
| queue/mpmc_seg_round | hio-mpmc-seg | 32.2 | crossbeam-seg | 40.1 | 1.2 |
| queue/mpmc_seg_xthread4 | hio-mpmc-seg | 1,572,100 | crossbeam-seg | 1,615,300 | 1 |
| queue/mpmc_xthread4_b1024 | hio-mpmc | 987,100 | crossbeam | 1,130,200 | 1.1 |
| queue/one_round | hio-one | 1.4 | crossbeam | 15.2 | 11.2 |
| queue/spsc_round_b1024 | hio-spsc | 3.7 | rtrb | 4 | 1.1 |
| queue/spsc_seg_round | hio-spsc-seg | 3.7 | crossbeam-seg | 39.1 | 10.7 |
| queue/spsc_seg_xthread | hio-spsc-seg | 434,700 | crossbeam-seg | 1,647,200 | 3.8 |
| queue/spsc_xthread_b1024 | hio-spsc | 548,600 | rtrb | 239,000 | 0.4 |

### Windows aarch64

#### Windows aarch64 · 8 cores

Time unit: nanoseconds (ns); speedup = competitor median time / hio median time.

| Scenario | hio fastest impl. | hio median time | Best competitor | Competitor median time | Speedup |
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
