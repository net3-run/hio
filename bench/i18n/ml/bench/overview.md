## പ്രകടന മൂല്യനിർണ്ണയം

11 ഹോസ്റ്റുകളിൽ റിയൽ-മഷിൻ നേറ്റീവ് കംപൈലേഷൻ ബെഞ്ച്മാർക്കിംഗ് നടത്തി; താരതമ്യത്തിൽ പങ്കെടുക്കുന്ന ലൈബ്രികളും റൺ‌ടൈമുകളും വിശദാംശ വിഭാഗത്തിൽ കാണുക. മൊത്തം 103 താരതമ്യ സാധ്യമായ സിനാരിയോകളുടെ ജ്വമീട്രിക് മീൻ സ്പീഡ്-അപ്പ് ×1.4 ആണ്; വിഭാഗം അടിസ്ഥാനമാക്കി താഴെ നൽകുന്നു; ഓരോ സിനാരിയോയും ഒരിക്കൽ മാത്രം കണക്കിലെടുക്കുന്നു, കൂടുതൽ സിനാരിയോകളുള്ള വിഭാഗങ്ങൾ മറ്റുള്ളവയെ മറികടക്കുന്നത് ഒഴിവാക്കാൻ.

### ജ്യാമിതീയ ശരാശരി ഓവർവ്യൂ

| വിഭാഗം | സീൻ കണക്കം | ജ്യാമിതീയ ശരാശരി ത്വരണ അനുപാതം |
| --- | ---: | ---: |
| ആകെ | 103 | 1.4 |
| sync | 7 | 6.6 |
| dns | 5 | 4.4 |
| timer | 3 | 3.7 |
| signal | 2 | 3 |
| spawn | 7 | 2.6 |
| queue | 9 | 1.4 |
| buf | 7 | 1.4 |
| tls | 4 | 1.1 |
| fs | 5 | 1.1 |
| net | 8 | 1 |
| chan | 36 | 1 |
| req | 4 | 1 |
| slab | 6 | 0.6 |

### പ്ലാറ്റ്ഫോം വിഭജനം

#### Linux x86_64（5 ഹോസ്റ്റുകൾ）

| വിഭാഗം | സീൻ കണക്കം | ജ്യാമിതീയ ശരാശരി ത്വരണ അനുപാതം |
| --- | ---: | ---: |
| എല്ലാം | 103 | 1.3 |
| sync | 7 | 4.7 |
| dns | 5 | 3.4 |
| timer | 3 | 3 |
| signal | 2 | 2.4 |
| spawn | 7 | 2 |
| buf | 7 | 1.5 |
| queue | 9 | 1.4 |
| tls | 4 | 1.1 |
| fs | 5 | 1 |
| req | 4 | 0.9 |
| chan | 36 | 0.9 |
| net | 8 | 0.8 |
| slab | 6 | 0.6 |

#### Linux aarch64 (2 ഹോസ്റ്റുകൾ)

| വിഭാഗം | സീൻ കണക്കം | ജ്യാമിതീയ ശരാശരി ത്വരണ അനുപാതം |
| --- | ---: | ---: |
| എല്ലാം | 99 | 1.3 |
| timer | 3 | 6.6 |
| sync | 7 | 5.2 |
| dns | 5 | 3.3 |
| signal | 1 | 2.7 |
| spawn | 5 | 2.6 |
| buf | 7 | 1.5 |
| queue | 9 | 1.3 |
| fs | 5 | 1 |
| net | 7 | 1 |
| chan | 36 | 1 |
| req | 4 | 0.9 |
| tls | 4 | 0.9 |
| slab | 6 | 0.7 |

#### macOS aarch64（2 ഹോസ്റ്റുകൾ）

