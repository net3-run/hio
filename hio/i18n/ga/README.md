# hio

Aghaidh an rith-ama neamhshioncronaigh aon-snáithe in aghaidh an chroí. Ní bhíonn an feidhmchlár ag brath ach ar an gcrate amháin seo; roghnaítear cúlthaca an ardáin go staiticiúil ag am tiomsaithe: úsáideann Linux io_uring nó epoll, úsáideann macOS kqueue, úsáideann Windows IOCP, agus úsáideann bare metal an fáinne comhlánaithe a sholáthraíonn an bord.

Is é `hio` an t-ainm pacáiste agus ainm na leabharlainne araon. Marcáiltear comharthaí sreangaithe amhail grúpaí sceidealaithe, lipéid chineáil chainéil agus tiontaithe kTLS mar `#[doc(hidden)]`; nochtar conarthaí cúltaca amhail `DriverCfg` agus `PollMode` trí `hio::r#trait`, agus is iad na módúil seo a leanas an t-aghaidh phoiblí.

Cuirtear gach céim ar siúl de réir riachtanais: líonra (TCP/UDP/UDS), comhaid, DNS, TLS, éirí HTTP, comharthaí, taimnéirí, sceidealú idir-néas agus canainéil. Níl glacadh oibre uilíriúil ann, agus níl staid chomhroinnte idir-néas ann; bíonn aon tiomóir, aon phool bhuaiste agus aon chiuine tasc ag gach néas, agus ní thagann comhoibriú idir-néas ach trí theachtaireachtaí agus arnaigh.

## Príomhgheannta

- Aon oibleamh: scríobhann an clár `use hio::...` amháin; cuimsítear an cúl-thaca agus na baicinn réimsí go staitiúil trí ghnéithe; ní luíonn roghnú an platfóim ar gach glaoigh.
- Eisclusach gach néas: tiúnaíonn `Runtime` amháin aon néas amháin, ní gá `Send` do thascanna, agus ní thrasnaíonn an tiomóir, an pool bhuaiste ná an ciuine na snáithíní.
- Ailiasaí staiticiúla ardáin: ceanglaítear `PlatPlatform`, `PlatDriver` agus `PlatTopo` le córas na sprice ag am tiomsaithe, agus déanann an cód gnó monamorfú dá réir; is é `PlatWake` an láimhseáil mhúscailte a fhilleann `local_wake`.
- Céimeanna cruaille: asraíonn `RuntimeBuilder` doimhneacht fháinne, modh cnaipe agus tairseach pool bhlocála de réir réamhshocruithe agus amlánú cruaille; táineann `Runtime::profile` na luachanna a bhfuil éifeacht acu go díreach.
- Iontráil dhá mhóide: tairgtear `Runtime::block_on` de láimh; ag am an chompáilte, chomhcheanglaíonn `#[hio::main]` agus `#[hio::test]` iontrál aonrothach nó ilchrothach siméadrach.
- Ghnéití ingearacha: gáitaíonn gach cuid ar leith—líonra, comhaid, DNS, TLS, HTTP, comharthaí, canainéil, gréid idir-néas—agus ní théann céimeanna neamhchinchte sa léarscáil spleáchais.
- Aghaidh ar chruaille amh: faoi `target_os = "none"`, comhriachtáiltear le `#![no_std]` + `alloc`, coinnítear cineálacha an réimse, agus bhaintear an `Runtime` óstach amach.

## Úsáid agus aghaidheanna

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Cruthaítear am-rnála aon-néas; nascann an luascadh imeachtaí an snáithín reatha.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Ní gá Send do thascanna; is féidir staid aon-snáithe mar Rc agus RefCell a ghabháil.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Am-rnála aon-néas

Cruthaítear `Runtime::new` leis an gcumraíocht bhreis; nuair a theastaíonn cúil, céim nó ceangal néas a shainiú, úsáidtear `RuntimeBuilder`.

