### Linux x86_64

#### Linux x86_64 · 4 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 30.5 | crossfire | 38.2 | 1.3 |
| chan/mpmc16_b100 | hio-chan | 405.3 | crossfire | 277.3 | 0.7 |
| chan/mpmc16_unbounded | hio-chan | 42.5 | kanal | 55.8 | 1.3 |
| chan/mpmc2_b100 | hio-chan | 240.9 | crossfire | 207.8 | 0.9 |
| chan/mpmc2_unbounded | hio-chan | 74 | kanal | 37.6 | 0.5 |
| chan/mpmc4_b100 | hio-chan | 360.8 | kanal | 273.9 | 0.8 |
| chan/mpmc4_unbounded | hio-chan | 69.2 | kanal | 37.9 | 0.5 |
| chan/mpmc8_b100 | hio-chan | 375.3 | crossbeam | 297 | 0.8 |
| chan/mpmc8_unbounded | hio-chan | 49.2 | kanal | 38.2 | 0.8 |
| chan/mpsc1_b100 | hio-chan | 130.6 | crossfire | 75.5 | 0.6 |
| chan/mpsc1_unbounded | hio-chan | 66.8 | kanal | 31.5 | 0.5 |
| chan/mpsc16_b100 | hio-chan | 322.9 | crossfire | 231.5 | 0.7 |
| chan/mpsc16_unbounded | hio-chan | 14.3 | kanal | 34.1 | 2.4 |
| chan/mpsc2_b100 | hio-chan | 194.9 | crossfire | 173.7 | 0.9 |
| chan/mpsc2_unbounded | hio-chan | 20.5 | kanal | 31.9 | 1.6 |
| chan/mpsc4_b100 | hio-chan | 316.4 | crossfire | 199.8 | 0.6 |
| chan/mpsc4_unbounded | hio-chan | 12.8 | kanal | 32.4 | 2.5 |
| chan/mpsc8_b100 | hio-chan | 315.4 | crossfire | 197.1 | 0.6 |
| chan/mpsc8_unbounded | hio-chan | 12.2 | kanal | 36.8 | 3 |
| chan/multiplex4 | hio-chan | 39.3 | crossfire | 60.4 | 1.5 |
| chan/oneshot_rt | hio-chan | 344.8 | crossfire | 328.9 | 1 |
| chan/rt_mpmc4_b100 | hio-chan | 52.5 | kanal | 47.3 | 0.9 |
| chan/rt_mpsc4_b100 | hio-chan | 40.1 | kanal | 47.8 | 1.2 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 37.3 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 26.7 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 245.6 | kanal | 136.3 | 0.6 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 2,705 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 42.8 | kanal | 63 | 1.5 |
| chan/rt_oneshot | hio-chan | 126.9 | tokio | 360.2 | 2.8 |
| chan/rt_select4_rr | hio-chan | 75.1 | kanal | 64.2 | 0.9 |
| chan/rt_select4_typed_rr | hio-chan | 74.9 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 28.9 | crossfire | 37.6 | 1.3 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 31.1 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 15.1 | - | - | - |
| chan/rt_spsc_park | hio-chan | 151.6 | kanal | 118.7 | 0.8 |
| chan/rt_spsc_park_asym | hio-chan-asym | 2,328 | - | - | - |
| chan/select4_bias | hio-chan | 89.4 | crossfire | 81.5 | 0.9 |
| chan/select4_rand | hio-chan | 114.4 | crossfire | 101.8 | 0.9 |
| chan/select4_rr | hio-chan | 114.3 | crossfire | 92.3 | 0.8 |
| chan/spsc_b100 | hio-chan | 167.9 | crossfire | 84.8 | 0.5 |
| chan/spsc_one | hio-chan | 455.1 | crossbeam | 532.5 | 1.2 |
| chan/spsc_unbounded | hio-chan | 14.4 | kanal | 38.7 | 2.7 |
| chan/wg10k | hio-chan-inline | 89,488.4 | crossfire-inline | 144,870.5 | 1.6 |

