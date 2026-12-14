# hio

Async runtime-framendi með einum þræði á hvern kjarna. Forritið treystir aðeins á þetta eina crate; bakendur vettvangs eru fastvaldir í þýðingartíma: Linux notar io_uring eða epoll, macOS notar kqueue, Windows notar IOCP, bert járn notar completion ring sem borðið býður upp á.

Pakkninganafn og bókasafnsnafn eru bæði `hio`. Strengingartákn eins og röðunarhópar, rásategundamerki og kTLS umbreytingar eru merkt `#[doc(hidden)]`; bakendasamningar eins og `DriverCfg` og `PollMode` eru nú afhjúpaðir af `hio::r#trait`, og hið opinbera yfirborð miðast við eftirfarandi einingar.

Hvert lag er virkjað eftir þörf: net (TCP/UDP/UDS), skrár, DNS, TLS, HTTP-vélti, boð, tímaætlun, skipulag milli kjarna og leiðir. Engin almenngild vinnuþjófnaðir og engin sameiginleg staða milli kjarna; hver kjarni eigner sér sinn eigin stjórn, búfæri og öskju, og samskipti milli kjarna fer eingöngu í gegnum boð og vakningar.

## Aðalatriði

- Eitt tengil: Notendur skrifa aðeins `use hio::...`, bakendar og sviðspakar eru stöðugt samþættaðir með eiginleikum, og vökvaval er ekki tekið við hverja hringköllun.
- Eign kjarnans: einn `Runtime` hreyfði einn kjarna; verkefni þurfa ekki `Send`; stjórn, búfæri og öskja eru ekki milli þráða.
- Kyrrstæð vettvangsefnisheiti: `PlatPlatform`, `PlatDriver` og `PlatTopo` bindast markkerfinu í þýðingartíma, og viðskiptakóði sérhæfist í samræmi við það; `PlatWake` er vekhandfang sem `local_wake` skilar.
- Hagnýt stig: `RuntimeBuilder` leiðir út fullnæringargraða, bíðhamur og hámarksstærð blokköndum pól miðað við forföstud og hagnýtt greiningu; `Runtime::profile` ber fram raunveruleg gildi.
- Tveggja stiga inngangspunktur: `Runtime::block_on` handvirkað, `#[hio::main]` og `#[hio::test]` samþætta ein-karna eða samhverfa fjölkersna-innanga í tölvutíma.
- Lóðréttir eiginleikar: net, skrár, DNS, TLS, HTTP, boð, leiðir og fjöl-kjarnamynd eru hver um sig lakaðir; óvirkjöld lög komist ekki í háðamynstur.
- Baremetal-framhliða: við `target_os = "none"` er samsett með `#![no_std]` + `alloc`; þáttategundirnar eru viðvarðar og vettvangseigin `Runtime` er fjarlögð.

## Notkun og viðmót

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Smíðaðu ein-kjarna keyratíma; atburðaslaði hleptur við núverandi þráð.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Verkefni þurfa ekki Send; geta fengið Rc og RefCell o.fl. eintraða staða.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Ein-kjarna keyratími

`Runtime::new` samsett með sjálfgefinum stillingum; þar sem bakendi, stig eða kjarnatengd er nauðsynleg, notaðu `RuntimeBuilder`.

