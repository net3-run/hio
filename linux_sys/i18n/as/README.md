# hio_linux_sys

hio ৰাণটাইমৰ Linux-নিৰ্দিষ্ট ছিষ্টেম প্ৰিমিটিভ ভেট, `io_uring` কমপ্লেশন-বেণ্ডেণ্ড আৰু `epoll` ৰেডি-বেণ্ডেণ্ড দুটাৰে মিলি ব্যৱহাৰ কৰা হয়: টপ'ল'জি প্ৰ'বছিং, ম'ন'টনিক ঘড়ী, কেৰ্ণেল TLS, ডিৰেক্টৰিৰ বালক কান, প্ৰ'ছেছ স্প'নিং, অজ্ঞাত শেৰড মেমেৰি, ছিগনাল ইঞ্জিন, আৰু `inotify` আৰু `pidfd`-প্ৰতিষ্ঠিত ফাইল আৰু প্ৰ'ছেছ ৱাচিং।

দুটা Linux বেণ্ডেণ্ডৰ সম্পূৰ্ণ কৰাৰ পদ্ধতি বেলেগ, কিন্তু তলতৰ ছিষ্টেম কল প্ৰায় একে। এই প্ৰিমিটিভসমূহ এটা ঠাইলৈ কেন্দ্ৰীভূত কৰিলে, বেণ্ডেণ্ডত কেৱল ইভেণ্ট লুপ আৰু চত্ৰ বান্ডিং ৰৈ থাকে, কেৰ্ণেলৰ পাৰ্থক্য `cfg` আৰু ফীচাৰ গেটৰে প্ৰকাশ কৰা হয়।

## মূল বৈশিষ্ট্য

- টপ'ল'জি এয়ােবাৰ পঢ়ি শেষ: `probe_cpu_li`-এ কেৱল কেৰ্ণেলৰ পৰা ঘোষণা কৰা এফিনিটি ম'ছক আৰু sysfs গুণ বঢ়াই, ক'ন্টেৰ cpuset আৰু `taskset` সীমা স্বাভাৱিকভাৱে প্ৰকৃত হয়; ডাঙৰ-সৰু কোৰ, NUMA ন'ড আৰু SMT একে-কোৰ গোট একেলগে বিশ্লেষণ কৰা হয়, `LinuxTopo` আৰু `LinuxClock`-এ পোনপটীয়াকৈ `Topology` আৰু `Clock` প্ৰকৃত কৰে।
- কোৰ বান্ডিং আৰু ঘড়ী পৃথক: `pin_current`-এ এফিনিটি ম'ছক আৰু মেমেৰি পলিচি স'হাৰে, `confine_current`-এ থ্ৰেড এটা কোৰ গোটত সীমিত কৰি ছিডিউলিঙৰ ল'ৱৰ'সি ৰাখে, `pin_verify`-এ বৰ্তমান থ্ৰেডটোকে কেৱল লক্ষ্য CPU-ত বান্ডিত আছে নে নাই পুনৰ পৰীক্ষা কৰে, `mono_now_ns`-এ `CLOCK_MONOTONIC` নেন'ছেকেণ্ড পঢ়ে।
- কেৰ্ণেল TLS-এ কেৰ্ণেল ABI-ক প্ৰ'থম পদাৰ্থত মেপিং কৰে: `TlsCryptoInfo` আৰু তিনিওটা ৰেক'ৰ্ড চি'ফৰ্ড কাঠামো `linux/tls.h`-ৰে বাইট-দে-বাইট ভাৱে বিন্যাস কৰা, সাইজ, এলাইনমেণ্ট আৰু অফছেট কম্পাইল-পৰ্যায়ৰ assertion-ৰে পৰীক্ষা কৰা, চি'ফৰ্ড বাইটসমূহ destruct-ৰ সময়ত volatile লিখেৰে শূন্য কৰা। `probe_kernel_tls`-এ প্ৰ'ছেছৰ ভিতৰত এবাৰ প্ৰ'বছাৰ ফলাফল cache-ত ৰাখে; চি'ফৰ্ড ইনষ্টল সফল হ'লে সম্ভাৱ্যত `TLS_TX_ZEROCOPY_RO` (5.19+) আৰু `TLS_RX_EXPECT_NO_PAD` (6.0+) চালু কৰা হয়, পুৰণি কেৰ্ণেলত অস্বীকাৰণে ইনষ্টলত প্ৰভাৱ নাপেলয়।
- প্ৰ'ছেছ-পৰ্যায়ৰ ছিগনাল ইঞ্জিন: `sigaction` হেণ্ডলাৰে কেৱল lock-বিহীন generation count বৃদ্ধি কৰে আৰু registered হৈ থকা wake-up descriptor-ত লিখে; `LinuxSignalState`-এ generation মতে dispatch latch pending bit-ত ৰাখে, `0 -> 1` ইনষ্টল আৰু `1 -> 0` ৰিষ্ট'ৰ এটাই প্ৰ'ছেছ হেণ্ডলিং ভাগ কৰে।
- একধাপ ডিৰেক্টৰি কান: `read_dir_bulk`-এ এটা ডিৰেক্টৰি ডেস্ক্ৰি'প্টৰত `getdents64` loop চলাই, প্ৰতিটো এণ্ট্ৰি একেই ডেস্ক্ৰি'প্টৰত `statx`-ৰে মেটাডাটা সম্পূৰ্ণ কৰে, পুৰণি কেৰ্ণেলত `fstatat`-লৈ উভতি যায়; `volume_info`-ত `statfs` আৰু `FS_IOC_GETFLAGS`-ৰে ঠাই আৰু case-folding নিৰ্ধাৰণ কৰা হয়।
- Race-বিহীন প্ৰ'ছেছ স্প'নিং: path সন্ধান, environment merge, argument encoding, inherited descriptor ৰ পৰীক্ষা আৰু standard stream wiring `fork`-ৰ আগতেই সমাপ্ত; চ'ড-প্ৰ'ছেছেছে কেৱল async-signal-safe ছিষ্টেম কল ব্যৱহাৰ কৰে, `execve` বিজয়া হ'লে close-on-exec error pipeline-ৰে প্ৰায়ে পঠিয়াই চ'ড-প্ৰ'ছেছ reclaim কৰা হয়।
- মোহা অজ্ঞাত শেৰড মেমেৰি: `shm_create`-এ `memfd_create`-ৰে বণ্টন কৰি `F_SEAL_SHRINK`-ৰে মোহা কৰে, `/dev/shm` naming conflict আৰু crash residue সঁৰাৰ কৰে; `shm_from_raw`-এ ownership গ্ৰহণৰ আগতে descriptor validity প্ৰ'বছ কৰে।
- একডেটাই ডেস্ক্ৰি'প্টৰ ৱাচিং: `LinuxDirWatch`-এ কেৱল এটা non-blocking `inotify` ডেস্ক্ৰি'প্টৰ আৰু এটা কেৰ্ণেল watch identifier ৰাখে, ইভেণ্ট নাম প্ৰ'থম বাইটত বিশ্লেষণ কৰা; `open_pidfd` আৰু `reap_pidfd`-এ `pidfd`-ৰে চ'ড-প্ৰ'ছেছৰ exit অপেক্ষা কৰে, পুৰণি কেৰ্ণেলত `waitpid`-লৈ উভতি যায়।

