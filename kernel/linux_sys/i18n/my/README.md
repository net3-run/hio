# hio_linux_sys

hio runtime ၏ Linux အထူးစနစ်ပင်မိုင်းအခြေခံ၊ `io_uring` completion-type backend နှင့် `epoll` readiness-type backend နှစ်ခု ချင်း အသုံးပြုကြသော - topology detection၊ monotonic clock၊ kernel TLS၊ directory bulk scan၊ process spawning၊ anonymous shared memory၊ signal engine၊ နှင့် `inotify` နှင့် `pidfd` အခြေပြု file နှင့် process monitoring။

Linux backend နှစ်ခု၏ completion mechanism မတူညီသော်လည်း အောက်ခြေ system call များ သိပ်တူညီသည်။ ပင်မိုင်းများကို တစ်နေရာတည်းသို့ စုစည်းပြီး backend သည် event loop နှင့် contract binding သာ ထားရှိကာ kernel difference များကို `cfg` နှင့် feature gate ဖြင့် ဖော်ပြသည်။

## အဓိက ဂုဏ်သတ္တိများ

- Topology ကို တစ်ကြိမ်တည်း အဖတ်သုံး - `probe_cpu_li` သည် kernel က ပေးစွဲသော affinity mask နှင့် sysfs properties များ သာ ရှာဖွေပြီး container cpuset နှင့် `taskset` ကိန်းသေသတ်မှတ်မှုများ သဘာဝအတိုင်း အသက်ဝင်သည်။ Big/little cores၊ NUMA nodes နှင့် SMT same-core groups များကို တစ်ပတ်တည်း လွှဲချပြီး `LinuxTopo` နှင့် `LinuxClock` သည် `Topology` နှင့် `Clock` ကို တိုက်ရိုက် implement လုပ်သည်။
- Core pinning နှင့် clock ကို မှားခြား - `pin_current` သည် affinity mask နှင့် memory policy ကို သတ်မှတ်ပြီး၊ `confine_current` သည် thread ကို CPU အုပ်စုတစ်ခုတွင် ကန့်သတ်ပြီး scheduling flexibility ကို မြှင့်တင်ပေးသည်၊ `pin_verify` သည် current thread က target CPU တစ်ခုတည်းတွင် ပေါင်းစပ်ထားသလား ဆိုသည်ကို ပြန်စစ်ဆေးပြီး၊ `mono_now_ns` သည် `CLOCK_MONOTONIC` မှ nanoseconds ကို ရှာဖွေသည်။
- Kernel TLS ကို kernel ABI အတိုင်း mapping - `TlsCryptoInfo` နှင့် record key struct သုံးမျိုးကို `linux/tls.h` အတိုင်း byte-by-byte layout ဖြင့် တည်ဆောက်ပြီး size၊ alignment နှင့် offset များကို compile-time assertion ဖြင့် စစ်ဆေးသည်။ Key bytes များကို destructor တွင် volatile write ဖြင့် သုတ်သိမ်းသည်။ `probe_kernel_tls` သည် process အတွင်း probe result ကို တစ်ကြိမ်တည်း cache လုပ်သည်။ Key installation အောင်မြင်ပါက `TLS_TX_ZEROCOPY_RO` (5.19+) နှင့် `TLS_RX_EXPECT_NO_PAD` (6.0+) ကို အတတ်နိုင်ဆုံး enable လုပ်ပြီး၊ ကျောင်း kernel တွင် မပေးချေခြင်းသည် installation ပေါ် မသက်သက်ရောက်စေပါ။
- Process-level signal engine - `sigaction` handler သည် lock-free generation counter ကို တိုးပြီး registered wakeup descriptor သို့ ကိုက်ပေးသည်။ `LinuxSignalState` သည် generation အလိုက် delivery ကို pending bit သို့ latch လုပ်ပြီး၊ `0 -> 1` installation နှင့် `1 -> 0` restoration သည် process handling တစ်ခုတည်းကို အမျှဝေသည်။
- Single-pass directory scan - `read_dir_bulk` သည် directory descriptor တစ်ခုပေါ်တွင် `getdents64` ကို loop လုပ်ပြီး entry တစ်ခုချင်းစီကို identical descriptor ပေါ်ရှိ `statx` ဖြင့် metadata ကို ပြည့်စုံစေသည်။ ကျောင်း kernel တွင် `fstatat` သို့ နောက်ကျရောက်သည်။ `volume_info` သည် `statfs` နှင့် `FS_IOC_GETFLAGS` ဖြင့် space နှင့် case-folding ကို ဆုံးဖြတ်သည်။
- Race-free process spawning - path search၊ environment merge၊ argument encoding၊ inherited descriptor validation နှင့် standard stream wiring များ `fork` မတိုင်မီတွင် ပြီးမြောက်သည်။ Child process သည် asynchronous-signal-safe system calls များသာ ဖြတ်သန်းပြီး၊ `execve` မအောင်မြင်ပါက close-on-exec error pipe မှတစ်ဆင့် ပြန်လည်ပေးပို့ကာ child process ကို reap လုပ်သည်။
- Sealed anonymous shared memory - `shm_create` သည် `memfd_create` ဖြင့် allocate လုပ်ပြီး `F_SEAL_SHRINK` ဖြင့် seal လုပ်ကာ `/dev/shm` naming conflict နှင့် crash residue များကို ကာကွယ်သည်။ `shm_from_raw` သည် ownership ကို လက်ခံမယ့် မတိုင်မီ descriptor validity ကို probe လုပ်သည်။
- Single-descriptor watch - `LinuxDirWatch` သည် non-blocking `inotify` descriptor တစ်ခုနှင့် kernel watch ID တစ်ခုတည်းကို သက်ဆိုင်သည်။ Event names များကို raw bytes ဖြင့် parse လုပ်သည်။ `open_pidfd` နှင့် `reap_pidfd` သည် `pidfd` ဖြင့် child process exit ကို wait လုပ်ပြီး၊ ကျောင်း kernel တွင် `waitpid` သို့ နောက်ကျရောက်သည်။

