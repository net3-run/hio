### Linux x86_64

#### Linux x86_64 · 4 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 80,490.6 | compio | 84,798.1 | 1.1 |
| net/tcp_echo_64b | hio-napi | 14,060 | compio | 15,521.8 | 1.1 |
| net/tcp_echo_mesh | hio | 57,197.9 | - | - | - |
| net/tcp_echo_multi_64 | hio | 897,914.6 | std | 600,197.2 | 0.7 |
| net/tcp_pipe_64k | hio | 20,149,761 | compio | 22,738,563 | 1.1 |
| net/tcp_proxy_4k | hio | 36,055.3 | monoio | 32,391.5 | 0.9 |
| net/udp_batch_64 | hio | 458,734.3 | std | 616,885.3 | 1.3 |
| net/udp_managed_64 | hio-managed | 459,783.7 | - | - | - |
| net/udp_pingpong | hio | 11,684.8 | monoio | 13,448.6 | 1.2 |
| net/uds_echo_64k | hio | 13,119,346 | monoio | 12,407,409 | 0.9 |

#### Linux x86_64 · 8 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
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

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 125,454.4 | compio | 103,944.2 | 0.8 |
| net/tcp_echo_64b | hio | 16,669.2 | tokio | 15,695.8 | 0.9 |
| net/tcp_echo_mesh | hio | 982,633.3 | - | - | - |
| net/tcp_echo_multi_64 | hio | 1,071,154.5 | tokio | 1,043,439.8 | 1 |
| net/tcp_pipe_64k | hio | 45,178,321 | monoio | 35,559,187 | 0.8 |
| net/tcp_proxy_4k | hio | 43,535.6 | monoio | 34,155.5 | 0.8 |
| net/udp_batch_64 | hio | 681,083.2 | tokio | 678,803.8 | 1 |
| net/udp_managed_64 | hio-managed | 1,602,295 | - | - | - |
| net/udp_pingpong | hio | 14,025.6 | tokio | 14,995.8 | 1.1 |
| net/uds_echo_64k | hio | 13,892,514 | monoio | 16,832,138 | 1.2 |

#### Linux x86_64 · 4 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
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

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 72,470.7 | monoio | 64,889.9 | 0.9 |
| net/tcp_echo_64b | hio-napi | 9,935.4 | compio | 10,150.4 | 1 |
| net/tcp_echo_mesh | hio | 77,586.1 | - | - | - |
| net/tcp_echo_multi_64 | hio | 543,347 | std | 196,866.4 | 0.4 |
| net/tcp_pipe_64k | hio | 22,544,938 | monoio | 21,490,542 | 1 |
| net/tcp_proxy_4k | hio | 25,774.1 | monoio | 23,576.7 | 0.9 |
| net/udp_batch_64 | hio | 396,871.2 | tokio | 423,357.2 | 1.1 |
| net/udp_managed_64 | hio-managed | 251,180.8 | - | - | - |
| net/udp_pingpong | hio | 9,494 | monoio | 8,913.4 | 0.9 |
| net/uds_echo_64k | hio | 12,747,989 | monoio | 11,125,644 | 0.9 |

### Linux aarch64

#### Linux aarch64 · 6 cores

Event reactor: io_uring. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 120,329.5 | monoio | 115,988.4 | 1 |
| net/tcp_echo_64b | hio-lowmem | 23,409.2 | monoio | 19,051.9 | 0.8 |
| net/tcp_echo_mesh | hio | 189,783 | - | - | - |
| net/tcp_echo_multi_64 | hio | 582,342.9 | monoio | 1,517,961.2 | 2.6 |
| net/tcp_pipe_64k | hio | 25,456,867 | monoio | 25,221,467 | 1 |
| net/tcp_proxy_4k | hio | 69,809.8 | monoio | 50,769.2 | 0.7 |
| net/udp_batch_64 | hio | 511,972.2 | std | 627,918.1 | 1.2 |
| net/udp_managed_64 | hio-managed | 382,371.5 | - | - | - |
| net/udp_pingpong | hio | 14,980.1 | monoio | 13,899.6 | 0.9 |
| net/uds_echo_64k | hio | 14,815,999 | monoio | 13,507,195 | 0.9 |

#### Linux aarch64 · 1 core

Event reactor: epoll. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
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

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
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

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 75,165.1 | std | 60,448.8 | 0.8 |
| net/tcp_echo_64b | hio-throughput | 19,547.2 | std | 15,877.9 | 0.8 |
| net/tcp_echo_mesh | hio | 41,943.9 | - | - | - |
| net/tcp_echo_multi_64 | hio | 408,093 | tokio | 444,309.2 | 1.1 |
| net/tcp_pipe_64k | hio | 7,462,959 | std | 6,730,500 | 0.9 |
| net/tcp_proxy_4k | hio | 40,198.2 | std | 33,216.5 | 0.8 |
| net/udp_batch_64 | hio | 592,126.8 | std | 609,719.2 | 1 |
| net/udp_managed_64 | hio-classic | 287,980.6 | - | - | - |
| net/udp_pingpong | hio | 21,106.7 | std | 19,409.1 | 0.9 |
| net/uds_echo_64k | hio | 5,173,792 | tokio | 16,187,708 | 3.1 |

### Windows x86_64

#### Windows x86_64 · 8 cores

Event reactor: iocp. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 580,069.3 | std | 520,119.4 | 0.9 |
| net/tcp_echo_64b | hio-latency | 42,888.9 | smol | 51,426.1 | 1.2 |
| net/tcp_echo_mesh | hio | 122,834 | - | - | - |
| net/tcp_echo_multi_64 | hio | 1,981,589.6 | std | 5,426,400 | 2.7 |
| net/tcp_pipe_64k | hio | 34,831,800 | smol | 36,283,900 | 1 |
| net/tcp_proxy_4k | hio | 110,974.1 | compio | 128,553.6 | 1.2 |
| net/udp_batch_64 | hio | 861,120 | compio | 1,294,409.4 | 1.5 |
| net/udp_managed_64 | hio-managed | 517,050.5 | - | - | - |
| net/udp_pingpong | hio | 31,171.6 | smol | 28,340.1 | 0.9 |

### Windows aarch64

#### Windows aarch64 · 8 cores

Event reactor: iocp. Latency unit: nanoseconds (ns); speedup = competitor median latency / hio median latency.

| Scenario | hio fastest implementation | hio median latency | Best competitor | Competitor median latency | Speedup |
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
