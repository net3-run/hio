# hio_fsblock

hio readiness backend များအတွက် shared ဖြစ်သော blocking file engine၊ Linux `epoll` နှင့် macOS `kqueue` မှ reuse လုပ်သည်: lazy-start single worker thread disk pool, cross-thread cancellation-safe file handles, နှင့် `FsDriver`၊ `FsExtDriver` ၏ common implementation။

Readiness loop မှ ordinary file များကို direct drive လုပ်၍မရသောကြောင့်၊ blocking ဖြစ်နိုင်သော call များအားလုံးကို disk pool worker thread သို့ forward လုပ်သည်။ Engine ကို one location တွင် centralize လုပ်ပြီးနောက်၊ backend နှစ်ခုသည် event loop နှင့် readiness table များကိုသာ retain လုပ်ပြီး၊ filesystem code ကို duplicate မ再做မလုပ်တော့ပါ။

## Core Features

- Lazy-start disk pool: `FsPool` သည် first file operation အခါမှတဆင့် single worker thread ကို create လုပ်သည်၊ pure network loop မှာ disk thread နှင့် ring memory မကို占用မလုပ်ရပါ; `start_with_hook` သည် worker thread start အခါ class ကို execute လုပ်ခြင်း သို့မဟုတ် core binding ကို request လုပ်နိုင်သည်။
- Drain hook: `FsPool` သည် `hio_posix::aux::AuxDrain` နှင့် `hio_trait::AuxDrain` နှစ်မျိုးလုံးကို implement လုပ်ပြီး၊ readiness loop သည် ဘယ် contract ဖြစ်ဖြစ် sleep မတိုင်မီ completed items များကို drain လုပ်နိုင်သည်။
- Single cache-line ring slot: Core နှင့် worker thread များသည် 128 B aligned SPSC ring နှစ်ခုဖြင့် task များကို handoff လုပ်ပြီး၊ `FsOp`၊ `SubJob` နှင့် `DoneJob` တို့သည် single cache line အတွင်းတွင် limit ပြုလုပ်ထားသည်။
- Cancellation-safe handles: `BlockFile` သည် `Rc<OwnedFd>` ဖြင့် descriptor ကို share လုပ်ပြီး၊ future တွင် dropped ဖြစ်သွားသည့်အခါ in-flight operations များသည်လည်း descriptor ကို pin ထားနိုင်ပြီး၊ last owner သာမှ actually close လုပ်မည်။
- Buffers remain on their owning core: Decomposed buffers များသည် [hio_slab](https://docs.rs/hio_slab) ဖြင့် guard ကို completion သို့မဟုတ် cancellation အခါတွင် reconstruct လုပ်ပြီး release လုပ်သည်; abandoned payloads များသည် slot အနီးတွင် park လုပ်ထားပြီး၊ always create လုပ်သော core တွင် deallocate လုပ်မည်။
- Unified file contract: `FsBlockHost` သည် backend loop နှင့် disk pool ကို abstract လုပ်ပြီး၊ `op` module သည် generic ဖြင့် open/read/write/sync/alloc/advise/stat, directory operations, hash read/write, byte range locks နှင့် link operations များကို implement လုပ်သည်။
- Append write semantics: Append handle များ၏ hash write များသည် `writev` ကို use လုပ်ပြီး၊ `O_APPEND` သည် XNU တွင် `pwritev` မှာ discarded ဖြစ်သွားခြင်းမရှိ၊ offset parameter များသည်လည်း existing content ကို overwrite မလုပ်ပါ။
- Platform differences are contained: `sync`၊ `alloc`၊ `advise`၊ `O_DIRECT`/`F_NOCACHE` စသည့် Linux နှင့် Darwin differences များကို `hio_posix` ၏ `cfg` branches များတွင် retain လုပ်ထားပြီး၊ this package သည် scheduling နှင့် handle lifecycle များကိုသာ manage လုပ်သည်။

## Feature Gating

| Feature name | Co-enabled | New capability |
| ---------- | -------- | -------------------------------------------------------------- |
| Default empty feature | None | `FsPool`၊ `FsOp`၊ `FsFuture`၊ `FsOutcome`၊ `BlockFile`၊ `FsBlockHost` |

Non-Unix targets မှာ ဘယ် module မဆို compile မလုပ်ရပါ၊ crate သည်လည်း normally build လုပ်နိုင်ပြီး၊ entire workspace slicing check များအတွက် convenient ဖြစ်သည်။

## File Layout

- `src/lib.rs`: Module organization နှင့် platform gating။
- `src/pool.rs`: Lazy-start disk pool, SPSC ring နှစ်ခု, commit, cancellation, reclaim နှင့် worker thread။
- `src/file.rs`: Cross-cancellation shared descriptor `BlockFile` handles။
- `src/op.rs`: `FsBlockHost`၊ generic `FsDriver`/`FsExtDriver` operation implementations, နှင့် backend forwarding အတွက် `fs_driver_impl!` / `fs_ext_driver_impl!` macros။

## Usage and Interface

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimal wakeup handle: disk pool operation completed ပြီးနောက် own event loop ကို wake လုပ်ရန် use လုပ်သည်။
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Construction အခါ worker thread ကို start လုပ်ပြီး; subsequent file operations များအားလုံးကို SPSC ring နှစ်ခုသို့ submit လုပ်သည်။
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Disk Pool

`FsPool::start` သည် single worker thread ကို start လုပ်ပြီး၊ `start_with_hook` သည် worker thread start အခါ class ကို execute လုပ်ခြင်း သို့မဟုတ် core binding ကို request လုပ်နိုင်သည်; `submit` နှင့် `submit_batch` များသည် `FsFuture` ကို return လုပ်ပြီး၊ future ကို drop လုပ်လျှင် cancel ဖြစ်မည်။ `in_flight_cnt`၊ `live_slot_cnt`၊ `skipped_cancel_cnt` နှင့် `worker_qos` များသည် running state များကို expose လုပ်ပြီး၊ `reclaim_idle` သည် idle slots များကို reclaim လုပ်သည်။

### File Handles

`BlockFile::from_owned_fd` သည် descriptor ကို wrap လုပ်ပြီး၊ `cloned_fd` မှ in-flight operations များအတွက် `Rc<OwnedFd>` ခြောက်ပါချင်းစီကို hold လုပ်သည်၊ `detach_fd` သည် close မတိုင်မီ descriptor ကို detach လုပ်သည်; `belongs_to` သည် handle သည် current driver အတွက် belong ဖြစ်မဖြစ်ကို check လုပ်သည်။

### Driver Operations

`FsBlockHost` သည် backend loop နှင့် disk pool ကို abstract လုပ်ပြီး; `hio_fsblock::op` ၏ `file_open`၊ `file_read_at`၊ `file_write_at`၊ `file_sync`၊ `file_stat`၊ `fs_read_dir` စသည့် generic functions များသည် requests များကို pool သို့ submit လုပ်ပြီး၊ complete `FsDriver`/`FsExtDriver` implementations များကို return လုပ်သည်။
