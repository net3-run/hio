# hio_idle

hio'nun yüksek yoğunluklu boşta TCP bağlantı toplu dinleme katmanı, çok sayıda uzun bağlantının bekleme durumunu "bağlantı başına bir asenkron görev" modelinden tek bir sayfalı tablo ve OS toplu çoklu kullandırıma dönüştürür.

Normal yoğun bağlantıların `TcpStream` sıcak yolunda hiçbir özellik kapısı veya ek bayt bulunmaz; sessiz bağlantılar yalnızca `IdleTcpSet<D, T>`'ye taşındıktan sonra sayfa bazlı paketlenerek yerel soketler ve isteğe bağlı satır içi üst bilgi `T` depolanır; böylece çapalamadan ve sıfır görev atamalı `try_recv` / `try_send` / `rearm` kısa çerçeve hızlı yolları desteklenir.

## Bellek ölçüm karşılaştırması

Bağımsız yalıtılmış süreç takımı [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) (içinde `CountingAlloc` global yığın istatistiği ve OS RSS örneklemesi, tüm çalışma zamanı doğrulaması aynı çift yönlü yankı XOR özetini kullanır):

Linux x86_64 (`sea` Ubuntu, 20.000 boş bağlantı, 8 dinleme portu):

| Çalışma zamanı modeli | Boşta yığın artışı (KiB) | Zirve yığın artışı (KiB) | Bağlantı başına yığın kullanımı (B) | Boşta RSS artışı (KiB) | Tümünün kapatılması yığın geri dönüşü |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (bağlantı başına görev + 4 KiB tampon) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (bağlantı başına tamponsuz `readable`) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (bağlantı başına tamponsuz görev) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`, bağlantı başına görev yok)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (yerel, 2.000 boş bağlantı, 8 dinleme portu):

| Çalışma zamanı modeli | Boşta yığın artışı (KiB) | Zirve yığın artışı (KiB) | Bağlantı başına yığın kullanımı (B) | Boşta RSS artışı (KiB) | Tümünün kapatılması yığın geri dönüşü |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

20.000 bağlantı ölçeğinde `hio-idle` kullanıcı modu boşta yığını yalnızca `tokio-buf`'un 1/305'i, `tokio-readable`'in 1/48'idir; zirve tepe statik boşta duruma geriledikten sonra geçici yığın belleğinin %98'inden fazlası serbest bırakılmıştır.

## Temel tasarım

- Kompakt slot depolama: `ParkedUnix<()>` sabit 8 bayt, `ParkedWin<()>` en fazla 40 bayt; `PagedGenSlab<T>`'nin ayırıcısız `[MaybeUninit<T>; 64]` ve `hole_li` $O(1)$ boşluk yeniden kullanımına dayanarak, bağlantılar toplu çapalandıktan sonra görev çerçevesi veya alma tamponu tutulmaz.
- Linux (`epoll_ctl_mod`): Yerleşik `epoll` betimleyicisi `EPOLLONESHOT` ile kullanılır; `clear_read_ready` yalnızca önbellekleşmiş hazır bitlerini gerçekten temizlediğinde ikincil boşaltma tetikler; normal bağlantı `io_uring` ve `epoll` ana yollarında sıfır değişiklik, sıfır koşul.
- macOS (`EV_ONESHOT` yanında taşıma yeniden kurulum): Yerleşik `kqueue` tek tetikleme olarak kaydedilir; olay tetiklenince çekirdek otomatik olarak kaldırır, `rearm` değişiklikleri bir sonraki `kevent64` getirme turunda tek seferde birlikte gönderilir; `close` doğrudan fd'yi kapatır ve `EV_DELETE` sistem çağrısından kaçınır.
- Windows (512 bayt hizalı `WakePage` + sıfır bayt canlılık kontrolü): IOCP'nin tamponsuz sıfır bayt `WSARecv`'i (`ZeroRecvArm` / `ZeroRecvOwner`) kullanılır; sayfalı olmayan bellek havuzu kilitlenmez; her 64 slot bir 512 bayt hizalı `WakePage` paylaşır, `RawWaker` kesin işaretçi izleme ile alt 9 biti maskeleyip sayfa taban adresine doğrudan ulaşır ve kuşak doğrulaması yapar; böylece `Waker` asılı referansı ve ABA tamamen ortadan kaldırılır.
- Satır içi hızlı yol: `try_recv`, `try_send`, `rearm` doğrudan çapalı slot üzerinde engelsiz alım-verim ve yerinde yeniden kurulumu gerçekleştirir; kısa istek yanıtları çapalama kaldırma, yeniden alma ve yeniden kayıt tetiklenmez.
- Sayfa bazlı geri verme: `close` veya `unpark` tüm sayfa boşaltıldıktan sonra, `reclaim_idle()` tamamen boş `Slab` sayfalarını ve Windows `WakePageHandle`'ı dağıtıcıya eşzamanlı olarak serbest bırakır.

## Özellik kapıları

- Varsayılan derleme: yalnızca mevcut ana makine platformu ve `PagedGenSlab` desteği derlenir.
- `mock`: Belirlenebilir bellek arka ucu `MockIdleSet`'i etkinleştirir; platformlar arası çekirdiksiz test ve örnekler için kullanılır.

## Dosya düzeni

- `src/lib.rs`: `IdleKey`, `IdleEvent`, `IdlePollDriver` sözleşmeleri ve birleşik giriş `IdleTcpSet<D, T>`.
- `src/unix.rs`: Linux ve macOS'un ortak kullandığı 8 baytlık `ParkedUnix<T>`, durum bitleri ve `UnixPoller` ana döngüsü.
- `src/linux.rs`: İç içe `epoll` tabanlı `LinuxIdleSet<T>`.
- `src/macos.rs`: `EV_ONESHOT` ve toplu yanında taşıma kuyruğu tabanlı `MacIdleSet<T>`.
- `src/windows.rs`: 512B hizalı `WakePage`, `ZeroRecvOwner` iptal koruması ve `WinIdleSet<T>`.
- `src/mock.rs`: `mock` özelliği altındaki `MockIdleSet<T>`.
- `examples/basic.rs`: Çapalama, hazır olma bekleme, çapalama kaldırma okuma ve sayfa geri toplama içeren tam çalıştırılabilir örnek.

## Kullanım ve arayüz

Aşağıdaki tam çalıştırılabilir örnek `examples/basic.rs` ile eşleşmektedir:

```rust
//! Boşta TCP bağlantılarının `IdleTcpSet`'e çapalanmasının en basit örneği.

