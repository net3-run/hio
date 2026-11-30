# hio

Asynkron keyratími-framhliða, ein þráður á hvern kjarna. Forrit berst aðeins eftir þessari einu crate; vettvangsbakendi er valinn statískt við samsetningu: Linux notar io_uring eða epoll, macOS notar kqueue, Windows notar IOCP og baremetal notar fullnæringarreit sem borðan veitir.

Hvert lag er virkjað eftir þörf: net (TCP/UDP/UDS), skrár, DNS, TLS, HTTP-vélti, boð, tímaætlun, skipulag milli kjarna og leiðir. Engin almenngild vinnuþjófnaðir og engin sameiginleg staða milli kjarna; hver kjarni eigner sér sinn eigin stjórn, búfæri og öskju, og samskipti milli kjarna fer eingöngu í gegnum boð og vakningar.

## Aðalatriði

- Eina háð: forrit skrifar aðeins `use hio::...`; bakendi og þáttapakkar eru samsettir statískt í eiginleikum, og vettvangsval fellur ekki á hverja hagi.
- Eign kjarnans: einn `Runtime` hreyfði einn kjarna; verkefni þurfa ekki `Send`; stjórn, búfæri og öskja eru ekki milli þráða.
- Statískir vettvangsnefni: `PlatPlatform`, `PlatDriver`, `PlatTopo`, `PlatWake` eru tengd við markkerfið samsetningartíma; forritskódi er einlægður miðað við þetta.
- Hagnýt stig: `RuntimeBuilder` leiðir út fullnæringargraða, bíðhamur og hámarksstærð blokköndum pól miðað við forföstud og hagnýtt greiningu; `Runtime::profile` ber fram raunveruleg gildi.
- Tvískiptur inngangur: `Runtime::block_on` hreyfir handvirkt; `#[hio::main]` og `#[hio::test]` setja ein-kjarna eða sýmmetrískan fjöl-kjarna inngang samsetningartíma.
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
- `spawn` / `spawn_in`: setur `!Send` verkefni í uppfærsluhóp þess kjarna; skilar bíðanlegum `JoinHandle`.
- `spawn_blocking`: gefur blokkandi fall á seigandi starfþráðapól þess kjarna.
- `set_group_share` / `group_share`: stillið réttláta hlutdeild uppfærsluhóps.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: lestur stjórn, hæfni, stig og vakningsvottorð fyrir þann kjarna.
- `current_driver` / `try_current_driver`: náðir við stjórn núverandi kjarna innan keyratíma.

### Fjöl-kjarnar og mörk-inngangur

`run_each` setur tengd `Runtime` fyrir hvern kjarna, keyrir sama fallið sýmmetrískt og safnar niðurstöðum samkvæmt kjarnaröð.

```rust
use hio_trait::Placement;

// 4 kjarnar skila sínum eigin vísitölu.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` og `#[hio::test]` eru endurútgöfin af [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) undir `macro` eiginleika. Sjálfgefinn `mode = "master"`; við `mode = "each"` keyrir hver kjarni eigin afskrift og skilar gildi kjarna 0.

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

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` og `hio::tty` opna tegundir samsvarandi crate eftir eiginleikum. `hio::time` veitir `sleep`, `timeout` og `interval`; `hio::topo` veitir topólögigreiningu, lista yfir notkunarkjarna og kjarnatengd.

## Eiginleikalokun

| Eiginleiki | Opnaður með | Nýjar hæfni |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Sjálfgefið | `macro` | `Runtime`, vettvangsnefni og mörk-inngangur |
| `macro` | Engin | `#[hio::main]`, `#[hio::test]` |
| `mock` | `hio_mock` | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync` | Engin | `hio::sync` ein-kjarna samstillingarprím |
| `mesh` | Engin | `hio::mesh` uppfærsla milli kjarna |
| `chan` | `hio_chan/rt` | `hio::chan` blokkandi og asynkronar leiðir |
| `bytes` | `hio_buf/bytes` | `ByteBuf`, `ByteBufMut` |
| `net` | Bakendi `net` | `hio::net` netgagna gerd |
| `tcp` | `net` | `hio::tcp` TCP-straumar og hlustun |
| `udp` | `net` | `hio::udp` datagram og fjölgaðar sendi og móttekni |
| `uds` | `net` | `hio::uds` Unix-svæðisskrun |
| `dns` | `net`, `udp`, `sync` | `hio::dns` leitar |
| `fs` | Bakendi `fs` | `hio::fs` asynkronar skrár |
| `tls` | `hio_tls/ktls` | `hio::tls` TLS-straumar |
| `req` | `tcp`, `dns`, `tls`, `fs` | `hio::req` HTTP-vélti |
| `req-json` | `req` | JSON-beiðnukroppi |
| `signal` | `hio_signal` | `hio::signal` boðstraumar |
| `shm` | `chan` | `hio::shm` sameiginlegt minni |
| `watch` | Bakendi `watch` | `hio::watch` skráa- og tengihlustun |
| `proc` | Bakendi `proc` | `hio::proc` undirkerfi |
| `tty` | Bakendi `tty` | `hio::tty` stjórnborðsupplýsingar |
| `ext` | `fs`, `net` framleiðsla | Framleiðsla skráa- og netgagna vali |
| `pass` | `uds` | Unix-svæði lýskjalfærslur |
| `bare` | `hio_bare` | Baremetal bakendi |
| `full` | Allt | Fullkomin samsetning |

`target_os = "none"` leyfir aðeins `bare`, `net`, `fs` og `watch` lög: vettvangseigin `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` og `mock` eru ónotuð á baremetal, og virkjun gefur `compile_error!` með greinandi skýringu.