## Feature Gates

| Feature Name | Linked Enable | New Capabilities |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Default empty feature | None | `LinuxSysError`၊ `topo` module (topology, core pinning, monotonic clock) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`၊ `volume_info` |
| `ktls`    | None | Empty feature; `SOL_TLS`၊ `TCP_ULP`၊ `TLS_*` constants၊ record key structs နှင့် `install_ktls_key` သည် Linux တွင် အမြဲ compile |
| `proc`    | None | `proc_spawn`၊ `proc_kill` |
| `shm`     | None | `LinuxShm`၊ `shm_create`၊ `unsafe shm_from_raw` |
| `signal`  | `hio_posix/signal` | `LinuxSignal`၊ `LinuxSignalState` နှင့် re-exported `POSIX_SUPPORTED` |
| `watch`   | None | `LinuxDirWatch`၊ `open_pidfd`၊ `reap_pidfd`၊ `try_reap_pid`၊ `raw_poll_mask`၊ `decode_poll_ready` |

Non-Linux target များတွင် error module နှင့် `LinuxSysError` သာ compile ဖြစ်ပြီး၊ ကျန် module များအားလုံးကို `cfg` ဖြင့် exclude လုပ်သည်။ Crate သည် ပုံမှန် build ဖြစ်နိုင်ကာ workspace-wide slice check များအတွက် အလွယ်ကူစေသည်။

## File Layout

- `src/lib.rs` - Module organization နှင့် feature gates။
- `src/error.rs` - `LinuxSysError` နှင့် `IoError` သို့ conversion။
- `src/topo.rs` - Affinity mask၊ sysfs big/little core နှင့် NUMA parsing၊ core pinning၊ `parse_cpu_list`၊ current CPU၊ `LinuxTopo`၊ `LinuxClock` နှင့် `mono_now_ns`။
- `src/eventfd.rs` - Linux backend နှစ်ခု ချင်း အသုံးပြုသော wakeup counter creation နှင့် drain။
- `src/volume.rs` - Volume block geometry နှင့် case-folding detection၊ bulk directory scan နှင့် mount snapshot အတွက် အသုံးပြုသည်။
- `src/ktls.rs` - Kernel TLS constants၊ record key structs၊ `probe_kernel_tls` နှင့် `install_ktls_key` (Linux တွင် အမြဲ compile၊ `ktls` feature သည် dependency graph orthogonality ကို ထိန်းသိမ်းရန် empty အဖြစ် ထားရှိသည်)။
- `src/signal.rs` - `sigaction` handler၊ wakeup descriptor slots၊ process-level registry နှင့် signal handles (`signal` feature)။
- `src/fs_bulk.rs` - `getdents64` bulk scan နှင့် `statx` metadata (`fs` feature)။
- `src/proc.rs` - Race-free `fork`/`execve` spawning၊ descriptor whitelist နှင့် signal delivery (`proc` feature)။
- `src/shm.rs` - `memfd` sealed shared memory allocation၊ import နှင့် mapping (`shm` feature)။
- `src/watch.rs`：`inotify` ဒါရိုက်ထရီ စောင့်ကြည့်ခြင်း၊ `pidfd` ပရိုဆက်စ် ထွက်ခွာမှုကို စောင့်ဆိုင်းခြင်း နှင့် raw descriptor polling mask (`watch` အင်္ဂါရပ်) တို့ ပါဝင်သည်။ `drive_dir_watch`၊ `wait_proc_exit` နှင့် `wait_raw_fd` တို့သည် Linux backend နှစ်ခုတွင် ကျန်ရှိတော့သော စောင့်ဆိုင်းမှု လုပ်ငန်းစဉ် ကွဲပြားချက်များကို စုစည်းထားသည်။
- `src/mount.rs` - `/proc/self/mountinfo` snapshot၊ sorted diff နှင့် mount watching (`watch` feature)။

## Usage and Interface

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Kernel affinity mask ဖြင့် ခွင့်ပြုသော logical cores များသာ ပြန်အပ်ပြီး၊ container cpuset နှင့် taskset သဘာဝအတိုင်း အသက်ဝင်သည်။
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Current thread ကို pin လုပ်ပြီး ပြန်စစ်ဆေးသည်။
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotonic nanosecond clock၊ origin သည် မည်သည့်နေရာမဆို ဖြစ်နိုင်ပြီး၊ same clock ၏ readings များသာ နှိုင်းယှဉ်နိုင်သည်။
  let _now = mono_now_ns();
  Ok(())
}
```

