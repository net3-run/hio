### Linux x86_64

#### Linux x86_64 · 4 core

Event reactor: io_uring. Yunit ng oras ng pagkakamit: nanosecond (ns); ratio ng pagsusukat = katamtam na oras ng pagkakamit ng kompetitor / katamtam na oras ng pagkakamit ng hio.

| Talanghalinan | Pinakamabilis na implementasyon ng hio | Katamtam na oras ng pagkakamit ng hio | Pinakamainam na kompetitor | Katamtam na oras ng pagkakamit ng kompetitor | Ratio ng pagsusukat |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 81,116.2 | compio | 96,303.1 | 1.2 |
| net/tcp_echo_64b | hio-lowmem | 14,309.4 | compio | 17,403.2 | 1.2 |
| net/tcp_echo_mesh | hio | 45,763.4 | - | - | - |
| net/tcp_echo_multi_64 | hio | 757,448.8 | std | 563,053.4 | 0.7 |
| net/tcp_pipe_64k | hio | 20,276,733 | monoio | 25,207,892 | 1.2 |
| net/tcp_proxy_4k | hio | 33,399.5 | compio | 39,786 | 1.2 |
| net/udp_batch_64 | hio | 434,465.5 | std | 638,093.4 | 1.5 |
| net/udp_managed_64 | hio-classic | 373,703.4 | - | - | - |
| net/udp_pingpong | hio | 12,070.8 | monoio | 14,113.6 | 1.2 |
| net/uds_echo_64k | hio | 12,544,966 | tokio | 15,323,638 | 1.2 |

#### Linux x86_64 · 8 core

Event reactor: io_uring. Yunit ng oras ng pagkakamit: nanosecond (ns); ratio ng pagsusukat = katamtam na oras ng pagkakamit ng kompetitor / katamtam na oras ng pagkakamit ng hio.

| Talanghalinan | Pinakamabilis na implementasyon ng hio | Katamtam na oras ng pagkakamit ng hio | Pinakamainam na kompetitor | Katamtam na oras ng pagkakamit ng kompetitor | Ratio ng pagsusukat |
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

#### Linux x86_64 · 8 core

Event reactor: io_uring. Yunit ng oras ng pagkakamit: nanosecond (ns); ratio ng pagsusukat = katamtam na oras ng pagkakamit ng kompetitor / katamtam na oras ng pagkakamit ng hio.

| Talanghalinan | Pinakamabilis na implementasyon ng hio | Katamtam na oras ng pagkakamit ng hio | Pinakamainam na kompetitor | Katamtam na oras ng pagkakamit ng kompetitor | Ratio ng pagsusukat |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 111,063.1 | compio | 108,580.5 | 1 |
| net/tcp_echo_64b | hio-latency | 17,061.3 | monoio | 15,468 | 0.9 |
| net/tcp_echo_mesh | hio | 2,304,454.2 | - | - | - |
| net/tcp_echo_multi_64 | hio | 1,014,382 | tokio | 1,143,570 | 1.1 |
| net/tcp_pipe_64k | hio | 34,894,358 | monoio | 34,239,490 | 1 |
| net/tcp_proxy_4k | hio | 43,528.4 | monoio | 38,810.7 | 0.9 |
| net/udp_batch_64 | hio | 571,177.5 | tokio | 712,767.6 | 1.2 |
| net/udp_managed_64 | hio-classic | 1,296,214.4 | - | - | - |
| net/udp_pingpong | hio | 14,939.6 | tokio | 13,480.5 | 0.9 |
| net/uds_echo_64k | hio | 16,900,556 | monoio | 20,233,033 | 1.2 |

#### Linux x86_64 · 4 core

Event reactor: io_uring. Yunit ng oras ng pagkakamit: nanosecond (ns); ratio ng pagsusukat = katamtam na oras ng pagkakamit ng kompetitor / katamtam na oras ng pagkakamit ng hio.

| Talanghalinan | Pinakamabilis na implementasyon ng hio | Katamtam na oras ng pagkakamit ng hio | Pinakamainam na kompetitor | Katamtam na oras ng pagkakamit ng kompetitor | Ratio ng pagsusukat |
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

#### Linux x86_64 · 8 core

Event reactor: io_uring. Yunit ng oras ng pagkakamit: nanosecond (ns); ratio ng pagsusukat = katamtam na oras ng pagkakamit ng kompetitor / katamtam na oras ng pagkakamit ng hio.

