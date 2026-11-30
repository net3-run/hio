# hio

Aghaidh ar an am-rnála asinchrónach (aon-snáithe do gach néas). Ní bhraitheonn an t-aipliceáil ach ar an gciste seo amháin; roghnaítear an cúil platfóir go statach ag an leibhéal comhriachtaithe: úsáidtear io_uring nó epoll ar Linux, kqueue ar macOS, IOCP ar Windows, agus fáinne críochnaithe a sholáthraíonn an cárta ar chruaille amh.

Cuirtear gach céim ar siúl de réir riachtanais: líonra (TCP/UDP/UDS), comhaid, DNS, TLS, éirí HTTP, comharthaí, taimnéirí, sceidealú idir-néas agus canainéil. Níl glacadh oibre uilíriúil ann, agus níl staid chomhroinnte idir-néas ann; bíonn aon tiomóir, aon phool bhuaiste agus aon chiuine tasc ag gach néas, agus ní thagann comhoibriú idir-néas ach trí theachtaireachtaí agus arnaigh.

## Príomhgheannta

- Spleáchas amháin: níos scríobhann an t-aipliceáil ach `use hio::...`; cumtha an cúil agus paicéid an réimse go statach trí ghnéití, agus ní thiteann roghnú platfóir ar gach glao.
- Eisclusach gach néas: tiúnaíonn `Runtime` amháin aon néas amháin, ní gá `Send` do thascanna, agus ní thrasnaíonn an tiomóir, an pool bhuaiste ná an ciuine na snáithíní.
- Ailiarní statacha platfóir: ceanglaítear `PlatPlatform`, `PlatDriver`, `PlatTopo` agus `PlatWake` leis an gcóras sprioc ag an leibhéal comhriachtaithe, agus déanann an gcód gnó monótú de réir acu.
- Céimeanna cruaille: asraíonn `RuntimeBuilder` doimhneacht fháinne, modh cnaipe agus tairseach pool bhlocála de réir réamhshocruithe agus amlánú cruaille; táineann `Runtime::profile` na luachanna a bhfuil éifeacht acu go díreach.
- Dá-mhodh ionchaiscoir: tiúnaíonn `Runtime::block_on` de láimh; ag an leibhéal comhriachtaithe, chumtha `#[hio::main]` agus `#[hio::test]` ionchaisc aon-néasa nó iol-néas siméadrach.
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
- `spawn` / `spawn_in`: cuireann tascanna `!Send` isteach i ngrúpa sceidealaithe an néis seo, agus iníonn `JoinHandle` fuaimnithe.
- `spawn_blocking`: ghabhann pool snáithíní oibre an néis seo (lúntaigh-tosaithe) an gclos blocála.
- `set_group_share` / `group_share`: cothaíonn an cuid chothrom an ghrúpa sceidealaithe.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: léigh tiomóir, cumas, céim agus lámh arnaigh an néis seo.
- `current_driver` / `try_current_driver`: faighear tiomóir an néis reatha ón taobh istigh den am-rnála.

### Iol-néas agus ionchaisc mheacra

`run_each`: cruthaíonn `Runtime` cheangailte do gach néas, ríonn sé ar an gclos céanna go siméadrach, agus bailíonn sé torthaí de réir ord na néisi in a dhiaidh.

```rust
use hio_trait::Placement;

// Iníonn gach ceann de na 4 néas a dhéine féin.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` agus `#[hio::test]`: ath-éilíonn [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) iad faoi ghné `macro`. Réamhshocrú `mode = "master"`; faoi `mode = "each"`, ríonn gach néas cóip amháin, agus iníonn an luach ón néas 0.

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

Cuirtear cineálacha na gciste `hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` agus `hio::tty` in áireamh de réir ghné, aistí na gciste chomhfhreagraí a bhaint amach. Soláthraíonn `hio::time` `sleep`, `timeout` agus `interval`; soláthraíonn `hio::topo` amlánú toipeolaíochta, liosta néisi ar fáil agus ceangal néas.

## Gáitiú gnéití

| ghné         | gáitiú comhcheangailte          | cumas nua                                            |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| réamhshocrú  | `macro`                         | `Runtime`, ailiarní platfóir agus ionchaisc mheacra |
| `macro`    | gan aon cheann                  | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | gan aon cheann                  | aonaid shioncronacha aon-néas `hio::sync`            |
| `mesh`     | gan aon cheann                  | sceidealú idir-néas `hio::mesh`                      |
| `chan`     | `hio_chan/rt`                   | canainéil blocála agus asinchrónacha `hio::chan`    |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                               |
| `net`      | cúil `net`                      | bonn chosáin `hio::net`                               |
| `tcp`      | `net`                           | sruthanna TCP agus éisteacht `hio::tcp`               |
| `udp`      | `net`                           | pacéidí agus seoladh/ghlanadh baille `hio::udp`      |
| `uds`      | `net`                           | cosáin réigiún Unix `hio::uds`                       |
| `dns`      | `net`, `udp`, `sync`            | réititheoir `hio::dns`                                 |
| `fs`       | cúil `fs`                       | comhaid asinchrónacha `hio::fs`                       |
| `tls`      | `hio_tls/ktls`                  | sruthanna TLS `hio::tls`                               |
| `req`      | `tcp`, `dns`, `tls`, `fs`       | éirí HTTP `hio::req`                                   |
| `req-json` | `req`                           | corp iarratais JSON                                    |
| `signal`   | `hio_signal`                    | sruth comharthaí `hio::signal`                       |
| `shm`      | `chan`                          | cuimhne choiteann `hio::shm`                          |
| `watch`    | cúil `watch`                    | garcháin ar shloinn agus dréachtaí `hio::watch`      |
| `proc`     | cúil `proc`                     | phróisis inbhí `hio::proc`                            |
| `tty`      | cúil `tty`                      | eolas tarmhéid `hio::tty`                             |
| `ext`      | leathnú `fs`, `net`            | roghanna leathnaithe comhaid agus cosáin             |
| `pass`     | `uds`                           | ghlacadh dearbhóirí réigiún Unix                    |
| `bare`     | `hio_bare`                      | cúil ar chruaille amh                                 |
| `full`     | gach ceann                      | cumadh iomlán                                         |

Faoi `target_os = "none"`, níl ach an fheidhm `bare`, `net`, `fs` agus `watch` ceadaithe: ní bhíonn `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` ná `mock` óstach ar fáil ar chruaille amh, agus nuair a chuirtear siad ar siúl, tugann `compile_error!` deimhneacht shonrach.
