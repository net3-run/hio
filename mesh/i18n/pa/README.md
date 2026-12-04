# hio_mesh

hio ਰਨਟਾਈਮ ਦਾ ਕ੍ਰੋ-ਕੋਰ ਕਮਿਊਨਿਕੇਸ਼ਨ ਲੇਅਰ, ਸ਼ੇਅਰਡ ਮੈਮੋਰੀ ਮਲਟੀ-ਕੋਰ ਅਤੇ ਥ੍ਰੈਡ-ਬਾਊਂਡਡ ਰਨਟਾਈਮ ਲਈ। ਇਹ ਹਰ ਕੋਰ ਜੋੜੇ ਲਈ ਇੱਕ ਦਿਸ਼ਾ-ਬੱਧ ਸਿੰਗਲ-ਪ੍ਰੋਡਿਊਸਰ ਸਿੰਗਲ-ਕੰਯੂਮਰ ਚੈਨਲ ਰੱਖਦਾ ਹੈ, ਹਰ ਕੋਰ ਲਈ ਇੱਕ ਇਨਬਾਕਸ ਜਿਸ ਵਿੱਚ ਬਾਹਰੀ ਪ੍ਰੋਡਿਊਸਰ ਏਕਸਾਰ ਲਿਖ ਸਕਦੇ ਹਨ, ਅਤੇ ਸਲੀਪ ਐੱਜ ਨਾਲ ਕ੍ਰੋ-ਕੋਰ ਵੇਕਅੱਪ ਦਾ ਸਹਿ-ਕਾਰੀ ਨਿਰਧਾਰਿਤ ਕਰਦਾ ਹੈ।

ਚੈਨਲ ਅਤੇ ਇਨਬਾਕਸ ਉੱਪਰ ਤਿੰਨ ਸਬਸਿਸਟਮ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ: `SockDispatcher` ਲਿਸਟਨਰ ਪੱਖ ਤੋਂ ਮਿਲੇ ਬਾਊਂਡ-ਨਾ-ਵਾਲੇ ਸੋਕਟਾਂ ਨੂੰ ਲੋਡ ਅਨੁਸਾਰ ਹਰ ਕੋਰ ਤੇ ਵੰਡਦਾ ਹੈ; `SpawnHub` ਹਰ ਕੋਰ ਲਈ ਇਨਬਾਕਸ ਬਣਾਉਂਦਾ ਹੈ ਅਤੇ worker ਤੇ client ਵਿੱਚ ਵੰਡਦਾ ਹੈ, `SpawnClient::spawn_on` `!Send` future ਨੂੰ ਨਿਰਧਿਸ਼ਟ ਕੋਰ 'ਤੇ ਚਲਾਉਣ ਲਈ ਭੇਜਦਾ ਹੈ; `Sharded<T>` ਹਰ ਕੋਰ ਲਈ ਆਪਣੀ ਥ੍ਰੈਡ 'ਤੇ ਇੱਕ `!Send` ਸਰਵਿਸ ਇੰਸਟਾਂਸ ਰੱਖਦਾ ਹੈ, ਅਤੇ ਕ੍ਰੋ-ਕੋਰ ਕਾਲ ਦਾ ਪ੍ਰਵੇਸ਼ ਬਿੰਦੂ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ। ਇਹ ਸਾਰੇ ਪਾਥ ਸਿਰਫ਼ ਮਾਲਕੀ ਹੋਟੇ ਹਨ, ਟਾਸਕ ਸਥਿਤੀ ਸਾਂਝੀ ਨਹੀਂ ਕੀਤੀ ਜਾਂਦੀ।

## ਕੋਰ ਫੀਚਰ