| വിഭാഗം | സീൻ കണക്കം | ജ്യാമിതീയ ശരാശരി ത്വരണ അനുപാതം |
| --- | ---: | ---: |
| ആകെ | 103 | 1.7 |
| sync | 7 | 23.1 |
| signal | 2 | 6.1 |
| dns | 5 | 6 |
| timer | 3 | 3.4 |
| spawn | 7 | 3.3 |
| queue | 9 | 1.5 |
| chan | 36 | 1.2 |
| net | 8 | 1.1 |
| buf | 7 | 1 |
| fs | 5 | 1 |
| req | 4 | 1 |
| tls | 4 | 1 |
| slab | 6 | 0.6 |

#### Windows x86_64 (1 ഹോസ്റ്റ്)

| വിഭാഗം | സീൻ കണക്കം | ജ്യാമിതീയ ശരാശരി ത്വരണ അനുപാതം |
| --- | ---: | ---: |
| ആകെ | 97 | 1.7 |
| dns | 5 | 9 |
| sync | 7 | 6.3 |
| timer | 3 | 4.2 |
| tls | 4 | 2.8 |
| spawn | 5 | 2.5 |
| queue | 9 | 1.9 |
| buf | 7 | 1.6 |
| chan | 36 | 1.2 |
| net | 6 | 1.1 |
| req | 4 | 1.1 |
| fs | 5 | 1.1 |
| slab | 6 | 0.8 |

#### Windows aarch64 (1 ഹോസ്റ്റ്)

| വിഭാഗം | സീൻ കണക്കം | ജ്യാമിതീയ ശരാശരി ത്വരണ അനുപാതം |
| --- | ---: | ---: |
| എല്ലാം | 97 | 1.5 |
| dns | 5 | 8 |
| spawn | 5 | 7.3 |
| sync | 7 | 5.1 |
| timer | 3 | 3.8 |
| buf | 7 | 1.5 |
| queue | 9 | 1.4 |
| fs | 5 | 1.3 |
| req | 4 | 1.1 |
| net | 6 | 1.1 |
| chan | 36 | 1 |
| tls | 4 | 1 |
| slab | 6 | 0.6 |

### സീൻ തുകച്ചേർച്ച

താഴെയുള്ള ടേബിളിൽ ഓരോ സീനിൽ ഏറ്റവും വേഗമുള്ള hio ഇംപ്ലമെന്റേഷനും ഏറ്റവും മികച്ച പ്രതിയോഗിയും നൽകുന്നു. ത്വരണ അനുപാതം ന്യായതാ ഗ്രൂപ്പിംഗ് പ്രകാരം കണക്കിനെടുക്കുന്നു: പേജ് കാഷ് മോഡ് (buffered / direct), റട്ടൈം ത്രെഡ് കണക്കം, ഹാർഡ്വെയർ തലം (പ്രീസെറ്റ്, പേജ് സൈസ്, പോളിംഗ് നിയമവിധാനം, NAPI, റിംഗ് ഡെപ്ത്, ബ്ലോക്കിംഗ് പൂൾ) എന്നിവ മൊത്തം ഒന്നേയുള്ള വരികൾ മാത്രം ഒരേ ഗ്രൂപ്പിൽ ഉൾപ്പെടുത്താം; വ്യത്യസ്ത ഗ്രൂപ്പുകൾ തമ്മിൽ ശരാശരി കാണാൻ പാടില്ല. ഹോസ്റ്റുകൾ തമ്മിൽ ചേർക്കുമ്പോൾ, സമയം ഓരോ ഹോസ്റ്റിലെയും മീഡിയനുകളുടെ ജ്യാമിതീയ ശരാശരി ആണ്; ഇംപ്ലമെന്റേഷൻ നാമം ഓരോ ഹോസ്റ്റിലും യഥാർത്ഥം ജയിച്ച ലൈബ്രറിയെ സൂചിപ്പിക്കുന്നു; സമയവും ത്വരണ അനുപാതത്തിന്റെയും യൂണിറ്റുകൾ മുകളിലെ ടേബിളിലെതുല്യം.

