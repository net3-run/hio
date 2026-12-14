# hio

ਪ੍ਰਤੀ-ਕੋਰ ਸਿੰਗਲ-ਥ੍ਰੈਡ ਐਸਿੰਕ੍ਰੋਨਸ ਰਨਟਾਈਮ ਦਾ ਫੇਸਾਡ। ਐਪਲੀਕੇਸ਼ਨ ਸਿਰਫ਼ ਇਸ ਇੱਕ crate 'ਤੇ ਨਿਰਭਰ ਕਰਦਾ ਹੈ; ਪਲੇਟਫਾਰਮ ਬੈਕਐਂਡ ਕੰਪਾਈਲ ਸਮੇਂ ਸਥਿਰ ਰੂਪ ਵਿੱਚ ਚੁਣਿਆ ਜਾਂਦਾ ਹੈ: Linux ਲਈ io_uring ਜਾਂ epoll, macOS ਲਈ kqueue, Windows ਲਈ IOCP, ਅਤੇ ਬੇਅਰ-ਮੈਟਲ ਲਈ ਬੋਰਡ ਵੱਲੋਂ ਦਿੱਤਾ ਗਿਆ completion ring。

ਪੈਕੇਜ ਨਾਮ ਅਤੇ ਲਾਇਬ੍ਰੇਰੀ ਨਾਮ ਦੋਵੇਂ `hio` ਹਨ। ਡਿਸਪੈਚ ਗਰੁੱਪ, ਚੈਨਲ ਕਾਈਂਡ ਟੈਗ ਅਤੇ kTLS ਕਨਵਰਜ਼ਨ ਵਰਗੇ ਵਾਇਰਿੰਗ ਸਿੰਬਲ `#[doc(hidden)]` ਵਜੋਂ ਚਿੰਨ੍ਹਿਤ ਹਨ; `DriverCfg`, `PollMode` ਆਦਿ ਬੈਕਐਂਡ ਕੰਟ੍ਰੈਕਟ ਹੁਣ `hio::r#trait` ਰਾਹੀਂ ਐਕਸਪੋਜ਼ ਕੀਤੇ ਜਾਂਦੇ ਹਨ, ਜਨਤਕ ਸਤ੍ਹਾ ਹੇਠ ਲਿਖੇ ਮੌਡਿਊਲਾਂ ਅਨੁਸਾਰ ਹੈ।

ਹਰ ਪਰਤ ਆਪਣੀਆਂ ਲੋੜੀਂਦੀਆਂ ਮੁਤਾਬਕ ਚਾਲੂ ਕਰੋ: ਨੈੱਟਵਰਕ (TCP/UDP/UDS), ਫਾਈਲ, DNS, TLS, HTTP ਕਲਾਇੰਟ, ਸਿਗਨਲ, ਟਾਈਮਰ, ਕ੍ਰਾਸ-ਕੋਰ ਸਕੇਜਿਊਲਿੰਗ ਅਤੇ ਚੈਨਲ। ਕੋਈ ਗਲੋਬਲ ਵਰਕ ਸਟੀਲਿੰਗ ਨਹੀਂ, ਅਤੇ ਕੋਈ ਕ੍ਰਾਸ-ਕੋਰ ਸ਼ੇਅਰਡ ਸਟੇਟ ਨਹੀਂ; ਹਰ ਕੋਰ ਆਪਣਾ ਆਪਣਾ ਡ੍ਰਾਈਵਰ, ਬੱਫਰ ਪੂਲ ਅਤੇ ਟਾਸਕ ਕਵਿਊ ਰੱਖਦਾ ਹੈ, ਕ੍ਰਾਸ-ਕੋਰ ਸਿਰਫ਼ ਖਬਰਾਂ ਅਤੇ ਵੇਕਅੱਪ ਰਾਹੀਂ ਸਹਿਯੋਗ ਕਰਦਾ ਹੈ।

## ਮੁੱਖ ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ

- ਇੱਕੋ ਅਧਾਰ: ਐਪਲੀਕੇਸ਼ਨ ਸਿਰਫ਼ `use hio::...` ਲਿਖਦੀ ਹੈ, ਬੈਕ-ਐਂਡ ਅਤੇ ਡੋਮੇਨ ਪੈਕੇਜ ਫੀਚਰ ਰਾਹੀਂ ਸਥਿਰ ਰੂਪ ਵਿੱਚ ਸੰਯੁਕਤ ਹੁੰਦੇ ਹਨ, ਪਲੈਟਫਾਰਮ ਚੋਣ ਹਰ ਕਾਲ ਤੱਕ ਨਹੀਂ ਪਹੁੰਚਦੀ।
- ਪ੍ਰਤੀ-ਕੋਰ ਵਿਅਕਤੀਗਤ: ਇੱਕ `Runtime` ਇੱਕ ਕੋਰ ਚਲਾਉਂਦਾ ਹੈ, ਟਾਸਕਾਂ ਨੂੰ `Send` ਦੀ ਲੋੜ ਨਹੀਂ, ਡ੍ਰਾਈਵਰ, ਬੱਫਰ ਪੂਲ ਅਤੇ ਕਵਿਊ ਕੋਈ ਵੀ ਥ੍ਰੇਡ ਦੇ ਪਾਰ ਨਹੀਂ ਜਾਂਦੇ।
- ਸਟੈਟਿਕ ਪਲੇਟਫਾਰਮ ਅਲਿਆਸ: `PlatPlatform`, `PlatDriver` ਅਤੇ `PlatTopo` ਕੰਪਾਈਲ ਸਮੇਂ ਟਾਰਗੇਟ ਸਿਸਟਮ ਨਾਲ ਬੰਨ੍ਹੇ ਜਾਂਦੇ ਹਨ; ਬਿਜ਼ਨਸ ਕੋਡ ਇਹਨਾਂ ਦੇ ਆਧਾਰ 'ਤੇ ਮੋਨੋਮੌਰਫਾਈਜ਼ ਹੁੰਦਾ ਹੈ; `PlatWake` ਉਹ ਵੇਕ ਹੈਂਡਲ ਹੈ ਜੋ `local_wake` ਵਾਪਸ ਕਰਦਾ ਹੈ।
- ਹਾਰਡਵੇਅਰ ਪ੍ਰੋਫਾਈਲ: `RuntimeBuilder` ਪ੍ਰੀਸੈੱਟ ਅਤੇ ਹਾਰਡਵੇਅਰ ਡਿਟੈਕਸ਼ਨ ਤੋਂ ਰਿੰਗ ਡੂੰਘਾਈ, ਵੇਟਿੰਗ ਮੋਡ ਅਤੇ ਬਲੌਕਿੰਗ ਪੂਲ ਦੀ ਉੱਪਰੀ ਸੀਮਾ ਨਿਰਧਾਰਤ ਕਰਦਾ ਹੈ, `Runtime::profile` ਅਸਲ ਵਿੱਚ ਲਾਗੂ ਹੋਏ ਮੁੱਲ ਰਿਪੋਰਟ ਕਰਦਾ ਹੈ।
- ਦੋ-ਮੋਡ ਐਂਟਰੀ: `Runtime::block_on` ਮੈਨੁਅਲ ਡਰਾਈਵ ਕਰਦੀ ਹੈ, `#[hio::main]` ਅਤੇ `#[hio::test]` ਕੰਪਾਈਲ-ਟਾਈਮ 'ਤੇ ਸਿੰਗਲ-ਕੋਰ ਜਾਂ ਸਮਮਿਤੀ ਬਹੁ-ਕੋਰ ਐਂਟਰੀ ਸੰਯੋਜਿਤ ਕਰਦੇ ਹਨ।
- ਔਰਥੋਗੋਨਲ ਫੀਚਰ: ਨੈੱਟਵਰਕ, ਫਾਈਲ, DNS, TLS, HTTP, ਸਿਗਨਲ, ਚੈਨਲ, ਕ੍ਰਾਸ-ਕੋਰ ਮੈਸ਼ — ਹਰ ਇੱਕ ਵੱਖਰੇ ਤੌਰ 'ਤੇ ਗੇਟ ਕੀਤੇ ਜਾਂਦੇ ਹਨ, ਅਗੇਟਿਡ ਨਹੀਂ ਹੋਈਆਂ ਪਰਤਾਂ ਡੀਪੈਂਡੈਂਸੀ ਚਾਰਟ ਵਿੱਚ ਨਹੀਂ ਆਉਂਦੀਆਂ।
- ਬੇਅਰ-ਮੈਟਲ ਫੇਸੇਡ: `target_os = "none"` 'ਤੇ `#![no_std]` + `alloc` ਨਾਲ ਕੰਪਾਈਲ ਹੁੰਦਾ ਹੈ, ਡੋਮੇਨ ਟਾਈਪਾਂ ਰੱਖੀਆਂ ਜਾਂਦੀਆਂ ਹਨ, ਹਸਟ-ਖਾਸ `Runtime` ਹਟਾ ਦਿੱਤਾ ਜਾਂਦਾ ਹੈ।

## ਵਰਤੋਂ ਅਤੇ ਇੰਟਰਫੇਸ

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // ਸਿੰਗਲ-ਕੋਰ ਰਨਟਾਈਮ ਬਣਾਓ, ਈਵੈਂਟ ਲੂਪ ਮੌਜੂਦਾ ਥ੍ਰੇਡ ਨਾਲ ਬੱਧੀ ਹੈ।
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // ਟਾਸਕਾਂ ਨੂੰ Send ਦੀ ਲੋੜ ਨਹੀਂ, Rc ਅਤੇ RefCell ਵਗਿਰੇਕੇ ਸਿੰਗਲ-ਥ੍ਰੇਡ ਸਟੇਟ ਕੈਪਚਰ ਕਰ ਸਕਦੇ ਹੋ।
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### ਸਿੰਗਲ-ਕੋਰ ਰਨਟਾਈਮ

`Runtime::new` ਡੀਫੌਲਟ ਕੌਂਫੀਗਰੇਸ਼ਨ ਨਾਲ ਬਣਾਉਂਦਾ ਹੈ; ਬੈਕਐਂਡ, ਪ੍ਰੋਫਾਈਲ ਜਾਂ CPU ਬਾਈਂਡਿੰਗ ਨਿਰਧਾਰਤ ਕਰਨੀ ਹੋਵੇ ਤਾਂ `RuntimeBuilder` ਵਰਤੋ।

