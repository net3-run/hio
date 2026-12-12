# hio_posix

hio runtime የPOSIX አጠቃላይ መሠረት፣ Linux ከ macOS backends ተጋራ ቀላል Unix ክፍልፋቶችን ይሰብስባል፡ system call retry፣ socket address ከ options፣ Unix domain socket፣ filesystem call ከ signal mapping። Linux-ብቻ የሆኑ topology detection፣ signal engine፣ batch directory scanning፣ process spawning ከ file watching በ [hio_linux_sys](https://docs.rs/hio_linux_sys) ይሰጣሉ፤ portable shared memory mapping ከ subprocess environment encoding ተጋራ ክፍሎች እዚህ ይቆያሉ፤ blocking file pool ከ general file contract በ [hio_fsblock](https://docs.rs/hio_fsblock) ይሰጣሉ።

የሁለቱ system backends readiness loop ልዩ ሆኖም፣ መሠረታዊ system calls ወሳኝ ነው እኩል። እነዚህን ኮድ በአንድ ቦታ ማስቀመጥ፣ backends ጫላ ራሱን completion mechanism ይጠብቃሉ፣ kernel adaptation ልዩነቶች በ `cfg` branch በአንድ ቦታ ይገልጻሉ።

## ዋና ክፍልፋቶች

- አንድ ጊዜ socket address ኮድ-ሽፈጥር፡ `SockAddrBuf` Linux fixed-length address ከ Darwin `sin_len` prefix ሁለቱን ይቀበላል፣ bind፣ connect፣ accept ከ name lookup ተጋራ።
- የUnix domain socket ሶስት ሳምፕል ማቃጠል፡ `SockAddrUn`፣ `bind_fd`፣ `reclaim_stale` file path፣ Linux abstract namespace ከ stale socket detectionን በአንድ መንገድ ይገዛሉ።
- አንድ ሲግናል mapping፡ POSIX signal number ከ `SignalKind` ምገናኛ አንድ ትክክለኛ ቅጽ ብቻ ይጠብቃል። Linux `sigaction` handler፣ wakeup descriptor slot ከ process-level registry በ hio_linux_sys ይተባላሉ፤ macOS `kqueue` ራሱን installation ከ delivery mechanism ይጠብቃል።
- Portable shared memory፡ `PosixShm` `MAP_SHARED` mapping፣ backing object length validation፣ descriptor collection ከ releaseን አጠቃላይ ያደርጋል፤ creation method ግን በእያንዳንዱ backend ይሰጣል።
- Subprocess መሠረት፡ `encode_env_pair` / `build_envp` fork ወይም `posix_spawn` ከፊት environment encodingን ያጠናክራል፣ `proc_kill` standard signalን አጠቃላይ ይላካል።
- Weak hook registry፡ `AuxList` [hio_slab](https://docs.rs/hio_slab) `WeakHookList`ን ተጠቅሞ drain hooksን ይቆጣጥራል፣ እያንዳንዱ round ተረፈ hook ወደ `Rc` ይሳለፋል ለcaller፤ callback ከ borrow መጨረሻ በኋላ ይሄዳል፣ reentrant loop ሊሆን ይችላል፣ ሞቀ hook በተመሳሳይ drain ይቆረጣል።

## Feature gates

| feature ስም       | ተጨማሪ አንቃ      | አዲስ ክፍልፋት                                                              |
| ------------ | -------- | -------------------------------------------------------------------------- |
| በሥርዓት ባዶ feature   | የለም       | `retry_eintr`፣ `AuxDrain`፣ `AuxList`፣ `check_raw_fd`፣ `set_cloexec`        |
| `net`        | የለም       | `SockAddrBuf`፣ `sock_name`፣ integer socket options፣ non-blocking config፣ listen helper ከ explicit `sock_fionread` |
| `tcp`        | `net`    | `iov_dst` ከ `class_for_hint`                                              |
| `udp`        | `net`    | Datagram traffic class receive option                                                     |
| `uds`        | `net`    | `SockAddrUn`፣ `open_unix`፣ `bind_fd`፣ `reclaim_stale`                      |
| `fs`         | የለም       | POSIX open/sync/preallocate/advise/range lock/link helper                                |
| `signal`     | የለም       | `POSIX_SUPPORTED`፣ `kind_to_sig`፣ `sig_to_kind`                            |
| `shm`        | የለም       | `PosixShm`፣ `check_shm_len`፣ `map_shared_fd`፣ `shm_from_raw_fd`             |
| `proc`       | የለም       | `encode_env_pair`፣ `build_envp`፣ `proc_kill`                               |

Non-Unix target ምንም module አያቀምጥም፣ crate በተለቀቀ ሁኔታ ሊገነባ ይችላል፣ ሙሉ workspace slice check ለመስራት ተገቢ።

## ፋይል አደረጃጀት

- `src/lib.rs`፡ module organization ከ feature gates።
- `src/err.rs`፡ error capture፣ signal interruption retry ከ invalid parameter construction።
- `src/aux.rs`፡ auxiliary completion hook registry `AuxList` (መሠረት `hio_slab::WeakHookList`) ከ wakeup list reclamation።
- `src/guard.rs`፡ raw descriptor helpers `check_raw_fd` ከ `set_cloexec`።
- `src/net.rs`፡ socket address፣ name lookup፣ integer options ከ send/receive size classification።
- `src/uds.rs`፡ Unix domain socket address፣ open፣ bind ከ stale file reclamation።
- `src/fs.rs`፡ POSIX file ከ directory system call helpers።
- `src/signal.rs`፡ POSIX signal number ከ signal kind mapping፣ ለbackends ከ hio_linux_sys ተጋራ።
- `src/shm.rs`፡ `MAP_SHARED` mapping ከ shared memory descriptor collection።
- `src/proc.rs`፡ subprocess environment encoding ከ signal delivery።

## ተጠቃሚነት ከ interface

ከዚህ በታች ምሳሌ `net` feature ተካሂድ መሆን አለበት፡

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // አንድ ጊዜ IPv4 ከ IPv6 address ኮድ-ሽፈጥር፣ bind፣ connect፣ accept ተጋራ አንድ buffer።
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // System call ከ signal interruption ቢሆን retry፣ ሌላ error በቀላሉ ይመለሳል።
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Closed descriptorን ይገዳ፣ -1 ለkernel ለመስጠት ለመከላከል።
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Socket address

`SockAddrBuf` Linux fixed-length address ከ Darwin `sin_len` prefix ሁለቱን ይቀበላል፣ `from_addr`፣ `as_ptr`፣ `addr_len` ከ `to_addr` bind፣ connect፣ accept ከ name lookupን ይጥላሉ።

### System call retry

`retry_eintr` `EINTR` ሲመለስ closureን ዳግም ይሄዳል፣ `retry_eintr_size` `isize` መመለስ system callsን ይያዛል፤ ሌላ error በአፋ። `IoError` ይመለሳል፣ `interrupted` ከ `would_block` retry ከ readinessን ለመለየት ይጠቀማሉ።

### Descriptor helpers

`check_raw_fd` kernel ከፊት closed descriptorን ይገዳል፣ `set_cloexec` descriptorን close-on-exec ይምዘኛል።

### Weak hook registry

`AuxList` `Weak<dyn AuxDrain>` ተጠቅሞ drain hooksን ይመዝገባል፣ `register` ይጨምራል፣ `reclaim_idle` በcapacity dead itemsን ይቆረጣል፣ `has_idle_capacity` event loop drain ያስፈልጋል ወይ ወይ ለማወቅ ይጠቀማል።
