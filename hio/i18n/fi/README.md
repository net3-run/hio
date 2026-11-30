# hio

Asynkronisen ajonaikan fasadi, jossa on yksi säie ydintä kohti. Sovellus riippuu vain tästä yhdestä cratesta; alustan backend valitaan staattisesti käännösajankohtana: Linuxissa io_uring tai epoll, macOS:ssä kqueue, Windowsissa IOCP ja bare metal -ympäristössä laudan tarjoama valmiusrink.

Kerrokset otetaan käyttöön tarpeen mukaan: verkko (TCP/UDP/UDS), tiedostot, DNS, TLS, HTTP-asiakas, signaalit, ajastimet, ydinten välinen aikataulutus ja kanavat. Ei globaalia varkaustyyliä työsarkojen jaosta, eikä ydinten välistä jaettua tilaa; jokaisella ytimellä on oma ajurinsa, puferipoolinsa ja tehtäväjononsa, ja ydinten välinen yhteistyö tapahtuu ainoastaan viestien ja herätysten kautta.

## Keskeiset ominaisuudet

- Yksittäinen riippuvuus: sovelluksessa kirjoitetaan vain `use hio::...`; backendit ja alueduhot asennetaan staattisesti ominaisuuksilla, ja alustavalinta ei määritellä kutsukohtaisesti.
- Ydintä kohti yksinomaan: yksi `Runtime` ohjaa yhtä ydintä, tehtävät eivät vaadi `Send`ia, eikä ajurit, puferipoolit tai jonot ylitä säikeiden rajoja.
- Staattiset alustan aliasit: `PlatPlatform`, `PlatDriver`, `PlatTopo` ja `PlatWake` sidotaan käännösajalla kohteena olevaan järjestelmään, ja liiketoimintakoodi erikoistetaan niiden perusteella.
- Laitteistoprofiilit: `RuntimeBuilder` johtaa renkan syvyyden, odotustavan ja estävän poolin ylärajat esiasetuksista ja laitteiston tunnistuksesta; `Runtime::profile` raportoi todelliset voimassa olevat arvot.
- Kaksimoodinen sisäänpääsy: `Runtime::block_on` ajetaan manuaalisesti; `#[hio::main]` ja `#[hio::test]` asettavat käännösajankohtana yksiydellisen tai symmetrisen moniydellisen sisäänpääsypisteen.
- Ortogonaaliset ominaisuudet: verkko, tiedostot, DNS, TLS, HTTP, signaalit, kanavat ja ydinten välinen mesh ovat kukin ovitettuina; käyttämättömät kerrokset eivät kuulu riippuvuuskaavioon.
- Bare metal -fasadi: `target_os = "none"` -kohdessa kompiloidaan `#![no_std]` + `alloc`-mallilla, aluetypit säilytetään, mutta isäntäalustaan erikoistunut `Runtime` jätetään pois.

## Käyttö ja rajapinnat

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // Rakenne yksiytiminen ajonaika, tapahtelakierto sidotaan nykyiseen säikeeseen.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // Tehtävät eivät vaadi Sendia; yksisäikeisiä tiloja kuten Rc ja RefCell voidaan kapsaltaa.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### Yksiytiminen ajonaika

`Runtime::new` rakentaa oletusasetuksilla; kun backend, profiili tai ydinsidonta on määrättävä, käytetään `RuntimeBuilder`ia.

- `RuntimeBuilder::new`: oletuksena `Backend::Auto`, `ProfilePreset::Balanced`, ei ydinsidontaa.
- `backend`: `Auto`, `IoUring`, `Epoll`, `Kqueue` ja `Iocp`; jos määritetään nykyisellä alustalla tukeamaton kierto, `build` palauttaa `Unsupported`.
- `preset` / `profile`: valitaan profiili tai asennetaan suoraan johtettu `HardwareProfile`.
- `pin_cpu` / `pin_li` / `numa_local`: sidotaan yksittäinen looginen ydin, ydinryhmä tai lähin NUMA-solmu.
- `tick_ns`, `sq_cap`, `cq_mult`, `fixed_fd_cap`, `submit_all`: aikarumpun askel ja renkan geometria.
- `build`: luo `Runtime`; ytimen hylkäämät pyynnöt tai rekisteröinnit palautetaan oletusarvoihin, ja `profile` raportoi uskollisesti.

`Runtime` tarjoaa:

- `block_on`: ajaa future:n nykyisellä säikeellä; suorituksen aikana asennetaan aktiivinen ajurikonteksti.
- `spawn` / `spawn_in`: lisää `!Send`-tehtävän tämän ytimen aikataulutusryhmään, palauttaa odotettavan `JoinHandle`:n.
- `spawn_blocking`: siirtää estävän sulkeuman tämän ytimen laiskasti käynnistyvilleen työ säikeiden poolille.
- `set_group_share` / `group_share`: säätää aikataulutusryhmän reilua osuutta.
- `driver`, `cap`, `profile`, `backend`, `pinned_cpu`, `local_wake`, `core_state`: lukee tämän ytimen ajurin, kyvyt, profiilin ja herätyskahvan.
- `current_driver` / `try_current_driver`: hankkii nykyisen ytimen ajurin ajonaikan sisäpuolelta.

