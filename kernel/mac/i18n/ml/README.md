# hio_mac

hio runtime-ന്റെ macOS ബേക്കെൻ്റ്, `kqueue`-യുടെ `kevent64` ഇൻടർഫേസിനെ നേരിട്ട് അടിസ്ഥാനമാക്കി തയ്യാറാക്കിയതാണ്; ഏക-കോർ എക്സ്‌ക്യൂഷൻ ലൂപ്പിന് ടോപ്പോളജിയും സർവീസ്‌ക്വാളിറ്റി മാനേജ്മെന്റും, ഥ്രെഡുകൾക്കിടയിലുള്ള ജാഗ്രതപ്പെടുത്തലും, സോക്കറ്റുകൾക്കായുള്ള റെഡി കാഷെയും, TCP, UDP, Unix ഡോമൻ സോക്കറ്റുകളും, ആവശ്യം പെരുമ്പോൾ ഓട്ടു ചെയ്യുന്ന ഫയൽ പൂലും നൽകുന്നു.

macOS-ൽ `eventfd` ഇല്ല, സോക്കറ്റുകൾക്ക് അസിൻക്രോണസ് സബ്മിഷൻ നടത്താനും കഴിയില്ല. `hio_mac` ഒരു `kqueue` ഡിസ്ക്രിപ്റ്ററിന് മുകളിൽ ലൂപ്പ് ഏച്ചുമാക്കുന്നു; സബ്മിറ്റ്, ഹാർവസ്റ്റ്, ജാഗ്രതപ്പെടുത്തൽ എന്നിവ ഒരേ പാതയിലേക്ക് ചേരുന്നു; സാധാരണ ഫയലുകൾ `kqueue`-ലൂടെ ഡ്രൈവ് ചെയ്യാൻ കഴിയില്ല, അവ ആവശ്യം പെരുമ്പോൾ ഓട്ടു ചെയ്യുന്ന ഫയൽ പൂൾ ഥ്രെഡുകൾക്കു കൈമാറുന്നു.

## പ്രധാന ഫീച്ചറുകൾ

