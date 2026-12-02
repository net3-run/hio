# hio_linux_sys

hio runtime එකේ Linux විෂේෂී පද්ධති මූලික ඉලක්කුව, `io_uring` completion-based backend සහ `epoll` readiness-based backend දෙකෙන් එකට භාවිතා වේ: topology probing, monotonic clock, kernel TLS, directory bulk scanning, process spawning, නිර්නාමක shared memory, signal engine, සහ `inotify` සහ `pidfd` මත පදනම් වූ ගොනු සහ process monitoring.

Linux backend දෙකේ completion mechanism වෙනස් වුවත්, පහත පද්ධති ඇදුම් (system calls) ඉතා සමාන වේ. මෙම මූලික සංකල්ප එක තැනකට ඒකාග්‍රණය කරයි; backend සිටින්නේ event loop සහ contract binding පමණි; kernel වෙනස්කම් `cfg` සහ feature gate වලින් ප්‍රකාශ වේ.

## මූලික ලක්ෂණ

- Topology එක වරමින් කියවීම: `probe_cpu_li` kernel වාර්තා කරන affinity mask සහ sysfs attribute පමණක් කියවයි; container cpuset සහ `taskset` සීමා ස්වභාවිකව යෙදේ; big/little core, NUMA node සහ SMT සම-කර් සමූහ එකට විච්චේදනය කරයි; `LinuxTopo` සහ `LinuxClock` ක්‍රමවත් `Topology` සහ `Clock` implement කරයි.
- Core pinning සහ clock වෙන් කිරීම: `pin_current` affinity mask සහ memory policy සකසයි; `confine_current` thread එක CPU කණ්ඩායම් එකකට සීමා කර scheduling elasticity පවත්වා ගනී; `pin_verify` වර්තමාන thread එක target CPU එකට පමණක් බැඳී තිබේද යන්න පුනරීක්ෂා කරයි; `mono_now_ns` `CLOCK_MONOTONIC` නැනෝතත්පර කියවයි.
- Kernel TLS, kernel ABI එක ලෙස එලෙසම map කරයි: `TlsCryptoInfo` සහ record key structure 3ක් `linux/tls.h` අනුව byte-wise layout; අවමාන, alignment සහ offset compile-time assertion වලින් තහවුරු කරයි; key bytes destructor ක්‍රියාත්මක වන විට volatile write මගින් ශුන්‍ය කෙරේ. `probe_kernel_tls` process එක තුළ probe outcome එකක් cache කරයි; key installation සාර්භූලයෙන් පසුව `TLS_TX_ZEROCOPY_RO` (5.19+) සහ `TLS_RX_EXPECT_NO_PAD` (6.0+) සක්‍රිය කිරීමට උත්සාහ කරයි; පරණ kernel ප්‍රතික්ෂේප කළත් installation ක්‍රියාවලියට බලපෑමක් නොමැත.
- Process-level signal engine: `sigaction` handler lock-free generation counter එක දැකරණය කර, ලියාපදිංචි wakeup descriptor එකට ලියයි; `LinuxSignalState` generation අනුව delivery pending bit එකට latch කරයි; `0 -> 1` installation සහ `1 -> 0` restoration process-level disposition එකක් බෙදා ගනී.
- Single-pass directory scanning: `read_dir_bulk` directory descriptor එකක `getdents64` loop කරයි; entry එකක් foreach එකට සමාන descriptor එකේ `statx` මගින් metadata පිරවයි; පරණ kernel `fstatat` වෙත fall back කරයි; `volume_info` `statfs` සහ `FS_IOC_GETFLAGS` මගින් තැන සහ case-folding තීරණය කරයි.
- Race-free process spawning: path lookup, environment merging, argument encoding, inherited descriptor validation සහ standard stream wiring `fork` පෙර සම්පූර්ණ වේ; child process async-signal-safe system calls පමණක් භාවිතා කරයි; `execve` අසාර්භූල වූ විට close-on-exec error pipe එකෙන් වපරුම වන අතර child process reap කරයි.
- Sealed anonymous shared memory: `shm_create` `memfd_create` මගින් allocate කර `F_SEAL_SHRINK` මගින් seal කරයි; `/dev/shm` naming conflict සහ crash residue වලින් තොරව; `shm_from_raw` ownership ගෙන යන පෙර descriptor validity probe කරයි.
- Single-descriptor watch: `LinuxDirWatch` non-blocking `inotify` descriptor එකක් සහ kernel watch ID එකක් පමණක් ගනී; event නාම raw bytes ලෙස parse කරයි; `open_pidfd` සහ `reap_pidfd` `pidfd` මගින් child process exit රැකියි; පරණ kernel `waitpid` වෙත fall back කරයි.

## Feature Gates