## ফীচাৰ গেটিং

| ফীচাৰ নাম    | সংযুক্ত চালু         | নৱ বৈশিষ্ট্য                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| ডিফ'ল্ট খালি ফীচাৰ | নাই              | `LinuxSysError`, `topo` ম'ডুল (টপ'ল'জি, কোৰ বান্ডিং, ম'ন'টনিক ঘড়ী)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | নাই               | খালি ফীচাৰ; `SOL_TLS`, `TCP_ULP`, `TLS_*` constant, ৰেক'ৰ্ড চি'ফৰ্ড struct আৰু `install_ktls_key` Linux-ত সদায় compile হয় |
| `proc`    | নাই               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | নাই               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` আৰু re-exported `POSIX_SUPPORTED`                                |
| `watch`   | নাই               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Linux-বিহীন target-ত কেৱল error ম'ডুল আৰু `LinuxSysError` compile হয়, বাকী সকলো ম'ডুল `cfg`-ৰে exclude কৰা হয়, crate-ই স্বাভাৱিকভাৱে build হয়, গোটেই workspace-ৰ slice check সহজ কৰে।

## ফাইল ৰূপৰাং

- `src/lib.rs`: ম'ডুল সজোৱা আৰু ফীচাৰ গেটিং।
- `src/error.rs`: `LinuxSysError` আৰু `IoError`-লৈ ৰূপান্তৰ।
- `src/topo.rs`: এফিনিটি ম'ছক, sysfs ডাঙৰ-সৰু কোৰ আৰু NUMA বিশ্লেষণ, কোৰ বান্ডিং, `parse_cpu_list`, বৰ্তমান CPU, `LinuxTopo`, `LinuxClock` আৰু `mono_now_ns`।
- `src/eventfd.rs`: দুটা Linux বেণ্ডেণ্ডে মিলি ব্যৱহাৰ কৰা wake-up counter সৃষ্টি আৰু drain।
- `src/volume.rs`: ভ'লিউম ব্ল'ক জ্যামিতিক আৰু case-folding প্ৰ'বছা, বালক ডিৰেক্টৰি কান আৰু mount snapshot-ৰ বাবে ব্যৱহাৰ।
- `src/ktls.rs`: কেৰ্ণেল TLS constant, ৰেক'ৰ্ড চি'ফৰ্ড struct, `probe_kernel_tls` আৰু `install_ktls_key` (Linux-ত সদায় compile হয়, `ktls` ফীচাৰ খালি ৰাখি dependency graph orthogonal ৰাখি থাকে)।
- `src/signal.rs`: `sigaction` হেণ্ডলাৰ, wake-up descriptor slot, প্ৰ'ছেছ-পৰ্যায়ৰ registry আৰু ছিগনাল handle (`signal` ফীচাৰ)।
- `src/fs_bulk.rs`: `getdents64` বালক কান আৰু `statx` মেটাডাটা (`fs` ফীচাৰ)।
- `src/proc.rs`: race-বিহীন `fork`/`execve` স্প'নিং, descriptor whitelist আৰু ছিগনাল dispatch (`proc` ফীচাৰ)।
- `src/shm.rs`: `memfd` মোহা শেৰড মেমেৰিৰ বণ্টন, import আৰু mapping (`shm` ফীচাৰ)।
- `src/watch.rs`: `inotify` ডাইৰেক্টৰী মনিটৰিং, `pidfd` প্ৰচেছ এক্সিটৰ বাবে অপেক্ষা আৰু কাঁচা ডেস্ক্ৰিপ্টৰ পলিং মাস্ক (`watch` বৈশিষ্ট্য); `drive_dir_watch`, `wait_proc_exit` আৰু `wait_raw_fd`-এ দুটা Linux বেকএণ্ডৰ মাজত বাকী থকা প্ৰতীক্ষা প্ৰবাহৰ পাৰ্থক্যবোৰ একত্ৰিত কৰে।
- `src/mount.rs`: `/proc/self/mountinfo` snapshot, sorted diff আৰু mount ৱাচিং (`watch` ফীচাৰ)।

## ব্যৱহাৰ আৰু ইণ্টাৰফেছ

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // কেৱল কেৰ্ণেল এফিনিটি ম'ছকে অনুমতি দিয়া logical core ঘূৰাই আনে, ক'ন্টেৰ cpuset আৰু taskset স্বাভাৱিকভাৱে প্ৰকৃত হয়।
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // বৰ্তমান থ্ৰেড বান্ড কৰি, পঢ়ি-শেষ পৰীক্ষা কৰে।
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // ম'ন'টনিক নেন'ছেকেণ্ড ঘড়ী, প্ৰ'থম বিন্দু যিকোনো, একেই ঘড়ীৰ পঢ়িলৰ সৈতেহে তুলনা কৰিব পাৰি।
  let _now = mono_now_ns();
  Ok(())
}
```

