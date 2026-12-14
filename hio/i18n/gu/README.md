# hio

દરેક કોર માટે સિંગલ-થ્રેડેડ એસિંક્રોનસ રનટાઇમનો ફેકેડ. એપ્લિકેશન ફક્ત આ એક જ crate પર આધાર રાખે છે, પ્લેટફોર્મ બેકએન્ડ કમ્પાઇલ સમયે સ્થિર રીતે પસંદ થાય છે: Linux માટે io_uring અથવા epoll, macOS માટે kqueue, Windows માટે IOCP, બેર-મેટલ માટે બોર્ડ દ્વારા પૂરા પાડવામાં આવતા કમ્પ્લેશન રિંગ.

પેકેજ નામ અને લાઇબ્રેરી નામ બંને `hio` છે. શેડ્યુલિંગ ગ્રુપ, ચેનલ પ્રકારના ટૅગ્સ અને kTLS રૂપાંતરણ જેવા વાયરિંગ સિમ્બોલ્સને `#[doc(hidden)]` તરીકે ચિહ્નિત કરવામાં આવ્યા છે; `DriverCfg`, `PollMode` જેવા બેકએન્ડ કરારો હવે `hio::r#trait` દ્વારા એક્સપોઝ કરવામાં આવે છે, જાહેર સપાટી નીચે મુજબના મોડ્યુલો દ્વારા જ નક્કી થાય છે.

દરેક સ્તર જરૂર પ્રમાણે સક્રિય થાય છે: નેટવર્કિંગ (TCP/UDP/UDS), ફાઈલ, DNS, TLS, HTTP ક્લાયન્ટ, સિગ્નલ, ટાઈમર, ક્રોસ-કોર સ્કેડ્યુલિંગ અને ચેનલ. કોઈ વૈશ્વિક વર્ક-સ્ટેલિંગ નથી, ક્રોસ-કોર સેરેડ સ્ટેટ પણ નથી; દરેક કોર પોતાનું ડ્રાઈવર, બફર પૂલ અને ટાસ્ક ક્યૂ ધરાવે છે, ક્રોસ-કોર ફક્ત મેસેજ અને વેકઅપ દ્વારા સહકાર કરે છે.

## મુખ્ય લક્ષણો

- એકમાત્ર ડિપેન્ડન્સી: એપ્લિકેશન ફક્ત `use hio::...` લખે છે, બેકએન્ડ અને ડોમેન પેકેજ ફિચર દ્વારા સ્ટેટિક રૂપે એસેમ્બલ થાય છે, પ્લેટફોર્મ પસંદગી દરેક કૉલ પર પડતી નથી.
- પ્રતિ-કોર ઍક્સક્લુસિવ: એક `Runtime` એક કોર ચલાવે છે, ટાસ્કને `Send` જરૂરી નથી, ડ્રાઈવર, બફર પૂલ અને ક્યૂ કોઈ પણ થ્રેડમાં ક્રોસ થતા નથી.
- સ્ટેટિક પ્લેટફોર્મ એલિયાસો: `PlatPlatform`, `PlatDriver` અને `PlatTopo` કમ્પાઇલ સમયે લક્ષ્ય સિસ્ટમ સાથે બંધાયેલા હોય છે, અને બિઝનેસ કોડ તેમના આધારે મોનોમોર્ફાઇઝ થાય છે; `PlatWake` એ `local_wake` દ્વારા પરત કરાયેલ વેકઅપ હેન્ડલ છે.
- હાર્ડવેર ટીયર: `RuntimeBuilder` પ્ਰિસેટ અને હાર્ડવેર ડેટેક્શન પ્રમાણે રિંગ ઊંડાઈ, વેઇટિંગ મોડ અને બ્લોકિંગ પૂલ ઊંચાઈ ગણે છે, `Runtime::profile` વાસ્તવિક અસર થયેલ મૂલ્યો રિપોર્ટ કરે છે.
- દ્વિ-મોડ પ્રવેશ: `Runtime::block_on` હેતથી ચલાવેલ, `#[hio::main]` અને `#[hio::test]` કમ્પાઇલ-ટાઇમ પર સિંગલ-કોર અથવા સિમેટ્રિક મલ્ટિ-કોર પ્રવેશ એસેમ્બલ કરે છે.
- ઓર્થોગોનલ ફીચર: નેટવર્કિંગ, ફાઈલ, DNS, TLS, HTTP, સિગ્નલ, ચેનલ, ક્રોસ-કોર મેશ દરેક સ્વતંત્ર રીતે ગેટ થાય છે, સક્રિય ન કરેલ સ્તર ડિપેન્ડન્સિ ગ્રાફમાં પ્રવેશતા નથી.
- બેર-મીટલ ફેસેડ: `target_os = "none"` હેઠળ `#![no_std]` + `alloc` સાથે કંપાઈલ થાય છે, ડોમેન ટાઇપો રાખે છે, હોસ્ટ-મહિત્ત `Runtime` દૂર કરે છે.

