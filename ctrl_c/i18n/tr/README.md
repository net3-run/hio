# hio_ctrl_c

Terminal arayüzleri, oyun döngüleri veya çizim programları genellikle kare ortasında `.await` yapamaz; süreç `Ctrl+C` aldığında çıktının ortasında doğrudan sonlandırılır ve terminal durumu zamanında geri yüklenemez.

`hio_ctrl_c`, [hio](https://crates.io/crates/hio) çalışma zamanına tek seferlik bir sinyal dinleyicisi kurar; `Ctrl+C`'yi (Unix'te `SIGTERM`'i de dahil) çekirdekler arası paylaşılabilecek kilitli vana (latch) içinde kayıt eder, uygulama kodu her kare sonunda aktif olarak sorgulama yapar.

Sinyali yakalamak yalnızca sonlandırma zamanını erteletir, çıkış isteğini yutmadan bırakır: sinyal algılandıktan sonra terminali geri yükleme, ilerlemeyi kaydetme veya doğrudan çıkış kararını çağıran taraf verir.

## Kullanım

Örnek kod [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs) dosyasında yer alır.

Çalıştırma komutu: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Ctrl+C bekleyin ve sonucu raporlayın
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

`watch()`, hio çalışma zamanı içinde çalıştırılmalıdır; `false` dönüşü mevcut bir çalışma zamanının bulunmadığını belirtir ve bu durumda işletim sisteminin varsayılan davranışı değişmeden kalır.

### Kare döngüsünde sorgulama

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Bir kare çizin, ardından kesinti alınıp alınmadığını kontrol edin
    if sig.hit() {
      break;
    }
  }
}
```

`hit()`, yalnızca tek bir acquire okuması yapar; bellek ayırmaz, kilit almaz; sıcak yolda her karede çağrılabilir.

### Çekirdekler arası bildirim

`flag()`, alt katmandaki `hio::signal::ShutdownFlag` değerini döndürür; klonlama maliyeti tek bir referans sayımıdır ve diğer yürütme çekirdeklerine veya engellenmiş iş parçacıklarına sorgulama için devredilebilir.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // flag'i çıkışı fark etmesi gereken diğer çekirdeklere devredin
  while !flag.hit() {
    // ...
  }
}
```

### Çıkış öncesinde tek seferlik temizlik

`watch_with`, ilk sinyal alındığında closure'ü çağırır; terminali geri yükleme, diske yazma veya istatistik basma için uygundur; mükerrer sinyaller tekrar tetiklemez.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Terminali geri yükle, ilerlemeyi kaydet
  }));
  // Ana döngü
}
```

Unix `SIGTERM`'i de eşzamanlı dinlemek gerektiğinde `watch_shutdown` veya `watch_shutdown_with` kullanın.

## Arayüz

### CtrlC

Klonlanabilir vana (latch) ve dinleme giriş noktaları.

- `CtrlC::new()`: Boş bir vana oluşturur, sinyal işleyicisi kurmaz.
- `watch()`: Mevcut hio çalışma zamanında `Ctrl+C` dinleyicisini kurar; kurulumun başarılı olup olmadığını döndürür.
- `watch_shutdown()`: Ek olarak Unix `SIGTERM`'i dinler; Windows'ta yalnızca `Ctrl+C` dinlenir.
- `hit()`: Vananın sinyal veya manuel istekle tetiklenip tetiklenmediğini belirtir.
- `set()`: Manuel tetikleme; test, özel tuş ataması veya diğer çıkış kaynaklarını iletmek için kullanılabilir.
- `flag()`: Alt katmandaki `ShutdownFlag` değerini klonlar; diğer çekirdeklerin sorgulaması için.

Her `watch` / `watch_shutdown` çağrısında bağımsız bir dinleme görevi kurulur; görev mevcut çalışma zamanına aittir ve çalışma zamanı yaşam döngüsü boyunca korunur.

### watch_with ve watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Mevcut çalışma zamanında dinleyici kurar ve ilk sinyal alındığında `on_signal`'i bir kez çalıştırır. Closure, sinyal görevi içinde çalışır ve engellenemez; asenkron temizlik gerektiğinde uygulama görevleri kanal üzerinden uyandırılmalıdır.

`false` dönüşü mevcut hio çalışma zamanının bulunmadığını ve dinleyicinin kurulmadığını belirtir.

## hio::signal ile ilişkisi

Vana, `hio::signal::ShutdownFlag` değerini doğrudan yeniden kullanır; ikinci bir kanal veya kilit mekanizması yoktur:

- `CtrlC`, `ShutdownFlag` değerinin ince bir sarmalayıcısıdır; `watch` sırasında mevcut çalışma zamanı sürücüsünü bulmaktan sorumludur.
- Sinyal arka ucu, mükerrer giderme ve çekirdekler arası uyandırma `hio::signal` tarafından sağlanır; bu crate herhangi bir küresel durum kaydetmez.
- Unix ve Windows desteklenir; diğer hedefler derleme sırasında hata verir.
