# hio

فی کور سنگل-تھریڈڈ اسینکرونس رن ٹائم فاسڈ۔ ایپلیکیشن صرف اسی ایک crate پر انحصار کرتی ہے، پلیٹ فارم بیک اینڈ کمپائل ٹائم پر اسٹیٹک طور پر منتخب ہوتا ہے: Linux میں io_uring یا epoll، macOS میں kqueue، Windows میں IOCP، اور بئیر میٹل میں بورڈ کے فراہم کردہ completion ring۔

پیکیج کا نام اور لائبریری کا نام دونوں `hio` ہیں۔ شیڈولنگ گروپس، چینل کی اقسام کے لیبلز اور kTLS کنورژنز جیسے وائرنگ سمبولز کو `#[doc(hidden)]` سے نشان زد کیا گیا ہے؛ `DriverCfg`، `PollMode` وغیرہ جیسے بیک اینڈ معاہدے اب `hio::r#trait` کے ذریعے ظاہر کیے جاتے ہیں، اور عوامی سطح کے لیے درج ذیل ماڈیولز معیار ہیں۔

ہر لیول کو ضرورت کے مطابق فعال کیا جاتا ہے: نیٹ ورکنگ (TCP/UDP/UDS)، فائلز، DNS، TLS، HTTP کلینٹ، سیگنلز، ٹائمرز، کراس-کور شیڈولنگ اور چینلز۔ کوئی گلوبل ورک اسٹیلنگ نہیں، اور نہ ہی کراس-کور شیئرڈ اسٹیٹ؛ ہر کور کے پاس اپنا ڈرائیور، بافر پول اور ٹاسک کوی ہے، کراس-کور محض پیغامات اور واکنگ کے ذریعے تعاون کرتا ہے۔

## بنیادی خصوصیات

- ایک انحصار: ایپ صرف `use hio::...` لکھتی ہے، بیک اینڈ اور ڈومین پیکجز فیچرز کے ذریعے اسٹیٹک طور پر اسمبل ہوتے ہیں، پلیٹ فارم کا انتخاب ہر کال پر نہیں پڑتا۔
- فی کور خصوصی: ایک `Runtime` ایک کور کو چلاتا ہے، ٹاسکوں پر `Send` کی شرط نہیں، ڈرائیور، بافر پول اور کویز کسی بھی تھریڈ کے پار نہیں جاتے۔
- اسٹیٹک پلیٹ فارم عرفی نام: `PlatPlatform`، `PlatDriver` اور `PlatTopo` کمپائل ٹائم پر ہدف سسٹم سے بائنڈ ہوتے ہیں، بزنس کوڈ اسی بنیاد پر مونومورفائز ہوتا ہے؛ `PlatWake` وہ ویک ہینڈل ہے جو `local_wake` واپس کرتا ہے۔
- ہارڈویئر پریفائلز: `RuntimeBuilder` پیش از مقررہ سیٹنگز اور ہارڈویئر ڈٹیکشن کی بنیاد پر رِنگ ڈیتھ، واٹنگ موڈ اور بلاکنگ پول کی حد استنباط کرتا ہے، `Runtime::profile` حقیقی مؤثر اقدار کا اعلان کرتا ہے۔
- دو موڈ انٹری: `Runtime::block_on` سے دستی ڈرائیونگ، `#[hio::main]` اور `#[hio::test]` کمپائل ٹائم پر سنگل کور یا سمیٹرک ملٹی کور انٹری اسمبل کرتے ہیں۔
- باہمی متعارف فیچرز: نیٹ ورکنگ، فائلز، DNS، TLS، HTTP، سیگنلز، چینلز، کراس-کور میش ہر ایک الگ گٹڈ ہیں، غیر فعال لیولز انحصار گراف میں شامل نہیں ہوتے۔
- بیئر میشل فریڈم: `target_os = "none"` کے تحت `#![no_std]` + `alloc` سے کمپائل ہوتا ہے، ڈومین ٹائپس برقرار رہتی ہیں، ہوسٹ مخصوص `Runtime` ہٹا دیا جاتا ہے۔

## استعمال اور انٹرفیس

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // سنگل کور 런ٹائم بنائیں، ایونٹ لوپ موجودہ تھریڈ سے منسلک۔
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // ٹاسکوں کو Send کی ضرورت نہیں، Rc اور RefCell جیسے سنگل تھریڈ اسٹیٹ کپچر کیے جا سکتے ہیں۔
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### سنگل کور 런ٹائم

`Runtime::new` ڈیفالٹ کنفیگریشن سے بنایا جاتا ہے؛ بیک اینڈ، پریفائل یا کور پِننگ مخصوص کرنے کے لیے `RuntimeBuilder` استعمال کریں۔