| Talanghalinan | Pinakamabilis na implementasyon ng hio | Katamtam na oras ng pagkakamit ng hio | Pinakamainam na kompetitor | Katamtam na oras ng pagkakamit ng kompetitor | Ratio ng pagsusukat |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 67,652 | monoio | 67,050.9 | 1 |
| net/tcp_echo_64b | hio-napi | 10,101.6 | monoio | 9,788.1 | 1 |
| net/tcp_echo_mesh | hio | 76,601.7 | - | - | - |
| net/tcp_echo_multi_64 | hio | 586,094.7 | std | 169,399.3 | 0.3 |
| net/tcp_pipe_64k | hio | 21,880,855 | monoio | 21,254,139 | 1 |
| net/tcp_proxy_4k | hio | 24,907.6 | monoio | 23,710.2 | 1 |
| net/udp_batch_64 | hio | 388,127.2 | std | 388,431.8 | 1 |
| net/udp_managed_64 | hio-managed | 282,815.4 | - | - | - |
| net/udp_pingpong | hio | 9,274.7 | monoio | 8,557.8 | 0.9 |
| net/uds_echo_64k | hio | 11,448,812 | monoio | 11,071,594 | 1 |

### Linux aarch64

#### Linux aarch64 · 6 core

Event reactor: io_uring. Yunit ng oras ng pagkakamit: nanosecond (ns); ratio ng pagsusukat = katamtam na oras ng pagkakamit ng kompetitor / katamtam na oras ng pagkakamit ng hio.

| Talanghalinan | Pinakamabilis na implementasyon ng hio | Katamtam na oras ng pagkakamit ng hio | Pinakamainam na kompetitor | Katamtam na oras ng pagkakamit ng kompetitor | Ratio ng pagsusukat |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 152,682.6 | tokio | 137,448.4 | 0.9 |
| net/tcp_echo_64b | hio-throughput | 26,384.7 | monoio | 21,796.4 | 0.8 |
| net/tcp_echo_mesh | hio | 321,338 | - | - | - |
| net/tcp_echo_multi_64 | hio | 728,072.1 | monoio | 1,350,658 | 1.9 |
| net/tcp_pipe_64k | hio | 30,616,881 | monoio | 26,812,591 | 0.9 |
| net/tcp_proxy_4k | hio | 63,019.2 | compio | 49,322.8 | 0.8 |
| net/udp_batch_64 | hio | 493,519.4 | smol | 686,411.3 | 1.4 |
| net/udp_managed_64 | hio-classic | 431,561.9 | - | - | - |
| net/udp_pingpong | hio | 17,903.4 | monoio | 15,616.3 | 0.9 |
| net/uds_echo_64k | hio | 14,491,078 | monoio | 13,970,277 | 1 |

#### Linux aarch64 · 1 core

Event reactor: epoll. Yunit ng oras ng pagkakamit: nanosecond (ns); ratio ng pagsusukat = katamtam na oras ng pagkakamit ng kompetitor / katamtam na oras ng pagkakamit ng hio.

| Talanghalinan | Pinakamabilis na implementasyon ng hio | Katamtam na oras ng pagkakamit ng hio | Pinakamainam na kompetitor | Katamtam na oras ng pagkakamit ng kompetitor | Ratio ng pagsusukat |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 996,056.5 | std | 787,132.7 | 0.8 |
| net/tcp_echo_64b | hio-lowmem | 175,237 | tokio | 188,257.6 | 1.1 |
| net/tcp_echo_mesh | hio | 258,344.2 | - | - | - |
| net/tcp_echo_multi_64 | hio | 15,968,402.7 | tokio | 60,580,573 | 3.8 |
| net/tcp_pipe_64k | hio | 215,121,407 | std | 150,560,886 | 0.7 |
| net/tcp_proxy_4k | hio | 416,374.8 | tokio | 417,258.7 | 1 |
| net/udp_batch_64 | hio | 7,001,471.4 | tokio | 8,533,229.2 | 1.2 |
| net/udp_managed_64 | hio-classic | 4,288,627.2 | - | - | - |
| net/udp_pingpong | hio | 166,473.6 | std | 167,337.8 | 1 |
| net/uds_echo_64k | hio | 83,676,042 | std | 79,109,791 | 0.9 |

### macOS aarch64

#### macOS aarch64 · 12 core

Event reactor: kqueue. Yunit ng oras ng pagkakamit: nanosecond (ns); ratio ng pagsusukat = katamtam na oras ng pagkakamit ng kompetitor / katamtam na oras ng pagkakamit ng hio.

| Talanghalinan | Pinakamabilis na implementasyon ng hio | Katamtam na oras ng pagkakamit ng hio | Pinakamainam na kompetitor | Katamtam na oras ng pagkakamit ng kompetitor | Ratio ng pagsusukat |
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

