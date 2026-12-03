# hio_posix

មូលដ្ឋាន POSIX រួមនៃ hio រន្ធនិរ្មាណ រៀបរាប់សមត្ថភាព Unix ទូទៅដែល backend Linux និង macOS ចែករំលែកគ្នា៖ ការ retry system call, អាសក្រម និង option socket, socket ក្នុង domain Unix, ការហៅ filesystem និង mapping ធាតុសញ្ញា។ ការស្វែង topology ផ្តាច់មុខរបស់ Linux, signal engine, ការ scan directory ជាបណ្ណុំ, ការ spawn process និង file monitoring ត្រូវបានផ្គត់ផ្គង់ដោយ [hio_linux_sys](https://docs.rs/hio_linux_sys) ខណៈដែល shared memory mapping និង portable encoding បរិយាកាស child process ដាក់នៅទីនេះ ខណៈដែល blocking file pool និង file contract ទូទៅត្រូវបានផ្គត់ផ្គង់ដោយ [hio_fsblock](https://docs.rs/hio_fsblock)។

Ready loop របស់ backend ទាំងពីរខុសគ្នា ប៉ុន្តែ system call ក្នុង kernel ស្ទើរតែដូចគ្នា។ ដាក់កូដទាំងនេះក្នុងកន្លែងតែមួយ backend រក្សាត្រឹមតែ completion mechanism របស់ខ្លួន ខណៈដែលភាពខុសគ្នានៃ kernel adaptation ត្រូវបានប្រើ `cfg` branch ក្នុងទីតែមួយ។

## លក្ខណៈសំខាន់ៗ

- Encode អាសក្រម socket ម្ដងគត់៖ `SockAddrBuf` គាំទ្រទាំង fixed-length address របស់ Linux និង `sin_len` prefix របស់ Darwin ដែល bind, connect, accept និង name query ប្រើរួមគ្នា។
- លុបការក្លងទម្ងាយ socket ក្នុង domain Unix ចំនួន ៣៖ `SockAddrUn`, `bind_fd`, `reclaim_stale` ដំណើរការរួមគ្នាទាំង file path, Linux abstract namespace និង stale socket detection។
- Mapping ធាតុសញ្ញារួមគ្នា៖ ការ convert រវាង POSIX signal number និង `SignalKind` រក្សាត្រឹមមួយកំណត់។ `sigaction` handler, wakeup descriptor slot និង process-level registry របស់ Linux ដាក់នៅ hio_linux_sys ខណៈដែល macOS `kqueue` រក្សា installation និង delivery mechanism របស់ខ្លួនឯង។
- Shared memory ដែល portable៖ `PosixShm` រួមបញ្ចូល `MAP_SHARED` mapping, ការត្រួតពិនិត្យ backing object length, ការទិញមក និងការ release descriptor ខណៈដែល creation method នៅតែត្រូវបានផ្តល់ដោយ backend ម្ដងមួយ។
- មូលដ្ឋាន child process៖ `encode_env_pair` / `build_envp` បញ្ចប់ការ encode បរិយាកាសមុន fork ឬ `posix_spawn` ខណៈដែល `proc_kill` ដាក់ standard signal រួមគ្នា។
- Weak hook registry៖ `AuxList` ប្រើ `WeakHookList` របស់ [hio_slab](https://docs.rs/hio_slab) ដាក់ drain hook ដែលរាល់ round ដោះស្រាយ hook ដែលនៅរស់ឡើងកម្រិត `Rc` ដាក់ដល់ caller ខណៈដែល callback ដំណើរការពេល borrow បញ្ចប់ អាច re-enter loop ហើយ dead hook ត្រូវបាន trim ក្នុង drain pass ដដែល។

## ការគ្រប់គ្រង Feature Gate

| ឈ្មោះ feature   | បើកជាមួយ | សមត្ថភាពថ្មី                                              |
| ------------ | -------- | -------------------------------------------------------------------------- |
| គ្មាន feature លំនាំដើម | គ្មាន   | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | គ្មាន   | `SockAddrBuf`, `sock_name`, integer socket options, ការកំណត់ non-blocking, listening helper និង `sock_fionread` ជាក់លាក់ |
| `tcp`        | `net`    | `iov_dst` និង `class_for_hint`                                              |
| `udp`        | `net`    | Datagram traffic class receive option                                       |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | គ្មាន   | POSIX open / sync / preallocate / advise / range lock / link helper         |
| `signal`     | គ្មាន   | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | គ្មាន   | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | គ្មាន   | `encode_env_pair`, `build_envp`, `proc_kill`                               |

គោលដៅ non-Unix មិន compile មើល module ណាមួយ ប៉ុន្តែ crate នៅតែ build បានធម្មតា ងាយស្រួលសម្រាប់ workspace slice check។

## ការរៀបរាប់ File

- `src/lib.rs`៖ ការរៀបរាប់ module និង feature gate។
- `src/err.rs`៖ ការ capture error, ការ retry signal interruption និងការ build invalid argument។
- `src/aux.rs`៖ Auxiliary completion hook registry `AuxList` (ផ្ទាំងក្រោមជា `hio_slab::WeakHookList`) និងការ reclaim wake list។
- `src/guard.rs`៖ Raw descriptor helper `check_raw_fd` និង `set_cloexec`។
- `src/net.rs`៖ អាសក្រម socket, name query, integer options និងការកំណត់ send / receive size។
- `src/uds.rs`៖ អាសក្រម socket ក្នុង domain Unix, ការ open, binding និងការ reclaim stale file។
- `src/fs.rs`៖ POSIX file និង directory system call helper។
- `src/signal.rs`៖ Mapping រវាង POSIX signal number និង signal kind ដែល backend គ្រប់ និង hio_linux_sys ប្រើរួមគ្នា។
- `src/shm.rs`៖ `MAP_SHARED` mapping និងការទិញមក shared memory descriptor។
- `src/proc.rs`៖ ការ encode បរិយាកាស child process និងការដាក់ signal។

## ការប្រើ និង Interface

ឧទាហ្នាខាងក្រោមត្រូវការបើក `net` feature៖

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Encode IPv4 និង IPv6 address ម្ដងគត់ bind, connect, accept ប្រើ common buffer ដដែល។
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // ពេល system call ត្រូវបាន signal ព្រួត ការ retry សាកល្បង លើកលែងតែ error ផ្សេងទៀតត្រូវបាន return ដូចដើម។
  assert_eq!(retry_eintr(|| 0)?, 0);

  // បដិសេdh closed descriptor ដើម្បីជៀសវាងការដាក់ -1 ទៅ kernel។
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### អាសក្រម Socket

`SockAddrBuf` រំកិលទាំង fixed-length address របស់ Linux និង `sin_len` prefix របស់ Darwin ខណៈដែល `from_addr`, `as_ptr`, `addr_len` និង `to_addr` គ្របដណ្តប់ bind, connect, accept និង name query។

### ការ Retry System Call

`retry_eintr` ក្រឡុក closure វិញនៅពេល return `EINTR` ខណៈដែល `retry_eintr_size` ដំណើរការ system call ដែល return `isize` លើកលែងតែ error ផ្សេងទៀត return ជា `IoError` រហូតទៅ `interrupted` និង `would_block` ប្រើសម្រាប់បែងចែករវាង retry និង ready។

### Raw Descriptor Helper

`check_raw_fd` បដិសេdh closed descriptor មុនដាក់ទៅ kernel ខណៈដែល `set_cloexec` ដាក់ marker close-on-exec លើ descriptor។

### Weak Hook Registry

`AuxList` ប្រើ `Weak<dyn AuxDrain>` ដាក់ drain hook ដែល `register` បន្ថែម `reclaim_idle` trim dead items តាម capacity ខណៈដែល `has_idle_capacity` ជាសម្រាប់ event loop កំណត់តើត្រូវ drain ឬទេ។