- `RuntimeBuilder::new`： ڈیفالٹ `Backend::Auto`، `ProfilePreset::Balanced`، کور پِنڈ نہیں۔
- `backend`： `Auto`، `IoUring`، `Epoll`، `Kqueue` اور `Iocp`؛ موجودہ پلیٹ فارم پر اَن سپورٹڈ لوپ منتخب کرنے پر `build` `Unsupported` واپس کرتا ہے۔
- `preset` / `profile`： پریفائل منتخب کریں، یا براہ راست ماخوذ `HardwareProfile` انسٹال کریں۔
- `pin_cpu` / `pin_li` / `numa_local`： ایک لاجکل کور، کورز کا ایک سیٹ، یا قریبی NUMA نود پر منسلک کریں۔
- `tick_ns`، `sq_cap`، `cq_mult`، `fixed_fd_cap`، `submit_all`： ٹائم ورل اسکلیں اور رِنگ جیومیٹری۔
- `build`： `Runtime` بناتا ہے؛ کیورل کے رد کردہ پولنگ یا رجسٹریشن فلیو بیک ہو جاتے ہیں، اور `profile` حقیقی اقدار کی رپورٹ دیتا ہے۔

`Runtime` میں موجود:

- `block_on`： موجودہ تھریڈ پر ایک future چلاتا ہے، داخلے کے دوران ایکٹو ڈرائیور کنٹیکس انسٹال کرتا ہے۔
- `spawn` / `spawn_in`: `!Send` ٹاسک کو اسی کور کے شیڈولنگ گروپ میں قطار میں لگائیں، اور ایک قابلِ انتظار `JoinHandle` واپس کریں؛ شیڈولنگ گروپ اور شیئر ٹیوننگ اجزاء `hio::rt::tuning` سے حاصل کیے جاتے ہیں۔
- `spawn_blocking`： بلاکنگ کلوزور کو اس کور کے لیزلی اسپاؤنڈ ورک تھریڈ پول کو دیتا ہے۔
- `set_group_share` / `group_share`： شیڈولنگ گروپ کے انصافی حصے کو ایڈجسٹ کرتا ہے۔
- `driver`، `cap`، `profile`، `backend`، `pinned_cpu`، `local_wake`، `core_state`： اس کور کے ڈرائیور، صلاحیتیں، پریفائل اور واکنگ ہینڈل پڑھیں۔
- `current_driver` / `try_current_driver`： 런ٹائم اندرونی طور پر موجودہ کور ڈرائیور حاصل کریں۔

### سگنلز اور Ctrl+C

`hio::signal` سگنل اسٹریمز، ایک بار کے انتظار، اوورلوڈ اور کلوزر لچ، نیز موجودہ رن ٹائم کے Ctrl+C انٹری پوائنٹ کی ضمنی بائنڈنگ کو ظاہر کرتا ہے۔ `ShutdownFlag`، Ctrl+C (`watch_ctrl_c_shutdown` میں Unix کا `SIGTERM` بھی شامل ہے) کو کورز کے درمیان مشترکہ کیے جا سکنے والے لچ میں ریکارڈ کرتا ہے؛ ایسے فریم لوپ جو انتظار نہیں کر سکتے، انہیں ہر فریم کے درمیان محض `hit` کو پول کرنا ہوتا ہے۔

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // رن ٹائم کے باہر کال کرنے پر غلطی واپس آتی ہے، اب اسے false میں ٹھوس نہیں کیا جاتا۔
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // ٹرمینل بحال کریں، خلاصہ پرنٹ کریں، پھر باہر نکل جائیں۔
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: لچ بنانا، پول کرنا، سگنل کی قسم پڑھنا، اور دستی طور پر سیٹ یا ری سیٹ کرنا۔
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: موجودہ رن ٹائم پر بالترتیب Ctrl+C اور شٹ ڈاؤن سگنلز پر نگرانی کرنا، وصولی کو موجودہ لچ میں ریکارڈ کرنا اور بیک اینڈ `SignalWatch` واپس کرنا؛ رن ٹائم کے باہر کال کرنے پر غلطی واپس آتی ہے۔
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: پہلی وصولی پر ایک بار کال بیک چلانا، جبکہ ٹاسک اب بھی موجودہ رن ٹائم سے تعلق رکھتا ہے۔

`SignalWatch` کو ڈسکارڈ کرنے پر صرف ہینڈل منقطع ہوتا ہے؛ نگرانی والا ٹاسک رن ٹائم کے ساتھ زندہ رہتا ہے۔ منسوخ کرنے کے لیے اس کا `abort` کال کریں۔

