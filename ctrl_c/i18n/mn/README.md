# hio_ctrl_c

Терминалын хучирлаг, тоглоомын эргэлт эсвэл рэндерийн програм ихэвчлэн фреймийн дунд `.await` хийж чадахгүй. Процесс `Ctrl+C` хүлээж авахад гаргалтын явцад шууд унтраагдана, терминалын төлөвийг цаг тухайгаар сэргээх боломжгүй.

`hio_ctrl_c` нь [hio](https://crates.io/crates/hio) runtime-д нэг удаагийн сигнал сонсогчийг суулгаж, `Ctrl+C`-ийг (мөн Unix-ийн `SIGTERM`-ийг) олон цогцос бүдүүр хуваалцахад зориулагдсан lock-free latch-д бичнэ; бизнесийн код нь фрейм тус бүр эцэслэхэд идэвхгүрлээр poll хийхэд л хангалуун.

Сигналыг саатулах нь унтраах хугацааг л хойшлуулна, гарах хүсэлтийг идэхгүй: сигнал илэрхийлэгдэхэд дуудсан тал терминал сэргээх, явцаа хадгалах эсвэл шууд гарахыг шийднэ.

## Хэрэглэх

Демо код [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs)-д байна.

Ажиллуулах команда: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Ctrl+C хүлээж, үр дүнг тайлбарлах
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

`watch()`-г hio runtime дотор ажиллуулах ёстой; `false` буцааж ирвэл одоо runtime байхгүйг, энэ үед ОС-ийн дараах тайлбарлага хэвээр үлдэнэ.

### Фрейм эргэлтэд poll хийх

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Нэг фрейм зураад дараахад interrupt ирснийг шалгах
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` нь acquire уншлагаас зөвхөн нэг удаа хийнэ, allocation, lock хийхгүй; hot path дээр фрейм бүрд дуудах боломжтой.

### Цогцос бүдүүр мэдэгдэх

`flag()` нь доорхой `hio::signal::ShutdownFlag`-ийг буцааж ирнэ; clone зардал нь нэг reference count-ээр хэмжигдэж, өөр цогцос эсвэл blocking thread-д poll хийхэд өгч болно.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Гарахыг мэдрэх ёстой өөр цогцосод flag-ийг өгөх
  while !flag.hit() {
    // ...
  }
}
```

### Гаралтаас өмнө нэг удаа цэвэрлэх

`watch_with` нь анхны сигнал ирэхэд closure-г дуудна; терминал сэргээх, диск руу бичих эсвэл статистик хэвлэхэд тохиромжтой. Давхардсан сигнал дахин идэвхжүүлэхгүй.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Терминал сэргээх, явцаа хадгалах
  }));
  // Үндсэн эргэлт
}
```

Unix `SIGTERM`-ийг нэгэн зэрэг сонсох хэрэгтэй бол `watch_shutdown` эсвэл `watch_shutdown_with` хэрэглэнэ.

## Интерфейс

### CtrlC

Clone хийх боломжтой latch болон сонсогчын оролтын цэг.

- `CtrlC::new()`: холbose latch үүсгэнэ, сигнал handler суугагүй.
- `watch()`: одоогийн hio runtime-д `Ctrl+C`-ийн сонсогчийг суулгаж, амжилттай суусааныг буцааж ирнэ.
- `watch_shutdown()`: нэмж Unix `SIGTERM`-ийг сонсоно; Windows-д зөвхөн `Ctrl+C`-ийг сонсоно.
- `hit()`: latch нь сигнал эсвэл гарын хүсэлтээр болгогдсон эсэх.
- `set()`: гарын болголт; тест, өөрийн хавчирга эсвэл өөр гарах эх үүсвэрийг хөрвүүлэхэд хэрэглэнэ.
- `flag()`: доорхой `ShutdownFlag`-ийг clone хийж, өөр цогцосын poll хийхэд өгнө.

`watch` / `watch_shutdown`-ийг дуудан бүр бие даасан сонсогчийн даалгаврыг суулгана; даалгавар нь одоогийн runtime-д хамаатай бөгөөд runtime-ийн мөргүйн замд хэвээр үлдэнэ.

### watch_with болон watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Одоогийн runtime-д сонсогчийг суулгаж, анхны сигнал ирэхэд `on_signal`-ийг нэг удаа гүйцэтгэнэ. Closure нь сигнал даалгаварт ажиллана, blocking хийж болохгүй; async цэвэрлэлт хэрэгтэй бол channel-ээр бизнесийн даалгаврыг ойлуулна.

`false` буцааж ирвэл одоо hio runtime байхгүйг, сонсогч суугагүйг хэлнэ.

## hio::signal-тэй холбоо

Latch нь шууд `hio::signal::ShutdownFlag`-ийг хэрэглэнэ; хоёр дахин channel эсвэл lock байхгүй:

- `CtrlC` нь `ShutdownFlag`-ийн энэвхлэгдсэн wrapper; `watch`-ийн үед одоогийн runtime driver-ийг олох даалгавартай.
- Сигналын backend, давхардлыг арилгах болон цогцос бүдүүр ойлохыг `hio::signal` өгнө; энэ crate нь ямар ч global state бүртгэхгүй.
- Unix ба Windows-ийг дэмжнэ; бусад target компиляциин үед алдаа гаргана.