- Single-descriptor event loop: submit, harvest, wakeup എന്നിവ ഒരേ `kqueue` shared; changes 128-ൽ batches ആയി kernel-ലേക്ക് hand off ചെയ്ത് `EV_ERROR` receipts വായിക്കുന്നു; event batch limit-വും 128 തന്നെ.
- എഡ്ജ്-ട്രിഗ്ഗർഡ് റെഡിനസ്: ആദ്യം അഭ്യാസിക്കുമ്പോൾ `EVFILT_READ` ഉം `EVFILT_WRITE` (അഥവാ `EV_CLEAR`) ഉം പാരിതംപോക്ക് താൽക്കാലികമായി സൂക്ഷിക്കുന്നു, അടുത്ത `submit_wait` റൗണ്ടിലായി ബാച്ചായി റെജിസ്റ്റർ ചെയ്യുന്നു; സ്റ്റെഡി-സ്റ്റേറ്റ് റിസീവ്/സെന്റ് അതിനു ശേഷം മാറ്റങ്ങൾ സബ്മിറ്റ് ചെയ്യുന്നില്ല; ഹാൻഡിൽ പാക്കിംഗ് ഷെയർഡ് എഞ്ചിൻ്റെ `hio_reactor::Sock` ഉപയോഗിക്കുന്നു, `Rc<SockReady>` ഏക-കോർ കാഷേയിലേക്ക് നേരിട്ട് ബന്ധപ്പെടുന്നു, ഹോട്ട് പാത്ത് ലോക്ക്‌മുക്തമാണ്. സബ്മിഷൻ വിജയമായാൽ, ഉപയോഗിച്ച മുൻഭാഗം അനുസരിച്ച് നേരിട്ട് `set_registered(true)` എഴുതുന്നു, `udata` ഡികോഡ് ചെയ്യാനോ പട്ടികയിൽ തിരയാനോ വേണ്ടി ഇല്ല; ജോഡി ഫിൽട്ടർ്റെ ടാഗിംഗ് overhead മാറ്റത്തിന്റെ നീളവുമായി ബന്ധമില്ല; ഉപയോഗിച്ച മുൻഭാഗം `change_head` കർസർ വഴി മുന്നോട്ട് പോകുന്നു, വാൽ സഞ്ചരിക്കുന്നില്ല. മുൻഭാഗം ജോഡിക്ക് മധ്യത്ത് കട്ടിപ്പെടുത്തിയാൽ ആ ജോഡി പെൻഡിംഗ് ആയി തുടരുകയും ഉപയോഗിച്ച എണ്ണം മാത്രം കുറയ്ക്കുകയും ചെയ്യുന്നു; സോക്കറ്റ് റിലീസ് ചെയ്യുമ്പോൾ അതിന്റെ മാറ്റങ്ങൾക്ക് ടമ്പ്‌സ്റ്റോൺ ഇടുകയും അനുരൂപമായ പെൻഡിംഗ് ഐറ്റങ്ങൾ ഒഴിവാക്കുകയും ചെയ്യുന്നു, വാൽ അടുത്ത സബ്മിഷനിൽ ഒരുമിച്ച് സമ്പിക്കപ്പെടുന്നു, ഓരോ സോക്കറ്റിനും ശേഷമുള്ള ഇൻഡക്സ് പുനഃക്രമീകരിക്കുന്നില്ല.
- പാർട്ടീഷൻഡ് ഡിലേയ്ഡ് റിലീസ്: ഒരു ലൂപ്പ് ഉപയോഗിക്കുമ്പോൾ ഡിസ്ക്രിപ്റ്റർ അടയ്ക്കപ്പെടുമ്പോൾ, റിലീസ് ഐറ്റങ്ങൾ അവയുടെ ഉള്ളടക്ക ലൂപ്പ് അനുസരിച്ച് ഗ്രൂപ്പ് ചെയ്ത് ക്യൂവിലേക്ക് ചേർക്കുന്നു; ഓരോ റൗണ്ടിലും ഈ ലൂപ്പിന്റെ ഗ്രൂപ്പ് മാത്രം എടുക്കുന്നു, മറ്റ് ലൂപ്പുകളുടെ റിലീസ്-കഴിവുള്ള ഐറ്റങ്ങൾ സ്കാനിൽ പങ്കെടുക്കുന്നില്ല; അലിപ്പിച്ചിട്ടുള്ള ലൂപ്പുകളുടെ ഗ്രൂപ്പുകൾ കേണൽ പൂർത്തിയാകുന്നതുവരെ ഈ ഥ്രെഡ് ഒറ്റയ്ക്ക് റിലീസ് ചെയ്യുന്നു.
- ബേസ് പേജ് ഏലിൻമെന്റ് അഡാപ്റ്റേഷൻ: `getattrlistbulk` ബാച്ച് ബഫർ `hio_buf::page_byte()` അനുസരിച്ച് മുകളിലേക്ക് റൗൻഡ് ചെയ്യുന്നു; `statfs` ബ്ലോക്ക് സൈസ് റിപ്പോർട്ട് ചെയ്യാದപ്പോൾ വോൾ വിവരങ്ങൾ ബേസ് പേജിലേക്ക് ഫോൾബാക്ക് ചെയ്യുന്നു; `F_PREALLOCATE` ഇടവേവൽ `hio_buf::io_align()` (4 KiB-ൽ കിടിലേതായ ബേസ് പേജ്) അനുസരിച്ച് പുറത്തേക്ക് റൗൻഡ് ചെയ്യുന്നു, 4 KiB എന്നത് Apple Silicon പേജ് സൈസായി കണക്കാക്കുന്നില്ല.
- Cross-thread wakeup: `MacWake` shared awake flag-ും registered `EVFILT_USER` ഉം hold ചെയ്യുന്നു; target loop running ആണെങ്കിൽ flag മാറ്റം മാത്രം; target sleeping or about to sleep ആകുമ്പോൾ `NOTE_TRIGGER` ഉപയോഗിച്ച് kernel-ലേക്ക് enter ചെയ്യുന്നു.
- സർവീസ്‌ക്വാളിറ്റി പ്ലേസ്മെന്റ്: `MacTopo` `hw.perflevel*`-ൽ നിന്ന് പെർഫോർമൻസ് കോറുകളും എഫീഷൻസി കോറുകളും പാര്സ് ചെയ്യുന്നു; പ്ലേസുമ്പോൾ `pthread` സർവീസ്‌ക്വാളിറ്റി ക്ലാസ് സെറ്റ് ചെയ്യുന്നു, Mach കാഷേ ഏഫിനിറ്റി ഹിന്റ് സഹായമായി ചേർക്കുന്നു; ഇവന്റ് ലൂപ്പ് `QOS_CLASS_USER_INTERACTIVE` എടുക്കുന്നു, ബ്ലോക്കിംഗ് വർക്കർ ഥ്രെഡുകൾ `background_worker_init` വഴി `QOS_CLASS_UTILITY` എടുക്കാം; കേണൽ നിരാകരിച്ചാൽ ഇൻഹേരിറ്റഡ് ക്ലാസ് മാത്രം കൈക്കോരുന്നു; ഡിസ്ക് പൂളിന്റെ worker ക്ലാസ് `hio_fsblock` സ്വയം ഡിറ്റെക്ട് ചെയ്യുന്നു.
- ഓപ്ഷണൽ ഡിസ്ക് പൂൾ: `hio_fsblock::FsPool` ആദ്യ ഫയൽ ഓപറേഷൻ സമയം ഓട്ടു ചെയ്യുന്നു, വർക്കർ ഥ്രെഡുകൾ `QOS_CLASS_USER_INITIATED`-ൽ പെർഫോർമൻസ് കോറുകളിൽ താമസിക്കുന്നു, സിംക്രണസ് സ്പോക്കുകൾക്ക് ക്രോസ്-ക്ലസ്റ്റർ വേക്-ഓഫ് ഡിലേ സഹിക്കുന്നത് ഒഴിവാക്കുന്നു; കോറും വർക്കർ ഥ്രെഡും 128 ബൈറ്റ് ഏലൈൻഡ് സിംഗിൾ-പ്രൊഡ്യൂസർ സിംഗിൾ-കൺസ്യൂമർ റിംഗുകളിലൂടെ കമ്മ്യൂണിക്കേറ്റ് ചെയ്യുന്നു; റിംഗ് സോക്കുകൾ ഒരു കാഷ് ലൈനിൽ പരിമിതപ്പെടുത്തുന്നു (`FsOp` ≤ 48 ബൈറ്റ്, `SubJob` ഉം `DoneJob` ≤ 64 ബൈറ്റ്); ഐഡിളാക്കിയ `OpenPath` ഉം `IovSet` ബോക്സുകൾ പൂളിലേക്ക് തിരിച്ചുപയോഗിക്കുന്നു.
- സിംക്രണസ് ഡിസ്ട്രക്ഷൻ: `MacFile` ഉം `MacSock`-ഉം `Drop`-ൽ ഡെഫോൾട്ട് `file_drop` / `sock_drop` വഴി കാളിംഗ് ത്രേഡിൽ ഡിസ്ക്രിപ്റ്ററുകളും റെഡിനസ് റെജിസ്ട്രേഷനുകളും നേരിട്ട് റിലീസ് ചെയ്യുന്നു; ടാസ്കുകൾ അലോക്കേറ്റ് ചെയ്യില്ല, ലൂപ്പ് പ്രവർത്തിക്കണമെന്ന ആശ്രയ്യത ഇല്ല.
- Orthogonal feature slices: `net`, `tcp`, `udp`, `uds`, `fs` individually gated; on-demand corresponding primitives introduce ചെയ്യുന്നു.

## Feature gates

