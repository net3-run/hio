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

### Céimeanna cruaille

Tá `Balanced`, `Latency`, `Throughput` agus `LowMemory` ag `ProfilePreset`. Iníonn `Runtime::profile` doimhneacht fháinne a ghlac an tiomóir i ndáirí, `poll_mode`, `napi`, `page_byte` msb.; taispeánann iarratais a dhiúltódh an kairnéal ina luacha fiabhróid, agus ní scríobhtar an luach iarratach mar fhírinne.

### Ath-éilí modúlacha

Nochtann `hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` agus `hio::tty` cineálacha na gcrate comhfhreagrach de réir na ngnéithe. Soláthraíonn `hio::rt` `Runtime`, `CoreCtx`, `run_each` agus ailiasanna ardáin statacha, agus nochtann a fhomhodúl `tuning` tiúnú ghrúpaí sceidealaithe, réamhghabhála agus staid an eithne; soláthraíonn `hio::r#trait` conarthaí inneall cúil ar nós `DriverCfg`, `PollMode` agus `SetupTier`. Soláthraíonn `hio::time` `sleep`, `timeout` agus `interval`; soláthraíonn `hio::topo` brath topology, liosta eithne atá ar fáil agus ceangal eithne. Soláthraíonn `hio::tcp` freisin `listen`, `listen_reused`, `connect` agus `connect_host`; soláthraíonn `hio::idle` faoin ngné `idle-poll` `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` agus `idle_set_on`; ath-onnmhairíonn `hio::dns` faoin ngné `tcp` `connect_happy` agus `connect_happy_with`; ath-onnmhairíonn `hio::tls` `TlsSplit`, `TlsReadHalf`, `TlsWriteHalf` agus `ktls_compiled`.

## Gáitiú gnéití

| ghné         | gáitiú comhcheangailte          | cumas nua                                            |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| réamhshocrú  | `macro`                         | `Runtime`, ailiarní platfóir agus ionchaisc mheacra |
| `macro`    | gan aon oibleamh              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | gan aon oibleamh              | prionsabail sioncronú aonrothach `hio::sync`         |
| `mesh`     | gan aon oibleamh              | scéideáil idir na crotha `hio::mesh`                |
| `chan`     | `hio_chan/rt`                   | canáil bhlocála agus neamhshioncronacha `hio::chan`  |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                              |
| `net`      | cúl-raon `net`                  | bonnán soicéid `hio::net`                            |
| `tcp`      | `net`                           | sruthanna TCP agus éisteacht `hio::tcp`              |
| `idle-poll`| `tcp`, `hio_idle`               | Éisteacht bhaisc TCP neamhghníomhach ard-dlúis `hio::idle` (gan aon chostas ar an gcosán te normálta) |
| `udp`      | `net`                           | phasáin agus cur/glac maiseach `hio::udp`            |
| `uds`      | `net`                           | soicéid rannán Unix `hio::uds`                      |
| `dns`      | `net`, `udp`, `sync`            | réititheoir `hio::dns`                              |
| `fs`       | cúl-raon `fs`                   | comhaid neamhshioncronacha `hio::fs`                |
| `tls`      | `hio_tls/ktls`, `hio_linux/ktls`, `hio_req?/tls` | Sruth TLS `hio::tls`                                    |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | cleinte HTTP `hio::req`                             |
| `req-json` | `req`                           | corp iarratais JSON                                    |
| `signal`   | `hio_signal`, `signal` inneall cúil     | Sruth comharthaí `hio::signal`                                 |
| `shm`      | `chan`                          | cuimhne roinnte `hio::shm`                          |
| `watch`    | cúl-raon `watch`                | fáilne ar chomhadlann agus ar mhontáistí `hio::watch` |
| `proc`     | cúl-raon `proc`                 | fo-phróiseas `hio::proc`                            |
| `tty`      | cúl-raon `tty`                  | eolas teirmínáil `hio::tty`                         |
| `ext`      | leathnú `fs`, `net`            | roghanna leathnaithe comhaid agus cosáin             |
| `pass`     | `uds`                           | ghlacadh dearbhóirí réigiún Unix                    |
| `bare`     | `hio_bare`                      | cúl-raon miotal gorr                                |
| `full`     | gach ceann                      | cumadh iomlán                                         |

Faoi `target_os = "none"`, níl ach an fheidhm `bare`, `net`, `fs` agus `watch` ceadaithe: ní bhíonn `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` ná `mock` óstach ar fáil ar chruaille amh, agus nuair a chuirtear siad ar siúl, tugann `compile_error!` deimhneacht shonrach.