- `RuntimeBuilder::new`: réamhshocrú `Backend::Auto` agus `ProfilePreset::Balanced`, gan néas a cheangal.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` agus `Iocp`; nuair a shonraítear luascadh nach dtacaíonn an platfórm reatha leis, iníonn `build` `Unsupported`.
- `preset` / `profile`: roghnaíonn sé céim, nó suiteáiltear `HardwareProfile` asraíte go díreach.
- `pin_cpu` / `pin_li` / `numa_local`: ceanglaíonn aon néas loighiciúil, buaic de néisi nó nod NUMA is gaire.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: scoileáil an chliath ama agus geoiméadracht na bhfáinne.
- `build`: cruthaíonn `Runtime`; fiabhróidh eire ganbháistí nó clárú a dhiúltódh an kairnéal, agus táineann `profile` an fhírinne.

Soláthraíonn `Runtime`:

- `block_on`: tiúnaíonn an snáithín reatha saibhre, agus suiteáiltear comhthéacs tiomóra gníomhaí faoi.
- `spawn` / `spawn_in`: cuirtear tascanna `!Send` isteach i ngrúpa sceidealaithe an chroí seo, agus filleann sé `JoinHandle` ar féidir fanacht air; faightear grúpaí sceidealaithe agus comhpháirteanna tiúnaithe sciartha ó `hio::rt::tuning`.
- `spawn_blocking`: ghabhann pool snáithíní oibre an néis seo (lúntaigh-tosaithe) an gclos blocála.
- `set_group_share` / `group_share`: cothaíonn an cuid chothrom an ghrúpa sceidealaithe.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: léigh tiomóir, cumas, céim agus lámh arnaigh an néis seo.
- `current_driver` / `try_current_driver`: faighear tiomóir an néis reatha ón taobh istigh den am-rnála.

### Comharthaí agus Ctrl+C

Nochtann `hio::signal` sruthanna comharthaí, fanacht uair amháin, athshocrú agus glais dhúntha, chomh maith le pointe iontrála Ctrl+C atá nasctha go díomailte leis an reáchtáil reatha. Cláraíonn `ShutdownFlag` Ctrl+C (agus `SIGTERM` ó Unix i gcás `watch_ctrl_c_shutdown` freisin) i nglais a roinntear idir chroíthe; ní gá do lúb frámaí nach féidir leis fanacht ach `hit` a pholl idir gach fráma.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Má thugtar glao taobh amuigh den reáchtáil, returnaítear earráid; ní fhilltear é ina false a thuilleadh.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Athbhíonaítear an teirminéal, priontáiltear achoimre, agus ansin téitear amach.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: cruthaíonn siad glais, déanann siad poll, léann siad cineál an chomhartha, agus socraíonn nó athshocraíonn siad glais go lámhach.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: éisteacht le Ctrl+C agus le comharthaí dírithe faoi seach ar an reáchtáil reatha; cláraíonn siad an seoladh sa ghlais atá ann cheana agus returnaíonn siad `SignalWatch` an fhrithpháirtí; má thugtar glao taobh amuigh den reáchtáil, returnaítear earráid.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: reáchtáiltear glaoch ar ais uair amháin ag an gcéad sheoladh; fánann an tasc faoi réir an reáchtála reatha.

Nuair a dhíbrítear `SignalWatch`, dícheanglaítear an láimhseáil amháin; maireann an tasc éisteachta fós le linn an reáchtála. Chun é a chanceláil, glaoitear ar a `abort`.

### Maolán seasta

Nochtann `hio::fs` léamh agus scríobh ar mhaoláin chláraithe atá curtha i bhfeidhm cheana féin ag an gcúltaca; ní gá don ghlaoiteoir cineál `io_uring` a ainmniú:

- `fixed_buf`: an bhfuil maoláin chláraithe sheasta ag an tiománaí reatha; filleann `epoll`, `kqueue` agus IOCP `false`, agus ní chuireann bare metal an tsraith aghaidheanna seo ar fáil.
- `register_buf_li` / `unregister_buf_li`: cláraíonn siad mír chuimhne leanúnach mar mhaolán seasta; ní cheadaítear an chuimhne sin a scaoileadh ná a athdháileadh le linn an chláraithe.

Tar éis an chláraithe, athraíonn `read_at` / `write_at` ginearálta go huathoibríoch go `READ_FIXED` / `WRITE_FIXED` nuair a thagann an maolán go hiomlán laistigh de shlit chláraithe; leanann maoláin atá lasmuigh den slit sin an cosán ginearálta. Iompraíonn aistrithe seasta úinéireacht an mhaoláin fós, agus nuair a chealaítear future coinníonn an tiománaí an maolán go dtí go gcríochnaítear é, mar sin ní gá aon chomhéadan breise amhphointeora. Is é teorainn locked-memory an eithne an chúis choiteann le teip ar chlárú; sa chás seo tá `fixed_buf` fós `true`, agus ba cheart don ghlaoiteoir a chinneadh an leanfaidh sé ar aghaidh ag clárú de réir an luacha a fhilleann `register_buf_li`. Tá `unregister_buf_li` `unsafe`: ní mór fanacht go gcríochnófar gach aistriú seasta sular féidir an maolán a dhíchlárú.

### Iol-néas agus ionchaisc mheacra

`run_each`: cruthaíonn `Runtime` cheangailte do gach néas, ríonn sé ar an gclos céanna go siméadrach, agus bailíonn sé torthaí de réir ord na néisi in a dhiaidh.

```rust
use hio_trait::Placement;