### فکسڈ بفر

`hio::fs` بیک اینڈ میں پہلے سے نافذ شدہ رجسٹرڈ بفر ریڈ/رائٹ کو ظاہر کرتا ہے، کال کرنے والے کو `io_uring` اقسام کے نام رکھنے کی ضرورت نہیں:

- `fixed_buf`: کیا موجودہ ڈرائیور رجسٹرڈ بفرز کو فکس کرتا ہے؛ `epoll`، `kqueue` اور IOCP `false` واپس کرتے ہیں، بئیر میٹل یہ گروپ فاسڈ فراہم نہیں کرتا۔
- `register_buf_li` / `unregister_buf_li`: میموری کے ایک مسلسل قطعے کو فکسڈ بفر کے طور پر رجسٹر کریں؛ رجسٹریشن کے دوران اس میموری کو آزاد یا دوبارہ مختص نہیں کیا جا سکتا۔

رجسٹریشن کے بعد، عام `read_at` / `write_at` خود بخود `READ_FIXED` / `WRITE_FIXED` پر منتقل ہو جائیں گے جب بفر مکمل طور پر کسی رجسٹرڈ سلاٹ کے اندر آ جائے، جبکہ باہر رہنے والے بفرز معمول کے راستے پر چلتے رہیں گے۔ فکسڈ ٹرانسفرز اب بھی بفر کی ملکیت رکھتے ہیں، اور future منسوخ ہونے پر ڈرائیور بفر کو مکمل ہونے تک محفوظ رکھتا ہے، اس لیے کسی اضافی raw pointer انٹرفیس کی ضرورت نہیں۔ رجسٹریشن کی ناکامی کی عام وجہ کرنل کی locked-memory حد ہوتی ہے؛ اس صورت میں `fixed_buf` اب بھی `true` رہتا ہے، اور کال کرنے والے کو `register_buf_li` کی واپسی قدر کی بنیاد پر فیصلہ کرنا چاہیے کہ رجسٹریشن جاری رکھے یا نہیں۔ `unregister_buf_li` `unsafe` ہے: تمام فکسڈ ٹرانسفرز مکمل ہونے کا انتظار کرنا ضروری ہے، اس کے بعد ہی رجسٹریشن ہٹائی جا سکتی ہے۔

### ملٹی کور اور میکرو انٹری

`run_each` ہر کور کے لیے منسلک `Runtime` بناتا ہے، ایک ہی کلوزور پر سیمیٹرکلی چلاتا ہے، آخر میں کور ترتیب کے مطابق نتائج جمع کرتا ہے۔

```rust
use hio_trait::Placement;

// 4 کورز میں سے ہر ایک اپنا انڈیکس واپس کرتا ہے۔
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` اور `#[hio::test]` کو [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) `macro` فیچر کے تحت ری ایکسپورٹ کرتا ہے۔ ڈیفالٹ `mode = "master"` ہے؛ جب `mode = "each"` ہو تو ہر کور اپنا کاپی چلاتا ہے اور کور نمبر 0 کی ویلیو واپس آتی ہے۔