- ਲੇਜ਼ੀ-ਆਲੋਕੇਟਿਡ ਡਾਇਰਕਟਿਡ SPSC ਮੈਟ੍ਰਿਕਸ: `MeshSpscMatrix::new(core_cnt, ring_cap)` ਸਿਰਫ਼ `core_cnt²` `CachePad<LazySpscRing<T>>` ਹੈੱਡਰ ਆਲੋਕੇਟ ਕਰਦਾ ਹੈ, ਸਲੋਟ ਏਰੇਅ ਨੂੰ ਸਿਰਫ਼ ਪਹਿਲੀ ਲਿਖਾਈ ਤੇ ਆਲੋਕੇਟ ਕੀਤਾ ਜਾਂਦਾ ਹੈ। ਅਣਕਮਿਊਨਿਕੇਟਿਡ ਡਾਇਰਕਟਿਡ ਜੋੜੇ ਅਤੇ ਅਵਰਤਿਊਡ ਡਾਇਗੋਨਲ ਸਲੋਟ ਮੈਮੋਰੀ ਨਹੀਂ ਲੈਂਦੇ। `CachePad` x86_64 ਅਤੇ aarch64 'ਤੇ 128 ਬਾਈਟ ਐਲਾਈਨਮੈਂਟ 'ਤੇ ਹੁੰਦਾ ਹੈ, ਐਡਜ਼ੈਂਟ ਡਾਇਰਕਟਿਡ ਜੋੜੇ ਕੈਸ਼ ਲਾਈਨ ਖੋਹ ਨਹੀਂ ਕਰਦੇ। ਮੈਟ੍ਰਿਕਸ `!Sync` ਹੈ, `split` ਕੋਰ-ਵਾਧੀ ਯੂਨਿਕ `CoreEndpoint` ਕੱਢਦਾ ਹੈ; ਐਂਡਪੋਇੰਟ `Send` ਪਰ `!Sync` ਹੈ, ਜੋ ਯਕੀਨੀ ਬਣਾਉਂਦਾ ਹੈ ਕਿ ਹਰ ਰਿੰਗ 'ਚ ਸਿਰਫ਼ ਇੱਕ ਪ੍ਰੋਡਿਊਸਰ ਥ੍ਰੇਡ ਅਤੇ ਇੱਕ ਕੰਜਿਊਮਰ ਥ੍ਰੇਡ ਹੋਵੇ।
- ਸੈਗਮੈਂਟਡ ਬਕਸ-ਫ੍ਰੀ MPSC ਇਨਬਾਕਸ: `MpscInbox<T>` ਸਿੱਧਾ `hio_queue::MpscSeg<T>` ਨਾਲ ਮੁੱਲ ਸੰਭਾਲਦਾ ਹੈ, ਪਹਿਲੀ ਐਨਕਿਊ ਤੋਂ ਪਹਿਲਾਂ ਕੋਈ ਅਲੋਕੇਸ਼ਨ ਨਹੀਂ, ਸਥਿਰ ਟ੍ਰੈਫਿਕ 64-ਸਲਾਟ ਬਲਾਕਸ ਵਿੱਚ ਰੀਊਜ਼ ਕਰਦਾ ਹੈ ਅਤੇ ਦੋ ਸਪਾਰ ਬਲਾਕਸ ਰੱਖਦਾ ਹੈ, ਹੁਣ ਹਰ ਸੰਦੇਸ਼ ਲਈ ਬਕਸਿੰਗ ਨਹੀਂ। ਐਨਕਿਊ ਪਹਿਲਾਂ `pending_cnt.fetch_add(1, Release)` ਕਰਦਾ ਹੈ ਫਿਰ ਮੁੱਲ ਲਿਖਦਾ ਹੈ, ਸਲੀਪ ਐੱਜ ਦਾ ਰੀ-ਚੈੱਕ ਜਾਰੀ ਪਬਲਿਸ਼ ਹੋ ਰਹੇ ਤੱਤਾਂ ਨੂੰ ਛੱਡ ਕੇ ਨਹੀਂ ਜਾਣਦਾ; `try_pop` ਕੱਢਣ ਤੋਂ ਬਾਅਦ `fetch_sub(1, AcqRel)` ਕਰਦਾ ਹੈ, ਪਲੇਸਹੋਲਡਰ ਪਰ ਅਪਬਲਿਸ਼ਡ ਤੱਤਾਂ 'ਤੇ ਪਹੁੰਚਣ 'ਤੇ ਬੈਕਆਫ਼ ਕਰਦਾ ਹੈ ਸਪਿਨ ਦੀ ਬਜਾਏ, `trim_spare` ਸਪਾਰ ਬਲਾਕਸ ਵਾਪਸ ਕਰ ਸਕਦਾ ਹੈ। ਪ੍ਰੋਡਿਊਸਰ `MpscPush<'_, T>` ਨਾਲ ਲਿਖਦੇ ਹਨ, ਇਨਬਾਕਸ ਆਪਣਾ ਅਪ `!Sync` ਰਹਿੰਦਾ ਹੈ, ਸਿੰਗਲ ਕੰਯੂਮਰ ਬੰਧਨ ਪਾਏ ਰਹਿੰਦਾ ਹੈ।
- ਸਲੀਪ ਐੱਜ ਵੇਕਅੱਪ: `CoreWakeGate<R>` ਚਾਰ ਸਥਿਤੀਆਂ `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` ਨਾਲ ਦੋਵਾਂ ਪੱਖਾਂ ਦਾ ਸਹਿ-ਕਾਰੀ ਨਿਰਧਾਰਿਤ ਕਰਦਾ ਹੈ, ਸਟੇਟ ਮਸ਼ੀਨ `hio_queue::SleepGate` ਦਾ ਪੁਨਰ-ਉਪਭੋਗ ਕਰਦੀ ਹੈ, ਏਕਸੀਕਿਊਟਰ ਅਤੇ ਹੋਰ hio ਕੰਪੋਨੈਂਟਾਂ ਨਾਲ ਇੱਕੋ Dekker ਐੱਜ ਬੰਦ ਕਰਦੀ ਹੈ। ਪ੍ਰੋਡਿਊਸਰ ਪਹਿਲਾਂ ਸੰਦੇਸ਼ਾ ਪਬਲਿਸ਼ ਕਰਦਾ ਹੈ, `light_barrier` ਚਲਾਉਣ ਤੋਂ ਬਾਅਦ ਸਥਿਤੀ ਪੜ੍ਹਦਾ ਹੈ; ਸਿਰਫ਼ `CORE_SLEEPING -> CORE_PENDING` ਇਹ ਛੋਟੀ ਐੱਜ ਹੀ `RemoteWake` ਨੂੰ ਕਾਲ ਕਰਦੀ ਹੈ ਕਰਨਲ ਵਿੱਚ ਜਾਣ ਲਈ, ਬੈਕਐਂਡ ਆਵੇਜ਼ ਕਰਨ ਤੋਂ ਬਾਅਦ `CORE_NOTIFIED` ਸੈੱਟ ਕੀਤਾ ਜਾਂਦਾ ਹੈ। `CORE_PENDING` 'ਤੇ ਟੱਕਰ ਖਾਣ ਵਾਲਾ ਪ੍ਰੋਡਿਊਸਰ ਇਸ ਕਲੇਮ ਦੇ ਸੇਟਲ ਹੋਣ ਦੀ ਉਡੀਕ ਕਰਦਾ ਹੈ, ਡੈਲੀਵਰ ਨਹੀਂ ਹੋਏ ਕਲੇਮ ਨੂੰ ਨੋਟੀਫਾਈਡ ਮੰਨ ਕੇ ਨਹੀਂ ਛੱਡਦਾ; ਵੇਕਅੱਪ ਫੇਲ ਹੋਣ 'ਤੇ ਐੱਜ `CORE_SLEEPING` ਵਿੱਚ ਵਾਪਸ ਹੁੰਦੀ ਹੈ, ਅਗਲਾ ਪ੍ਰੋਡਿਊਸਰ (ਜਾਂ ਕਾਲਰ ਰੀਟ੍ਰਾਈ) ਵੇਕਅੱਪ ਮੁੜ ਸ਼ੁਰੂ ਕਰੇਗਾ। ਕੰਯੂਮਰ `prepare_sleep` ਪਹਿਲਾਂ ਸਲੀਪ ਸਥਿਤੀ ਵਿੱਚ ਜਾਂਦਾ ਹੈ (ਇਹ ਓਪਰੇਸ਼ਨ ਆਪਣੇ ਨਾਲ ਪੂਰੇ ਪ੍ਰੋਸੈਸ ਦਾ ਰਾਈਟ ਬਫਰ ਫਲਸ਼ ਕਰਦਾ ਹੈ), ਫਿਰ ਕੀਊ ਦਾ ਰੀ-ਚੈੱਕ ਕਰਦਾ ਹੈ, ਸਿਰਫ਼ ਅਸਲ ਵਿੱਚ ਕੋਈ ਕੰਮ ਨਾ ਹੋਵੇ ਤਾਂ ਟੁੱਕਣ ਦੀ ਇਜਾਜ਼ਤ ਹੁੰਦੀ ਹੈ; ਟੁੱਕਣ ਤੋਂ ਵਾਪਸੀ ਤੋਂ ਬਾਅਦ `finish_sleep` ਕਾਲ ਕਰਦਾ ਹੈ। `WakeMatrix<R>` ਹਰ ਕੋਰ ਲਈ ਇੱਕ ਸੁਤੰਤਰ ਕੈਸ਼-ਲਾਈਨ-ਅਲਾਈਨਡ ਗੇਟ ਸੰਭਾਲਦੀ ਹੈ, `new` ਨਾਲ ਸੁਤੰਤਰ ਸਥਿਤੀ ਬਣਾਈ ਜਾ ਸਕਦੀ ਹੈ, ਜਾਂ `new_with_state` ਨਾਲ ਏਕਸੀਕਿਊਟਰ ਦਾ `CoreState` ਸਾਂਝਾ ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ।
- ਰਿਮੋਟ ਐਕਸੀਕਿਊਸ਼ਨ `!Send` future: `SpawnClient::spawn_on` ਦੇ ਸੰਕੁਲਨ `F: AsyncFnOnce() -> T + Send + 'static` ਅਤੇ `T: Send + 'static` ਹਨ, ਕਲੋਜ਼ਰ ਏਨਵਾਇਰਨਮੈਂਟ ਅਤੇ ਆੱਉਟਪੁੱਟ ਨੂੰ ਥ੍ਰੈਡਾਂ ਖੋਹ ਕੇ ਜਾਣਾ ਚਾਹੀਦਾ ਹੈ, ਟਾਰਗੇਟ ਕੋਰ ਵਿੱਚ ਬਣਾਏ future `!Send` ਹੋ ਸਕਦੇ ਹਨ, `Rc`, `Cell`, `RefCell` ਰੱਖ ਸਕਦੇ ਹਨ। ਟਾਰਗੇਟ ਕੋਰ ਥ੍ਰੈਡ `CoreContext` ਵਿੱਚ ਦਾਖਲ ਹੋਣ 'ਤੇ ਕਲੋਜ਼ਰ ਚਲਾਉਂਦਾ ਹੈ, ਅਤੇ `try_spawn_local` ਨਾਲ future ਦਾ ਸਕੈਜ਼ੂਲ ਕਰਦਾ ਹੈ; panic ਫੜੇ ਜਾਂਦੇ ਹਨ ਅਤੇ `MeshError::TaskPanicked` ਵਿੱਚ ਬਦਲੇ ਜਾਂਦੇ ਹਨ। ਨਤੀਜਾ `RemoteJoinHandle<T>` ਰਾਹੀਂ ਵਾਪਸ ਹੁੰਦਾ ਹੈ, ਇਹ ਹੈਂਡਲ `hio_queue::Oneshot` ਲਾਕ-ਫ੍ਰੀ ਸਿੰਗਲ-ਵੈਲਿਊ ਚੈਨਲ 'ਤੇ ਅਧਾਰਿਤ ਹੈ, ਟਾਰਗੇਟ ਕੋਰ ਨਤੀਜਾ ਪਬਲਿਸ਼ ਕਰਦਾ ਹੈ ਬਿਨਾਂ ਲਾਕ ਦੇ, ਮੂਲ ਕੋਰ, ਤੀਜਾ ਕੋਰ ਜਾਂ ਬਾਹਰੀ ਏਕਸੀਕਿਊਟਰ ਵਿੱਚ ਉਡੀਕੀ ਜਾ ਸਕਦੀ ਹੈ; ਹੈਂਡਲ ਛੱਡਣ ਨਾਲ ਸਿਰਫ਼ ਉਡੀਕ ਖਤਮ ਹੁੰਦੀ ਹੈ, ਟਾਸਕ ਰੱਦ ਨਹੀਂ ਹੁੰਦਾ।
- ਸਮਮਿਤੀ ਸ਼ੇਅਰਡ ਕੰਟੇਨਰ: `Sharded<T>` ਹਰ ਕੋਰ ਲਈ ਆਪਣੀ ਥ੍ਰੈਡ 'ਤੇ ਇੱਕ `!Send` ਸਰਵਿਸ ਇੰਸਟਾਂਸ ਬਣਾਉਂਦਾ ਹੈ, `invoke_on` / `invoke_on_all` / `map_reduce` ਕ੍ਰੋ-ਕੋਰ ਕਾਲ ਕਰਦੇ ਹਨ ਅਤੇ ਨਤੀਜੇ ਇਕੱਠੇ ਕਰਦੇ ਹਨ, `stop` ਪਹਿਲਾਂ ਟਾਸਕ ਖਾਲੀ ਕਰਦਾ ਹੈ ਫਿਰ ਇੱਕ-ਇੱਕ ਕਰਕੇ ਰੀਕਲਮ ਕਰਦਾ ਹੈ। `invoke_on` ਸਿਰਫ਼ ਇੱਕ ਵਾਰ ਵੇਕਅੱਪ ਭੇਜਦਾ ਹੈ: ਟਾਸਕ ਐਨਕਿਊ ਹੋਣ 'ਤੇ ਸ਼ੇਅਰਡ ਦੇ ਆਪਣੇ ਰੂਟ ਵੇਕਰ ਟਾਰਗੇਟ Future ਨੂੰ ਮਾਰਕ ਕਰਦਾ ਹੈ ਅਤੇ ਲੂਪ ਨੂੰ ਵੇਕ ਕਰਦਾ ਹੈ; ਸ਼ੇਅਰਡ ਲੂਪ ਅਤੇ ਸਟਾਪ ਸਿਗਨਲ ਇੱਕੋ ਲਾਕ-ਫ੍ਰੀ ਵੇਕਅੱਪ ਸਲਾਟ ਸਾਂਝਾ ਕਰਦੇ ਹਨ, ਪੁਰਾਣਾ ਵੇਕਰ ਬਦਲਣ 'ਤੇ ਸਿਰਫ਼ ਪੁਰਾਣਾ ਬਾਕਸ ਰਿਟਾਇਰਮੈਂਟ ਲਿੰਕਡ-ਲਿਸਟ 'ਤੇ ਲਗਾਇਆ ਜਾਂਦਾ ਹੈ, ਸਲਾਟ ਦੇ ਡਿਸਟ੍ਰੈਕਟ ਹੋਣ ਤੋਂ ਬਾਅਦ ਆਜ਼ਾਦ ਕੀਤਾ ਜਾਂਦਾ ਹੈ। `start_with_arg` ਹਰ-ਕੋਰ ਪੈਰਾਮੀਟਰ ਰਿਸੀਵ ਕਰਦਾ ਹੈ, `start_with_enter` ਡ੍ਰਾਈਵਰ ਬਣਨ ਤੋਂ ਬਾਅਦ ਇੱਕ ਐਂਟਰੀ ਗਾਰਡ ਸਿੰਸਟਾਲ ਕਰਦਾ ਹੈ ਜੋ ਵਰਕਰ ਥ੍ਰੈਡ ਨਾਲ exit ਤੱਕ ਜਿਊਂਦਾ ਹੈ, `init` ਅਤੇ ਸਾਰੇ ਕਾਲਾਂ ਨੂੰ ਕਵਰ ਕਰਦਾ ਹੈ; `start_with_enter_tick` ਸ਼ੇਅਰਡ ਏਕਸੀਕਿਊਟਰ ਨੂੰ ਕਾਲਰ ਦੇ ਰਨਟਾਈਮ ਟਾਈਮਰ ਟਿੱਕ ਨਾਲ ਜੋੜਦਾ ਹੈ।
- ਸੋਕੇਟ ਡਿਸਪੈਚ: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ਕੋਰ ਗਿਣਤੀ, ਰਿੰਗ ਕੈਪਾਸਿਟੀ, ਵੇਕਅੱਪ ਮੈਟ੍ਰਿਕਸ ਅਤੇ ਚੋਣ ਪਾਲਸੀ ਫਿਕਸ ਕਰਦਾ ਹੈ, `split` ਹਰ ਕੋਰ ਨੂੰ ਇੱਕ `SockCorePort`, ਸਾਂਝਾ `Arc<CoreLoadTable>` ਅਤੇ `Arc<WakeMatrix<R>>` ਦਿੰਦਾ ਹੈ। `CoreLoadTable` ਹਰ ਕੋਰ ਲਈ ਇੱਕ ਕੈਸ਼-ਲਾਈਨ-ਅਲਾਈਨਡ `AtomicU32` ਰੱਖਦਾ ਹੈ; `SelectPolicy::PowerOfTwo` ਸਿਰਫ਼ ਦੋ ਰਿਲੈਕਸਡ ਰੀਡ ਕਰਦਾ ਹੈ ਅਤੇ ਕਾਂਸਟੈਂਟ ਟਾਈਮ ਵਿੱਚ ਟਾਰਗੇਟ ਚੁਣਦਾ ਹੈ, `RoundRobin` ਪੋਰਟ-ਪ੍ਰਾਈਵੇਟ ਕੁਰਸਰ ਵਰਤਦਾ ਹੈ, `LeastLoaded` ਲੀਨੀਅਰ ਸਕੈਨ ਕਰਦਾ ਹੈ; ਰੈਂਡਮ ਸੋਰਸ `fastrand::Rng` ਹੈ, ਸੀਡ ਕਾਲਰ ਦੁਆਰਾ ਦਿੱਤਾ ਜਾਂਦਾ ਹੈ। ਹਰ ਡਿਸਪੈਚ ਪਹਿਲਾਂ `OwnedConnGuard::acquire` ਨਾਲ ਟਾਰਗੇਟ ਲੋਡ ਸਲਾਟ ਆਕਿਊ ਕਰਦਾ ਹੈ, ਰਿੰਗ ਫੁੱਲ, ਕੈਂਸਲ ਜਾਂ ਕਲੋਜ਼ਡ ਹੋਣ 'ਤੇ ਐਨਵੈਲਪ ਦੀ ਡੈਸਟ੍ਰੈਕਸ਼ਨ ਨਾਲ ਆਟੋਮੈਟਿਕ ਰੋਲਬੈਕ। ਟਾਰਗੇਟ ਕੋਰ `try_recv_from` ਜਾਂ `drain_inbox` ਰਾਹੀਂ `AdoptedSock<S>` ਪ੍ਰਾਪਤ ਕਰਦਾ ਹੈ, ਸੋਕੇਟ ਜੀਵਤ ਰਹਿਣ ਦੌਰਾਨ ਲੋਡ ਕਾਉਂਟ ਬਣਿਆ ਰਹਿੰਦਾ ਹੈ, ਗਾਰਡ ਛੱਡਣ ਤੋਂ ਬਾਅਦ ਉਹ ਕੋਰ ਦਾ ਕਾਉਂਟ ਇੱਕ ਘਟਾਇਆ ਜਾਂਦਾ ਹੈ, ਕੋਈ ਹੋਰ ਕਨੈਕਸ਼ਨ ਨਾ ਹੋਵੇ ਤਾਂ ਜ਼ੀਰੋ ਹੋ ਜਾਂਦਾ ਹੈ।