| ഫീച്ചർ പേര്   | ഒപ്പം ഏക്ടീവ് | പുതിയ സവിശേഷതകൾ                                                                                       |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| ഡിഫോൾട്ട് ഖലി ഫീച്ചർ | ഇല്ല       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | ഇല്ല       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `hio_reactor` ഷെയർഡ് റെഡി ടേബിൾ                    |
| `tcp`      | `net`    | `TcpDriver` ഇംപ്ലിമെന്റേഷൻ、`connectx` കോൺക്ഷൻ സ്ഥാപനം、വെക്ടർ റിസീവ്/സെൻഡ്、`kevent64_s::data` അനുസരിച്ച് മാനേജ് ചെയ്ത റിസീവ് പാക്കറ്റുകൾ |
| `udp`      | `net`    | `UdpDriver` ഇംപ്ലിമെന്റേഷൻ、64 പാക്കറ്റ് ബാച്ച് റിസീവ്/സെൻഡ്、ECN റിസീവ്/സെൻഡ്、കോൺക്ട്ഡ് സോക്കറ്റിന്റെ ഡസ്റ്റിനേഷൻ പരിശോധന |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS` മൾട്ടി-ഹാൻഡിൾ അറ്റോമിക് പാസ്）                    |
| `fs`       | ഇല്ല       | `MacFile`, `hio_fsblock`-യുടെ `FsOp`/`FsPool`, പൂർണ്ണ അസിൻക്രോണസ് ഫയലുകളും `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | ഇല്ല  | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/പൈപ്പ്） ഉം `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | ഇല്ല  | `ShmDriver` ഉം `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | ഇല്ല  | `ProcSpawnDriver`（`posix_spawnp` വൈറ്റ്‌ലിസ്റ്റ് ഇൻഹെറിച്ചൻസ്、`Suspend`/`Resume`/`Kill`）          |
| `tty`      | ഇല്ല  | `TtyDriver` ഉം `MacRawGuard`                                                                         |
| `signal`   | ഇല്ല  | `SignalDriver` ഉം `MacSignal`（`EVFILT_SIGNAL`）                                                     |

`fs` ഉം `tcp` ഉം both enabled ആകുമ്പോൾ, `MacDriver` extra `SendFileDriver` implement ചെയ്യുന്നു; Darwin `sendfile` ഉപയോഗിച്ച് file ranges socket-ലേക്ക് send ചെയ്യുന്നു.

## File layout

- `src/lib.rs`: module organization, feature gates, crate root public exports.
- `src/tune.rs`: പ്ലാറ്റ്ഫോം-പരമാവധി പ്യൂർ ഡെഡക്ഷൻ: സർവീസ്‌ക്വാളിറ്റി ക്ലാസ് മേപ്പിംഗ്, കാത്തിരിപ്പ് ടൈംഔട്ട് ടിക്ക് അനുസരിച്ച് റൗൻഡിംഗ്, `io_align` ഇടവേവൽ റൗൻഡിംഗ് ഉം ഡിറ്റക്ഷൻ ഫോൾബാക്കും; Darwin-വേർലായ് ഹോസ്റ്റുകളിൽ യൂണിറ്റ് ടെസ്റ്റ് ചെയ്യാവുന്നതാണ്.
- `src/topo.rs`: `MacTopo` ടോപ്പോളജി പാഴിംഗും സർവീസ്‌ക്വാളിറ്റി പ്ലേസ്മെന്റും, ബേസ് പേജ് ഉം ലോ ബാറ്ററി ഡിറ്റക്ഷനും, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: shared awake flag & `EVFILT_USER` wakeup impl `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` ഉം `kevent64` ഇവന്റ് ലൂപ്പും, ഷെയർഡ് റെഡി സ്റ്റേറ്റ് `ReactorInner`; പാരിതംപോക്ക് ലിസ്റ്റ് `change_head` കർസറും ടമ്പ്‌സ്റ്റോൺ ടാഗുകളും ഉപയോഗിച്ച് ഓരോ സോക്കറ്റിന്റെയും സഞ്ചാരം ഒഴിവാക്കുന്നു, ആക്സിലി ഡ്രെൻ റെജിസ്ട്രേഷൻ `hio_posix::aux` വീണ്ടും ഉപയോഗിക്കുന്നു.
- `src/watch.rs`: ഡയറക്ടറി, പ്രോസസ് ഔട്ട്, ബേർ ഡിസ്ക്രിപ്റ്റർ ഓബ്സർവേഷൻ എന്നിവയ്ക്കായുള്ള `WatchDriver` ഇംപ്ലിമെന്റേഷൻ; സോട്ട് ടേബിൾ `hio_slab::GenSlab` വീണ്ടും ഉപയോഗിക്കുന്നു, ഓബ്സർവേഷൻ ടോക്കൺ ഉയർന്ന ബിറ്റുകളിലെ watch ടാഗ് സൂക്ഷിക്കുന്നു.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` ഇംപ്ലിമെന്റേഷൻ, കൂടാതെ `NetDriver` / `NetStdDriver` ഷെയർഡ് എഞ്ചിനിലേക്ക് ഫോർവേഡ് ചെയ്യുന്നു.
- `src/tcp.rs`: `TcpDriver` ഫോർവേഡിംഗ്, `connectx` കണക്ഷൻ, `sendfile` ഉം `StreamVecHost`-ന്റെ `writev` ഡിസ്‌പേർഡ് സെന്റ്.
- `src/udp.rs`: `UdpDriver` ഫോർവേഡിംഗ് ഉം `UdpBatchHost`-ന്റെ `recvmsg_x`/`sendmsg_x` ബാച്ച് പ്രോസസിംഗും ഓരോ പാക്കറ്റിലേക്കുമുള്ള ഫോൾബാക്കും.
- `src/uds.rs`: `UdsDriver` ഫോർവേഡിംഗ്; Unix ഡോമൻ ആഡ്രസുകൾ, ബൈൻഡിംഗ്, സ്റ്റാൽഡ് പാത്ത് റീക്ലേമേഷൻ ഷെയർഡ് എഞ്ചിൻ ഉം `hio_posix::uds` ഉം നൽകുന്നു.
- `src/fs.rs`: ഓപേക് `MacFile` ഹാൻഡിൾ, `FsBlockHost` ബൈൻഡിംഗ്, `FsDriver` ഉം `SendFileDriver` ഫോർവേഡിംഗ്; `file_alloc` ഡിസ്ക് പൂളിന് കൈമാറുന്നതിന് മുമ്പ് ഇടവേവൽ `io_align` അനുസരിച്ച് റൗൻഡ് ചെയ്യുന്നു; ഡിസ്ക് പൂൾ ഉം ജനറൽ ഫയൽ ഓപറേഷനുകളും `hio_fsblock`-ൽ നിന്ന് വരുന്നു, POSIX ഫയൽ ഹെൽപ്പർ `hio_posix`-ൽ നിന്ന്.
- `src/fs_bulk.rs`: `FsBulkDirDriver`-ന്റെ `getattrlistbulk` ബാച്ച് സ്കാൻ ഉം വോൾ വിവരം വായിക്കലും; ബാച്ച് ബഫർ ബേസ് പേജ് അനുസരിച്ച് മുകളിലേക്ക് റൗൻഡ് ചെയ്യുന്നു.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` മൗണ്ട് ടേബിൾ സ്നാപ്പ്ഷോട്ട് ഉം ഡിഫ് മേജ് ( `hio_trait::diff_mount_li` വീണ്ടും ഉപയോഗിക്കുന്നു; ശേഷിക്കുന്നതും മൊത്തം കേപ്പാസിറ്റി മാറ്റങ്ങളും റീ-മൗണ്ടായി കണക്കാക്കുന്നില്ല); ഹാൻഡിൽ സോട്ടുകൾ `hio_slab::GenSlab` വീണ്ടും ഉപയോഗിക്കുന്നു, വോൾ ബ്ലോക്ക് സൈസ് ലഭ്യമല്ലെങ്കിൽ `hio_buf::page_byte()`-ലേക്ക് ഫോൾബാക്ക് ചെയ്യുന്നു.
- `examples/wake_cancel.rs`: cross-thread wakeup, aux drain, staged submit & idle reclaim demo.

