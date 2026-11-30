# hio_linux

hio ਰਨਟਾਈਮ ਦਾ ਲਿਨਕਸ ਬੈਕਊਂਡ, ਜੋ ਇਕਸਾਰ `io_uring` ਕੰਪਲੀਸ਼ਨ-ਟਾਈਪ ਇਵੈਂਟ ਲੂਪ ਅਤੇ `epoll` ਰੈਡੀ-ਟਾਈਪ ਇਵੈਂਟ ਲੂਪ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ, ਸਿੰਗਲ-ਕੋਰ ਐਕਜ਼ੀਊਸ਼ਨ ਲੂਪ ਲਈ ਟੋਪੋਲੋਜੀ ਪ੍ਰੋਬਿੰਗ, ਕਰਾਸ-ਥ੍ਰੈੱਡ ਵੇਕਅੱਪ, ਫਿਕਸਡ ਫਾਈਲ ਸਲਾਟ, TCP, ਕਰਨਲ TLS, UDP ਬੈਚ ਪ੍ਰੋਸੈਸਿੰਗ ਅਤੇ ਸੈਗਮੈਂਟ ਐਗਰੀਗੇਸ਼ਨ, Unix ਡੋਮੇਨ ਸਾਕੇਟ ਅਤੇ ਫਾਈਲ ਐਸਿੰਕ੍ਰੋਨਸ ਪ੍ਰਿਮਿਟਿਵ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।

ਇੱਕ ਰਿਲੀਜ਼ ਚਾਲੂ ਐਨਵਾਇਰਨਮੈਂਟ ਅਨੁਸਾਰ ਬੈਕਊਂਡ ਆਪਣੇ ਆਪ ਚੁਣਦੀ ਹੈ: ਨਵਾਂ ਕਰਨਲ `io_uring` 'ਤੇ ਚੱਲਦਾ ਹੈ, ਪੁਰਾਣਾ ਕਰਨਲ ਜਾਂ ਰਿਸਟ੍ਰੈਕਟਡ ਕੰਟੇਨਰ `epoll` 'ਤੇ ਫੌਲਬੈਕ ਕਰਦਾ ਹੈ। ਦੋਵੇਂ ਲੂਪ ਇੱਕੋ ਜੋਖਮ ਤੇ ਖੁੱਲ੍ਹੇ ਟਾਈਪ ਸਾਂਝੇ ਕਰਦੇ ਹਨ, `LinuxDriver` ਅਤੇ ਹਰ ਹੈਂਡਲ ਕੰਪਾਈਲ-ਟਾਈਮ ਬੈਕਊਂਡ ਦਾ ਏਨੰਮ ਹੈ, ਪ੍ਰੋਟੋਕੋਲ ਲੇਅਰ ਨੂੰ ਅਸਲ ਇੰਪਲੀਮੈਂਟਸ਼ਨ ਬਾਰੇ ਜਾਣਕਾਰੀ ਦੀ ਲੋੜ ਨਹੀਂ।

ਕੰਪਲੀਸ਼ਨ-ਟਾਈਪ ਕਰਨਲ ਡਿਮੈਂਡ ਵਾਪਸ ਕਰਨ ਤੋਂ ਪਹਿਲਾਂ ਬਾਫਰ ਅਤੇ ਡੈਸਕ੍ਰਿਪਟਰ ਸਟੇਟ ਰੱਖਦੇ ਰਹਿੰਦੇ ਹਨ, ਅਤੇ ਆਮ ਸਿਸਟਮ ਥ੍ਰੈੱਡ ਕਿਸੇ ਿੰਗ ਨਾਲ ਸੰਬੰਧਿਤ ਨਹੀਂ ਹੁੰਦੇ। `hio_linux` ਰਿੰਗ ਇੰਸਟੈਂਸ, ਇਨ-ਫਲਾਈਟ ਸਲਾਟ ਅਤੇ ਬਾਫਰ ਪੂਲ ਨੂੰ ਇੱਕ ਸਿੰਗਲ ਵਰਕਿੰਗ ਕੋਰ 'ਤੇ ਫਿਕਸ ਕਰਦਾ ਹੈ, ਅਤੇ ਸਿਰਫ਼ ਕਰਾਸ-ਥ੍ਰੈੱਡ ਵੇਕਅੱਪ ਹੈਂਡਲ `LinuxWake` ਸਾਂਝਾ ਕਰਦਾ ਹੈ; ਵੇਕਅੱਪ ਪਹਿਲਾਂ ਸਾਂਝੇ ਐਟੋਮਿਕ ਵੇਕਫੁਲ ਫਲੈਗ ਦੇ ਰਾਹੇ ਤੋਂ ਚੱਲਦਾ ਹੈ, ਇਸੇ ਪ੍ਰੋਸਸ ਦੇ ਵਰਕਿੰਗ ਕੋਰ ਸਿੱਧੇ ਮੈਸੇਜ ਰਿੰਗ ਰਾਹੀਂ ਕੰਪਲੀਸ਼ਨ ਇਵੈਂਟ ਡਿਲੀਵਰ ਕਰ ਸਕਦੇ ਹਨ।

## ਮੁੱਖ ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ

