# hio_idle

hio ၏ high-density idle TCP connections အတွက် batch polling layer ဖြစ်ပြီး၊ များပြားလှသော long-lived connections များ၏ idle waiting ကို “connection တစ်ခုလျှင် async task တစ်ခု” မှ paged table တစ်ခုထဲနှင့် OS batch multiplexing တစ်ခုထဲသို့ စုစည်းပေးသည်။

ပုံမှန် busy connections များ၏ `TcpStream` hot path တွင် feature gating သို့မဟုတ် ထပ်လောင်း byte များ လုံးဝမထည့်သွင်းပါ; တိတ်ဆိတ်နေသော connections များကို `IdleTcpSet<D, T>` ထဲသို့ရွှေ့ပြီးနောက်မှသာ native sockets နှင့် optional inline metadata `T` ကို page အလိုက်ထုပ်ပိုးသိမ်းဆည်းပြီး၊ unpark လုပ်ရန်မလို၊ task allocation လုံးဝမလိုဘဲ `try_recv` / `try_send` / `rearm` short-frame fast path ကို ပံ့ပိုးပေးသည်။

## Memory အမှန်တကယ်တိုင်းတာမှု နှိုင်းယှဉ်ချက်

သီးသန့် isolated process suite [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) ကို အသုံးပြုထားသည် (`CountingAlloc` global heap statistics နှင့် OS RSS sampling ပါဝင်ပြီး၊ runtime တစ်လျှောက်လုံးတွင် တူညီသော bidirectional echo XOR digest ကို စစ်ဆေးသည်):

Linux x86_64 (`sea` Ubuntu၊ idle connections 20,000 ခု၊ listening ports 8 ခု):