### Moniydin ja makrosisäänot

`run_each` luo sidotun `Runtime`-instanssin jokaiselle ydintä, suorittaa saman sulkeuman symmetrisesti ja kerää tulokset ydinjärjestyksessä.

```rust
use hio_trait::Placement;

// 4 ydintä palauttavat kukin oman indekkinsä.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` ja `#[hio::test]` on uudelleensijoitettu [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) -nimisessä moduulissa `macro`-ominaisuuden alla. Oletuksena `mode = "master"`; kun `mode = "each"`, jokainen ydin ajaa oman kopionsa ja palauttaa ytimen 0 arvon.

```rust
use std::io;

// Käännösajalla koottu yksiytiminen sisäänpääsy.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### Laitteistoprofiilit

`ProfilePreset` sisältää `Balanced`, `Latency`, `Throughput` ja `LowMemory`. `Runtime::profile` palauttaa ajurin todella hyväksymät renkan syvyyden, `poll_mode`, `napi`, `page_byte` jne.; ytimen hylkäämät pyynnöt ilmestyvät palautusarvoina, eikä pyydettyä arvoa ilmoiteta tosiasiana.

### Moduulien uudelleeneksportointi

`hio::buf`, `hio::slab`, `hio::sync`, `hio::mesh`, `hio::chan`, `hio::signal`, `hio::net`, `hio::tcp`, `hio::udp`, `hio::uds`, `hio::fs`, `hio::dns`, `hio::tls`, `hio::req`, `hio::time`, `hio::topo`, `hio::watch`, `hio::shm`, `hio::proc` ja `hio::tty` paljastavat vastaavien crateiden tyypit ominaisuuksilla. `hio::time` tarjoaa `sleep`, `timeout` ja `interval`; `hio::topo` tarjoaa topologian havaitsemisen, käytettävissä olevien ydinten listan ja ydinsidonnat.

## Ominaisuuksien ovitus

| Ominaisuus | Mukana                        | Uudet kyvyt                                             |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| Oletus     | `macro`                         | `Runtime`, alustan aliasit ja makrosisäänot              |
| `macro`    | Ei                              | `#[hio::main]`, `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`, `MockRuntimeBuilder`, `run_each_mock` |
| `sync`     | Ei                              | `hio::sync` yksiydellinen synkronointiprimitiivi     |
| `mesh`     | Ei                              | `hio::mesh` ydinterien ajoitus                        |
| `chan`     | `hio_chan/rt`                   | `hio::chan` blokeeraavat ja asynkroniset kanavat     |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`, `ByteBufMut`                               |
| `net`      | backend `net`                   | `hio::net` socket-alusta                               |
| `tcp`      | `net`                           | `hio::tcp` TCP-virrat ja kuuntelut                   |
| `udp`      | `net`                           | `hio::udp` datagrammit ja eräkohtainen lähetys ja vastaanotto |
| `uds`      | `net`                           | `hio::uds` Unix-domain-socketit                       |
| `dns`      | `net`, `udp`, `sync`           | `hio::dns` tulkitsija                                 |
| `fs`       | backend `fs`                   | `hio::fs` asynkronit tiedostot                        |
| `tls`      | `hio_tls/ktls`                  | `hio::tls` TLS-virrat                                  |
| `req`      | `tcp`, `dns`, `tls`, `fs`      | `hio::req` HTTP-asiakasohjelma                         |
| `req-json` | `req`                           | JSON-pyyntöruumi                                        |
| `signal`   | `hio_signal`                    | `hio::signal` signaalivirrat                           |
| `shm`      | `chan`                          | `hio::shm` jakomuisti                                  |
| `watch`    | backend `watch`                 | `hio::watch` hakemiston ja liitännän seuranta          |
| `proc`     | backend `proc`                  | `hio::proc` aliprosessit                               |
| `tty`      | backend `tty`                   | `hio::tty` päätepääte-tiedot                           |
| `ext`      | `fs`, `net` laajennukset       | laajat tiedosto- ja socket-asetukset                      |
| `pass`     | `uds`                           | Unix-domain-käsittelyobjektien siirto                    |
| `bare`     | `hio_bare`                      | Paljas alusta (bare metal)                             |
| `full`     | kaikki                          | täydellinen kokoelma                                      |

`target_os = "none"` sallii vain `bare`, `net`, `fs` ja `watch` -palat: isäntäalustaan erikoistuneet `Runtime`, `chan`, `dns`, `mesh`, `signal`, `tls` ja `mock` eivät ole käytettävissä bare metal -ympäristössä, ja niiden käyttöönotto antaa selkeän `compile_error!`-viestin.
