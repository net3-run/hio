# hio_idle

hio کی اعلیٰ کثافت والی آئیڈل TCP کنکشن بیچ لسننگ لیئر، جو لاکھوں لمبے کنکشنز کا آئیڈل انتظار "ہر کنکشن پر ایک اسیںکرونس ٹاسک" سے کم کر کے ایک واحد پیجزڈ ٹیبل اور OS بیچ ملٹی پلیکسیشن پر مرکوز کر دیتی ہے۔

عام مصروف کنکشنز کے `TcpStream` ہاٹ پاتھ پر کوئی بھی فیچر گیٹنگ یا اضافی بائٹس متعارف نہیں کی جاتیں؛ صرف خاموش کنکشن کو `IdleTcpSet<D, T>` میں منتقل کرنے کے بعد، نیٹو سکیٹ اور اختیاری ان لائن میٹا ڈیٹا `T` کو پیج وار پیکنگ کر کے ذخیرہ کیا جاتا ہے، اور ان پینک، زیرو ٹاسک الاکیشن والے `try_recv` / `try_send` / `rearm` شارٹ فریم فاسٹ پاتھ کی سہولت ملتی ہے۔

## میموری ناپ کا عملی موازنہ

الگ تھلگ پروسیس سٹ [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) استعمال کیا گیا (جس میں `CountingAlloc` گلوبل ہِپ اسٹیٹسٹکس اور OS RSS نمونہ برداری شامل ہیں، تمام رن ٹائم میں یکساں دو طرفہ ایکو XOR سرمری کی تصدیق)：

Linux x86_64 (`sea` Ubuntu، 20,000 آئیڈل کنکشنز، 8 لسننگ پورٹس)：