use std::{net::SocketAddr, rc::Rc};

use hio_exec::{Executor, spawn_local, yield_now};
use hio_idle::{IdleEvent, IdleKey, idle_set};
use hio_mock::MockDriver;
use hio_net::{NetCore, Unbound};
use hio_tcp::TcpStream;
use hio_trait::{
  AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, NetDriver, SockCfg, SockType, TcpDriver,
};

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let core = NetCore::new(driver);

  exec.block_on(async move {
    let listener = {
      let unbound = core
        .driver()
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open listener");
      let sock = core.driver().sock_adopt(unbound).expect("adopt listener");
      let addr: SocketAddr = "127.0.0.1:0".parse().expect("loopback");
      core.driver().tcp_bind(&sock, addr).expect("bind");
      core.driver().tcp_listen(&sock, 16).expect("listen");
      sock
    };
    let addr = core.driver().tcp_local_addr(&listener).expect("local addr");

    let mut client = TcpStream::connect(core.clone(), addr)
      .await
      .expect("connect");
    let (raw, _) = core
      .driver()
      .tcp_accept_unbound(&listener)
      .await
      .expect("accept");
    let server = TcpStream::from_unbound(core.clone(), Unbound::from_raw(raw)).expect("adopt");

    let mut set = idle_set(core).expect("idle set");
    let key = set.park(server).map_err(|(_, err)| err).expect("park");

    let waiter = spawn_local(async move {
      let mut out = [IdleEvent {
        key: IdleKey::from_u64(0),
        hup: false,
      }; 4];
      let cnt = set.wait_ready(&mut out).await.expect("wait_ready");
      assert_eq!(cnt, 1);
      assert_eq!(out[0].key, key);
      let mut sock = set.unpark(out[0].key).expect("unpark");
      let (res, buf) = sock.read(vec![0u8; 4]).await;
      let n = res.expect("read");
      assert_eq!(&buf[..n], b"hi");
      set.reclaim_idle();
    });

    yield_now().await;
    let (res, _) = client.write(b"hi".to_vec()).await;
    res.expect("write");
    waiter.await.expect("join");
  });
}
```
