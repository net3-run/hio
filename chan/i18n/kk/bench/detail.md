### Linux x86_64

#### Linux x86_64 · 4 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 29.2 | crossfire | 38.2 | 1.3 |
| chan/mpmc16_b100 | hio-chan | 369.1 | crossfire | 268.5 | 0.7 |
| chan/mpmc16_unbounded | hio-chan | 43.9 | kanal | 45.3 | 1 |
| chan/mpmc2_b100 | hio-chan | 254.7 | crossfire | 214.1 | 0.8 |
| chan/mpmc2_unbounded | hio-chan | 77.4 | kanal | 31.6 | 0.4 |
| chan/mpmc4_b100 | hio-chan | 320.9 | crossfire | 261.3 | 0.8 |
| chan/mpmc4_unbounded | hio-chan | 58.4 | kanal | 33.2 | 0.6 |
| chan/mpmc8_b100 | hio-chan | 361.2 | crossfire | 265.3 | 0.7 |
| chan/mpmc8_unbounded | hio-chan | 50.1 | kanal | 36.2 | 0.7 |
| chan/mpsc1_b100 | hio-chan | 113.4 | crossfire | 91.3 | 0.8 |
| chan/mpsc1_unbounded | hio-chan | 76.8 | kanal | 33.1 | 0.4 |
| chan/mpsc16_b100 | hio-chan | 346 | crossfire | 73.7 | 0.2 |
| chan/mpsc16_unbounded | hio-chan | 14.1 | kanal | 36.7 | 2.6 |
| chan/mpsc2_b100 | hio-chan | 183.6 | crossfire | 160.5 | 0.9 |
| chan/mpsc2_unbounded | hio-chan | 33.3 | kanal | 32.8 | 1 |
| chan/mpsc4_b100 | hio-chan | 292.6 | crossfire | 171.8 | 0.6 |
| chan/mpsc4_unbounded | hio-chan | 12.1 | kanal | 32.2 | 2.7 |
| chan/mpsc8_b100 | hio-chan | 346.2 | crossfire | 187.1 | 0.5 |
| chan/mpsc8_unbounded | hio-chan | 12.6 | kanal | 32.6 | 2.6 |
| chan/multiplex4 | hio-chan | 41.8 | crossfire | 53.3 | 1.3 |
| chan/oneshot_rt | hio-chan | 340.2 | crossfire | 317.2 | 0.9 |
| chan/rt_mpmc4_b100 | hio-chan | 48.4 | kanal | 47.5 | 1 |
| chan/rt_mpsc4_b100 | hio-chan | 37.8 | kanal | 46.5 | 1.2 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 40.5 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 28.2 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 238.7 | kanal | 139.5 | 0.6 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 2,254.2 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 42.8 | kanal | 65.5 | 1.5 |
| chan/rt_oneshot | hio-chan | 127.9 | tokio | 347.5 | 2.7 |
| chan/rt_select4_rr | hio-chan | 72.4 | kanal | 65.8 | 0.9 |
| chan/rt_select4_typed_rr | hio-chan | 73.5 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 28.2 | kanal | 43.7 | 1.5 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 29.5 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 14.4 | - | - | - |
| chan/rt_spsc_park | hio-chan | 157.1 | kanal | 123.3 | 0.8 |
| chan/rt_spsc_park_asym | hio-chan-asym | 2,200.9 | - | - | - |
| chan/select4_bias | hio-chan | 84 | crossfire | 104.7 | 1.2 |
| chan/select4_rand | hio-chan | 113.2 | crossfire | 129.5 | 1.1 |
| chan/select4_rr | hio-chan | 121.5 | crossfire | 95.2 | 0.8 |
| chan/spsc_b100 | hio-chan | 110.8 | crossfire | 89.8 | 0.8 |
| chan/spsc_one | hio-chan | 396 | crossfire | 518.5 | 1.3 |
| chan/spsc_unbounded | hio-chan | 14.2 | kanal | 34.1 | 2.4 |
| chan/wg10k | hio-chan-inline | 91,442.9 | crossfire-inline | 142,823.3 | 1.6 |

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
| chan/async_spsc_b100 | hio-chan | 23.9 | kanal | 36.7 | 1.5 |
| chan/mpmc16_b100 | hio-chan | 126.5 | crossbeam | 188.7 | 1.5 |
| chan/mpmc16_unbounded | hio-chan | 27.4 | crossfire | 34.8 | 1.3 |
| chan/mpmc2_b100 | hio-chan | 74.8 | crossfire | 62.8 | 0.8 |
| chan/mpmc2_unbounded | hio-chan | 49.3 | kanal | 34 | 0.7 |
| chan/mpmc4_b100 | hio-chan | 50.5 | crossbeam | 102.4 | 2 |
| chan/mpmc4_unbounded | hio-chan | 32.5 | crossfire | 40 | 1.2 |
| chan/mpmc8_b100 | hio-chan | 113 | kanal | 155.5 | 1.4 |
| chan/mpmc8_unbounded | hio-chan | 31.5 | kanal | 41.8 | 1.3 |
| chan/mpsc1_b100 | hio-chan | 517.7 | crossbeam | 292.4 | 0.6 |
| chan/mpsc1_unbounded | hio-chan | 25.4 | std | 29.2 | 1.2 |
| chan/mpsc16_b100 | hio-chan | 151.2 | crossbeam | 131.6 | 0.9 |
| chan/mpsc16_unbounded | hio-chan | 14.6 | kanal | 29 | 2 |
| chan/mpsc2_b100 | hio-chan | 594.3 | crossbeam | 185.4 | 0.3 |
| chan/mpsc2_unbounded | hio-chan | 11.6 | crossbeam | 28.3 | 2.4 |
| chan/mpsc4_b100 | hio-chan | 196 | crossbeam | 108 | 0.6 |
| chan/mpsc4_unbounded | hio-chan | 11.9 | crossbeam | 27.3 | 2.3 |
| chan/mpsc8_b100 | hio-chan | 128.9 | crossbeam | 133 | 1 |
| chan/mpsc8_unbounded | hio-chan | 11.8 | crossfire | 29.1 | 2.5 |
| chan/multiplex4 | hio-chan | 36.5 | crossfire | 77.9 | 2.1 |
| chan/oneshot_rt | hio-chan | 288.3 | crossfire | 250.9 | 0.9 |
| chan/rt_mpmc4_b100 | hio-chan | 32.3 | kanal | 40.4 | 1.3 |
| chan/rt_mpsc4_b100 | hio-chan | 28 | crossfire | 38.8 | 1.4 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 27 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 22.2 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 223.9 | kanal | 96.5 | 0.4 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 2,168.9 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 34.5 | kanal | 58.7 | 1.7 |
| chan/rt_oneshot | hio-chan | 159.8 | tokio | 278.8 | 1.7 |
| chan/rt_select4_rr | hio-chan | 73.2 | kanal | 59.9 | 0.8 |
| chan/rt_select4_typed_rr | hio-chan | 72.7 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 23.3 | crossfire | 35.6 | 1.5 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 24.1 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 19.6 | - | - | - |
| chan/rt_spsc_park | hio-chan | 171.9 | kanal | 87.3 | 0.5 |
| chan/rt_spsc_park_asym | hio-chan-asym | 1,750 | - | - | - |
| chan/select4_bias | hio-chan | 229.7 | crossfire | 287.2 | 1.3 |
| chan/select4_rand | hio-chan | 328.5 | crossfire | 163.3 | 0.5 |
| chan/select4_rr | hio-chan | 130.3 | crossfire | 376 | 2.9 |
| chan/spsc_b100 | hio-chan | 2,175.9 | crossbeam | 217.9 | 0.1 |
| chan/spsc_one | hio-chan | 1,993.5 | kanal | 918.9 | 0.5 |
| chan/spsc_unbounded | hio-chan | 14.8 | crossfire | 29.3 | 2 |
| chan/wg10k | hio-chan-inline | 56,052.8 | crossfire-inline | 60,674.8 | 1.1 |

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
| chan/async_spsc_b100 | hio-chan | 26.1 | crossfire | 24.2 | 0.9 |
| chan/mpmc16_b100 | hio-chan | 284.5 | crossfire | 198.2 | 0.7 |
| chan/mpmc16_unbounded | hio-chan | 18.3 | kanal | 27.4 | 1.5 |
| chan/mpmc2_b100 | hio-chan | 186.2 | crossbeam | 129.7 | 0.7 |
| chan/mpmc2_unbounded | hio-chan | 78.2 | kanal | 21.7 | 0.3 |
| chan/mpmc4_b100 | hio-chan | 225.5 | crossfire | 154.5 | 0.7 |
| chan/mpmc4_unbounded | hio-chan | 43 | kanal | 24.6 | 0.6 |
| chan/mpmc8_b100 | hio-chan | 226.3 | kanal | 192.2 | 0.8 |
| chan/mpmc8_unbounded | hio-chan | 26.2 | kanal | 26.8 | 1 |
| chan/mpsc1_b100 | hio-chan | 37.8 | crossbeam | 36.9 | 1 |
| chan/mpsc1_unbounded | hio-chan | 30.8 | kanal | 20.4 | 0.7 |
| chan/mpsc16_b100 | hio-chan | 292.6 | crossfire | 206.4 | 0.7 |
| chan/mpsc16_unbounded | hio-chan | 7.2 | kanal | 23.7 | 3.3 |
| chan/mpsc2_b100 | hio-chan | 60.4 | crossbeam | 77 | 1.3 |
| chan/mpsc2_unbounded | hio-chan | 8 | kanal | 25.8 | 3.2 |
| chan/mpsc4_b100 | hio-chan | 133.8 | crossfire | 113.9 | 0.9 |
| chan/mpsc4_unbounded | hio-chan | 6.8 | kanal | 20.1 | 3 |
| chan/mpsc8_b100 | hio-chan | 258.7 | crossfire | 194.5 | 0.8 |
| chan/mpsc8_unbounded | hio-chan | 6.7 | kanal | 24.1 | 3.6 |
| chan/multiplex4 | hio-chan | 28.8 | crossfire | 26.4 | 0.9 |
| chan/oneshot_rt | hio-chan | 230.9 | crossfire | 219 | 0.9 |
| chan/rt_mpmc4_b100 | hio-chan | 32 | kanal | 29.9 | 0.9 |
| chan/rt_mpsc4_b100 | hio-chan | 25.8 | kanal | 28.9 | 1.1 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 26.1 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 17.2 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 178.4 | kanal | 78.5 | 0.4 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 709.4 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 27.7 | kanal | 43.4 | 1.6 |
| chan/rt_oneshot | hio-chan | 116.8 | tokio | 235.3 | 2 |
| chan/rt_select4_rr | hio-chan | 57.6 | kanal | 43.4 | 0.8 |
| chan/rt_select4_typed_rr | hio-chan | 59.5 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 20.3 | crossfire | 24.5 | 1.2 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 20.3 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 14.1 | - | - | - |
| chan/rt_spsc_park | hio-chan | 131.2 | kanal | 71.9 | 0.5 |
| chan/rt_spsc_park_asym | hio-chan-asym | 617.8 | - | - | - |
| chan/select4_bias | hio-chan | 126.6 | crossfire | 113.7 | 0.9 |
| chan/select4_rand | hio-chan | 224.6 | crossfire | 126.3 | 0.6 |
| chan/select4_rr | hio-chan | 255.1 | crossfire | 134.2 | 0.5 |
| chan/spsc_b100 | hio-chan | 67.3 | crossbeam | 55.4 | 0.8 |
| chan/spsc_one | hio-chan | 461.3 | crossfire | 341.8 | 0.7 |
| chan/spsc_unbounded | hio-chan | 16.8 | kanal | 20 | 1.2 |
| chan/wg10k | hio-chan-inline | 54,861.6 | crossfire-inline | 57,809.3 | 1.1 |

