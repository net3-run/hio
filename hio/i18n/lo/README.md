# hio

facade ຂອງ async runtime ແບບ single-thread ຕໍ່ໜຶ່ງແກນ. ແອັບພລິເຄຊັນອາໄສພຽງແຕ່ crate ດຽວນີ້ເທົ່ານັ້ນ, backend ຂອງແພລດຟອມຖືກເລືອກແບບ static ໃນເວລາ compile: Linux ໃຊ້ io_uring ຫຼື epoll, macOS ໃຊ້ kqueue, Windows ໃຊ້ IOCP, bare metal ໃຊ້ completion ring ທີ່ສະໜອງໂດຍ board.

ຊື່ package ແລະ ຊື່ library ລ້ວນແຕ່ແມ່ນ `hio`. ສັນຍາລັກ wiring ເຊັ່ນ ກຸ່ມການຈັດຕາຕະລາງ, ປ້າຍປະເພດ channel ແລະ ການແປງ kTLS ຖືກໝາຍເປັນ `#[doc(hidden)]`; backend contract ເຊັ່ນ `DriverCfg`, `PollMode` ຖືກເປີດເຜີຍໂດຍ `hio::r#trait` ແທນ, ໃຫ້ອີງຕາມໂມດູນລຸ່ມນີ້ສຳລັບ public surface.

ແຕ່ລະຊັ້ງເປີດໃຊ້ຕາມຄວາມຈຳເປັນ: ເຄືອຂ່າຍ (TCP/UDP/UDS), ແຟລ, DNS, TLS, HTTP ຄລາຍແຄ້ນ, ສັນຍາລັກ, timer, ການແຈກງານຂ້າມ core ແລະ channel. ບໍ່ມີການກະຈັກງານລະດັບທັງໝົດ, ບໍ່ມີສະຖານະຮ່ວມຂ້າມ core; ແຕ່ລະ core ມີ driver, pool ແບຟເບີ ແລະ ໂຊກວາງານຂອງຕົນເອງ, ການສຳປະທານຂ້າມ core ແມ່ນຜ່ານຂໍ້ຄວາມ ແລະ wake ເທົ່ານັ້ນ.

## ຈຸດແຂງແຮງ

- ຄຸມມາດດຽວ: ອັບພລິເຄຊັນຂຽນສະເພາະ `use hio::...`, ແບັກເອັນດ ແລະ ແປກດ້ານຖືກຕັ້ງແຕ່ງແບບສະຖາບິດໂດຍຄຸນສົມບັດ, ການເລືອກພລະຕະຟອມບໍ່ຕົກລົງກັບແຕ່ລະຄາ.
- ແຕ່ລະ core ຊ່ວງແຍກ: `Runtime` 1 ດັນ 1 core, ວາງານບໍ່ຕ້ອງການ `Send`, driver, pool ແບຟເບີ ແລະ ໂຊກບໍ່ຂ້າມ thread.
- alias ຂອງແພລດຟອມແບບ static: `PlatPlatform`, `PlatDriver` ແລະ `PlatTopo` ຖືກຜູກກັບລະບົບເປົ້າໝາຍໃນເວລາ compile, ໂຄ້ດທຸລະກິດຈະ monomorphize ຕາມສິ່ງນີ້; `PlatWake` ແມ່ນ wake handle ທີ່ `local_wake` ສົ່ງຄືນ.
- ລະດັບ hardware: `RuntimeBuilder` ແກ້ ring depth, ໂໝດລໍຖ້າ ແລະ ຕົ້ນໄປສູງສຸດຂອງ blocking pool ຕາມ preset ແລະ ການກວດ hardware, `Runtime::profile` ລາຍງານຄ່າທີ່ມີຜົນຈິງ.
- ເຂົ້າສູ່ສອງແບບ: `Runtime::block_on` ດຶງດອກດ້ວຍມື, `#[hio::main]` ແລະ `#[hio::test]` ຕັ້ງແຕ່ງເຂົ້າສູ່ດຽວຫຼືຫຼາຍເດີລະສຳມາດໃນໄລຍະຄອມໄພລ.
- Feature ຕັ້ງສາກ: ເຄືອຂ່າຍ, ແຟລ, DNS, TLS, HTTP, ສັນຍາລັກ, channel, ເຄືອຂ່າຍຂ້າມ core ແຕ່ລະຢ່າງມີ gate ຂອງຕົນເອງ, ຊັ້ງທີ່ບໍ່ໄດ້ເປີດບໍ່ເຂົ້າ dependency graph.
- ໜ້າສຳຜັດ bare-metal: ຕໍ່ `target_os = "none"` compile ດ້ວຍ `#![no_std]` + `alloc`, ສຳຮັບ domain types, ຕັດ `Runtime` ທີ່ສະເພາະ host.

