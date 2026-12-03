# hio_ctrl_c

Terminal interfeysləri, oyun dövrüləri və ya render proqramları adətən kadrın ortasında `.await` edə bilmir; proses `Ctrl+C` aldığında çıxışın ortasında birbaşa tələ qədilir və terminal vəziyyəti bərpa olunmağa bərabir.

`hio_ctrl_c` [hio](https://crates.io/crates/hio) işləmə rejimində bir dəfəlik siqnal dinləyicisi quraşdırır; `Ctrl+C`-i (həmçinin Unix-də `SIGTERM`) nüvələr arası bölüşdürülə bilən blokumsuz qıfılda qeydə alır, biznes kodu isə hər kadrın sonunda aktiv surətdə sorğu apara bilər.

Siqnalı kəsmə yalnız sonlandırma anını gecikdirir, çıxış tələbini yutmur: siqnal aşkar olunduqda terminalı bərpa etmək, irəliyi saxlamaq və ya birbaşa çıxmaq çağırıcı tərəfindən müəyyən edilir.

## İstifadə

Demasi kodu [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs)-də göstərilib.

İşletmə əmri: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Ctrl+C gözlə və nəticəni bildir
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

`watch()` hio işləmə rejiminin daxilində işləməlidir; `false` qaytarılması hazırda işləmə rejiminin olmadığını göstərir, bu zaman əməliyyat sisteminin standart davranışı dəyişməz qalır.

### Kadr dövründə sorğu

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Bir kadr çək, sonra kəsilmənin alınıb-alınmadığını yoxla
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` yalnız bir dəfə acquire oxuma işi aparır, ayırma etmir, bloklama etmir; isti yolun hər kadrında çağırıla bilər.

### Nüvələr arası bildiriş

`flag()` əsas `hio::signal::ShutdownFlag` qaytarır; klonlama xərci bir istinad sayacıdır, digər icra nüvələrinə və ya bloklayan axınlara sorğu üçün verə bilər.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // flag-ı çıxışı hiss etməli digər nüvələrə ötür
  while !flag.hit() {
    // ...
  }
}
```

### Çıxışdan əvvəl təmizləməni bir dəfə icra et

`watch_with` ilk siqnal alındıqda closure-u çağırır; terminalı bərpa etmək, diska yazmaq və ya statistika çap etmək üçün uygundur; təkrar siqnallar yenidən tetiklənmir.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Terminalı bərpa et, irəliyi saxla
  }));
  // Əsas dövr
}
```

Unix `SIGTERM`-i eyni vaxtda dinləmək lazım olduqda `watch_shutdown` və ya `watch_shutdown_with` istifadə edin.

## İnterfeys

### CtrlC

Klonlanabilən qıfıl və dinləmə giriş nöqtəsi.

- `CtrlC::new()`: boş qıfıl yaradılır, siqnal müalicəçisi quraşdırılmır.
- `watch()`: cari hio işləmə rejiminə `Ctrl+C` dinləyicisi quraşdırır, quraşdırma uğurlu olub-olmadığını qaytarır.
- `watch_shutdown()`: əlavə olaraq Unix `SIGTERM`-i dinləyir, Windows-da isə yalnız `Ctrl+C` dinləyir.
- `hit()`: qıfıl siqnal və ya əl ilə tələb vasitəsilə qoyulub-qoyulmadığını göstərir.
- `set()`: əl ilə qoy; test, özəl düymə və ya digər çıxış mənbələrini ötürmək üçün istifadə oluna bilər.
- `flag()`: əsas `ShutdownFlag`-ı klonlayır, digər nüvələrin sorğu etməsi üçün.

Hər `watch` / `watch_shutdown` çağırışı müstəqil dinləmə tapşırığı quraşdırır; tapşırık cari işləmə rejiminə məxsusdur və işləmə rejimi ömrü ərzində qorunur.

### watch_with və watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Cari işləmə rejiminə dinləyici quraşdırır və ilk siqnal alındıqda `on_signal`-i bir dəfə icra edir. Closure siqnal tapşırığında işləyir, bloklama qadağandır; async təmizləmə lazım olduqda biznes tapşırığını kanal vasitəsilə oyatmalısınız.

`false` qaytarılması hazırda hio işləmə rejiminin olmadığını və dinləyicin quraşdırılmadığını göstərir.

## hio::signal ilə əlaqə

Qıfıl birbaşa `hio::signal::ShutdownFlag`-dan istifadə edir, ikinci kanal və ya qıfıl yoxdur:

- `CtrlC` `ShutdownFlag`-ın incə qabığıdır, `watch` zamanı cari işləmə rejimi sürücüsünü tapmaqdan məsuldur.
- Siqnal arxa planı, dublikatları aradan qaldırma və nüvələr arası oyatma `hio::signal` tərəfindən təmin edilir; bu crate heç bir global vəziyyət qeydiyyatdan keçirir.
- Unix və Windows dəstəklənir; digər hədəflər kompilasiya zamanı xəta verir.