```rust
use std::io;

// کمپائل ٹائم پر سنگل کور انٹری اسمبلا کریں۔
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### HTTP سرور

`srv` فیچر فعال ہونے کے بعد، `hio::srv`، `hio_srv` کو موجودہ پلیٹ فارم ڈرائیور سے مستقل طور پر جوڑتا ہے، اور ضمنی طور پر موجودہ رن ٹائم حاصل کرنے والے `Server::bind` اور `with_ctrl_c` فراہم کرتا ہے:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // سننے کا پتہ رن ٹائم کے مرکزی حصے سے بائنڈ ہوتا ہے، اور اس کے ساتھ Ctrl+C لچ بھی انسٹال ہو جاتی ہے۔
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: موجودہ رن ٹائم مرکزی حصے، صریح نیٹ ورک مرکزی حصے، یا پہلے سے سننے والے سوکٹ سے بائنڈ کرنا۔
- `with_ctrl_c`: صرف `serve` کے ذریعے ایک بار فعال ہونے والی Ctrl+C / `SIGTERM` نگرانی انسٹال کرنا؛ یہ `ShutdownFlag::new()` پاس کرنے کے مساوی ہے۔
- `as_inner` / `into_inner`: ڈرائیور پیرامیٹرز کو صریح طور پر ظاہر کرنے والے `hio_srv::Server` کو واپس حاصل کرنا۔
- `with_tls` اور `serve_h3` بالترتیب `srv-tls` اور `srv-h3` فیچرز کے ذریعے متعارف کرائے جاتے ہیں۔

### ہارڈویئر پریفائلز

`ProfilePreset` میں `Balanced`، `Latency`، `Throughput` اور `LowMemory` ہیں۔ `Runtime::profile` ڈرائیور کے حقیقی طور پر قبول کردہ رِنگ ڈیتھ، `poll_mode`، `napi`، `page_byte` وغیرہ واپس کرتا ہے؛ کیورل کے رد کردہ درخواستوں کی جگہ فلیو بیک ویلیوز آتی ہیں، درخواست شدہ ویلیو کو حقیقت میں نہیں لکھا جاتا۔

### ماڈیولز کی ری ایکسپورٹ

`hio::buf`، `hio::sync`، `hio::mesh`، `hio::chan`، `hio::signal`، `hio::net`، `hio::tcp`، `hio::idle`، `hio::udp`، `hio::uds`، `hio::fs`، `hio::dns`، `hio::tls`، `hio::cert`، `hio::req`، `hio::srv`، `hio::time`، `hio::topo`، `hio::watch`، `hio::shm`، `hio::proc` اور `hio::tty` اپنے فیچرز کے مطابق متعلقہ crate کی اقسام کو ظاہر کرتے ہیں۔ `hio::rt` میں `Runtime`، `CoreCtx`، `run_each` اور اسٹاٹک پلیٹ فارم الیاسز (جن میں `PlatWake` بھی شامل ہے) فراہم ہیں؛ اس کے `tuning` ذیلی ماڈیول شوڈولنگ گروپس، پریمپشن اور کور اسٹیٹ کی ٹیوننگ کو ظاہر کرتا ہے؛ `hio::r#trait` میں `DriverCfg`، `PollMode` اور `SetupTier` جیسے بیک اینڈ معاہدے فراہم ہیں۔ `hio::time` میں `sleep`، `timeout`، `interval`، `TimerSlot` اور وال کلاک ریڈنگ فراہم ہیں؛ `hio::slab` اضافی طور پر انٹروسیو لنکڈ لسٹس، `WakerSlot`، `WeakHookList` اور مؤخر کردہ قطاروں کو دوبارہ صادر کرتا ہے؛ `hio::buf` اضافی طور پر `ManagedBuf` اور پولائزڈ کاپی پریمیٹوز کو دوبارہ صادر کرتا ہے؛ `hio::sync` میں `watch` براڈکاسٹ چینل شامل ہے؛ `hio::topo` میں ٹوپولوجی کی کھوج، دستیاب کورز کی فہرست اور کور بائنڈنگ فراہم ہیں۔ `hio::tcp` مزید `listen`، `listen_reused`، `connect` اور `connect_host` فراہم کرتا ہے؛ `hio::idle` `idle` فیچر کے تحت `IdleTcpSet`، `IdleEvent`، `IdleKey`، `idle_set`، `idle_set_with` اور `idle_set_on` فراہم کرتا ہے؛ `hio::dns` `tcp` فیچر کے تحت `connect_happy` اور `connect_happy_with` کو دوبارہ صادر کرتا ہے؛ `hio::tls` `TlsSplit`، `TlsReadHalf`، `TlsReadIo`، `TlsWriteHalf` اور `ktls_compiled` کو دوبارہ صادر کرتا ہے؛ `hio::cert` `cert` فیچر کے تحت `hio_cert` اور `hio_cert_trait` کو یکجا کرکے دوبارہ صادر کرتا ہے؛ `hio::signal` مزید `ShutdownFlag`، `ReloadFlag`، `PlatSignal`، `PlatControl`، `open_signal`، `open_control`، `watch_reload` اور `watch_ctrl_c*` فراہم کرتا ہے۔ تھریڈ کنٹیکسٹ ایکسیسرز اور ویک کے بعد کے ہُکس یکساں طور پر crate کی رُوٹ سے حاصل کیے جاتے ہیں: `current_driver`، `current_net_core`، `current_resolver` (اور اس کے `try_` ورژنز) نیز `register_wake_hook` / `unregister_wake_hook`۔

## فیچر گٹنگ

