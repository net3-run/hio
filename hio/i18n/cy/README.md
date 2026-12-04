# hio

Ffasâd rhedwr amserol asyncron un-ffolen ar gyfer pob craidd. Mae cymhwysiadau'n dibynnu ar y crae hon yn unig; mae pen cefn y platfform yn cael ei dewis yn statig amser cyflawni: mae Linux yn defnyddio io_uring neu epoll, mae macOS yn defnyddio kqueue, mae Windows yn defnyddio IOCP, mae metel noeth yn defnyddio cylch cwblhau a ddarparir gan y clwch.

Mae enw'r pecen a enw'r llyfrgell yn `hio` iawn. Mae arwyddion teiled fel grwpiau rhedfydd, labeli math o gannoell a thrwslynniadau kTLS wedi'u marcio â `#[doc(hidden)]`; mae cydnodiadau pen cefn fel `DriverCfg`, `PollMode` yn cael eu datgelu trwy `hio::r#trait` bellach, ac mae'r wyneb cyhoeddus yn dilyn y modiwlau a elwir isod.

Mae pob haen yn cael ei chael yn ôl y galw: rhwyd (TCP/UDP/UDS), ffeiliau, DNS, TLS, cleient HTTP, signalau, timeri, olyniant rhwng-choel ac ebylon. Nid oes drysaw gweithio cyffredinol, na statws cydweithredol rhwng-choel; mae pob craidd yn berchen ar ei gyrru ei hun, ei bwn bwffor a'i chwestiwn tasgau, ac nid drwy negeseuon a rhybu y cydweithredu rhwng-choel.

## Nodweddau craidd

- Dibyniant sengl: mae'r cymwysydd ond yn ysgrifennu `use hio::...`, mae cefannau a phacynnau meini'n cael eu casglu'n statig gan nodweddion, nid yw dewis platfform yn cael ei wneud ar bob galw.
- Craidd unig: mae `Runtime` un yn gyrru craidd un, nid oes angen `Send` ar dasgau, a nid yw cyrru, pwn bwffor na chwestiwn yn crossio trwch.
- Aliasau statig y platfform: mae `PlatPlatform`, `PlatDriver` a `PlatTopo` yn cael eu cysylltu â'r system targed amser cyflawni, ac mae cod busnes yn cael ei fonomorffasu yn ôl; mae `PlatWake` yn dolen waker a ddychwelir gan `local_wake`.
- Lefelau cydrannau caled: mae `RuntimeBuilder` yn deillio dyfnder cylch, dull aros a thaffarn pwmp gwrthgloi yn ôl rhagosodiad a darganfod cydrannau caled, mae `Runtime::profile` yn adrodd y gwerthoedd effeithiol gofannol.
- Mewnbwn ddeuod: mae `Runtime::block_on` yn gyhoedlog â llaw, mae `#[hio::main]` a `#[hio::test]` yn casglu mewnbwn un-neuclus neu fewnbwn aml-neuclus cymesymegol yn amser cyflwyno.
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
- `spawn` / `spawn_in`: trefnu tasgau `!Send` i mewn i grŵp rhedfydd y craidd presennol, yn dychwelyd `JoinHandle` a ellir ei ddisynhau; tynir grwpiau rhedfydd a manillau cywiro cymrader o `hio::rt::tuning`.
- `spawn_blocking`: rhoi cau gwrthgloi i bwmp trwyddo gweithio y mae'r craidd lleol yn ei deilino'n araf.
- `set_group_share` / `group_share`: addasu rhannu tegr y grŵp olynol.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: darllen cyrru, gallu, lefel a llawr rhybu y craidd lleol.
- `current_driver` / `try_current_driver`: tynnu cyrru'r craidd cyfredol o fewn y rhedegyn.

### Bufor sefydlog

Mae `hio::fs` yn datgelu darllen/dysgu buforau cofrestredig sydd eisoes wedi'u gweithredu gan y pen cefn; nid oes angen ar galwyr enwi mathau `io_uring`:

- `fixed_buf`: a yw'r gyrrwr presennol â bforau cofrestredig sefydlog; mae `epoll`, `kqueue` ac IOCP yn dychwelyd `false`, nid yw metel noeth yn darparu'r set fasâdau hon.
- `register_buf_li` / `unregister_buf_li`: cofrestru bloc storiad parhaus fel bufor sefydlog; nid yw'r storiad hwn yn cael ei ryddhau na'i hail-arnodi tra'n cofrestredig.

Ar ôl cofrestru, bydd darllen/dysgu `read_at` / `write_at` arferol yn awtomatig newid i `READ_FIXED` / `WRITE_FIXED` pan fydd y bfor yn cyd-fynd yn gyflwyrth ag un llefan cofrestredig; bydd bforau sydd allan yn parhau ar y llwybr arferol. Mae cludo sefydlog yn dal i gario prieddwynedd y bfor; pan gansloir dyfodolyn, mae'r gyrrwr yn cadw'r bfor tan gael ei gwblhau, felly nid oes angen rhyngwyneb pointer crae ychwanegol. Rheswm cyffredin am fal ar gofrestru yw cyfyngiad storiad locked-memory y krenell; mewn achos hwn mae `fixed_buf` yn dal i fod yn `true`, a dylai galwyr benderfynu ar ddal i gofrestru yn ôl gwerth dychwelyd `register_buf_li`. Mae `unregister_buf_li` yn `unsafe`: rhaid aros hyd nes bod pob cludo sefydlog wedi gorffen cyn datgofrestru.

