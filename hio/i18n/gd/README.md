# hio

Aodann runtime async aon-snàithe gach niùclas. Chan eil an t-aplacaid an eisimeil ach air aon crate seo; thèid an cùl-àrd-ùrlar a thaghadh gu statach aig àm a' cho-chruinneachaidh: Linux le io_uring no epoll, macOS le kqueue, Windows le IOCP, agus am meatailt lom le fàinne coileanaidh a bheir a' bhòrd.

Tha an t-ainm pacaid agus an t-ainm leabharlainn le chèile `hio`. Tha samhlaichean uèiridh leithid buidhnean clàraidh, tagaichean seòrsa seanail agus tionndaidhean kTLS air an comharrachadh `#[doc(hidden)]`; thèid cùmhnantan cùl-àrd-ùrlair leithid `DriverCfg` agus `PollMode` a nochdadh tro `hio::r#trait` a-nis, agus tha an aghaidh phoblach a rèir nam modalan gu h-ìosal.

Gach sreath fosgailear a rèir feum: lìonra (TCP/UDP/UDS), faidhlichean, DNS, TLS, cliaidh HTTP, comharran, timeran, seachdadh eadar-chruth-ualach is slighean. Chan eil gasgadh obrach thasg thasg, chan eil staid cho-roinnte eadar cruth-ualach; tha gach cruth-ualach a' cumail a dhraibhear, stòras bhuabhair is sreath deuchainnean e fhèin, agus chan eil eadar-obrach eadar-chruth-ualach ach tro theachdaireachdan is cìseachd.

## Prìomh fheartan

- Aon dhìomhail: bidh an aplacad a' sgrìobhadh dìreach `use hio::...`, bidh an cùl-fhaclair is na pacaid raon air an cruachadh gu staitigeach le feartan, chan eil taghadh phlataifh a' bualadh gach gairm.
- Neoni gach cruth-ualach: bidh aon `Runtime` a' draibheadh aon chruth-ualach, chan eil feum air `Send` do dheuchainnean, agus chan eil draibhear, stòras bhuabhair no sreath a' dol tro chruth-ualachan.
- Ainmean-tuise cùl-àrd-ùrlair statach: tha `PlatPlatform`, `PlatDriver` agus `PlatTopo` air an ceangal ris an t-siostam targaid aig àm a' cho-chruinneachaidh, agus bidh an còd gnìomha a' dèanamh monomorphachadh a rèir sin; is e `PlatWake` an làmh-dùisgidh a thilleas `local_wake`.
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
- `spawn` / `spawn_in`: cuiridh iad gnìomhan `!Send` a-steach do bhuidheann clàraidh an niùclais seo, agus tillidh iad `JoinHandle` a ghabhas feitheamh; gheibhear buidheann clàraidh agus pìosan gleusaidh chuibhreannan bho `hio::rt::tuning`.
- `spawn_blocking`: thoir clois bhadh don phool cruth-ualach obrach a thòisicheas gu slaodach air a' chruth-ualach seo.
- `set_group_share` / `group_share`: atharraich còrr cothromach na buidhinn seachdadh.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: leugh draibhear, comas, sgèil is làmh-aill cìseachd an cruth-ualach seo.
- `current_driver` / `try_current_driver`: thilb air ais an draibhear cruth-ualach làithreach bho taobh a-staigh an runtime.

### Bufair stèidhichte

Tha `hio::fs` a' nochdadh leughadh is sgrìobhadh bufair chlàraichte a tha an cùl-àrd-ùrlar air a chur an gnìomh mar-thà; chan fheum an luchd-ghairm seòrsaichean `io_uring` ainmeachadh:

- `fixed_buf`: a bheil an draibhear làithreach a' stèidheachadh bufair chlàraichte; tillidh `epoll`, `kqueue` agus IOCP `false`, agus chan eil am meatailt lom a' solar an t-seata aodann seo.
- `register_buf_li` / `unregister_buf_li`: clàraich pìos leantainneach de chuimhne mar bhufair stèidhichte; rè a' chlàraidh chan fhaodar a' chuimhne seo a shaoradh no a h-ath-roinneadh.

