# hio_linux_sys

hio runtime को Linux-विषेष प्रणाली प्रिमिटिभ पट्टी, जुन `io_uring` समाधान-प्रकार backend र `epoll` readiness-प्रकार backend दुवैले साझा गर्छन्: topolojī अनुसन्धान, एकान्त घण्टी, kernel TLS, directory bulk scan, process spawn, anonymous shared memory, signal engine, र `inotify` र `pidfd` मा आधारित file र process निगरानी।

दुई Linux backend को completion mechanism फरक छ, तर तलको system call लगभग एकै हुन्छ। यी प्रिमिटिभ एउटै ठाउँमा केन्द्रित गर्दा, backend ले event loop र contract binding मात्र राख्छ, kernel भिन्नता `cfg` र feature gate ले व्यक्त गर्छ।

## मुख्य विशेषताहरू

- Topolojī एकै पटक पढिन्छ: `probe_cpu_li` ले kernel ले रिपोर्ट गर्ने affinity mask र sysfs गुणहरू मात्र पढ्छ, container cpuset र `taskset` limitation स्वतः लागू हुन्छन्; big-core/small-core, NUMA node र SMT sibling group सबै एकसाथ parse हुन्छ, `LinuxTopo` र `LinuxClock` ले सिधै `Topology` र `Clock` implement गर्छन्।
- Core binding र clock छुट्टाछुट्टै: `pin_current` ले affinity mask र memory policy सेट गर्छ, `confine_current` ले thread लाई एक समूह CPU मा सीमित गर्छ र scheduling flexibility राख्छ, `pin_verify` ले current thread केवल target CPU मा बाँधिएको छैन भन्ने पुनः जाँच गर्छ, `mono_now_ns` ले `CLOCK_MONOTONIC` nanosecond पढ्छ।
- Kernel TLS kernel ABI लाई one-to-one map गर्छ: `TlsCryptoInfo` र तीन record key structure `linux/tls.h` को byte-by-byte layout अनुसार, size, alignment र offset compile-time assertion द्वारा validate गरिन्छ, key bytes destructor मा volatile write द्वारा zero गरिन्छ। `probe_kernel_tls` ले process-भित्र एउटा पटक probe result cache गर्छ; key install सफल भएपछि `TLS_TX_ZEROCOPY_RO` (5.19+) र `TLS_RX_EXPECT_NO_PAD` (6.0+) सकेमा चालू गर्छ, पुरानो kernel ले reject गरे पनि install मा असर पर्दैन।
- Process-level signal engine: `sigaction` handler ले lock-free generation counter बढाएर registered wakeup descriptor लेख्छ; `LinuxSignalState` ले generation अनुसार delivery लाई pending bit मा latch गर्छ, `0 -> 1` install र `1 -> 0` restore ले shared process disposition साझा गर्छ।
- Single-pass directory scan: `read_dir_bulk` ले एउटा directory descriptor मा `getdents64` loop गर्छ, प्रत्येक entry लाई same descriptor मा `statx` द्वारा metadata पूरा गर्छ, पुरानो kernel मा `fstatat` fallback; `volume_info` ले `statfs` र `FS_IOC_GETFLAGS` द्वारा space र case-folding निर्धारण गर्छ।
- Race-free process spawn: path search, environment merge, argument encoding, inherited descriptor validation र standard stream wiring सबै `fork` पहिले पूरा हुन्छ; child process ले async-signal-safe system call मात्र प्रयोग गर्छ, `execve` विफलता close-on-exec error pipe मा फर्किन्छ र child process reap हुन्छ।
- Sealed anonymous shared memory: `shm_create` ले `memfd_create` द्वारा allocate र `F_SEAL_SHRINK` द्वारा seal गर्छ, `/dev/shm` naming conflict र crash residue टाढा राख्छ; `shm_from_raw` ले ownership handover अघि descriptor validity जाँच गर्छ।
- Single-descriptor monitor: `LinuxDirWatch` ले एउटा non-blocking `inotify` descriptor र एउटा kernel watch identifier मात्र राख्छ, event name raw byte अनुसार parse हुन्छ; `open_pidfd` र `reap_pidfd` ले `pidfd` द्वारा child process exit wait गर्छ, पुरानो kernel मा `waitpid` fallback।

## Feature Gate