#### macOS aarch64 · 12 core

Event reactor: kqueue. Yunit ng oras ng pagkakamit: nanosecond (ns); ratio ng pagsusukat = katamtam na oras ng pagkakamit ng kompetitor / katamtam na oras ng pagkakamit ng hio.

| Talanghalinan | Pinakamabilis na implementasyon ng hio | Katamtam na oras ng pagkakamit ng hio | Pinakamainam na kompetitor | Katamtam na oras ng pagkakamit ng kompetitor | Ratio ng pagsusukat |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 85,399.4 | std | 71,582.1 | 0.8 |
| net/tcp_echo_64b | hio-throughput | 21,377.5 | std | 20,190.8 | 0.9 |
| net/tcp_echo_mesh | hio | 49,534.5 | - | - | - |
| net/tcp_echo_multi_64 | hio | 472,388.4 | std | 678,897.8 | 1.4 |
| net/tcp_pipe_64k | hio | 9,673,416 | tokio | 9,127,250 | 0.9 |
| net/tcp_proxy_4k | hio | 45,425.4 | std | 42,236.3 | 0.9 |
| net/udp_batch_64 | hio | 681,534.2 | std | 664,826.1 | 1 |
| net/udp_managed_64 | hio-managed | 335,325.2 | - | - | - |
| net/udp_pingpong | hio | 27,321.9 | std | 22,516.1 | 0.8 |
| net/uds_echo_64k | hio | 5,452,000 | tokio | 16,305,041 | 3 |

### Windows x86_64

#### Windows x86_64 · 8 core

Event reactor: iocp. Yunit ng oras ng pagkakamit: nanosecond (ns); ratio ng pagsusukat = katamtam na oras ng pagkakamit ng kompetitor / katamtam na oras ng pagkakamit ng hio.

| Talanghalinan | Pinakamabilis na implementasyon ng hio | Katamtam na oras ng pagkakamit ng hio | Pinakamainam na kompetitor | Katamtam na oras ng pagkakamit ng kompetitor | Ratio ng pagsusukat |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 668,519.4 | compio | 570,640.8 | 0.9 |
| net/tcp_echo_64b | hio-lowmem | 44,389.1 | smol | 51,413.6 | 1.2 |
| net/tcp_echo_mesh | hio | 125,361.2 | - | - | - |
| net/tcp_echo_multi_64 | hio | 1,957,902.1 | std | 5,318,242.9 | 2.7 |
| net/tcp_pipe_64k | hio | 34,065,400 | smol | 36,444,700 | 1.1 |
| net/tcp_proxy_4k | hio | 130,337 | compio | 129,019.8 | 1 |
| net/udp_batch_64 | hio | 992,573.3 | std | 1,083,655.6 | 1.1 |
| net/udp_managed_64 | hio-managed | 507,848.6 | - | - | - |
| net/udp_pingpong | hio | 33,640.3 | smol | 26,735.7 | 0.8 |

### Windows aarch64

#### Windows aarch64 · 8 core

Event reactor: iocp. Yunit ng oras ng pagkakamit: nanosecond (ns); ratio ng pagsusukat = katamtam na oras ng pagkakamit ng kompetitor / katamtam na oras ng pagkakamit ng hio.

| Talanghalinan | Pinakamabilis na implementasyon ng hio | Katamtam na oras ng pagkakamit ng hio | Pinakamainam na kompetitor | Katamtam na oras ng pagkakamit ng kompetitor | Ratio ng pagsusukat |
| --- | --- | ---: | --- | ---: | ---: |
| net/tcp_conn_rate | hio | 1,098,281.3 | std | 580,460.2 | 0.5 |
| net/tcp_echo_64b | hio-latency | 123,051.2 | std | 88,170.6 | 0.7 |
| net/tcp_echo_mesh | hio | 53,611.2 | - | - | - |
| net/tcp_echo_multi_64 | hio | 4,017,854.5 | std | 1,807,568.8 | 0.4 |
| net/tcp_pipe_64k | hio | 208,480,900 | std | 121,614,300 | 0.6 |
| net/tcp_proxy_4k | hio | 276,698 | std | 188,385.6 | 0.7 |
| net/udp_batch_64 | hio | 2,396,939.5 | std | 3,004,478.8 | 1.3 |
| net/udp_managed_64 | hio-managed | 1,920,855.6 | - | - | - |
| net/udp_pingpong | hio | 155,399.3 | std | 62,404.5 | 0.4 |
