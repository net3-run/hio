# hio

ໜ້າສຳຜັດ runtime ແອຊິງຄລວີ ຕໍ່ແຕ່ລະ core. ແອັບລິເຄຊັນຂຶ້ນກັບ crate ນີ່ດຽວ, ດ້ານຫຼັງແພລັດຟອມຖືກຕັ້ງແບບ static ໃນໄລຍະ compile: Linux ໃຊ້ io_uring ຫຼື epoll, macOS ໃຊ້ kqueue, Windows ໃຊ້ IOCP, bare-metal ໃຊ້ completion ring ທີ່ board ເອີ່ມໃຫ້.

ແຕ່ລະຊັ້ງເປີດໃຊ້ຕາມຄວາມຈຳເປັນ: ເຄືອຂ່າຍ (TCP/UDP/UDS), ແຟລ, DNS, TLS, HTTP ຄລາຍແຄ້ນ, ສັນຍາລັກ, timer, ການແຈກງານຂ້າມ core ແລະ channel. ບໍ່ມີການກະຈັກງານລະດັບທັງໝົດ, ບໍ່ມີສະຖານະຮ່ວມຂ້າມ core; ແຕ່ລະ core ມີ driver, pool ແບຟເບີ ແລະ ໂຊກວາງານຂອງຕົນເອງ, ການສຳປະທານຂ້າມ core ແມ່ນຜ່ານຂໍ້ຄວາມ ແລະ wake ເທົ່ານັ້ນ.

## ຈຸດແຂງແຮງ

- ຄຸມມາດດຽວ: ອັບພລິເຄຊັນຂຽນສະເພາະ `use hio::...`, ແບັກເອັນດ ແລະ ແປກດ້ານຖືກຕັ້ງແຕ່ງແບບສະຖາບິດໂດຍຄຸນສົມບັດ, ການເລືອກພລະຕະຟອມບໍ່ຕົກລົງກັບແຕ່ລະຄາ.
- ແຕ່ລະ core ຊ່ວງແຍກ: `Runtime` 1 ດັນ 1 core, ວາງານບໍ່ຕ້ອງການ `Send`, driver, pool ແບຟເບີ ແລະ ໂຊກບໍ່ຂ້າມ thread.
- ອາລິຍະແພລັດຟອມ static: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` ຖືກຈັງກັບ system target ໃນໄລຍະ compile, ແຄ້ນທຸລະກິດມ່ນຕາມນັ້ນ.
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

### runtime single-core

`Runtime::new` ສ້າງດ້ວຍຕັ້ງຄ່າເດີມ; ຖ້າຕ້ອງການລະບຽບຕົ້ນ, ລະດັບ ຫຼື ຈັງ core ໃຫ້ໃຊ້ `RuntimeBuilder`.

- `RuntimeBuilder::new`: ເດີມ `Backend::Auto`, `ProfilePreset::Balanced`, ບໍ່ຈັງ core.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` ແລະ `Iocp`; ຖ້າລະບຽບ loop ທີ່ແພລັດຟອມປັດຈຸບັນບໍ່ support, `build` ຄືນຄ່າ `Unsupported`.
- `preset` / `profile`: ເລືອກລະດັບ, ຫຼື ໃສ່ `HardwareProfile` ທີ່ແກ້ໄວ້ແລ້ວໂດຍກົງ.
- `pin_cpu` / `pin_li` / `numa_local`: ຈັງ logic core ໃດໜຶ່ງ, ໂຊກ core ຫຼື NUMA node ເຂົ້າກັນ.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: ລັກສະນະ timer wheel ແລະ ໂຄງສ້າງ ring.
- `build`: ສ້າງ `Runtime`; poll ຫື register ທີ່ kernel ບຳເລືຈະຟັ່ງຄ່າຄືນ, ແລະ ຖືກລາຍງານຜ່ານ `profile` ຕາມຈິງ.

`Runtime` ໃຫ້:

- `block_on`: ດັນ future ໃນ thread ນີ້, ວາດທີ່ເຂົ້າໄປຈະຕັ້ງ active driver context.
- `spawn` / `spawn_in`: ຕັ້ງ `!Send` ວາງານເຂື່ອງ scheduling group ຂອງ core ນີ້, ຄືນ `JoinHandle` ທີ່ສາມາດລໍຖ້າໄດ້.
- `spawn_blocking`: ສົ່ງ blocking closure ໃຫ້ lazy worker thread pool ຂອງ core ນີ້.
- `set_group_share` / `group_share`: ປັບ fairness share ຂອງ scheduling group.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: ອ່ານ driver, capability, ລະດັບ ແລະ wake handle ຂອງ core ນີ້.
- `current_driver` / `try_current_driver`: ດຶງ driver ຂອງ core ນີ້ພາຍໃນ runtime.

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

### ລະດັບ hardware