## Usage & interface

താഴെ പറയുന്ന fully runnable example `examples/wake_cancel.rs`-ന് corresponding:

```rust
//! ഏക macOS ഇവന്റ് ലൂപ്പിൽ ഥ്രെഡുകൾക്കിടയിലുള്ള ജാഗ്രതപ്പെടുത്തൽ, ആക്സിലി ഡ്രെൻ, പാരിതംപോക്ക് സബ്മിഷൻ.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// ഡെമോ സെൻഡറിന് റൺ ചെയ്യാനുളള സമയം അനുവദിക്കുന്നു.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// സെൻഡറിന്റെ രണ്ട് വേക്കുകളിടയിലുള്ള ഇടവേവൽ.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// ഡെമോ അവസാനിപ്പിക്കാനുള്ള ഹ്രസ്വ കാത്തിരിപ്പ് പരിധി.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// പ്രൊഡ്യൂസർ ഓരോ വേക്കിലും തള്ളിവിടുന്ന എൻട്രി എണ്ണം.
  const ITEM_CNT: usize = 3;

  /// ലൂപ്പ് ഓരോ കാത്തിരിപ്പിന് മുമ്പും ശേഷവും ഡ്രെയ്ൻ ചെയ്യുന്ന ആക്സിലി സോഴ്സുകൾ.
  struct DrainHook {
    /// പ്രൊഡ്യൂസർ തള്ളിവിട്ടെങ്കിലും ലൂപ്പ് ഇതുവരെ റിലീസ് ചെയ്യാത്ത എൻട്രി എണ്ണം.
    pending: Arc<AtomicUsize>,
    /// ഈ ഹുക്ക് ലൂപ്പിന്റെ ലൈഫ്‌സിൽ അകത്ത് റിലീസ് ചെയ്ത എൻട്രി എണ്ണം.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// ഡെമോ റൺ ചെയ്യുക.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS-ൽ ഥ്രെഡ് id ഫിക്സ് ചെയ്യാൻ കഴിയില്ല; പ്ലേസുമ്പോൾ തിരഞ്ഞെടുത്ത കോറിന്റെ സർവീസ്‌ക്വാളിറ്റി ക്ലാസ് ആവശ്യപ്പെടുകയും,
    // അതിനൊപ്പം Mach കാഷേ ഏഫിനിറ്റി ഹിന്റ് ചേർക്കുകയും ചെയ്യുന്നു.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // ലൂപ്പ് ദുർബല റഫറൻസ് മാത്രം മായിക്കുന്നു; സോഴ്സ് സ്വന്തം ലൈഫ്‌സിൽ സ്വയം മാനage ചെയ്യുന്നു.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // സാധാരണ ഓപറേറ്റിംഗ് സിസ്റ്റം ഥ്രെഡുകൾ ലൂപ്പ് മായിക്കുന്നില്ല; അതിനാൽ വേക്ക് കൗണ്ട് ഉയർത്തുകയും,
    // ആക്സിലി ഡ്രെനിന് പ്രവൃത്തി തള്ളിവിടുകയും ചെയ്യുന്നു.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // ലൂപ്പ് ഐഡിളിലേക്ക് റീസെറ്റ് ചെയ്യുന്നതിന് മുമ്പ് എത്തിയ വേക്കുകൾ, അടുത്ത റൗണ്ടിനെ കേണൽ ഇവന്റുകൾ ഇല്ലാത്ത
    // നോൺ-ബ്ലോക്കിംഗ് സ്കാനിലേക്ക് മാത്രമാക്കുന്നു; അതിനാൽ യഥാർത്ഥ വേക്ക് ഇവന്റ് ഹാർവസ്റ്റ് ചെയ്യുന്നതുവരെ സെൻഡർ തുടർച്ചയായി വേക്ക് ചെയ്യുന്നു.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // ബേസിക് ബിൽഡിൽ കേണൽ മാറ്റങ്ങളൊന്നും പാരിതംപോക്ക് സൂക്ഷിക്കുന്നില്ല; അതിനാൽ ഫ്ലാഷിൽ എന്തും സബ്മിറ്റ് ചെയ്യുന്നില്ല.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    /// ബൗണ്ടഡ് വെയിറ്റ് പൂർത്തിയാകാതിരിക്കെക്കൂടി ടൈമർ എക്സ്പയർ ആകുമ്പോൾ തിരികെ വരുന്നു.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    /// ഐഡിൾ റീക്ലെയിം ഡ്രെയ്ൻ ചെയ്ത ബർസ്റ്റിൽ നിന്നും ബാക്കിയാക്കിയ ബഫറുകൾ റിലീസ് ചെയ്യുന്നു.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Base driver & cross-thread wakeup

- `MacPlatform` `Platform` ഇംപ്ലിമെന്റ് ചെയ്യുന്നു; `probe_topo` `MacTopo` തിരിച്ചുനൽകുന്നു; `new_driver` ഏഷ്യാത്ത് ഥ്രെഡുമായി ബന്ധപ്പെട്ട `Rc<MacDriver>` ഉം ഥ്രെഡുകൾക്കിടയിൽ പാസ്സ് ചെയ്യാവുന്ന `MacWake` ഉം സൃഷ്ടിക്കുന്നു, കൂടാതെ ഏഷ്യാത്ത് ഥ്രെഡ് `QOS_CLASS_USER_INTERACTIVE` ആക്കി വെയ്ക്കാൻ ശ്രമിക്കുന്നു. `MacDriver::new` സമവായം ഉപയോഗിക്കാം; `new_with_tick` കാത്തിരിപ്പ് ടിക്ക് നേരിട്ട് ഏറ്റുചേരുന്നു.
- `MacDriver` `IoDriver` ഇംപ്ലിമെന്റ് ചെയ്യുന്നു; `flush_submit`, `submit_wait`, `reclaim_idle`, `local_wake` നൽകുന്നു. `submit_wait(None)` പൂർത്തീകരണം, വേക്ക് അല്ലെങ്കിൽ സിഗ്നൽ വരുന്നതുവരെ കാത്തിരിക്കുന്നു; `Some(d)` കാത്തിരിപ്പിന്റെ നേരം പരിമിതമാക്കുന്നു; ടിക്ക് ഇൻസ്റ്റോൾ ചെയ്തതിന് ശേഷം നോൺ-സീറോ കാത്തിരിപ്പ് ആ ടിക്കിലേക്ക് മുകളിലേക്ക് റൗൻഡ് ചെയ്യുന്നു; ടിക്ക് ഇല്ലെങ്കിലോ സീറോ കാത്തിരിപ്പാണെങ്കിലോ കഴിഞ്ഞ നേരം അതേപടിയായിരിക്കും; `i32::MAX` സെക്കൻഡിനെക്കൂടി ടൈംഔട്ട് ട്രണ്ക്കേറ്റ് ചെയ്യപ്പെടുന്നു.
- `MacDriver`-ന് അന്തരം `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt`, `register_aux_drain`. `net` ഓണാക്കിയാൽ `ready_live_cnt`, `ready_seg_cnt` ലഭ്യമാണ്; `fs` ഓണാക്കിയാൽ `fs_pool_started` ഉം `fs_pool` ഉം ലഭ്യമാണ്.
- `AuxDrain::drain` current round-ൽ processed entries count return ചെയ്യുന്നു. `submit_wait` sleeping-െക്കും return-ലും registered sources drain ചെയ്യുന്നു; അതുകൊണ്ട് core thread push ചെയ്യുന്ന entries timer wait ചെയ്്യാനുള്ളതല്ല, other threads push ചെയ്യുന്ന entries wakeup-ലേക്ക് reach ചെയ്യുന്നു.
- `MacWake` `RemoteWake` implement ചെയ്യുന്നു; `wake` any thread-ൽ call ചെയ്യാം. Handle drop ചെയ്ത ശേഷം call no-op; target loop running ആണെങ്കിൽ shared flag set മാത്രം, target idle ആകുമ്പോൾ `EVFILT_USER` trigger ചെയ്യുന്നു.

### Topology probing & clock

- `MacTopo` `Topology` implement ചെയ്യുന്നു; `hw.nperflevels` ഉം `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` read ചെയ്യുന്നു; level zero-നെ performance cores, rest efficiency cores എന്നിങ്ങനെ label ചെയ്യുന്നു; tree ലഭ്യമല്ലെങ്കിൽ `hw.logicalcpu`, `hw.ncpu`, `hw.physicalcpu`-ലേക്ക് fallback.
- `pin_current` core type അനുസരിച്ച് `QOS_CLASS_USER_INTERACTIVE` or `QOS_CLASS_UTILITY` set ചെയ്യുന്നു; `thread_affinity_policy` ഉപയോഗിച്ച് cache affinity label write ചെയ്യുന്നു. `pin_verify` affinity policy read back ചെയ്യുന്നു; kernel query support ഇല്ലെങ്കിൽ current thread-ന്റെ QoS hint ഉപയോഗിക്കുന്നു.
- `probe_page_byte` ആദ്യം `hw.pagesize` വായിക്കുന്നു; പരാജയപ്പെട്ടാൽ `hio_buf::page_byte()`-ലേക്ക് ഫോൾബാക്ക്, പിന്നീട് 4 KiB; `probe_low_power` `HIO_LOW_POWER` മാത്രം വായിക്കുന്നു; അല്ലെങ്കിൽ `0` ആണെങ്കിൽ `false`; ഡിറ്റക്ഷൻ പരാജയപ്പെട്ടാൽ ബസ്റ്റ് പോളിംഗ് തെറ്റായി ഓണാക്കുന്നില്ല.
- `profile_env` ബേസ് പേജ്, ലോ പവർ, പ്രിസെറ്റ് എന്നിവ `ProfileEnv`-മായി കൂട്ടിച്ചേർക്കുന്നു; macOS-ൽ NUMA ഉം cgroup-ഉം ഇല്ല, രണ്ടും ഓഫ് ആയി തുടരുന്നു.
- `background_worker_init` നേരിട്ട് `hio_exec::BlockingCfg::with_worker_init`-ന് കൈമാറാം; `MacDriver` സൃഷ്ടിക്കുമ്പോൾ അതേ പ്രൈമറി ഉപയോഗിച്ച് ഏഷ്യാത്ത് ഥ്രെഡ് ഇന്ററാക്റ്റീവ് ക്ലാസിലേക്ക് സെറ്റ് ചെയ്യുന്നു. രണ്ടും `pthread_set_qos_class_np` ഉപയോഗിച്ച് ഏഷ്യാത്ത് ഥ്രെഡ് സെറ്റ് ചെയ്യുന്നു; പരാജയപ്പെട്ടാൽ ഇൻഹേരിറ്റഡ് ക്ലാസ് മാത്രം കൈക്കോരുന്നു.
- `MacClock` `Clock` implement ചെയ്യുന്നു; `now_ns` ഉം `mono_now_ns`-ഉം `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` read ചെയ്യുന്നു. Clock commpage-ൽ നിന്ന് provide ചെയ്യുന്നു, sampling system call-ലേക്ക് enter ചെയ്യാറില്ല, process lifetime-ൽ monotonic.
- `platform` module macOS builds-ൽ മാത്രം exists; `IS_NATIVE` always true.

### ഹാർഡ്വെയർ-അഡാപ്റ്റീവ് ഗേജുകൾ

- പേജ് സൈസ് `hw.pagesize`-നെ അടിസ്ഥാനമാക്കി നിർണ്ണയിക്കുന്നു; `io_align` `max(4 KiB, page_byte)` എടുക്കുന്നു; Apple Silicon-ന്റെ 16 KiB പേജ് അതിനാൽ ഡയറക്ട് I/O ബഫറുകളും ഫ്രീ-ആലോക്കേഷൻ ഇടവേവലുകളും ഒരേസമയം പരിമിതമാക്കുന്നു.
- ഇവന്റ് ലൂപ്പ് ഡെഫോൾട്ടിൽ കോളിംഗ് സൈഡിന്റെ എക്സ്‌ക്ലൂസീവ് കാത്തിരിപ്പ് സൂക്ഷിക്കുന്നു; `new_with_tick` വഴി നോൺ-സീറോ ടിക്ക് നൽകിയാൽ, ബൗണ്ടഡ് ടൈംഔട്ട് ആ ടിക്കിലേക്ക് മുകളിലേക്ക് റൗൻഡ് ചെയ്യുന്നു; സീറോ ടൈംഔട്ട് ഒരൊറ്റ നോൺ-ബ്ലോക്കിംഗ് സ്കാൻ മാത്രം ചെയ്യുന്നു.
- P/E കോറുകൾ `hw.perflevel*` വഴി നിർണ്ണയിക്കുന്നു; ലഭ്യമല്ലെങ്കിൽ എല്ലാം പെർഫോർമൻസ് കോറുകളിലേക്ക് ഫോൾബാക്ക് ചെയ്യുന്നു; ഇവന്റ് ലൂപ്പ് ഇന്ററാക്റ്റീവ് ക്ലാസ് എടുക്കുന്നു, ബ്ലോക്കിംഗ് ഥ്രെഡുകൾ യൂട്ടിലിറ്റി ക്ലാസ് ഇൻസ്റ്റോൾ ചെയ്യാം; സെറ്റ് ചെയ്യൽ റൺടൈംഡ് സഫെലി ഫെയിൽ ചെയ്യാം; ഇതിനകം കോർ-ബൗണ്ട് ആക്കിയ ഥ്രെഡുകൾ അവയുടെ കോർ ക്ലാസ് സൂക്ഷിക്കുന്നു.
- ലോ പവർ സ്റ്റാർട്ടർ `HIO_LOW_POWER` വഴി പ്രഖ്യാപിക്കുന്നു (ఖലി അല്ലെങ്കിൽ `0` അല്ലെങ്കിൽ ഓൺ); സെറ്റ് ചെയ്താൽ റൺടൈം `Interrupt` ഫോഴ്സ് ചെയ്ത് NAPI ഓഫ് ചെയ്യുന്നു; macOS ബേക്കെൻ്റ് ബാറ്ററി സ്റ്റാറ്റസ് സ്വയം കണക്കാക്കുന്നില്ല.

### General socket & buffer

`net` feature enable ചെയ്യാം.

- `UnboundSock` loop-ൽ adopt ചെയ്യാത്ത descriptor-നെ wrap ചെയ്യുന്നു; `AsRawFd` & `AsFd` implement; `domain`, `sock_type` ഉപയോഗിച്ച് protocol family & type view; core-കൾക്കിടയിൽ by-value move.
- `MacSock` loop-ൽ adopt ചെയ്ത socket; `raw_fd`, `domain`, `sock_type`, `AsRawFd` നൽകുന്നു. Cross-thread possible അല്ല; drop ചെയ്യുമ്പോൾ readiness slot return ചെയ്യുന്നു.
- `MacBufPool` ഉം `MacManagedBuf` ഉം യഥാക്രമം `hio_buf::ManagedBufPool` ഉം `ManagedBuf`-ഉം ആണ് ടൈപ്പ് അലിയാസുകൾ; മറ്റ് ബേക്കെൻ്റുകളുമായി ഒരേ ഇംപ്ലിമെന്റേഷൻ പങ്കിടുന്നു. പൂൾ `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt`, `mapped_byte_cnt` നൽകുന്നു; ബഫർ `len`, `cap`, `is_empty`, `class`, `as_slice` നൽകുന്നു, കൂടാതെ `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut`, `SetLen` ഇംപ്ലിമെന്റ് ചെയ്യുന്നു.
- `MacDriver` `NetDriver` ഇംപ്ലിമെന്റ് ചെയ്യുന്നു: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` എന്നിവയും ഡെഫോൾട്ട് `sock_drop`-ഉം നൽകുന്നു. പുതിയ ഡിസ്ക്രിപ്റ്ററുകൾ ഏകകൃതമായി നോൺ-ബ്ലോക്കിംഗ്, `FD_CLOEXEC`, `SO_NOSIGPIPE` ആക്കി സെറ്റ് ചെയ്യുന്നു; `SockCfg`-ൽ പ്രകാരം എഡ്രസ്സ് റീയൂസ്, `TCP_NODELAY`, I/O ബഫറുകൾ, `IPV6_V6ONLY` എന്നിവ അപ്ലൈ ചെയ്യുന്നു.
- Address encoding `sin_len` or `sin6_len`-ൽ write; decoding-ൽ length sufficient അല്ലെന്ന് confirm ചെയ്ത് address family & corresponding variant read ചെയ്യുന്നു.