### টপ'ল'জি আৰু ঘড়ী

`probe_cpu_li`-এ অনুমতি দিয়া logical core ঘূৰাই আনে; `LinuxTopo` আৰু `LinuxClock`-এ ক্ৰমে `Topology` আৰু `Clock` প্ৰকৃত কৰে। `pin_current`-এ থ্ৰেড বান্ড কৰে, `confine_current`-এ থ্ৰেড এটা কোৰ গোটত সীমিত কৰি ছিডিউলিঙৰ ল'ৱৰ'সি ৰাখে, `pin_verify`-এ পঢ়ি-শেষ পৰীক্ষা কৰে।

### কেৰ্ণেল TLS

`TlsCryptoInfo` আৰু TX/RX ৰেক'ৰ্ড চি'ফৰ্ড `linux/tls.h` অনুসৰি বিন্যসিত, `probe_kernel_tls`-এ এবাৰ প্ৰ'বছাৰ ফলাফল cache ৰাখে, `install_ktls_key`-এ socket-ত চি'ফৰ্ড ইনষ্টল কৰে।

### ডিৰেক্টৰি আৰু প্ৰ'ছেছ ৱাচিং

`LinuxDirWatch::open`-এ `inotify` ৱাচিং সৃষ্টি কৰে, `drain_event_li`-এ প্ৰ'থম বাইটত ইভেণ্ট বিশ্লেষণ কৰে; `open_pidfd` আৰু `reap_pidfd`-এ চ'ড-প্ৰ'ছেছৰ exit অপেক্ষা কৰে, পুৰণি কেৰ্ণেলত `waitpid`-লৈ উভতি যায়।

### শেৰড মেমেৰি

`shm_create`-এ `memfd_create`-ৰে বণ্টন কৰি `F_SEAL_SHRINK`-ৰে মোহা কৰে, `shm_from_raw`-এ descriptor গ্ৰহণৰ আগতে validity পৰীক্ষা কৰে।