### Linux aarch64

#### Linux aarch64 · 6 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 32.7 | crossfire | 38.7 | 1.2 |
| chan/mpmc16_b100 | hio-chan | 118.1 | crossbeam | 96.9 | 0.8 |
| chan/mpmc16_unbounded | hio-chan | 34.8 | crossbeam | 35.8 | 1 |
| chan/mpmc2_b100 | hio-chan | 85.1 | crossfire | 102.7 | 1.2 |
| chan/mpmc2_unbounded | hio-chan | 34.9 | crossfire | 34.7 | 1 |
| chan/mpmc4_b100 | hio-chan | 95 | crossbeam | 133.2 | 1.4 |
| chan/mpmc4_unbounded | hio-chan | 22 | crossbeam | 37.2 | 1.7 |
| chan/mpmc8_b100 | hio-chan | 121.9 | crossbeam | 98.8 | 0.8 |
| chan/mpmc8_unbounded | hio-chan | 29.8 | crossbeam | 39.2 | 1.3 |
| chan/mpsc1_b100 | hio-chan | 93.5 | crossbeam | 229.7 | 2.5 |
| chan/mpsc1_unbounded | hio-chan | 30.3 | crossfire | 49.2 | 1.6 |
| chan/mpsc16_b100 | hio-chan | 116.6 | crossbeam | 230.9 | 2 |
| chan/mpsc16_unbounded | hio-chan | 11.7 | crossfire | 38.7 | 3.3 |
| chan/mpsc2_b100 | hio-chan | 78 | crossbeam | 151 | 1.9 |
| chan/mpsc2_unbounded | hio-chan | 18.1 | crossfire | 36.4 | 2 |
| chan/mpsc4_b100 | hio-chan | 111.3 | crossbeam | 206.1 | 1.9 |
| chan/mpsc4_unbounded | hio-chan | 11.3 | crossfire | 36.3 | 3.2 |
| chan/mpsc8_b100 | hio-chan | 134.7 | crossbeam | 232.2 | 1.7 |
| chan/mpsc8_unbounded | hio-chan | 11.8 | crossbeam | 37.9 | 3.2 |
| chan/multiplex4 | hio-chan | 49.2 | crossfire | 39.7 | 0.8 |
| chan/oneshot_rt | hio-chan | 402.2 | crossfire | 380.8 | 0.9 |
| chan/rt_mpmc4_b100 | hio-chan | 43.7 | kanal | 51 | 1.2 |
| chan/rt_mpsc4_b100 | hio-chan | 37.4 | kanal | 46.8 | 1.3 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 37 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 37.7 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 218.6 | kanal | 136.5 | 0.6 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 1,518.8 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 39 | kanal | 76.5 | 2 |
| chan/rt_oneshot | hio-chan | 174.6 | tokio | 408.4 | 2.3 |
| chan/rt_select4_rr | hio-chan | 71.8 | kanal | 72.8 | 1 |
| chan/rt_select4_typed_rr | hio-chan | 70.6 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 27.8 | crossfire | 32.7 | 1.2 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 29.4 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 28 | - | - | - |
| chan/rt_spsc_park | hio-chan | 156.7 | kanal | 120.5 | 0.8 |
| chan/rt_spsc_park_asym | hio-chan-asym | 1,586.5 | - | - | - |
| chan/select4_bias | hio-chan | 60.2 | crossfire | 187.2 | 3.1 |
| chan/select4_rand | hio-chan | 91.6 | crossfire | 118.9 | 1.3 |
| chan/select4_rr | hio-chan | 96.1 | crossfire | 86.1 | 0.9 |
| chan/spsc_b100 | hio-chan | 441.7 | crossbeam | 154.7 | 0.4 |
| chan/spsc_one | hio-chan | 519.8 | kanal | 1,201.6 | 2.3 |
| chan/spsc_unbounded | hio-chan | 39.1 | std | 54.9 | 1.4 |
| chan/wg10k | hio-chan-inline | 80,061.7 | crossfire-inline | 97,533.4 | 1.2 |