### TCP transport & send file

- `tcp` feature enabled ആകുമ്പോൾ, `MacDriver` `TcpDriver` implement ചെയ്യുന്നു: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, `tcp_shutdown`.
- `tcp_connect_with` `connectx`-നെ prefer ചെയ്ത് first packet SYN-ലേക്ക് send; kernel reject ചെയ്യുമ്പോൾ regular `connect` + send-ലേക്ക് fallback. Async connect complete ആകുമ്പോൾ `SO_ERROR` ഉപയോഗിച്ച് success & rejection distinguish ചെയ്യുന്നു.
- Vector I/O `readv` & `writev` use; 16-ൽ കുറവ് `iovec` stack-ൽ, അതിലധികം heap-ലേക്ക് move & `IOV_MAX` limit. `tcp_send_zc` Darwin-ൽ zero-copy path ഇല്ല, `tcp_send`-ൽ equivalent.
- `tcp_recv_managed` readiness event-ൽ byte hint read; `FIONREAD` & `MSG_PEEK` ഉപയോഗിച്ച് verify; hint അനുസരിച്ച് minimum size pool block borrow; hint miss ചെയ്യുമ്പോൾ pool block return & re-sleep.
- `fs` ഉം `tcp`-ഉം ഒരേസമയം ഓണാക്കിയാൽ, `MacDriver::send_file_fd` ഉം `SendFileDriver::send_file_raw` ഉം `sendfile` ഉപയോഗിച്ച് ഫയൽ ഇടവേവലുകൾ നീക്കുന്നു. കേണൽ `EAGAIN` അല്ലെങ്കിൽ സിഗ്നൽ ഇന്ററപ്ഷൻ സമയം ഇതിനകം നീക്കിയ ബൈറ്റ് എണ്ണവും എഴുതുന്നു; ലൂപ്പ് അനുസരിച്ച് ഓഫ്സെറ്റ് നീക്കുന്നു; സീറോ-ലെൻത്ത് റിക്കസ്റ്റ് കോളിംഗിന് മുൻപേ തിരിച്ചുവരുന്നു; നോൺ-സ്റ്റ്രീം സോക്കറ്റുകൾക്ക് `InvalidInput` റിപ്പോർട്ട് ചെയ്യുന്നു.