## ਫਾਈਲ ਲੇਆਊਟ

- `src/lib.rs`: ਮੌਡਿਊਲ ਡਿਕਲੇਰੇਸ਼ਨ, crate ਰੁੱਟ ਰੀ-ਐਕਸਪੋਰਟ, crate-ਲੈਵਲ ਡੌਕਿਊਮੈਂਟੇਸ਼ਨ ਅਤੇ ਗਲੋਬਲ ਲਿੰਟ ਬਾਊਂਡਸ।
- `src/error.rs`: `MeshError` ਦੇ ਹਰ ਫੈਲਿਊਰ ਬ੍ਰਾਂਚ ਅਤੇ `Result<T>` ਐਲੀਅਸ।
- `src/spsc.rs`: `MeshSpscMatrix` ਅਤੇ ਕੋਰ-ਵਾਧੀ ਐਂਡਪੋਇੰਟ `CoreEndpoint`।
- `src/mpsc.rs`: `MpscInbox` ਅਤੇ ਪ੍ਰੋਡਿਊਸਰ ਹੈਂਡਲ `MpscPush`।
- `src/wake.rs`: `CoreWakeGate` ਚਾਰ-ਸਥਿਤੀ ਐੱਜ ਅਤੇ `WakeMatrix`।
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` ਅਤੇ `hio_queue::Oneshot` 'ਤੇ ਅਧਾਰਿਤ `RemoteJoinHandle`।
- `src/sharded.rs`: `Sharded<T>` ਸਮਮਿਤੀ ਸ਼ੇਅਰਡ ਕੰਟੇਨਰ, ਦੋ-ਫੇਜ਼ ਸਟਾਰਟਅੱਪ ਅਤੇ ਐਂਟਰੀ ਗਾਰਡ ਲਾਈਫਸਾਈਕਲ।
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ਅਤੇ `SelectPolicy`।
- `examples/spawn_dispatch.rs`: ਰਿਮੋਟ `!Send` ਫਿਊਚਰ ਚਲਾਉਣਾ ਅਤੇ ਕੋਰ-ਵਾਧੀ ਸਾਕੇਟ ਡਿਸਪੈਚ ਦਾ ਪੂਰਾ ਡੈਮੋ।

## ਵਰਤੋਂ ਅਤੇ ਇੰਟਰਫੇਸ

ਹੇਠ ਦਿੱਤਾ ਪੂਰਾ ਚਲਾਇਆ ਜਾਣ ਯੋਗ ਏਗਜ਼ੈਂਪਲ `examples/spawn_dispatch.rs` ਨਾਲ ਜੁੜਦਾ ਹੈ:

```rust
//! ਕੰਯੂਨਿੰਗ ਕੋਰ 'ਤੇ `!Send` future ਚਲਾਓ, ਅਤੇ mesh ਦੇ ਕੋਰਾਂ ਵਿਚਕਾਰ ਸੋਕਟ ਵੰਡੋ।

