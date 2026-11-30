[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

ນອກ hio ສຳລັບການກວດຈັງຫວະສັນຍານກາງ, ການໂຫຼດໃໝ່, ແລະ ການຢຸດແບບປະເພດ ດ້ວຍຫຼາຍພື້ນທີ່.

ລະດັບຕ່ຳ, ແອບເກີດສຳຮອດແຕກຕ່າງກັນໃຊ້ `hio_trait::SignalDriver` ເພື່ອໃຫ້ສັນຍານກາງແບບດຽວກັນ. ເທິນີ້, `hio_signal` ສູບມຸດແຕກຕ່າງລະຫວ່າງພື້ນທີ່, ໃຫ້ສະຕຣີມສັນຍານຫຼາຍຢ່າງ, ຕໍາເລກເທື່ອດຽວທີ່ບໍ່ເປັນປະຈຸບັນ, ແຖບການຄວບຄຸມການເຮັດວຽກແບບດຽວກັນ `Control`, ສັນຍານການໂຫຼດໃໝ່ ແລະ ການຢຸດທີ່ບໍ່ຕ້ອງໃຊ້ໂລກ ທີ່ຜ່ານຫຼາຍຫວຽດ, ແລະ ກວດຈັງຫວະຕອບສະໜອງທີ່ຮຽກຮ້ອງໃນໄລຍະດຽວກັນ.

ການໂຫຼດໃໝ່ ແລະ ການຢຸດແບບປະເພດ ເປັນຄະແນນສັນຍານຂ້າມກັນທັງສອງໃນລະດັບເງື່ອນໄຂ: Unix ໃຊ້ `SIGHUP` ເພື່ອໂຫຼດໃໝ່, Windows ໃຊ້ເຫດການປິດກອນຄວບຄຸມ ເພື່ອຢຸດ. ດັ່ງນັ້ນ ການເຮັດວຽກຖືກຕ້ອງ ຈະບໍ່ເຂົ້າໃຈຜິດການປິດເປື່ອນເປັນການໂຫຼດໃໝ່, ແລະ ບໍ່ເຂົ້າໃຈຜິດການປິດເອກະສານເປັນການຢຸດ.

ການຕະກັດ `watch_with`, `ShutdownFlag::watch` ຫຼື `ReloadFlag::watch` ຈະຮຽກຮ້ອງການຈັດຕັ້ງການຮັບສັນຍານກາງໃນລະດັບແອບເກີດສຳຮອດ ເຖິງແທ້ກ່ອນກັບຄືນ. ຖ້າສັນຍານມາຮອດທັນທີຫຼັງຈາກກັບຄືນ, ມັນຈະຖືກຈັດຊັດຕອບໃນລຳດັບການຈັດ, ບໍ່ມີການຊົ່ມເຫຼວໃນໄລຍະທີ່ການເຮັດວຽກທີ່ບໍ່ເປັນປະຈຸບັນຍັງບໍ່ເລີ່ມ.

## ຈຸດປະເພີ່ງການອອກແບບ

- ບໍ່ມີການ compile ແບບເງື່ອນໄຂຕາມພື້ນທີ່: ໃນນອກບໍ່ມີ `#[cfg]`, ຂຽນແບບດຽວກັນໂດຍໄປສູ່ `SignalDriver` ແລະ `SignalSet`.
- ຕໍາເລກຕໍ່ເນື່ອງບໍ່ມີການຊົ່ມເຫຼວສັນຍານ: `Signal` ຄົງຕັ້ງການຮັບຮອງສັນຍານທີ່ໃສ່ຊື່ ໃນໄລຍະຊີວິດ, ເຫດການທີ່ມາຮອດລະຫວ່າງ `recv` ທັງສອງ ຈະກັບຄືນທັນທີໃນການຕໍາເລກຄັ້ງຕໍ່ໄປ.
- ແຖບການຄວບຄຸມແບບດຽວກັນ: `Control` ໃຊ້ `recv` ເທື່ອດຽວ ຕໍາເລກການໂຫຼດໃໝ່ ແລະ ການຢຸດ ພ້ອມກັນ, ແກ່ຕົກຕາມປະເພດສັນຍານເປັນ `ControlEvent`; ຖ້າສັນຍານດຽວກັນຢູ່ໃນຄະແນນທັງສອງ, ຈະເຮັດວຽກເປັນການໂຫຼດໃໝ່.
- ກວດຈັງຫວະແບບບໍ່ເປັນປະຈຸບັນທີ່ຜ່ານຫຼາຍຫວຽດ: `ShutdownFlag` ໃຊ້ສະຖານະອະຕອມິກໜຶ່ງຊ້ອນ ສະແດງວ່າຢຸດຫຼືບໍ່ ແລະ `SignalKind` ທີ່ກຳນົດ, `ReloadFlag` ໃຊ້ຄັ້ງທີ່ຂະຫຼາຍຂຶ້ນເພື່ອໃຫ້ຫຼາຍຫວຽດແຕ່ລະແຫ່ງມີສະເໜ່ບເພື່ອກວດຈັງຫວະການໂຫຼດໃໝ່.
- ຮຽກຮ້ອງໃນໄລຍະດຽວກັນພ້ອມກັນ: ປິດຫຼັງການກວດຈັງຫວະໄວກວ່າການສ້າງໜ້າທີ່; ຖ້າຫວຽດປັດຈຸບັນບໍ່ໄດ້ເຮັດວຽກຜ່ານ `hio_exec` ເກື່ອໄຮ, ຈະປ່ອຍການຈັດ ແລະ ກັບຄືນ `SignalError::NoRuntime` ທັນທີ.

## ຕັ້ງໂຕໄຟລ໌

| ໄຟລ໌                | ພາຍໃນ                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | ສະແດງຜົນສະເໜີລະດັບນອກ ແລະ ຕົວເລກສາທິດລະກິດ.                                                            |
| `src/error.rs`      | ຕົກຕົ້ນຂອງ `SignalError` ແລະ ການປ່ຽນເປັນ `io::Error`.                                         |
| `src/signal.rs`     | ສະຕຣີມສັນຍານຄົງຕັ້ງ `Signal`, ຕໍາເລກເທື່ອດຽວທີ່ບໍ່ເປັນປະຈຸບັນ ແລະ ແຖບການຄວບຄຸມແບບດຽວກັນ `Control`.                         |
| `src/flag.rs`       | ສັນຍານຢຸດ `ShutdownFlag`, ຄັ້ງຂອງການໂຫຼດໃໝ່ `ReloadFlag`, ການຄວາມສະຫຼາດ `SignalWatch` ແລະ ກວດຈັງຫວະຕອບສະໜອງ. |
| `examples/watch.rs` | ສະແດງການເຮັດວຽກແຖບການຄວບຄຸມແບບດຽວກັນ, ກວດຈັງຫວະຄັ້ງໂຫຼດໃໝ່ ແລະ ສັນຍານຢຸດ ຕໍ່ຢູ່ໃນລະບົບຢ່າງປະຈຸບັນ.                          |

## ການໃຊ້ ແລະ ເງື່ອນໄຂ

```rust
//! ສະແດງການເຮັດວຽກແຖບການຄວບຄຸມການເຮັດວຽກແບບດຽວກັນ: ໃຊ້ການຈັດ [`Control`] ໜຶ່ງ ເພື່ອແຈກຈ່າຍເຫດການໂຫຼດໃໝ່ ແລະ ຂໍ້ມູນຢຸດ,
//! ໃຊ້ [`ReloadFlag`] ເພື່ອກວດຈັງຫວະຄັ້ງໂຫຼດໃໝ່ ທີ່ຜ່ານຫຼາຍຫວຽດ, ໃຊ້ [`ShutdownFlag`] ເພື່ອຈັດການຢຸດສັນຍານ.

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// ໄລຍະຕໍາເລກສູງສຸດຂອງຫວຽດກວດຈັງຫວະ ສຳລັບການຕໍາເລກສັນຍານໂຫຼດໃໝ່.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // ສັນຍານທັງສອງເປັນສະຖານະອະຕອມິກທີ່ແບ່ງປັນ, ແຫ່ງທີ່ເຮັດວຽກ ສາມາດໃຊ້ສະເໜ່ບແຍກກ່ຽວ ລາຍການຄັ້ງໂຫຼດໃໝ່, ເກື່ອໄຮ ລັງຄຸ້ມການຈັດ
  // ກວດຈັງຫວະ; ກ່ອນເລີ່ມຫວຽດ ກ່ອນຂຶ້ນໃບຄັ້ງ, ເພື່ອປ້ອງກັນຫວຽດທີ່ເລີ່ມຂ້າງຫຼັງ ຈະຜິດພາດຄັ້ງໂຫຼດໃໝ່ຄັ້ງທຳອິດ.
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // ການຈັດຄວບຄຸມໜຶ່ງ ພ້ອມກັນ ບໍລິຫານສັນຍານສອງປະເພດ: ຮັບໂຫຼດໃໝ່ ດຳເນີນຕໍ່, ຮັບຢຸດ ຈາກໄປ.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // ການຈັດຕັ້ງສັນຍານ ເຮັດໃນໄລຍະດຽວກັນກ່ອນການ await ທຳອິດ, ສັນຍານທີ່ມາຮອດທັນທີຫຼັງກັບຄືນ ຈະຖືກຈັດຊັດຕອບ ໂດຍບໍ່ຊົ່ມເຫຼວ.
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // ສ້າງສັນຍານເຂົ້າລຳດັບ ແລະ ສູບການເຮັດວຽກລະຫວ່າງການສ້າງ, ເພື່ອໃຫ້ແຕ່ລະການສ້າງ ຖືກກວດເຫັນແຍກກ່ຽວ.
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

ການສະແດງ ເຮັດວຽກໃນລະບົບຢ່າງປະຈຸບັນ, ຜົນສະເໜີແບບ `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` ເປັນຄັ້ງທີ່ຫວຽດກວດຈັງຫວະ ກວດເຫັນ, ຕໍາເລກດົນກວ່າ ຈະເຫັນໂຫຼດໃໝ່ຄັ້ງສອງ, ດັ່ງນັ້ນ ອາດເປັນ `Some(1)` ຫຼື `Some(2)`.

## ເງື່ອນໄຂ

### ສະຕຣີມສັນຍານຄົງຕັ້ງ

`Signal<D>` ໃຫ້ `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` ແລະ `close`.

- `open` ກວດສອບແບບແນ່ນອນວ່າຄະແນນບໍ່ເປັນສູນ ແລະ ສັນຍານທັງໝົດຖືກຮອງຮັບໂດຍລະບົບປັດຈຸບັນ, ຫຼືບໍ່ ກັບຄືນ `SignalError::EmptySet` ຫຼື `SignalError::Unsupported`.
- `open_supported` ໃຊ້ການຕັດຄະແນນຂໍ້ມູນ ແລະ ສະໜາມກາງ, ຖ້າມາລົງເປັນສູນ ກັບຄືນ `SignalError::Unsupported`; `shutdown` ແທນ `SignalSet::TERM`, `shutdown_all` ແທນ `SignalSet::SHUTDOWN`, `reload` ແທນ `SignalSet::RELOAD`.

### ຕໍາເລກເທື່ອດຽວ ທີ່ບໍ່ເປັນປະຈຸບັນ

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` ແລະ `reload` ຮຽກຮ້ອງການຈັດ ໃນການ await ເທື່ອດຽວ ແລະ ປ່ອຍໃນການກັບຄືນ ຫຼື ປິດ. `wait_any` ກວດສອບແບບແນ່ນອນ, ໜ່ວຍສະດວກອື່ນ ອັດຕະໂນມັດຕັດໄປເປັນລະບົບພື້ນທີ່ປັດຈຸບັນ.

### ແຖບການຄວບຄຸມການເຮັດວຽກແບບດຽວກັນ

`Control<D>` ຫມົດຄະແນນໂຫຼດໃໝ່ ແລະ ຄະແນນຢຸດ ເຂົ້າການຈັດດຽວກັນ.

- `open` ໃຊ້ການຫມົດຄ້າງ: `SignalSet::SHUTDOWN` ສຳລັບຢຸດ, `SignalSet::RELOAD` ສຳລັບໂຫຼດໃໝ່.
- `with_set` ຮັບຄະແນນສອງຄະແນນ; ຖ້າມາລົງເປັນສູນ ກັບຄືນ `SignalError::EmptySet`, ຖ້າລະບົບບໍ່ຮອງຮັບ ກັບຄືນ `SignalError::Unsupported`.
- `set` ກັບຄືນຄະແນນສັນຍານທີ່ຖືກຮຽກຮ້ອງ.
- `recv` ຕໍາເລກເຫດການຕໍ່ໄປ, ກັບຄືນ `ControlEvent::Reload` ຫຼື `ControlEvent::Shutdown(SignalKind)`. ຖ້າຄະແນນມີການຫມົດກັນ, ສັນຍານນັ້ນຈະຖືກເຮັດວຽກເປັນ `Reload`, ດັ່ງນັ້ນ ຄະແນນແຕກຕ່າງຄວນຮັກສາບໍ່ຫມົດກັນ, ຖ້າບໍ່ ສັນຍານຢຸດ ຈະຖືກປ່ຽນເປັນໂຫຼດໃໝ່.
- ການຈັດດຽວກັນ ຄວນມີ `recv` ທີ່ຢູ່ໃນໄລຍະໜຶ່ງ, ເງື່ອນໄຂເກື່ອໄຮ ຈັດຕັ້ງການຮຽກຮ້ອງໜຶ່ງຕໍ່ການຈັດ.
- `close` ປ່ອຍການຈັດກວດຈັງຫວະ.

### ສັນຍານຢຸດ ແລະ ໂຫຼດໃໝ່ ທີ່ຜ່ານຫຼາຍຫວຽດ

`ShutdownFlag` ໃຫ້ `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, ແລະ ທີ່ກຳນົດເກື່ອໄຮປັດຈຸບັນ `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all`.

`ReloadFlag` ເປັນມີເຕີຄັ້ງທີ່ຂະຫຼາຍຂຶ້ນ, ໃຫ້ `new`, `epoch`, `trigger`, `changed`, `watch` ແລະ `watch_set`. `changed(&mut seen)` ໃນຂະນະຄັ້ງຂະຫຼາຍ ຈະປັບສະເໜ່ບ ແລະ ກັບຄືນ `true`; ຫຼາຍຫວຽດ ແຕ່ລະແຫ່ງ ມີສະເໜ່ບແຍກກ່ຽວ ສາມາດກວດເຫັນຄັ້ງໂຫຼດໃໝ່ດຽວກັນໄດ້, ການໂຫຼດໃໝ່ຫຼາຍຄັ້ງລະຫວ່າງການກວດສອງຄັ້ງ ຈະຫມົດເປັນການກວດຄັ້ງດຽວ, ແຕ່ຄ່າຄັ້ງ ບໍ່ຖືກຈ້າງ.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` ແລະ `watch_control_with` ກັບຄືນ `SignalWatch`. `watch_control_with` ເຮັດວຽກຕາມ `ControlEvent` ຕອບສະໜອງ, ເທົ່າກັບ ປິດ `Control` ໃນໄລຍະດຽວກັນ ແລ້ວ ສ້າງລຳດັບຕໍ່. `SignalWatch` ເມື່ອຫາຍ ຈະແຍກໜ້າທີ່ ແລະ ຮັກສາການກວດຈັງຫວະ ທີ່ຄົງຢູ່, ກໍ່ສາມາດເອີ້ນ `cancel`, `abort` ຫຼື `is_finished` ເພື່ອເລີ່ມຢ່າງມີໂປດ ແລະ ກວດສອບສະຖານະ.

### ເຄື່ອງມື

`SignalError` ກວດແຍກສະຖານະສີ່ປະເພດ: `Io` ສ້າງສັນຍານເຄື່ອງມືລະບົບລຸ່ມ, `EmptySet` ສະແດງຄະແນນສັນຍານເປັນສູນ, `Unsupported` ສະແດງລະບົບບໍ່ຮອງຮັບສັນຍານ, `NoRuntime` ສະແດງວ່າຫວຽດປັດຈຸບັນບໍ່ເຂົ້າເກື່ອໄຮ `hio_exec`, ແລະ ເຮັດ `From<SignalError> for io::Error`.
