# hio

Faswyd amynegol rhedegyn amser bob trwch-craidd. Mae aplicationau'n dibynnu dim ond ar y crate hwn; dewisir cefndir platfform yn statig ar gompilau: mae Linux yn defnyddio io_uring neu epoll, mae macOS yn defnyddio kqueue, mae Windows yn defnyddio IOCP, a mae metel eang yn defnyddio cylch gorffeniadau a ddarperir gan y bledr.

Mae pob haen yn cael ei chael yn ôl y galw: rhwyd (TCP/UDP/UDS), ffeiliau, DNS, TLS, cleient HTTP, signalau, timeri, olyniant rhwng-choel ac ebylon. Nid oes drysaw gweithio cyffredinol, na statws cydweithredol rhwng-choel; mae pob craidd yn berchen ar ei gyrru ei hun, ei bwn bwffor a'i chwestiwn tasgau, ac nid drwy negeseuon a rhybu y cydweithredu rhwng-choel.

## Nodweddau craidd

- Dibyniaeth sengl: mae aplicationau'n ysgrifennu dim ond `use hio::...`, cewir cefndir a bachau maes gan nodweddion yn statig, nid yw dewis platfform yn lwybr i bob galw.
- Craidd unig: mae `Runtime` un yn gyrru craidd un, nid oes angen `Send` ar dasgau, a nid yw cyrru, pwn bwffor na chwestiwn yn crossio trwch.
- Enwau alies platfform statig: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` yn rhwymo'r system darged ar gompilau, mae cod busnes yn cael ei monotaiddio yn ôl hyn.
- Lefelau cydrannau caled: mae `RuntimeBuilder` yn deillio dyfnder cylch, dull aros a thaffarn pwmp gwrthgloi yn ôl rhagosodiad a darganfod cydrannau caled, mae `Runtime::profile` yn adrodd y gwerthoedd effeithiol gofannol.
- Mewnsafellau dwbl: mae `Runtime::block_on` yn gyrru llaw, mae `#[hio::main]` a `#[hio::test]` yn cyfuno mewnsafell un-choel neu aml-choel cymesur ar gompilau.
- Nodweddion perpendicolr: rhwyd, ffeiliau, DNS, TLS, HTTP, signalau, ebylon a rhwyll rhwng-choel, pob un wedi'i gatoi'n annibynnol; nid yw haenau anweithredol yn mynd i ffin dibyniaeth.
- Faswyd metel eang: dan `target_os = "none"`, caiff ei gympilo gyda `#![no_std]` + `alloc`, caiff mathau maes eu cadw, a `Runtime` arbenig-gynllun yn cael ei ddileu.

## Defnydd ac rhyngwyneb

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Adeiladu rhedegyn amser un-choel, mae'r cylch digwyddiadau wedi'i rhwymo i'r trwch cyfredol.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Nid oes angen Send ar dasgau, gellir dal statau trwch sengl fel Rc a RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Rhedegyn amser un-choel

Mae `Runtime::new` yn adeiladu gyda chonfigiur dyleu; wrth benderfynu cefndir, lefel neu rhyng-choel, defnyddiwch `RuntimeBuilder`.

- `RuntimeBuilder::new`: `Backend::Auto` a `ProfilePreset::Balanced` yn ddyleu, dim rhyng-choel.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` a `Iocp`; pan nodir cylch na gefnogir ar y platfform cyfredol, mae `build` yn dychwelyd `Unsupported`.
- `preset` / `profile`: dewis lefel, neu osod `HardwareProfile` a ddeilliwyd yn uniongyrchol.
- `pin_cpu` / `pin_li` / `numa_local`: rhwymo craidd rhyngweithiol unig, set o goelau neu nod NUMA agosaf.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: graddfeydd cylch amser a geometreg cylch.
- `build`: creu `Runtime`; poll neu gofrestr a wrthwyddir gan y craidd yn adfer, ac mae `profile` yn adrodd yn gywir.

Mae `Runtime` yn darparu:

- `block_on`: cyrru dyfodol ar y trwch cyfredol, gosod cyd-destun gyrru gweithredol wrth fewnigo.
- `spawn` / `spawn_in`: gosod tasg `!Send` i grŵp olynol y craidd lleol, yn dychwelyd `JoinHandle` a ellir aros amdano.
- `spawn_blocking`: rhoi cau gwrthgloi i bwmp trwyddo gweithio y mae'r craidd lleol yn ei deilino'n araf.
- `set_group_share` / `group_share`: addasu rhannu tegr y grŵp olynol.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: darllen cyrru, gallu, lefel a llawr rhybu y craidd lleol.
- `current_driver` / `try_current_driver`: tynnu cyrru'r craidd cyfredol o fewn y rhedegyn.

### Aml-choel a mewnsafellau macro

Mae `run_each` yn adeiladu `Runtime` cysylltiedig ar gyfer pob craidd, yn gweithredu ar yr un cau yn gyfartalog, ac yn casglu canlyniadau yn ôl drefn y coelau yn olaf.

```rust
use hio_trait::Placement;