### UDP batch & ECN

`udp` feature enable ചെയ്യാം.

- `MacDriver` `UdpDriver` implement; sync config (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single-packet & batch I/O (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- ഒരേ ബാച്ചിന്റെ പരിധി 64 ഡാറ്റാഗ്രാമുകൾ. `recvmsg_x` ഉം `sendmsg_x` ഉം ആദ്യമായുള്ള ഉപയോഗസമയം `dlsym(RTLD_DEFAULT, ...)` വഴി റെസോൾവ് ചെയ്ത് പ്രോസസ്-ലെവലിൽ കാഷ് ചെയ്യുന്നു; സിംബിൾ ഇല്ലെങ്കിലോ `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP` തിരിച്ചുനൽകിയാലോ ഓരോ പാക്കറ്റിലേക്കും `recvmsg` ഉം `sendmsg`-ലേക്കും ഫോൾബാക്ക് ചെയ്യുന്നു. ഡീബഗ് ബിൽഡിൽ `HIO_MAC_UDP_NO_MSG_X` സെറ്റ് ചെയ്താൽ ഫോൾബാക്ക് പാത്ത് ഫോഴ്സ് ചെയ്യാം; വേരിയബിൾ പ്രോസസ്-ലെവലിൽ ഒരിക്കൽ വായിക്കുന്നു.
- `udp_send_connected` ഉം `try_send_connected` ഉം കണക്टेഡ് സോക്കറ്റുകളിൽ ഡെസ്റ്റിനേഷൻ ആഡ്രസ് ഒഴിവാക്കുന്നു; XNU എക്സ്പ്ലിസിറ്റ് ആഡ്രസ് `EISCONN` കൊണ്ട് നിരസിക്കുന്നത് ഒഴിവാക്കുന്നു.
- `MsghdrX` XNU-യുടെ `struct msghdr_x` പ്രകാരം declared; compile-time assertions public `msghdr`-ന്റെ each field offset & overall size/alignment pin ചെയ്യുന്നു.
- Receiver `IP_RECVTOS` or `IPV6_RECVTCLASS` ഉപയോഗിച്ച് per-packet traffic class read, low 2 bits ECN codepoints; `set_tos_ecn` `IP_TOS` & `IPV6_TCLASS`-ൽ write.
- Connected socket batch send-ൽ `getpeername` ഉപയോഗിച്ച് peer read & per-packet compare; mismatch-ൽ `EISCONN` report, `sendmsg_x` connected fast path-ൽ destination silently ignore ചെയ്്യാതിരിക്കാൻ.
- `set_gro` request accept ചെയ്യുന്നു പക്ഷേ merging execute ചെയ്യാറില്ല; `gso_max_seg` 1 return; `udp_send_gso` each segment independent datagram ആയി batch call-ലേക്ക് send.

### Unix domain sockets

`uds` feature enable ചെയ്യാം.

- `MacDriver` `UdsDriver` implement; `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, `uds_shutdown` നൽകുന്നു.
- Path non-empty filesystem path ആകണം: first byte NUL abstract names reject; internal NUL & path + trailing NUL `sun_path` length-ൽ fit ചെയ്യാത്തത് error; encoding-ൽ `sun_len` write, length address family, path, trailing NUL cover ചെയ്യുന്നു.
- `uds_bind` `EADDRINUSE` receive ചെയ്യുമ്പോൾ datagram probe ഉപയോഗിച്ച് path-ലേക്ക് connect: socket file ആയി മാത്രം `ECONNREFUSED` return ചെയ്യുന്ന stale entries delete & retry; active listeners, regular files, directories, symlinks unchanged.

### ഓബ്സർവേഷൻ ഹാൻഡിളിന്റെ ഡിലേയ്ഡ് റിലീസ്

- ഡയറക്ടറി ഓബ്സർവേഷൻ ഉം മൗണ്ട് ഓബ്സർവേഷനും ഹാൻഡിളുകൾ ലൂപ്പ് സ്റ്റേറ്റ് ബോർരോ ചെയ്യുമ്പോൾ ഡിസ്ട്രോയ് ചെയ്യപ്പെടുന്നു; സോട്ടും ഡിസ്ക്രിപ്റ്ററും ഥ്രെഡ്-ലോക്കൽ ഡിലേ ഓ ക്യൂവിന് കൈമാറുന്നു; അടുത്ത `submit_wait` റൗണ്ടിൽ ക്ലോസ് ചെയ്യുന്നു; ഡിസ്ക്രിപ്റ്റർ `EV_DELETE` പൂർത്തിയാകുന്നത് വരെ ഓപ്പനായിരിക്കുന്നു, ഒരേ ഡിസ്ക്രിപ്റ്റർ സിംബിൾ വീണ്ടും ഉപയോഗിക്കുന്ന പുതിയ ഓബ്സർവേഷനുകൾ നീക്കപ്പെടുന്നത് ഒഴിവാക്കുന്നു.
- സോക്കറ്റ് റിലീസ് ക്യൂ ഖലികളായാൽ ദുർബല റഫറൻസ് ഡിഗ്രേഡേഷനും ഓൺനർ കോംപാരിസണും സ്കിപ്പ് ചെയ്യുന്നു; ഐഡിള് റൗണ്ടുകൾ ഈ overhead നൽകുന്നില്ല.

### File operations & disk pool

`fs` feature enable ചെയ്യാം.

- `MacFile` `raw_fd`, `AsRawFd`, `Debug` നൽകുന്നു. Descriptors `Rc<OwnedFd>`-ൽ store; in-flight operations own clones hold; future cancel & handle drop ചെയ്താലും last holder close ചെയ്യുന്നു.
- `hio_fsblock::FsPool` `MacDriver::fs_pool` ആവശ്യം പെരുമ്പോൾ ഓട്ടു ചെയ്യുന്നു. `submit` `FsFuture` തിരിച്ചുനൽകുന്നു; `submit_batch` ഇൻപുട്ട് ക്രമത്തിൽ ത്രെഷ് ചെയ്ത `Vec<FsFuture<R>>` തിരിച്ചുനൽകുന്നു; ഔട്ട്പുട്ട് `(FsOutcome, R)` ആണ്; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt`, `worker_qos` നിരീക്ഷണത്തിന് ഉപയോഗിക്കുന്നു.
- `FsOp` `nop`, `callback`, & caller-ന് descriptor & buffer alive confirm ചെയ്്യാൻ വേണ്ട unsafe constructors `read_at`, `write_at`. Future early drop ചെയ്യുമ്പോൾ ring slot cancel flag short-circuit; abandoned payload slot-ൽ park, core thread drain complete events-ൽ release.
- Core & worker threads-ക്കിടയിൽ two 256-slot SPSC rings; two indexes each 128-byte cache line hold; worker thread sleep-െക്കും & core thread knock-െക്കും `SeqCst` fence execute, ARM64-ൽ store/load reorder-ൽ wakeup loss prevent. Worker threads operation panic capture & error completion publish, ring slot permanent loss prevent.
- `MacDriver` `FsDriver` ഇംപ്ലിമെന്റ് ചെയ്യുന്നു: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ഡെഫോൾട്ട് `file_drop`, കൂടാതെ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin-ൽ `O_DIRECT` ഇല്ല; `Cap::direct_io` സത്യമാണ്; ഓപ്പൻ സമയം `F_NOCACHE` ഉപയോഗിച്ച് ആ ഡിസ്ക്രിപ്റ്ററിന്റെ യൂണിഫൈഡ് ബഫർ കാഷ് ഓഫ് ചെയ്യുന്നു, ഹിന്റ് നിരസിച്ചാൽ ഓപ്പൻ ഫെയിൽ ചെയ്യും; `no_cache` ക്യാഷ് ഓഫ് ചെയ്യാൻ ശ്രമിക്കുന്നു. സാധാരണ റീഡ്/വൈറ്റ് യഥാക്രമം `pread` ഉം `pwrite` ഉം വർക്കർ ഥ്രെഡുകൾക്ക് കൈമാറുന്നു; ഒരേ സമയത്തെ നേരം `i32::MAX`-ിനേക്കാൾ കൂടുതലല്ല; `O_APPEND` ഉള്ള ഹാൻഡിളുകൾക്ക് `write` ഉപയോഗിക്കുന്നു, കാരണം XNU `pwrite`-ൽ അപ്പെൻഡ് സെമാന്തിക്സ് നഷ്ടപ്പെടുത്തുന്നു.
- `file_sync`-ൽ `SyncMode::Data` & `SyncMode::Barrier` `F_BARRIERFSYNC` use; `SyncMode::Full` `F_FULLFSYNC` use; volume support ഇല്ലെങ്കിൽ `fsync`-ലേക്ക് fallback. `fs_sync_dir` `O_DIRECTORY` ഉപയോഗിച്ച് directory open & `F_FULLFSYNC` execute.
- `file_alloc` ആദ്യം `[off, off + len)` `io_align` അനുസരിച്ച് പുറത്തേക്ക് റൗൻഡ് ചെയ്യുന്നു, പിന്നെ `F_PREALLOCATE` ഉം `F_PEOFPOSMODE` ഉം ഉപയോഗിച്ച് ടാർഗെറ്റ് എൻഡിൽ വരെ റിസേർവ് ചെയ്യുന്നു; ആദ്യം കൗന്റിഗ്യൂസസിറ്റി ആവശ്യപ്പെടുന്നു, പരാജയപ്പെട്ടാൽ കൗന്റിഗ്യൂസസിറ്റി ഒഴിവാക്കി വീണ്ടും ശ്രമിക്കുന്നു; റൗണ്ടിംഗ് `i64::MAX`-ിനെ കടന്നാൽ ഓരിജിനൽ ഇടവേവൽ റേഞ്ച് ചെക്കിന് കൈമാറുന്നു; യഥാർത്ഥത്തിൽ ഔട്ട്-ഓഫ്-റേഞ്ച് ആയ റിക്കസ്റ്റ് ഇൻവലിഡ് ഇൻപുട്ട് തിരിച്ചുനൽകുന്നു; ഓവർഫ്ലോ സംഭവിക്കുന്നില്ല.
- `F_NOCACHE` വഴി ഓപ്പൻ ചെയ്ത ഡിസ്ക്രിപ്റ്റർ യൂണിഫൈഡ് കാഷ് വഴി പോകുന്നില്ല; റീഡ്/വൈറ്റ് ബഫറുകളും ഫയൽ ഇടവേവലുകളും `io_align` ബൗണ്ടറിൽ ആയിരിക്കണം; ബഫർ സൈഡ് `hio_buf::AlignedBuf` ഉറപ്പുവരുത്തുന്നു; `file_advise` `F_RDAHEAD` ഉപയോഗിച്ച് സീക്വൻഷ്യൽ പ്രി-റീഡ് ടോഗിൾ ചെയ്യുന്നു; `Advise::DontNeed` നേരിട്ട് തിരിച്ചുവരുന്നു.

### Non-macOS cross-build

മറ്റുള്ള (macOS-വേരായ) ടാർഗെറ്റുകളിൽ ഡ്രൈവർ, നെറ്റ്‌വർക്കിംഗ്, ഫയൽ മോഡ്യൂളുകൾ കമ്പൈൽ ചെയ്യുന്നില്ല; `platform` മോഡ്യൂളും ഇല്ല; ക്രേട്ട് ഖലി റൂട്ട് മോഡ്യൂൾ മാത്രം സൂക്ഷിക്കുന്നു. അതിനാൽ അപ്പർ-ലെവൽ വർക്ക്സ്പേസുകൾ Linux, Windows തുടങ്ങിയ പ്ലാറ്റ്ഫോമുകളിൽ ക്രോസ്-പ്ലാറ്റ്ഫോം കംപൈലേഷനും ചെക്കുകളും പൂർത്തിയാക്കാം.