- `RuntimeBuilder::new`: ਡੀਫੌਲਟ `Backend::Auto`, `ProfilePreset::Balanced`, ਕੋਈ CPU ਬਾਈਂਡਿੰਗ ਨਹੀਂ।
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` ਅਤੇ `Iocp`; ਜੇ ਮੌਜੂਦਾ ਪਲਾਟਫਾਰਮ 'ਤੇ ਅਧਿਕਰਿਤ ਲੂਪ ਨਿਰਧਾਰਤ ਕੀਤਾ ਗਿਆ ਹੈ ਤਾਂ `build` `Unsupported` ਵਾਪਸ ਕਰਦਾ ਹੈ।
- `preset` / `profile`: ਪ੍ਰੋਫਾਈਲ ਚੁਣੋ, ਜਾਂ ਨਿਰਧਾਰਤ ਹੋਈ `HardwareProfile` ਸਿੱਧੀ ਲਾਗੂ ਕਰੋ।
- `pin_cpu` / `pin_li` / `numa_local`: ਇੱਕ ਲੌਜਿਕਲ ਕੋਰ, ਕੋਰਾਂ ਦੀ ਇੱਕ ਸਮੂਹ, ਜਾਂ ਨੇੜਲੇ NUMA ਨੋਡ ਨਾਲ ਬੱਧੋ।
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: ਟਾਈਮ-ਵੀਲ ਟਿੱਕ ਅਤੇ ਰਿੰਗ ਜਿਓਮੈਟਰੀ।
- `build`: `Runtime` ਬਣਾਉਂਦਾ ਹੈ; ਕਿਰਨਲ ਵੱਲੋਂ ਮਨ੍ਹਾ ਕੀਤੀਆਂ ਪੋਲਿੰਗ ਜਾਂ ਰਜਿਸਟਰੇਸ਼ਨਾਂ ਫਾਲਬੈਕ ਹੁੰਦੀਆਂ ਹਨ, ਅਤੇ `profile` ਉਨ੍ਹਾਂ ਦੀ ਸ਼ੁਧ ਰਿਪੋਰਟ ਕਰਦਾ ਹੈ।

`Runtime` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ:

- `block_on`: ਮੌਜੂਦਾ ਥ੍ਰੇਡ 'ਤੇ ਇੱਕ future ਚਲਾਉਂਦਾ ਹੈ, ਅੰਦਰੂਨੀ ਦੌਰਾਨ ਐਕਟਿਵ ਡ੍ਰਾਈਵਰ ਕੰਟੈਕਸਟ ਥਾਪਤ ਕਰਦਾ ਹੈ।
- `spawn` / `spawn_in`: `!Send` ਟਾਸਕਾਂ ਨੂੰ ਇਸ ਕੋਰ ਦੇ ਡਿਸਪੈਚ ਗਰੁੱਪ ਵਿੱਚ ਕਤਾਰਬੱਧ ਕਰਦੇ ਹਨ ਅਤੇ ਇੱਕ ਉਡੀਕਯੋਗ `JoinHandle` ਵਾਪਸ ਕਰਦੇ ਹਨ; ਡਿਸਪੈਚ ਗਰੁੱਪ ਅਤੇ ਸ਼ੇਅਰ ਟਿਊਨਿੰਗ ਨੋਬ `hio::rt::tuning` ਤੋਂ ਲਏ ਜਾਂਦੇ ਹਨ।
- `spawn_blocking`: ਬਲੌਕਿੰਗ ਕਲੋਜ਼ ਨੂੰ ਮੌਜੂਦਾ ਕੋਰ ਦੇ ਲੇਜ਼ੀ-ਸਟਾਰਟ ਵਰਕ ਥ੍ਰੇਡ ਪੂਲ 'ਤੇ ਸੌਂਪਦਾ ਹੈ।
- `set_group_share` / `group_share`: ਸਕੇਜਿਊਲਿੰਗ ਗਰੁੱਪ ਦਾ ਨਿਰਪੱਖ ਹਿੱਸਾ ਐਡਜਸਟ ਕਰੋ।
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: ਮੌਜੂਦਾ ਕੋਰ ਦਾ ਡ੍ਰਾਈਵਰ, ਕੈਪੈਬਿਲਿਟੀਜ਼, ਪ੍ਰੋਫਾਈਲ ਅਤੇ ਵੇਕਅੱਪ ਹੈਂਡਲ ਪੜ੍ਹੋ।
- `current_driver` / `try_current_driver`: ਰਨਟਾਈਮ ਅੰਦਰ ਮੌਜੂਦਾ ਕੋਰ ਦਾ ਡ੍ਰਾਈਵਰ ਲੱਭੋ।

### ਸਿਗਨਲ ਅਤੇ Ctrl+C

`hio::signal` ਸਿਗਨਲ ਧਾਰਾਵਾਂ, ਇੱਕ-ਵਾਰ ਉਡੀਕ, ਰੀਲੋਡ ਅਤੇ ਕਲੋਜ਼ ਲੈਚ ਉਜਾਗਰ ਕਰਦਾ ਹੈ, ਅਤੇ ਮੌਜੂਦਾ ਰਨਟਾਈਮ ਨਾਲ ਅੰਤਰਨਿਹਿਤ ਤੌਰ 'ਤੇ ਜੁੜੇ Ctrl+C ਏਂਟਰੀ ਪੁਆਇੰਟ ਵੀ ਦਿੰਦਾ ਹੈ। `ShutdownFlag` Ctrl+C (`watch_ctrl_c_shutdown` ਵਿੱਚ Unix ਦਾ `SIGTERM` ਵੀ ਸ਼ਾਮਲ ਹੈ) ਨੂੰ ਕੋਰਾਂ ਵਿਚਕਾਰ ਸਾਂਝਾ ਕੀਤਾ ਜਾ ਸਕਣ ਵਾਲੇ ਲੈਚ ਵਿੱਚ ਰਿਕਾਰਡ ਕਰਦਾ ਹੈ; ਉਡੀਕ ਨਹੀਂ ਕਰ ਸਕਣ ਵਾਲੇ ਫਰੇਮ ਲੂਪਾਂ ਨੂੰ ਹਰ ਫਰੇਮ ਵਿਚਕਾਰ ਸਿਰਫ਼ `hit` ਪੋਲ ਕਰਨ ਦੀ ਲੋੜ ਪੈਂਦੀ ਹੈ।

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // ਰਨਟਾਈਮ ਤੋਂ ਬਾਹਰ ਕਾਲ ਕਰਨ 'ਤੇ ਗਲਤੀ ਵਾਪਸ ਮਿਲਦੀ ਹੈ; ਹੁਣ ਇਸਨੂੰ false ਵਿੱਚ ਨਹੀਂ ਸਮੇਟਿਆ ਜਾਂਦਾ।
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // ਟਰਮੀਨਲ ਬਹਾਲ ਕਰੋ, ਸੰਖੇਪ ਪ੍ਰਿੰਟ ਕਰੋ, ਫਿਰ ਬਾਹਰ ਨਿਕਲੋ।
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: ਲੈਚ ਬਣਾਉਣਾ, ਪੋਲ ਕਰਨਾ, ਸਿਗਨਲ ਦੀ ਕਿਸਮ ਪੜ੍ਹਨਾ ਅਤੇ ਹੱਥੀਂ ਸੈੱਟ ਜਾਂ ਰੀਸੈੱਟ ਕਰਨਾ।
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: ਮੌਜੂਦਾ ਰਨਟਾਈਮ 'ਤੇ ਕ੍ਰਮਵਾਰ Ctrl+C ਅਤੇ ਸ਼ਟਡਾਊਨ ਸਿਗਨਲ ਸੁਣੋ, ਡਿਲਿਵਰੀ ਨੂੰ ਮੌਜੂਦਾ ਲੈਚ ਵਿੱਚ ਰਿਕਾਰਡ ਕਰੋ ਅਤੇ ਬੈਕਐਂਡ `SignalWatch` ਵਾਪਸ ਕਰੋ; ਰਨਟਾਈਮ ਤੋਂ ਬਾਹਰ ਕਾਲ ਕਰਨ 'ਤੇ ਗਲਤੀ ਵਾਪਸ ਮਿਲਦੀ ਹੈ।
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: ਪਹਿਲੀ ਡਿਲਿਵਰੀ ਵੇਲੇ ਇੱਕ ਵਾਰ ਕਾਲਬੈਕ ਨਿਭਾਓ; ਟਾਸਕ ਫਿਰ ਵੀ ਮੌਜੂਦਾ ਰਨਟਾਈਮ ਨਾਲ ਸੰਬੰਧਿਤ ਰਹਿੰਦਾ ਹੈ।

`SignalWatch` ਨੂੰ ਡਿਸਕਾਰਡ ਕਰਨ 'ਤੇ ਸਿਰਫ਼ ਹੈਂਡਲ ਹਟਾਇਆ ਜਾਂਦਾ ਹੈ; ਸੁਣਨ ਵਾਲਾ ਟਾਸਕ ਰਨਟਾਈਮ ਨਾਲ ਜਾਰੀ ਰਹਿੰਦਾ ਹੈ। ਰੱਦ ਕਰਨ ਲਈ ਇਸਦਾ `abort` ਕਾਲ ਕਰੋ।

### ਫਿਕਸਡ ਬਫਰ

`hio::fs` ਬੈਕਐਂਡ ਵਿੱਚ ਪਹਿਲਾਂ ਹੀ ਲਾਗੂ ਕੀਤੇ ਰਜਿਸਟਰਡ-ਬਫਰ ਰੀਡ/ਰਾਈਟ ਨੂੰ ਐਕਸਪੋਜ਼ ਕਰਦਾ ਹੈ; ਕਾਲਰ ਨੂੰ `io_uring` ਟਾਈਪ ਦਾ ਨਾਮ ਦੇਣ ਦੀ ਲੋੜ ਨਹੀਂ：

- `fixed_buf`：ਕੀ ਮੌਜੂਦਾ ਡ੍ਰਾਈਵਰ ਫਿਕਸਡ ਰਜਿਸਟਰਡ ਬਫਰ ਵਰਤਦਾ ਹੈ; `epoll`, `kqueue` ਅਤੇ IOCP `false` ਵਾਪਸ ਕਰਦੇ ਹਨ, ਬੇਅਰ-ਮੈਟਲ ਇਹ ਫੇਸਾਡ ਸੈੱਟ ਪ੍ਰਦਾਨ ਨਹੀਂ ਕਰਦਾ।
- `register_buf_li` / `unregister_buf_li`：ਲਗਾਤਾਰ ਮੈਮੋਰੀ ਦੇ ਇੱਕ ਹਿੱਸੇ ਨੂੰ ਫਿਕਸਡ ਬਫਰ ਵਜੋਂ ਰਜਿਸਟਰ ਕਰਦੇ ਹਨ; ਰਜਿਸਟ੍ਰੇਸ਼ਨ ਦੌਰਾਨ ਇਸ ਮੈਮੋਰੀ ਨੂੰ ਫਰੀ ਜਾਂ ਦੁਬਾਰਾ ਅਲਾਟ ਨਹੀਂ ਕੀਤਾ ਜਾ ਸਕਦਾ।

ਰਜਿਸਟਰ ਕਰਨ ਤੋਂ ਬਾਅਦ, ਆਮ `read_at` / `write_at` ਆਪਣੇ ਆਪ `READ_FIXED` / `WRITE_FIXED` ਵਿੱਚ ਬਦਲ ਜਾਣਗੇ ਜਦੋਂ ਬਫਰ ਪੂਰੀ ਤਰ੍ਹਾਂ ਕਿਸੇ ਰਜਿਸਟਰਡ ਸਲਾਟ ਵਿੱਚ ਹੋਵੇ; ਸਲਾਟ ਤੋਂ ਬਾਹਰ ਰਹਿਣ ਵਾਲੇ ਬਫਰ ਆਮ ਪਾਥ ਰਾਹੀਂ ਜਾਰੀ ਰਹਿਣਗੇ。ਫਿਕਸਡ ਟ੍ਰਾਂਸਫਰ ਅਜੇ ਵੀ ਬਫਰ ਦੀ ਓਨਰਸ਼ਿਪ ਲੈ ਕੇ ਚੱਲਦੇ ਹਨ; ਜਦੋਂ future ਰੱਦ ਹੋ ਜਾਂਦਾ ਹੈ ਤਾਂ ਡ੍ਰਾਈਵਰ ਬਫਰ ਨੂੰ ਪੂਰਾ ਹੋਣ ਤੱਕ ਰੱਖਦਾ ਹੈ, ਇਸ ਲਈ ਵਾਧੂ ਬੇਅਰ-ਪੁਆਇੰਟਰ ਇੰਟਰਫ਼ੇਸ ਦੀ ਲੋੜ ਨਹੀਂ ਹੁੰਦੀ。ਰਜਿਸਟ੍ਰੇਸ਼ਨ ਫੇਲ੍ਹ ਹੋਣ ਦਾ ਆਮ ਕਾਰਨ ਕਰਨਲ ਦੀ locked-memory ਸੀਮਾ ਹੁੰਦਾ ਹੈ; ਇਸ ਸਮੇਂ `fixed_buf` ਅਜੇ ਵੀ `true` ਹੁੰਦਾ ਹੈ, ਅਤੇ ਕਾਲਰ ਨੂੰ `register_buf_li` ਦੇ ਵਾਪਸੀ ਮੁੱਲ ਦੇ ਆਧਾਰ 'ਤੇ ਤੈਅ ਕਰਨਾ ਚਾਹੀਦਾ ਹੈ ਕਿ ਰਜਿਸਟ੍ਰੇਸ਼ਨ ਜਾਰੀ ਰੱਖਣਾ ਹੈ ਜਾਂ ਨਹੀਂ。`unregister_buf_li` `unsafe` ਹੈ：ਅਨਰਜਿਸਟਰ ਕਰਨ ਤੋਂ ਪਹਿਲਾਂ ਸਾਰੇ ਫਿਕਸਡ ਟ੍ਰਾਂਸਫਰਾਂ ਦੇ ਪੂਰਾ ਹੋਣ ਦੀ ਉਡੀਕ ਕਰਨੀ ਲਾਜ਼ਮੀ ਹੈ।

### ਬਹੁ-ਕੋਰ ਅਤੇ ਮੈਕਰੋ ਇੰਟਰਫੇਸ

`run_each` ਹਰ ਕੋਰ ਲਈ ਬੱਧੀ `Runtime` ਬਣਾਉਂਦੀ ਹੈ, ਇੱਕੋ ਕਲੋਜ਼ 'ਤੇ ਸਮਮਿਤੀ ਚਾਲੂ ਕਰਦੀ ਹੈ, ਅੰਤ 'ਤੇ ਕੋਰ ਕ੍ਰਮ ਅਨੁਸਾਰ ਨਤੀਜੇ ਸੰਗ੍ਰਹਿ ਕਰਦੀ ਹੈ।

```rust
use hio_trait::Placement;

