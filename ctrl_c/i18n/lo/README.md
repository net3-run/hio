# hio_ctrl_c

ຮູບໜ້າ terminal, ລຳດັບ loop ເກມ ຫຼື ໂປຣແກຣມ rendering ມັກຈະບໍ່ສາມາດ `.await` ໃນກາງ frame, ເມື່ອ process ຮັບ `Ctrl+C` ມັນຈະຖືກ kill ໃນທັນທີກາງການ output, ສະຖານະ terminal ບໍ່ທັນປຽບຕົ້ນ.

`hio_ctrl_c` ລະບຸການ monitor signal ລາຍການດຶ່ວນີ້ໃຫ້ runtime [hio](https://crates.io/crates/hio), ບັນທຶກ `Ctrl+C` (ຊາກ `SIGTERM` ເທີ່ Unix) ເຂົ້າ latch lock-free ທີ່ສາມາດ share ລະຫວ່າງ core ໄດ້, ໂຄດທຳງານພາຍໃນຕ້ອງ poll ຫຼັງຈາກແຕ່ລະ frame ຈົບ.

ການຕັດ signal ມີແຕ່ຍ້າງການສິ້ນສຸດ, ບໍ່ໄດ້ຊີ້ນຄຳຮ້ອງຂໍ exit: ເມື່ອຈັບ signal ໄດ້, ໃຫ້ຕົວເອີ້ນຕັດສິນຈະປຽບ terminal, ບັນທຶກ progress ຫຼື exit ຕັ້ງໜ້າ.

## ການໃຊ້

ຕົວຢ່າງ code ເບິ່ງທີ່ [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

ລັດັບ run: `cargo run -p hio_ctrl_c --example watch`

```rust
//! ຢູ່ຖ້າ `Ctrl+C` ແລະລາຍງານຜົນ
//!
//! cargo run -p hio_ctrl_c --example watch

use std::time::Duration;

use hio::time::sleep;
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch(), "requires a running hio runtime");

  println!("Press Ctrl+C to exit");
  while !sig.hit() {
    sleep(Duration::from_millis(100)).await;
  }
  println!("Interrupted");
}
```

`watch()` ຕ້ອງ run ໃນ runtime hio, ຕົກຄືນ `false` ໝາຍຄວາມວ່າຍັງບໍ່ມີ runtime, ເທື່ອນັ້ນ OS ຈະເປັນຕາມຄວາມແມ່ນບໍ່ປ່ຽນ.

### Poll ໃນ frame loop

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // ແລກ 1 frame, ຕໍ່ຈາກນັ້ນກວດວ່າໄດ້ຮັບ interrupt ຫຼືບໍ່
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` ເຮັດ acquire read ເທິດເທົ່ານັ້ນ, ບໍ່ allocate, ບໍ່ lock, ສາມາດເອີ້ນໃນ hot path ແຕ່ລະ frame.

### ເຕືອນລະຫວ່າງ core

`flag()` ຕົກຄືນ `hio::signal::ShutdownFlag` ທີ່ນອກ, ລາຄາ clone ແມ່ນ reference count ເທິດ, ສາມາດໃຫ້ execution core ແທນ ຫຼື blocking thread poll.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // ຕັກ flag ໃຫ້ core ແທນທີ່ຕ້ອງໂຈດ exit
  while !flag.hit() {
    // ...
  }
}
```

### ເຮັດ cleanup 1 ເທິດກ່ອນ exit

`watch_with` ອາຍ closure ເມື່ອຮັບ signal ທຳມຸດ, ເໝາະສຳລັບປຽບ terminal, flush ຫຼື print statistics; signal ຟຣີ່ຈະບໍ່ trigger ເອກະພັນ.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // ປຽບ terminal, ບັນທຶກ progress
  }));
  // loop ຫຼັກ
}
```

ເມື່ອຕ້ອງ monitor Unix `SIGTERM` ພ້ອມກັນ, ໃຫ້ປ່ຽນໃຊ້ `watch_shutdown` ຫຼື `watch_shutdown_with`.

## ເອກະ

### CtrlC

Latch ທີ່ສາມາດ clone ແລະປະເພດ monitor.

- `CtrlC::new()`: ເກັດ latch ທີ່ຍັງບໍ່ມີ signal, ບໍ່ລະບຸ signal handler.
- `watch()`: ລະບຸ `Ctrl+C` monitor ໃນ runtime hio ທີ່ຢູ່, ຕົກຄືນວ່າລະບຸຮູ້ດື່ວບໍ່.
- `watch_shutdown()`: ລະບຸ Unix `SIGTERM` ຊຳກັນ, ເທີ່ Windows ລະບຸ `Ctrl+C` ເທົ່ານັ້ນ.
- `hit()`: latch ຖືກ set ເມື່ອ signal ຫຼື ຕ້ອງການມື ຫຼືບໍ່.
- `set()`: Set ເອກະມື, ໃຊ້ໃນ test, ຕັກ key ແຕ່ງ, ຫຼື forward ຕົກແຫຼ່ງ exit ແທນ.
- `flag()`: Clone `ShutdownFlag` ທີ່ນອກ, ໃຫ້ core ແທນ poll.

ແຕ່ລະການເອີ້ນ `watch` / `watch_shutdown` ຈະລະບຸ monitor task ເອກະໂຕ, task ຕົກຢູ່ runtime ທີ່ຢູ່, ແລະຢູ່ທົ່ວ runtime ປະຈຳຕົວ.

### watch_with ແລະ watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

ລະບຸ monitor ໃນ runtime ທີ່ຢູ່, ແລະ run `on_signal` ເທິດເມື່ອຮັບ signal ທຳມຸດ. Closure ຮັບໃນ signal task, ບໍ່ສາມາດ block; ຕ້ອງ cleanup ອາຍເອກະພັນຕ້ອງໃຊ້ channel ເຕືອນ business task.

ຕົກຄືນ `false` ໝາຍຄວາມວ່າຍັງບໍ່ມີ runtime hio, monitor ບໍ່ໄດ້ລະບຸ.

## ຄວາມສຳພັນກັບ hio::signal

Latch ໃຊ້ `hio::signal::ShutdownFlag` ແທນກັນໂດຍກົງ, ບໍ່ມີ channel ຫຼື lock ເມືອຍໆ:

- `CtrlC` ມີແຕ່ເປັນ wrapper ທີ່ບາງໃຫ້ `ShutdownFlag`, ເຮັດໜ້າທີ່ຊອກ runtime driver ທີ່ຢູ່ເມື່ອ `watch`.
- Signal backend, deduplication ແລະ cross-core wakeup ແມ່ນ `hio::signal` ຕອນໃຫ້; crate ນີ້ບໍ່ register ສະຖານະ global ເພດໆ.
- ປະຈຳ Unix ແລະ Windows; target ອື່ນຈະ error ໃນ compile time.
