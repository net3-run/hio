[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

hio – useita alustoja tukeva kirjasto prosessisignaalien seurantaan, kuumaan uudelleenlataukseen ja eleganttiin sammutukseen.

Kerrostason alapuolella eri käyttöjärjestelmät tarjoavat yhdenmukaisen signaalisopimuksen `hio_trait::SignalDriver`-rajapinnan kautta. Tämän pohjalle rakentuvassa `hio_signal`-kirjastossa alustojen väliset erot peitetään, ja tarjotaan jatkuvat monisignaalivirrat, kertakäyttöinen asynkroninen odotus, yhdenmukainen palvelun hallintavirta `Control`, säieiden väliset lukitusvapaat uudelleenlataus- ja sammutusliput sekä synkronisesti varustellut takaisinkytkentäkuuntelut.

Uudelleenlataus ja sammutus ovat sopimuskerroksella kaksi toisiaan poissulkevaa signaalijoukkoa: Unix:ssä `SIGHUP` uudelleenlataukseen ja Windowsissa konsolin sulkentapahtuma sammutukseen. Vartijaprosessit eivät siten tulkki konsolin sulkemista kuuman uudelleenlatauksen merkiksi eikä linjan irtaumista sammutuskomennoksi.

`watch_with`-, `ShutdownFlag::watch`- tai `ReloadFlag::watch`-kutsu rekisteröi käyttöjärjestelmän signaalinkäsittelijän synkronisesti ennen paluuta. Jos signaali saapuu välittömästi paluun jälkeen, backend laittaa sen kuuntelimen jonoon, eikä se kadota asynkronisen tehtävän ennen ensimmäistä ajosuoritusta.

## Suunnittelun avainkohdat

- Ei alustakohtaista ehdollista käännöstä: pakkaus ei sisällä `#[cfg]`-merkintöjä, ja koko koodi on kirjoitettu yksimukaisesti `SignalDriver`- ja `SignalSet`-rajapintoja varten.
- Jatkuvan odottamisen aikana signaaleja ei häviä: `Signal` sitoo tilatut signaalit jatkeesti koko elinkaarensa ajan, ja kahden `recv`-kutsun väliin osuva tapahtuma palauttaa heti seuraavalla odotuskierroksella.
- Yhdenmukainen hallintavirta: `Control` vastaanottaa uudelleenlataus- ja sammutus­signaalit yhdellä `recv`-kutsulla ja tulkitsee ne `ControlEvent`-tapahtumiksi signaaliluokan mukaan; jos sama signaali osuu molempiin joukkoihin, se käsitellään uudelleenlatauksena.
- Säieiden välinen lukitusvapaan pollauksen toteutus: `ShutdownFlag` käyttää yhtä tavua sisältävää atomistilamerkintää sammutustilan ja tarkkaan `SignalKind`-arvon tallentamiseen, ja `ReloadFlag` käyttää monotonisesti kasvavaa sukupolvea, jolloin useat säikeet voivat ylläpitää omia osoittimiaan uudelleenlataustarkistusta varten.
- Synkroninen varustelu estää kilpailutilanteita: backendin kuuntelimen avaus tapahtuu ennen tehtävän luomista; jos nykyinen säie ei aja `hio_exec`-suorittajaa, kuuntelimeen liittyvä käsittely vapautetaan välittömästi ja palautetaan `SignalError::NoRuntime`.

## Tiedostojen rakenne

| Tiedosto            | Sisältö                                                                             |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Pakkauksen yleistiedot ja julkisten symbolien vienti.                                |
| `src/error.rs`      | `SignalError`-virheiden määrittely ja `io::Error`-muunto.                           |
| `src/signal.rs`     | Jatkuvien signaalivirtojen `Signal`, kertakäyttöinen asynkroninen odotus ja yhdenmukainen hallintavirta `Control`. |
| `src/flag.rs`       | Sammutusliput `ShutdownFlag`, uudelleenlatauksen sukupolvet `ReloadFlag`, tehtävään sidotut vartioliitokset `SignalWatch` ja takaisinkytkentäkuuntelut. |
| `examples/watch.rs` | Esimerkki yhdenmukaisesta hallintavirrasta, uudelleenlatauksen sukupolvipollauksesta ja sammutuslipuista deterministisellä simulaatiobackendillä. |

## Käyttö ja rajapinnat

```rust
//! Ajetaan yhdenmukainen palvelun hallintavirta deterministisellä simulaatiobackendillä:
//! yksittäinen [`Control`]-käsittely ohjeistaa uudelleenlataus- ja sammutustapahtumat,

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// [`ReloadFlag`]-sukupolvi seuraa säieiden välillä uudelleenlatauksia, ja
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // [`ShutdownFlag`]-lipuilla kirjataan sammutus­signaali.
  /// Pollaussäikeen uudelleenlataussignaalin odotuksen aikakatkaisu.
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // Molemmat liput ovat jaettuja atomistilamerkintöjä; työsäikeet voivat pollata
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // uudelleenlatauksen sukupolvea omilla osoittimillaan, suorittaja pitää kuuntelimen
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // käynnissä; lue aloittava säikeellä ensin alkusukupolvi, jotta myöhässä käynnistytyn
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

// signaalilajit: uudelleenlatauksessa jatketaan, sammutuksessa lopetetaan.

## // Signaalirekisteröinti suoritetaan synkronisesti ennen ensimmäistä awaitia,

### // ja heti paluun jälkeen saapuvat signaalit asetetaan backendin jonoon.

`Signal<D>` tarjoaa metodit `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` ja `close`.

- // jotta jokainen toimitus havaitaan erikseen.
- `open_supported` otetaan pyydetyn joukon ja backendin tukemien signaalien leikkaus; tyhjällä leikkauksella palautuu `SignalError::Unsupported`. `shutdown` vastaa `SignalSet::TERM`iä, `shutdown_all` vastaa `SignalSet::SHUTDOWN`ia ja `reload` vastaa `SignalSet::RELOAD`ia.

### Esimerkki ajetaan deterministisellä simulaatiobackendillä, ja tuloste muistuttaa muotoa `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled`-arvo on pollaussäikkeen havaittu sukupolve; mitä pidempään odotetaan, sitä todennäköisemmin toinen uudelleenlataus näkyy, joten arvo voi olla `Some(1)` tai `Some(2)`.

# Rajapinnat

### Jatkuvat signaalivirrat

`Signal<D>` tarjoaa metodit `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` ja `close`.

- `open` validoi tiukasti, että joukko ei ole tyhjä ja kaikki signaalit ovat tyydyttäneet nykyisen backendin, muuten palautuu joko `SignalError::EmptySet` tai `SignalError::Unsupported`.
- `open_supported` otetaan pyydetyn joukon ja backendin tukemien signaalien leikkaus; tyhjällä leikkauksella palautuu `SignalError::Unsupported`. `shutdown` vastaa `SignalSet::TERM`iä, `shutdown_all` vastaa `SignalSet::SHUTDOWN`ia ja `reload` vastaa `SignalSet::RELOAD`iä.
- # Kertakäyttöinen asynkroninen odotus
- `ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` ja `reload` varustavat kuuntelimen yhden `await`-istunnon aikana ja vapauttavat sen palautuessa tai peruuttaessa. `wait_any` validoi syöttöjoukon tiukasti, kun taas muut helppokäyttöfunktiot suodattavat automaattisesti nykyisen alustan tukemaksi osajoukoksi.
- # Yhdenmukainen palvelun hallintavirta
- `close` vapauttaa kuuntelimen.

### `open` käyttää oletuskombinaatiota: `SignalSet::SHUTDOWN` sammutukseen ja `SignalSet::RELOAD` uudelleenlataukseen.

`with_set` hyväksyy kahden mukautetun joukon; tyhjällä unionilla palautuu `SignalError::EmptySet` ja backendin tuki­kieltäytyminen palauttaa `SignalError::Unsupported`.

`set` palauttaa todellisesti varustellun signaalijoukon.

`recv` odottaa seuraavaa tapahtumaa ja palauttaa `ControlEvent::Reload` tai `ControlEvent::Shutdown(SignalKind)`. Jos joukot leikkaavat toisiaan, kyseinen signaali käsitellään `Reload`ina, joten mukautettujen joukkojen tulisi olla toistensa kanssa erillisiä; muuten sammutus­signaalit demota­taan uudelleenlataukseksi.

### Samassa kuuntelimeessa tulisi olla kerrallaan vain yksi käynnissä oleva `recv`; suorittajasopimus rekisteröi kuuntelimeen vain yhden herättimen.

`SignalError` erottaa neljä tilaa: `Io` siirrä alustajärjestelmän virheet läpinäkyvästi, `EmptySet` merkitsee tyhjää signaalijoukkoa, `Unsupported` merkitsee backendin tukematonta pyydettyä signaalia ja `NoRuntime` merkitsee, että nykyinen säie ei ole `hio_exec`-suorittajakontekstissa. Lisäksi on määritelty `From<SignalError> for io::Error`.