// 4 ਕੋਰਾਂ ਵਿੱਚੋਂ ਹਰੇਕ ਆਪਣਾ ਅੰਕ ਨੰਬਰ ਵਾਪਸ ਕਰਦਾ ਹੈ।
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` ਅਤੇ `#[hio::test]` [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) ਦੁਆਰਾ `macro` ਫੀਚਰ ਹੇਠ ਰੀ-ਇクスਪੋਰਟ ਕੀਤੇ ਜਾਂਦੇ ਹਨ। ਡਿਫਾਲਟ `mode = "master"` ਹੈ; `mode = "each"` ਹੋਣ 'ਤੇ ਹਰ ਕੋਰ ਆਪਣੀ ਇੱਕ ਕਾਪੀ ਚਲਾਉਂਦਾ ਹੈ ਅਤੇ ਕੋਰ 0 ਦਾ ਮੁੱਲ ਵਾਪਸ ਕਰਦਾ ਹੈ।

```rust
use std::io;

// ਕੰਪਾਈਲ-ਟਾਈਮ 'ਤੇ ਸਿੰਗਲ-ਕੋਰ ਇੰਟਰਫੇਸ ਸੰਭਾਲਿਆ ਜਾਂਦਾ ਹੈ।
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### HTTP ਸਰਵਰ

`srv` ਫੀਚਰ ਚਾਲੂ ਕਰਨ 'ਤੇ, `hio::srv` `hio_srv` ਨੂੰ ਮੌਜੂਦਾ ਪਲੇਟਫਾਰਮ ਡਰਾਈਵਰ ਨਾਲ ਸਥਿਰ ਤੌਰ 'ਤੇ ਬੰਨ੍ਹਦਾ ਹੈ ਅਤੇ ਮੌਜੂਦਾ ਰਨਟਾਈਮ ਨੂੰ ਅੰਤਰਨਿਹਿਤ ਤੌਰ 'ਤੇ ਲੈਣ ਵਾਲੇ `Server::bind` ਅਤੇ `with_ctrl_c` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // ਸੁਣਨ ਵਾਲਾ ਪਤਾ ਰਨਟਾਈਮ ਕੋਰ 'ਤੇ ਬੰਨ੍ਹਿਆ ਜਾਂਦਾ ਹੈ ਅਤੇ Ctrl+C ਲੈਚ ਵੀ ਇਸੇ ਨਾਲ ਇੰਸਟਾਲ ਹੋ ਜਾਂਦਾ ਹੈ।
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: ਮੌਜੂਦਾ ਰਨਟਾਈਮ ਕੋਰ, ਸਪਸ਼ਟ ਨੈੱਟਵਰਕ ਕੋਰ ਜਾਂ ਪਹਿਲਾਂ ਹੀ ਸੁਣ ਰਹੇ ਸਾਕੇਟ ਨੂੰ ਬੰਨ੍ਹੋ।
- `with_ctrl_c`: ਸਿਰਫ਼ `serve` ਵੱਲੋਂ ਇੱਕ ਵਾਰ ਚਾਲੂ ਕੀਤਾ ਜਾਣ ਵਾਲਾ Ctrl+C / `SIGTERM` ਨਿਗਰਾਨੀ ਇੰਸਟਾਲ ਕਰੋ; ਇਹ `ShutdownFlag::new()` ਪਾਸ ਕਰਨ ਦੇ ਬਰਾਬਰ ਹੈ।
- `as_inner` / `into_inner`: ਡਰਾਈਵਰ ਪੈਰਾਮੀਟਰ ਸਪਸ਼ਟ ਤੌਰ 'ਤੇ ਦਰਸਾਉਣ ਵਾਲਾ `hio_srv::Server` ਵਾਪਸ ਲਓ।
- `with_tls` ਅਤੇ `serve_h3` ਕ੍ਰਮਵਾਰ `srv-tls` ਅਤੇ `srv-h3` ਫੀਚਰਾਂ ਵੱਲੋਂ ਪੇਸ਼ ਕੀਤੇ ਜਾਂਦੇ ਹਨ।

### ਹਾਰਡਵੇਅਰ ਪ੍ਰੋਫਾਈਲ

`ProfilePreset` ਵਿੱਚ `Balanced`, `Latency`, `Throughput` ਅਤੇ `LowMemory` ਹੁੰਦੇ ਹਨ। `Runtime::profile` ਡ੍ਰਾਈਵਰ ਵੱਲੋਂ ਅਸਲ ਵਿੱਚ ਸਵੀਕਾਰ ਕੀਤੀ ਰਿੰਗ ਡੂੰਘਾਈ, `poll_mode`, `napi`, `page_byte` ਆਦਿ ਵਾਪਸ ਕਰਦਾ ਹੈ; ਕਿਰਨਲ ਵੱਲੋਂ ਮਨ੍ਹਾ ਕੀਤੇ ਬੇਨਮਿਆਰ ਫਾਲਬੈਕ ਮੁੱਲ ਵਜੋਂ ਪੇਸ਼ ਕੀਤੇ ਜਾਂਦੇ ਹਨ, ਬੇਨਮਿਆਰ ਨੂੰ ਅਸਲ ਨਹੀਂ ਲਿਖਿਆ ਜਾਂਦਾ।

### ਮੋਡਿਊਲ ਰੀ-ਐਕਸਪੋਰਟ

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` ਅਤੇ `hio::tty` ਆਪਣੀਆਂ ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ ਅਨੁਸਾਰ ਸੰਬੰਧਿਤ crate ਦੇ ਤਰੀਕੇ ਉਜਾਗਰ ਕਰਦੇ ਹਨ। `hio::rt` ਵਿੱਚ `Runtime`, `CoreCtx`, `run_each` ਅਤੇ ਸਥਿਰ ਪਲੇਟਫਾਰਮ ਐਲਿਆਸ (ਜਿਸ ਵਿੱਚ `PlatWake` ਸ਼ਾਮਲ ਹੈ) ਦਿੱਤੇ ਗਏ ਹਨ; ਇਸਦਾ `tuning` ਉਪ-ਮੋਡਿਊਲ ਸ਼ੈਡਿਊਲਿੰਗ ਸਮੂਹਾਂ, ਪ੍ਰੀਐਂਪਸ਼ਨ ਅਤੇ ਕੋਰ-ਸਟੇਟ ਟਿਊਨਿੰਗ ਉਜਾਗਰ ਕਰਦਾ ਹੈ। `hio::r#trait` ਵਿੱਚ `DriverCfg`, `PollMode` ਅਤੇ `SetupTier` ਵਰਗੇ ਬੈਕਐਂਡ ਕਾਂਟਰੈਕਟ ਦਿੱਤੇ ਗਏ ਹਨ। `hio::time` ਵਿੱਚ `sleep`, `timeout`, `interval`, `TimerSlot` ਅਤੇ ਵਾਲ-ਕਲਾਕ ਰੀਡ ਉਪਲਬਧ ਹਨ; `hio::slab` ਇੰਟਰੂਸਿਵ ਲਿੰਕਡ-ਲਿਸਟਾਂ, `WakerSlot`, `WeakHookList` ਅਤੇ ਡਿਲੇ ਕੀਤੀ ਕਤਾਰ ਨੂੰ ਮੁੜ-ਐਕਸਪੋਰਟ ਕਰਦਾ ਹੈ; `hio::buf` ਵਿੱਚ `ManagedBuf` ਅਤੇ ਪੂਲ-ਆਧਾਰਿਤ ਕਾਪੀ ਪ੍ਰਿਮਿਟਿਵਾਂ ਨੂੰ ਮੁੜ-ਐਕਸਪੋਰਟ ਕੀਤਾ ਗਿਆ ਹੈ; `hio::sync` ਵਿੱਚ `watch` ਬ੍ਰਾਡਕਾਸਟ ਚੈਨਲ ਸ਼ਾਮਲ ਹੈ; `hio::topo` ਟੋਪੋਲੋਜੀ ਖੋਜ, ਉਪਲਬਧ ਕੋਰਾਂ ਦੀ ਸੂਚੀ ਅਤੇ ਕੋਰ-ਬਾਊਂਡਿੰਗ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ। `hio::tcp` ਵਿੱਚ ਇਸ ਤੋਂ ਇਲਾਵਾ `listen`, `listen_reused`, `connect` ਅਤੇ `connect_host` ਉਪਲਬਧ ਹਨ; `hio::idle` ਵਿੱਚ `idle` ਵਿਸ਼ੇਸ਼ਤਾ ਅਧੀਨ `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` ਅਤੇ `idle_set_on` ਦਿੱਤੇ ਗਏ ਹਨ; `hio::dns` ਵਿੱਚ `tcp` ਵਿਸ਼ੇਸ਼ਤਾ ਅਧੀਨ `connect_happy` ਅਤੇ `connect_happy_with` ਮੁੜ-ਐਕਸਪੋਰਟ ਕੀਤੇ ਗਏ ਹਨ; `hio::tls` ਵਿੱਚ `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` ਅਤੇ `ktls_compiled` ਮੁੜ-ਐਕਸਪੋਰਟ ਕੀਤੇ ਗਏ ਹਨ; `hio::cert` ਵਿੱਚ `cert` ਵਿਸ਼ੇਸ਼ਤਾ ਅਧੀਨ `hio_cert` ਅਤੇ `hio_cert_trait` ਨੂੰ ਇਕੱਠੇ ਮੁੜ-ਐਕਸਪੋਰਟ ਕੀਤਾ ਗਿਆ ਹੈ; `hio::signal` ਵਿੱਚ ਇਸ ਤੋਂ ਇਲਾਵਾ `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` ਅਤੇ `watch_ctrl_c*` ਉਪਲਬਧ ਹਨ। ਥ੍ਰੈੱਡ-ਕਾਨਟੈਕਸਟ ਐਕਸੈਸਰ ਅਤੇ ਵੇਕ-ਅਪ ਹੁੱਕ ਸਭ ਨੂੰ crate ਦੇ ਰੂਟ ਤੋਂ ਹੀ ਲਿਆ ਜਾਂਦਾ ਹੈ: `current_driver`, `current_net_core`, `current_resolver` (ਅਤੇ ਇਸਦੇ `try_` ਰੂਪ) ਅਤੇ `register_wake_hook` / `unregister_wake_hook`।