### Topology and Clock

`probe_cpu_li` သည် ခွင့်ပြုထားသော logical cores များကို ပြန်အပ်သည်။ `LinuxTopo` နှင့် `LinuxClock` သည် `Topology` နှင့် `Clock` ကို သက်သက်အသီးသီး implement လုပ်သည်။ `pin_current` သည် thread ကို pin လုပ်ပြီး၊ `confine_current` သည် thread ကို core အုပ်စုတစ်ခုတွင် ကန့်သတ်ကာ scheduling flexibility ကို မြှင့်တင်ပေးသည်၊ `pin_verify` သည် ပြန်စစ်ဆေးသည်။

### Kernel TLS

`TlsCryptoInfo` နှင့် TX/RX record keys များကို `linux/tls.h` layout အတိုင်း တည်ဆောက်ပြီး၊ `probe_kernel_tls` သည် probe result ကို တစ်ကြိမ်တည်း cache လုပ်ကာ၊ `install_ktls_key` သည် socket ပေါ်တွင် key ကို install လုပ်သည်။

### Directory and Process Monitoring

`LinuxDirWatch::open` သည် `inotify` watch ကို ဖန်တီးပြီး၊ `drain_event_li` သည် raw bytes ဖြင့် events များကို parse လုပ်သည်။ `open_pidfd` နှင့် `reap_pidfd` သည် child process exit ကို wait လုပ်ပြီး၊ ကျောင်း kernel တွင် `waitpid` သို့ နောက်ကျရောက်သည်။

### Shared Memory

`shm_create` သည် `memfd_create` ဖြင့် allocate လုပ်ပြီး `F_SEAL_SHRINK` ဖြင့် seal လုပ်ကာ၊ `shm_from_raw` သည် descriptor ကို လက်ခံမယ့် မတိုင်မီ validity ကို verify လုပ်သည်။