`ProfilePreset` ມີ `Balanced`, `Latency`, `Throughput` ແລະ `LowMemory`. `Runtime::profile` ຄືນ ring depth, `poll_mode`, `napi`, `page_byte` ແລະ ອື່ນໆ ທີ່ driver ຕັ້ງໃຈ; ຂໍ້ຂໍທີ່ kernel ບຳເລືຈາກຟັ່ງຄ່າຄືນ, ບໍ່ນຳຄ່າທີ່ຂໍໄປລົງເປັນຄວາມຈິງ.

### re-export ໂມດຽວນ

`hio::buf`、`hio::slab`、`hio::sync`、`hio::mesh`、`hio::chan`、`hio::signal`、`hio::net`、`hio::tcp`、`hio::udp`、`hio::uds`、`hio::fs`、`hio::dns`、`hio::tls`、`hio::req`、`hio::time`、`hio::topo`、`hio::watch`、`hio::shm`、`hio::proc` ແລະ `hio::tty` ບາຍອອກແບບຂອງ crate ທີ່ກົງກັນໄປເມື່ອຄຸນສົມບັດ. `hio::time` ໃຫ້ `sleep`、`timeout` ແລະ `interval`; `hio::topo` ໃຫ້ ກວດຈັບໂທໂປໂລຊີ, ລາຍການແຜ່ນເດີລະທີ່ໃຊ້ໄດ້ ແລະ ຕິດແຍງເດີລະ.

## Feature gate

| Feature     | ເປີດເພີ່ມ                        | ຄວາມສາມາດເພີ່ມ                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| ເດີມ       | `macro`                         | `Runtime`, ອາລິຍະແພລັດຟອມ ແລະ ແຫຼ່ງເຂົ້າ macro                          |
| `macro`    | ບໍ່ມີ                          | `#[hio::main]`、`#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`、`MockRuntimeBuilder`、`run_each_mock` |
| `sync`     | ບໍ່ມີ                          | `hio::sync` ເຄື່ອງມືພື້ນຖານການປະກອບດຽວ                   |
| `mesh`     | ບໍ່ມີ                          | `hio::mesh` ການຈັດການຫຼາຍເດີລະ                          |
| `chan`     | `hio_chan/rt`                   | `hio::chan` ຊ່ອງສູນກາງຕົກລົງ ແລະ ຊ່ອງສູນກາງບໍ່ຕົກລົງ |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`、`ByteBufMut`                              |
| `net`      | ແບັກເອັນດ `net`                | `hio::net` ພື້ນຖານໂສເຄັດ                                   |
| `tcp`      | `net`                           | `hio::tcp` ໂຫຼມ TCP ແລະ ຕັ້ງຢູ່ລຸກ                              |
| `udp`      | `net`                           | `hio::udp` ດາຕາກຣາມ ແລະ ສົ່ງຮັບແບບປະກອບ                          |
| `uds`      | `net`                           | `hio::uds` ໂສເຄັດໂດເມນ Unix                              |
| `dns`      | `net`、`udp`、`sync`            | `hio::dns` ປະຕູຕົກລົງ                                     |
| `fs`       | ແບັກເອັນດ `fs`                | `hio::fs` ໄຟລ໌ເອັສຊິງກໍ                                  |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` ໂຫຼມ TLS                                     |
| `req`      | `tcp`、`dns`、`tls`、`fs`       | `hio::req` ຕົວເດີບ HTTP                               |
| `req-json` | `req`                           | JSON request body                                          |
| `signal`   | `hio_signal`                    | `hio::signal` ໂຫຼມສັນຍານ                             |
| `shm`      | `chan`                          | `hio::shm` ເຄມຣີພັນ                                   |
| `watch`    | ແບັກເອັນດ `watch`            | `hio::watch` ກວດທາງດ້ວຍ ແລະ ຕິດແຍງ                     |
| `proc`     | ແບັກເອັນດ `proc`             | `hio::proc` ຈອຍສະບາຍ                                  |
| `tty`      | ແບັກເອັນດ `tty`              | `hio::tty` ຂໍ້ມູນຕູນເລີ                               |
| `ext`      | `fs`, `net` ຂະຫຍາຍ                | ຂະຫຍາຍ file ແລະ socket options                                 |
| `pass`     | `uds`                           | ດຳເນີນ Unix domain descriptor                                    |
| `bare`     | `hio_bare`                      | ແບັກເອັນດເປັນຮູບ                              |
| `full`     | ທັງໝົດ                            | ສະໜາມສົມບູນ                                             |

`target_os = "none"` ໃຊ້ແຕ່ slice `bare`, `net`, `fs` ແລະ `watch` ເທົ່ານັ້ນ: `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` ແລະ `mock` ທີ່ສະເພາະ host ບໍ່ໃຊ້ໄດ້ໃນ bare-metal, ເມື່ອເປີດໃຊ້ຈະໃຫ້ `compile_error!` ເພື່ອກວດກາຢ່າງຊັດເຈນ.