#### Linux aarch64 · 1 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 151.4 | crossfire | 186.1 | 1.2 |
| chan/mpmc16_b100 | hio-chan | 4,470.1 | flume | 2,896.7 | 0.6 |
| chan/mpmc16_unbounded | hio-chan | 502.1 | flume | 152.8 | 0.3 |
| chan/mpmc2_b100 | hio-chan | 390.3 | kanal | 346.6 | 0.9 |
| chan/mpmc2_unbounded | hio-chan | 265.7 | flume | 174.1 | 0.7 |
| chan/mpmc4_b100 | hio-chan | 467.2 | kanal | 388.6 | 0.8 |
| chan/mpmc4_unbounded | hio-chan | 273 | flume | 161.7 | 0.6 |
| chan/mpmc8_b100 | hio-chan | 543.3 | crossfire | 548.3 | 1 |
| chan/mpmc8_unbounded | hio-chan | 737.3 | flume | 148.7 | 0.2 |
| chan/mpsc1_b100 | hio-chan | 298 | crossfire | 289.7 | 1 |
| chan/mpsc1_unbounded | hio-chan | 165.7 | kanal | 151.1 | 0.9 |
| chan/mpsc16_b100 | hio-chan | 177,144.1 | kanal | 40,316 | 0.2 |
| chan/mpsc16_unbounded | hio-chan | 184.4 | kanal | 140.9 | 0.8 |
| chan/mpsc2_b100 | hio-chan | 555.8 | kanal | 589.5 | 1.1 |
| chan/mpsc2_unbounded | hio-chan | 176.5 | kanal | 148.4 | 0.8 |
| chan/mpsc4_b100 | hio-chan | 2,038.9 | kanal | 1,325.3 | 0.7 |
| chan/mpsc4_unbounded | hio-chan | 184.3 | kanal | 145.3 | 0.8 |
| chan/mpsc8_b100 | hio-chan | 10,894.7 | kanal | 9,390.8 | 0.9 |
| chan/mpsc8_unbounded | hio-chan | 179.2 | kanal | 136.2 | 0.8 |
| chan/multiplex4 | hio-chan | 1,396.8 | crossfire | 2,416.4 | 1.7 |
| chan/oneshot_rt | hio-chan | 1,987.3 | crossfire | 1,855.3 | 0.9 |
| chan/rt_mpmc4_b100 | hio-chan | 232.2 | kanal | 272.8 | 1.2 |
| chan/rt_mpsc4_b100 | hio-chan | 198.7 | kanal | 265.9 | 1.3 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 198.1 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 197.4 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 1,511.6 | kanal | 755.3 | 0.5 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 1,562.6 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 230.3 | kanal | 445.9 | 1.9 |
| chan/rt_oneshot | hio-chan | 953.1 | tokio | 1,974.5 | 2.1 |
| chan/rt_select4_rr | hio-chan | 437.6 | kanal | 448.3 | 1 |
| chan/rt_select4_typed_rr | hio-chan | 446.4 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 146.1 | crossfire | 180 | 1.2 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 141.9 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 139.7 | - | - | - |
| chan/rt_spsc_park | hio-chan | 1,120.9 | kanal | 677.7 | 0.6 |
| chan/rt_spsc_park_asym | hio-chan-asym | 1,157.5 | - | - | - |
| chan/select4_bias | hio-chan | 2,756.1 | crossfire | 1,474.8 | 0.5 |
| chan/select4_rand | hio-chan | 3,096.2 | crossfire | 2,045.2 | 0.7 |
| chan/select4_rr | hio-chan | 2,590.4 | crossfire | 3,106.4 | 1.2 |
| chan/spsc_b100 | hio-chan | 238.8 | crossfire | 233.3 | 1 |
| chan/spsc_one | hio-chan | 15,800.2 | kanal | 5,151.1 | 0.3 |
| chan/spsc_unbounded | hio-chan | 88 | kanal | 150.6 | 1.7 |
| chan/wg10k | hio-chan-inline | 233,194.7 | crossfire-inline | 301,502.7 | 1.3 |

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
| chan/async_spsc_b100 | hio-chan | 12.4 | crossfire | 14.8 | 1.2 |
| chan/mpmc16_b100 | hio-chan | 64.3 | crossbeam | 46.5 | 0.7 |
| chan/mpmc16_unbounded | hio-chan | 10.6 | crossbeam | 22 | 2.1 |
| chan/mpmc2_b100 | hio-chan | 37.7 | crossbeam | 40 | 1.1 |
| chan/mpmc2_unbounded | hio-chan | 19.6 | kanal | 12.3 | 0.6 |
| chan/mpmc4_b100 | hio-chan | 43.6 | crossbeam | 57.7 | 1.3 |
| chan/mpmc4_unbounded | hio-chan | 10.3 | crossbeam | 13.4 | 1.3 |
| chan/mpmc8_b100 | hio-chan | 53.9 | crossbeam | 42.6 | 0.8 |
| chan/mpmc8_unbounded | hio-chan | 11.8 | kanal | 14.4 | 1.2 |
| chan/mpsc1_b100 | hio-chan | 17.9 | crossbeam | 29.1 | 1.6 |
| chan/mpsc1_unbounded | hio-chan | 11 | kanal | 10.7 | 1 |
| chan/mpsc16_b100 | hio-chan | 60.3 | crossbeam | 84 | 1.4 |
| chan/mpsc16_unbounded | hio-chan | 3.5 | kanal | 12.9 | 3.7 |
| chan/mpsc2_b100 | hio-chan | 20.9 | crossbeam | 43.2 | 2.1 |
| chan/mpsc2_unbounded | hio-chan | 4.5 | kanal | 11 | 2.5 |
| chan/mpsc4_b100 | hio-chan | 25 | crossbeam | 79 | 3.2 |
| chan/mpsc4_unbounded | hio-chan | 4 | kanal | 10.8 | 2.7 |
| chan/mpsc8_b100 | hio-chan | 32.9 | crossbeam | 113.2 | 3.4 |
| chan/mpsc8_unbounded | hio-chan | 4.1 | kanal | 11.3 | 2.7 |
| chan/multiplex4 | hio-chan | 18.6 | crossfire | 8.1 | 0.4 |
| chan/oneshot_rt | hio-chan | 543.4 | tokio | 553.3 | 1 |
| chan/rt_mpmc4_b100 | hio-chan | 16 | kanal | 33.7 | 2.1 |
| chan/rt_mpsc4_b100 | hio-chan | 12.3 | crossfire | 24 | 2 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 12.4 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 12.3 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 72.6 | kanal | 214.7 | 3 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 73 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 10.2 | kanal | 31.3 | 3.1 |
| chan/rt_oneshot | hio-chan | 60.7 | tokio | 555 | 9.1 |
| chan/rt_select4_rr | hio-chan | 22.4 | kanal | 31.1 | 1.4 |
| chan/rt_select4_typed_rr | hio-chan | 22.8 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 7.8 | crossfire | 14.9 | 1.9 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 7.8 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 7.7 | - | - | - |
| chan/rt_spsc_park | hio-chan | 66.1 | kanal | 183.2 | 2.8 |
| chan/rt_spsc_park_asym | hio-chan-asym | 65.8 | - | - | - |
| chan/select4_bias | hio-chan | 27.7 | crossfire | 48.1 | 1.7 |
| chan/select4_rand | hio-chan | 50.4 | crossfire | 43.8 | 0.9 |
| chan/select4_rr | hio-chan | 52.7 | crossfire | 48.2 | 0.9 |
| chan/spsc_b100 | hio-chan | 7.4 | crossfire | 16.9 | 2.3 |
| chan/spsc_one | hio-chan | 113.8 | crossfire | 119.5 | 1 |
| chan/spsc_unbounded | hio-chan | 9.1 | kanal | 10.6 | 1.2 |
| chan/wg10k | hio-chan-inline | 38,813.6 | crossfire-inline | 37,866.8 | 1 |