### Aml-choel a mewnsafellau macro

Mae `run_each` yn adeiladu `Runtime` cysylltiedig ar gyfer pob craidd, yn gweithredu ar yr un cau yn gyfartalog, ac yn casglu canlyniadau yn ôl drefn y coelau yn olaf.

```rust
use hio_trait::Placement;

// Mae pob un o 4 choel yn dychwelyd ei hyrwydd ei hun.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

Mae `#[hio::main]` a `#[hio::test]` wedi'u hail-ecseftio gan [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) o dan y nodwedd `macro`. Yn gyrraddal `mode = "master"`; pan fo `mode = "each"` mae pob neuclus yn rhedeg un cop, yn dychwelyd gwerth y neuclus 0.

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

Mae `hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` a `hio::tty` yn agor teipiau'r crate cyfatebol yn ôl nodweddion. Mae `hio::rt` yn darparu `Runtime`, `CoreCtx`, `run_each` a aliasau statig y platfform; mae ei is-modiwl `tuning` yn agor grwpiau cyflwraddol, rhwystru a chyfiwio cyflwr crae; mae `hio::r#trait` yn darparu contractau cefndirol fel `DriverCfg`, `PollMode` a `SetupTier`. Mae `hio::time` yn darparu `sleep`, `timeout` a `interval`; mae `hio::topo` yn darparu archwilio topoleg, rhestr crau ar gael a chysylltu crae. Mae `hio::tcp` hefyd yn darparu `listen`, `listen_reused`, `connect` a `connect_host`; mae `hio::idle` yn darparu `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` a `idle_set_on` o dan y nodwedd `idle-poll`; mae `hio::dns` yn ail-alboda `connect_happy` a `connect_happy_with` o dan y nodwedd `tcp`; mae `hio::tls` yn ail-alboda `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` a `ktls_compiled`.

## Gatoi nodweddion

| Nodwedd   | Agor ynghyd                     | Gallu newydd                                         |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Dyleu      | `macro`                         | `Runtime`, enw alies platfform a mewnsafell macro   |
| `macro`    | dim un                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | dim un                              | prinau cysoniad un-neuclus `hio::sync`                             |
| `mesh`     | dim un                              | schedule cros-neuclus `hio::mesh`                                 |
| `chan`     | `hio_chan/rt`                   | sianeli rhwystredig a heb-yn-olwedd `hio::chan`                           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | cefnn `net`                      | sylfaen sOcet `hio::net`                                |
| `tcp`      | `net`                           | llifau TCP a gwynllyg `hio::tcp`                              |
| `idle-poll`| `tcp`, `hio_idle`               | Wrando bwlch TCP gweithredol uchel trwy `hio::idle` (dim cost llwybr poeth arferol) |
| `udp`      | `net`                           | datgymhwyddion a derbyn/gyrru bach `hio::udp`                          |
| `uds`      | `net`                           | socedi parth Unix `hio::uds`                             |
| `dns`      | `net`, `udp`, `sync`            | datrys `hio::dns`                                    |
| `fs`       | cefnn `fs`                       | ffeiliau heb-yn-olwedd `hio::fs`                               |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | Llif TLS trwy `hio::tls`                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | clefyd HTTP `hio::req`                               |
| `req-json` | `req`                           | Corff cais JSON                                       |
| `signal`   | `hio_signal`, cefndirol `signal`     | Llif signalau trwy `hio::signal`                                 |
| `shm`      | `chan`                          | cof gysylltedig `hio::shm`                                  |
| `watch`    | cefnn `watch`                    | gwyliad cyfeiriadau a gosodiad `hio::watch`                          |
| `proc`     | cefnn `proc`                     | genhedlygon `hio::proc`                                   |
| `tty`      | cefnn `tty`                      | gwybodaeth terfynell `hio::tty`                                  |
| `ext`      | Estyn `fs`, `net`              | Opsiynau ffeiliau a socketau estynedig               |
| `pass`     | `uds`                           | Pasio disgrifwr Unix Domain                           |
| `bare`     | `hio_bare`                      | cefnn nudd                                             |
| `full`     | Pob un                          | Cyfuniad llawn                                        |

`target_os = "none"` yn caniatáu dim ond siliw `bare`, `net`, `fs` a `watch`: mae `Runtime` arbenig-gynllun, `chan`, `dns`, `mesh`, `signal`, `tls` a `mock` anarbedd ar fetel eang; wrth eu galluogennu, mae `compile_error!` yn rhoi diagnostig glir.
