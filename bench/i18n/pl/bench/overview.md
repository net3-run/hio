## Ocena wydajności

Benchmark wydajności na wielu hostach, rzeczywistym sprzęcie i z natywną kompilacją; biblioteki i środowiska uruchomieniowe biorące udział w porównaniu opisano w szczegółowych sekcjach. Poniższa tabela podsumowuje średni geometryczny współczynnik przyspieszenia implementacji hio względem najlepszego konkurenta w poszczególnych scenariuszach.

| Scenariusz | Współczynnik przyspieszenia |
|---|---|
| sync/mutex_lock | ×12.2 |
| sync/sem_round | ×8 |
| sync/mpsc_pair | ×7 |
| timer/arm_cancel | ×5 |
| buf/split_view | ×4.7 |
| sync/notify_pingpong | ×4.5 |
| buf/clone_handle | ×4 |
| timer/fire_batch | ×3.7 |
| sync/oneshot_rt | ×3.2 |
| spawn/yield_rt | ×3 |
| spawn/done | ×2.1 |
| chan/spsc_unbounded | ×2 |
| chan/spsc_b100 | ×2 |
| chan/select4_bias | ×1.9 |
| req/http_keepalive | ×1.8 |
| req/https_keepalive | ×1.6 |
| chan/mpmc4_b100 | ×1.6 |
| chan/mpmc2_b100 | ×1.5 |
| chan/mpmc8_b100 | ×1.5 |
| chan/mpsc4_b100 | ×1.4 |
| chan/mpsc2_b100 | ×1.4 |
| chan/mpmc16_b100 | ×1.4 |
| chan/mpsc1_b100 | ×1.1 |
| net/uds_echo_64k | ×1.1 |
| chan/mpsc8_b100 | ×1 |
| buf/alloc_free_64k | ×1 |
| net/tcp_pipe_64k | ×1 |
| chan/async_spsc_b100 | ×1 |
| buf/alloc_free_1m | ×1 |
| buf/alloc_free_4k | ×1 |
| chan/oneshot_rt | ×0.9 |
| net/tcp_echo_64b | ×0.9 |
| buf/alloc_free_64b | ×0.9 |
| net/udp_pingpong | ×0.9 |
| chan/select4_rand | ×0.9 |
| buf/fill | ×0.9 |
| net/tcp_conn_rate | ×0.9 |
| chan/mpsc16_b100 | ×0.9 |
| fs/seq_read_1m | ×0.8 |
| chan/spsc_one | ×0.8 |
| chan/select4_rr | ×0.8 |
| slab/insert_remove | ×0.8 |
| chan/mpmc2_unbounded | ×0.8 |
| chan/mpmc16_unbounded | ×0.8 |
| fs/seq_write_1m | ×0.7 |
| chan/mpsc1_unbounded | ×0.7 |
| slab/lookup_hot | ×0.7 |
| chan/mpmc8_unbounded | ×0.7 |
| chan/multiplex4 | ×0.6 |
| chan/mpsc2_unbounded | ×0.6 |
| chan/mpsc8_unbounded | ×0.6 |
| chan/wg10k | ×0.6 |
| chan/mpsc4_unbounded | ×0.6 |
| chan/mpmc4_unbounded | ×0.6 |
| chan/mpsc16_unbounded | ×0.6 |
| fs/rand_read_4k | ×0.4 |
| fs/open_close | ×0.4 |
| fs/writev_batch | ×0.3 |

![Geometryczna średnia współczynnika przyspieszenia hio względem najlepszego konkurenta](https://x-0.kdns.fr/KvwuNeWWTTLy8i0Md-Sw7RUJbQeCEoa4EmrWbbbQ6MQ)

Dane zebrano za pomocą `./bench/bench.js` podczas natywnej kompilacji na poszczególnych hostach; dla próbek przyjęto medianę.