- `RuntimeBuilder::new`: sjálfgefinn `Backend::Auto`, `ProfilePreset::Balanced`, engin kjarnatengd.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` og `Iocp`; ef ófullnæmandi hringur er tilgreindur fyrir núverandi vettvang, skilar `build` `Unsupported`.
- `preset` / `profile`: velur stig eða setur beint inn leiðna `HardwareProfile`.
- `pin_cpu` / `pin_li` / `numa_local`: tengið einn rökfræðilegan kjarna, hóp kjarna eða næsta NUMA hnút.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: tímalokahraði og hringform.
- `build`: myndað `Runtime`; ef kjarni hafnar pollun eða skráningu, fellur það aftur og `profile` ber fram raunverulegt gildi.

`Runtime` veitir:

- `block_on`: hreyfir einn future í núverandi þráð; í ábúna er virkur stjórn-samhengi settur.
- `spawn` / `spawn_in`: setja `!Send` verkefni í röð í röðunarhóp þessa kjarna og skila `JoinHandle` sem hægt er að bíða eftir; röðunarhópar og kvótastillingarhlutir eru sóttir úr `hio::rt::tuning`.
- `spawn_blocking`: gefur blokkandi fall á seigandi starfþráðapól þess kjarna.
- `set_group_share` / `group_share`: stillið réttláta hlutdeild uppfærsluhóps.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: lestur stjórn, hæfni, stig og vakningsvottorð fyrir þann kjarna.
- `current_driver` / `try_current_driver`: náðir við stjórn núverandi kjarna innan keyratíma.

### Merki og Ctrl+C

`hio::signal` veitir merkjastreymi, einu sinni bíð, endurskráningu og lokunarlás, auk óbeinnar bindings við Ctrl+C-inngang núverandi keyrslu. `ShutdownFlag` skráir Ctrl+C (`watch_ctrl_c_shutdown` innifelur einnig Unix-merkið `SIGTERM`) í lás sem má deila milli kjarna; rammahringrásir sem ekki er hægt að bíða eftir þurfa aðeins að kanna `hit` milli ramma.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // Kall utan keyrslu skilar villu og er ekki lengur faldið niður í false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // Endurstillir stýriborð, prentar yfirlit og fer út.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: búa til lás, kanna, lesa tegund merkis, stilla handvirkt og endurstilla.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: hlusta á Ctrl+C og lokunarmarkið á núverandi keyrslu að skilgreindum skilyrðum, skrá sendinguna í tilviljaðan lás og skila bakenda-`SignalWatch`; kall utan keyrslu skilar villu.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: keyra afturkall einu sinni við fyrstu sendingu; verkefnið tilheyrir áfram núverandi keyrslu.

Þegar `SignalWatch` er fargað er aðeins handfangur lauslauss; hlustunarverkefnið lifir áfram með keyrslunni. Til að afnema skal kalla `abort` á því.

### Föst biðminni

`hio::fs` afhjúpar les og skrif á skráðum biðminnum sem bakendinn hefur þegar útfært; kallandinn þarf ekki að nefna `io_uring`-gerðir:

- `fixed_buf`: hvort núverandi rekill festir skráð biðminni; `epoll`, `kqueue` og IOCP skila `false`, bert járn býður ekki upp á þennan framendaflokk.
- `register_buf_li` / `unregister_buf_li`: skrá samfellt minnissvæði sem fast biðminni; á meðan skráning stendur má ekki frelsa eða endurúthluta þessu minnissvæði.

Eftir skráningu munu venjulegar `read_at` / `write_at` sjálfkrafa skipta yfir í `READ_FIXED` / `WRITE_FIXED` þegar biðminnið liggur að öllu leyti innan skráðrar raufar; biðminni sem lenda utan halda áfram á venjulegri leið. Fastir flutningar bera enn eignarrétt biðminnisins, og ef future er hætt við geymir rekillinn biðminnið þar til því lýkur, þannig að engin viðbótar viðmót fyrir hráa bendla eru nauðsynleg. Algeng orsök mistaka við skráningu er takmörk kjarnans á læstu minni; í því tilviki er `fixed_buf` enn `true`, og kallandinn ætti að ákveða út frá skilagildi `register_buf_li` hvort halda eigi skráningu áfram. `unregister_buf_li` er `unsafe`: afskráningu má aðeins framkvæma eftir að allir fastir flutningar hafa lokist.

### Fjöl-kjarnar og mörk-inngangur

`run_each` setur tengd `Runtime` fyrir hvern kjarna, keyrir sama fallið sýmmetrískt og safnar niðurstöðum samkvæmt kjarnaröð.

```rust
use hio_trait::Placement;

// 4 kjarnar skila sínum eigin vísitölu.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` og `#[hio::test]` eru endurgreind með [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) undir `macro` eiginleika. Sjálfgefið `mode = "master"`; þegar `mode = "each"` keyrir hver karni sitt dæmi, og gildið frá karninum 0 er skilað.