## ການໃຊ້ ແລະ ເກນ

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // ສ້າງ runtime single-core, event loop ຈັງກັບ thread ນີ້.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // ວາງານບໍ່ຕ້ອງການ Send, ສາມາດ capture Rc ແລະ RefCell ແລະ ສະຖານະ single-thread ເອກະລັກ.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### runtime ຄິກຣ໌ດຽວ

`Runtime::new` ສ້າງດ້ວຍຕັ້ງຄ່າເດີມ; ຖ້າຕ້ອງການລະບຽບຕົ້ນ, ລະດັບ ຫຼື ຈັງ core ໃຫ້ໃຊ້ `RuntimeBuilder`.

- `RuntimeBuilder::new`: ເດີມ `Backend::Auto`, `ProfilePreset::Balanced`, ບໍ່ຈັງ core.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` ແລະ `Iocp`; ຖ້າລະບຽບ loop ທີ່ແພລັດຟອມປັດຈຸບັນບໍ່ support, `build` ຄືນຄ່າ `Unsupported`.
- `preset` / `profile`: ເລືອກລະດັບ, ຫຼື ໃສ່ `HardwareProfile` ທີ່ແກ້ໄວ້ແລ້ວໂດຍກົງ.
- `pin_cpu` / `pin_li` / `numa_local`: ຈັງ logic core ໃດໜຶ່ງ, ໂຊກ core ຫຼື NUMA node ເຂົ້າກັນ.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: ລັກສະນະ timer wheel ແລະ ໂຄງສ້າງ ring.
- `build`: ສ້າງ `Runtime`; poll ຫື register ທີ່ kernel ບຳເລືຈະຟັ່ງຄ່າຄືນ, ແລະ ຖືກລາຍງານຜ່ານ `profile` ຕາມຈິງ.

`Runtime` ໃຫ້:

- `block_on`: ດັນ future ໃນ thread ນີ້, ວາດທີ່ເຂົ້າໄປຈະຕັ້ງ active driver context.
- `spawn` / `spawn_in`: ຈັດໃສ່ task `!Send` ເຂົ້າກຸ່ມການຈັດຕາຕະລາງຂອງແກນນີ້, ສົ່ງຄືນ `JoinHandle` ທີ່ສາມາດ await ໄດ້; ກຸ່ມການຈັດຕາຕະລາງ ແລະ ຕົວປັບແຕ່ງສ່ວນແບ່ງ ເອົາມາໃຊ້ຈາກ `hio::rt::tuning`.
- `spawn_blocking`: ສົ່ງ blocking closure ໃຫ້ lazy worker thread pool ຂອງ core ນີ້.
- `set_group_share` / `group_share`: ປັບ fairness share ຂອງ scheduling group.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: ອ່ານ driver, capability, ລະດັບ ແລະ wake handle ຂອງ core ນີ້.
- `current_driver` / `try_current_driver`: ດຶງ driver ຂອງ core ນີ້ພາຍໃນ runtime.

### ສັນຍານ ແລະ Ctrl+C

`hio::signal` ເປີດເຜີຍສະຕຣີມສັນຍານ, ການລໍຖ້າແບບເທື່ອດຽວ, ການໂຫຼດອີ່ງ ແລະ ລັດຈປິດ, ພ້ອມທັງຈຸດເຂົ້າ Ctrl+C ທີ່ຜູກຕໍ່ແບບຝງຮຶກກັບ runtime ທີ່ໃຊ້ພ້ອມ. `ShutdownFlag` ໝາຍ Ctrl+C (ໂດຍ `watch_ctrl_c_shutdown` ຍັງລວມ `SIGTERM` ຂອງ Unix) ເຂົ້າລັດຈທີ່ແບ່ງປັນລະຫວ່າງຫຼາຍ core ໄດ້, ເວລາ loop ເບົ່ງທີ່ບໍ່ສາມາດລໍ່ໄດ້ ຈະພຽງແຕ່ກວດ `hit` ລະຫວ່າງແຕ່ລະເບົ່ງ.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // ການເອີ້ງຂັ້ນນອກ runtime ຈະກັບຄືນ error, ບໍ່ລວມເຂົ້າ false ອີກຕໍ່ໄປ.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // ສູບເດີມ terminal, ອອກສະບາຍຕົວ, ແລ້ວສິ້ນສຸດ.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: ສ້າງລັດຈ, ກວດ, ຕົກດຶງປະເພດສັນຍານ, ຕັ້ງ ແລະ ສູບຄືນດ້ວຍມື.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: ຄົງຍອດ Ctrl+C ແລະ ສັນຍານປິດ ເອກະພາບ ທີ່ runtime ທີ່ໃຊ້ພ້ອມ, ໝາຍການຖ່າຍຄວາມເຂົ້າລັດຈທີ່ມີຢູ່ແລ້ວ ແລະ ກັບຄືນ `SignalWatch` ຂອງ backend; ການເອີ້ງຂັ້ນນອກ runtime ຈະກັບຄືນ error.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: ຕັ້ງໃຈຄິດຄັ້ງດຽວເມື່ອການຖ່າຍຄວາມຄັ້ງທຳອິດ, ໂຄງການຍັງເປັນຂອງ runtime ທີ່ໃຊ້ພ້ອມ.

ເມື່ອ `SignalWatch` ຖືກຕັດອອກ ຈະມີພຽງແຕ່ປີ້ນ handle, ໂຄງການຄົງຍອດຍັງສຸກໄວ້ກັບ runtime; ເວລາຕ້ອງການຍົກເລີກ ໃຫ້ເອີ້ງ `abort` ຂອງມັນ.

### buffer ແບບຄົງທີ່

`hio::fs` ເປີດເຜີຍການອ່ານ/ຂຽນ buffer ທີ່ລົງທະບຽນແລ້ວ ຊຶ່ງ backend ຈັດຕັ້ງປະຕິບັດແລ້ວ, ຜູ້ເອີ້ນບໍ່ຕ້ອງຕັ້ງຊື່ type `io_uring`:

- `fixed_buf`: driver ປັດຈຸບັນມີການລົງທະບຽນ buffer ແບບຄົງທີ່ ຫຼື ບໍ່; `epoll`, `kqueue` ແລະ IOCP ສົ່ງຄືນ `false`, bare metal ບໍ່ສະໜອງ facade ຊຸດນີ້.
- `register_buf_li` / `unregister_buf_li`: ລົງທະບຽນ memory ຕໍ່ເນື່ອງໜຶ່ງຕອນເປັນ buffer ແບບຄົງທີ່, ໃນໄລຍະການລົງທະບຽນ ຫ້າມປ່ອຍ ຫຼື reallocate memory ຕອນນີ້.

ຫຼັງຈາກລົງທະບຽນແລ້ວ, `read_at` / `write_at` ປົກກະຕິ ຈະປ່ຽນໄປໃຊ້ `READ_FIXED` / `WRITE_FIXED` ໂດຍອັດຕະໂນມັດ ເມື່ອ buffer ທັງໜ່ວຍຢູ່ພາຍໃນ slot ທີ່ລົງທະບຽນໃດໜຶ່ງ, ສ່ວນ buffer ທີ່ຢູ່ນອກ ຈະສືບຕໍ່ໄປຕາມເສັ້ນທາງປົກກະຕິ. ການຖ່າຍໂອນແບບຄົງທີ່ ຍັງຄົງຖືຄວາມເປັນເຈົ້າຂອງ buffer ໄປນຳ, ເມື່ອ future ຖືກຍົກເລີກ driver ຈະເກັບຮັກສາ buffer ໄວ້ຈົນສຳເລັດ, ດັ່ງນັ້ນຈຶ່ງບໍ່ຈຳເປັນຕ້ອງມີ interface raw pointer ເພີ່ມເຕີມ. ສາເຫດທົ່ວໄປຂອງການລົງທະບຽນລົ້ມເຫຼວ ແມ່ນຂີດຈຳກັດ locked-memory ຂອງ kernel, ໃນເວລານີ້ `fixed_buf` ຍັງເປັນ `true`, ຜູ້ເອີ້ນຄວນຕັດສິນໃຈວ່າຈະສືບຕໍ່ລົງທະບຽນ ຫຼື ບໍ່ ໂດຍອີງໃສ່ຄ່າທີ່ `register_buf_li` ສົ່ງຄືນ. `unregister_buf_li` ແມ່ນ `unsafe`: ຕ້ອງລໍຖ້າໃຫ້ການຖ່າຍໂອນແບບຄົງທີ່ທັງໝົດສຳເລັດກ່ອນ ຈຶ່ງສາມາດຍົກເລີກການລົງທະບຽນໄດ້.

### ຫຼາຍ core ແລະ ແຫຼ່ງເຂົ້າ macro

`run_each` ສ້າງ `Runtime` ທີ່ຈັງກັບແຕ່ລະ core, ດັນ closure ແດບດຽວແບບ symmetric ຕໍ່ແຕ່ລະ core, ສຸດທ້າຍຈັບກໍາລັບ result ຕາມລໍາດັບ core.

```rust
use hio_trait::Placement;

