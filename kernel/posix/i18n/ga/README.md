# hio_posix

Bonn poiblik POSIX do réthaíon hio, ag glacadh cumais ginearálta Unix a roinneann cúlraí Linux agus macOS: athshamhail glaoch córais, seoltaí agus roghanna suicead, suicead an ranga Unix, glaoch córais chomhais agus máipiú comharthaí. Soláthraíonn [hio_linux_sys](https://docs.rs/hio_linux_sys) aidigh toipeolaíocht, inneall comharthaí, scanáil mheáchain eolra, úpáráid próisis agus guthú faile; fanann na codanna iompairtha de mhapáil cuimhne roinnte agus codú timpeallachta próisis inláimhe anseo; soláthraíonn [hio_fsblock](https://docs.rs/hio_fsblock) paicín faile blocálta agus conradh ginearálta faile.

Tá lúibeachtaí ábhairthe difriúil ag dhá chúlra córais, ach tá na glaoch córais bhunúsacha beagnach comhionann. Cuirtear an cód seo i gceann áitt amháin; ní choinníonn na cúlraí ach a meicníc chríochnaithe féin, agus sainhrinn na ndifríochtaí oibreála coigil a shlochtar go lárnach le heangaile `cfg`.

## Príghnéisí

- Codú suicead seolta amháin: tacaíonn `SockAddrBuf` le seoltaí fad seasta Linux agus réamhfhhréamh `sin_len` Darwin araon, agus bind, connect, accept agus ceist a ainmneacha ina roinnt acu.
- Éiríonn trí chaoineáil suicead ranga Unix: láimhsíonn `SockAddrUn`, `bind_fd`, `reclaim_stale` go comhionann cosáin chomhais, an uimír shuimnithe Linux agus breathnú suicead fhágtha.
- Máipiú comharthaí comhionann: níl ach leagan amháin de chonbharsa idir uimhreacha comharthaí POSIX agus `SignalKind`. Iompraíonn hio_linux_sys láimhneoir `sigaction` Linux, sloc ceannairí cúplála agus an cláradh próisis-leibhéil; coinníonn `kqueue` macOS a chuid meicníc suiteála agus seolta amach.
- Cuimhne roinnte iompairtha: láimhsíonn `PosixShm` go comhionann mhapáil `MAP_SHARED`, seiceáil fad earráid chúlaithe, ghabháil agus scaipeadh saighnéar; fearr an modh cruthaithe le gach cúlra.
- Bonn próisis inláimhe: déanann `encode_env_pair` / `build_envp` codú timpeallachta sula dtíonn `fork` nó `posix_spawn`; soláthraíonn `proc_kill` comharthaí caighdeánacha go hiomlán.
- Cláradh húc lag: úsáideann `AuxList` `WeakHookList` ó [hio_slab](https://docs.rs/hio_slab) chun húca fola a stóráil; in gach turas, uasghraofar húca beo isteach ar `Rc` agus tabhairtear don ghlaothóir; oibríonn comhlíonta tar éis iarmhair a bheith críochnaithe, is féidir iad a chur isteach sa lúib céanna, agus gairtear húca básaithe san fholú céanna.

## Gheataí gniomha

| Ainm gniomha | A chuirtear chun cinn i gceangal | Cumas nua |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Gníomh folamh réamhshocraithe | Gan aon cheann | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec` |
| `net` | Gan aon cheann | `SockAddrBuf`, `sock_name`, roghanna suicead slánuimhir, socruithe neamh-bhlocálacha, cúnamh éisteachta agus `sock_fionread` soiléireach |
| `tcp` | `net` | `iov_dst` agus `class_for_hint` |
| `udp` | `net` | Roghanna glacadh aice srutha páirte |
| `uds` | `net` | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale` |
| `fs` | Gan aon cheann | Cúnamh oscailt/comhghabháil/roinnte amlaidh/comhairle/soic aicse/ceangal POSIX |
| `signal` | Gan aon cheann | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind` |
| `shm` | Gan aon cheann | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd` |
| `proc` | Gan aon cheann | `encode_env_pair`, `build_envp`, `proc_kill` |

Ní dhéanann spriocanna neamh-Unix aon mhoduil a chompáil; is féidir an crate a thógáil go réidh, chun seiceáil ghearrán a dhéanamh ar an oileán oibre ar fad.

## Eagraíocht comhaid

- `src/lib.rs`: eagraíocht moduile agus gheataí gniomha.
- `src/err.rs`: ghabháil earráide, athshamhail chomhartha briseadh agus tógáil paraiméadar neamhbhailí.
- `src/aux.rs`: cláradh húc cúnta críochnaithe `AuxList` (ar bhonn `hio_slab::WeakHookList`) agus gaireacht liosta cúplála.
- `src/guard.rs`: cúnamh ar shaighnéar am `check_raw_fd` agus `set_cloexec`.
- `src/net.rs`: seoltaí suicead, ceist a ainmneacha, roghanna slánuimhir agus grádú méid seolta/glacadh.
- `src/uds.rs`: seoltaí suicead ranga Unix, oscailt, ceangal agus gaireacht comhaid fhágtha.
- `src/fs.rs`: cúnamh glaoch córais chomhais agus eolra POSIX.
- `src/signal.rs`: máipiú uimhreacha comharthaí POSIX agus aicmeanna comharthaí, le haghaidh úsáid a dhéanamh ag gach cúlra agus hio_linux_sys.
- `src/shm.rs`: mhapáil `MAP_SHARED` agus ghabháil saighnéar cuimhne roinnte.
- `src/proc.rs`: codú timpeallachta próisis inláimhe agus seoladh comharthaí.

## Úsáid agus comhéagrú

Caithfear an gné `net` a chur chun cinn don shampla seo a leanas:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Codú amháin ar sheoltaí IPv4 agus IPv6; bind, connect, accept ar an bhfhuaimh chéanna.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Nuair a bhriseann comhartha glaoch córais, déantar aigh; aon earráid eile a fhill ar an oiread.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Díbháil saighnéar inbhéanaithe, chun -1 a sheachaint i dtreo an choigil.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Seoltaí suicead

Tacaíonn `SockAddrBuf` le seoltaí fad seasta Linux agus réamhfhhréamh `sin_len` Darwin araon; `from_addr`, `as_ptr`, `addr_len` agus `to_addr` a gcaitear le bind, connect, accept agus ceist a ainmneacha.

### Athshamhail glaoch córais

Déanann `retry_eintr` an cluaine a athrith nuair a fhilltear `EINTR`; láimhsíonn `retry_eintr_size` glaoch córais a fhill `isize`; filltear aon earráid eile láithreach mar `IoError`; úsáidtear `interrupted` agus `would_block` chun an difríocht idir athshamhail agus ábhairt a dhéanamh soiléir.

### Cúnamh saighnéar

Díbháil `check_raw_fd` saighnéar inbhéanaithe sula seoltar chuig an gcoigil; cuireann `set_cloexec` ar an saighnéar comhartha go scaoileann sé ar dhúnadh.

### Cláradh húc lag

Cuimseann `AuxList` húca fola le `Weak<dyn AuxDrain>`; `register` a chuireann leis; gairtear `reclaim_idle` eintreach básaithe de réir acmhainne; `has_idle_capacity` a úsáideann lúibeachadh imeachtaí chun a fháil amach an gá le folú.
