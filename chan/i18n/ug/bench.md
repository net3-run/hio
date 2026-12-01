hio_chan 36 سېلىشتۇرۇشقا بولغان سەھنىنى قاپلايدۇ، گېئومېتىرىيىلىك ئوتتۇرىچە تېزلىنىش نىسبىتى ×0.8.

![hio_chan نىڭ ھەر قايسى رىقابەتچىگە نىسبەتەن گېئومېتىرىيەلىك ئوتتۇرىچە تېزلىنىش نىسبىتى](https://x-0.kdns.fr/58eRrBEAUr5oWiR33bA3FsS6Pu2IRBxNVPl1KH2Ks_A)

| رەقىپ | سەھنى سانى | گېئومېتىرىيىلىك ئوتتۇرىچە تېزلىنىش نىسبىتى |
| --- | ---: | ---: |
| tokio | 4 | 1.3 |
| std | 3 | 0.8 |
| kanal | 27 | 0.8 |
| crossfire | 30 | 0.8 |
| crossbeam | 21 | 0.7 |
| flume | 5 | 0.6 |

> 1 دىن چوڭ بولسا hio تېز رەتىدۇر. تەپسىلاتى تۆۋەندىكىدەك.

### Linux x86_64

#### Linux x86_64 · 4 يادرو

ۋاقىت سەرپىنىڭ بىرلىكى：نانوسېكۇنت（ns）；تېزلىتىش نىسبىتى = رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى / hio نىڭ مېدىيان ۋاقىت سەرپى。

| كۆرۈنۈش | hio نىڭ ئەڭ تېز ئىشقا ئاشۇرۇشى | hio نىڭ مېدىيان ۋاقىت سەرپى | ئەڭ ياخشى رىقابەتچى مەھسۇلات | رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى | تېزلىتىش نىسبىتى |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 55.2 | crossfire | 37.6 | 0.7 |
| chan/mpmc16_b100 | hio-chan | 264.1 | crossfire | 273.6 | 1 |
| chan/mpmc16_unbounded | hio-chan | 65.7 | crossbeam | 94.4 | 1.4 |
| chan/mpmc2_b100 | hio-chan | 157.1 | crossbeam | 233.7 | 1.5 |
| chan/mpmc2_unbounded | hio-chan | 106.7 | kanal | 32.3 | 0.3 |
| chan/mpmc4_b100 | hio-chan | 251.3 | crossfire | 304.2 | 1.2 |
| chan/mpmc4_unbounded | hio-chan | 86.7 | kanal | 32.3 | 0.4 |
| chan/mpmc8_b100 | hio-chan | 270.9 | crossfire | 292.1 | 1.1 |
| chan/mpmc8_unbounded | hio-chan | 68.2 | kanal | 39.7 | 0.6 |
| chan/mpsc1_b100 | hio-chan | 280.1 | crossfire | 75.9 | 0.3 |
| chan/mpsc1_unbounded | hio-chan | 55.9 | kanal | 32.9 | 0.6 |
| chan/mpsc16_b100 | hio-chan | 348.1 | crossfire | 199.5 | 0.6 |
| chan/mpsc16_unbounded | hio-chan | 17.3 | kanal | 33.6 | 1.9 |
| chan/mpsc2_b100 | hio-chan | 305.3 | crossfire | 140 | 0.5 |
| chan/mpsc2_unbounded | hio-chan | 12.8 | kanal | 33.3 | 2.6 |
| chan/mpsc4_b100 | hio-chan | 287.1 | crossfire | 177.2 | 0.6 |
| chan/mpsc4_unbounded | hio-chan | 13.1 | kanal | 33.5 | 2.6 |
| chan/mpsc8_b100 | hio-chan | 326.9 | crossfire | 183 | 0.6 |
| chan/mpsc8_unbounded | hio-chan | 14.9 | kanal | 36.3 | 2.4 |
| chan/multiplex4 | hio-chan | 37.3 | crossfire | 53.1 | 1.4 |
| chan/oneshot_rt | hio-chan | 373.3 | crossfire | 347.6 | 0.9 |
| chan/rt_mpmc4_b100 | hio-chan | 60.9 | kanal | 51.5 | 0.8 |
| chan/rt_mpsc4_b100 | hio-chan | 62.4 | kanal | 48.7 | 0.8 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 51.8 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 36.3 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 226.3 | kanal | 140.2 | 0.6 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 2,030.2 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 43.7 | kanal | 61.4 | 1.4 |
| chan/rt_oneshot | hio-chan | 165.8 | tokio | 358.8 | 2.2 |
| chan/rt_select4_rr | hio-chan | 118.3 | kanal | 61.6 | 0.5 |
| chan/rt_select4_typed_rr | hio-chan | 114.9 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 53 | crossfire | 39.9 | 0.8 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 40.1 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 29.9 | - | - | - |
| chan/rt_spsc_park | hio-chan | 180.3 | kanal | 124.6 | 0.7 |
| chan/rt_spsc_park_asym | hio-chan-asym | 2,033.9 | - | - | - |
| chan/select4_bias | hio-chan | 121.8 | crossfire | 84.5 | 0.7 |
| chan/select4_rand | hio-chan | 168.9 | crossfire | 111.8 | 0.7 |
| chan/select4_rr | hio-chan | 175.6 | crossfire | 93.3 | 0.5 |
| chan/spsc_b100 | hio-chan | 34.7 | crossfire | 95 | 2.7 |
| chan/spsc_one | hio-chan | 347.2 | crossbeam | 747.7 | 2.2 |
| chan/spsc_unbounded | hio-chan | 13.1 | kanal | 33.3 | 2.5 |
| chan/wg10k | hio-chan-inline | 94,000.2 | crossfire-inline | 135,719.9 | 1.4 |

#### Linux x86_64 · 8 يادرو

ۋاقىت سەرپىنىڭ بىرلىكى：نانوسېكۇنت（ns）；تېزلىتىش نىسبىتى = رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى / hio نىڭ مېدىيان ۋاقىت سەرپى。

| كۆرۈنۈش | hio نىڭ ئەڭ تېز ئىشقا ئاشۇرۇشى | hio نىڭ مېدىيان ۋاقىت سەرپى | ئەڭ ياخشى رىقابەتچى مەھسۇلات | رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى | تېزلىتىش نىسبىتى |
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

#### Linux x86_64 · 8 يادرو

ۋاقىت سەرپىنىڭ بىرلىكى：نانوسېكۇنت（ns）；تېزلىتىش نىسبىتى = رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى / hio نىڭ مېدىيان ۋاقىت سەرپى。

| كۆرۈنۈش | hio نىڭ ئەڭ تېز ئىشقا ئاشۇرۇشى | hio نىڭ مېدىيان ۋاقىت سەرپى | ئەڭ ياخشى رىقابەتچى مەھسۇلات | رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى | تېزلىتىش نىسبىتى |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 136.7 | crossfire | 30.3 | 0.2 |
| chan/mpmc16_b100 | hio-chan | 1,037,804.2 | kanal | 129.6 | 0 |
| chan/mpmc16_unbounded | hio-chan | 70.3 | crossfire | 59.8 | 0.9 |
| chan/mpmc2_b100 | hio-chan | 645.3 | crossfire | 138.4 | 0.2 |
| chan/mpmc2_unbounded | hio-chan | 46.6 | kanal | 46.1 | 1 |
| chan/mpmc4_b100 | hio-chan | 1,505.2 | crossfire | 90.4 | 0.1 |
| chan/mpmc4_unbounded | hio-chan | 64.7 | crossfire | 33.6 | 0.5 |
| chan/mpmc8_b100 | hio-chan | 1,074.3 | crossfire | 95.1 | 0.1 |
| chan/mpmc8_unbounded | hio-chan | 61.5 | crossfire | 44.2 | 0.7 |
| chan/mpsc1_b100 | hio-chan | 143.4 | crossbeam | 425.6 | 3 |
| chan/mpsc1_unbounded | hio-chan | 26 | kanal | 31.5 | 1.2 |
| chan/mpsc16_b100 | hio-chan | 41,734.8 | crossfire | 207.8 | 0 |
| chan/mpsc16_unbounded | hio-chan | 17.9 | crossbeam | 28.4 | 1.6 |
| chan/mpsc2_b100 | hio-chan | 247.1 | crossfire | 643.6 | 2.6 |
| chan/mpsc2_unbounded | hio-chan | 28 | crossfire | 31.3 | 1.1 |
| chan/mpsc4_b100 | hio-chan | 214.2 | crossbeam | 177.6 | 0.8 |
| chan/mpsc4_unbounded | hio-chan | 19.2 | crossfire | 27.5 | 1.4 |
| chan/mpsc8_b100 | hio-chan | 1,508.3 | crossfire | 193.7 | 0.1 |
| chan/mpsc8_unbounded | hio-chan | 19.1 | crossfire | 27.5 | 1.4 |
| chan/multiplex4 | hio-chan | 30.7 | crossfire | 263 | 8.6 |
| chan/oneshot_rt | hio-chan | 538.2 | kanal | 351.9 | 0.7 |
| chan/rt_mpmc4_b100 | hio-chan | 116.2 | kanal | 52.6 | 0.5 |
| chan/rt_mpsc4_b100 | hio-chan | 117.2 | crossfire | 44 | 0.4 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 42.6 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 36.8 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 285.4 | kanal | 111.8 | 0.4 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 2,654.4 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 84.3 | kanal | 65 | 0.8 |
| chan/rt_oneshot | hio-chan | 186.9 | kanal | 399.7 | 2.1 |
| chan/rt_select4_rr | hio-chan | 209.6 | kanal | 64.9 | 0.3 |
| chan/rt_select4_typed_rr | hio-chan | 169.4 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 111 | crossfire | 30.7 | 0.3 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 37.3 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 37.2 | - | - | - |
| chan/rt_spsc_park | hio-chan | 209.5 | kanal | 94.1 | 0.4 |
| chan/rt_spsc_park_asym | hio-chan-asym | 2,144.5 | - | - | - |
| chan/select4_bias | hio-chan | 183 | crossfire | 429.7 | 2.3 |
| chan/select4_rand | hio-chan | 225.1 | crossfire | 829.9 | 3.7 |
| chan/select4_rr | hio-chan | 148.2 | crossfire | 716.6 | 4.8 |
| chan/spsc_b100 | hio-chan | 131.1 | crossbeam | 1,181.1 | 9 |
| chan/spsc_one | hio-chan | 1,803.6 | kanal | 1,820 | 1 |
| chan/spsc_unbounded | hio-chan | 12.8 | kanal | 31.7 | 2.5 |
| chan/wg10k | hio-chan-inline | 60,403.5 | crossfire-inline | 61,401.4 | 1 |

#### Linux x86_64 · 4 يادرو

ۋاقىت سەرپىنىڭ بىرلىكى：نانوسېكۇنت（ns）；تېزلىتىش نىسبىتى = رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى / hio نىڭ مېدىيان ۋاقىت سەرپى。

| كۆرۈنۈش | hio نىڭ ئەڭ تېز ئىشقا ئاشۇرۇشى | hio نىڭ مېدىيان ۋاقىت سەرپى | ئەڭ ياخشى رىقابەتچى مەھسۇلات | رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى | تېزلىتىش نىسبىتى |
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

#### Linux x86_64 · 8 يادرو

ۋاقىت سەرپىنىڭ بىرلىكى：نانوسېكۇنت（ns）；تېزلىتىش نىسبىتى = رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى / hio نىڭ مېدىيان ۋاقىت سەرپى。

| كۆرۈنۈش | hio نىڭ ئەڭ تېز ئىشقا ئاشۇرۇشى | hio نىڭ مېدىيان ۋاقىت سەرپى | ئەڭ ياخشى رىقابەتچى مەھسۇلات | رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى | تېزلىتىش نىسبىتى |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 32.6 | crossfire | 24.9 | 0.8 |
| chan/mpmc16_b100 | hio-chan | 219.5 | crossfire | 167.3 | 0.8 |
| chan/mpmc16_unbounded | hio-chan | 62.2 | kanal | 33.7 | 0.5 |
| chan/mpmc2_b100 | hio-chan | 103.8 | crossfire | 75.6 | 0.7 |
| chan/mpmc2_unbounded | hio-chan | 61.9 | kanal | 20.5 | 0.3 |
| chan/mpmc4_b100 | hio-chan | 164.6 | crossfire | 144.6 | 0.9 |
| chan/mpmc4_unbounded | hio-chan | 89.3 | kanal | 22.5 | 0.3 |
| chan/mpmc8_b100 | hio-chan | 201.9 | crossfire | 201 | 1 |
| chan/mpmc8_unbounded | hio-chan | 63.2 | kanal | 27 | 0.4 |
| chan/mpsc1_b100 | hio-chan | 184.6 | crossbeam | 44.1 | 0.2 |
| chan/mpsc1_unbounded | hio-chan | 30.2 | kanal | 19.1 | 0.6 |
| chan/mpsc16_b100 | hio-chan | 207.9 | crossfire | 184.4 | 0.9 |
| chan/mpsc16_unbounded | hio-chan | 65.5 | kanal | 23.9 | 0.4 |
| chan/mpsc2_b100 | hio-chan | 216.9 | crossbeam | 63.3 | 0.3 |
| chan/mpsc2_unbounded | hio-chan | 88.1 | kanal | 25.1 | 0.3 |
| chan/mpsc4_b100 | hio-chan | 182.9 | crossbeam | 125.5 | 0.7 |
| chan/mpsc4_unbounded | hio-chan | 81.8 | kanal | 19.8 | 0.2 |
| chan/mpsc8_b100 | hio-chan | 164.7 | crossfire | 203.5 | 1.2 |
| chan/mpsc8_unbounded | hio-chan | 69.8 | kanal | 22.8 | 0.3 |
| chan/multiplex4 | hio-chan | 26.4 | crossfire | 24.2 | 0.9 |
| chan/oneshot_rt | hio-chan | 254.6 | crossfire | 225.1 | 0.9 |
| chan/rt_mpmc4_b100 | hio-chan | 38.6 | kanal | 33.2 | 0.9 |
| chan/rt_mpsc4_b100 | hio-chan | 35.7 | crossfire | 29.1 | 0.8 |
| chan/rt_multiplex4 | hio-chan | 36.9 | kanal | 47.4 | 1.3 |
| chan/rt_oneshot | hio-chan | 162.6 | tokio | 243 | 1.5 |
| chan/rt_select4_rr | hio-chan | 82.8 | kanal | 46.5 | 0.6 |
| chan/rt_spsc_b100 | hio-chan | 33.1 | crossfire | 26.4 | 0.8 |
| chan/select4_bias | hio-chan | 76 | crossfire | 112 | 1.5 |
| chan/select4_rand | hio-chan | 195.3 | crossfire | 144.7 | 0.7 |
| chan/select4_rr | hio-chan | 185.7 | crossfire | 131.6 | 0.7 |
| chan/spsc_b100 | hio-chan | 20.1 | crossbeam | 58.2 | 2.9 |
| chan/spsc_one | hio-chan | 401.9 | crossbeam | 207.9 | 0.5 |
| chan/spsc_unbounded | hio-chan | 18.6 | kanal | 22 | 1.2 |
| chan/wg10k | hio-chan-inline | 55,089.7 | crossfire-inline | 57,446.2 | 1 |

### Linux aarch64

#### Linux aarch64 · 6 يادرو

ۋاقىت سەرپىنىڭ بىرلىكى：نانوسېكۇنت（ns）；تېزلىتىش نىسبىتى = رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى / hio نىڭ مېدىيان ۋاقىت سەرپى。

| كۆرۈنۈش | hio نىڭ ئەڭ تېز ئىشقا ئاشۇرۇشى | hio نىڭ مېدىيان ۋاقىت سەرپى | ئەڭ ياخشى رىقابەتچى مەھسۇلات | رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى | تېزلىتىش نىسبىتى |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 86.6 | crossfire | 34.1 | 0.4 |
| chan/mpmc16_b100 | hio-chan | 360.1 | crossbeam | 114.8 | 0.3 |
| chan/mpmc16_unbounded | hio-chan | 43.2 | crossbeam | 35.5 | 0.8 |
| chan/mpmc2_b100 | hio-chan | 98.5 | crossfire | 128.9 | 1.3 |
| chan/mpmc2_unbounded | hio-chan | 48.7 | crossbeam | 38.9 | 0.8 |
| chan/mpmc4_b100 | hio-chan | 125 | crossbeam | 128 | 1 |
| chan/mpmc4_unbounded | hio-chan | 58.1 | crossbeam | 35.9 | 0.6 |
| chan/mpmc8_b100 | hio-chan | 249.2 | crossfire | 129 | 0.5 |
| chan/mpmc8_unbounded | hio-chan | 43.4 | crossbeam | 38.6 | 0.9 |
| chan/mpsc1_b100 | hio-chan | 277.2 | crossfire | 253 | 0.9 |
| chan/mpsc1_unbounded | hio-chan | 32.9 | crossfire | 49.5 | 1.5 |
| chan/mpsc16_b100 | hio-chan | 608.6 | crossbeam | 211.7 | 0.3 |
| chan/mpsc16_unbounded | hio-chan | 14.4 | crossfire | 39.7 | 2.8 |
| chan/mpsc2_b100 | hio-chan | 330.4 | crossbeam | 143.7 | 0.4 |
| chan/mpsc2_unbounded | hio-chan | 17 | crossfire | 37.9 | 2.2 |
| chan/mpsc4_b100 | hio-chan | 334 | crossbeam | 204.9 | 0.6 |
| chan/mpsc4_unbounded | hio-chan | 12.1 | crossfire | 35.1 | 2.9 |
| chan/mpsc8_b100 | hio-chan | 355.3 | crossbeam | 210.9 | 0.6 |
| chan/mpsc8_unbounded | hio-chan | 17.1 | crossfire | 39 | 2.3 |
| chan/multiplex4 | hio-chan | 59.5 | crossfire | 35.2 | 0.6 |
| chan/oneshot_rt | hio-chan | 382 | crossfire | 333.1 | 0.9 |
| chan/rt_mpmc4_b100 | hio-chan | 102.2 | kanal | 52.7 | 0.5 |
| chan/rt_mpsc4_b100 | hio-chan | 89.7 | crossfire | 50.4 | 0.6 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 57.4 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 44.3 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 284.4 | kanal | 142.5 | 0.5 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 1,848.8 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 58.3 | kanal | 75.4 | 1.3 |
| chan/rt_oneshot | hio-chan | 193.5 | tokio | 369.5 | 1.9 |
| chan/rt_select4_rr | hio-chan | 118.6 | kanal | 71.8 | 0.6 |
| chan/rt_select4_typed_rr | hio-chan | 149.1 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 77.9 | crossfire | 34.6 | 0.4 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 46.5 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 39.1 | - | - | - |
| chan/rt_spsc_park | hio-chan | 226.2 | kanal | 128.8 | 0.6 |
| chan/rt_spsc_park_asym | hio-chan-asym | 1,661.1 | - | - | - |
| chan/select4_bias | hio-chan | 155.1 | crossfire | 182.1 | 1.2 |
| chan/select4_rand | hio-chan | 92.9 | crossfire | 111.7 | 1.2 |
| chan/select4_rr | hio-chan | 109.7 | crossfire | 133.9 | 1.2 |
| chan/spsc_b100 | hio-chan | 487.6 | crossbeam | 181.6 | 0.4 |
| chan/spsc_one | hio-chan | 1,566.7 | kanal | 2,427.1 | 1.5 |
| chan/spsc_unbounded | hio-chan | 38.8 | crossfire | 49.7 | 1.3 |
| chan/wg10k | hio-chan-inline | 80,195.3 | crossfire-inline | 100,849.6 | 1.3 |

#### Linux aarch64 · 1 يادرو

ۋاقىت سەرپىنىڭ بىرلىكى：نانوسېكۇنت（ns）；تېزلىتىش نىسبىتى = رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى / hio نىڭ مېدىيان ۋاقىت سەرپى。

| كۆرۈنۈش | hio نىڭ ئەڭ تېز ئىشقا ئاشۇرۇشى | hio نىڭ مېدىيان ۋاقىت سەرپى | ئەڭ ياخشى رىقابەتچى مەھسۇلات | رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى | تېزلىتىش نىسبىتى |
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

#### macOS aarch64 · 12 يادرو

ۋاقىت سەرپىنىڭ بىرلىكى：نانوسېكۇنت（ns）；تېزلىتىش نىسبىتى = رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى / hio نىڭ مېدىيان ۋاقىت سەرپى。

| كۆرۈنۈش | hio نىڭ ئەڭ تېز ئىشقا ئاشۇرۇشى | hio نىڭ مېدىيان ۋاقىت سەرپى | ئەڭ ياخشى رىقابەتچى مەھسۇلات | رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى | تېزلىتىش نىسبىتى |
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

#### macOS aarch64 · 12 يادرو

ۋاقىت سەرپىنىڭ بىرلىكى：نانوسېكۇنت（ns）；تېزلىتىش نىسبىتى = رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى / hio نىڭ مېدىيان ۋاقىت سەرپى。

| كۆرۈنۈش | hio نىڭ ئەڭ تېز ئىشقا ئاشۇرۇشى | hio نىڭ مېدىيان ۋاقىت سەرپى | ئەڭ ياخشى رىقابەتچى مەھسۇلات | رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى | تېزلىتىش نىسبىتى |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 18.2 | crossfire | 14.1 | 0.8 |
| chan/mpmc16_b100 | hio-chan | 69.8 | crossbeam | 44.7 | 0.6 |
| chan/mpmc16_unbounded | hio-chan | 18.1 | crossbeam | 20.4 | 1.1 |
| chan/mpmc2_b100 | hio-chan | 31.5 | crossbeam | 48.6 | 1.5 |
| chan/mpmc2_unbounded | hio-chan | 17.7 | crossbeam | 13.2 | 0.7 |
| chan/mpmc4_b100 | hio-chan | 39.7 | crossbeam | 60.6 | 1.5 |
| chan/mpmc4_unbounded | hio-chan | 22 | crossbeam | 13.2 | 0.6 |
| chan/mpmc8_b100 | hio-chan | 65.4 | crossbeam | 41.8 | 0.6 |
| chan/mpmc8_unbounded | hio-chan | 23.8 | crossbeam | 17.6 | 0.7 |
| chan/mpsc1_b100 | hio-chan | 48.2 | crossbeam | 35.2 | 0.7 |
| chan/mpsc1_unbounded | hio-chan | 11.5 | std | 9.8 | 0.9 |
| chan/mpsc16_b100 | hio-chan | 95.2 | crossbeam | 86.4 | 0.9 |
| chan/mpsc16_unbounded | hio-chan | 4.7 | kanal | 12.6 | 2.7 |
| chan/mpsc2_b100 | hio-chan | 83 | crossbeam | 23.5 | 0.3 |
| chan/mpsc2_unbounded | hio-chan | 4.3 | kanal | 10.8 | 2.5 |
| chan/mpsc4_b100 | hio-chan | 87.5 | crossbeam | 73.8 | 0.8 |
| chan/mpsc4_unbounded | hio-chan | 5 | kanal | 11 | 2.2 |
| chan/mpsc8_b100 | hio-chan | 94.3 | crossbeam | 111.6 | 1.2 |
| chan/mpsc8_unbounded | hio-chan | 5.1 | kanal | 11.9 | 2.3 |
| chan/multiplex4 | hio-chan | 7.7 | crossfire | 8.5 | 1.1 |
| chan/oneshot_rt | hio-chan | 603.1 | tokio | 566.8 | 0.9 |
| chan/rt_mpmc4_b100 | hio-chan | 16.9 | kanal | 33.7 | 2 |
| chan/rt_mpsc4_b100 | hio-chan | 17.2 | crossfire | 25.2 | 1.5 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 14.5 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 14.4 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 88.2 | kanal | 211.8 | 2.4 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 80.3 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 14.9 | kanal | 36.7 | 2.5 |
| chan/rt_oneshot | hio-chan | 72.7 | tokio | 563.5 | 7.7 |
| chan/rt_select4_rr | hio-chan | 27.4 | kanal | 36.7 | 1.3 |
| chan/rt_select4_typed_rr | hio-chan | 28.5 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 12.9 | crossfire | 14.1 | 1.1 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 10.2 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 11.2 | - | - | - |
| chan/rt_spsc_park | hio-chan | 78 | kanal | 180.1 | 2.3 |
| chan/rt_spsc_park_asym | hio-chan-asym | 70.8 | - | - | - |
| chan/select4_bias | hio-chan | 19.4 | crossfire | 45.3 | 2.3 |
| chan/select4_rand | hio-chan | 31.1 | crossfire | 43 | 1.4 |
| chan/select4_rr | hio-chan | 39.9 | crossfire | 41.1 | 1 |
| chan/spsc_b100 | hio-chan | 18.2 | crossfire | 15 | 0.8 |
| chan/spsc_one | hio-chan | 87.5 | crossbeam | 133 | 1.5 |
| chan/spsc_unbounded | hio-chan | 8.4 | crossfire | 10.9 | 1.3 |
| chan/wg10k | hio-chan-inline | 37,808.2 | crossfire-inline | 37,874.6 | 1 |

### Windows x86_64

#### Windows x86_64 · 8 يادرو

ۋاقىت سەرپىنىڭ بىرلىكى：نانوسېكۇنت（ns）；تېزلىتىش نىسبىتى = رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى / hio نىڭ مېدىيان ۋاقىت سەرپى。

| كۆرۈنۈش | hio نىڭ ئەڭ تېز ئىشقا ئاشۇرۇشى | hio نىڭ مېدىيان ۋاقىت سەرپى | ئەڭ ياخشى رىقابەتچى مەھسۇلات | رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى | تېزلىتىش نىسبىتى |
| --- | --- | ---: | --- | ---: | ---: |
| chan/async_spsc_b100 | hio-chan | 35.6 | crossfire | 32.1 | 0.9 |
| chan/mpmc16_b100 | hio-chan | 28.6 | crossfire | 35.4 | 1.2 |
| chan/mpmc16_unbounded | hio-chan | 28.1 | crossbeam | 36.3 | 1.3 |
| chan/mpmc2_b100 | hio-chan | 28.8 | crossfire | 25.7 | 0.9 |
| chan/mpmc2_unbounded | hio-chan | 37.9 | kanal | 29.3 | 0.8 |
| chan/mpmc4_b100 | hio-chan | 27.3 | crossfire | 33.6 | 1.2 |
| chan/mpmc4_unbounded | hio-chan | 36.2 | kanal | 27.3 | 0.8 |
| chan/mpmc8_b100 | hio-chan | 29.1 | crossfire | 36.2 | 1.2 |
| chan/mpmc8_unbounded | hio-chan | 36.1 | kanal | 29.3 | 0.8 |
| chan/mpsc1_b100 | hio-chan | 53.4 | crossfire | 16.1 | 0.3 |
| chan/mpsc1_unbounded | hio-chan | 30.9 | crossbeam | 29.3 | 1 |
| chan/mpsc16_b100 | hio-chan | 79.6 | crossfire | 51.8 | 0.7 |
| chan/mpsc16_unbounded | hio-chan | 16.9 | kanal | 29.9 | 1.8 |
| chan/mpsc2_b100 | hio-chan | 55.9 | crossfire | 19.8 | 0.4 |
| chan/mpsc2_unbounded | hio-chan | 11.4 | kanal | 25.3 | 2.2 |
| chan/mpsc4_b100 | hio-chan | 64.1 | crossfire | 33.9 | 0.5 |
| chan/mpsc4_unbounded | hio-chan | 13.8 | kanal | 25.6 | 1.9 |
| chan/mpsc8_b100 | hio-chan | 74.4 | crossbeam | 45 | 0.6 |
| chan/mpsc8_unbounded | hio-chan | 15.8 | kanal | 30 | 1.9 |
| chan/multiplex4 | hio-chan | 16.1 | crossfire | 21.4 | 1.3 |
| chan/oneshot_rt | hio-chan | 660.4 | tokio | 389.1 | 0.6 |
| chan/rt_mpmc4_b100 | hio-chan | 35.7 | kanal | 37.3 | 1 |
| chan/rt_mpsc4_b100 | hio-chan | 40.5 | kanal | 35.3 | 0.9 |
| chan/rt_mpsc4_b100_sc | hio-chan-sc | 39.7 | - | - | - |
| chan/rt_mpsc4_local_b100 | hio-chan | 27.5 | - | - | - |
| chan/rt_mpsc4_park | hio-chan | 199 | kanal | 117 | 0.6 |
| chan/rt_mpsc4_park_asym | hio-chan-asym | 527.4 | - | - | - |
| chan/rt_multiplex4 | hio-chan | 29.6 | kanal | 109.9 | 3.7 |
| chan/rt_oneshot | hio-chan | 180.6 | tokio | 419.4 | 2.3 |
| chan/rt_select4_rr | hio-chan | 58.2 | kanal | 92.7 | 1.6 |
| chan/rt_select4_typed_rr | hio-chan | 59.9 | - | - | - |
| chan/rt_spsc_b100 | hio-chan | 31.7 | crossfire | 32.4 | 1 |
| chan/rt_spsc_b100_sc | hio-chan-sc | 31.4 | - | - | - |
| chan/rt_spsc_local_b100 | hio-chan | 21 | - | - | - |
| chan/rt_spsc_park | hio-chan | 160.7 | kanal | 104.8 | 0.7 |
| chan/rt_spsc_park_asym | hio-chan-asym | 485 | - | - | - |
| chan/select4_bias | hio-chan | 68.9 | crossfire | 66.7 | 1 |
| chan/select4_rand | hio-chan | 62.4 | crossfire | 60.5 | 1 |
| chan/select4_rr | hio-chan | 51.9 | crossfire | 58.1 | 1.1 |
| chan/spsc_b100 | hio-chan | 6.2 | crossfire | 18.9 | 3 |
| chan/spsc_one | hio-chan | 122.6 | kanal | 101.1 | 0.8 |
| chan/spsc_unbounded | hio-chan | 4.3 | kanal | 26.9 | 6.3 |
| chan/wg10k | hio-chan-inline | 62,918.1 | crossfire-inline | 95,893.6 | 1.5 |

### Windows aarch64

#### Windows aarch64 · 8 يادرو

ۋاقىت سەرپىنىڭ بىرلىكى：نانوسېكۇنت（ns）；تېزلىتىش نىسبىتى = رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى / hio نىڭ مېدىيان ۋاقىت سەرپى。

| كۆرۈنۈش | hio نىڭ ئەڭ تېز ئىشقا ئاشۇرۇشى | hio نىڭ مېدىيان ۋاقىت سەرپى | ئەڭ ياخشى رىقابەتچى مەھسۇلات | رىقابەتچى مەھسۇلاتنىڭ مېدىيان ۋاقىت سەرپى | تېزلىتىش نىسبىتى |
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