## ઉપયોગ અને ઇન્ટરફેસ

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // સિંગલ-કોર રનટાઈમ બનાવો, ઇવેન્ટ લૂપ વર્તમાન થ્રેડ સાથે બાંધાયેલ છે.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // ટાસ્કને Send જરૂરી નથી, Rc અને RefCell જેવા સિંગલ-થ્રેડ સ્ટેટ કેપ્ચર કરી શકાય છે.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### સિંગલ-કોર રનટાઈમ

`Runtime::new` ડિફોલ્ટ કન્ફિગરેશન સાથે બને છે; બેકએન્ડ, ટીયર અથવા કોર પિનિંગ નક્કી કરવા માટે `RuntimeBuilder` વાપરો.

- `RuntimeBuilder::new`: ડિફોલ્ટ `Backend::Auto`, `ProfilePreset::Balanced`, કોર પિનિંગ નથી.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` અને `Iocp`; વર્તમાન પ્લેટફોર્મ દ્વારા ટેસ્ટ ન થતું વેઇટિંગ નક્કી કરવા પર `build` `Unsupported` પાછું કરે છે.
- `preset` / `profile`: ટીયર પસંદ કરો, અથવા સીધું ડિફ્ડ કરેલું `HardwareProfile` ઇન્સ્ટોલ કરો.
- `pin_cpu` / `pin_li` / `numa_local`: એક લોજિકલ કોર, કોરોનો સમૂહ અથવા નજીકના NUMA નોડ સાથે બાંધો.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: ટાઈમ-વ્હીલ ટિક અને રિંગ જેમીટ્રી.
- `build`: `Runtime` બનાવે છે; કર્નલ દ્વારા ટેસ્ટ ન થયેલ પોલિંગ કે રજિસ્ટ્રેશન ફોલબેક થાય છે, અને `profile` તેની સાચી રિપોર્ટિંગ કરે છે.

`Runtime` પ્રદાન કરે છે:

- `block_on`: વર્તમાન થ્રેડ પર future ચલાવે છે, પ્રવેશ દરમિયાન સક્રિય ડ્રાઈવર ક્ષેત્ર બનાવે છે.
- `spawn` / `spawn_in`: `!Send` ટાસ્કને આ કોરના શેડ્યુલિંગ ગ્રુપમાં દાખલ કરો અને પ્રતીક્ષા-યોગ્ય `JoinHandle` પરત કરો; શેડ્યુલિંગ ગ્રુપ અને ક્વોટા ટ્યુનિંગ ઘટકો `hio::rt::tuning` માંથી લેવામાં આવે છે.
- `spawn_blocking`: બ્લોકિંગ કલોઝરને સ્વ-કોરના લેનીએટ સ્ટાર્ટ વર્ક થ્રેડ પૂલમાં સોંપે છે.
- `set_group_share` / `group_share`: સ્કેડ્યુલિંગ ગ્રૂપનું ન્યાયિત હિસ્સો ટેકાવો.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: સ્વ-કોરનું ડ્રાઈવર, ક્ષમતા, ટીયર અને વેકઅપ હેન્ડલ વાંચો.
- `current_driver` / `try_current_driver`: રનટાઈમ અંદર વર્તમાન કોર ડ્રાઈવર પાછું લો.

### સિગ્નલ અને Ctrl+C

`hio::signal` સિગ્નલ સ્ટ્રીમ, એકવારની રાહ, ઓવરલોડ અને શટડાઉન લૉચનું એક્સપોઝર કરે છે, તેમજ ચાલતા રનટાઇમના Ctrl+C એન્ટ્રી પોઇન્ટને અંતર્નિહિત રીતે બાઇન્ડ કરે છે. `ShutdownFlag` Ctrl+Cને (`watch_ctrl_c_shutdown`માં Unixનો `SIGTERM` પણ સામેલ છે) કોર વચ્ચે શેર કરી શકાય તેવા લૉચમાં નોંધે છે; રાહ ન જોઈ શકતા ફ્રેમ લૂપે દરેક ફ્રેમ વચ્ચે માત્ર `hit`નું પોલિંગ કરવાનું હોય છે.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // રનટાઇમની બહાર કૉલ કરવાથી ત્રુટિ પાછી મળે છે; હવે તેને falseમાં સંકોચવામાં આવતી નથી.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // ટર્મિનલ પુનઃસ્થાપિત કરો, સારાંશ પ્રિન્ટ કરો અને પછી બહાર નીકળો.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: લૉચ બનાવવું, પોલિંગ કરવું, સિગ્નલનો પ્રકાર વાંચવો અને હાથથી સેટ તથા રીસેટ કરવું.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: ચાલતા રનટાઇમ પર અનુક્રમે Ctrl+C અને શટડાઉન સિગ્નલની નિહાળણી કરે છે, ડિલિવરીને અસ્તિત્વમાં રહેલા લૉચમાં નોંધે છે અને બૅકએન્ડ `SignalWatch` પાછી આપે છે; રનટાઇમની બહાર કૉલ કરવાથી ત્રુટિ પાછી મળે છે.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: પહેલી ડિલિવરી સમયે એક વાર કૉલબૅક નિષ્પાદિત કરે છે; ટાસ્ક હજુ પણ ચાલતા રનટાઇમને જ સોંપાયેલું રહે છે.

`SignalWatch`ને ડિસ્કાર્ડ કરતાં માત્ર હૅન્ડલ અનરિજિસ્ટર થાય છે; નિહાળણી ટાસ્ક રનટાઇમ સાથે જીવંત રહે છે. રદ કરવાની જરૂર પડે તો તેના `abort`ને કૉલ કરો.

### ફિક્સ્ડ બફર

`hio::fs` બેકએન્ડ દ્વારા પહેલેથી અમલમાં મૂકાયેલા રજિસ્ટર્ડ બફર વાંચન/લેખનને એક્સપોઝ કરે છે; કૉલરને `io_uring` પ્રકારોને નામ આપવાની જરૂર નથી:

- `fixed_buf`: વર્તમાન ડ્રાઇવર રજિસ્ટર્ડ બફરોને ફિક્સ કરે છે કે કેમ; `epoll`, `kqueue` અને IOCP `false` પરત કરે છે, બેર-મેટલમાં આ ફેકેડ સમૂહ પૂરો પાડવામાં આવતો નથી.
- `register_buf_li` / `unregister_buf_li`: સતત મેમરીના એક ભાગને ફિક્સ્ડ બફર તરીકે રજિસ્ટર કરો; રજિસ્ટ્રેશન દરમિયાન આ મેમરીને મુક્ત કરવી અથવા ફરી ફાળવવી ન જોઈએ.

રજિસ્ટ્રેશન પછી, સામાન્ય `read_at` / `write_at` જ્યારે બફર સંપૂર્ણ રીતે કોઈ રજિસ્ટર્ડ સ્લોટની અંદર આવે ત્યારે આપોઆપ `READ_FIXED` / `WRITE_FIXED` પર બદલાઈ જશે, જ્યારે બહાર રહેતા બફર સામાન્ય માર્ગે ચાલુ રહેશે. ફિક્સ્ડ ટ્રાન્સફર હજી પણ બફરની માલિકી ધરાવે છે, ફ્યુચર રદ થાય ત્યારે ડ્રાઇવર બફરને પૂર્ણ થાય ત્યાં સુધી રાખે છે, તેથી વધારાના રો પોઇન્ટર ઇન્ટરફેસની જરૂર પડતી નથી. રજિસ્ટ્રેશન નિષ્ફળ થવાનું સામાન્ય કારણ કર્નલની locked-memory મર્યાદા છે; આ સમયે `fixed_buf` હજી `true` રહે છે, તેથી કૉલરે `register_buf_li` ના રિટર્ન વેલ્યુના આધારે નક્કી કરવું જોઈએ કે રજિસ્ટ્રેશન ચાલુ રાખવું છે કે નહીં. `unregister_buf_li` એ `unsafe` છે: બધા ફિક્સ્ડ ટ્રાન્સફર પૂર્ણ થાય ત્યાં સુધી રાહ જોયા પછી જ અનરજિસ્ટર કરી શકાય.

### મલ્ટી-કોર અને મેક્રો એન્ટ્રિ

`run_each` દરેક કોર માટે બાંધેલ `Runtime` બનાવે છે, એ જ કલોઝર પર સિમેટ્રિક રીતે ચલાવે છે, છેલ્લે કોર ક્રમ પ્રમાણે પરિણામો એકત્રિત કરે છે.

```rust
use hio_trait::Placement;