| Feature नाम    | सह-सक्रिय        | नयाँ क्षमता                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Default खाली feature | छ        | `LinuxSysError`, `topo` module (topology, core binding, monotonous clock)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | छ               | खाली feature; `SOL_TLS`, `TCP_ULP`, `TLS_*` constant, record key struct र `install_ktls_key` Linux मा सधैं compile हुन्छ |
| `proc`    | छ               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | छ               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` र re-export `POSIX_SUPPORTED`                                |
| `watch`   | छ               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Non-Linux target ले error module र `LinuxSysError` मात्र compile गर्छ, बाँकी सबै module `cfg` द्वारा exclude हुन्छ, crate सामान्य रूपमा build हुन सक्छ, पूरा workspace slice inspection सुविधाजनक।

## File Layout

- `src/lib.rs`: module organization र feature gate।
- `src/error.rs`: `LinuxSysError` र `IoError` मा conversion।
- `src/topo.rs`: affinity mask, sysfs big/small-core र NUMA parsing, core binding, `parse_cpu_list`, current CPU, `LinuxTopo`, `LinuxClock` र `mono_now_ns`।
- `src/eventfd.rs`: दुई Linux backend साझा गर्ने wakeup counter creation र drain।
- `src/volume.rs`: volume block geometry र case-folding detection, bulk directory scan र mount snapshot साझा गर्छ।
- `src/ktls.rs`: kernel TLS constant, record key struct, `probe_kernel_tls` र `install_ktls_key` (Linux मा सधैं compile, `ktls` feature खाली राखेर dependency graph orthogonal हुन्छ)।
- `src/signal.rs`: `sigaction` handler, wakeup descriptor slot, process-level registry र signal handle (`signal` feature)।
- `src/fs_bulk.rs`: `getdents64` bulk scan र `statx` metadata (`fs` feature)।
- `src/proc.rs`: race-free `fork`/`execve` spawn, descriptor whitelist र signal delivery (`proc` feature)।
- `src/shm.rs`: `memfd` sealed shared memory को allocation, import र mapping (`shm` feature)।
- `src/watch.rs`: `inotify` डाइरेक्टरी निगरानी, `pidfd` प्रोसेस एक्जिट प्रतीक्षा र कच्चा डिस्क्रिप्टर पोलिङ मास्क (`watch` फिचर); `drive_dir_watch`, `wait_proc_exit` र `wait_raw_fd` ले दुई Linux ब्याकएन्डका बाँकी प्रतीक्षा प्रवाह भिन्नताहरूलाई एकत्र गर्छन्।
- `src/mount.rs`: `/proc/self/mountinfo` snapshot, sorted diff र mount monitoring (`watch` feature)।

## Usage र Interface

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // केवल kernel affinity mask ले अनुमति गर्ने logical core फर्काउँछ, container cpuset र taskset स्वतः लागू हुन्छ।
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Current thread बाँध्छ, र read-back verify गर्छ।
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotonous nanosecond clock, origin स्वतन्त्र, केवल समान clock को reading सँग तुलना गर्न सकिन्छ।
  let _now = mono_now_ns();
  Ok(())
}
```

### Topolojī र Clock

`probe_cpu_li` ले अनुमति भएका logical core फर्काउँछ; `LinuxTopo` र `LinuxClock` ले क्रमशः `Topology` र `Clock` implement गर्छन्। `pin_current` ले thread बाँध्छ, `confine_current` ले thread लाई एक समूह core मा सीमित गर्छ र scheduling flexibility राख्छ, `pin_verify` ले read-back verify गर्छ।

### Kernel TLS

`TlsCryptoInfo` र TX/RX record key `linux/tls.h` layout अनुसार, `probe_kernel_tls` ले एक पटक probe result cache गर्छ, `install_ktls_key` ले socket मा key install गर्छ।

### Directory र Process Monitoring

`LinuxDirWatch::open` ले `inotify` monitor बनाउँछ, `drain_event_li` ले raw byte अनुसार event parse गर्छ; `open_pidfd` र `reap_pidfd` ले child process exit wait गर्छ, पुरानो kernel मा `waitpid` fallback।

### Shared Memory

`shm_create` ले `memfd_create` द्वारा allocate र `F_SEAL_SHRINK` द्वारा seal गर्छ, `shm_from_raw` ले descriptor handover अघि validity verify गर्छ।
