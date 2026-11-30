# hio

ਕਰੌਸ-ਪਲੈਟਫਾਰਮ, ਪ੍ਰਤੀ-ਕੋਰ ਇੱਕ-ਥ੍ਰੈਡ, ਘੱਟ-ਮੈਮੋਰੀ ਅਸਿੰਕਰਨ ਰੰਟਟਾਈਮ, ਜੋ ਸਟੋਰੇਜ਼ ਇੰਜਿਨ ਅਤੇ ਮਲਟੀ-ਪਾਥ ਨੈਟਵਰਕ ਟ੍ਰਾਂਸਫ਼ਰ ਲਈ ਖਾਸ ਤੌਰ 'ਤੇ ਡਿਜ਼ਾਈਨ ਕੀਤਾ ਗਿਆ ਹੈ।

ਹਰ ਐਕਜ਼ੀਕਿਊਸ਼ਨ ਕੋਰ ਆਪਣਾ ਨਿਜੀ ਈਵੈਂਟ ਲੂਪ ਅਤੇ ਮੈਮੋਰੀ ਪੂਲ ਸੁਤੰਤਰ ਤੌਰ 'ਤੇ ਚਲਾਉਂਦਾ ਹੈ, ਹਾਟ ਪਾਥ ਦੀਆਂ ਐਟੋਮਿਕ ਓਪਰੇਸ਼ਨਾਂ ਅਤੇ ਲੌਕ ਟਕਰਾਅ ਨੂੰ ਖ਼ਤਮ ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਅਤੇ ਉੱਚ ਕਨਕਰੈਂਸੀ ਦੀ ਭਾਰੀ ਭਰਮਾਰ ਲੰਘਣ ਤੋਂ ਬਾਅਦ ਖਾਲੀ ਭੌਤਿਕ ਮੈਮੋਰੀ ਆਪਣੇ-ਆਪ ਓਪਰੇਟਿੰਗ ਸਿਸਟਮ ਨੂੰ ਵਾਪਸ ਕਰ ਦਿੱਤੀ ਜਾਂਦੀ ਹੈ।

## ਮੁੱਖ ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ

- ਏਕ-ਕੋਰ ਸਕੇਜੂਲਿੰਗ: 56 ਬਾਈਟ offset-counting task header, 2 KB fixed ready ring ਜੋ intrusive overflow linked list ਨਾਲ ਜੁੜਿਆ ਹੈ, 4 KB bitmap-based hierarchical time wheel, ਏਕ-ਕੋਰ resident memory 64 KB ਤੋਂ ਘੱਟ, ਹੌਟ ਪਾਥ 'ਤੇ ਜ਼ੀਰੋ atomic instructions।
- ਭੌਤਿਕ ਪੇਜ਼ ਦੀ ਲਚਕਦਾਰ ਰੀਕਾਵਰੀ: 4 KB ਮਾਈਕ੍ਰੋ-ਪੇਜ਼ ਦੋ-ਤਹਿ ਬਿਟਮੈਪ ਸਲਾਟ ਟੇਬਲ ਮੋਨੋਟੋਨਿਕ ਜਨਰੇਸ਼ਨ ਨੀਵਾਂਤਾ ਦੇ ਨਾਲ ਗਲਤ ਮਿਸ਼ ਦਾ ਖਿਤਾਬਾ, ਪੰਜ-ਤਹਿ ਪੇਜ਼-ਅਲਾਈਨਡ ਬਫ਼ਰ ਪੂਲ ਸਲਾਈਡਿੰਗ ਵਾਟਰਮਾਰਕ ਅਨੁਸਾਰ ਭੌਤਿਕ ਮੈਮੋਰੀ ਆਪਣੇ-ਆਪ ਵਾਪਸ ਕਰਦਾ ਹੈ, ਇੱਕ ਲੱਖ ਖਾਲੀ ਕਨਕਸ਼ਨਾਂ ਲਈ ਯੂਜ਼ਰ-ਸਪੇਸ ਮੈਮੋਰੀ 13 MB ਤੋਂ ਘੱਟ।
- ਮੂਲ ਕ੍ਰਾਸ-ਪਲੇਟਫਾਰਮ ਡ੍ਰਾਈਵਰ: Linux ਮੌਕੇ ਕਰਨਲ (5.1+) ਵਿੱਚ ਡਿਫੌਲਟ ਵਜੋਂ `io_uring` ਦੀ ਵਰਤੋਂ ਕਰਦਾ ਹੈ ਅਤੇ ਕਰਨਲ ਓਫਲੋਡ ਰੱਖਦਾ ਹੈ, ਪੁਰਾਣੇ ਕਰਨਲ ਜਾਂ ਪਾਬੰਦੀ-ਵਾਲੇ ਕੰਟੇਨਰਾਂ ਵਿੱਚ ਆਪੇ ਹੀ `epoll` 'ਤੇ ਵਾਪਸ ਆਉਂਦਾ ਹੈ, `RuntimeBuilder::backend` / `Backend` ਜਾਂ `HIO_LINUX_BACKEND` ਨਾਲ ਨਿਰਧਾਰਤ ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ, ਅਤੇ `Runtime::backend()` ਨਾਲ ਅਸਲ ਬੈਕਐਂਡ ਦੀ ਜਾਂਚ ਕੀਤੀ ਜਾ ਸਕਦੀ ਹੈ; macOS ਬਿਗ.ਲਿਟਲ ਕੋਰ ਸਰਵਿਸ ਲੇਵਲ ਅਤੇ ਈਵੈਂਟ ਬਾਈਟ ਹਿੰਟਾਂ ਨਾਲ ਅਨੁਕੂਲ ਹੁੰਦਾ ਹੈ; Windows ਜੀਰੋ-ਬਾਈਟ ਲਿਵਨੈਸ ਡਿਟੈਕਸ਼ਨ ਅਤੇ ਨੌ-ਥ੍ਰੈਡ I/O ਰਿੰਗ ਸੰਯੋਜਿਤ ਕਰਦਾ ਹੈ। ਹਰ ਪਲੇਟਫਾਰਮ ਅਲੱਗ-ਅਲੱਗ ਪੈਕੇਜ ਵਿੱਚ ਵੱਖ ਕੰਪਾਈਲ ਹੁੰਦਾ ਹੈ।
- ਪਲੇਟਫਾਰਮ-ਆਧਾਰਿਤ ਅਨੁਕੂਲਨ: ਬਿਲਡ ਸਮੇਂ ਹੇਠਲੀ-ਸ਼ਕਤੀ ਮੋਡ, cgroup CPU ਕੁਆਟਾ ਅਤੇ NUMA ਸਥਾਨਕ ਨੋਡ ਦੀ ਜਾਂਚ ਕੀਤੀ ਜਾਂਦੀ ਹੈ, ਆਪੇ ਹੀ ਇੰਟਰਰਿਪਟ ਉਡੀਕ 'ਤੇ ਬਦਲਦਾ ਹੈ, ਕਰਨਲ ਪੋਲਿੰਗ ਥ੍ਰੈਡ ਤੋਂ ਬਚਾਉਂਦਾ ਹੈ ਅਤੇ ਸਥਾਨਕ ਨੋਡ 'ਤੇ ਰਿੰਗ ਕਤਾਰਾਂ ਦੇ ਕੇਂਦਰਿਤ ਕਰਦਾ ਹੈ; ਬਲਾਕਿੰਗ ਥ੍ਰੈਡ ਪਲੇਟਫਾਰਮ ਅਨੁਸਾਰ ਹੇਠਲੇ ਪੱਧਰ 'ਤੇ ਡਿਗ੍ਰੇਡ ਹੁੰਦੇ ਹਨ (macOS ਪਿੱਛੇ-ਮੇਨ ਸਰਵਿਸ ਲੇਵਲ, Windows EcoQoS, Linux ਊਰਜਾ-ਕੁਸ਼ਲ ਕੋਰ ਸੈਟ ਤੱਕ ਸੀਮਿਤ), `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL` ਨਾਲ ਓਵਰਰਾਈਡ ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ।
- ਯੋਗਤਾ ਦੇ ਲੰਬਵਤ ਸਲਾਈਸ: ਨੈਟਵਰਕ ਫ਼ਾਊਂਡੇਸ਼ਨ, ਸਟ੍ਰੀਮਿੰਗ ਟ੍ਰਾਂਸਫ਼ਰ, ਡੈਟਾਗ੍ਰਾਮ, ਲੋਕਲ ਡੋਮੇਨ ਸਾਕਟ, ਫ਼ਾਈਲ ਪੜ੍ਹਨ-ਲਿਖਣ, ਡੋਮੇਨ ਰਿਜ਼ੋਲਿਊਸ਼ਨ, ਏਨਕ੍ਰਿਪਟਿਡ ਟ੍ਰਾਂਸਪੋਰਟ ਅਤੇ ਹੈਪਰਟੈਕਸਟ ਰਿਕੁੈਸ਼ਟ ਇੱਕ ਦੂਜੇ ਤੋਂ ਅਲੱਗ ਹਨ, ਆਵਸ਼ਯਕਤਾ ਅਨੁਸਾਰ ਫ਼ੀਚਰ ਚਾਲੂ ਕਰਨੇ ਹਨ, ਚਾਲੂ ਨਹੀਂ ਕੀਤੇ ਮੋਡਿਊਲ ਲਈ ਜ਼ੀਰੋ ਕੰਪਾਈਲੇਸ਼ਨ ਖ਼ਰਚ।
- ਸ਼ੁੱਧ ਮਾਲਕੀ ਭਾੜਾ: ਸਾਰੇ-ਸਟੈਕ ਮਾਲਕੀ ਭਾੜਾ ਅਤੇ ਮੈਨੇਜਡ ਵਿੰਡੋ ਜ਼ੀਰੋ-ਕਾਪੀ ਮਾਡਲ 'ਤੇ ਅਧਾਰਿਤ, ਏਨਕ੍ਰਿਪਟਿਡ ਸਟ੍ਰੀਮ ਬਿਨਾਂ ਦੋਹਰੇ ਬਫ਼ਰ ਜਗ੍ਹਾ-ਤੇ ਏਨਕ੍ਰਿਪਸ਼ਨ/ਡੀਕ੍ਰਿਪਸ਼ਨ ਵਰਤਦੀ ਹੈ ਅਤੇ ਕਿਰਨਲ ਓਫ਼ਲੋਡ ਦਾ ਸਮਰਥਨ ਕਰਦੀ ਹੈ, ਰਿਕੁੈਸ਼ਟ ਇੰਜਿਨ ਇਨਲਾਈਨ ਸਾਈਟ ਕੀ ਅਤੇ ਸ਼ਬਦ-ਆਕਾਰ ਵੈਕਟਰ ਸਕੈਨਿੰਗ ਵਰਤਦਾ ਹੈ।