// 4 કોરોમાં દરેક પોતાનો ઇન્ડેક્સ પાછું કરે છે.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` અને `#[hio::test]` [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) દ્વારા `macro` ફિચર હેઠળ રિ-એક્સપોર્ટ થાય છે. ડિફોલ્ટ `mode = "master"`; `mode = "each"` હોય ત્યારે દરેક કોરે એક કૉપી ચલાવે છે અને કોર 0 નું મૂલ્ય પરત કરે છે.

```rust
use std::io;

// કંપાઈલ-ટાઈમ પર સિંગલ-કોર એન્ટ્રિ એસેમ્બલ કરો.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### HTTP સર્વર

`srv` ફીચર સક્ષમ કર્યા પછી, `hio::srv` `hio_srv`ને ચાલુ પ્લેટફોર્મના ડ્રાઇવર સાથે સ્થિર રીતે બાઇન્ડ કરે છે અને ચાલતા રનટાઇમને અંતર્નિહિત રીતે મેળવતા `Server::bind` તથા `with_ctrl_c` પૂરા પાડે છે:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // નિહાળણી સરનામું રનટાઇમના કોર સાથે બાઇન્ડ થાય છે અને તેની સાથે Ctrl+C લૉચ પણ ઇન્સ્ટોલ થાય છે.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: ચાલુ રનટાઇમના કોર, સ્પષ્ટ નેટવર્ક કોર અથવા પહેલેથી નિહાળી રહેલા સોકેટ સાથે બાઇન્ડ કરો.
- `with_ctrl_c`: માત્ર `serve` દ્વારા એક વાર સક્ષમ કરાતી Ctrl+C / `SIGTERM` નિહાળણી ઇન્સ્ટોલ કરો; આ `ShutdownFlag::new()` પાસ કરવા સમકક્ષ છે.
- `as_inner` / `into_inner`: ડ્રાઇવર પેરામીટર સ્પષ્ટ રીતે ધરાવતો `hio_srv::Server` પાછો મેળવો.
- `with_tls` અને `serve_h3` અનુક્રમે `srv-tls` અને `srv-h3` ફીચર દ્વારા રજૂ થાય છે.

### હાર્ડવેર ટીયર

`ProfilePreset` માં `Balanced`, `Latency`, `Throughput` અને `LowMemory` છે. `Runtime::profile` ડ્રાઈવર દ્વારા વાસ્તવમાં ટેકાવાયેલ રિંગ ઊંડાઈ, `poll_mode`, `napi`, `page_byte` વગેરે પાછું કરે છે; કર્નલ દ્વારા ટેસ્ટ ન થયેલ વિનંતી ફોલબેક મૂલ્ય તરીકે દેખાય છે, વિનંતિનું મૂલ્ય સત્ય તરીકે ન લખાય.

### મોડ્યૂલ રી-એક્સપોર્ટ

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` અને `hio::tty` feature પ્રમાણે અનુરૂપ crate ના પ્રકારો ઉપલબ્ધ કરાવે છે. `hio::rt` એ `Runtime`, `CoreCtx`, `run_each` અને સ્થિર પ્લેટફોર્મ બિનામીઓ (જેમાં `PlatWake` સામેલ છે) પૂરા પાડે છે; તેનું `tuning` ઉપમોડ્યૂલ શેડ્યુલિંગ ગ્રુપ, પ્રીએમ્પ્શન અને કોર-સ્ટેટ ટ્યુનિંગ ઉપલબ્ધ કરાવે છે; `hio::r#trait` એ `DriverCfg`, `PollMode` અને `SetupTier` જેવા બેકએન્ડ કોન્ટ્રાક્ટ્સ પૂરા પાડે છે. `hio::time` એ `sleep`, `timeout`, `interval`, `TimerSlot` અને વૉલ-ક્લોક રીડિંગ પૂરા પાડે છે; `hio::slab` એ ઇન્વેસિવ લિંક્ડ લિસ્ટ, `WakerSlot`, `WeakHookList` અને ડિફરડ ક્યૂનાં પુનઃનિર્યાતનો ઉમેરે છે; `hio::buf` એ `ManagedBuf` અને પૂલિંગ કોપી પ્રિમિટિવ્સનાં પુનઃનિર્યાતનો ઉમેરે છે; `hio::sync` માં `watch` બ્રોડકાસ્ટ ચેનલ સામેલ છે; `hio::topo` એ ટોપોલોજી ડિટેક્શન, ઉપલબ્ધ કોર યાદી અને કોર-બાઇન્ડિંગ પૂરા પાડે છે. `hio::tcp` વધુમાં `listen`, `listen_reused`, `connect` અને `connect_host` પૂરા પાડે છે; `hio::idle`, `idle` feature હેઠળ `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` અને `idle_set_on` પૂરા પાડે છે; `hio::dns`, `tcp` feature હેઠળ `connect_happy` અને `connect_happy_with`નાં પુનઃનિર્યાતનો કરે છે; `hio::tls` એ `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` અને `ktls_compiled`નાં પુનઃનિર્યાતનો કરે છે; `hio::cert`, `cert` feature હેઠળ `hio_cert` અને `hio_cert_trait`નાં એકત્રિત પુનઃનિર્યાતનો કરે છે; `hio::signal` વધુમાં `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` અને `watch_ctrl_c*` પૂરા પાડે છે. થ્રેડ-કન્ટેક્સ્ટ એક્સેસર અને વેક-આફ્ટર હૂક સીધા crate રૂટમાંથી ઉપલબ્ધ છે: `current_driver`, `current_net_core`, `current_resolver` (અને તેના `try_` સ્વરૂપો) તથા `register_wake_hook` / `unregister_wake_hook`.