| Feature නාම    | ඒකාභිබහව සක්‍රිය      | නව ලක්ෂණ                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| default empty feature | නැත              | `LinuxSysError`, `topo` module (topology, core pinning, monotonic clock)                         |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | නැත               | empty feature; `SOL_TLS`, `TCP_ULP`, `TLS_*` constants, record key structures සහ `install_ktls_key` Linux වල දී සැවැත compile වේ |
| `proc`    | නැත               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | නැත               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` සහ re-export කළ `POSIX_SUPPORTED`                              |
| `watch`   | නැත               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Linux නොවන target වල සදහා error module සහ `LinuxSysError` පමණක් compile වේ; ඉතිරි module සියල්ල `cfg` මගින් exclude කරයි; crate ඉහතට build විය හැක, workspace-wide slicing checks පහසු වේ.

## ගොනු ආකෘතිය

- `src/lib.rs`: module organization සහ feature gates.
- `src/error.rs`: `LinuxSysError` සහ `IoError` වෙත conversion.
- `src/topo.rs`: affinity mask, sysfs big/little core සහ NUMA parsing, core pinning, `parse_cpu_list`, current CPU, `LinuxTopo`, `LinuxClock` සහ `mono_now_ns`.
- `src/eventfd.rs`: Linux backend දෙකට සාමාන්‍යයෙන් භාවිතා වන wakeup counter creation සහ drain.
- `src/volume.rs`: volume block geometry සහ case-folding probe; bulk directory scanning සහ mount snapshot වලට සමපාතව.
- `src/ktls.rs`: kernel TLS constants, record key structures, `probe_kernel_tls` සහ `install_ktls_key` (Linux වල සැවැත compile වේ; `ktls` feature orthogonality පවත්වා ගැනීමට empty ලෙස තබා ඇත).
- `src/signal.rs`: `sigaction` handler, wakeup descriptor slots, process-level registry සහ signal handles (`signal` feature).
- `src/fs_bulk.rs`: `getdents64` bulk scanning සහ `statx` metadata (`fs` feature).
- `src/proc.rs`: race-free `fork`/`execve` spawning, descriptor allowlist සහ signal delivery (`proc` feature).
- `src/shm.rs`: `memfd` sealed shared memory allocation, import සහ mapping (`shm` feature).
- `src/watch.rs`: `inotify` ඩිරෙක්ටරි නිරීක්ෂණය, `pidfd` ක්රියාවලි අවසන් වීම රැඳී සිටීම සහ අමු විස්තරකාරක විමසුම් ආවරණය (`watch` විශේෂාංගය); `drive_dir_watch`, `wait_proc_exit` සහ `wait_raw_fd` මගින් Linux පසුතල දෙක අතර ඉතිරිව ඇති රැඳී සිටීමේ ක්රියාවලි වෙනස්කම් ඒකාබද්ධ කරයි.
- `src/mount.rs`: `/proc/self/mountinfo` snapshot, sorted diff සහ mount monitoring (`watch` feature).

## භාවිතය සහ interface

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // kernel affinity mask ඉඩ දෙන logical core පමණක් ආපසු ලබා දේ; container cpuset සහ taskset ස්වභාවිකව යෙදේ.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // වර්තමාන thread එක core එකකට pin කර, read-back verify කරයි.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // monotonic nanosecond clock; origin කිසි දිශාවකටත් පටහැරි; එකම clock එකේ පූර්ව-පරිච්ඡේදීයන් සමඟ පමණක් සංසන්දනය කළ හැක.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topology සහ Clock

`probe_cpu_li` ඉඩ දෙන logical core ආපසු ලබා දේ; `LinuxTopo` සහ `LinuxClock` ක්‍රමවත් `Topology` සහ `Clock` implement කරයි. `pin_current` thread එක pin කරයි, `confine_current` thread එක core කණ්ඩායම් එකකට සීමා කර scheduling elasticity පවත්වා ගනී, `pin_verify` read-back verify කරයි.

### Kernel TLS

`TlsCryptoInfo` සහ send/receive record keys `linux/tls.h` අනුව layout වේ; `probe_kernel_tls` probe outcome එකක් cache කරයි; `install_ktls_key` socket එකක key install කරයි.

### Directory සහ Process Monitoring

`LinuxDirWatch::open` `inotify` watch එකක් සාදයි; `drain_event_li` event නාම raw bytes ලෙස parse කරයි; `open_pidfd` සහ `reap_pidfd` child process exit රැකියි; පරණ kernel `waitpid` වෙත fall back කරයි.

### Shared Memory

`shm_create` `memfd_create` මගින් allocate කර `F_SEAL_SHRINK` මගින් seal කරයි; `shm_from_raw` descriptor ownership ගෙන යන පෙර validity verify කරයි.