| فیچر       | متعلقہ فعال                      | نئی صلاحیتیں                                          |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| ڈیفالٹ       | `macro`، `epoll`، `uring`       | `Runtime`، پلیٹ فارم ایلیاسز، میکرو انٹریز اور ڈیفالٹ ایونٹ لوپ            |
| `macro`    | کوئی نہیں                        | `#[hio::main]`، `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`، `MockRuntimeBuilder`، `run_each_mock` |
| `sync`     | کوئی نہیں                        | `hio::sync` سنگل کور سینکرونائزیشن پرائمیو        |
| `mesh`     | کوئی نہیں                        | `hio::mesh` کراس کور شیڈیولنگ                       |
| `chan`     | `hio_chan/rt`                   | `hio::chan` بلوکنگ اور اسنکرونائزڈ چینلز           |
| `net`      | بیک اینڈ `net`                  | `hio::net` سوکٹ بیس لےئر                            |
| `tcp`      | `net`                           | `hio::tcp` TCP اسٹریمز اور لسننگ                    |
| `idle`    | `tcp`، `hio_tcp/idle`           | `hio::idle` کی اعلیٰ کثافت والی آئیڈل TCP بچھ وار مانیٹرنگ (عام ہاٹ پاتھ پر کوئی اضافی خرچ نہیں) |
| `udp`      | `net`                           | `hio::udp` ڈیٹا گرامز اور بلک سینڈ/ریسیو         |
| `uds`      | `net`                           | `hio::uds` یونکس ڈومین سوکٹس                      |
| `dns`      | `net`، `udp`، `sync`            | `hio::dns` ریsolver                                |
| `fs`       | بیک اینڈ `fs`                 | `hio::fs` اسنکرونائزڈ فائلیں                       |
| `tls`      | `hio_tls`، `hio_req?/tls`       | `hio::tls` کا یوزر اسپیڈ TLS اسٹریم                             |
| `cert`     | `tls`، `hio_cert`، `hio_cert_trait` | `hio::cert` کا سنگل کور ڈائنامک سرٹیفکیٹ کیش اور لوڈنگ معاہدہ               |
| `ktls`     | `tls`، `hio_tls/ktls`، `hio_linux/ktls` | ہینڈ شیک کے بعد اختیاری کرنل TLS اَن لوڈنگ                            |
| `req`      | `tcp`، `dns`، `tls`، `fs`       | `hio::req` ایچ ٹی پی کلاینٹ                        |
| `req-json` | `req`                           | JSON ریکوسٹ باڈی                                      |
| `srv`      | `hio_srv`، `tcp`، `signal` | `hio::srv` HTTP سرور                              |
| `srv-mw`   | `srv`                          | `hio::srv` کا عمومی HTTP مڈل ویئر                          |
| `srv-tls`  | `srv`、`tls`                   | سرور سائیڈ TLS ہینڈ شیک                                      |
| `srv-h2`   | `srv`                           | HTTP/2 سرور سائیڈ                                        |
| `srv-h3`   | `srv-tls`、`udp`                | HTTP/3 سرور سائیڈ                                        |
| `srv-cert` | `srv-tls`، `cert`              | SNI کے مطابق ڈائنامک طور پر سرٹیفکیٹس تحلیل کرنے والا TLS سرور                      |
| `signal`   | `hio_signal`، بیک اینڈ `signal`     | `hio::signal` سیگنل اسٹریم                                 |
| `shm`      | `hio_queue`                     | `hio::shm` شئیرڈ میموری                                  |
| `watch`    | بیک اینڈ `watch`              | `hio::watch` ڈائرکٹری اور ماؤنٹ واچنگ              |
| `proc`     | بیک اینڈ `proc`               | `hio::proc` سب پروسیسز                              |
| `tty`      | بیک اینڈ `tty`                | `hio::tty` ٹرمینل معلومات                            |
| `ext`      | `hio_fs`                       | `hio_fs::ext` فائل سسٹم ایکسٹینشن کے لیے آسان فنکشنز                    |
| `bare`     | `hio_bare`                      | بیئر میٹل بیک اینڈ                                  |
| `full`     | `macro`، `sync`، `mesh`، `chan`، `idle`، `tcp`، `udp`، `uds`، `shm`، `watch`، `ext`، `proc`، `tty`، `signal`، `dns`، `fs`، `tls`، `cert`، `req-json`، `srv-mw`، `srv-h2`، `srv-h3`، `srv-cert` | `srv-h2`/`srv-h3`/`srv-cert` شامل ہیں، `mock` اور `bare` شامل نہیں |

`target_os = "none"` پر `bare`، `net`، `fs`، `watch`، `proc`، `tty` اور `shm` سلائیسیں کمپائل ہو سکتی ہیں؛ میزبان کے مخصوص `Runtime` اور `sync`، `chan`، `dns`، `mesh`، `signal`، `tls`، `mock` وغیرہ میزبان سطح پر دستیاب نہیں، انہیں فعال کرنے پر کمپائل ممکن نہیں (`unresolved import` یا `std` کی عدم موجودگی)۔