### Windows x86_64

#### Windows x86_64 · 8 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 24.2 | crossfire | 30.4 | 1.3 |
| chan/mpmc16_b100 | hio-chan | 33.3 | crossfire | 32.8 | 1 |
| chan/mpmc16_unbounded | hio-chan | 14.9 | crossbeam | 34.7 | 2.3 |
| chan/mpmc2_b100 | hio-chan | 37.3 | crossfire | 25.5 | 0.7 |
| chan/mpmc2_unbounded | hio-chan | 31.4 | crossfire | 30.6 | 1 |
| chan/mpmc4_b100 | hio-chan | 35 | crossfire | 31.7 | 0.9 |
| chan/mpmc4_unbounded | hio-chan | 16.2 | kanal | 27.8 | 1.7 |
| chan/mpmc8_b100 | hio-chan | 32.9 | crossfire | 32.7 | 1 |
| chan/mpmc8_unbounded | hio-chan | 18.3 | kanal | 31.4 | 1.7 |
| chan/mpsc1_b100 | hio-chan | 37.5 | crossfire | 16.5 | 0.4 |
| chan/mpsc1_unbounded | hio-chan | 30.5 | kanal | 24.9 | 0.8 |
| chan/mpsc16_b100 | hio-chan | 42.8 | crossfire | 53.9 | 1.3 |
| chan/mpsc16_unbounded | hio-chan | 12.6 | kanal | 28.6 | 2.3 |
| chan/mpsc2_b100 | hio-chan | 38.6 | crossfire | 20.2 | 0.5 |
| chan/mpsc2_unbounded | hio-chan | 12.7 | kanal | 24.4 | 1.9 |
| chan/mpsc4_b100 | hio-chan | 44.4 | crossfire | 33.5 | 0.8 |
| chan/mpsc4_unbounded | hio-chan | 12 | kanal | 24.5 | 2 |
| chan/mpsc8_b100 | hio-chan | 43.1 | crossbeam | 45.2 | 1.1 |
| chan/mpsc8_unbounded | hio-chan | 12.4 | kanal | 31.2 | 2.5 |
| chan/multiplex4 | hio-chan | 23.3 | crossfire | 21.1 | 0.9 |
| chan/oneshot_rt | hio-chan | 454.2 | crossfire | 389.2 | 0.9 |
| chan/rt_mpmc4_b100 | hio-chan | 34.3 | kanal | 38.6 | 1.1 |
| chan/rt_mpsc4_b100 | hio-chan | 29.2 | kanal | 35 | 1.2 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 29.9 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 22.1 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 170.1 | kanal | 126.2 | 0.7 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 534.4 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 33.3 | kanal | 97.2 | 2.9 |
| chan/rt_oneshot | hio-chan | 174.6 | tokio | 420.6 | 2.4 |
| chan/rt_select4_rr | hio-chan | 54.4 | kanal | 97.2 | 1.8 |
| chan/rt_select4_typed_rr | hio-chan | 57.2 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 22.9 | crossfire | 32.1 | 1.4 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 22.1 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 14.3 | - | - | - |
| chan/rt_spsc_park | hio-chan | 127 | kanal | 105.9 | 0.8 |
| chan/rt_spsc_park_asym | hio-chan-asym | 467.5 | - | - | - |
| chan/select4_bias | hio-chan | 57.3 | crossfire | 59.8 | 1 |
| chan/select4_rand | hio-chan | 87.9 | crossfire | 57.6 | 0.7 |
| chan/select4_rr | hio-chan | 75.2 | crossfire | 57.1 | 0.8 |
| chan/spsc_b100 | hio-chan | 24.4 | crossfire | 18.9 | 0.8 |
| chan/spsc_one | hio-chan | 119.7 | kanal | 88 | 0.7 |
| chan/spsc_unbounded | hio-chan | 5 | kanal | 22.8 | 4.5 |
| chan/wg10k | hio-chan-inline | 76,157.1 | crossfire-inline | 98,336.4 | 1.3 |