| Runtime model | Idle အခြေအနေ heap တိုးလာမှု (KiB) | Peak heap တိုးလာမှု (KiB) | Connection တစ်ခုလျှင် heap အသုံးပြုမှု (B) | Idle RSS တိုးလာမှု (KiB) | အားလုံးပိတ်ပြီးနောက် heap ပြန်လည်ရယူမှု |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (connection တစ်ခုလျှင် task + 4 KiB buffer) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (connection တစ်ခုလျှင် buffer မပါသော `readable`) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (connection တစ်ခုလျှင် buffer မပါသော task) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`၊ connection တစ်ခုလျှင် task မပါ)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (ဤစက်၊ idle connections 2,000 ခု၊ listening ports 8 ခု):

| Runtime model | Idle အခြေအနေ heap တိုးလာမှု (KiB) | Peak heap တိုးလာမှု (KiB) | Connection တစ်ခုလျှင် heap အသုံးပြုမှု (B) | Idle RSS တိုးလာမှု (KiB) | အားလုံးပိတ်ပြီးနောက် heap ပြန်လည်ရယူမှု |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

Connections 20,000 အရွယ်အစားတွင် `hio-idle` ၏ user-space idle heap သည် `tokio-buf` ၏ 1/305 နှင့် `tokio-readable` ၏ 1/48 သာရှိပြီး၊ peak မှ static idle သို့ပြန်လည်ကျသွားပြီးနောက် transient heap memory ၏ 98% ကျော်ကို လွှတ်ပေးခဲ့သည်။

## အဓိက ဒီဇိုင်း

- Compact slot storage: `ParkedUnix<()>` သည် 8 bytes အတည်ရှိပြီး `ParkedWin<()>` သည် 40 bytes မကျော်ပါ; `PagedGenSlab<T>` ၏ discriminant မပါသော `[MaybeUninit<T>; 64]` နှင့် `hole_li` $O(1)$ hole ပြန်လည်အသုံးပြုမှုကိုအခြေခံထားသောကြောင့်၊ connections များကို batch အနေဖြင့် park လုပ်ပြီးနောက် task frames သို့မဟုတ် receive buffers များကို ဆက်လက်မထိန်းသိမ်းပါ။
- Linux (`epoll_ctl_mod`): embedded `epoll` descriptor ကို `EPOLLONESHOT` နှင့်အတူအသုံးပြုပြီး၊ `clear_read_ready` သည် cached ready bit ကို တကယ်ရှင်းလင်းပြီးသောအခါမှသာ ဒုတိယ drain ကို trigger လုပ်သည်; ပုံမှန် connections များအတွက် `io_uring` နှင့် `epoll` main paths မှာ ပြောင်းလဲမှုလုံးဝမရှိ၊ စစ်ဆေးမှုလုံးဝမလိုပါ။
- macOS (`EV_ONESHOT` piggyback rearm): embedded `kqueue` ကို one-shot အဖြစ်မှတ်ပုံတင်ထားပြီး၊ event trigger ဖြစ်သည်နှင့် kernel အတွင်း အလိုအလျောက်ဖယ်ရှားခံရသည်။ `rearm` ပြောင်းလဲမှုများကို batch ထဲသို့ထား၍ နောက် `kevent64` fetch တစ်ကြိမ်တွင် တစ်ခါတည်း piggyback submit လုပ်ပြီး၊ `close` အချိန်တွင် fd ကိုတိုက်ရိုက်ပိတ်သောကြောင့် `EV_DELETE` system call ကို လျှော့ချနိုင်သည်။
- Windows (512-byte aligned `WakePage` + zero-byte liveness probe): IOCP bufferless zero-byte `WSARecv` (`ZeroRecvArm` / `ZeroRecvOwner`) ကို အသုံးပြုပြီး non-paged memory pool ကို lock မလုပ်ပါ; slots 64 ခုစီသည် 512-byte aligned `WakePage` တစ်ခုကို မျှဝေအသုံးပြုပြီး၊ `RawWaker` သည် strict pointer provenance အတိုင်း low 9 bits များကို mask လုပ်ကာ page base သို့တိုက်ရိုက်ရောက်ရှိပြီး generation ကိုစစ်ဆေးသောကြောင့် `Waker` dangling နှင့် ABA ကို လုံးဝကာကွယ်ပေးသည်။
- Inline fast path: `try_recv`၊ `try_send`၊ `rearm` တို့သည် parked slots ပေါ်တွင် non-blocking ပေးပို့/လက်ခံမှုနှင့် in-place rearm ကို တိုက်ရိုက်လုပ်ဆောင်ပြီး၊ short request ၏ response ပြန်ပို့ရာတွင် unpark၊ re-poll နှင့် ပြန်လည်မှတ်ပုံတင်မှုများ को မ�.trigger ပါ။
- Page-level ပြန်လည်ပေးအပ်မှု: `close` သို့မဟုတ် `unpark` ကြောင့် page တစ်ခုလုံးလွတ်သွားပြီးနောက်၊ `reclaim_idle()` ကိုခေါ်၍ လုံးဝလွတ်နေသော `Slab` pages များနှင့် Windows `WakePageHandle` ကို allocator ဆီ synchronous အနေဖြင့်ပြန်လည်လွှတ်ပေးသည်။

## Feature gating

- Default build: လက်ရှိ host platform နှင့် `PagedGenSlab` support ကိုသာ compile လုပ်သည်။
- `mock`: Deterministic memory backend `MockIdleSet` ကိုဖွင့်၍၊ kernel မလိုဘဲ cross-platform tests နှင့် examples များတွင် အသုံးပြုနိုင်သည်။

## ဖိုင်ဖွဲ့စည်းပုံ

- `src/lib.rs`: `IdleKey`၊ `IdleEvent`၊ `IdlePollDriver` contract များနှင့် unified entry `IdleTcpSet<D, T>`။
- `src/unix.rs`: Linux နှင့် macOS ဘုံအသုံးပြုသော 8-byte `ParkedUnix<T>`၊ state bits နှင့် `UnixPoller` main loop။
- `src/linux.rs`: Nested `epoll` ကိုအခြေခံထားသော `LinuxIdleSet<T>`။
- `src/macos.rs`: `EV_ONESHOT` နှင့် batch piggyback queue ကိုအခြေခံထားသော `MacIdleSet<T>`။
- `src/windows.rs`: 512B aligned `WakePage`၊ `ZeroRecvOwner` cancellation guard နှင့် `WinIdleSet<T>`။
- `src/mock.rs`: `mock` feature အောက်ရှိ `MockIdleSet<T>`။
- `examples/basic.rs`: Park လုပ်ခြင်း၊ readiness စောင့်ဆိုင်းခြင်း၊ unpark လုပ်ပြီးဖတ်ခြင်းနှင့် page reclaim လုပ်ခြင်းတို့အတွက် အပြည့်အစုံ run နိုင်သောနမူနာ။

## အသုံးပြုမှုနှင့် Interface များ

အောက်ပါ အပြည့်အစုံ run နိုင်သောနမူနာသည် `examples/basic.rs` နှင့် ကိုက်ညီသည်:

```rust
//! Idle TCP connections များကို `IdleTcpSet` တွင် park လုပ်ခြင်းအတွက် အနည်းဆုံးနမူနာ။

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