#### Linux x86_64 · 8 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 31.9 | crossfire | 25 | 0.8 |
| chan/mpmc16_b100 | hio-chan | 230.3 | kanal | 178.1 | 0.8 |
| chan/mpmc16_unbounded | hio-chan | 62 | kanal | 30.1 | 0.5 |
| chan/mpmc2_b100 | hio-chan | 130.4 | crossfire | 71.2 | 0.5 |
| chan/mpmc2_unbounded | hio-chan | 60 | kanal | 21.5 | 0.4 |
| chan/mpmc4_b100 | hio-chan | 192.9 | crossfire | 119.9 | 0.6 |
| chan/mpmc4_unbounded | hio-chan | 58.2 | kanal | 21.7 | 0.4 |
| chan/mpmc8_b100 | hio-chan | 235.6 | crossbeam | 182 | 0.8 |
| chan/mpmc8_unbounded | hio-chan | 50.4 | kanal | 24.9 | 0.5 |
| chan/mpsc1_b100 | hio-chan | 205.7 | crossbeam | 41.8 | 0.2 |
| chan/mpsc1_unbounded | hio-chan | 30 | kanal | 19.1 | 0.6 |
| chan/mpsc16_b100 | hio-chan | 171.5 | crossfire | 139.9 | 0.8 |
| chan/mpsc16_unbounded | hio-chan | 65.6 | kanal | 24.8 | 0.4 |
| chan/mpsc2_b100 | hio-chan | 205.9 | crossbeam | 72.7 | 0.4 |
| chan/mpsc2_unbounded | hio-chan | 84.3 | kanal | 26.5 | 0.3 |
| chan/mpsc4_b100 | hio-chan | 156.1 | crossfire | 132 | 0.8 |
| chan/mpsc4_unbounded | hio-chan | 83.8 | crossfire | 20.2 | 0.2 |
| chan/mpsc8_b100 | hio-chan | 173.9 | crossfire | 178.6 | 1 |
| chan/mpsc8_unbounded | hio-chan | 71.1 | crossfire | 22.7 | 0.3 |
| chan/multiplex4 | hio-chan | 16.7 | crossfire | 26.4 | 1.6 |
| chan/oneshot_rt | hio-chan | 256.3 | crossfire | 229.7 | 0.9 |
| chan/rt_mpmc4_b100 | hio-chan | 39.2 | kanal | 32.9 | 0.8 |
| chan/rt_mpsc4_b100 | hio-chan | 34.9 | crossfire | 29.2 | 0.8 |
| chan/rt_multiplex4 | hio-chan | 35.1 | kanal | 46 | 1.3 |
| chan/rt_oneshot | hio-chan | 166.4 | tokio | 232.5 | 1.4 |
| chan/rt_select4_rr | hio-chan | 77.4 | kanal | 46.1 | 0.6 |
| chan/rt_spsc_b100 | hio-chan | 32.1 | crossfire | 25 | 0.8 |
| chan/select4_bias | hio-chan | 66.2 | crossfire | 98.9 | 1.5 |
| chan/select4_rand | hio-chan | 129.2 | crossfire | 86.1 | 0.7 |
| chan/select4_rr | hio-chan | 192.2 | crossfire | 128.3 | 0.7 |
| chan/spsc_b100 | hio-chan | 26 | crossfire | 34.4 | 1.3 |
| chan/spsc_one | hio-chan | 408 | crossbeam | 177.5 | 0.4 |
| chan/spsc_unbounded | hio-chan | 17.1 | kanal | 19.3 | 1.1 |
| chan/wg10k | hio-chan-inline | 55,191 | crossfire-inline | 57,493.3 | 1 |

#### Linux x86_64 · 8 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 26.4 | crossfire | 28.5 | 1.1 |
| chan/mpmc16_b100 | hio-chan | 96.6 | kanal | 143.1 | 1.5 |
| chan/mpmc16_unbounded | hio-chan | 35.7 | kanal | 43.3 | 1.2 |
| chan/mpmc2_b100 | hio-chan | 88 | crossfire | 45.6 | 0.5 |
| chan/mpmc2_unbounded | hio-chan | 45 | crossfire | 26.1 | 0.6 |
| chan/mpmc4_b100 | hio-chan | 74.5 | crossbeam | 106 | 1.4 |
| chan/mpmc4_unbounded | hio-chan | 36.8 | crossbeam | 31.9 | 0.9 |
| chan/mpmc8_b100 | hio-chan | 75.8 | crossfire | 96.7 | 1.3 |
| chan/mpmc8_unbounded | hio-chan | 35.1 | kanal | 36.4 | 1 |
| chan/mpsc1_b100 | hio-chan | 563.7 | crossbeam | 237.9 | 0.4 |
| chan/mpsc1_unbounded | hio-chan | 21.8 | crossfire | 38.1 | 1.7 |
| chan/mpsc16_b100 | hio-chan | 189 | crossfire | 166.9 | 0.9 |
| chan/mpsc16_unbounded | hio-chan | 13.5 | crossfire | 30.7 | 2.3 |
| chan/mpsc2_b100 | hio-chan | 133.3 | crossbeam | 295.2 | 2.2 |
| chan/mpsc2_unbounded | hio-chan | 18.1 | crossfire | 27 | 1.5 |
| chan/mpsc4_b100 | hio-chan | 178.1 | crossbeam | 131.2 | 0.7 |
| chan/mpsc4_unbounded | hio-chan | 16.3 | crossbeam | 29 | 1.8 |
| chan/mpsc8_b100 | hio-chan | 235.4 | crossbeam | 114.1 | 0.5 |
| chan/mpsc8_unbounded | hio-chan | 44.7 | crossbeam | 28.5 | 0.6 |
| chan/multiplex4 | hio-chan | 40.6 | crossfire | 111.8 | 2.8 |
| chan/oneshot_rt | hio-chan | 283.6 | crossfire | 269.4 | 0.9 |
| chan/rt_mpmc4_b100 | hio-chan | 34.4 | kanal | 41.9 | 1.2 |
| chan/rt_mpsc4_b100 | hio-chan | 28.3 | kanal | 37.8 | 1.3 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 31.2 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 22.5 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 228.9 | kanal | 96.8 | 0.4 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 2,500.6 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 33.4 | kanal | 63.3 | 1.9 |
| chan/rt_oneshot | hio-chan | 164.1 | tokio | 300.3 | 1.8 |
| chan/rt_select4_rr | hio-chan | 70.5 | kanal | 63.9 | 0.9 |
| chan/rt_select4_typed_rr | hio-chan | 78 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 25.4 | crossfire | 28.4 | 1.1 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 23.9 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 20.3 | - | - | - |
| chan/rt_spsc_park | hio-chan | 158.2 | kanal | 86.6 | 0.5 |
| chan/rt_spsc_park_asym | hio-chan-asym | 2,228.9 | - | - | - |
| chan/select4_bias | hio-chan | 162.3 | crossfire | 218.2 | 1.3 |
| chan/select4_rand | hio-chan | 230.8 | crossfire | 1,834.5 | 7.9 |
| chan/select4_rr | hio-chan | 373.8 | crossfire | 276.7 | 0.7 |
| chan/spsc_b100 | hio-chan | 380.6 | crossbeam | 808 | 2.1 |
| chan/spsc_one | hio-chan | 2,791.1 | kanal | 729.5 | 0.3 |
| chan/spsc_unbounded | hio-chan | 9.3 | crossfire | 28.6 | 3.1 |
| chan/wg10k | hio-chan-inline | 56,281.1 | crossfire-inline | 60,251 | 1.1 |

