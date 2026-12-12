# hio_posix

Pundasyon pambihisang POSIX ng runtime ng hio; naglalaman ng mga karaniwang kakayahang Unix na pinagsasama ng backend ng Linux at macOS: pag-urong muli ng system call, mga address at opyon ng socket, Unix domain sockets, tawag sa filesystem, at pagmamapa ng signal. Ang mga exclusive sa Linux na topolohiya probing, signal engine, batch directory scanning, process spawning, at file monitoring ay ibinigay ng [hio_linux_sys](https://docs.rs/hio_linux_sys); ang shared memory mapping at ang portable na bahagi ng environment encoding ng child process ay nananatong dito; ang blocking file pool at generic na file contract ay ibinigay ng [hio_fsblock](https://docs.rs/hio_fsblock).

Ang readiness loop ng dalawang system backend ay magkakaiba, ngunit ang mga base-level system call ay halos magkapareho. Pinapalagay ang mga code na ito sa isang lugar; ang bawat backend ay pinapanatili lamang ang sariling completion mechanism, at ang mga pagkakaiba sa kernel adaptation ay ipinapakita nang magkakaroon sa `cfg` branches.

## Pangunahing Katangian

- Isang beses na pag-encode ng socket address: ang `SockAddrBuf` ay sumusuporta nang sabay sa fixed-length address ng Linux at `sin_len` prefix ng Darwin; ginagamit nang sabay sa bind, connect, accept, at paghahanap ng pangalan.
- Binura ang tatlong kopya ng Unix domain socket: ang `SockAddrUn`, `bind_fd`, at `reclaim_stale` ang mag-uunify ng pagtatratar sa file path, abstraktong namespace ng Linux, at deteksyon ng natitirang socket.
- Unified na pagmamapa ng signal: ang conversion ng POSIX signal number at `SignalKind` ay isang kopya lamang ang pinangangasiwan. Ang `sigaction` handler, wake descriptor slots, at process-level registry ng Linux ay dala ng hio_linux_sys; ang `kqueue` ng macOS ay pinanatili ang sariling install at delivery mechanism.
- Portable na shared memory: ang `PosixShm` ang mag-uunify ng `MAP_SHARED` mapping, backup object length validation, descriptor adoption at paglalabas, habang ang paraan ng paglikha ay nanatiling ibinigay ng bawat backend.
- Pundasyon ng child process: ang `encode_env_pair` / `build_envp` ay nagtatapos ng environment encoding bago ang fork o `posix_spawn`; ang `proc_kill` ang mag-a-deliver nang magkakaroon ng standard na signal.
- Weak hook registry: ginagamit ng `AuxList` ang `WeakHookList` ng [hio_slab](https://docs.rs/hio_slab) upang i-imbak ang drain hooks; bawat cycle, pinapa-angki ang mga buhay na hook papuntang `Rc` at ibinibigay sa caller; ang callback ay tumatagos pagkatapos ng pagkaubos ng borrow, maaaring mag-ulo-ulit na loop, at ang mga patay na hook ay pinuputol sa iisang drain.

## Pagpapaksa ng mga Feature

| Pangalan ng Feature | Kasamang Binubuksan | Bagong Kakayahan |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Default na walang feature | Wala | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec` |
| `net` | Wala | `SockAddrBuf`, `sock_name`, integer socket options, non-blocking setup, listening helpers, at explicit `sock_fionread` |
| `tcp` | `net` | `iov_dst` at `class_for_hint` |
| `udp` | `net` | Datagram traffic class receive option |
| `uds` | `net` | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale` |
| `fs` | Wala | POSIX open/sync/fallocate/advice/lock/link helpers |
| `signal` | Wala | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind` |
| `shm` | Wala | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd` |
| `proc` | Wala | `encode_env_pair`, `build_envp`, `proc_kill` |

Ang non-Unix target ay hindi sinusunod ang alinmang module; ang crate ay maa pang mag-build nang tama, upang madaling i-slice ang buong workspace check.

## Pagkakamit ng mga File

- `src/lib.rs`: organisasyon ng module at feature gating.
- `src/err.rs`: pagkuha ng error, signal interruption retry, at pagbuo ng invalid parameter.
- `src/aux.rs`: auxiliary completion hook registry `AuxList` (base: `hio_slab::WeakHookList`) at pagbawi ng wake list.
- `src/guard.rs`: raw descriptor helpers `check_raw_fd` at `set_cloexec`.
- `src/net.rs`: socket address, name lookup, integer options, at receive/send size classification.
- `src/uds.rs`: Unix domain socket address, open, bind, at pagbawi ng stale file.
- `src/fs.rs`: POSIX file at directory system call helpers.
- `src/signal.rs`: POSIX signal number at signal kind mapping, ginagamit ng bawat backend at hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED` mapping at shared memory descriptor adoption.
- `src/proc.rs`: child process environment encoding at signal delivery.

## Paggamit at Interface

Ang mga sumusunod na halimbawa ay kailangan ng `net` feature:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Isang beses na pag-encode ng IPv4 at IPv6 address; ginagamit nang sabay sa bind, connect, accept ang iisang buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Kapag na-interrupt ng signal ang system call, iuulit; ang ibang error ay ibinabalik pa rin.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Tinatanggihan ang na-close na descriptor upang maiwasan na pasahin ang -1 sa kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Socket Address

Ang `SockAddrBuf` ay nakatutumba sa fixed-length address ng Linux at `sin_len` prefix ng Darwin; ang `from_addr`, `as_ptr`, `addr_len`, at `to_addr` ay saklaw ng bind, connect, accept, at paghahanap ng pangalan.

### Pag-urong Muli ng System Call

Ang `retry_eintr` ay iuulit ang closure kapag naibalik ang `EINTR`; ang `retry_eintr_size` ay kumakatawan sa mga system call na nagbabalik ng `isize`; ang ibang error ay agad na ibinabalik bilang `IoError`; ang `interrupted` at `would_block` ay ginagamit upang maibigay ang pagkakaiba sa pag-urong at readiness.

### Descriptor Helpers

Ang `check_raw_fd` ay tinatanggi ang na-close na descriptor bago ito ipasa sa kernel; ang `set_cloexec` ay nananatong ang descriptor bilang close-on-exec.

### Weak Hook Registry

Ginagamit ng `AuxList` ang `Weak<dyn AuxDrain>` upang i-register ang drain hooks; ang `register` ay nag-aangki, ang `reclaim_idle` ay nagtitingin sa capacity at pinuputol ang mga patay na item, at ang `has_idle_capacity` ay ginagamit ng event loop upang maalam kung kailangan ng drain.