| സീൻ | ഗ്രൂപ്പ് | hio ഇംപ്ലമെന്റേഷൻ | ഏറ്റവും മികച്ച പ്രതിയോഗി | hio മീഡിയൻ സമയം | പ്രതിയോഗി മീഡിയൻ സമയം | ത്വരണ അനുപാതം |
| --- | --- | --- | --- | ---: | ---: | ---: |
| dns/singleflight_64 | buffered / t1 / p:balanced interrupt | hio | tokio-udp | 203,034.7 | 3,526,043.1 | 17.4 |
| dns/codec_encode_query | buffered / t0 / p:legacy | hio | hickory | 47.1 | 723.5 | 15.4 |
| timer/fire_batch_virtual | buffered / t1 / p:legacy | hio | tokio-ct | 62,619.6 | 756,763.1 | 12.1 |
| sync/mutex_lock | buffered / t1 / p:legacy | hio | tokio-ct | 7.2 | 81.6 | 11.4 |
| sync/rwlock_write | buffered / t1 / p:legacy | hio | tokio-ct | 6.9 | 78.2 | 11.3 |
| sync/rwlock_read | buffered / t1 / p:legacy | hio | tokio-ct | 7.9 | 77 | 9.8 |
| sync/sem_round | buffered / t1 / p:legacy | hio | tokio-ct | 10.5 | 82.5 | 7.8 |
| sync/mpsc_pair | buffered / t1 / p:legacy | hio | tokio-ct | 22.6 | 142.2 | 6.3 |
| queue/spsc_seg_round | buffered / t0 / p:legacy | hio-spsc-seg | crossbeam-seg | 7 | 42.8 | 6.1 |
| dns/codec_decode_reply_a4 | buffered / t0 / p:legacy | hio | hickory | 175.5 | 985.5 | 5.6 |
| spawn/blocking_batch64 | buffered / t1 / p:balanced interrupt | hio | tokio | 327,144.5 | 1,372,196.1 | 4.2 |
| queue/one_round | buffered / t0 / p:legacy | hio-one | crossbeam | 4.9 | 20.5 | 4.1 |
| buf/split_view | buffered / t0 / p:legacy | hio-local | bytes | 5.5 | 22 | 4 |
| sync/notify_pingpong | buffered / t1 / p:legacy | hio | tokio-ct | 99.7 | 389.9 | 3.9 |
| timer/arm_cancel | buffered / t1 / p:legacy | hio | compio/smol | 38.3 | 141.7 | 3.7 |
| spawn/blocking_batch64 | buffered / t1 / p:legacy | hio | tokio | 126,064.4 | 463,424 | 3.7 |
| buf/clone_handle | buffered / t0 / p:legacy | hio-local | bytes | 5.9 | 20.5 | 3.5 |
| spawn/done | buffered / t1 / p:legacy | hio | tokio-ct/monoio/compio/smol | 91.1 | 316.7 | 3.5 |
| queue/spsc_seg_xthread | buffered / t0 / p:legacy | hio-spsc-seg | crossbeam-seg | 930,482.9 | 2,952,383.7 | 3.2 |
| signal/recv_one | buffered / t1 / p:legacy | hio | tokio | 1,194.4 | 3,766.2 | 3.2 |
| signal/recv_one | buffered / t1 / p:balanced interrupt | hio | tokio | 2,458.7 | 7,208.8 | 2.9 |
| chan/rt_oneshot | buffered / t1 / p:legacy | hio-chan | tokio | 191.5 | 514.7 | 2.7 |
| spawn/yield_rt | buffered / t1 / p:legacy | hio | smol/compio | 33.5 | 76.7 | 2.3 |
| sync/oneshot_rt | buffered / t1 / p:legacy | hio | tokio-ct | 49.2 | 109.5 | 2.2 |
| spawn/many_batch | buffered / t1 / p:legacy | hio | monoio/compio/smol | 4,223.4 | 9,358 | 2.2 |
| chan/rt_multiplex4 | buffered / t1 / p:legacy | hio-chan | kanal/tokio | 39.8 | 82.8 | 2.1 |
| spawn/blocking_round | buffered / t1 / p:balanced interrupt | hio | tokio | 24,204.8 | 48,035.8 | 2 |
| chan/spsc_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 17.1 | 28.8 | 1.7 |
| dns/local_udp_query | buffered / t1 / p:balanced interrupt | hio | tokio-udp | 78,647.2 | 132,057 | 1.7 |
| net/tcp_echo_multi_64 | buffered / t1 / p:balanced interrupt | hio | tokio | 341,455.7 | 544,495.2 | 1.6 |
| spawn/blocking_round | buffered / t1 / p:legacy | hio | tokio | 11,407.3 | 17,928.3 | 1.6 |
| chan/mpsc16_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/crossfire | 24.8 | 33.9 | 1.4 |
| fs/writev_batch | buffered / t1 / p:balanced interrupt | hio | compio | 24,083.2 | 31,339.4 | 1.3 |
| chan/mpsc4_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 24.2 | 28.8 | 1.2 |
| tls/handshake_resume | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 892,687.2 | 1,061,949.1 | 1.2 |
| chan/wg10k | buffered / t0 / p:legacy | hio-chan-inline | crossfire-inline | 70,039.4 | 82,878.1 | 1.2 |
| timer/timeout_ready | buffered / t1 / p:legacy | hio | compio/tokio-ct | 6.4 | 7.6 | 1.2 |
| chan/mpmc16_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/flume | 35.8 | 42 | 1.2 |
| chan/mpsc8_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 27.5 | 32.2 | 1.2 |
| chan/rt_mpmc4_b100 | buffered / t1 / p:legacy | hio-chan | kanal | 45.9 | 53.2 | 1.2 |
| net/uds_echo_64k | buffered / t1 / p:balanced interrupt | hio | monoio/smol/tokio | 14,882,369.5 | 16,967,818.6 | 1.1 |
| chan/rt_mpsc4_b100 | buffered / t1 / p:legacy | hio-chan | kanal/crossfire | 40.3 | 45.8 | 1.1 |
| queue/spsc_round_b1024 | buffered / t0 / p:legacy | hio-spsc | rtrb | 6.8 | 7.7 | 1.1 |
| fs/rand_read_4k | buffered / t1 / p:balanced interrupt | hio | compio/tokio | 4,437.9 | 5,001.1 | 1.1 |
| chan/select4_bias | buffered / t0 / p:legacy | hio-chan | crossfire | 105.9 | 119.3 | 1.1 |
| net/udp_batch_64 | buffered / t1 / p:balanced interrupt | hio | monoio/tokio/smol/compio | 859,919.1 | 965,417.5 | 1.1 |
| queue/mpmc_seg_round | buffered / t0 / p:legacy | hio-mpmc-seg | crossbeam-seg | 37.9 | 42.3 | 1.1 |
| fs/open_close | buffered / t1 / p:balanced interrupt | hio | compio/smol/tokio | 8,255.7 | 8,948 | 1.1 |
| tls/handshake_full | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 1,038,161.8 | 1,116,157.3 | 1.1 |
| chan/rt_spsc_b100 | buffered / t1 / p:legacy | hio-chan | crossfire | 32.5 | 34.9 | 1.1 |
| tls/pipe_64k | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 23,210,193.7 | 24,941,319.7 | 1.1 |
| req/http_concurrent_16 | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct/reqwest | 28,108.1 | 29,811.2 | 1.1 |
| chan/rt_select4_rr | buffered / t1 / p:legacy | hio-chan | kanal/tokio | 79 | 83.7 | 1.1 |
| tls/echo_4k | buffered / t1 / p:balanced interrupt | hio | tokio-rustls | 85,861.3 | 89,302.8 | 1 |
| slab/dense_lookup_hot | buffered / t0 / p:legacy | hio-dense | slab | 1.7 | 1.7 | 1 |
| chan/mpmc8_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossbeam/flume | 36.6 | 37.2 | 1 |
| chan/mpsc2_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 28 | 28.4 | 1 |
| queue/mpmc_seg_xthread4 | buffered / t0 / p:legacy | hio-mpmc-seg | crossbeam-seg | 3,112,036.6 | 3,136,765.2 | 1 |
| net/tcp_pipe_64k | buffered / t1 / p:balanced interrupt | hio | compio/monoio/tokio/smol | 31,068,236.2 | 31,249,561.9 | 1 |
| buf/alloc_free_64b | buffered / t0 / p:legacy | hio-local/hio-aligned | vec/bytes | 27.9 | 27.8 | 1 |
| buf/alloc_free_64k | buffered / t0 / p:legacy | hio-local/hio-aligned | bytes/vec | 261.1 | 259.6 | 1 |
| chan/spsc_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/std/crossbeam | 57.5 | 57 | 1 |
| buf/alloc_free_1m | buffered / t0 / p:legacy | hio-local | bytes/vec | 355.2 | 349.7 | 1 |
| req/http_keepalive | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct | 79,838.2 | 78,368 | 1 |
| queue/mpmc_round_b1024 | buffered / t0 / p:legacy | hio-mpmc | crossbeam | 20.2 | 19.7 | 1 |
| buf/alloc_free_4k | buffered / t0 / p:legacy | hio-local | bytes/vec | 65.1 | 63.2 | 1 |
| chan/async_spsc_b100 | buffered / t1 / p:legacy | hio-chan | crossfire | 36.5 | 34.7 | 1 |
| chan/mpmc4_b100 | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 101 | 95.3 | 0.9 |
| buf/fill | buffered / t0 / p:legacy | hio-local | vec/bytes | 72.1 | 67.4 | 0.9 |
| chan/oneshot_rt | buffered / t1 / p:legacy | hio-chan | crossfire/tokio | 520.9 | 486.4 | 0.9 |
| fs/seq_write_1m | buffered / t1 / p:balanced interrupt | hio | smol/compio/tokio | 45,939,788.6 | 42,587,836.2 | 0.9 |
| fs/seq_read_1m | buffered / t1 / p:balanced interrupt | hio | compio/tokio | 15,413,191.9 | 14,174,349.4 | 0.9 |
| req/http_body_64k | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct/reqwest | 147,673.9 | 133,947.5 | 0.9 |
| req/https_keepalive | buffered / t1 / p:balanced interrupt | hio-req | hyper-ct/reqwest | 98,433.3 | 88,476.3 | 0.9 |
| net/tcp_conn_rate | buffered / t1 / p:balanced interrupt | hio | compio/tokio/monoio | 166,388.8 | 147,614 | 0.9 |
| chan/mpsc1_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam | 33.6 | 29.4 | 0.9 |
| chan/mpsc8_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 198 | 171 | 0.9 |
| chan/mpmc8_b100 | buffered / t0 / p:legacy | hio-chan | crossbeam/crossfire/kanal | 114.4 | 97.2 | 0.8 |
| chan/multiplex4 | buffered / t0 / p:legacy | hio-chan | crossfire | 44.2 | 37.2 | 0.8 |
| slab/gen_lookup_hot | buffered / t0 / p:legacy | hio-gen | slotmap/slab | 1.9 | 1.6 | 0.8 |
| chan/spsc_one | buffered / t0 / p:legacy | hio-chan | crossbeam/crossfire/kanal | 374.7 | 312.8 | 0.8 |
| chan/mpmc16_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/kanal/crossbeam/flume | 143.6 | 116.1 | 0.8 |
| chan/mpsc4_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 153.3 | 122.6 | 0.8 |
| slab/dense_insert_remove | buffered / t0 / p:legacy | hio-dense | slab | 4.4 | 3.5 | 0.8 |
| chan/select4_rand | buffered / t0 / p:legacy | hio-chan | crossfire | 168.1 | 132.5 | 0.8 |
| net/udp_pingpong | buffered / t1 / p:balanced interrupt | hio | monoio/compio/tokio/smol | 29,049.7 | 22,883.4 | 0.8 |
| chan/mpsc16_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 250.9 | 195.8 | 0.8 |
| chan/mpmc4_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/crossbeam/flume | 41.3 | 32.1 | 0.8 |
| chan/rt_spsc_park | buffered / t1 / p:legacy | hio-chan | kanal | 222.8 | 168 | 0.8 |
| net/tcp_echo_64b | buffered / t1 / p:balanced interrupt | hio | compio/tokio/smol/monoio | 32,962.6 | 24,735.1 | 0.8 |
| chan/mpmc2_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/kanal/crossbeam | 85.8 | 63.9 | 0.7 |
| net/tcp_proxy_4k | buffered / t1 / p:balanced interrupt | hio | monoio/tokio/compio | 77,320.1 | 56,443.1 | 0.7 |
| chan/mpsc2_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/kanal | 120.8 | 86.9 | 0.7 |
| chan/select4_rr | buffered / t0 / p:legacy | hio-chan | crossfire | 167.9 | 120.2 | 0.7 |
| dns/cache_hit | buffered / t1 / p:balanced interrupt | hio | tokio-table | 25.6 | 17.7 | 0.7 |
| chan/rt_mpsc4_park | buffered / t1 / p:legacy | hio-chan | kanal | 289 | 189.1 | 0.7 |
| chan/mpmc2_unbounded | buffered / t0 / p:legacy | hio-chan | kanal/crossfire/flume/crossbeam | 46.9 | 29.6 | 0.6 |
| slab/gen_insert_remove | buffered / t0 / p:legacy | hio-gen | slotmap/slab | 5.3 | 3.3 | 0.6 |
| slab/lookup_hot | buffered / t0 / p:legacy | hio-slab | slotmap/slab | 3 | 1.6 | 0.5 |
| queue/mpmc_xthread4_b1024 | buffered / t0 / p:legacy | hio-mpmc | crossbeam | 6,168,334.7 | 3,274,579.3 | 0.5 |
| queue/spsc_xthread_b1024 | buffered / t0 / p:legacy | hio-spsc | rtrb/crossbeam | 1,529,531.1 | 769,093.8 | 0.5 |
| chan/mpsc1_b100 | buffered / t0 / p:legacy | hio-chan | crossfire/crossbeam/std/kanal | 125.4 | 58.9 | 0.5 |
| slab/insert_remove | buffered / t0 / p:legacy | hio-slab | slotmap/slab | 11.2 | 3.3 | 0.3 |