#### Linux x86_64 · 4 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 27.6 | crossfire | 22.7 | 0.8 |
| chan/mpmc16_b100 | hio-chan | 53.2 | crossfire | 20.6 | 0.4 |
| chan/mpmc16_unbounded | hio-chan | 18.6 | kanal | 31.3 | 1.7 |
| chan/mpmc2_b100 | hio-chan | 41.8 | crossfire | 18.4 | 0.4 |
| chan/mpmc2_unbounded | hio-chan | 16.7 | crossfire | 17.8 | 1.1 |
| chan/mpmc4_b100 | hio-chan | 51 | crossfire | 25 | 0.5 |
| chan/mpmc4_unbounded | hio-chan | 16.8 | kanal | 23 | 1.4 |
| chan/mpmc8_b100 | hio-chan | 50.4 | crossfire | 20.7 | 0.4 |
| chan/mpmc8_unbounded | hio-chan | 18.4 | kanal | 26.5 | 1.4 |
| chan/mpsc1_b100 | hio-chan | 57 | crossbeam | 25.2 | 0.4 |
| chan/mpsc1_unbounded | hio-chan | 28.7 | crossfire | 19.1 | 0.7 |
| chan/mpsc16_b100 | hio-chan | 321.4 | crossbeam | 26.5 | 0.1 |
| chan/mpsc16_unbounded | hio-chan | 23 | kanal | 23.2 | 1 |
| chan/mpsc2_b100 | hio-chan | 65.1 | crossbeam | 23 | 0.4 |
| chan/mpsc2_unbounded | hio-chan | 64.3 | crossfire | 18.7 | 0.3 |
| chan/mpsc4_b100 | hio-chan | 77.7 | crossbeam | 25.8 | 0.3 |
| chan/mpsc4_unbounded | hio-chan | 25.2 | crossfire | 19.1 | 0.8 |
| chan/mpsc8_b100 | hio-chan | 204.9 | crossbeam | 27.2 | 0.1 |
| chan/mpsc8_unbounded | hio-chan | 23.6 | crossbeam | 19.9 | 0.8 |
| chan/multiplex4 | hio-chan | 26.8 | crossfire | 15.4 | 0.6 |
| chan/oneshot_rt | hio-chan | 294.2 | crossfire | 282.3 | 1 |
| chan/rt_mpmc4_b100 | hio-chan | 37.2 | kanal | 31.7 | 0.9 |
| chan/rt_mpsc4_b100 | hio-chan | 32.8 | crossfire | 27 | 0.8 |
| chan/rt_multiplex4 | hio-chan | 32.1 | tokio | 77.9 | 2.4 |
| chan/rt_oneshot | hio-chan | 174.9 | tokio | 284 | 1.6 |
| chan/rt_select4_rr | hio-chan | 67.5 | kanal | 77.3 | 1.1 |
| chan/rt_spsc_b100 | hio-chan | 28.8 | crossfire | 23.2 | 0.8 |
| chan/select4_bias | hio-chan | 91.5 | crossfire | 75.6 | 0.8 |
| chan/select4_rand | hio-chan | 142.3 | crossfire | 34.3 | 0.2 |
| chan/select4_rr | hio-chan | 155.2 | crossfire | 24.7 | 0.2 |
| chan/spsc_b100 | hio-chan | 16.2 | crossbeam | 26.2 | 1.6 |
| chan/spsc_one | hio-chan | 111.7 | kanal | 110.4 | 1 |
| chan/spsc_unbounded | hio-chan | 15.2 | kanal | 20.5 | 1.4 |
| chan/wg10k | hio-chan-inline | 52,400.2 | crossfire-inline | 55,482.8 | 1.1 |