// 4 core ແຕ່ລະ core ຄືນ index ຂອງຕົນ.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` ແລະ `#[hio::test]` ເກັບຜົນໃໝ່ຈາກ [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) ໃຕ້ຄຸນສົມບັດ `macro`. ດິເດີນ `mode = "master"`; ເມື່ອ `mode = "each"` ແຕ່ລະເດີລະໃນລະບົບ, ບັນລຸຄ່າຈາກເດີລະໜຶ່ງ.

```rust
use std::io;

// ສະໜາມແຫຼ່ງເຂົ້າ single-core ໃນໄລຍະ compile.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### ຕຸນເຮັດ HTTP

ເມື່ອເປີດ ເນື້ອເອກະລັກ `srv` ແລ້ວ, `hio::srv` ຈະຢູ່ຊຶງ `hio_srv` ກັບ driver ຂອງ platform ທີ່ໃຊ້ພ້ອມ, ແລະ ໃຫ້ `Server::bind` ກັບ `with_ctrl_c` ທີ່ຜູກຕໍ່ແບບຝງຮຶກກັບ runtime ທີ່ໃຊ້ພ້ອມ:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // ຕຸນທີ່ຄົງຍອດຈະຢູ່ຊຶງເຂົ້າ core ຂອງ runtime, ລັດຈ Ctrl+C ຈະຖືກຕັ້ງຂຶ້ນມາພ້ອມ.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: ຢູ່ຊຶງ core ຂອງ runtime ທີ່ໃຊ້ພ້ອມ, core net ທີ່ແຈ້ງຮູ້ຊ້ຳຊົງ ຫຼື socket ທີ່ກຳລັງຄົງຍອດຢູ່.
- `with_ctrl_c`: ຕັ້ງການຄົງຍອດ Ctrl+C / `SIGTERM` ທີ່ມີພຽງ `serve` ເປີດໃຊ້ຄັ້ງດຽວ, ເທົ່າກັບຖ່າຍ `ShutdownFlag::new()` ເຂົ້າໄປ.
- `as_inner` / `into_inner`: ຍຶກ `hio_srv::Server` ທີ່ driver ແຈ້ງຮູ້ຊ້ຳຊົງມາ.
- `with_tls` ແລະ `serve_h3` ຖືກນຳເຂົ້າໂດຍ ເນື້ອເອກະລັກ `srv-tls`, `srv-h3` ແຕ່ລະຕົວ.

### ລະດັບ hardware

`ProfilePreset` ມີ `Balanced`, `Latency`, `Throughput` ແລະ `LowMemory`. `Runtime::profile` ຄືນ ring depth, `poll_mode`, `napi`, `page_byte` ແລະ ອື່ນໆ ທີ່ driver ຕັ້ງໃຈ; ຂໍ້ຂໍທີ່ kernel ບຳເລືຈາກຟັ່ງຄ່າຄືນ, ບໍ່ນຳຄ່າທີ່ຂໍໄປລົງເປັນຄວາມຈິງ.

### re-export ໂມດຽວນ

`hio::buf`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::idle`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::cert`、`hio::req`、`hio::srv`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` ແລະ `hio::tty` ຈະເປີດເຜີຍປະເພດຂອງ crate ທີ່ກ່ຽວຂ້ອງຕາມ feature. `hio::rt` ສະໜອງ `Runtime`, `CoreCtx`, `run_each` ແລະ ອະລິເອສແພລດຟອມແບບ static (ລວມທັງ `PlatWake`), ໂດຍໂມດູນຍ່ອຍ `tuning` ຂອງມັນຈະເປີດເຜີຍການປັບທູນກຸ່ມ scheduling, preemption ແລະ ສະຖານະຂອງ core; `hio::r#trait` ສະໜອງ `DriverCfg`, `PollMode` ແລະ `SetupTier` ເປັນຕົ້ນ ເປັນສັນຍາຂອງ backend. `hio::time` ສະໜອງ `sleep`, `timeout`, `interval`, `TimerSlot` ແລະ ການອ່ານ wall clock; `hio::slab` ເສີມດ້ວຍ re-export ຂອງ intrusive linked list, `WakerSlot`, `WeakHookList` ແລະ deferred queue; `hio::buf` ເສີມດ້ວຍ re-export ຂອງ `ManagedBuf` ແລະ pooled copy primitives; `hio::sync` ລວມມີ `watch` broadcast channel; `hio::topo` ສະໜອງການກວດ topology, ລະຖານະ core ທີ່ໃຊ້ໄດ້ ແລະ core binding. `hio::tcp` ຍັງສະໜອງ `listen`, `listen_reused`, `connect` ແລະ `connect_host`; `hio::idle` ພາຍໃຕ້ feature `idle` ສະໜອງ `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` ແລະ `idle_set_on`; `hio::dns` ພາຍໃຕ້ feature `tcp` ນຳ re-export `connect_happy` ແລະ `connect_happy_with`; `hio::tls` ນຳ re-export `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` ແລະ `ktls_compiled`; `hio::cert` ພາຍໃຕ້ feature `cert` ລວມ re-export `hio_cert` ແລະ `hio_cert_trait`; `hio::signal` ຍັງສະໜອງ `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` ແລະ `watch_ctrl_c*`. ຜູ້ເຂົ້າເຖິງ thread context ແລະ wake hook ທັງໝົດຈະຖືກດຶງເອົາຈາກຮາກຂອງ crate ເປັນເອກະພາບ: `current_driver`, `current_net_core`, `current_resolver` (ລວມທັງຮູບແບບ `try_`) ແລະ `register_wake_hook` / `unregister_wake_hook`。