use std::{
  cell::Cell,
  error::Error,
  future::Future,
  io,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::RemoteWake;

/// ਰਿਮੋਟ-ਸਪਾਊਨਡ ਵਰਕਰ ਕੋਰ ਲੈਵੋ।
const SPAWN_CORE: usize = 0;

/// ਡਿਸਪੈਚਰ ਨੂੰ ਸੌਂਪੇ ਸੋਕਟਾਂ ਦੀ ਗਿਣਤੀ।
const CONN_CNT: usize = 16;

/// ਡਿਸਪੈਚਰ ਦੁਆਰਾ ਕਵਰ ਕੀਤੇ ਕੋਰਾਂ ਦੀ ਗਿਣਤੀ।
const CORE_CNT: usize = 3;

/// ਰਿੰਗ ਕੈਪਾਸਿਟੀ: ਹਰ ਡਿਸਪੈਚਡ ਸੋਕੇਟ ਫਿੱਟ ਹੋ ਜਾਵੇਗਾ, ਕੀਊ-ਫੁੱਲ ਰੋਲਬੈਕ ਨਹੀਂ।
const RING_CAP: usize = CONN_CNT;

/// ਹਰ ਰਾਊਂਡ ਵਿੱਚ ਵਰਕਰ ਥ੍ਰੈਡ ਦੁਆਰਾ ਪ੍ਰੋਸੈਸ ਕੀਤੇ ਜੋਬ ਅਤੇ ਟਾਸਕ ਬਜੈਟ।
const BUDGET: usize = 32;

/// ਲੀਨੀਅਰ ਸੋਕੇਟ ਸਿਮੂਲੇਟ: `Copy` ਨਹੀਂ, ਇਸ ਲਈ ਡਿਸਪੈਚ ਕਦੇ ਅਸਲ ਦਸਕ੍ਰਿਪਟਰ ਵਾਂਗ ਮੁੱਵੇ ਜਾਂਦਾ ਹੈ।
struct MockUnboundSock {
  /// ਫਾਈਲ ਦੈਸਕ੍ਰਿਪਟਰ ਦੀ ਥਾਂ 'ਤੇ ਯੂਨਿੱਕ ਆਈਡੈਂਟੀਫਾਇਰ।
  fd_id: usize,
}

/// ਸੋਕੇਟ ਆਈਡੀ ਤੋਂ ਡੈਰਾਈਵਡ ਡੀਟਰਮਿਨਿਸਟਿਕ ਪੀਅਰ ਅਡ੍ਰੈਸ।
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// ਬਾਊਂਡਲੈਸ ਚੈਨਲ 'ਤੇ ਅਧਾਰਿਤ ਵੇਕ ਹੈਂਡਲ।
///
/// ਸਲੀਪ ਰੀ-ਚੈੱਕ ਅਤੇ ਟੁੱਕਣ ਵਿਚਕਾਰ ਜਾਰੀ ਕੀਤਾ ਵੇਕਅੱਪ ਕੀਊ ਵਿੱਚ ਰਹਿੰਦਾ ਹੈ, ਇਸ ਲਈ
/// ਵਰਕਰ ਥ੍ਰੈਡ ਪਹਿਲਾਂ ਹੀ ਹੋ ਚੁੱਕੇ ਨੋਟੀਫਾਕਸ਼ਨ 'ਤੇ ਬਲਾਕ ਨਹੀਂ ਹੋਵੇਗਾ।
#[derive(Clone)]
struct ParkWake {
  /// ਟੁੱਕੇ ਹੋਏ ਵਰਕਰ ਥ੍ਰੈਡ ਨੂੰ ਵੇਕ ਕਰੋ।
  tx: Sender<()>,
}

impl ParkWake {
  /// ਵਰਕਰ ਥ੍ਰੈਡ ਦੁਆਰਾ ਰੱਖੇ ਰਿਸੀਵਰ ਅਤੇ ਸੰਬੰਧਿਤ ਹੈਂਡਲ ਬਣਾਓ।
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// ਕਦੇ ਟੁੱਕਣ ਨਹੀਂ ਵਾਲੇ ਕੋਰ ਲਈ ਹੈਂਡਲ ਬਣਾਓ।
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> io::Result<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// ਉਡੀਕ ਵਾਲੀ ਥ੍ਰੈਡ 'ਤੇ ਟੁੱਕੇ ਹੋਏ ਲਾਕਲ ਟਾਸਕ ਵੇਕਅੱਪਰ ਛੱਡੋ।
struct ThreadWake {
  /// `block_on` 'ਤੇ ਬਲਾਕ ਹੋਈ ਥ੍ਰੈਡ।
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// ਕਾਲਰ ਥ੍ਰੈਡ 'ਤੇ `fut` ਚਲਾਓ ਜੋ ਤਕਮੀਲ ਤੱਕ ਹੋਵੇ।
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// ਇੱਕੇ ਕੋਰ ਲਈ ਸਪਾਊਨਡ ਜੋਬ ਅਤੇ ਲਾਕਲ ਟਾਸਕ ਖਾਲੀ ਕਰੋ, ਜਿੱਦਾਂ `stop` ਸੈੱਟ ਨਾ ਹੋਵੇ।
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` ਪਹਿਲਾਂ ਕੀਊਡ ਜੋਬਾਂ ਚਲਾਉਂਦਾ ਹੈ, ਫਿਰ ਸਲੀਪ ਗੇਟ ਦੇ ਫੁੱਲ ਬਾਰੀਅਰ ਹੇਠਾਂ
    // ਇਨਬਾਕਸ ਅਤੇ ਲਾਕਲ ਕੀਊ ਦਾ ਰੀ-ਚੈੱਕ ਕਰਦਾ ਹੈ, ਫਿਰ ਤੁੱਕਣ ਦੀ ਇਜਾਜ਼ਤ ਦਿੰਦਾ ਹੈ।
    let may_park = worker
      .run_step(BUDGET, || !ctx.ready().borrow().is_empty())
      .expect("run step");
    ctx.drive_budget(BUDGET);
    if may_park {
      if ctx.ready().borrow().is_empty() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep().expect("finish sleep");
    }
  }
}

/// `SPAWN_CORE` 'ਤੇ `!Send` future ਚਲਾਓ ਅਤੇ ਨਤੀਜੇ ਦੀ ਉਡੀਕ ਕਰੋ।
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  let handle: RemoteJoinHandle<u32> = client.spawn_on(SPAWN_CORE, async move || {
    // ਦੋ `Rc<Cell>` ਲਾਕਲ ਵੇਰੀਏਬਲ ਇਸ future ਨੂੰ `!Send` ਬਣਾਉਂਦੇ ਹਨ; ਦੋਵੇਂ ਸਿਰਫ਼
    // ਵਰਕਰ ਕੋਰ 'ਤੇ ਬਣਾਏ ਅਤੇ ਵਰਤੇ ਜਾਂਦੇ ਹਨ, ਕਾਲਰ ਥ੍ਰੈਡ 'ਤੇ ਕਦੇ ਨਹੀਂ।
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // ਟੁੱਕੇ ਹੋਏ ਵਰਕਰ ਥ੍ਰੈਡ ਨੂੰ ਆਜ਼ਾਦ ਕਰੋ, ਤਾਂ ਜੋ ਉਸਦਾ ਲੂਪ ਸਟਾਪ ਫਲੈਗ ਦੇਖੇ।
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// ਕਵਾਡ੍ਰੈਟਿਕ ਰੈਂਡਮ ਚੋਣ ਨਾਲ ਸਿਮੂਲੇਟਡ ਸੋਕਟ ਵੰਡੋ, ਅਤੇ ਲੋਡ ਰੀਲੀਜ਼ ਦੀ ਜਾਂਚ ਕਰੋ।
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // ਕੋਰ 0 ਅਕਸੇਪਟਰ ਵਜੋਂ: ਹਰ ਸੋਕੇਟ ਕਵਾਡ੍ਰੈਟਿਕ ਰੈਂਡਮ
  // ਪਾਲਸੀ ਦੁਆਰਾ ਚੁਣਿਆ ਜਾਂਦਾ ਹੈ, ਅਤੇ ਟਾਰਗੇਟ ਕੋਰ ਦੇ ਦਿਸ਼ਾ-ਬੱਧ ਰਿੰਗ ਰਾਹੀਂ ਮੁੱਵੇ ਜਾਂਦਾ ਹੈ।
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // ਹਰ ਪੋਰਟ ਆਪਣੇ ਕੋਰ ਲਈ ਭੇਜੇ ਸੋਕਟ ਖਾਲੀ ਕਰਦਾ ਹੈ।
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // ਅਪਣੇ ਕੀਤੇ ਸੋਕਟ ਛੱਡਣ ਨਾਲ ਸਾਰੇ ਗਾਰਡ ਰੀਲੀਜ਼ ਹੁੰਦੇ ਹਨ, ਅਤੇ ਲੋਡ ਟੇਬਲ ਜ਼ੀਰੋ ਹੋ ਜਾਂਦਾ ਹੈ।
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## ਡਿਜ਼ਾਈਨ ਪਿਛੋਕੜ

ਕ੍ਰੋ-ਕੋਰ ਕਮਿਊਨਿਕੇਸ਼ਨ ਦੀਆਂ ਦੋ ਆਮ ਰਣਨੀਤੀਆਂ ਹਨ: ਇੱਕ ਗਲੋਬਲ ਕੀਊ ਸਾਂਝੀ ਕਰਨੀ, ਜਾਂ ਹਰ ਕੋਰ ਜੋੜੇ ਲਈ ਅਡ਼ਿਲ ਚੈਨਲ ਬਣਾਉਣੀ। ਸਾਂਝੀ ਕੀਊ ਨੂੰ ਗਲੋਬਲ ਸਿੰਕ੍ਰੋਨਾਈਜ਼ੇਸ਼ਨ ਚਾਹੀਦੀ ਹੈ, ਜਿੰਨੇ ਜ਼ਿਆਦਾ ਕੋਰ ਉੱਤੇ ਉੱਤਣ ਔਰ ਜ਼ਿਆਦਾ ਹੁੰਦੇ ਹਨ; ਅਡ਼ਿਲ ਚੈਨਲ ਉੱਤਣ ਨੂੰ ਇੱਕ ਜੋੜੇ ਦੇ ਵਿਚਕਾਰ ਸੀਮਿਤ ਕਰਦੇ ਹਨ, ਪਰ `core_cnt²` ਰਿੰਗਾਂ ਦੇ ਸਲਾਟ ਮੈਮੋਰੀ ਅਸਲ ਕਮਿਊਨਿਕੇਸ਼ਨ ਟ੍ਰੈਫਿਕ ਤੋਂ ਬਹੁਤ ਜ਼ਿਆਦਾ ਹੋ ਸਕਦੀ ਹੈ। `hio_mesh` ਅਡ਼ਿਲ ਚੈਨਲਾਂ ਦਾ ਲਾਕ-ਫ੍ਰੀ ਗੁਣ ਰੱਖਦਾ ਹੈ, ਅਤੇ ਸਲਾਟ ਅਲੋਕੇਸ਼ਨ ਨੂੰ ਪਹਿਲੇ ਲਿਖਣ ਤੱਕ ਮੁਕੜਦਾ ਹੈ: ਫਿਕਸਡ ਕਸਟ ਸਿਰਫ਼ `core_cnt²` ਰਿੰਗ ਹੈਡਰ ਅਤੇ `core_cnt` ਵੇਕ ਗੇਟ ਹਨ, ਅਸਲ ਕਸਟ ਐਕਟਿਵ ਡਾਇਰੈਕਸ਼ਨਲ ਜੋੜਿਆਂ ਨਾਲ ਵਧਦਾ ਹੈ। ਆਈਡਲ ਕੋਰ ਜੋੜੇ ਨਾ ਸਲਾਟ ਅਲੋਕੇਟ ਕਰਦੇ ਹਨ, ਨਾ ਕੈਸ਼-ਲਾਈਨ ਉੱਤਣ ਪੈਦਾ ਕਰਦੇ ਹਨ।

ਸਲੀਪ ਐੱਜ ਦਾ ਡਿਜ਼ਾਈਨ ਦੋਵਾਂ ਪੱਖਾਂ ਦੀ ਅਸਮਮਿਤੀ ਕਸਟ ਲਈ ਹੈ। ਪ੍ਰੋਡਿਊਸਰ ਹਰ ਸੰਦੇਸ਼ 'ਤੇ ਸਿਰਫ਼ ਇੱਕ `light_barrier` ਅਤੇ ਇੱਕ ਸਥਿਤੀ ਰੀਡ ਕਰਦਾ ਹੈ, `CORE_RUNNING` ਜਾਂ `CORE_NOTIFIED` ਟਾਰਗੇਟ ਸਿਸਟਮ ਕਾਲ ਨਹੀਂ ਚਲਾਉਂਦੇ; ਕੰਯੂਮਰ ਹਰ ਟੁੱਕਣ 'ਤੇ ਸਿਰਫ਼ ਇੱਕ `heavy_barrier` ਕਰਦਾ ਹੈ, ਅਤੇ ਸਲੀਪ ਸਥਿਤੀ ਵਿੱਚ ਦਾਖਲ ਹੋਣ ਤੋਂ ਬਾਅਦ ਕੀਊ ਰੀ-ਚੈੱਕ ਨਾਲ ਲਾਓ ਹੋਏ ਵੇਕਅੱਪ ਐਂਡੋ ਦੇਖਥੇਰੀ ਕਰਦਾ ਹੈ। ਸਿਰਫ਼ `CORE_SLEEPING` ਤੋਂ `CORE_PENDING` ਤੱਕ ਕਲੇਮ ਕਰਨ ਵਾਲਾ ਪ੍ਰੋਡਿਊਸਰ ਬੈਕਐਂਡ ਵੇਕਅੱਪ ਕਾਲ ਕਰਦਾ ਹੈ, ਬੈਕਐਂਡ ਆਵੇਜ਼ ਕਰਨ ਤੋਂ ਬਾਅਦ `CORE_NOTIFIED` ਪਬਲਿਸ਼ ਹੁੰਦਾ ਹੈ; ਫੇਲ੍ਹ ਹੋਣ 'ਤੇ `CORE_SLEEPING` ਵਿੱਚ ਵਾਪਸ ਹੁੰਦਾ ਹੈ, ਬਾਅਦ ਦੇ ਪ੍ਰੋਡਿਊਸਰਾਂ ਦੀ ਨੋਟੀਫਿਕੇਸ਼ਨ ਇਹ ਵੇਕਅੱਪ ਮੁੜ ਸ਼ੁਰੂ ਕਰੇਗੀ। `CORE_PENDING` ਵਿੱਚ ਚੱਲ ਰਹੇ ਕਲੇਮ 'ਤੇ ਟੱਕਰ ਖਾਣ ਵਾਲਾ ਪ੍ਰੋਡਿਊਸਰ ਉਸਦੇ ਸੇਟਲ ਹੋਣ ਦੀ ਉਡੀਕ ਕਰਦਾ ਹੈ, ਇਸ ਲਈ "ਕਲੇਮ ਕੀਤਾ ਪਰ ਕਦੇ ਡੈਲੀਵਰ ਨਹੀਂ ਹੋਇਆ" ਨੂੰ ਨੋਟੀਫਾਈਡ ਮੰਨਣ ਵਾਲੀ ਐੱਜ ਨਹੀਂ ਹੁੰਦੀ। ਗੇਟ ਹਰ ਕੋਰ ਲਈ ਅਡ਼ਿਲ ਕੈਸ਼-ਲਾਈਨ ਖੰਡ ਰੱਖਦੇ ਹਨ, ਇੱਕ ਪ੍ਰੋਡਿਊਸਰ ਦੀ ਨੋਟੀਫਿਕੇਸ਼ਨ ਆਦਰਸ਼ ਕੋਰਾਂ ਦੀ ਸਲੀਪ ਸਥਿਤੀ ਨੂੰ ਇਨਵੈਲਿਡ ਨਹੀਂ ਕਰਦੀ।

ਸਾਕੇਟ ਪਲੇਸਮੈਂਟ ਕੁਆਡਰੇਟਿਕ ਰੈਂਡਮ ਸਿਲੈਕਸ਼ਨ ਵਰਤਦਾ ਹੈ: ਹਰ ਵਾਰ ਸਿਰਫ਼ ਦੋ ਕੋਰਾਂ ਦੇ ਲਕਸ਼ ਕਾਊਂਟ ਪੜ੍ਹੇ ਜਾਂਦੇ ਹਨ ਅਤੇ ਹਲਕਾ ਵਾਲਾ ਚੁਣਿਆ ਜਾਂਦਾ ਹੈ, ਗਲੋਬਲ ਲਾਕ ਨਹੀਂ ਚਾਹੀਦੀ, ਨਾ ਸਾਰੇ ਕੋਰਾਂ ਦਾ ਏਟਮਿਕ ਸਨੈਪਸ਼ਾਟ। `CoreLoadTable` ਦੇ ਕਾਊਂਟਰ ਇੱਕ-ਦੂਜੇ ਤੋਂ ਅਲੱਗ ਹਨ, ਸਿਲੈਕਸ਼ਨ ਨਤੀਜਾ ਸਿਰਫ਼ ਪਲੇਸਮੈਂਟ ਹਿੰਤ ਹੈ ਸਿੰਕ੍ਰੋਨਾਈਜ਼ੇਸ਼ਨ ਪੋਆਂਟ ਨਹੀਂ; ਅਸਲ ਸਹੀਤਾ `OwnedConnGuard` ਦੁਆਰਾ ਪੱਕੀ ਕੀਤੀ ਜਾਂਦੀ ਹੈ, ਰਿੰਗ ਫੁੱਲ, ਕੈਂਸਲ ਅਤੇ ਕਲੋਜ਼ ਸਾਰੇ ਐਨਵੈਲਪ ਡਿਸਟ੍ਰਕਟਸ਼ਨ 'ਤੇ ਧਿਆਨ ਨਾਲ ਇੱਕ ਵਾਰ ਚੁੱਕਣਾ ਰੋਲਬੈਕ ਕਰਦੇ ਹਨ। ਸਿਲੈਕਟਰ ਸਟੇਟ ਪੋਰਟ ਨਾਲ ਅਪਣੇ ਕੋਰ 'ਤੇ ਰਹਿੰਦਾ ਹੈ, `PowerOfTwo` ਅਤੇ `RoundRobin` ਕੋਂਸਟੈਂਟ-ਟਾਈਮ ਹਨ, `LeastLoaded` ਲੀਨੀਅਰ ਸਕੈਨ ਹੈ।