```rust
use std::io;

// Samsettur ein-kjarna inngang samsetningartíma.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### HTTP-þjónn

Eftir að `srv`-eiginleikinn er virkjaður festur `hio::srv` `hio_srv` við drifara núverandi palls og veitir `Server::bind` og `with_ctrl_c` sem fást óbeint úr núverandi keyrslu:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // Hlustunarfang er bundið við kjarna keyrslunnar, Ctrl+C-lás er settur upp samhliða.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: binda við kjarna núverandi keyrslu, tilviljaðan netkjarna eða þegar hlustaðan sokk.
- `with_ctrl_c`: setur upp Ctrl+C- / `SIGTERM`-hlustun sem aðeins er virkjuð einu sinni af `serve`; jafngildir því að senda inn `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: fá `hio_srv::Server` með tilgreindum drifaragögn.
- `with_tls` og `serve_h3` eru innleidd af `srv-tls`- og `srv-h3`-eiginleikunum að skilgreindum skilyrðum.

### Hagnýt stig

`ProfilePreset` hefur `Balanced`, `Latency`, `Throughput` og `LowMemory`. `Runtime::profile` skilar fullnæringargráðu, `poll_mode`, `napi`, `page_byte` o.s.frv. sem stjórn samþykkti raunverulega; beiðnir sem kjarni hafnaðir birtast sem afturfærslu gildi, ekki sem beiðnar gildi.

### Endurútgáfa mótta

`hio::buf`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::idle`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::cert`, `hio::req`, `hio::srv`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` og `hio::tty` birta gerðir úr viðeigandi crate í samræmi við virka eiginleika. `hio::rt` býður upp á `Runtime`, `CoreCtx`, `run_each` og stöðug vettvangssamheiti (þar á meðal `PlatWake`), og undireiningin `tuning` birtir fínstillingu á áætlunarhópum, forkeyrslu og kjarnastöðu; `hio::r#trait` býður upp á bakendasamninga eins og `DriverCfg`, `PollMode` og `SetupTier`. `hio::time` býður upp á `sleep`, `timeout`, `interval`, `TimerSlot` og lestur á veggklukku; `hio::slab` endurútflýtur auk þess íngrípendi tengdlista, `WakerSlot`, `WeakHookList` og frestaða biðröð; `hio::buf` endurútflýtur auk þess `ManagedBuf` og grunnaðgerðir fyrir pottastýrða afritun; `hio::sync` inniheldur `watch`-útsendingarrás; `hio::topo` býður upp á topólógíugreiningu, lista yfir tiltæka kjarna og kjarnafestingu. `hio::tcp` býður einnig upp á `listen`, `listen_reused`, `connect` og `connect_host`; `hio::idle` býður upp á `IdleTcpSet`, `IdleEvent`, `IdleKey`, `idle_set`, `idle_set_with` og `idle_set_on` þegar `idle`-eiginleikinn er virkur; `hio::dns` endurútflýtur `connect_happy` og `connect_happy_with` þegar `tcp`-eiginleikinn er virkur; `hio::tls` endurútflýtur `TlsSplit`, `TlsReadHalf`, `TlsReadIo`, `TlsWriteHalf` og `ktls_compiled`; `hio::cert` sameinar og endurútflýtur `hio_cert` og `hio_cert_trait` þegar `cert`-eiginleikinn er virkur; `hio::signal` býður einnig upp á `ShutdownFlag`, `ReloadFlag`, `PlatSignal`, `PlatControl`, `open_signal`, `open_control`, `watch_reload` og `watch_ctrl_c*`. Bæði aðgangsföll fyrir þráðasamhengi og eftirvakningarhókar eru sótt beint úr rót crate-ins: `current_driver`, `current_net_core`, `current_resolver` (`try_`-form þeirra meðtalin) og `register_wake_hook` / `unregister_wake_hook`.

## Eiginleikalokun