#### Linux x86_64 · 8 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 24.3 | crossfire | 24.2 | 1 |
| chan/mpmc16_b100 | hio-chan | 219.8 | kanal | 184.1 | 0.8 |
| chan/mpmc16_unbounded | hio-chan | 19 | crossbeam | 35 | 1.8 |
| chan/mpmc2_b100 | hio-chan | 121.1 | crossfire | 73.1 | 0.6 |
| chan/mpmc2_unbounded | hio-chan | 75 | kanal | 21.7 | 0.3 |
| chan/mpmc4_b100 | hio-chan | 171.6 | crossfire | 144.4 | 0.8 |
| chan/mpmc4_unbounded | hio-chan | 52.8 | kanal | 24.6 | 0.5 |
| chan/mpmc8_b100 | hio-chan | 223.3 | kanal | 183.8 | 0.8 |
| chan/mpmc8_unbounded | hio-chan | 28 | kanal | 26.9 | 1 |
| chan/mpsc1_b100 | hio-chan | 200.1 | crossbeam | 35.3 | 0.2 |
| chan/mpsc1_unbounded | hio-chan | 26 | kanal | 21.1 | 0.8 |
| chan/mpsc16_b100 | hio-chan | 169.4 | crossbeam | 215.8 | 1.3 |
| chan/mpsc16_unbounded | hio-chan | 9.7 | kanal | 25 | 2.6 |
| chan/mpsc2_b100 | hio-chan | 205.5 | crossbeam | 76.2 | 0.4 |
| chan/mpsc2_unbounded | hio-chan | 9.8 | kanal | 20 | 2 |
| chan/mpsc4_b100 | hio-chan | 155.9 | crossfire | 145.2 | 0.9 |
| chan/mpsc4_unbounded | hio-chan | 8.7 | crossfire | 22.9 | 2.6 |
| chan/mpsc8_b100 | hio-chan | 167.2 | crossfire | 207.8 | 1.2 |
| chan/mpsc8_unbounded | hio-chan | 8.6 | crossfire | 23.2 | 2.7 |
| chan/multiplex4 | hio-chan | 26.6 | crossfire | 20.8 | 0.8 |
| chan/oneshot_rt | hio-chan | 236.9 | crossfire | 218.6 | 0.9 |
| chan/rt_mpmc4_b100 | hio-chan | 32.2 | kanal | 32.6 | 1 |
| chan/rt_mpsc4_b100 | hio-chan | 25.3 | kanal | 27.6 | 1.1 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 25.5 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 16.8 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 168.1 | kanal | 77.3 | 0.5 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 711.9 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 25.6 | kanal | 46 | 1.8 |
| chan/rt_oneshot | hio-chan | 118.5 | tokio | 237.6 | 2 |
| chan/rt_select4_rr | hio-chan | 56 | kanal | 47.6 | 0.8 |
| chan/rt_select4_typed_rr | hio-chan | 61.5 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 20.6 | crossfire | 24.7 | 1.2 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 20.2 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 14.2 | - | - | - |
| chan/rt_spsc_park | hio-chan | 133.5 | kanal | 68 | 0.5 |
| chan/rt_spsc_park_asym | hio-chan-asym | 653.7 | - | - | - |
| chan/select4_bias | hio-chan | 65.9 | crossfire | 131.6 | 2 |
| chan/select4_rand | hio-chan | 154.6 | crossfire | 107.4 | 0.7 |
| chan/select4_rr | hio-chan | 136.1 | crossfire | 126.3 | 0.9 |
| chan/spsc_b100 | hio-chan | 33.7 | crossbeam | 47.3 | 1.4 |
| chan/spsc_one | hio-chan | 432 | crossbeam | 200.5 | 0.5 |
| chan/spsc_unbounded | hio-chan | 16.9 | kanal | 20.5 | 1.2 |
| chan/wg10k | hio-chan-inline | 55,079.7 | crossfire-inline | 57,539.6 | 1 |

### Linux aarch64

#### Linux aarch64 · 6 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 30.3 | crossfire | 37.6 | 1.2 |
| chan/mpmc16_b100 | hio-chan | 90 | crossbeam | 111.9 | 1.2 |
| chan/mpmc16_unbounded | hio-chan | 24.1 | crossbeam | 40.7 | 1.7 |
| chan/mpmc2_b100 | hio-chan | 125.8 | crossfire | 107.4 | 0.9 |
| chan/mpmc2_unbounded | hio-chan | 41.9 | crossfire | 36.1 | 0.9 |
| chan/mpmc4_b100 | hio-chan | 90.5 | crossbeam | 119.3 | 1.3 |
| chan/mpmc4_unbounded | hio-chan | 31.2 | crossfire | 36.5 | 1.2 |
| chan/mpmc8_b100 | hio-chan | 103.4 | crossbeam | 134.9 | 1.3 |
| chan/mpmc8_unbounded | hio-chan | 24 | crossbeam | 43.2 | 1.8 |
| chan/mpsc1_b100 | hio-chan | 89.5 | crossbeam | 114.3 | 1.3 |
| chan/mpsc1_unbounded | hio-chan | 28.8 | crossbeam | 47 | 1.6 |
| chan/mpsc16_b100 | hio-chan | 114.6 | crossbeam | 219.8 | 1.9 |
| chan/mpsc16_unbounded | hio-chan | 10.9 | crossbeam | 40.5 | 3.7 |
| chan/mpsc2_b100 | hio-chan | 75.9 | crossbeam | 145.6 | 1.9 |
| chan/mpsc2_unbounded | hio-chan | 21.3 | crossbeam | 35 | 1.6 |
| chan/mpsc4_b100 | hio-chan | 101.1 | crossbeam | 196.4 | 1.9 |
| chan/mpsc4_unbounded | hio-chan | 12.8 | crossfire | 34.6 | 2.7 |
| chan/mpsc8_b100 | hio-chan | 110.9 | crossbeam | 217.4 | 2 |
| chan/mpsc8_unbounded | hio-chan | 12 | crossbeam | 37.4 | 3.1 |
| chan/multiplex4 | hio-chan | 46.9 | crossfire | 27.1 | 0.6 |
| chan/oneshot_rt | hio-chan | 417.6 | crossfire | 412.1 | 1 |
| chan/rt_mpmc4_b100 | hio-chan | 44.2 | kanal | 51.1 | 1.2 |
| chan/rt_mpsc4_b100 | hio-chan | 36.4 | crossfire | 46.3 | 1.3 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 36.3 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 39.4 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 207.8 | kanal | 137.1 | 0.7 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 1,727.9 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 40.1 | kanal | 69.9 | 1.7 |
| chan/rt_oneshot | hio-chan | 173.9 | tokio | 461 | 2.7 |
| chan/rt_select4_rr | hio-chan | 71.3 | kanal | 77.6 | 1.1 |
| chan/rt_select4_typed_rr | hio-chan | 73.9 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 30 | crossfire | 38.7 | 1.3 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 29.6 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 27.8 | - | - | - |
| chan/rt_spsc_park | hio-chan | 163.8 | kanal | 130.4 | 0.8 |
| chan/rt_spsc_park_asym | hio-chan-asym | 1,536.2 | - | - | - |
| chan/select4_bias | hio-chan | 72.3 | crossfire | 172.4 | 2.4 |
| chan/select4_rand | hio-chan | 110.6 | crossfire | 86.4 | 0.8 |
| chan/select4_rr | hio-chan | 112.7 | crossfire | 92.5 | 0.8 |
| chan/spsc_b100 | hio-chan | 110.4 | crossbeam | 101.8 | 0.9 |
| chan/spsc_one | hio-chan | 596.8 | kanal | 1,206.1 | 2 |
| chan/spsc_unbounded | hio-chan | 41.4 | crossfire | 47.6 | 1.1 |
| chan/wg10k | hio-chan-inline | 80,107.1 | crossfire-inline | 98,688 | 1.2 |