// Iníonn gach ceann de na 4 néas a dhéine féin.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

Re-easpórtaítear `#[hio::main]` agus `#[hio::test]` ag [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) faoi ghné `macro`. Is é `mode = "master"` an réamhshocraíocht; nuair a bhíonn `mode = "each"`, ríonann gach crothe a chóp féin, agus filleadh luach an chroth uimhir 0.

```rust
use std::io;

// Cumhtha ionchaisc aon-néas ag an leibhéal comhriachtaithe.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Freastalaí HTTP

Nuair a chuirtear an saintréith `srv` ar siúl, nascann `hio::srv` `hio_srv` go buan le tiománaí an ardáin reatha, agus soláthraíonn sé `Server::bind` agus `with_ctrl_c` a thógann an reáchtáil reatha go díomailte:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Nascann an seoladh éisteachta le croí an reáchtála, agus socraítear glais Ctrl+C in éineacht leis.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: nascann siad le croí an reáchtála reatha, le croí líonra soiléir, nó le socket atá ag éisteacht cheana.
- `with_ctrl_c`: socraíonn sé monatóireacht Ctrl+C / `SIGTERM` a chuirtear ar siúl uair amháin ag `serve`; is ionann é agus `ShutdownFlag::new()` a thabhairt isteach.
- `as_inner` / `into_inner`: faigheann siad `hio_srv::Server` a bhfuil a pharaiméadair tiománaí soiléir orra.
- Tabharfar isteach `with_tls` agus `serve_h3` faoi seach ag na saintréithe `srv-tls` agus `srv-h3`.

### Céimeanna cruaille

Tá `Balanced`, `Latency`, `Throughput` agus `LowMemory` ag `ProfilePreset`. Iníonn `Runtime::profile` doimhneacht fháinne a ghlac an tiomóir i ndáirí, `poll_mode`, `napi`, `page_byte` msb.; taispeánann iarratais a dhiúltódh an kairnéal ina luacha fiabhróid, agus ní scríobhtar an luach iarratach mar fhírinne.

### Ath-éilí modúlacha

Noctaíonn na módúil `hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` agus `hio::tty` na gcineálacha den chrate comhfhreagraigh, sraithe de réir na gcáipéise. Soláthraíonn `hio::rt` `Runtime`, `CoreCtx`, `run_each` agus ailiasaí platfóim staitiúla (len a n-áirítear `PlatWake`); noctaíonn a fhód-mhódúl `tuning` grúpaí sceadaireachta, sroicheadh roimh ré agus sáruithe stáid choinnill. Soláthraíonn `hio::r#trait` conarthaí cúil-eangaileáimh ar nós `DriverCfg`, `PollMode` agus `SetupTier`. Soláthraíonn `hio::time` `sleep`, `timeout`, `interval`, `TimerSlot` agus léamh clóg an bhalla; ath-noctaíonn `hio::slab` ina n-éileamh liostanna nasc ionghabhálacha, `WakerSlot`, `WeakHookList` agus cuileann mhóchaine; ath-noctaíonn `hio::buf` ina n-éileamh `ManagedBuf` agus prímigh chlóir phucáilte; sainníonn `hio::sync` an cainéal báisteacha `watch`; soláthraíonn `hio::topo` taiscéalaíocht toipeolaíochta, liosta choinnill inúsáidte agus ceangal coinnille. Ina theannta sin, soláthraíonn `hio::tcp` `listen`, `listen_reused`, `connect` agus `connect_host`; faoi an gcáipéis `idle`, soláthraíonn `hio::idle` `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` agus `idle_set_on`; faoi an gcáipéis `tcp`, ath-noctaíonn `hio::dns` `connect_happy` agus `connect_happy_with`; ath-noctaíonn `hio::tls` `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` agus `ktls_compiled`; faoi an gcáipéis `cert`, cuimhneoidh `hio::cert` agus ath-nochtaíonn `hio_cert` agus `hio_cert_trait`; ina theannta sin, soláthraíonn `hio::signal` `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` agus `watch_ctrl_c*`. Téitear na heasaitheoirí comhthéacs snáithe agus na gúcanna tar éir éirí go comhsheasmhach ó bhun na crate: `current_driver`, `current_net_core`, `current_resolver` (agus a bhfoirmeacha `try_`) agus `register_wake_hook` / `unregister_wake_hook`.