## ਫੀਚਰ ਗੇਟਿੰਗ

| ਫੀਚਰ       | ਸਾਥ ਵਿੱਚ ਚਾਲੂ                        | ਨਵੀਂ ਸਮਰੱਥਾ                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| ਡਿਫਾਲਟ       | `macro`, `epoll`, `uring`       | `Runtime`, ਪਲੇਟਫਾਰਮ ਐਲਿਆਸ, ਮੈਕ੍ਰੋ ਇੰਟਰਫੇਸ ਅਤੇ ਡਿਫਾਲਟ ਇਵੈਂਟ ਲੂਪ            |
| `macro`    | ਕੋਈ ਨਹੀਂ                    | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | ਕੋਈ ਨਹੀਂ                    | `hio::sync` ਸਿੰਗਲ-ਕੋਰ ਸਿੰਕ੍ਰੋਨਸ ਪ੍ਰਿਮਿਟਿਵ          |
| `mesh`     | ਕੋਈ ਨਹੀਂ                    | `hio::mesh` ਕ੍ਰਾਸ-ਕੋਰ ਸਕੈਡੂਲਿੰਗ                    |
| `chan`     | `hio_chan/rt`                   | `hio::chan` ਬਲਾਕਿੰਗ ਅਤੇ ਅਸਿੰਕ੍ਰੋਨਸ ਚੈਨਲ          |
| `net`      | ਬੈਕ-ਐਂਡ `net`                | `hio::net` ਸਾਕੀਟ ਫਾਊਂਡੇਸ਼ਨ                         |
| `tcp`      | `net`                           | `hio::tcp` TCP ਸਟ੍ਰੀਮ ਅਤੇ ਲਿਸਟਨਿੰਗ               |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` ਉੱਚ-ਘਣਤਾ ਵਾਲਾ ਆਈਡਲ TCP ਬੈਚ ਸੁਣਨਾ (ਸਧਾਰਨ ਹੌਟ-ਪਾਥ ਉੱਤੇ ਕੋਈ ਓਵਰਹੈੱਡ ਨਹੀਂ) |
| `udp`      | `net`                           | `hio::udp` ਡੈਟਾਗ੍ਰਾਮ ਅਤੇ ਬੈਚ ਭੇਜਣ/ਪਾਣ         |
| `uds`      | `net`                           | `hio::uds` Unix ਡੋਮੇਨ ਸਾਕੀਟ                       |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` ਪਾਰਸ਼ਰ                                  |
| `fs`       | ਬੈਕ-ਐਂਡ `fs`                  | `hio::fs` ਅਸਿੰਕ੍ਰੋਨਸ ਫਾਇਲ                          |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` ਯੂਜ਼ਰ-ਸਪੇਸ TLS ਸਟ੍ਰੀਮ                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | `hio::cert` ਦਾ ਸਿੰਗਲ-ਕੋਰ ਡਾਇਨਾਮਿਕ ਸਰਟੀਫਿਕੇਟ ਕੈਸ਼ ਅਤੇ ਲੋਡਿੰਗ ਕਾਂਟਰੈਕਟ               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | ਹੈਂਡਸ਼ੇਕ ਤੋਂ ਬਾਅਦ ਵਿਕਲਪਿਕ ਕਰਨਲ TLS ਅਨਲੋਡ                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP ਕਲਾਇੰਟ                              |
| `req-json` | `req`                           | JSON ਬੇਨਮਿਆਰ ਬਾਡੀ                                          |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` HTTP ਸਰਵਰ                              |
| `srv-mw`   | `srv`                          | `hio::srv` ਯੂਨੀਵਰਸਲ HTTP ਮਿਡਲਵੇਅਰ                          |
| `srv-tls`  | `srv`、`tls`                   | ਸਰਵਰ-ਸਾਈਡ TLS ਹੈਂਡਸ਼ੇਕ                                      |
| `srv-h2`   | `srv`                           | HTTP/2 ਸਰਵਰ                                        |
| `srv-h3`   | `srv-tls`、`udp`                | HTTP/3 ਸਰਵਰ                                        |
| `srv-cert` | `srv-tls`, `cert`              | SNI ਅਨੁਸਾਰ ਡਾਇਨਾਮਿਕ ਤੌਰ 'ਤੇ ਸਰਟੀਫਿਕੇਟ ਰੈਜ਼ੋਲਵ ਕਰਨ ਵਾਲਾ TLS ਸਰਵਰ                      |
| `signal`   | `hio_signal`、ਬੈਕ-ਐਂਡ `signal`     | `hio::signal` ਸਿਗਨਲ ਸਟ੍ਰੀਮ                                 |
| `shm`      | `hio_queue`                     | `hio::shm` ਸਾਂਝੀ ਮੈਮੋਰੀ                                  |
| `watch`    | ਬੈਕ-ਐਂਡ `watch`              | `hio::watch` ਡਾਇਰੈਕਟਰੀ ਅਤੇ ਮਾਉਂਟ ਮੋਨਿਟਰਿੰਗ     |
| `proc`     | ਬੈਕ-ਐਂਡ `proc`                | `hio::proc` ਸਬ-ਪ੍ਰੋਸੈਸ                               |
| `tty`      | ਬੈਕ-ਐਂਡ `tty`                 | `hio::tty` ਟਰਮੀਨਲ ਜਾਣਕਾਰੀ                          |
| `ext`      | `hio_fs`                       | `hio_fs::ext` ਫਾਈਲ ਸਿਸਟਮ ਵਿਸਤਾਰ ਲਈ ਸੁਵਿਧਾਜਨਕ ਫੰਕਸ਼ਨ                    |
| `bare`     | `hio_bare`                      | ਬੇਅਰ-ਮੈਟਲ ਬੈਕ-ਐਂਡ                                   |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | `srv-h2`/`srv-h3`/`srv-cert` ਸਮੇਤ, `mock` ਅਤੇ `bare` ਬਿਨਾਂ |

`target_os = "none"` ਉੱਤੇ `bare`、`net`、`fs`、`watch`、`proc`、`tty` ਅਤੇ `shm` ਸਲਾਈਸਾਂ ਦਾ ਕੰਪਾਈਲ ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ; ਹੋਸਟ-ਵਿਸ਼ੇਸ਼ `Runtime` ਅਤੇ `sync`、`chan`、`dns`、`mesh`、`signal`、`tls`、`mock` ਆਦਿ ਹੋਸਟ-ਪੱਧਰ ਉੱਤੇ ਉਪਲਬਧ ਨਹੀਂ ਹਨ, ਚਾਲੂ ਕਰਨ ਤੋਂ ਬਾਅਦ ਕੰਪਾਈਲ ਨਹੀਂ ਹੋ ਸਕਦੇ (`unresolved import` ਜਾਂ `std` ਦੀ ਘਾਟ).