### Windows aarch64

#### Windows aarch64 · 8 ядро

Орындау уақытының өлшем бірлігі: наносекунд (ns); жылдамдату коэффициенті = бәсекелес өнімнің медиандық орындау уақыты / hio медиандық орындау уақыты.

| Сценарий | hio ең жылдам жүзеге асырылуы | hio медиандық орындау уақыты | Ең үздік бәсекелес өнім | Бәсекелес өнімнің медиандық орындау уақыты | Жылдамдату коэффициенті |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 98.5 | crossfire | 132.7 | 1.3 |
| chan/mpmc16_b100 | hio-chan | 76.6 | crossbeam | 101.2 | 1.3 |
| chan/mpmc16_unbounded | hio-chan | 69.2 | crossbeam | 97.7 | 1.4 |
| chan/mpmc2_b100 | hio-chan | 67 | crossfire | 76.7 | 1.1 |
| chan/mpmc2_unbounded | hio-chan | 86.8 | crossfire | 82.3 | 0.9 |
| chan/mpmc4_b100 | hio-chan | 73.2 | crossfire | 77.6 | 1.1 |
| chan/mpmc4_unbounded | hio-chan | 76 | crossfire | 90.4 | 1.2 |
| chan/mpmc8_b100 | hio-chan | 74.1 | crossfire | 76.6 | 1 |
| chan/mpmc8_unbounded | hio-chan | 71.1 | crossbeam | 96 | 1.3 |
| chan/mpsc1_b100 | hio-chan | 114.1 | std | 90.2 | 0.8 |
| chan/mpsc1_unbounded | hio-chan | 86.4 | crossfire | 83.5 | 1 |
| chan/mpsc16_b100 | hio-chan | 122.1 | crossbeam | 123.3 | 1 |
| chan/mpsc16_unbounded | hio-chan | 74.5 | crossbeam | 97.1 | 1.3 |
| chan/mpsc2_b100 | hio-chan | 115.1 | crossbeam | 117.8 | 1 |
| chan/mpsc2_unbounded | hio-chan | 37.6 | crossfire | 85.1 | 2.3 |
| chan/mpsc4_b100 | hio-chan | 117.3 | crossbeam | 106.2 | 0.9 |
| chan/mpsc4_unbounded | hio-chan | 74.6 | crossbeam | 93.2 | 1.2 |
| chan/mpsc8_b100 | hio-chan | 120.1 | crossbeam | 115.4 | 1 |
| chan/mpsc8_unbounded | hio-chan | 77 | crossbeam | 95 | 1.2 |
| chan/multiplex4 | hio-chan | 61.5 | crossfire | 50.1 | 0.8 |
| chan/oneshot_rt | hio-chan | 2,458 | crossfire | 2,367.1 | 1 |
| chan/rt_mpmc4_b100 | hio-chan | 130.4 | kanal | 174.2 | 1.3 |
| chan/rt_mpsc4_b100 | hio-chan | 118.3 | kanal | 168.1 | 1.4 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 118.2 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 119.8 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 931.3 | kanal | 545.3 | 0.6 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 3,488.7 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 134.8 | tokio | 467.9 | 3.5 |
| chan/rt_oneshot | hio-chan | 1,073.7 | tokio | 2,437.6 | 2.3 |
| chan/rt_select4_rr | hio-chan | 258.9 | tokio | 467.7 | 1.8 |
| chan/rt_select4_typed_rr | hio-chan | 264.3 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 88.1 | crossfire | 132.9 | 1.5 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 92.2 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 90.7 | - | - | - |
| chan/rt_spsc_park | hio-chan | 708 | kanal | 474.2 | 0.7 |
| chan/rt_spsc_park_asym | hio-chan-asym | 3,151.8 | - | - | - |
| chan/select4_bias | hio-chan | 152 | crossfire | 124.4 | 0.8 |
| chan/select4_rand | hio-chan | 145.6 | crossfire | 113.8 | 0.8 |
| chan/select4_rr | hio-chan | 133.7 | crossfire | 98.9 | 0.7 |
| chan/spsc_b100 | hio-chan | 39.5 | std | 90.6 | 2.3 |
| chan/spsc_one | hio-chan | 161.6 | crossbeam | 277.2 | 1.7 |
| chan/spsc_unbounded | hio-chan | 47.8 | crossfire | 73.1 | 1.5 |
| chan/wg10k | hio-chan-inline | 151,042.3 | crossfire-inline | 202,840.3 | 1.3 |