#### Linux aarch64 · 1 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 302.6 | crossfire | 191.7 | 0.6 |
| chan/mpmc16_b100 | hio-chan | 4,072.8 | flume | 2,707.8 | 0.7 |
| chan/mpmc16_unbounded | hio-chan | 348.5 | flume | 162.2 | 0.5 |
| chan/mpmc2_b100 | hio-chan | 422.4 | kanal | 340.7 | 0.8 |
| chan/mpmc2_unbounded | hio-chan | 311.5 | flume | 190.2 | 0.6 |
| chan/mpmc4_b100 | hio-chan | 462.5 | kanal | 390.1 | 0.8 |
| chan/mpmc4_unbounded | hio-chan | 244 | flume | 165.3 | 0.7 |
| chan/mpmc8_b100 | hio-chan | 584.2 | crossfire | 617.3 | 1.1 |
| chan/mpmc8_unbounded | hio-chan | 431.4 | flume | 170.4 | 0.4 |
| chan/mpsc1_b100 | hio-chan | 2,072.2 | kanal | 291.2 | 0.1 |
| chan/mpsc1_unbounded | hio-chan | 217 | kanal | 153 | 0.7 |
| chan/mpsc16_b100 | hio-chan | 104,891.6 | kanal | 44,348.6 | 0.4 |
| chan/mpsc16_unbounded | hio-chan | 223.1 | kanal | 149.9 | 0.7 |
| chan/mpsc2_b100 | hio-chan | 2,751.6 | kanal | 566.6 | 0.2 |
| chan/mpsc2_unbounded | hio-chan | 214.4 | kanal | 144.8 | 0.7 |
| chan/mpsc4_b100 | hio-chan | 8,112.6 | kanal | 1,511.1 | 0.2 |
| chan/mpsc4_unbounded | hio-chan | 216.2 | kanal | 142.9 | 0.7 |
| chan/mpsc8_b100 | hio-chan | 17,256 | kanal | 9,747.7 | 0.6 |
| chan/mpsc8_unbounded | hio-chan | 228.4 | kanal | 144.6 | 0.6 |
| chan/multiplex4 | hio-chan | 3,824.9 | crossfire | 2,163.7 | 0.6 |
| chan/oneshot_rt | hio-chan | 2,785.8 | crossfire | 2,438.1 | 0.9 |
| chan/rt_mpmc4_b100 | hio-chan | 286.7 | kanal | 318.3 | 1.1 |
| chan/rt_mpsc4_b100 | hio-chan | 346.2 | crossfire | 291 | 0.8 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 311.5 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 262.3 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 1,842.4 | kanal | 799 | 0.4 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 1,690.7 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 261.2 | tokio | 650.5 | 2.5 |
| chan/rt_oneshot | hio-chan | 1,322.3 | tokio | 2,629.1 | 2 |
| chan/rt_select4_rr | hio-chan | 515 | tokio | 650.8 | 1.3 |
| chan/rt_select4_typed_rr | hio-chan | 517.3 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 286 | crossfire | 191.4 | 0.7 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 243.5 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 202.8 | - | - | - |
| chan/rt_spsc_park | hio-chan | 1,465 | kanal | 719.8 | 0.5 |
| chan/rt_spsc_park_asym | hio-chan-asym | 1,425.2 | - | - | - |
| chan/select4_bias | hio-chan | 4,105.6 | crossfire | 1,446.3 | 0.4 |
| chan/select4_rand | hio-chan | 3,301.2 | crossfire | 3,927 | 1.2 |
| chan/select4_rr | hio-chan | 3,874.6 | crossfire | 5,364.2 | 1.4 |
| chan/spsc_b100 | hio-chan | 258 | crossfire | 237.4 | 0.9 |
| chan/spsc_one | hio-chan | 15,547.1 | kanal | 4,690.5 | 0.3 |
| chan/spsc_unbounded | hio-chan | 119.1 | kanal | 156.5 | 1.3 |
| chan/wg10k | hio-chan-inline | 232,197.5 | crossfire-inline | 296,100.4 | 1.3 |

