# hio

Aghaidh runtime asincroneach gach cruth-ualach. Chan eil an tagraidh a' gabhail ach a' chrate a-mhàin, agus thèid an cùlaibh-làrach a thaghadh gu stàtach aig ùine chompilidh: air Linux, io_uring no epoll; air macOS, kqueue; air Windows, IOCP; air gèas-bhòrd, cearcall crìochnachaidh a sholaras a' bhòrd.

Gach sreath fosgailear a rèir feum: lìonra (TCP/UDP/UDS), faidhlichean, DNS, TLS, cliaidh HTTP, comharran, timeran, seachdadh eadar-chruth-ualach is slighean. Chan eil gasgadh obrach thasg thasg, chan eil staid cho-roinnte eadar cruth-ualach; tha gach cruth-ualach a' cumail a dhraibhear, stòras bhuabhair is sreath deuchainnean e fhèin, agus chan eil eadar-obrach eadar-chruth-ualach ach tro theachdaireachdan is cìseachd.

## Prìomh fheartan

- Aon dhìomhail: bidh an aplacad a' sgrìobhadh dìreach `use hio::...`, bidh an cùl-fhaclair is na pacaid raon air an cruachadh gu staitigeach le feartan, chan eil taghadh phlataifh a' bualadh gach gairm.
- Neoni gach cruth-ualach: bidh aon `Runtime` a' draibheadh aon chruth-ualach, chan eil feum air `Send` do dheuchainnean, agus chan eil draibhear, stòras bhuabhair no sreath a' dol tro chruth-ualachan.
- Ailiasan-làrach stàiteach: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` ceangailte ris an t-siostam targaid aig ùine chompilidh; monomorphaichidh còd gnothaich oirre.
- Sgèile eadhraichean: bho `RuntimeBuilder` thèid domhainn cearcaill, dòigh feitheamh is tasg àrd-ìomhaigh phool bhadh a mhìneachadh a rèir ro-sheachd is sgrùdadh eadhraichean; thugaidh `Runtime::profile` aithisg air na luachan a tha dha-rìribh ann.
- Tuairt a-steach dà-mhòid: bidh `Runtime::block_on` a' dràibheadh le làimh, bidh `#[hio::main]` is `#[hio::test]` a' cruachadh tuairt a-steach niucar aonair no ioma-niucar simetrice aig ùine togail.
- Feartan cheart-cheàrnach: tha lìonra, faidhlichean, DNS, TLS, HTTP, comharran, slighean, grìd eadar-chruth-ualach gach tè fo gheata; chan eil sreath gun ghnìomhachadh a' dol a-steach don ghraf dleastanasan.
- Aghaidh gèas-bhòrd: fo `target_os = "none"` bidh e a' com-pil le `#![no_std]` + `alloc`, a' cumail seòrsaichean raoin, a' toir air falbh `Runtime` a tha sònraichte don ùidhear.

## Cleachdadh is eadar-aghaidh

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Cruinnaich runtime aon-chruth-ualach, ceangailte ris an cruth-ualach làithreach an cearcall-tachartais.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Chan eil feum air Send do dheuchainnean; ghabhaidh iad staid aon-chruth-ualach mar Rc is RefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Runtime aon-chruth-ualach

`Runtime::new` a' cruthachadh le suidheachadh àbhaisteach; ma tha thu a' feum cùlaibh, sgèil no pinneadh cruth-ualach a shuidheachadh, cleachd `RuntimeBuilder`.

- `RuntimeBuilder::new`: mar àbhaist `Backend::Auto`, `ProfilePreset::Balanced`, gun phinneadh cruth-ualach.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` no `Iocp`; ma chaidh cearcall a shuidheachadh nach eil stèidhichte air an làrach làithreach, thilleadh `build` le `Unsupported`.
- `preset` / `profile`: tagh sgèil no stàlaich `HardwareProfile` a chaidh a mhìneachadh gu dìreach.
- `pin_cpu` / `pin_li` / `numa_local`: ceangal aon chruth-ualach loidsgeach, buidheann cruth-ualachan no nod NUMA as fhaisge.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: sgèilean cuairt-ama is geoimeatraidh cearcaill.
- `build`: cruthaich `Runtime`; ma dhì-ghabh am bun-fhoirmeach feòrachadh no clàradh, falbhaidh e, agus tuigidh `profile` a' bhuilg aithisg.

Bidh `Runtime` a' toirt:

- `block_on`: draibh future air a' chruth-ualach làithreach, agus stàlaich cunntext draibhear gnìomhach fhad 's a tha e a' dol.
- `spawn` / `spawn_in`: cuir deuchainn `!Send` a-steach do bhuidheann seachdadh an cruth-ualach seo, agus till `JoinHandle` fa-leth.
- `spawn_blocking`: thoir clois bhadh don phool cruth-ualach obrach a thòisicheas gu slaodach air a' chruth-ualach seo.
- `set_group_share` / `group_share`: atharraich còrr cothromach na buidhinn seachdadh.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: leugh draibhear, comas, sgèil is làmh-aill cìseachd an cruth-ualach seo.
- `current_driver` / `try_current_driver`: thilb air ais an draibhear cruth-ualach làithreach bho taobh a-staigh an runtime.

### Iomadh cruth-ualach is beulaibh macra

Bidh `run_each` a' cruthachadh `Runtime` ceangailte do gach cruth-ualach, a' ruith an aon chlois gu samhlach, agus a' cruinneachadh toraidhean a rèir òrdugh nan cruth-ualach.

```rust
use hio_trait::Placement;