- ਦੋਹਰੇ ਬੈਕਊਂਡ ਆਟੋਮੈਟਿਕ ਐਡੈਪਟੇਸ਼ਨ: `LinuxBackend` ਆਟੋਮੈਟਿਕ, ਫੋਰਸ `io_uring` ਅਤੇ ਫੋਰਸ `epoll` ਵਿਚਕਾਰ ਫਰਕ ਕਰਦਾ ਹੈ; ਆਟੋ ਮੋਡ ਪ੍ਰੋਬਿੰਗ ਨਤੀਜੇ ਨੂੰ ਪ੍ਰੋਸਸ-ਲੇਵਲ ਟ੍ਰੀ-ਸਟੇਟ ਕੈਸ਼ (ਅਣ-ਜਾਣ, ਉਪਲਬਧ, ਅ-ਉਪਲਬਧ) ਵਿੱਚ ਸੰਭਾਲਦਾ ਹੈ। ਅਣ-ਜਾਣ ਹੋਣ ਤੇ ਪਹਿਲਾਂ `io_uring_disabled` ਜਾਂਚਦਾ ਹੈ ਤੇ ਫਿਰ ਅਸਲੀ ਰਿੰਗ ਬਣਾਉਂਦਾ ਹੈ, ਸਫਲ ਤੇ ਉਪਲਬਧ ਨੋਟ ਕਰਦਾ ਹੈ, ਕੈਪੇਬਿਲਿਟੀ ਰਿਥਿਊਜ਼ ਤੇ ਅ-ਉਪਲਬਧ ਨੋਟ ਕਰਦਾ ਹੈ; ਉਪਲਬਧ ਤੇ ਸਿੱਧਾ ਰਿੰਗ ਬਣਾਉਂਦਾ ਹੈ, ਰਨਟਾਈਮ 'ਤੇ ਡਿਸੇਬਲ ਹੋਣ ਤੇ ਅ-ਉਪਲਬਧ ਨੋਟ ਕਰਦਾ ਹੈ; ਅ-ਉਪਲਬਧ ਤੇ ਸਿੱਧਾ `epoll` 'ਤੇ ਚਲਦਾ ਹੈ। ਟੈਂਪੋਰਰੀ ਰਿਸੋਰਸ ਸ਼ਾਰਤ ਸਿਰਫ਼ ਫੌਲਬੈਕ ਕਰਦੀ ਹੈ, ਕੈਸ਼ ਨਹੀਂ ਬਦਲਦੀ।
- ਫੇਲ੍ਹ ਤੇ ਫੌਲਬੈਕ: `io_uring_setup` `ENOSYS`, `EPERM`, `EACCES` ਜਾਂ `EINVAL` ਲਾਉਟ ਕਰੇ ਤੇ ਅ-ਉਪਲਬਧ ਨੋਟ ਕੀਤਾ ਜਾਂਦਾ ਹੈ ਅਤੇ `epoll` 'ਤੇ ਚੱਲਦਾ ਹੈ; `io_uring_disabled=2` ਵਾਲੀ ਸਿਸਟਮ ਪ੍ਰੋਬਿੰਗ ਨਹੀਂ ਕਰਦੀ। ਟੈਂਪੋਰਰੀ ਸ਼ਾਰਤ ਤੋਂ ਬਿਲਕੁਲ ਹੋਰ ਗਲਤੀਆਂ ਵੀਰਤ ਵਜੋਂ ਉੱਪਰ ਫੋਰਡ ਹੁੰਦੀਆਂ ਹਨ ਅਤੇ ਕੈਸ਼ ਨਹੀਂ ਹੁੰਦੀਆਂ।
- ਹੈਂਡਲ ਕਰਾਸ-ਬੈਕਊਂਡ ਤੁਰੰਤ ਗਲਤੀ ਦਿੰਦਾ ਹੈ: `epoll` ਲੂਪ ਦਾ ਸਾਕੇਟ ਜਾਂ ਫਾਈਲ `io_uring` ਡ੍ਰਾਈਵਰ ਨੂੰ ਦੇਣ ਤੇ `InvalidInput` ਮਿਲਦਾ ਹੈ, ਜੋ ਕਿਸੇ ਇਹ ਲੂਪ ਨਾਲ ਨਹੀਂ ਸੰਬੰਧਿਤ ਡੈਸਕ੍ਰਿਪਟਰ 'ਤੇ ਹੱਥ ਨਹੀਂ ਲਾਉਂਦਾ।
- Zero-encapsulation kernel interface: submit queue items, completion queue items ਤੇ shared ring headers kernel ABI ਦੇ ਅਨੁਸਾਰ byte-by-byte map ਕੀਤੇ ਜਾਂਦੇ ਹਨ, compile-time size ਤੇ offset assertions ਨਾਲ verify ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਕਿਸੇ third-party wrapper library ਰਾਹੀਂ ਨਹੀਂ।
- Progressive feature negotiation: ring initialization kernel version support ਦੇ ਹਿਸਾਬ ਨਾਲ `EINVAL` flags 'ਤੇ fallback ਕਰਦਾ ਹੈ, opcode probing ਤੇ ring descriptor registration ਦੋਵੇਂ best-effort basis 'ਤੇ enable ਕੀਤੇ ਜਾਂਦੇ ਹਨ ਤੇ missing ਹੋਣ 'ਤੇ generic path 'ਤੇ fallback ਕੀਤਾ ਜਾਂਦਾ ਹੈ।
- Hybrid cross-core wakeup: `LinuxWake` awake flag, `eventfd` ਤੇ target ring descriptor hold ਕਰਦਾ ਹੈ; target core dormant ਨਾ ਹੋਣ 'ਤੇ system call trigger ਨਹੀਂ ਹੁੰਦਾ, cross worker-core priority `IORING_OP_MSG_RING` zero-handle delivery ਰਾਹੀਂ ਜਾਂਦਾ ਹੈ, normal threads `eventfd` 'ਤੇ fallback ਕਰਦੇ ਹਨ।
- Async cancellation ਤੇ orphan reclamation: `OpFuture` in-flight state 'ਚ discard ਕੀਤਾ ਜਾਣ 'ਤੇ buffer ownership slot context 'ਤੇ transfer ਕਰਦਾ ਹੈ ਤੇ async cancel queue 'ਚ enqueue ਕਰਦਾ ਹੈ, kernel delayed return ਤੋਂ ਬਾਅਦ buffers, buffer ring borrowed blocks ਜਾਂ new receive descriptors release ਕੀਤੇ ਜਾਂਦੇ ਹਨ।
- ਇੱਕ-ਦਾਰਾ submit_and_wait: ਆਗਾਹ ਪੋਲਿੰਗ ਅਤੇ ਸਟੈਜਡ ਸਬਮਿਸ਼ਨ ਇੱਕੋ `submit_and_wait(1, ...)` ਰਾਹੀਂ ਕਰਨਲ ਵਿੱਚ ਸ਼ਾਮਲ ਹੁੰਦੇ ਹਨ, ਵੇਂਟ ਰਾਊਂਡ ਸਬਮਿਸ਼ਨ ਲਈ ਵਾਧੂ ਸਿਸਟਮ ਕਾਲ ਦੇ ਨਹੀਂ ਦੇਂਦਾ।
- ਟੈਂਪੋਰਰੀ ਬ੍ਰਾਫ ਦੁਬਾਰਾ ਵਰਤਣ: ਛੋਟੇ ਪਾਥ ਓਪਨਿੰਗ ਅਤੇ ਛੋਟਾ ਸਕੈਟਰ-ਗੱਠਰ ਡ੍ਰਾਈਵਰ ਦੇ ਅੰਦਰ `ScratchPool` ਨੂੰ ਸਾਂਝਾ ਕਰਦੇ ਹਨ, ਪਾਥ ਬ੍ਰਾਫ ਅਤੇ `iovec` ਟੇਬਲ ਰਾਊਂਡਾਂ ਨਾਲ ਦੁਬਾਰਾ ਵਰਤੇ ਜਾਂਦੇ ਹਨ, ਆਡ਼ਲ ਸਮੇਂ ਰਿਜ਼ਰਵ ਸੀਲਿੰਗ 'ਤੇ ਥ੍ਰੋਟਲ ਰੀਕਲਾਮ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।
- ਇੱਕ-ਦਾਰਾ ਸਲਾਟ ਖੋਜ: ਕੰਪਲੀਸ਼ਨ ਈਵੰਟ ਇੱਕ `get_checked_mut` ਨਾਲ ਟਾਈਰ ਜਾਂਚ ਅਤੇ ਸਲਾਟ ਪ੍ਰਾਪਤੀ ਇੱਕੋ ਵੇਲੇ ਕਰਦਾ ਹੈ, ਰਿਲੀਜ਼ ਹੋਏ ਜਾਂ ਖ਼ਤਮ ਹੋਏ ਕੰਪਲੀਸ਼ਨ ਸਿੱਧਾ ਨਿਕਸ਼ ਕੀਤੇ ਜਾਂਦੇ ਹਨ, ਟੇਬਲ ਦੁਬਾਰਾ ਖੋਜਿਆ ਨਹੀਂ ਜਾਂਦਾ।
- ਸੰਕ੍ਰਿਸ਼ਟ ਡਿਸਟ੍ਰਕਸ਼ਨ: `LinuxFile` ਅਤੇ `LinuxSock` ਇੱਕੋ ਕੋਰ `Rc<OwnedFd>` ਨੂੰ ਸਾਂਝਾ ਕਰਦੇ ਹਨ, ਚੱਲ ਰਹੀਆਂ ਓਪਰੇਸ਼ਨਾਂ ਹਰ ਇੱਕ ਕਲੋਨ ਹੋਲਡ ਕਰਦੀ ਹੈ; `Drop` ਮੂਲ `file_drop` / `sock_drop` ਰਾਹੀਂ ਕਾਲ ਕਰਨ ਵਾਲੇ ਥ੍ਰੈਡ 'ਤੇ ਸੁਰੱਖਿਅਤ ਢੰਗ ਨਾਲ ਰਿਲੀਜ਼ ਕਰਦਾ ਹੈ, ਟਾਸਕ ਕੋਅ ਵਿੱਚ ਨਹੀਂ ਢੇਰਦਾ।
- ਸ਼ਰਤੀ ਆਡ਼ਲ ਰੀਕਲਾਮ: `has_dirty_reclaim` ਸਿਰਫ਼ ਤਦ ਸੱਚ ਕੀਤੀ ਜਾਂਦੀ ਹੈ ਜਦੋਂ ਸਲੇਬ ਵਿੱਚ ਰੀਕਲਾਮ-ਯੋਗ ਪੇਜ ਹੋਣ, ਰੀਕਲਾਮ ਹੁੱਕ ਰਿਜਿਸਟਰ ਹੋਵੇ, ਜਾਂ ਸਟੈਜਡ ਬ੍ਰਾਫ ਰਿਜ਼ਰਵ ਸੀਲਿੰਗ ਤੋਂ ਉੱਭਰੇ, ਇਸਲਈ ਬਜੀ-ਸਪਿੰਨ ਲੂਪ ਅਨੰਤ ਕਾਲ ਪ੍ਰਤੀ ਠੇਡ ਸਕਦਾ ਹੈ ਬਿਨਾਂ ਚੱਕਰ ਕੱਟੇ।
- ਆਰਥੋਗੋਨਲ ਫੀਚਰ ਸਲਾਈਸ: `uring`, `poll` ਅਤੇ `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` ਹਰ ਇੱਕ ਅਲੱਗ-ਅਲੱਗ ਗੇਟਡ ਕੰਪਾਈਲ ਹੁੰਦਾ ਹੈ; ਗੈਰ-ਲਿਨਕਸ ਟਾਰਗੇਟ ਲਈ ਖਾਲੀ ਲਾਇਬ੍ਰੇਰੀ ਕੰਪਾਈਲ ਹੁੰਦੀ ਹੈ, ਇਸ ਨਾਲ ਅਪਰ-ਲੇਅਰ ਵਰਕਸਪੇਸ ਕਰਾਸ-ਪਲੇਟਫਾਰਮ ਚੈੱਕ ਪੂਰੇ ਕਰ ਸਕਦਾ ਹੈ।
- ਹਾਰਡਵੇਅਰ ਅਤੇ ਐਨਵਾਇਰਨਮੈਂਟ ਪ੍ਰੋਬਿੰਗ: `tune` ਮੋਡਿਊਲ `topology/core_type` ਅਤੇ `cpu_capacity` ਪੜ੍ਹਦਾ ਹੈ, Perf/Eff ਕੋਰ ਫਰਕ ਕਰਨ ਲਈ (ਫਾਈਲ ਮੌਜੂਦ ਨਾ ਹੋਣ ਜਾਂ ਮੁੱਲ ਅਣ-ਜਾਣ ਹੋਣ ਤੇ ਸਭਨੂੰ Perf ਮੰਨਿਆ ਜਾਂਦਾ ਹੈ), ਇਸੇ ਪ੍ਰੋਸਸ ਦੇ cgroup v2 ਦਾ `cpu.max` (ਜਾਂ v1 `cpu,cpuacct` ਮਾਂਟ ਤੇ ਛੰਡ ਦੇ `cpu.cfs_quota_us`) ਅਨਸਤਰ-ਚੇਨ ਰਾਹੀਂ CPU ਕੁਆਟਾ ਐਸੀਊਸ਼ਨ ਕਰਦਾ ਹੈ, ਅਤੇ ACPI ਪਲੇਟਫਾਰਮ ਗੇਅਰ ਜਾਂ ਬੈਟਰੀ ਸਟੇਟ ਤੋਂ ਲੋ-ਪਾਵਰ ਮੋਡ ਦਾ ਐਸੀਊਸ਼ਨ ਕਰਦਾ ਹੈ; `profile_env` ਨਤੀਜੇ ਨੂੰ `ProfileEnv` ਵਿੱਚ ਅਸੈਂਬਲ ਕਰਦਾ ਹੈ। `probe_eff_cpu_li` ਉਸੇ ਪ੍ਰੋਬਿੰਗ ਵਿੱਚ ਏਨਰ-ਐਫੀਸ਼ੀਅੰਟ ਕੋਰ ਲਿਸਟ ਦਿੰਦਾ ਹੈ, `confine_eff_cpu` ਬਲਾਕਿੰਗ ਵਰਕਰ ਨੂੰ ਉਸ ਸੈੱਟ ਉੱਤੇ ਸੀਮਤ ਕਰਦਾ ਹੈ, `bind_local_numa` ਪਹਿਲੇ ਆਨੁਮਾਨਿਤ ਕੋਰ ਦਾ NUMA ਨੋਡ `MPOL_PREFERRED` ਸੈੱਟ ਕਰਦਾ ਹੈ, ਪਹਿਲਾਂ ਤੋਂ ਟੋਪੋਲੋਜੀ ਰੱਖਣ ਵਾਲਾ ਕਾਲਰ `bind_local_numa_node` ਰਾਹੀਂ ਸਿੱਧਾ ਨੋਡ ਮਾਨਦਾ ਹੈ; ਕਰਨਲ ਸਪੋਰਟ ਨਾ ਕਰਦਾ ਹੋਣ, ਪ੍ਰਾਊਰ ਫਿਟਿੰਗ ਜਾਂ ਨੋਡ ਅਊਟ-ਆਫ-ਬਾਉਂਡਸ ਹੋਣ ਤੇ `false` ਭੇਦਦਾ ਹੈ, ਫੇਲ੍ਹ ਨਹੀਂ ਹੁੰਦਾ।
- ਸਾਂਝਾ ਲਿਨਕਸ ਪ੍ਰਿਮਿਟਿਵ: ਟੋਪੋਲੋਜੀ, ਕਲਾਕ, ਸਿਗਨਲ ਇੰਜਿਨ, ਬੈਚ ਡਾਇਰੈਕਟਰੀ ਸਕੈਨ, ਪ੍ਰੋਸਸ ਸਪੌਨ, ਸ਼ੇਅਰਡ ਮੈਮੋਰੀ, ਫਾਈਲ ਵਾਚ ਅਤੇ ਕਰਨਲ TLS, [hio_linux_sys](https://docs.rs/hio_linux_sys) ਵਿੱਚ ਕੇਂਦ੍ਰਿਕ ਤੌਰ 'ਤੇ ਇੰਪਲੀਮੈਂਟ ਹੁੰਦੇ ਹਨ, ਇਹ crate ਸਿਰਫ਼ ਕੰਟਰੈਕਟ ਬਾਈਂਡਿੰਗ ਅਤੇ ਰੀ-ਐਕਸਪੋਰਟ ਕਰਦਾ ਹੈ।

## Feature Gates

| ਫੀਚਰ ਨਾਮ   | ਸਾਥ ਵਿੱਚ ਖੁੱਲ੍ਹਦਾ              | ਨਵਾਂ ਕੈਪੇਬਿਲਿਟੀ                                                                                       |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| ਡੀਫੌਲਟ ਫੀਚਰ | `uring`, `poll`       | ਦੋਹਰੇ ਬੈਕਊਂਡ ਚੁਣੇ ਜਾ ਸਕਦੇ ਹਨ                                                                                   |
| `uring`  | ਕੋਈ ਨਹੀਂ                    | `io_uring` ਕੰਪਲੀਸ਼ਨ-ਟਾਈਪ ਲੂਪ, ਰਾਅ ਰਿੰਗ ਓਪਰੇਸ਼ਨ ਕੋਡ `op_code`                                                  |
| `poll`   | `hio_epoll`           | `epoll` ਰੈਡੀ-ਟਾਈਪ ਲੂਪ                                                                             |
| `net`    | ਕੋਈ ਨਹੀਂ                    | ਦੋਵੇਂ ਬੈਕਊਂਡ ਸਾਂਝੇ ਕਰਨ ਵਾਲੇ `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`; `io_uring` ਫਿਕਸਡ ਫਾਈਲ ਸਲਾਟ ਟੇਬਲ |
| `tcp`    | `net`                 | `TcpDriver`; `io_uring` ਬਾਫਰ ਰਿੰਗ ਮੈਨੇਜਡ ਰਿਸੀਵ (ਜਿਸ ਵਿੱਚ `ENOBUFS` ਰੀਅਪਸਲਾਈ ਅਤੇ `SEND_ZC` ਸ਼ਾਮਲ), `epoll` ਰੈਡੀ-ਡ੍ਰਿਵਨ ਰਿਸੀਵ/ਸੈਂਡ   |
| `ktls`   | ਕੋਈ ਨਹੀਂ                    | `SOL_TLS` / `TCP_ULP` ਕੀ ਟੈਨਿੰਗ; `tcp` ਸਾਥ ਵਿੱਚ ਖੁੱਲ੍ਹਣ ਤੇ `LinuxSock` `AsKtlsFd` ਅਦਾ ਕਰਦਾ ਹੈ                      |
| `udp`    | `net`                 | `UdpDriver`, 64 ਪੈਕੇਟ ਬੈਚ ਰਿਸੀਵ/ਸੈਂਡ ਅਤੇ ਨਾਨ-ਬਲਾਕਿੰਗ ਬਰਸਟ ਫਾਸਟ-ਪਾਥ; `io_uring` 'ਚ ਹੋਰ GSO/GRO ਸੈਗਮੈਂਟ ਐਗਰੀਗੇਸ਼ਨ                   |
| `uds`    | `net`                 | `UdsDriver` ਅਦਾਇਗੀ, `AF_UNIX` ਪਾਥ ਅਤੇ ਐਬਸਟ੍ਰੈਕਟ ਸਾਕੇਟ ਐਸਿੰਕ੍ਰੋਨਸ ਕਨੈਕਟ/ਰਿਸੀਵ/ਸੈਂਡ                                       |
| `fs`     | ਕੋਈ ਨਹੀਂ                    | `LinuxFile`, `FsDriver` ਪੁਆਇੰਟ ਰਿਡ/ਵ੍ਰਾਈਟ, `O_DIRECT`, `fsync`/`fdatasync`, ਪ੍ਰੀਅਲਾਕੇਸ਼ਨ ਅਤੇ ਡਾਇਰੈਕਟਰੀ ਮੈਨੇਜਮੈਂਟ            |
| `signal` | ਕੋਈ ਨਹੀਂ                    | `SignalDriver`, `LinuxSignal`; ਦੋਵੇਂ ਬੈਕਊਂਡ ਸਾਂਝੇ `sigaction` ਹੈਂਡਲਰ ਅਤੇ ਵੇਕਅੱਪ ਡੈਸਕ੍ਰਿਪਟਰ ਸਲਾਟ                    |
| `shm`    | ਕੋਈ ਨਹੀਂ                    | `ShmDriver` ਅਤੇ `LinuxShm`                                                                      |
| `proc`   | ਕੋਈ ਨਹੀਂ                    | `ProcSpawnDriver`, `proc_spawn` ਅਤੇ `proc_kill`                                                  |
| `tty`    | ਕੋਈ ਨਹੀਂ                    | `TtyDriver` ਅਤੇ `LinuxRawGuard`                                                                 |
| `watch`  | ਕੋਈ ਨਹੀਂ                    | `WatchDriver`, ਡਾਇਰੈਕਟਰੀ ਵਾਚ, ਪ੍ਰੋਸਸ ਐਕਸੀਟ ਵੇਟ ਅਤੇ ਰਾਅ ਡੈਸਕ੍ਰਿਪਟਰ ਵੇਟ                                           |

ਔੜ ਘੱਟੋ ਘੱਟ `uring` ਜਾਂ `poll` ਵਿੱਚੋਂ ਇੱਕ ਚਾਹੀਦਾ ਹੈ, ਨਹੀਂ ਤੇ ਲਿਨਕਸ ਟਾਰਗੇਟ ਕੰਪਾਈਲ ਫੇਲ੍ਹ ਹੋਵੇਗਾ। `fs` ਅਤੇ `tcp` ਦੋਵੇਂ ਖੁੱਲ੍ਹੇ ਹੋਣ ਤੇ, `LinuxDriver` ਵਾਧੇ ਨਾਲ `SendFileDriver` ਅਦਾ ਕਰਦਾ ਹੈ: `io_uring` ਪਾਈਪ ਪੂਲ ਰਾਹੀਂ `splice` ਵਰਤਦਾ ਹੈ, `epoll` `sendfile` ਵਰਤਦਾ ਹੈ।

## File Layout

ਇਹ crate ਸਿਰਫ਼ ਬੈਕਊਂਡ ਚੋਣ ਅਤੇ ਪੋਰਟੇਬਲ ਹੈਂਡਲ ਲੇਅਰ ਰੱਖਦਾ ਹੈ, ਦੋਵੇਂ ਇਵੈਂਟ ਲੂਪ ਦੇ ਇੰਪਲੀਮੈਂਟਸ਼ਨ ਆਪਣੇ-ਆਪਣੇ ਬੈਕਊਂਡ crate ਵਿੱਚ ਹਨ।

- `src/lib.rs`: module organization, feature gates ਤੇ crate root public exports।
- `src/tune.rs`: P/E ਕੋਰ ਟਾਈਪ ਅਤੇ ਏਨਰ-ਐਫੀਸ਼ੀਅੰਟ ਕੋਰ ਲਿਸਟ, cgroup CPU ਕੁਆਟਾ, ਲੋ-ਪਾਵਰ ਸਟੇਟ ਅਤੇ NUMA ਲੋਕਲ ਬਾਈਂਡਿੰਗ ਪ੍ਰੋਬਿੰਗ।
- `src/select/mod.rs`: `LinuxBackend` ਚੋਣ, ਇੱਕ-ਵਾਰਾ ਪ੍ਰੋਬਿੰਗ, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` ਅਤੇ ਹਰ ਹੈਂਡਲ ਏਨੰਮ ਦਾ ਕੰਟਰੈਕਟ ਫੋਰਵਾਰਡਿੰਗ।
- `src/select/net.rs`: ਦੋਵੇਂ ਬੈਕਊਂਡ ਸਾਂਝੇ ਕਰਨ ਵਾਲੇ `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, ਅਤੇ `LinuxSock` ਦਾ `AsKtlsFd` ਕੀ ਟੈਨਿੰਗ।
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: ਹਰ ਡ੍ਰਾਈਵਰ ਕੰਟਰੈਕਟ ਨੂੰ ਚਾਲੂ ਬੈਕਊਂਡ ਅਨੁਸਾਰ `io_uring` ਜਾਂ `epoll` ਉੱਤੇ ਫੋਰਵਰਡ ਕਰਦਾ ਹੈ।
- ਟੋਪੋਲੋਜੀ, ਕਲਾਕ, ਸਿਗਨਲ ਇੰਜਿਨ, ਬੈਚ ਡਾਇਰੈਕਟਰੀ ਸਕੈਨ, ਪ੍ਰੋਸਸ ਸਪੌਨ, ਸ਼ੇਅਰਡ ਮੈਮੋਰੀ, ਫਾਈਲ ਵਾਚ ਅਤੇ ਕਰਨਲ TLS, hio_linux_sys ਵਿੱਚ ਇੰਪਲੀਮੈਂਟ ਹੁੰਦੇ ਹਨ, crate ਰੂਟ ਸਿਰਫ਼ `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` ਅਤੇ kTLS ਇੰਟਰਫੇਸ ਰੀ-ਐਕਸਪੋਰਟ ਕਰਦਾ ਹੈ।
- `io_uring` ਕੰਪਲੀਸ਼ਨ-ਟਾਈਪ ਇੰਪਲੀਮੈਂਟਸ਼ਨ (ਕਰਨਲ ABI, ਰਿੰਗ, ਕੈਂਸਲ, ਵੇਕਅੱਪ, ਸਾਕੇਟ, ਬਾਫਰ ਰਿੰਗ ਅਤੇ ਫਾਈਲ ਪ੍ਰਿਮਿਟਿਵ) [hio_uring](https://docs.rs/hio_uring) ਵਿੱਚ ਹੈ।
- `epoll` ਰੈਡੀ-ਟਾਈਪ ਇੰਪਲੀਮੈਂਟਸ਼ਨ [hio_epoll](https://docs.rs/hio_epoll) ਵਿੱਚ ਹੈ।
- `examples/wake_cancel.rs`: cross-thread wakeup, async no-op ਤੇ timeout buffer return demo।

## Usage ਤੇ Interface

ਹੇਠ ਦਿੱਤਾ complete runnable example `examples/wake_cancel.rs` ਨਾਲ corresponding ਹੈ:

```rust
//! ਸਿੰਗਲ ਲਿਨਕਸ ਇਵੈਂਟ ਲੂਪ 'ਤੇ ਮਿਕਸਡ ਵੇਕਅੱਪ, ਐਸਿੰਕ੍ਰੋਨਸ ਨਾਪ ਅਤੇ ਟਾਈਮਆਊਟ ਬਾਫਰ ਰੀਟਰਨ।

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// ਡੈਮੋ ਚਲਾਉਂਦਾ ਹੈ।
  pub fn run() -> io::Result<()> {
    // ਰਾਅ ਨਾਪ ਅਤੇ ਟਾਈਮਆਊਟ ਸਲਾਟ ਸਿਰਫ਼ ਕੰਪਲੀਸ਼ਨ-ਟਾਈਪ ਬੈਕਊਂਡ ਵਿੱਚ ਹਨ।
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // ਆਮ ਸਿਸਟਮ ਥ੍ਰੈੱਡ ਰਿੰਗ ਨਹੀਂ ਰੱਖਦਾ, ਇਸ ਲਈ ਸਿਰਫ਼ ਇਵੈਂਟ ਕਾਊਂਟ ਵਧਾ ਸਕਦਾ ਹੈ।
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // ਐਸਿੰਕ੍ਰੋਨਸ ਨਾਪ ਉਸੇ ਲੂਪ ਰਾਹੀਂ ਕੰਪਲੀਟ ਹੁੰਦਾ ਹੈ।
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // ਟਾਈਮਆਊਟ ਬਾਫਰ ਲਾਈਵ ਰੱਖਦਾ ਹੈ, ਮਤ ਕਟੇ ਤੇ ਅਸਲੀ ਰੂਪ ਵਿੱਚ ਵਾਪਸ ਕਰਦਾ ਹੈ।
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### ਬੈਕਊਂਡ ਚੋਣ

- `LinuxBackend::Auto` ਡੀਫੌਲਟ ਆਟੋਮੈਟਿਕ ਪ੍ਰੋਬਿੰਗ ਕਰਦਾ ਹੈ: ਐਨਵਾਇਰਨਮੈਂਟ ਵੇਰੀਏਬਲ `HIO_LINUX_BACKEND` ਪਹਿਲਾਂ, ਫਿਰ `/proc/sys/kernel/io_uring_disabled` ਪੜ੍ਹਦਾ ਹੈ, ਅਤੇ ਅੰਤ ਵਿੱਚ ਇੱਕ ਅਸਲੀ `io_uring_setup` ਵੈਰੀਫਾਈ ਕਰਦਾ ਹੈ; ਠੀਕ ਤਰ੍ਹਾਂ ਬਣੀ ਰਿੰਗ ਸਿੱਧੀ ਵਰਤੋਂ ਵਿੱਚ ਰਹਿੰਦੀ ਹੈ, ਵਾਧੇ ਤੋਂ ਪ੍ਰੋਬਿੰਗ ਰਿੰਗ ਨਹੀਂ ਬਣਾਈ ਜਾਂਦੀ।
- `HIO_LINUX_BACKEND` `auto`, `uring`, `io_uring`, `epoll` ਅਤੇ `poll` ਭਾਅਵੇਂ ਭਰਦਾ ਹੈ, ਹੋਰ ਮੁੱਲ `InvalidInput` ਭੇਦਦਾ ਹੈ।
- `LinuxDriver::with_backend` ਬੈਕਊਂਡ ਨੂੰ ਖੁੱਲ੍ਹਮਖੁੱਲ੍ਹ ਫੋਰਸ ਕਰ ਸਕਦਾ ਹੈ; ਕੰਪਾਈਲ ਨਾ ਹੋਈ ਬੈਕਊਂਡ ਦੀ ਮੰਗ ਤੇ `Unsupported` ਭੇਦਦਾ ਹੈ।
- `LinuxDriver::backend` ਅਸਲ ਵਰਤੇ ਹੋਏ `IoUring` ਜਾਂ `Epoll` ਭੇਦਦਾ ਹੈ।
- `LinuxPlatform::new_driver` `LinuxDriver::new` ਦੇ ਬਰਾਬਰ ਹੈ, ਆਟੋ ਮੋਡ ਵਰਤਦਾ ਹੈ।

### Basic Driver ਤੇ Cross-Core Wakeup

- `LinuxPlatform` `Platform` implement ਕਰਦਾ ਹੈ, `new_driver` ਰਾਹੀਂ current thread 'ਤੇ bind ਕੀਤਾ `Rc<LinuxDriver>` ਤੇ cross-thread passable `LinuxWake` create ਕਰਦਾ ਹੈ।
- `LinuxDriver` `IoDriver` ਅਦਾ ਕਰਦਾ ਹੈ (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), ਅਤੇ `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` ਅਤੇ ਸਟੇਟ ਆਬਜ਼ਰਵੇਸ਼ਨ ਮੈਥਡ (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ। `epoll` ਬੈਕਊਂਡ 'ਚ ਰਾਅ ਰਿੰਗ ਸਲਾਟ ਨਹੀਂ ਹੁੰਦੇ, ਇਹ ਆਬਜ਼ਰਵੇਸ਼ਨ ਮੈਥਡ ਜ਼ੀਰੋ ਜਾਂ `false` ਭੇਦਦੇ ਹਨ, ਸਬਮਿੱਟ ਮੈਥਡ `Unsupported` ਭੇਦਦੇ ਹਨ।
- `LinuxWake` `RemoteWake` ਅਦਾ ਕਰਦਾ ਹੈ, `wake` ਆਮ ਥ੍ਰੈੱਡ ਲਈ ਹੈ, `wake_from_core` ਕਾਲਿੰਗ ਥ੍ਰੈੱਡ ਡ੍ਰਾਈਵਰ ਰੱਖਦਾ ਹੋਣ ਅਤੇ ਦੋਵੇਂ ਸਿਰੇ `io_uring` ਹੋਣ 'ਤੇ ਪਹਿਲਾਂ ਮੈਸੇਜ ਰਿੰਗ ਸਿੱਧੇ ਡਿਲੀਵਰੀ ਵਰਤਦਾ ਹੈ, ਨਹੀਂ ਤੇ `eventfd` 'ਤੇ ਫੌਲਬੈਕ ਕਰਦਾ ਹੈ।
- `op_code` internal probes 'ਤੇ use ਹੋਣ ਵਾਲੇ `io_uring` opcode constants expose ਕਰਦਾ ਹੈ।

### Topology Detection ਤੇ Clock

- `LinuxTopo` `Topology` implement ਕਰਦਾ ਹੈ, system CPU, NUMA nodes, hyperthread groups ਤੇ cpuset/cgroup limits read ਕਰਦਾ ਹੈ ਤੇ core affinity binding ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।
- `LinuxClock` `Clock` implement ਕਰਦਾ ਹੈ, `mono_now_ns` monotonic nanosecond timestamp return ਕਰਦਾ ਹੈ।
- `platform::IS_NATIVE` current build Linux platform 'ਤੇ targeted ਹੈ ਜਾਂ ਨਹੀਂ, ਇਹ indicate ਕਰਦਾ ਹੈ।

### Generic Socket ਤੇ Fixed File Table

`net` feature enable ਕਰਨਾ ਲਾਜ਼ਮੀ ਹੈ।

- `UnboundSock` ਕਿਸੇ ਖਾਸ ਇਵੈਂਟ ਲੂਪ ਨਾਲ ਅਜੇ ਜੋੜੇ ਨਾ ਗਏ ਆਧਾਰ ਸਾਕੇਟ ਡੈਸਕ੍ਰਿਪਟਰ ਦਾ ਅੰਗੂਠੀ ( `AsRawFd` ਅਤੇ `AsFd` ਅਦਾ ਕਰਦਾ, `domain` / `sock_type` ਪ੍ਰੋਟੋਕੋਲ ਫੈਮਿਲੀ ਅਤੇ ਟਾਈਪ ਦੇਖਣ ਲਈ), `sock_adopt` ਰਾਹੀਂ ਟਾਰਗੇਟ ਕੋਰ ਉੱਤੇ ਤਬਦੀਲ ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ।
- `LinuxSock` `io_uring` ਜਾਂ `epoll` ਵੇਰੀਏਂਟ ਤੋਂ ਬਣਦਾ ਹੈ, `raw_fd`, `domain`, `sock_type` ਅਤੇ `detach_fd` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ; `io_uring` ਵੇਰੀਏਂਟ 'ਚ ਫਿਕਸਡ ਫਾਈਲ ਸਲਾਟ ਇੰਡੈਕਸ `fixed_idx` ਵੀ ਹੁੰਦਾ ਹੈ, ਆਪਣੇ ਆਪ ਵਾਲਾ ਡਿਸਟ੍ਰਾਕਸ਼ਨ ਸਲਾਟ ਅਨ-ਰਜਿਸਟਰ ਅਤੇ ਡੈਸਕ੍ਰਿਪਟਰ ਬੰਦ ਕਰਦਾ ਹੈ।
- `LinuxBufPool` ਅਤੇ `LinuxManagedBuf` ਪੇਜ-ਏਨਰੀਆ ਮੈਨੇਜਡ ਰਿਸੀਵ ਬਾਫਰ ਪ੍ਰਦਾਨ ਕਰਦੇ ਹਨ, `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt` ਆਬਜ਼ਰਵ ਕਰਦੇ ਹਨ; `io_uring` ਵੇਰੀਏਂਟ 'ਚ ਹੋਰ `pbuf_active`, `enobuf_cnt` ਅਤੇ ਸਿੱਧੇ `alloc` ਹੁੰਦੇ ਹਨ, `epoll` ਵੇਰੀਏਂਟ ਕਰਨਲ ਬਾਈਟ-ਹਿੰਟ ਰਾਹੀਂ ਚਾਹੀਦੇ ਢੰਗ ਨਾਲ ਲੀਜ਼ ਲੈਂਦਾ ਹੈ।
- `LinuxDriver` ਦੇ ਦੋਵੇਂ ਬੈਕਊਂਡ `NetDriver` ਅਦਾ ਕਰਦੇ ਹਨ (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, ਡੀਫੌਲਟ `sock_drop`); ਫਿਕਸਡ ਫਾਈਲ ਟੇਬਲ ਆਬਜ਼ਰਵੇਸ਼ਨ (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll` 'ਚ ਜ਼ੀਰੋ ਭੇਦਦੇ ਹਨ।

### TCP Transport ਤੇ Kernel Encryption

- `tcp` feature enable ਕਰਨ 'ਤੇ, `LinuxDriver` `TcpDriver` implement ਕਰਦਾ ਹੈ, ਜਿਸ 'ਚ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO connect support), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ਤੇ `tcp_shutdown` include ਹਨ।
- ਜਦੋਂ `tcp` ਤੇ `ktls` ਦੋਵੇਂ enable ਹੁੰਦੇ ਹਨ, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` constants ਤੇ `TlsCryptoInfo` series structs export ਹੁੰਦੇ ਹਨ, `LinuxSock` available `AsKtlsFd` implementation ਰਾਹੀਂ kernel 'ਚ send/receive keys inject ਕਰ ਸਕਦਾ ਹੈ।

### UDP Batching ਤੇ Segment Aggregation

`udp` feature enable ਕਰਨਾ ਲਾਜ਼ਮੀ ਹੈ।

- `LinuxDriver` `UdpDriver` implement ਕਰਦਾ ਹੈ, ਜਿਸ 'ਚ sync config (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single-packet ਤੇ batch send/receive (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ਤੇ non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) include ਹਨ।
- Single batch limit 64 datagrams ਹੈ, GSO single-packet payload limit protocol family 'ਤੇ basis 'ਤੇ IPv4 65507 bytes / native IPv6 65487 bytes 'ਤੇ converge ਹੁੰਦਾ ਹੈ (`gso_max_seg` probe fail ਜਾਂ downgrade ਹੋਣ 'ਤੇ 1 return ਹੁੰਦਾ ਹੈ); kernel `UDP_SEGMENT` support ਨਾ ਕਰੇ ਜਾਂ limit-exceed error ਹੋਵੇ ਤਾਂ automatically split ਜਾਂ `sendmmsg` path 'ਤੇ switch ਕਰਕੇ send ਕੀਤਾ ਜਾਂਦਾ ਹੈ।

### Unix Domain Socket

`uds` feature enable ਕਰਨਾ ਲਾਜ਼ਮੀ ਹੈ।

- `LinuxDriver` `UdsDriver` implement ਕਰਦਾ ਹੈ, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ਤੇ `uds_shutdown` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ, path ਤੇ abstract namespace sockets support ਕਰਦਾ ਹੈ।

### File Operations ਤੇ Zero-Copy Send

- `fs` ਫੀਚਰ ਖੁੱਲ੍ਹਣ ਤੇ `LinuxFile` (`raw_fd` ਅਤੇ `AsRawFd`) ਐਕਸਪੋਰਟ ਹੁੰਦਾ ਹੈ, `LinuxDriver` `FsDriver` ਅਦਾ ਕਰਦਾ ਹੈ, `Cap::direct_io` ਸੱਚ ਹੋਣ 'ਤੇ, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring` 'ਚ `SyncMode::Data` ਅਤੇ `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` ਵਰਤਦੇ ਹਨ, `epoll` 'ਚ `fdatasync` ਅਨੁਰੂਪ ਹੁੰਦੇ ਹਨ, `SyncMode::Full` `fsync` ਵਰਤਦਾ ਹੈ), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ਡੀਫੌਲਟ `file_drop`, ਅਤੇ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।
- `fs` ਅਤੇ `tcp` ਦੋਵੇਂ ਖੁੱਲ੍ਹੇ ਹੋਣ 'ਤੇ, `LinuxDriver` `SendFileDriver::send_file_raw` ਅਦਾ ਕਰਦਾ ਹੈ: `io_uring` ਕੋਰ-ਲੋਕਲ ਜੋੜੀ ਪਾਈਪ ਕੈਸ਼ ਕਰਦਾ ਹੈ ਅਤੇ `splice` ਰਾਹੀਂ ਫਾਈਲ ਰੇਂਜ ਨੂੰ ਸਟ੍ਰੀਮਿੰਗ ਸਾਕੇਟ ਉੱਤੇ ਐਸਿੰਕ੍ਰੋਨਸ ਰੂਪ ਵਿੱਚ ਮੋਟਰ ਕਰਦਾ ਹੈ, `epoll` `sendfile(2)` ਰਾਹੀਂ ਉਸੇ ਜ਼ੀਰੋ-ਕੋਪੀ ਸੈਂਡ ਪੂਰਾ ਕਰਦਾ ਹੈ।
- `io_uring` ਫਿਕਸਡ ਬਾਫਰ ਸਪੋਰਟ ਕਰਦਾ ਹੈ: `register_buf_li` `IoSliceRaw` ਲਿਸਟ ਰਾਹੀਂ `IORING_REGISTER_BUFFERS` ਰਜਿਸਟਰ ਕਰਦਾ ਹੈ, `file_read_fixed_at` ਅਤੇ `file_write_fixed_at` ਸਲਾਟ ਇੰਡੈਕਸ ਰਾਹੀਂ `READ_FIXED` / `WRITE_FIXED` ਵਰਤਦੇ ਹਨ, ਹਰ ਟ੍ਰਾਂਸਫਰ 'ਚ ਪੇਜ ਲਾਕ ਖਰਚ ਤੋਂ ਬਚਦੇ ਹਨ; `unregister_buf_li` ਅਨ-ਰਜਿਸਟਰ ਕਰਦਾ ਹੈ, ਡ੍ਰਾਈਵਰ ਡਿਸਟ੍ਰਾਕਸ਼ਨ 'ਤੇ ਰਿੰਗ ਬੰਦ ਕਰਨ ਤੋਂ ਪਹਿਲਾਂ ਆਪਣੇ ਆਪ ਅਨ-ਰਜਿਸਟਰ ਹੁੰਦਾ ਹੈ।
- `register_buf_li` `unsafe` ਮੈਥਡ ਹੈ: ਰਜਿਸਟ੍ਰੇਸ਼ਨ ਦੌਰਾਨ ਬਾਫਰ ਦਾ ਪਤਾ ਅਤੇ ਲੰਬਾਈ ਭਰੋਸੇਯੋਗ ਰਹਿਣੀ ਚਾਹੀਦੀ ਹੈ, ਫ੍ਰੀ ਜਾਂ ਰੀਆਲਾਕ ਦਾ ਖ਼ੁਦ ਨਾ ਹੋਵੇ। `epoll` ਬੈਕਊਂਡ 'ਚ ਫਿਕਸਡ ਬਾਫਰ ਟੇਬਲ ਨਹੀਂ ਹੁੰਦੀ, ਰਜਿਸਟ੍ਰੇਸ਼ਨ `Unsupported` ਭੇਦਦੀ ਹੈ, ਅਨ-ਰਜਿਸਟ੍ਰੇਸ਼ਨ ਖਾਲੀ ਐਕਸ਼ਨ ਹੈ।

### Non-Linux Cross Build

ਗੈਰ-ਲਿਨਕਸ ਟਾਰਗੇਟ 'ਚ ਡ੍ਰਾਈਵਰ, ਨੈੱਟਵਰਕ ਅਤੇ ਫਾਈਲ ਟਾਈਪ ਐਕਸਪੋਰਟ ਨਹੀਂ ਹੁੰਦੇ, crate ਮੁੱਖ ਭਾਗ ਖਾਲੀ ਹੁੰਦਾ ਹੈ, ਇਸ ਨਾਲ ਅਪਰ-ਲੇਅਰ ਵਰਕਸਪੇਸ macOS, Windows ਆਦਿ ਐਨਵਾਇਰਨਮੈਂਟ ਵਿੱਚ ਕਰਾਸ-ਪਲੇਟਫਾਰਮ ਕੰਪਾਈਲ ਅਤੇ ਚੈੱਕ ਪੂਰੇ ਕਰ ਸਕਦਾ ਹੈ।
