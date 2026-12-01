hio_dns obejmuje 5 porównywalnych scenariuszy, średni geometryczny współczynnik przyspieszenia ×4,4.

![Średni geometryczny współczynnik przyspieszenia hio_dns względem poszczególnych konkurencji](https://x-0.kdns.fr/PSN5hae3PAnjHvAZ4cGFUgZmaVOXXR_k9Kw3jtDbJ7E)

| Konkurencja | Liczba scenariuszy | Średni geometryczny współczynnik przyspieszenia |
| --- | ---: | ---: |
| hickory | 2 | 9.4 |
| tokio | 3 | 2.7 |

> Wartość > 1 oznacza, że hio jest szybsze. Szczegóły poniżej.

### Linux x86_64

#### Linux x86_64 · 4 rdzenie

Reaktor zdarzeń: io_uring. Jednostka czasu: nanosekundy (ns); współczynnik przyspieszenia = mediana czasu wykonania konkurencji / mediana czasu wykonania hio.

| Scenariusz | Najszybsza implementacja hio | Mediana czasu wykonania hio | Najlepsza konkurencja | Mediana czasu wykonania konkurencji | Współczynnik przyspieszenia |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 13.9 | tokio-table | 14.9 | 1.1 |
| dns/codec_decode_reply_a4 | hio | 148.5 | hickory | 760.9 | 5.1 |
| dns/codec_encode_query | hio | 33.9 | hickory | 488.4 | 14.4 |
| dns/local_udp_query | hio | 62,035.5 | tokio-udp | 79,973.8 | 1.3 |
| dns/singleflight_64 | hio | 107,346.2 | tokio-udp | 1,662,477.6 | 15.5 |

#### Linux x86_64 · 8 rdzeni

Reaktor zdarzeń: io_uring. Jednostka czasu: nanosekundy (ns); współczynnik przyspieszenia = mediana czasu wykonania konkurencji / mediana czasu wykonania hio.

| Scenariusz | Najszybsza implementacja hio | Mediana czasu wykonania hio | Najlepsza konkurencja | Mediana czasu wykonania konkurencji | Współczynnik przyspieszenia |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 55.1 | tokio-table | 14.1 | 0.3 |
| dns/codec_decode_reply_a4 | hio | 137.9 | hickory | 837.2 | 6.1 |
| dns/codec_encode_query | hio | 31.9 | hickory | 452.7 | 14.2 |
| dns/local_udp_query | hio | 39,482.6 | tokio-udp | 48,031.4 | 1.2 |
| dns/singleflight_64 | hio | 87,411.2 | tokio-udp | 859,398 | 9.8 |

#### Linux x86_64 · 8 rdzeni

Reaktor zdarzeń: io_uring. Jednostka czasu: nanosekundy (ns); współczynnik przyspieszenia = mediana czasu wykonania konkurencji / mediana czasu wykonania hio.

| Scenariusz | Najszybsza implementacja hio | Mediana czasu wykonania hio | Najlepsza konkurencja | Mediana czasu wykonania konkurencji | Współczynnik przyspieszenia |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 23 | tokio-table | 20.8 | 0.9 |
| dns/codec_decode_reply_a4 | hio | 170.6 | hickory | 1,067.6 | 6.3 |
| dns/codec_encode_query | hio | 48.5 | hickory | 611.7 | 12.6 |
| dns/local_udp_query | hio | 535,427.5 | tokio-udp | 768,946.5 | 1.4 |
| dns/singleflight_64 | hio | 629,095.2 | tokio-udp | 2,348,857.6 | 3.7 |

#### Linux x86_64 · 4 rdzenie

Reaktor zdarzeń: io_uring. Jednostka czasu: nanosekundy (ns); współczynnik przyspieszenia = mediana czasu wykonania konkurencji / mediana czasu wykonania hio.

| Scenariusz | Najszybsza implementacja hio | Mediana czasu wykonania hio | Najlepsza konkurencja | Mediana czasu wykonania konkurencji | Współczynnik przyspieszenia |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 46.8 | tokio-table | 15.3 | 0.3 |
| dns/codec_decode_reply_a4 | hio | 124.2 | hickory | 1,166.7 | 9.4 |
| dns/codec_encode_query | hio | 55 | hickory | 762 | 13.9 |
| dns/local_udp_query | hio | 31,300.5 | tokio-udp | 36,116 | 1.2 |
| dns/singleflight_64 | hio | 114,547.7 | tokio-udp | 803,587.3 | 7 |

#### Linux x86_64 · 8 rdzeni

Reaktor zdarzeń: io_uring. Jednostka czasu: nanosekundy (ns); współczynnik przyspieszenia = mediana czasu wykonania konkurencji / mediana czasu wykonania hio.

| Scenariusz | Najszybsza implementacja hio | Mediana czasu wykonania hio | Najlepsza konkurencja | Mediana czasu wykonania konkurencji | Współczynnik przyspieszenia |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 54.8 | tokio-table | 15.3 | 0.3 |
| dns/codec_decode_reply_a4 | hio | 146.5 | hickory | 851.9 | 5.8 |
| dns/codec_encode_query | hio | 32.9 | hickory | 477.8 | 14.5 |
| dns/local_udp_query | hio | 49,659.3 | tokio-udp | 58,754.3 | 1.2 |
| dns/singleflight_64 | hio | 101,883.7 | tokio-udp | 908,270.5 | 8.9 |

### Linux aarch64

#### Linux aarch64 · 6 rdzeni

Reaktor zdarzeń: io_uring. Jednostka czasu: nanosekundy (ns); współczynnik przyspieszenia = mediana czasu wykonania konkurencji / mediana czasu wykonania hio.

| Scenariusz | Najszybsza implementacja hio | Mediana czasu wykonania hio | Najlepsza konkurencja | Mediana czasu wykonania konkurencji | Współczynnik przyspieszenia |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 19.8 | tokio-table | 20.3 | 1 |
| dns/codec_decode_reply_a4 | hio | 170.7 | hickory | 755.6 | 4.4 |
| dns/codec_encode_query | hio | 46.7 | hickory | 519.1 | 11.1 |
| dns/local_udp_query | hio | 123,057 | tokio-udp | 171,322.6 | 1.4 |
| dns/singleflight_64 | hio | 242,706.6 | tokio-udp | 2,855,029.7 | 11.8 |

#### Linux aarch64 · 1 rdzeń

Reaktor zdarzeń: epoll. Jednostka czasu: nanosekundy (ns); współczynnik przyspieszenia = mediana czasu wykonania konkurencji / mediana czasu wykonania hio.

| Scenariusz | Najszybsza implementacja hio | Mediana czasu wykonania hio | Najlepsza konkurencja | Mediana czasu wykonania konkurencji | Współczynnik przyspieszenia |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 100.3 | tokio-table | 92.4 | 0.9 |
| dns/codec_decode_reply_a4 | hio | 635.5 | hickory | 3,246.7 | 5.1 |
| dns/codec_encode_query | hio | 148.6 | hickory | 3,138.5 | 21.1 |
| dns/local_udp_query | hio | 133,455 | tokio-udp | 221,349.3 | 1.7 |
| dns/singleflight_64 | hio | 8,569,921.9 | tokio-udp | 12,823,975.7 | 1.5 |

### macOS aarch64

#### macOS aarch64 · 12 rdzeni

Reaktor zdarzeń: kqueue. Jednostka czasu: nanosekundy (ns); współczynnik przyspieszenia = mediana czasu wykonania konkurencji / mediana czasu wykonania hio.

| Scenariusz | Najszybsza implementacja hio | Mediana czasu wykonania hio | Najlepsza konkurencja | Mediana czasu wykonania konkurencji | Współczynnik przyspieszenia |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 14.9 | tokio-table | 5.7 | 0.4 |
| dns/codec_decode_reply_a4 | hio | 89.7 | hickory | 414.9 | 4.6 |
| dns/codec_encode_query | hio | 23.1 | hickory | 263.3 | 11.4 |
| dns/local_udp_query | hio | 34,104.4 | tokio-udp | 80,086.5 | 2.3 |
| dns/singleflight_64 | hio | 48,808.2 | tokio-udp | 5,427,783.5 | 111.2 |

#### macOS aarch64 · 12 rdzeni

Reaktor zdarzeń: kqueue. Jednostka czasu: nanosekundy (ns); współczynnik przyspieszenia = mediana czasu wykonania konkurencji / mediana czasu wykonania hio.

| Scenariusz | Najszybsza implementacja hio | Mediana czasu wykonania hio | Najlepsza konkurencja | Mediana czasu wykonania konkurencji | Współczynnik przyspieszenia |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 5.9 | tokio-table | 5.9 | 1 |
| dns/codec_decode_reply_a4 | hio | 91.4 | hickory | 317.6 | 3.5 |
| dns/codec_encode_query | hio | 22.9 | hickory | 299.8 | 13.1 |
| dns/local_udp_query | hio | 33,930.4 | tokio-udp | 86,822.4 | 2.6 |
| dns/singleflight_64 | hio | 49,473.9 | tokio-udp | 5,645,518 | 114.1 |

### Windows x86_64

#### Windows x86_64 · 8 rdzeni

Reaktor zdarzeń: iocp. Jednostka czasu: nanosekundy (ns); współczynnik przyspieszenia = mediana czasu wykonania konkurencji / mediana czasu wykonania hio.

| Scenariusz | Najszybsza implementacja hio | Mediana czasu wykonania hio | Najlepsza konkurencja | Mediana czasu wykonania konkurencji | Współczynnik przyspieszenia |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 12.1 | tokio-table | 11.3 | 0.9 |
| dns/codec_decode_reply_a4 | hio | 116.2 | hickory | 836.6 | 7.2 |
| dns/codec_encode_query | hio | 35.5 | hickory | 775.3 | 21.8 |
| dns/local_udp_query | hio | 123,934.8 | tokio-udp | 395,150.4 | 3.2 |
| dns/singleflight_64 | hio | 162,884.3 | tokio-udp | 18,282,933.3 | 112.2 |

### Windows aarch64

#### Windows aarch64 · 8 rdzeni

Reaktor zdarzeń: iocp. Jednostka czasu: nanosekundy (ns); współczynnik przyspieszenia = mediana czasu wykonania konkurencji / mediana czasu wykonania hio.

| Scenariusz | Najszybsza implementacja hio | Mediana czasu wykonania hio | Najlepsza konkurencja | Mediana czasu wykonania konkurencji | Współczynnik przyspieszenia |
| --- | --- | ---: | --- | ---: | ---: |
| dns/cache_hit | hio | 75.5 | tokio-table | 68 | 0.9 |
| dns/codec_decode_reply_a4 | hio | 646.4 | hickory | 4,316.8 | 6.7 |
| dns/codec_encode_query | hio | 162.2 | hickory | 6,058.8 | 37.4 |
| dns/local_udp_query | hio | 147,436.3 | tokio-udp | 398,433.3 | 2.7 |
| dns/singleflight_64 | hio | 575,268.9 | tokio-udp | 30,441,650 | 52.9 |