## Feature gate

| Feature     | ເປີດເພີ່ມ                        | ຄວາມສາມາດເພີ່ມ                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| ຕາມເງື່ອນ       | `macro`, `epoll`, `uring`       | `Runtime`, ອາລືນສະຕັ່ງ platform, ຈຸດເຂົ້າ macro ແລະ event loop ຕາມເງື່ອນ            |
| `macro`    | ບໍ່ມີ                          | `#[hio::main]`、`#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`、`MockRuntimeBuilder`、`run_each_mock` |
| `sync`     | ບໍ່ມີ                          | `hio::sync` ເຄື່ອງມືພື້ນຖານການປະກອບດຽວ                   |
| `mesh`     | ບໍ່ມີ                          | `hio::mesh` ການຈັດການຫຼາຍເດີລະ                          |
| `chan`     | `hio_chan/rt`                   | `hio::chan` ຊ່ອງສູນກາງຕົກລົງ ແລະ ຊ່ອງສູນກາງບໍ່ຕົກລົງ |
| `net`      | ແບັກເອັນດ `net`                | `hio::net` ພື້ນຖານໂສເຄັດ                                   |
| `tcp`      | `net`                           | `hio::tcp` ໂຫຼມ TCP ແລະ ຕັ້ງຢູ່ລຸກ                              |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` ປະກອບການຄົງຍອດ TCP ບາຍຂະໜາດໃຫຍ່ສຳລັບສະຖານະ idle (ໂພມຄ່າ zero ໃນ hot path ທົ່ວໄປ) |
| `udp`      | `net`                           | `hio::udp` ດາຕາກຣາມ ແລະ ສົ່ງຮັບແບບປະກອບ                          |
| `uds`      | `net`                           | `hio::uds` ໂສເຄັດໂດເມນ Unix                              |
| `dns`      | `net`、`udp`、`sync`            | `hio::dns` ປະຕູຕົກລົງ                                     |
| `fs`       | ແບັກເອັນດ `fs`                | `hio::fs` ໄຟລ໌ເອັສຊິງກໍ                                  |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` ສະຕຣີມ TLS ໃນ user-space                             |
| `cert`     | `tls`、`hio_cert`、`hio_cert_trait` | ສັນຍາການ cache ແລະ ການໂຫຼດ certificate ແບບ dynamic ໃນ single-core ຂອງ `hio::cert`               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | ການວາງ TLS ຂອງ kernel ທີ່ເລືອກໄດ້ຫຼັງ handshake ທີ່ສະຖານະ                            |
| `req`      | `tcp`、`dns`、`tls`、`fs`       | `hio::req` ຕົວເດີບ HTTP                               |
| `req-json` | `req`                           | JSON request body                                          |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` ຕຸນເຮັດ HTTP                              |
| `srv-mw`   | `srv`                          | `hio::srv` middleware HTTP ທົ່ວໄປ                          |
| `srv-tls`  | `srv`、`tls`                   | ການຈັບມື TLS ຂອງຝ່າຍເຊີບເວີ                                      |
| `srv-h2`   | `srv`                           | ເຊີບເວີ HTTP/2                                        |
| `srv-h3`   | `srv-tls`、`udp`                | ເຊີບເວີ HTTP/3                                        |
| `srv-cert` | `srv-tls`、`cert`              | TLS server ທີ່ແກ້ໄຂ certificate ແບບ dynamic ຕາມ SNI                      |
| `signal`   | `hio_signal`, backend `signal`     | ຮຸ້ມ signal ຂອງ `hio::signal`                                 |
| `shm`      | `hio_queue`                     | ໜ່ວຍຄວາມຈຳແບບແບ່ງປັນ `hio::shm`                                  |
| `watch`    | ແບັກເອັນດ `watch`            | `hio::watch` ກວດທາງດ້ວຍ ແລະ ຕິດແຍງ                     |
| `proc`     | ແບັກເອັນດ `proc`             | `hio::proc` ຈອຍສະບາຍ                                  |
| `tty`      | ແບັກເອັນດ `tty`              | `hio::tty` ຂໍ້ມູນຕູນເລີ                               |
| `ext`      | `hio_fs`                       | ຟັງຊັນສະດວກສຳລັບການຂະຫຍາຍລະບົບໄຟລ໌ `hio_fs::ext`                    |
| `bare`     | `hio_bare`                      | ແບັກເອັນດເປັນຮູບ                              |
| `full`     | `macro`、`sync`、`mesh`、`chan`、`idle`、`tcp`、`udp`、`uds`、`shm`、`watch`、`ext`、`proc`、`tty`、`signal`、`dns`、`fs`、`tls`、`cert`、`req-json`、`srv-mw`、`srv-h2`、`srv-h3`、`srv-cert` | ລວມ `srv-h2`/`srv-h3`/`srv-cert`, ບໍ່ລວມ `mock` ແລະ `bare` |

ໃນ `target_os = "none"` ສາມາດ compile `bare`, `net`, `fs`, `watch`, `proc`, `tty` ແລະ `shm` slice ໄດ້; `Runtime` ສຳລັບ host ໂດຍສະເພາະ, ຄື `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock` ແລະ ອື່ນໆ ໃນ host layer ບໍ່ມີໃຫ້ໃຊ້, ຫາກ enable ຈະບໍ່ສາມາດ compile ໄດ້ (`unresolved import` ຫຼື `std` ບໍ່ມີ)。