## Gáitiú gnéití

| ghné         | gáitiú comhcheangailte          | cumas nua                                            |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Réamhshocraithe | `macro`, `epoll`, `uring` | `Runtime`, ainmneacha altair ardáin, pointí iontrála macra agus lúb imeachta réamhshocraithe |
| `macro`    | gan aon oibleamh              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | gan aon oibleamh              | prionsabail sioncronú aonrothach `hio::sync`         |
| `mesh`     | gan aon oibleamh              | scéideáil idir na crotha `hio::mesh`                |
| `chan`     | `hio_chan/rt`                   | canáil bhlocála agus neamhshioncronacha `hio::chan`  |
| `net`      | cúl-raon `net`                  | bonnán soicéid `hio::net`                            |
| `tcp`      | `net`                           | sruthanna TCP agus éisteacht `hio::tcp`              |
| `idle` | `tcp`, `hio_tcp/idle` | Éisteacht bainte ard-dlús TCP neamhghníomhach ag `hio::idle` (gan chostas ar bith ar an mbealach te gnáth) |
| `udp`      | `net`                           | phasáin agus cur/glac maiseach `hio::udp`            |
| `uds`      | `net`                           | soicéid rannán Unix `hio::uds`                      |
| `dns`      | `net`, `udp`, `sync`            | réititheoir `hio::dns`                              |
| `fs`       | cúl-raon `fs`                   | comhaid neamhshioncronacha `hio::fs`                |
| `tls` | `hio_tls`, `hio_req?/tls` | Sruthanna TLS in aice leis an úsáideoir ag `hio::tls` |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | Cnuasán dinimiciúil teisteall aon ghráid agus conarthaí luaite den chuid `hio::cert`               |
| `ktls` | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Díbharradh TLS sa chroí, roghnach tar éis an láimhshuaitheadh |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | cleinte HTTP `hio::req`                             |
| `req-json` | `req`                           | corp iarratais JSON                                    |
| `srv` | `hio_srv`, `tcp`, `signal` | Freastalaí HTTP ag `hio::srv` |
| `srv-mw` | `srv` | Meánchodán HTTP ginearálta ag `hio::srv` |
| `srv-tls`  | `srv`、`tls`                   | Lámhach TLS an fhreastalaí                                      |
| `srv-h2`   | `srv`                           | Freastalaí HTTP/2                                        |
| `srv-h3`   | `srv-tls`、`udp`                | Freastalaí HTTP/3                                        |
| `srv-cert` | `srv-tls`, `cert`              | Freastalaí TLS a dhéanann anailís dinimiciúil ar theisteall de réir SNI                      |
| `signal`   | `hio_signal`, `signal` inneall cúil     | Sruth comharthaí `hio::signal`                                 |
| `shm`      | `hio_queue`                     | Cuimhne chomhroinnte `hio::shm`                                  |
| `watch`    | cúl-raon `watch`                | fáilne ar chomhadlann agus ar mhontáistí `hio::watch` |
| `proc`     | cúl-raon `proc`                 | fo-phróiseas `hio::proc`                            |
| `tty`      | cúl-raon `tty`                  | eolas teirmínáil `hio::tty`                         |
| `ext`      | `hio_fs`                       | Feidhmeanna áisiúla leathnúcháin chórais chomhad `hio_fs::ext`                    |
| `bare`     | `hio_bare`                      | cúl-raon miotal gorr                                |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Áirithe `srv-h2`/`srv-h3`/`srv-cert`, gan `mock` ná `bare` |

Ar `target_os = "none"`, is féidir na slisní `bare`, `net`, `fs`, `watch`, `proc`, `tty` agus `shm` a chomhdhlúthú; ní bhíonn an `Runtime` atá tiomnaithe don óstach ar fáil, céanna le `sync`, `chan`, `dns`, `mesh`, `signal`, `tls`, `mock` agus cinn eile ar leibhéal an óstaigh, agus má chuirtear iad i bhfeidhm, ní féidir iad a chomhdhlúthú (`unresolved import` nó `std` in easnamh).
