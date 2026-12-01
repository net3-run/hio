hio_net covers 8 comparable scenarios with a geometric mean speedup of ×0.9.

![Geometric mean speedup of hio_net vs. each competitor](https://x-0.kdns.fr/oxk98axKxuUEKQtndvef0ftSGCzHVlLZY2ixPNww3fg)

| Competitor | Scenarios | Geometric mean speedup |
| --- | ---: | ---: |
| tokio | 8 | 0.9 |
| smol | 5 | 0.8 |
| monoio | 5 | 0.8 |
| compio | 5 | 0.7 |

> A value greater than 1 indicates hio is faster. Details below.

### Linux x86_64

#### Linux x86_64 · 4 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | Fastest hio implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 79,462.3 | compio | 77,606 | 1 |
| net/tcp_echo_64b | hio-throughput | 13,790.2 | monoio | 13,165.3 | 1 |
| net/tcp_echo_mesh | hio | 47,233 | - | - | - |
| net/tcp_echo_multi_64 | hio | 874,536.4 | std | 460,791.8 | 0.5 |
| net/tcp_pipe_64k | hio | 19,837,318 | monoio | 20,352,441 | 1 |
| net/tcp_proxy_4k | hio | 31,790.7 | compio | 32,086.8 | 1 |
| net/udp_batch_64 | hio | 493,163.3 | std | 615,661.2 | 1.2 |
| net/udp_managed_64 | hio-managed | 383,021 | - | - | - |
| net/udp_pingpong | hio | 12,178.5 | monoio | 11,847 | 1 |
| net/uds_echo_64k | hio | 16,408,104 | monoio | 13,048,922 | 0.8 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | Fastest hio implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 105,181.8 | tokio | 68,126.3 | 0.6 |
| net/tcp_echo_64b | hio-lowmem | 45,212 | tokio | 9,857.6 | 0.2 |
| net/tcp_echo_mesh | hio | 77,975.2 | - | - | - |
| net/tcp_echo_multi_64 | hio | 419,697.4 | std | 183,974.2 | 0.4 |
| net/tcp_pipe_64k | hio | 22,314,731 | std | 23,667,186 | 1.1 |
| net/tcp_proxy_4k | hio | 102,224.1 | tokio | 23,116.5 | 0.2 |
| net/udp_batch_64 | hio | 507,193.3 | std | 350,403.7 | 0.7 |
| net/udp_managed_64 | hio-managed | 248,751 | - | - | - |
| net/udp_pingpong | hio | 41,265.3 | monoio | 9,111 | 0.2 |
| net/uds_echo_64k | hio | 13,893,724 | monoio | 11,440,362 | 0.8 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | Fastest hio implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 118,255.1 | compio | 115,758.9 | 1 |
| net/tcp_echo_64b | hio | 17,298.2 | monoio | 15,420.7 | 0.9 |
| net/tcp_echo_mesh | hio | 25,644,012 | - | - | - |
| net/tcp_echo_multi_64 | hio | 1,560,320.8 | monoio | 1,131,553.2 | 0.7 |
| net/tcp_pipe_64k | hio | 34,454,091 | monoio | 31,727,844 | 0.9 |
| net/tcp_proxy_4k | hio | 47,399.8 | compio | 40,675.2 | 0.9 |
| net/udp_batch_64 | hio | 568,640.6 | tokio | 785,013.4 | 1.4 |
| net/udp_managed_64 | hio-managed | 1,256,673 | - | - | - |
| net/udp_pingpong | hio | 17,249.3 | monoio | 13,679.3 | 0.8 |
| net/uds_echo_64k | hio | 17,658,890 | monoio | 18,602,638 | 1.1 |

#### Linux x86_64 · 4 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | Fastest hio implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 86,331.3 | std | 59,504.4 | 0.7 |
| net/tcp_echo_64b | hio-latency | 33,382.3 | tokio | 8,657.6 | 0.3 |
| net/tcp_echo_mesh | hio | 23,925.8 | - | - | - |
| net/tcp_echo_multi_64 | hio | 303,484.4 | std | 224,529.6 | 0.7 |
| net/tcp_pipe_64k | hio | 22,498,488 | std | 20,083,757 | 0.9 |
| net/tcp_proxy_4k | hio | 84,911.1 | tokio | 20,416.4 | 0.2 |
| net/udp_batch_64 | hio | 512,592 | std | 257,597.6 | 0.5 |
| net/udp_managed_64 | hio-managed | 190,629.1 | - | - | - |
| net/udp_pingpong | hio | 31,842.9 | tokio | 7,828 | 0.2 |
| net/uds_echo_64k | hio | 10,016,570 | smol | 16,087,021 | 1.6 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | Fastest hio implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 122,492.3 | compio | 63,775.4 | 0.5 |
| net/tcp_echo_64b | hio-napi | 47,908 | tokio | 9,741.6 | 0.2 |
| net/tcp_echo_mesh | hio | 87,435.8 | - | - | - |
| net/tcp_echo_multi_64 | hio | 558,363.6 | std | 179,635.5 | 0.3 |
| net/tcp_pipe_64k | hio | 22,733,127 | monoio | 22,100,239 | 1 |
| net/tcp_proxy_4k | hio | 139,476.3 | tokio | 24,637.2 | 0.2 |
| net/udp_batch_64 | hio | 555,102.1 | std | 397,330.4 | 0.7 |
| net/udp_managed_64 | hio-classic | 266,659.9 | - | - | - |
| net/udp_pingpong | hio | 47,357.6 | monoio | 8,575.2 | 0.2 |
| net/uds_echo_64k | hio | 13,216,063 | monoio | 12,681,700 | 1 |

### Linux aarch64

#### Linux aarch64 · 6 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | Fastest hio implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 135,296.5 | compio | 137,247 | 1 |
| net/tcp_echo_64b | hio-throughput | 22,864.7 | tokio | 22,728 | 1 |
| net/tcp_echo_mesh | hio | 427,365.7 | - | - | - |
| net/tcp_echo_multi_64 | hio | 711,315.2 | monoio | 1,476,081.2 | 2.1 |
| net/tcp_pipe_64k | hio | 26,153,670 | compio | 27,006,432 | 1 |
| net/tcp_proxy_4k | hio | 58,950.8 | monoio | 46,253.5 | 0.8 |
| net/udp_batch_64 | hio | 471,221 | tokio | 675,424.5 | 1.4 |
| net/udp_managed_64 | hio-classic | 460,541.2 | - | - | - |
| net/udp_pingpong | hio | 15,458.8 | monoio | 15,582 | 1 |
| net/uds_echo_64k | hio | 13,917,198 | monoio | 13,782,037 | 1 |

#### Linux aarch64 · 1 core

Event reactor: epoll. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | Fastest hio implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 947,861.8 | std | 739,777.3 | 0.8 |
| net/tcp_echo_64b | hio-throughput | 174,406.6 | tokio | 184,783.4 | 1.1 |
| net/tcp_echo_mesh | hio | 242,802 | - | - | - |
| net/tcp_echo_multi_64 | hio | 15,535,416.5 | tokio | 59,711,042 | 3.8 |
| net/tcp_pipe_64k | hio | 214,891,979 | std | 156,152,708 | 0.7 |
| net/tcp_proxy_4k | hio | 412,662.1 | std | 405,389.6 | 1 |
| net/udp_batch_64 | hio | 7,526,584.9 | smol | 8,343,468.7 | 1.1 |
| net/udp_managed_64 | hio-classic | 4,098,288.6 | - | - | - |
| net/udp_pingpong | hio | 159,699.7 | std | 162,675 | 1 |
| net/uds_echo_64k | hio | 78,909,323 | tokio | 79,470,417 | 1 |

### macOS aarch64

#### macOS aarch64 · 12 cores

Event reactor: kqueue. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | Fastest hio implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 76,738.2 | std | 66,834.2 | 0.9 |
| net/tcp_echo_64b | hio-lowmem | 21,394.2 | std | 20,306.3 | 0.9 |
| net/tcp_echo_mesh | hio | 51,635.5 | - | - | - |
| net/tcp_echo_multi_64 | hio | 312,557.8 | tokio | 477,669 | 1.5 |
| net/tcp_pipe_64k | hio | 8,833,250 | std | 8,707,917 | 1 |
| net/tcp_proxy_4k | hio | 49,050.1 | std | 42,393.7 | 0.9 |
| net/udp_batch_64 | hio | 581,533 | std | 492,040.8 | 0.8 |
| net/udp_managed_64 | hio-classic | 267,877.1 | - | - | - |
| net/udp_pingpong | hio | 27,757 | std | 23,530.3 | 0.8 |
| net/uds_echo_64k | hio | 18,310,834 | tokio | 15,689,791 | 0.9 |

#### macOS aarch64 · 12 cores

Event reactor: kqueue. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | Fastest hio implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 84,666.6 | std | 70,345.1 | 0.8 |
| net/tcp_echo_64b | hio-lowmem | 21,774 | std | 20,260.5 | 0.9 |
| net/tcp_echo_mesh | hio | 55,482.8 | - | - | - |
| net/tcp_echo_multi_64 | hio | 593,657.3 | std | 631,304.4 | 1.1 |
| net/tcp_pipe_64k | hio | 9,751,625 | tokio | 9,991,333 | 1 |
| net/tcp_proxy_4k | hio | 40,187.7 | std | 44,088.5 | 1.1 |
| net/udp_batch_64 | hio | 644,696.8 | std | 697,748.8 | 1.1 |
| net/udp_managed_64 | hio-classic | 307,355.4 | - | - | - |
| net/udp_pingpong | hio | 29,540.8 | std | 22,267.8 | 0.8 |
| net/uds_echo_64k | hio | 18,550,959 | tokio | 15,808,250 | 0.9 |

### Windows x86_64

#### Windows x86_64 · 8 cores

Event reactor: iocp. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | Fastest hio implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 704,428.2 | std | 529,932.8 | 0.8 |
| net/tcp_echo_64b | hio-latency | 44,472.9 | compio | 50,728.5 | 1.1 |
| net/tcp_echo_mesh | hio | 121,424.8 | - | - | - |
| net/tcp_echo_multi_64 | hio | 2,074,029.2 | std | 5,633,528.6 | 2.7 |
| net/tcp_pipe_64k | hio | 32,805,900 | smol | 35,049,800 | 1.1 |
| net/tcp_proxy_4k | hio | 123,162.1 | compio | 120,334.5 | 1 |
| net/udp_batch_64 | hio | 1,275,228.6 | std | 1,076,929.4 | 0.8 |
| net/udp_managed_64 | hio-managed | 498,211.1 | - | - | - |
| net/udp_pingpong | hio | 31,742.8 | smol | 29,703.3 | 0.9 |

### Windows aarch64

#### Windows aarch64 · 8 cores

Event reactor: iocp. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | Fastest hio implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 1,067,181.3 | std | 589,869.4 | 0.6 |
| net/tcp_echo_64b | hio-throughput | 118,635.6 | std | 82,348.2 | 0.7 |
| net/tcp_echo_mesh | hio | 51,705.8 | - | - | - |
| net/tcp_echo_multi_64 | hio | 4,003,286.4 | std | 1,234,329.7 | 0.3 |
| net/tcp_pipe_64k | hio | 201,120,300 | std | 117,281,200 | 0.6 |
| net/tcp_proxy_4k | hio | 266,761.1 | std | 125,947.7 | 0.5 |
| net/udp_batch_64 | hio | 5,161,550 | std | 2,380,155.9 | 0.5 |
| net/udp_managed_64 | hio-classic | 1,488,301.7 | - | - | - |
| net/udp_pingpong | hio | 139,184.3 | std | 115,132.1 | 0.8 |