## ફીચર ગેટિંગ

| ફીચર       | સહ-સક્રિય કરેલ                | નવી ક્ષમતા                                          |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| ડિફૉલ્ટ       | `macro`, `epoll`, `uring`       | `Runtime`, પ્લેટફોર્મ એલિયાસ, મૅક્રો એન્ટ્રી અને ડિફૉલ્ટ ઇવેન્ટ લૂપ            |
| `macro`    | ના                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | ના                              | `hio::sync` સિંગલ-કોર સિંક્રનસ પ્રિમિટિવ                          |
| `mesh`     | ના                              | `hio::mesh` ક્રોસ-કોર સ્કેડ્યુલિંગ                             |
| `chan`     | `hio_chan/rt`                   | `hio::chan` બ્લોકિંગ અને એસિંક્રનસ ચેનલ                       |
| `net`      | બેકએન્ડ `net`                      | `hio::net` સોકેટ ફાઉન્ડેશન                              |
| `tcp`      | `net`                           | `hio::tcp` TCP સ્ટ્રિમ અને લિસનર                        |
| `idle`    | `tcp`, `hio_tcp/idle`           | `hio::idle` ઊંચા ઘનતાવાળું ઇડલ TCP બૅચ લિસનિંગ (સામાન્ય હૉટ-પાથ પર કોઈ ઓવરહેડ વિના) |
| `udp`      | `net`                           | `hio::udp` ડેટાગ્રામ અને બેચ સેન્ડ/રિસિવ                    |
| `uds`      | `net`                           | `hio::uds` Unix ડોમેન સોકેટ                           |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` રિઝોલ્વર                                   |
| `fs`       | બેકએન્ડ `fs`                       | `hio::fs` એસિંક્રનસ ફાઇલ                               |
| `tls`      | `hio_tls`, `hio_req?/tls`       | `hio::tls` યુઝર-સ્પેસ TLS સ્ટ્રીમ                             |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | `hio::cert`નું સિંગલ-કોર ડાયનેમિક સર્ટિફિકેટ કૅશ અને લોડિંગ કોન્ટ્રાક્ટ               |
| `ktls`     | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | હેન્ડશેક પછી વૈકલ્પિક કર્નલ TLS અનલોડ                            |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | `hio::req` HTTP ક્લાયન્ટ                              |
| `req-json` | `req`                           | JSON રિક્વેસ્ટ બોડી                                  |
| `srv`      | `hio_srv`, `tcp`, `signal` | `hio::srv` HTTP સર્વર                              |
| `srv-mw`   | `srv`                          | `hio::srv` સામાન્ય HTTP મિડલવેર                          |
| `srv-tls`  | `srv`、`tls`                   | સર્વર-સાઇડ TLS હેન્ડશેક                                      |
| `srv-h2`   | `srv`                           | HTTP/2 સર્વર                                        |
| `srv-h3`   | `srv-tls`、`udp`                | HTTP/3 સર્વર                                        |
| `srv-cert` | `srv-tls`, `cert`              | SNI પ્રમાણે ડાયનેમિક રીતે સર્ટિફિકેટ વિશ્લેષણ કરતું TLS સર્વર                      |
| `signal`   | `hio_signal`, બેકએન્ડ `signal`     | `hio::signal` સિગ્નલ પ્રવાહ                                 |
| `shm`      | `hio_queue`                     | `hio::shm` શેર્ડ મેમરી                                  |
| `watch`    | બેકએન્ડ `watch`                    | `hio::watch` ડિરેક્ટરી અને માઉન્ટ મોનિટરિંગ                    |
| `proc`     | બેકએન્ડ `proc`                     | `hio::proc` સબપ્રોસેસ                                  |
| `tty`      | બેકએન્ડ `tty`                      | `hio::tty` ટર્મિનલ માહિતી                               |
| `ext`      | `hio_fs`                       | `hio_fs::ext` ફાઇલ સિસ્ટમ એક્સ્ટેન્શન માટેના સુવિધાજનક ફંક્શન                    |
| `bare`     | `hio_bare`                      | બેર-મીટલ બેકએન્ડ                                      |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | `srv-h2`/`srv-h3`/`srv-cert` સામેલ છે, `mock` અને `bare` બાકાત |

`target_os = "none"` પર `bare`、`net`、`fs`、`watch`、`proc`、`tty` અને `shm` સ્લાઇસ કમ્પાઇલ કરી શકાય છે; હોસ્ટ-વિશિષ્ટ `Runtime` તથા `sync`、`chan`、`dns`、`mesh`、`signal`、`tls`、`mock` જેવા હોસ્ટ-લેયર ઘટકો ઉપલબ્ધ નથી, સક્રિય કર્યા પછી કમ્પાઇલ થઈ શકતા નથી (`unresolved import` અથવા `std` અધૂરું).