| Eiginleiki | Opnaður með | Nýjar hæfni |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Sjálfgefið | `macro`, `epoll`, `uring` | `Runtime`, pallsamheiti, makróaðgangar og sjálfgefin atburðarhringrás |
| `macro`    | Engin                           | `#[hio::main]`, `#[hio::test]`                        |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock`   |
| `sync`     | Engin                           | `hio::sync` samstillandi kjarnaefni (ein-karni)       |
| `mesh`     | Engin                           | `hio::mesh` fjölkersna-skipting                        |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokkandi og ósamstillandi raðir           |
| `net`      | Bakendi `net`                   | `hio::net` grunnskipan fyrir stíga                    |
| `tcp`      | `net`                           | `hio::tcp` TCP straumar og hlustun                    |
| `idle` | `tcp`, `hio_tcp/idle` | `hio::idle` fjölmargra tómra TCP-hlustana í hópum (enginn aukakostnaður á venjulegum hlýjum leiðum) |
| `udp`      | `net`                           | `hio::udp` pakkasending og bulkasending/þef           |
| `uds`      | `net`                           | `hio::uds` Unix svæðisstíga                          |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` leitaðill                                  |
| `fs`       | Bakendi `fs`                    | `hio::fs` ósamstillandi skrár                        |
| `tls` | `hio_tls`, `hio_req?/tls` | `hio::tls` TLS-streymar í notendaham |
| `cert`     | `tls`, `hio_cert`, `hio_cert_trait` | Einkjarna dynmísk vottorðahraðgeymsla og hleðslusamningur í `hio::cert`               |
| `ktls` | `tls`, `hio_tls/ktls`, `hio_linux/ktls` | Valfrjáls afbyrging TLS í kjarna eftir handsköpun |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP viðskiptavinur                       |
| `req-json` | `req` | JSON-beiðnukroppi |
| `srv` | `hio_srv`, `tcp`, `signal` | `hio::srv` HTTP-þjónn |
| `srv-mw` | `srv` | `hio::srv` almennt HTTP-millihjálparkerfi |
| `srv-tls`  | `srv`、`tls`                   | TLS-samþykki þjónar                                      |
| `srv-h2`   | `srv`                           | HTTP/2-þjón                                        |
| `srv-h3`   | `srv-tls`、`udp`                | HTTP/3-þjón                                        |
| `srv-cert` | `srv-tls`, `cert`              | TLS-þjónn sem velur vottorð dynmískt eftir SNI                      |
| `signal`   | `hio_signal`、`signal` í bakendanum     | `hio::signal`-merkjastreymir                                 |
| `shm`      | `hio_queue`                     | `hio::shm`-deilt minni                                  |
| `watch`    | Bakendi `watch`                 | `hio::watch` hlustun á möppur og uppsetningar       |
| `proc`     | Bakendi `proc`                  | `hio::proc` undirferlar                              |
| `tty`      | Bakendi `tty`                   | `hio::tty` upplýsingar um stöðvar                   |
| `ext`      | `hio_fs`                       | `hio_fs::ext`-auðveldaðar aðgerðir fyrir skráarkerfisviðbætur                    |
| `bare`     | `hio_bare`                      | Óstýttur bakendi                                   |
| `full`     | `macro`, `sync`, `mesh`, `chan`, `idle`, `tcp`, `udp`, `uds`, `shm`, `watch`, `ext`, `proc`, `tty`, `signal`, `dns`, `fs`, `tls`, `cert`, `req-json`, `srv-mw`, `srv-h2`, `srv-h3`, `srv-cert` | Inniheldur `srv-h2`/`srv-h3`/`srv-cert`, en hvorki `mock` né `bare` |

Á `target_os = "none"` er hægt að þýða `bare`、`net`、`fs`、`watch`、`proc`、`tty` og `shm` skurði; `Runtime` sem er eingönguleg af hástöðu, sem og `sync`、`chan`、`dns`、`mesh`、`signal`、`tls`、`mock` og aðrir höstlaghlutar, eru ekki tiltækir; þegar þeir eru virkjaðir verður þýðing ómöguleg (`unresolved import` eða vantar `std`).