// Mae pob un o 4 choel yn dychwelyd ei hyrwydd ei hun.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

Mae `#[hio::main]` a `#[hio::test]` yn cael eu hail-allforio gan [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) o dan nodwedd `macro`. Yn ddyleu `mode = "master"`; pan `mode = "each"`, mae pob craidd yn gweithredu copï ceid arall, yn dychwelyd gwerth y craidd 0.

```rust
use std::io;

// Cyfuno mewnsafell un-choel ar gompilau.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Lefelau cydrannau caled

Mae gan `ProfilePreset` `Balanced`, `Latency`, `Throughput` a `LowMemory`. Mae `Runtime::profile` yn dychwelyd dyfnder cylch a dderhannir gan y gyrru mewn gwirionedd, `poll_mode`, `napi`, `page_byte` ac eraill; mae gofynion a wrthwyddir gan y craidd yn ymddangos fel gwerthoedd adferol, dim yn ysgrifennu'r gwerth a ofynnwyd fel ffact.

### Ail-allforiad modylebau

Mae `hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` a `hio::tty` yn datgelu mathau'r crate cyfatebol yn ôl nodwedd. Mae `hio::time` yn darparu `sleep`, `timeout` a `interval`; mae `hio::topo` yn darparu darganfod topeg, rhestr o goelau ar gael a rhyng-choel.

## Gatoi nodweddion

| Nodwedd   | Agor ynghyd                     | Gallu newydd                                         |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Dyleu      | `macro`                         | `Runtime`, enw alies platfform a mewnsafell macro   |
| `macro`    | Dim                             | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Dim                             | `hio::sync` prims cysonaidd un-choel                 |
| `mesh`     | Dim                             | `hio::mesh` olyniant rhwng-choel                     |
| `chan`     | `hio_chan/rt`                   | `hio::chan` ebylon gwrthgloi ac amynegol            |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | Cefndir `net`                   | `hio::net` saffon socket                               |
| `tcp`      | `net`                           | `hio::tcp` llifoedd TCP a gweithredwyr               |
| `udp`      | `net`                           | `hio::udp` datgymerydd a anfon/darllen batch         |
| `uds`      | `net`                           | `hio::uds` socket Unix Domain                         |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` datrysnydd                                 |
| `fs`       | Cefndir `fs`                   | `hio::fs` ffeiliau amynegol                          |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` llif TLS                                   |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` cleient HTTP                               |
| `req-json` | `req`                           | Corff cais JSON                                       |
| `signal`   | `hio_signal`                    | `hio::signal` llif signalau                           |
| `shm`      | `chan`                          | `hio::shm` cof rhannol                                |
| `watch`    | Cefndir `watch`                | `hio::watch` gael cyfeiriadau a gosodiadau           |
| `proc`     | Cefndir `proc`                 | `hio::proc` brosesynnau olynol                       |
| `tty`      | Cefndir `tty`                  | `hio::tty` gwybodaeth terfynol                       |
| `ext`      | Estyn `fs`, `net`              | Opsiynau ffeiliau a socketau estynedig               |
| `pass`     | `uds`                           | Pasio disgrifwr Unix Domain                           |
| `bare`     | `hio_bare`                      | Cefndir metel eang                                    |
| `full`     | Pob un                          | Cyfuniad llawn                                        |

`target_os = "none"` yn caniatáu dim ond siliw `bare`, `net`, `fs` a `watch`: mae `Runtime` arbenig-gynllun, `chan`, `dns`, `mesh`, `signal`, `tls` a `mock` anarbedd ar fetel eang; wrth eu galluogennu, mae `compile_error!` yn rhoi diagnostig glir.