![hio യുടെ ഏറ്റവും മികച്ച പ്രതിസർഗ്ഗവുമായി താരതമ്യം ചെയ്ത ജ്വമീട്രിക് മീൻ സ്പീഡ്-അപ്പ് റേഷിയോ](https://x-0.kdns.fr/_S_8dvyXAP2Wpqs792r98LSodYGohlbaSgrQr4Sp-CY)


`./bench/bench.js` വഴി ഓരോ ഹോസ്റ്റിലും നേട്ട് കോംപൈലായി ഡാറ്റ സമാഹരിച്ചിരിക്കുന്നു; സാമ്പിളുകൾ മീഡിയൻ എടുക്കുന്നു; സാമ്പിളിന്റെ അളവ് വ്യതിയാനം മീഡിയനിൽ 10% കൂടുതലോ, അല്ലെങ്കിൽ P95 മീഡിയനിൽ 1.5 മടങ്ങ് കൂടുതലാണോ എങ്കിൽ വീണ്ടും പരിശോധിക്കുന്നു, വ്യത്യാസത കുറഞ്ഞ ഗ്രൂപ്പ് തിരഞ്ഞെടുത്ത് വീണ്ടും പരിശോധിച്ച തവണകൾ രേഖപ്പെടുത്തുന്നു. പാസ് ചെയ്ത വരികളും മറ്റ് വരികളുടെയും മുഴുവൻ രേഖപ്പെടുത്തപ്പെട്ട ഡാറ്റ `bench/bench/data/*.json`-ൽ സൂക്ഷിക്കുന്നു, ഏതെങ്കിലും ശരാശരിയിൽ പങ്കെടുക്കുന്നില്ല.