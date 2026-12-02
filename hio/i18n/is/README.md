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

### Hagnýt stig

`ProfilePreset` hefur `Balanced`, `Latency`, `Throughput` og `LowMemory`. `Runtime::profile` skilar fullnæringargráðu, `poll_mode`, `napi`, `page_byte` o.s.frv. sem stjórn samþykkti raunverulega; beiðnir sem kjarni hafnaðir birtast sem afturfærslu gildi, ekki sem beiðnar gildi.

### Endurútgáfa mótta

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` og `hio::tty` afhjúpa gerðir samsvarandi crate-a eftir eiginleikum. `hio::rt` býður `Runtime`, `CoreCtx`, `run_each` og kyrrstæð vettvangsefnisheiti; undireiningin `tuning` hans afhjúpar röðunarhópa, forkeypi og stillingar kjarnastöðu; `hio::r#trait` býður bakendasamninga eins og `DriverCfg`, `PollMode` og `SetupTier`. `hio::time` býður `sleep`, `timeout` og `interval`; `hio::topo` býður könnun á staðfræði, lista yfir tiltæka kjarna og kjarnafestingu.

## Eiginleikalokun

| Eiginleiki | Opnaður með | Nýjar hæfni |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Sjálfgefið | `macro` | `Runtime`, vettvangsnefni og mörk-inngangur |
| `macro`    | Engin                           | `#[hio::main]`, `#[hio::test]`                        |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock`   |
| `sync`     | Engin                           | `hio::sync` samstillandi kjarnaefni (ein-karni)       |
| `mesh`     | Engin                           | `hio::mesh` fjölkersna-skipting                        |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokkandi og ósamstillandi raðir           |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                                |
| `net`      | Bakendi `net`                   | `hio::net` grunnskipan fyrir stíga                    |
| `tcp`      | `net`                           | `hio::tcp` TCP straumar og hlustun                    |
| `udp`      | `net`                           | `hio::udp` pakkasending og bulkasending/þef           |
| `uds`      | `net`                           | `hio::uds` Unix svæðisstíga                          |
| `dns`      | `net`, `udp`, `sync`            | `hio::dns` leitaðill                                  |
| `fs`       | Bakendi `fs`                    | `hio::fs` ósamstillandi skrár                        |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS straumar                              |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP viðskiptavinur                       |
| `req-json` | `req` | JSON-beiðnukroppi |
| `signal`   | `hio_signal`                    | `hio::signal` merkistraumar                          |
| `shm`      | `chan`                          | `hio::shm` sameiginlegt minni                        |
| `watch`    | Bakendi `watch`                 | `hio::watch` hlustun á möppur og uppsetningar       |
| `proc`     | Bakendi `proc`                  | `hio::proc` undirferlar                              |
| `tty`      | Bakendi `tty`                   | `hio::tty` upplýsingar um stöðvar                   |
| `ext` | `fs`, `net` framleiðsla | Framleiðsla skráa- og netgagna vali |
| `pass` | `uds` | Unix-svæði lýskjalfærslur |
| `bare`     | `hio_bare`                      | Óstýttur bakendi                                   |
| `full` | Allt | Fullkomin samsetning |

`target_os = "none"` leyfir aðeins `bare`, `net`, `fs` og `watch` lög: vettvangseigin `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` og `mock` eru ónotuð á baremetal, og virkjun gefur `compile_error!` með greinandi skýringu.