## ਪ੍ਰਫਾਰਮੈਂਸ ਐਵਾਲਊਏਸ਼ਨ

11 real machines 'ਤੇ same-machine basis 'ਤੇ, `tokio`, `smol`, `compio`, `monoio` ਅਤੇ ਕਈ types ਦੀਆਂ channel, queue, byte buffer ਲਾਇਬਰੇਰੀਆਂ ਨਾਲ comparison, Linux (x86_64, aarch64), macOS ਅਤੇ Windows ਦੇ coverage, ਕੁੱਲ 100 comparable scenarios।

ਉੱਤਮ competitor ਨਾਲ geometric mean speedup ratio (1 ਤੋਂ ਵੱਧ ਦਰਸਾਉਂਦਾ ਹੈ ਕਿ hio ਤੇਜ਼ ਹੈ):

| Platform | Hosts count | Speedup ratio |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Synchronous primitives, DNS resolution, signals, timers ਅਤੇ task spawning 'ਤੇ clear lead; network small-packet echo ਅਤੇ slot table 'ਤੇ ਹਾਲੇ ਪਿੱਛੇ ਹੈ, gap ਅਤੇ improvement items [issue](https://atomgit.com/net3/hio/tree/main/issue/todo) 'ਚ record ਕੀਤੇ ਗਏ ਹਨ। Categorized summary, scenario-wise comparison ਅਤੇ machine-wise details [evaluation report](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md) 'ਚ ਦੇਖੋ।

## ਪੈਕੇਜ਼ ਦਾ ਤਹਿਵਾਰਾ ਢਾਂਚਾ

ਇੰਜੀਨੀਅਰਿੰਗ ਵਿੱਚ 31 ਵਰਕਸਪੇਸ ਮੈਂਬਰ ਹਨ: ਛੇ ਪੱਧਰ ਅਤੇ POSIX ਆਧਾਰ ਪੱਧਰ ਦੇ ਕੁੱਲ 30 ਕੋਰ ਕ੍ਰੇਟ, ਇਸ ਤੋਂ ਇਲਾਵਾ ਕ੍ਰਾਸ-ਰਨਟਾਈਮ ਮੁਲਾਂਕਣ ਸੂਟ `hio_bench`।

1. ਸਮਝੌਤਾ ਪੱਧਰ: `hio_trait` (ਬੱਫਰ ਵਿਛੋੜਾ ਪ੍ਰੋਟੋਕੋਲ, ਹਾਰਡਵੇਅਰ ਟੋਪੋਲਾਜੀ, ਕ੍ਰਾਸ-ਕੋਰ ਜਾਗਣ ਅਤੇ ਆਰਥੋਗੋਨਲ ਡ੍ਰਾਈਵਰ ਟ੍ਰੈਿਟ)।
2. ਆਧਾਰ ਪੱਧਰ: `hio_slab` (ਆਘਾਤੀ ਲਿੰਕਡ ਲਿਸਟ ਅਤੇ ਮਾਈਕਰੋ-ਪੇਜ ਖੇਤਰ ਸਾਰਣੀਆਂ), `hio_buf` (ਕਚ੍ਹਾ ਪੁੰਜੀ ਵਿਛੋੜਾ, ਗੈਰ-ਪਰਮਾਵਰੀ ਸਲਾਈਸ ਬੱਫਰ, ਪੰਜ-ਤਰਜ਼ੇ ਮੈਮੋਰੀ ਪੂਲ ਅਤੇ ਯੂਨੀਵਰਸਲ ਸਟ੍ਰੀਮ ਕੰਬੀਨੇਟਰ), `hio_queue` (ਕ੍ਰਾਸ-ਪ੍ਰਾਸੈਸ ਗੈਰ-ਲਾਕ ਸਾਂਝੀ ਮੈਮੋਰੀ ਰਿੰਗ, ਸੀਕਵੈਂਸ-ਲਾਕ ਖੇਤਰ ਸਾਰਣੀ ਅਤੇ ਪਤਾ-ਉਡੀਕ ਸਮਕਾਲੀਕਰਨ)।
3. POSIX ਆਧਾਰ ਪੱਧਰ: `hio_posix` (Linux ਅਤੇ macOS ਬੈਕਐਂਡਾਂ ਦੁਆਰਾ ਸਾਂਝੇ POSIX ਵਿੱਥ), `hio_linux_sys` (ਦੋ Linux ਈਵੈਂਟ ਲੂਪਾਂ ਦੁਆਰਾ ਸਾਂਝੇ ਸਿਸਟਮ ਮੂਲ-ਤੱਤ), `hio_fsblock` (ਬਲਾਕਿੰਗ ਫਾਈਲ ਇੰਜਣ), `hio_reactor` (ਦੋ POSIX ਈਵੈਂਟ ਲੂਪਾਂ ਦੁਆਰਾ ਸਾਂਝਾ ਤਿਆਰੀ-ਇੰਜਣ)।
4. ਬੈਕਐਂਡ ਪੱਧਰ: `hio_uring` (ਜੀਰੋ-ਵਿੱਥ ਸਿੱਧਾ `io_uring` ਰਿੰਗ), `hio_linux` (`io_uring` ਅਤੇ `epoll` ਦਾ ਆਪਣਾ-ਆਪ ਅਨੁਕੂਲਨ), `hio_epoll`, `hio_mac`, `hio_win`, ਖੁਦ-ਮੈਮੋਰੀ ਨਿਯਮਤ ਚੌਸ ਟੈਸਟ ਬੈਕਐਂਡ `hio_mock` ਅਤੇ ਕਚ੍ਹਾ-ਮੈਟਲ ਬੈਕਐਂਡ `hio_bare`।
5. ਸੁਚਾਲਨ ਪੱਧਰ: `hio_exec` (ਸਿੰਗਲ-ਕੋਰ ਈਵੈਂਟ ਲੂਪ ਅਤੇ ਲੇਜ਼ੀ-ਸ਼ਟਾਰਟ ਬਲਾਕਿੰਗ ਪੂਲ), `hio_sync` (ਸਟੈਕ-ਇੰਲਾਈਨ ਜੀਰੋ-ਹੀਪ-ਅਲਾਕੇਸ਼ਨ ਸਮਕਾਲੀਕਰਨ ਮੂਲ-ਤੱਤ), `hio_mesh` (ਆਵਸ਼ਿਕ ਲੇਜ਼ੀ-ਅਲਾਕੇਸ਼ਨ ਕ੍ਰਾਸ-ਕੋਰ ਚੈਨਲ ਜਾਲ), `hio_chan` (ਬਲਾਕਿੰਗ ਅਤੇ ਐਸਿੰਕਰਨਾਸ ਗੈਰ-ਲਾਕ ਚੈਨਲ)।
6. ਖੇਤਰ ਪੱਧਰ: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` ਅਤੇ `hio_req`।
7. ਫ਼ਾਸੇਡ ਪੱਧਰ: `hio_macro` (ਸੁਰਖਿਅਤ ਮਿਆਰ-ਲਾਇਬਰੇਰੀ ਜੀਰੋ-ਨਿਰਭਰਤਾ ਪ੍ਰੋਸੀਡੁਰਲ ਮੈਕਰੋ) ਅਤੇ ਟਾਪ-ਲੇਵਲ ਸਥਿਰ ਸੈੱਮਬਲੇਜ ਫ਼ਾਸੇਡ `hio`।
8. ਮੁਲਾਂਕਣ ਸੂਟ: `hio_bench` (ਕ੍ਰਾਸ-ਰਨਟਾਈਮ ਮਾਪਦੰਡ-ਮੁਲਾਂਕਣ)।

## ਵਰਤੋਂ ਅਤੇ ਇੰਟਰਫੇਸ

Task splitting ਅਤੇ architecture evolution [issue](https://atomgit.com/net3/hio/tree/main/issue) 'ਚ ਦੇਖੋ। Façade package ਦਾ package name `hio_runtime` ਹੈ, library name `hio` ਹੈ।

ਫ਼ਸਾਡ ਡਿਫ਼ਾਲਟ ਰੂਪ ਵਿੱਚ ਸਿਰਫ਼ `macro` ਸਮਰੱਥ ਕਰਦਾ ਹੈ; ਹੇਠਾਂ ਦਿੱਤੇ ਇਕ-ਕੋਰ ਉਦਾਹਰਣ ਲਈ `req` ਵਿਸ਼ੇਸ਼ਤਾ ਚਾਲੂ ਕਰਨੀ ਲਾਜ਼ਮੀ ਹੈ (ਜਿਸ ਨਾਲ `tcp`, `dns`, `tls`, `fs` ਆਪਣੇ ਆਪ ਸ਼ਾਮਲ ਹੁੰਦੇ ਹਨ), ਅਤੇ ਬਹੁ-ਕੋਰ ਉਦਾਹਰਣ ਲਈ `tcp` ਚਾਲੂ ਕਰਨਾ ਲਾਜ਼ਮੀ ਹੈ।

ਪ੍ਰਤੀ-ਕੋਰ ਦਾ ਅਤਿਅਧਿਕ ਸਧਾਰਨ ਚਾਲੂ ਕਰਨ ਦਾ ਉਦਾਹਰਨ:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // ਕਲਾਇੰਟ ਬਣਾਓ, HTTPS ਬੇਨਤੀ ਭੇਜੋ ਅਤੇ ਪੂਰੀ ਜਵਾਬ-ਬਾਡੀ ਪੜ੍ਹੋ
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

ਮਲਟੀ-ਕੋਰ ਸਮਮਿਤੀ ਲਿਸਨ ਉਦਾਹਰਨ (ਜ਼ੀਰੋ ਕਰੌਸ-ਕੋਰ ਕੂ ਖ਼ਰਚ):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // ਲਿਸਨਿੰਗ ਐਡਰੈੱਸ ਬਾਈਂਡ ਕਰੋ ਅਤੇ ਮੁੜ ਵਰਤੋ
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // ਪ੍ਰਬੰਧਿਤ ਵਿੰਡੋ ਰਾਹੀਂ ਪ੍ਰਾਪਤ ਕਰੋ, ਫਿਰ ਜ਼ੀਰੋ-ਕਾਪੀ ਨਾਲ ਜਿਉਂ ਦਾ ਤਿਉਂ ਵਾਪਸ ਲਿਖੋ
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