### macOS aarch64

#### macOS aarch64 · 12 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 16.4 | crossfire | 14 | 0.8 |
| chan/mpmc16_b100 | hio-chan | 72.9 | crossbeam | 41 | 0.6 |
| chan/mpmc16_unbounded | hio-chan | 35.9 | crossbeam | 19.4 | 0.5 |
| chan/mpmc2_b100 | hio-chan | 24.8 | crossbeam | 26.2 | 1.1 |
| chan/mpmc2_unbounded | hio-chan | 15.2 | crossbeam | 10.1 | 0.7 |
| chan/mpmc4_b100 | hio-chan | 40.7 | crossbeam | 67.8 | 1.7 |
| chan/mpmc4_unbounded | hio-chan | 17.4 | crossbeam | 12.7 | 0.7 |
| chan/mpmc8_b100 | hio-chan | 62.7 | crossbeam | 39.9 | 0.6 |
| chan/mpmc8_unbounded | hio-chan | 21.6 | crossbeam | 17 | 0.8 |
| chan/mpsc1_b100 | hio-chan | 44.7 | crossbeam | 27 | 0.6 |
| chan/mpsc1_unbounded | hio-chan | 13.4 | crossfire | 9 | 0.7 |
| chan/mpsc16_b100 | hio-chan | 86.4 | crossbeam | 87.7 | 1 |
| chan/mpsc16_unbounded | hio-chan | 76.7 | crossfire | 24.7 | 0.3 |
| chan/mpsc2_b100 | hio-chan | 51.7 | crossbeam | 39.6 | 0.8 |
| chan/mpsc2_unbounded | hio-chan | 37.6 | crossbeam | 9.9 | 0.3 |
| chan/mpsc4_b100 | hio-chan | 84.7 | crossbeam | 76.7 | 0.9 |
| chan/mpsc4_unbounded | hio-chan | 37.9 | kanal | 10.7 | 0.3 |
| chan/mpsc8_b100 | hio-chan | 106.6 | crossbeam | 120.1 | 1.1 |
| chan/mpsc8_unbounded | hio-chan | 62.7 | kanal | 24.3 | 0.4 |
| chan/multiplex4 | hio-chan | 12.3 | crossfire | 6.9 | 0.6 |
| chan/oneshot_rt | hio-chan | 584 | tokio | 575.9 | 1 |
| chan/rt_mpmc4_b100 | hio-chan | 17.4 | kanal | 33.7 | 1.9 |
| chan/rt_mpsc4_b100 | hio-chan | 14 | crossfire | 21.6 | 1.5 |
| chan/rt_multiplex4 | hio-chan | 17.5 | kanal | 30.1 | 1.7 |
| chan/rt_oneshot | hio-chan | 71.6 | tokio | 567.9 | 7.9 |
| chan/rt_select4_rr | hio-chan | 32.2 | kanal | 30.3 | 0.9 |
| chan/rt_spsc_b100 | hio-chan | 10.7 | crossfire | 13.8 | 1.3 |
| chan/select4_bias | hio-chan | 38.5 | crossfire | 39.7 | 1 |
| chan/select4_rand | hio-chan | 135.6 | crossfire | 37.6 | 0.3 |
| chan/select4_rr | hio-chan | 67 | crossfire | 52.8 | 0.8 |
| chan/spsc_b100 | hio-chan | 16.1 | crossfire | 12.5 | 0.8 |
| chan/spsc_one | hio-chan | 69.1 | crossfire | 98 | 1.4 |
| chan/spsc_unbounded | hio-chan | 7.6 | crossbeam | 9.2 | 1.2 |
| chan/wg10k | hio-chan-inline | 36,190.3 | crossfire-inline | 35,673.5 | 1 |