An dèidh clàraidh, bidh `read_at` / `write_at` àbhaisteach a' cleachdadh `READ_FIXED` / `WRITE_FIXED` gu fèin-obrachail nuair a thuiteas am bufair gu lèir am broinn sliot clàraidh; leanaidh bufair a thuit a-muigh air an t-slighe àbhaisteach. Bidh gluasad stèidhichte fhathast a' giùlan seilbh a' bhufair, agus nuair a thèid future a chur an-obair, cumaidh an draibhear am bufair gus an tèid a choileanadh; mar sin chan fheum eadar-aghaidh a bharrachd de phuingear lom. Is e adhbhar cumanta fàilligeadh a' chlàraidh a' chrìoch cuimhne ghlaiste a' cheirnel; aig an àm seo bidh `fixed_buf` fhathast `true`, agus bu chòir don luchd-ghairm co-dhùnadh a bheil iad a' leantainn leis a' chlàradh a rèir luach-tillidh `register_buf_li`. Tha `unregister_buf_li` na `unsafe`: feumar feitheamh gus am bi a h-uile gluasad stèidhichte deiseil mus tèid a dhì-chlàradh.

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

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` agus `hio::tty` a' nochdadh seòrsaichean a' chrate a fhreagras ri feartan sònraichte. `hio::rt` a' toirt seachad `Runtime`, `CoreCtx`, `run_each` is àlaidean phuais stèidhichte, a' fhò-mhòduil `tuning` aige a' nochdadh buidhnean suidheachaidh, gabhail air adhart is riaghladh staid nan crò; `hio::r#trait` a' toirt seachad `DriverCfg`, `PollMode` is `SetupTier` msaa coontean cùlaibh. `hio::time` a' toirt seachad `sleep`, `timeout` is `interval`; `hio::topo` a' toirt seachad sgrùdadh topaidil, liosta de chrò rim faighinn is ceangal nan crò. `hio::tcp` a' toirt seachad `listen`, `listen_reused`, `connect` is `connect_host` cuideachd; `hio::idle` fo an fheart `idle-poll` a' toirt seachad `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` is `idle_set_on`; `hio::dns` fo an fheart `tcp` a' nochdadh a-rithist `connect_happy` is `connect_happy_with`; `hio::tls` a' nochdadh a-rithist `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` is `ktls_compiled`.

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
| `idle-poll`| `tcp`, `hio_idle`               | `hio::idle` clùith-loisgidh falamh àrd-dùmha air TCP (gun chosgais sònraichte air an t-slighe teth àbhaisteach) |
| `udp`      | `net`                           | pacaid dàta is bat-shiubhal `hio::udp`               |
| `uds`      | `net`                           | sokaid roimh Unix `hio::uds`                         |
| `dns`      | `net`, `udp`, `sync`            | parser `hio::dns`                                     |
| `fs`       | cùl `fs`                       | faidhlichean neo-shioncroma `hio::fs`                |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | `hio::tls` sruthan TLS                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | càisdean HTTP `hio::req`                             |
| `req-json`  | `req`                           | Corp iarraidh JSON                                     |
| `signal`   | `hio_signal`, cùlaibh `signal`     | `hio::signal` sruthan comharran                                 |
| `shm`      | `chan`                          | cuimhne cho-roinnte `hio::shm`                       |
| `watch`    | cùl `watch`                     | luchd-luaidhe roinnean is ceanglachadh `hio::watch`  |
| `proc`     | cùl `proc`                      | pròiseasan in-mhais `hio::proc`                      |
| `tty`      | cùl `tty`                       | fiosrachadh teirmineal `hio::tty`                    |
| `ext`       | Leudachaidh `fs`, `net`       | Roghainnean leudachaidh faidhlichean is socketan       |
| `pass`      | `uds`                           | Dìonadh lorgairean raon Unix                             |
| `bare`     | `hio_bare`                      | cùl bhoiste                                          |
| `full`      | A h-uile                        | Cruinneachadh slàn                                       |

Fo `target_os = "none"` chan eil ach seachdan `bare`, `net`, `fs` is `watch` ceadaichte: chan eil `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` no `mock` a tha sònraichte don ùidhear ri fhaighinn air gèas-bhòrd; ma thèid an cur an gnìomh, bho `compile_error!` a thig deuchainn soilleir.