// Tillidh gach fear de na 4 cruth-ualach a chomharra fhèin.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

Bidh `#[hio::main]` is `#[hio::test]` air an ath-às-eadar le [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) fo bhuail `macro`. Gu làmh `mode = "master"`; nuair a tha `mode = "each"`, bidh gach niucar a' ruith coipean aige fhèin, a' tilgeil luach niucar 0 air ais.

```rust
use std::io;

// Cruinneachadh beulaibh aon-chruth-ualach aig ùine chompilidh.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Sgèile eadhraichean

Tha aig `ProfilePreset` `Balanced`, `Latency`, `Throughput` is `LowMemory`. Thilleadh `Runtime::profile` domhainn cearcaill, `poll_mode`, `napi`, `page_byte` msaa a ghabh an draibhear gu deimhinneach; bidh iarrtasan a chaidh a dhì-ghabhail leis a' bhun-fhoirmeach a' nochdadh mar luachan falbhaidh, chan e mar fheum.

### Ath-mhodh modulan

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` is `hio::tty` a' foillseachadh seòrsan an craite a fhreagras fo bhuail feart. Tha `hio::time` a' toirt `sleep`, `timeout` is `interval`; tha `hio::topo` a' toirt sgrùdadh tophais, liosta niucaran ruigsinneach is ceangal niucar.

## Geatachadh fheartan

| Feart       | Fosgadh co-cheangailte          | Comas ùr                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Àbhaisteach | `macro`                         | `Runtime`, aliasan-làrach is beulaibh macra         |
| `macro`    | gun dad                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | gun dad                              | prìomhan coimhearsnachd niucar aonair `hio::sync`    |
| `mesh`     | gun dad                              | seòladh thar niucar `hio::mesh`                       |
| `chan`     | `hio_chan/rt`                   | sianalan blocach is neo-shioncroma `hio::chan`       |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | cùl `net`                        | bonn sokaid `hio::net`                               |
| `tcp`      | `net`                           | sruthan TCP is luchd-luaidhe `hio::tcp`              |
| `udp`      | `net`                           | pacaid dàta is bat-shiubhal `hio::udp`               |
| `uds`      | `net`                           | sokaid roimh Unix `hio::uds`                         |
| `dns`      | `net`, `udp`, `sync`            | parser `hio::dns`                                     |
| `fs`       | cùl `fs`                       | faidhlichean neo-shioncroma `hio::fs`                |
| `tls`      | `hio_tls/ktls`                  | sruthan TLS `hio::tls`                               |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | càisdean HTTP `hio::req`                             |
| `req-json`  | `req`                           | Corp iarraidh JSON                                     |
| `signal`   | `hio_signal`                    | sruthan comharran `hio::signal`                      |
| `shm`      | `chan`                          | cuimhne cho-roinnte `hio::shm`                       |
| `watch`    | cùl `watch`                     | luchd-luaidhe roinnean is ceanglachadh `hio::watch`  |
| `proc`     | cùl `proc`                      | pròiseasan in-mhais `hio::proc`                      |
| `tty`      | cùl `tty`                       | fiosrachadh teirmineal `hio::tty`                    |
| `ext`       | Leudachaidh `fs`, `net`       | Roghainnean leudachaidh faidhlichean is socketan       |
| `pass`      | `uds`                           | Dìonadh lorgairean raon Unix                             |
| `bare`     | `hio_bare`                      | cùl bhoiste                                          |
| `full`      | A h-uile                        | Cruinneachadh slàn                                       |

Fo `target_os = "none"` chan eil ach seachdan `bare`, `net`, `fs` is `watch` ceadaichte: chan eil `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` no `mock` a tha sònraichte don ùidhear ri fhaighinn air gèas-bhòrd; ma thèid an cur an gnìomh, bho `compile_error!` a thig deuchainn soilleir.
