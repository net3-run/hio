# hio_posix

hio runtime ၏ POSIX ယေဘုယျ အခြေခံ၊ Linux နှင့် macOS backend များအတွက် မျှဝေထားသော သာမန် Unix ကျွမ်းစွမ်းများ (system call retry, socket address နှင့် options, Unix domain socket, file system call နှင့် signal mapping) ကို စုစည်းထားသည်။ Linux သီးသန့် topology detection, signal engine, batch directory scanning, process spawning နှင့် file watching တွင်း [hio_linux_sys](https://docs.rs/hio_linux_sys) ၏ တာဝန်ဖြစ်ပြီး၊ shared memory mapping နှင့် child process environment encoding ၏ portable အပိုင်းများကို ဤနေရာတွင် ထားရှိသည်။ blocking file pool နှင့် general file contract များကို [hio_fsblock](https://docs.rs/hio_fsblock) ၏ တာဝန်ဖြစ်သည်။

backend နှစ်ခု၏ readiness loop သည် ကွဲပြားသော်လည်း အောက်ခြေ system call များကား သိပ်မကွဲချွေ။ ဤ code များကို နေရာတစ်ခုတည်းတွင် ထားရှိခြင်းဖြင့် backend တစ်ခုတစ်လျှောက်သည် မိမိ၏ completion mechanism ကိုသာ ဖြန့်ဝေပြီး၊ kernel adaptation ကွဲချွေကို `cfg` branch ၌ ပေါင်းစည်းဖော်ပြသည်။

## ဗဟို အထူးရည်ရွယ်ချက်များ

- Socket address တစ်ကြိမ် encode - `SockAddrBuf` သည် Linux ၏ fixed-length address နှင့် Darwin ၏ `sin_len` prefix ၏ နှစ်မျိုးလုံးကို ပံ့ပိုးပြီး၊ bind, connect, accept နှင့် name query များအတွက် မျှဝေအသုံးပြုသည်။
- Unix domain socket မျက်နှာဖွင့် ၃ ခုကို ဖျက်ပစ်ခြင်း - `SockAddrUn`၊ `bind_fd`၊ `reclaim_stale` သည် file path, Linux abstract namespace နှင့် residual socket detection ကို ပေါင်းစည်းဖြေရှင်းသည်။
- Signal mapping ပေါင်းစည်းခြင်း - POSIX signal number နှင့် `SignalKind` ကို ပြောင်းလဲခြင်းကို တစ်ခုတည်းသာ maintain လုပ်သည်။ Linux ၏ `sigaction` handler, wakeup descriptor slot နှင့် process-level registry ကို hio_linux_sys ၏ တာဝန်ဖြစ်ပြီး; macOS `kqueue` သည် မိမိ၏ installation နှင့် passing mechanism ကို ထိန်းသိမ်းသည်။
- Portable shared memory - `PosixShm` သည် `MAP_SHARED` mapping, backing object length validation, descriptor adoption နှင့် release ကို ပေါင်းစည်းဖြေရှင်းပြီး၊ creation method များကား backend တစ်ခုတစ်လျှောက်၏ တာဝန်ဖြစ်သည်။
- Child process အခြေခံ - `encode_env_pair` / `build_envp` သည် fork များ သို့မဟုတ် `posix_spawn` မှာ အသုံးပြုမှီ environment encoding ကို ပြီးမြတ်စေပြီး၊ `proc_kill` သည် standard signal delivery ကို ပေါင်းစည်းဖြေရှင်းသည်။
- Weak hook registry - `AuxList` သည် [hio_slab](https://docs.rs/hio_slab) ၏ `WeakHookList` ဖြင့် drain hooks ကို သိမ်းဆည်းထားပြီး၊ အပတ်တိုင်းတွင် အသက်ရှင်နေသော hooks များကို `Rc` သို့ upgrade လုပ်ပြီး caller ၌ ဖြန့်ဝေသည်။ callbacks သည် borrow ပြီးလွန်နောက်တွင် လည်ပတ်ပြီး၊ re-entrant loop ဖြစ်နိုင်ကာ သေဆုံးသော hooks များသည် drain အကြိမ်တစ်ခုတည်းတွင် ဖွတ်ထုတ်ခံရသည်။

## Feature gate များ

| Feature name | Triggered | New capabilities |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Default empty feature | None | `retry_eintr`、`AuxDrain`、`AuxList`、`check_raw_fd`、`set_cloexec` |
| `net` | None | `SockAddrBuf`、`sock_name`、integer socket options, non-blocking configuration, listen helpers နှင့် explicit `sock_fionread` |
| `tcp` | `net` | `iov_dst` နှင့် `class_for_hint` |
| `udp` | `net` | Datagram traffic class receive options |
| `uds` | `net` | `SockAddrUn`、`open_unix`、`bind_fd`、`reclaim_stale` |
| `fs` | None | POSIX open/sync/preallocate/advice/range lock/link helpers |
| `signal` | None | `POSIX_SUPPORTED`、`kind_to_sig`、`sig_to_kind` |
| `shm` | None | `PosixShm`、`check_shm_len`、`map_shared_fd`、`shm_from_raw_fd` |
| `proc` | None | `encode_env_pair`、`build_envp`、`proc_kill` |

Non-Unix target များတွင် module မည်သည့်အရာမျှ compile မည်မဟုတ်သော်လည်း crate သည် မှန်ကန်စွာ ဖြစ်ဆောင်နိုင်ပြီး၊ full workspace slice check ၏ အတွက် အဆင်ပြေသည်။

## File layout

- `src/lib.rs` - module organization နှင့် feature gate များ။
- `src/err.rs` - error capture, signal interrupt retry နှင့် invalid parameter construction။
- `src/aux.rs` - auxiliary completion hook registry `AuxList` (အောက်ခြေမှာ `hio_slab::WeakHookList`) နှင့် wakeup list reclamation။
- `src/guard.rs` - raw descriptor helpers `check_raw_fd` နှင့် `set_cloexec`။
- `src/net.rs` - socket address, name query, integer options နှင့် send/receive size classification။
- `src/uds.rs` - Unix domain socket address, open, bind နှင့် residual file reclamation။
- `src/fs.rs` - POSIX file နှင့် directory system call helpers။
- `src/signal.rs` - POSIX signal number နှင့် signal kind mapping, backend များနှင့် hio_linux_sys အတွက် မျှဝေအသုံးပြုရန်။
- `src/shm.rs` - `MAP_SHARED` mapping နှင့် shared memory descriptor adoption။
- `src/proc.rs` - child process environment encoding နှင့် signal delivery။

## Usage နှင့် Interface

အောက်ပါ example များအတွက် `net` feature ကို ဖွင့်ထားရမည် -

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // IPv4 နှင့် IPv6 address များကို တစ်ကြိမ်တည်း encode၊ bind, connect, accept တွင် တစ်ခုတည်းသော buffer ကို မျှဝေအသုံးပြုသည်။
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // System call သည် signal ဖြင့် ဖျက်ပစ်ခံရပါက retry၊ အခြား errors များကို မူရင်းအတိုင်း ပြန်လည်ပေးသည်။
  assert_eq!(retry_eintr(|| 0)?, 0);

  // ပိတ်ပြီးသော descriptor များကို ကင်းမဲ့ကြားခံပြီး -1 ကို kernel သို့ ပေးလွှတ်ရန် ကာကွယ်သည်။
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Socket Address

`SockAddrBuf` သည် Linux ၏ fixed-length address နှင့် Darwin ၏ `sin_len` prefix ကို နှစ်ခုလုံး ဆောင်ရွက်နိုင်ပြီး၊ `from_addr`၊ `as_ptr`၊ `addr_len` နှင့် `to_addr` သည် bind, connect, accept နှင့် name query များကို ကြိုင်ငယ်သည်။

### System Call Retry

`retry_eintr` သည် `EINTR` ပြန်လည်ပေးသောအခါ closure ကို ထပ်မံဆောင်ရွက်ပြီး၊ `retry_eintr_size` သည် `isize` ပြန်လည်ပေးသော system call များကို ဖြေရှင်းသည်။ အခြား errors များကို `IoError` အဖြစ် ပြီးစီးလွန်းစွာ ပြန်လည်ပေးပြီး၊ `interrupted` နှင့် `would_block` သည် retry နှင့် readiness ကို ကွဲခွဲသတ်မှတ်ရန် အသုံးပြုသည်။

### Descriptor Helpers

`check_raw_fd` သည် kernel သို့ ပေးလွှတ်အမီ ပိတ်ပြီးသော descriptor များကို ကင်းမဲ့ကြားခံပြီး၊ `set_cloexec` သည် descriptor ကို close-on-release အဖြစ် label ထားသည်။

### Weak Hook Registry

`AuxList` သည် `Weak<dyn AuxDrain>` ဖြင့် drain hooks ကို သိမ်းဆည်းပြီး၊ `register` သည် ထည့်သွင်းသည်၊ `reclaim_idle` သည် capacity အရ သေဆုံးသော items များကို ဖွတ်ထုတ်သည်၊ `has_idle_capacity` သည် event loop ၏ drain လိုအပ်မှုကို ခန့်မှန်းရန် အသုံးပြုသည်။