#### macOS aarch64 · 12 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 12.5 | crossfire | 14 | 1.1 |
| chan/mpmc16_b100 | hio-chan | 70.4 | crossbeam | 45.2 | 0.6 |
| chan/mpmc16_unbounded | hio-chan | 10.7 | crossbeam | 22.8 | 2.1 |
| chan/mpmc2_b100 | hio-chan | 40.1 | crossbeam | 41.7 | 1 |
| chan/mpmc2_unbounded | hio-chan | 19.2 | crossbeam | 11.7 | 0.6 |
| chan/mpmc4_b100 | hio-chan | 53.9 | crossbeam | 60.6 | 1.1 |
| chan/mpmc4_unbounded | hio-chan | 16.3 | crossbeam | 13.7 | 0.8 |
| chan/mpmc8_b100 | hio-chan | 60.7 | crossbeam | 42.6 | 0.7 |
| chan/mpmc8_unbounded | hio-chan | 11.2 | crossbeam | 19.4 | 1.7 |
| chan/mpsc1_b100 | hio-chan | 16.7 | crossbeam | 31.5 | 1.9 |
| chan/mpsc1_unbounded | hio-chan | 11 | crossfire | 10.4 | 0.9 |
| chan/mpsc16_b100 | hio-chan | 70.5 | crossbeam | 97.3 | 1.4 |
| chan/mpsc16_unbounded | hio-chan | 3.4 | kanal | 10.9 | 3.2 |
| chan/mpsc2_b100 | hio-chan | 20.6 | crossbeam | 40.9 | 2 |
| chan/mpsc2_unbounded | hio-chan | 4.4 | kanal | 10.5 | 2.4 |
| chan/mpsc4_b100 | hio-chan | 26.6 | crossbeam | 80.1 | 3 |
| chan/mpsc4_unbounded | hio-chan | 3.9 | kanal | 10.5 | 2.7 |
| chan/mpsc8_b100 | hio-chan | 36 | crossbeam | 118 | 3.3 |
| chan/mpsc8_unbounded | hio-chan | 4.2 | kanal | 10.7 | 2.6 |
| chan/multiplex4 | hio-chan | 18.8 | crossfire | 8.1 | 0.4 |
| chan/oneshot_rt | hio-chan | 530.4 | tokio | 536.5 | 1 |
| chan/rt_mpmc4_b100 | hio-chan | 15.4 | kanal | 32.7 | 2.1 |
| chan/rt_mpsc4_b100 | hio-chan | 11.9 | crossfire | 23.4 | 2 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 12 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 11.9 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 71.2 | kanal | 207.8 | 2.9 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 71.5 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 10 | kanal | 31 | 3.1 |
| chan/rt_oneshot | hio-chan | 59.2 | tokio | 548.1 | 9.3 |
| chan/rt_select4_rr | hio-chan | 21.7 | kanal | 30.3 | 1.4 |
| chan/rt_select4_typed_rr | hio-chan | 22.4 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 7.6 | crossfire | 14 | 1.8 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 7.8 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 7.5 | - | - | - |
| chan/rt_spsc_park | hio-chan | 65.1 | kanal | 181.4 | 2.8 |
| chan/rt_spsc_park_asym | hio-chan-asym | 64.7 | - | - | - |
| chan/select4_bias | hio-chan | 32 | crossfire | 52.3 | 1.6 |
| chan/select4_rand | hio-chan | 53.7 | crossfire | 43.8 | 0.8 |
| chan/select4_rr | hio-chan | 55.3 | crossfire | 52.2 | 0.9 |
| chan/spsc_b100 | hio-chan | 25.7 | crossfire | 14.7 | 0.6 |
| chan/spsc_one | hio-chan | 83.4 | crossfire | 117.8 | 1.4 |
| chan/spsc_unbounded | hio-chan | 10 | crossfire | 10.4 | 1 |
| chan/wg10k | hio-chan-inline | 37,965.9 | crossfire-inline | 38,001.1 | 1 |

### Windows x86_64

#### Windows x86_64 · 8 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 23.7 | crossfire | 30.7 | 1.3 |
| chan/mpmc16_b100 | hio-chan | 34.9 | crossfire | 34.8 | 1 |
| chan/mpmc16_unbounded | hio-chan | 14.6 | crossbeam | 33.8 | 2.3 |
| chan/mpmc2_b100 | hio-chan | 35 | crossfire | 25.8 | 0.7 |
| chan/mpmc2_unbounded | hio-chan | 31 | kanal | 28.1 | 0.9 |
| chan/mpmc4_b100 | hio-chan | 35.3 | crossfire | 32.3 | 0.9 |
| chan/mpmc4_unbounded | hio-chan | 21.7 | kanal | 26.7 | 1.2 |
| chan/mpmc8_b100 | hio-chan | 33 | crossfire | 34.5 | 1 |
| chan/mpmc8_unbounded | hio-chan | 17.4 | crossbeam | 34.3 | 2 |
| chan/mpsc1_b100 | hio-chan | 36.9 | crossfire | 16.9 | 0.5 |
| chan/mpsc1_unbounded | hio-chan | 27 | kanal | 27.5 | 1 |
| chan/mpsc16_b100 | hio-chan | 43.8 | crossfire | 52 | 1.2 |
| chan/mpsc16_unbounded | hio-chan | 13.8 | kanal | 29.3 | 2.1 |
| chan/mpsc2_b100 | hio-chan | 38 | crossfire | 21.3 | 0.6 |
| chan/mpsc2_unbounded | hio-chan | 9.7 | kanal | 25.7 | 2.6 |
| chan/mpsc4_b100 | hio-chan | 41.6 | crossfire | 36.5 | 0.9 |
| chan/mpsc4_unbounded | hio-chan | 11.6 | kanal | 27.2 | 2.3 |
| chan/mpsc8_b100 | hio-chan | 42.3 | crossbeam | 46.2 | 1.1 |
| chan/mpsc8_unbounded | hio-chan | 14 | kanal | 26.3 | 1.9 |
| chan/multiplex4 | hio-chan | 25.2 | crossfire | 20.9 | 0.8 |
| chan/oneshot_rt | hio-chan | 484.8 | crossfire | 388.4 | 0.8 |
| chan/rt_mpmc4_b100 | hio-chan | 35.3 | kanal | 39.1 | 1.1 |
| chan/rt_mpsc4_b100 | hio-chan | 29.2 | kanal | 36.1 | 1.2 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 26.7 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 19.9 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 176.6 | kanal | 122.2 | 0.7 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 515.7 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 32.7 | kanal | 95.3 | 2.9 |
| chan/rt_oneshot | hio-chan | 160.3 | tokio | 431.4 | 2.7 |
| chan/rt_select4_rr | hio-chan | 54.2 | kanal | 94.5 | 1.7 |
| chan/rt_select4_typed_rr | hio-chan | 59.8 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 23.4 | crossfire | 31.8 | 1.4 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 21.6 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 15.4 | - | - | - |
| chan/rt_spsc_park | hio-chan | 138.1 | kanal | 103.7 | 0.8 |
| chan/rt_spsc_park_asym | hio-chan-asym | 471.8 | - | - | - |
| chan/select4_bias | hio-chan | 56.6 | crossfire | 64.6 | 1.1 |
| chan/select4_rand | hio-chan | 88.4 | crossfire | 59.6 | 0.7 |
| chan/select4_rr | hio-chan | 73 | crossfire | 56.3 | 0.8 |
| chan/spsc_b100 | hio-chan | 29.4 | crossfire | 17.7 | 0.6 |
| chan/spsc_one | hio-chan | 105.3 | kanal | 110 | 1 |
| chan/spsc_unbounded | hio-chan | 3.5 | kanal | 24.1 | 6.9 |
| chan/wg10k | hio-chan-inline | 64,422.6 | crossfire-inline | 98,397.1 | 1.5 |