| رن ٹائم ماڈل | آئیڈل ہِپ اضافہ (KiB) | عروج ہِپ اضافہ (KiB) | فی کنکشن ہِپ استعمال (B) | آئیڈل RSS اضافہ (KiB) | مکمل بند کرنے پر ہِپ ری کلیم |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (فی کنکشن ٹاسک + 4 KiB بفر) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (فی کنکشن بفرلہ `readable`) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (فی کنکشن بفرلہ ٹاسک) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`، فی کنکشن ٹاسک نہیں)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (لیکل مشین، 2,000 آئیڈل کنکشنز، 8 لسننگ پورٹس)：

| رن ٹائم ماڈل | آئیڈل ہِپ اضافہ (KiB) | عروج ہِپ اضافہ (KiB) | فی کنکشن ہِپ استعمال (B) | آئیڈل RSS اضافہ (KiB) | مکمل بند کرنے پر ہِپ ری کلیم |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

20,000 کنکشنز کے پیمانے پر، `hio-idle` کا یوزر اسٹیٹ آئیڈل ہِپ صرف `tokio-buf` کا 1/305 اور `tokio-readable` کا 1/48 ہے، عروج کی لہر ختم ہو کر اسٹATIC آئیڈل کی طرف واپسی پر 98% سے زائد عارضی ہِپ میموری واپس رہی ہے۔

## بنیادی ڈیزائن

- مختصر سلاٹ اسٹوریج: `ParkedUnix<()>` متعین 8 بائٹس، `ParkedWin<()>` 40 بائٹس سے زائد نہیں؛ `PagedGenSlab<T>` کی بغیر ڈسکریمینیٹر `[MaybeUninit<T>; 64]` اور `hole_li` $O(1)$ حلیٰ دوبارہ استعمال پر مبنی، کنکشن بیچ پارکنگ کے بعد کوئی ٹاسک فریم یا ریسیپ بفر برقرار نہیں رکھا جاتا۔
- Linux (`epoll_ctl_mod`): درج ذیل `epoll` ڈیسکرپٹر کے ساتھ `EPOLLONESHOT` استعمال کیا جاتا ہے، `clear_read_ready` صرف تب دوسری بار ڈریننگ کا اشارہ دیتا ہے جب اسٹیشنڈ ریڈی بٹس واقعی صاف کیے گئے ہوں؛ عام کنکشنز کے `io_uring` اور `epoll` مرکزی پاتھ پر کوئی تبدیلی، کوئی جانچ نہیں۔
- macOS (`EV_ONESHOT` ساٹربائی ری آرم): درج ذیل `kqueue` رجسٹری ایک بار ٹریگر ہوتے ہیں، ایونٹ ٹریگر ہوتے ہی کنول خودکار طور پر ہٹا دیتا ہے، `rearm` میں تبدیلیاں بیچ میں رکھ کر اگلے `kevent64` پُل میں ایک بار ساٹربائی جمع کیں، `close` پر براہِ راست fd بند کر کے `EV_DELETE` سسٹم کال سے بچا جاتا ہے۔
- Windows (512 بائٹ الائنڈ `WakePage` + زیرو بائٹ لائیو چیک): IOCP کے بغیر بفر والے زیرو بائٹ `WSARecv` (`ZeroRecvArm` / `ZeroRecvOwner`) کا استعمال کرتے ہوئے، نان پیجزڈ میموری پول کو لاگ نہیں کیا جاتا؛ ہر 64 سلاٹس ایک 512 بائٹ الائنڈ `WakePage` شیئر کرتے ہیں، `RawWaker` سختی سے پوائنٹر ٹریسنگ سے نچلے 9 بیٹس کو ماسک کر کے سیدھا پیج بیز پر پہنچتا ہے اور جنریشن کی تصدیق کرتا ہے، `Waker` ڈیورگ اور ABA کو ختم کر دیتا ہے۔
- ان لائن فاسٹ پاتھ: `try_recv`، `try_send`، `rearm` براہِ راست پارکڈ سلاٹ پر نان بلاکنگ آئی/او اور ان پلاس ری آرم کرتے ہیں، شارٹ ریkwesٹ ریپلئیز کے لیے ان پینک، ری سیمپلنگ اور دوبارہ رجسٹریشن کی ضرورت نہیں ہوتی۔
- پیج لیول ری کلیم: `close` یا `unpark` کسی مکمل پیج کو خالی کرنے پر، `reclaim_idle()` کال کر کے خالی `Slab` پیجز اور Windows `WakePageHandle` کو براہِ راست ایلاکیٹر کو واپس کیا جاتا ہے۔

## فیچر گیٹنگ

- ڈیفالٹ بلڈ: صرف موجودہ ہوسٹ پلیٹ فارم اور `PagedGenSlab` سپورٹ کمپائل ہوتی ہے۔
- `mock`: تعیناتی میموری بیک اینڈ `MockIdleSet` فعال کیا جاتا ہے، کراس پلیٹ فارم کورلہ ٹیسٹس اور مثالوں کے لیے۔

## فائل لے آؤٹ

- `src/lib.rs`: `IdleKey`، `IdleEvent`، `IdlePollDriver` کنٹریکٹس اور یکساں انٹری پوائنٹ `IdleTcpSet<D, T>`۔
- `src/unix.rs`: Linux اور macOS دونوں کے لیے مشترک 8 بائٹ `ParkedUnix<T>`، سٹیٹ بیٹس اور `UnixPoller` مرکزی لوپ۔
- `src/linux.rs`: نیسٹڈ `epoll` پر مبنی `LinuxIdleSet<T>`۔
- `src/macos.rs`: `EV_ONESHOT` اور بیچ ساٹربائی کیو پر مبنی `MacIdleSet<T>`۔
- `src/windows.rs`: 512B الائنڈ `WakePage`، `ZeroRecvOwner` کینسل گارڈ اور `WinIdleSet<T>`۔
- `src/mock.rs`: `mock` فیچر کے تحت `MockIdleSet<T>`۔
- `examples/basic.rs`: پارکنگ، ریڈی پر انتظار، انپینک ریڈنگ اور پیج ری کلیم کا مکمل چلنے والا نمونہ۔

## استعمال اور انٹرفیس

درج ذیل مکمل چلنے والا نمونہ `examples/basic.rs` سے مطابقت رکھتا ہے:

```rust
//! آئیڈل TCP کنکشن کو `IdleTcpSet` میں پارک کرنے کا کم از کم نمونہ۔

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