### Windows aarch64

#### Windows aarch64 · 8 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 199.6 | crossfire | 136.2 | 0.7 |
| chan/mpmc16_b100 | hio-chan | 77.1 | crossbeam | 99.1 | 1.3 |
| chan/mpmc16_unbounded | hio-chan | 80.4 | crossbeam | 92.2 | 1.1 |
| chan/mpmc2_b100 | hio-chan | 71.8 | crossfire | 76.8 | 1.1 |
| chan/mpmc2_unbounded | hio-chan | 81.3 | crossfire | 81.5 | 1 |
| chan/mpmc4_b100 | hio-chan | 75.8 | crossfire | 75.9 | 1 |
| chan/mpmc4_unbounded | hio-chan | 97.7 | crossfire | 88.7 | 0.9 |
| chan/mpmc8_b100 | hio-chan | 76.4 | crossfire | 75.5 | 1 |
| chan/mpmc8_unbounded | hio-chan | 79.9 | crossbeam | 92.5 | 1.2 |
| chan/mpsc1_b100 | hio-chan | 136.1 | std | 91.6 | 0.7 |
| chan/mpsc1_unbounded | hio-chan | 76.7 | crossfire | 81.5 | 1.1 |
| chan/mpsc16_b100 | hio-chan | 135.8 | crossbeam | 121.4 | 0.9 |
| chan/mpsc16_unbounded | hio-chan | 89.8 | crossbeam | 94.3 | 1 |
| chan/mpsc2_b100 | hio-chan | 132 | crossbeam | 114.8 | 0.9 |
| chan/mpsc2_unbounded | hio-chan | 56.4 | crossfire | 83.5 | 1.5 |
| chan/mpsc4_b100 | hio-chan | 134.2 | crossbeam | 109.6 | 0.8 |
| chan/mpsc4_unbounded | hio-chan | 90.2 | crossbeam | 91.9 | 1 |
| chan/mpsc8_b100 | hio-chan | 133.4 | crossbeam | 116.4 | 0.9 |
| chan/mpsc8_unbounded | hio-chan | 87.7 | crossbeam | 94.7 | 1.1 |
| chan/multiplex4 | hio-chan | 63.9 | crossfire | 48.2 | 0.8 |
| chan/oneshot_rt | hio-chan | 2,510.9 | crossfire | 2,380.9 | 0.9 |
| chan/rt_mpmc4_b100 | hio-chan | 188.5 | kanal | 203.9 | 1.1 |
| chan/rt_mpsc4_b100 | hio-chan | 225.4 | kanal | 193.6 | 0.9 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 165.1 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 153.3 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 1,070.1 | kanal | 576.4 | 0.5 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 3,479 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 159.1 | tokio | 468.5 | 2.9 |
| chan/rt_oneshot | hio-chan | 1,132 | tokio | 2,432.7 | 2.1 |
| chan/rt_select4_rr | hio-chan | 348 | tokio | 466.4 | 1.3 |
| chan/rt_select4_typed_rr | hio-chan | 353.4 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 186.5 | crossfire | 136 | 0.7 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 128.8 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 118.4 | - | - | - |
| chan/rt_spsc_park | hio-chan | 879.6 | kanal | 515 | 0.6 |
| chan/rt_spsc_park_asym | hio-chan-asym | 3,285.6 | - | - | - |
| chan/select4_bias | hio-chan | 157 | crossfire | 119.2 | 0.8 |
| chan/select4_rand | hio-chan | 171.9 | crossfire | 111.7 | 0.6 |
| chan/select4_rr | hio-chan | 146.1 | crossfire | 96.3 | 0.7 |
| chan/spsc_b100 | hio-chan | 72.9 | std | 89.8 | 1.2 |
| chan/spsc_one | hio-chan | 145 | crossfire | 256 | 1.8 |
| chan/spsc_unbounded | hio-chan | 47.8 | crossfire | 72.5 | 1.5 |
| chan/wg10k | hio-chan-inline | 150,623.8 | crossfire-inline | 202,919 | 1.3 |
