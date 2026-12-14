# hio_exec

hion yksiydinen ajoitussydän. Yksi käyttöjärjestelmälanka omistaa yksinomaan yhden suoritusydyn; tehtävät, valmiusaikajono, aikakaikki ja estopooli kuuluvat kyseiselle langalle. Ajoituksen kuumat reitit ovat lukittomia eikä niissä suoriteta atomisia ohjeita.

Se tarjoaa ylemmille tasolle kolmea asiaa: tehtävien luominen ja herättäminen, tehtävien herättäminen viimeisessä määräajassa ja estovajojen luovuttaminen ytimen ulkopuolelle oleville lenkeille. Valmiilähetetyt saapuvat kutsujan ajurin kautta, joten sama ydin toimii sekä todellisten alustan ajurien että puhtaasti muistipohjaisten determinististen testataustimien kanssa.

## Suorituskykyarviointi

${ ./bench.md }

## Ydintoiminnallisuudet

- Poikkeuksellinen referenssilaskenta: 56 tavun tehtävän otsikkolehto käyttää omistavan langan tavallista laskuria, vain ydintenvälinen kloonaus herättelijän osalta käyttää etälaskurille; paikallinen herätys, kloonaus ja vapautus ovat tavallisia luku- ja kirjoitusoperaatioita.
- Sivutetut tehtäväaukot: viisi kokoaluhaa (128–2048 tavua) leikataan 16 tavun tasossa 16 KiB sivuista; jokaisella ydillä on välistä letku vapaista blokkeista. Tehtävien luomisen ja valmistumisen kuumat reitit eivät suoriteta atomisia ohjeita, ja osoite ei muutu tehtävän elinkaaren aikana. Kun koko sivun blokit palautetaan, sivu luovutetaan suoraan globaaliselle muistiallotoorille. Kokoalu, jota ei ole käytetty yhtä 1 Hz sykliä, tyhjennetään myös takaisin sivuun, jolloin tyhjät ytimet eivät pidä muistia pitkään. Future, jonka tasausvaatimus ylittää 16 tavua, palautetaan erilliseen kumulogittuun.
- Nollanomainen juuressä herättäminen: `block_on`-juuressä futuren waker sijoittaa viitereferenssin ja herätyssanan omistavan langan tavalliseen muistiyksikköön; paikallinen herättäminen, kloonaus ja vapautus eivät suoriteta atomisia ohjeita. Vain toiselle langalle kloonoitua wakeria päivitetään vahvaksi referenssiksi, joka ilmoittaa silmukalle atomisilla kentillä. Ydinten välillä herättäminen lähetetään lukitukseton koukkupaan kautta; jokaisesta herättämisestä ei enää oteta lukkoa. Sammutussignaalissa odotetaan ensin käynnissä olevat ydinten välillä signaalit poistumaan, sitten jäljelle jäävät paikalliset referenssit lasketaan vahviksi viitereferenssiksi, ja myöhästyneet wakerit viimeinen vapauttaneen langan toisenaan.
- Yksinkertainen sisäänkäyntisilmukka: suorittaja tekee jokaisella kierroksella vain yhden kontekstin sisäänkäynnin; herätysliput, ajan eteneminen ja tehtävien ohjaus jakavat samaa sisäänkäyntitilaa. Kierros ilman ajastimia ottaa palautuskellon näytteen 64 kierroksen syklin mukaan laiskkana näytteenotkona; tyhjät tai pelkästään paikalliset silmukkat eivät enää kutsu kellon lukemaa jokaisella kierroksella.
- Etäherättämisen ohjaama adaptiivinen pyöriminen: pysähdysbudjetti palautetaan `SHORT_SPIN_CNT`-arvoon vain kun liput ovat todella palanneet ytimien välillä tai juuressä futuren havaitsee etäherättämisen; jokainen pyörimiskierros, jossa työtä ei löydy, puolustetaan. Pelkkä yksiydin I/O-silmukka ei siten pyöri lainkaan ytimen odotuksen edellään, mutta pystyy tarttumaan seuraavaan herättämiseen heti etätuottajien puhkeamien jälkeen.
- Tehtävät eivät pidä referensejä: ytimen kontekstin kautta luotut tehtävät tallentavat vain kontekstin numeron, vastaanottolaatikon osoitteen ja sukupolven; luomissa ja vapauttamisessa säästetään yksi viitereferenssi kerrallaan. Ydinten välillä liput sijoitetaan suoraan kyseiseen vastaanottolaatikkoon, eikä globaalia rekisteröintiä enää etsitellä. Vastaanottolaatikoita jaetaan sukupolvien mukaan; vanhentuneet liput palautetaan lähettäjälle, jolloin myöhästyneet wakerit eivät kirjoita uuteen kontekstiin.
- Järjestämätön valmiusjono: 2 KiB kiinteä rengas pysyy ensisijaisessa välimuistissa, lisäksi on yksi äskettäin herätty lokasoittelu ja invasiivinen ylivuotolinkkilista, joka käyttää tehtävän otsikkolehden kenttiä; huippuvaiheen jälkeen jono palautuu kiinteään käyttöön.
- Vakioaikainen ajoitus: nelitasoinen 64-kohtainen bitkartta-aikapyörä vie yhteensä 4 kt, seuraava päättymisaika lasketaan yhdellä kertaa bitkartan pyörityksen ja häntäosan nollalukujen perusteella, ja kaikki tyhjät kohdat ohitetaan. Lisäksi tarjolla on erillinen `TimerSlot`, joka voidaan asentaa uudelleen paikallaan ja poistaa. `with_tick_ns` voi muuttaa asteikon 250 µs:aan tai 500 µs:aan; nelitasoinen 64-kohtainen rakenne ja 4 kt:n käyttö pysyvät ennallaan, mutta kokonaisen kierroksen edustettava aika lyhenee asteikon mukaisesti. Aliaikasteikon päättymisajat käyttävät tarkkaa nanosekuntipolkua: ennen erääntymistä linkkilista pidetään ennallaan, ja tasojen välisessä ketjutuksessa koko erääntyneiden lista jaetaan uudelleen erikseen, samalla kun saman kohdan sisäinen järjestys säilyy FIFO-mukaisena. Joukkopoistossa laskenta tehdään vain kerran sen jälkeen, kun nykyinen pienin arvo on poistettu, jotta yksittäistä läpikäyntiä ei tarvita.
- Laiska seinäkello ja herätyksen jälkeinen koukku: `now_ns` / `now_ms` lukevat kunkin suorittajakierroksen suorittajan välimuistiin tallentamaa monotonista kelloa, ja `wall_clock_us` / `wall_clock_ms` välttävät tiheitä `clock_gettime`-järjestelmäkutsuja laiskalla kalibroinnilla; `register_wake_hook` sallii yhteyskaappien tai tilakoneiden rekisteröidä ytimen herätyksestä paluun jälkeen suoritettavia matalan kuormituksen jälkitoimintoja sukupolven mukaan.
- Painotettu ryhmäajoitus: apuajoitusryhmä valitsee parhaan vaihtoehdon pienimmän skaalattuun virtuaaliseen käyttöaikaan perustuen. Osuuksien muuntamisessa käytetään ennalta laskettuja kiinteän pisteen käänteislukuja, joten maksu tehdään yhdellä kertolaskulla ja oikealle siirrolla ilman kokonaislukujaon tekemistä. Jokaisella kyselyllä maksu perustuu seinäkellon erotukseen, ja yksittäinen maksu rajoitetaan yhteistyösiivun enimmäismäärään; ytimen säiettä käyttöjärjestelmän varastamaa aikaa ei lasketa varastettuun ryhmään. Myös todellinen pysäytys `poll`-sisällä merkitään vain yhdeksi siivuksi, koska se on jo hallinnut koko ydintä, ja pysäytetyt tehtävät kuuluvat alun perin pysäytyskaappiin. Ydintä, joka ei koskaan käytä apuryhmiä, ohittaa tyhjennysnollauksen kokonaan.
- Vapaan muistin palautus: 1 Hz palautuskoukku etenee silmukan mukana; aukotaulukko, puskuja tai ajuri voivat palauttaa vapaata fyysistä muistia sen kautta ilman erikoistunutta ajoitustehtävää. Koukkuja tallennetaan sukupolvea merkittyyn tiheään aukotaulukkoon; perukumoaminen ja elinvoimaisuustarkistus ovat vakioaikaisia, ja syklisnapot palautetaan samaan puskuja, jolloin vakaassa toiminnassa ei enää allokoa. Tehtäväaukkojen tyhjät kokoalu sijoitetaan myös tähän sykkiin, ja seuraava palautusaika huomioidaan pysähdysrajaan vain jos välistä blokkeita on todellakin.
- Hidas käynnistyksen estopooli: ensimmäinen estotehtävä luo työlankat; tyhjyyden aikakatkaisun jälkeen langat poistuvat itse. Ytimet, jotka eivät käytä estokyvylle, eivät jätä jälkeensä langat. Tulokset palautetaan lukitukseton yksiarvon kanavan kautta; odottajat pyörivät lukituksetta, ja peruutus sekä poolin sulkeminen muunnetaan selviksi virheiksi.
- Järjestelmällinen sulkeminen: suoritin sulkee ensin juuren herätyslähteen, sitten peruuttaa aktiiviset tehtävät, tyhjentää aikapyörän, yhdistää työlenkit ja lopuksi vapauttaa ajurin; myöhässä tulleet herättelyt osuivat vain suljettuun signaaliin.
- `no_std` + `alloc` kaksijärjestelmä: oletus `std`-ominaisuus tarjoaa järjestelmäkellon, estotyölankojen poolin ja standardikirjaston virheen muunnoksen; kun oletusominaisuudet poistetaan, ajoitussydän, aikakaikki ja lipun vastaanottolaatikko käännetään täydellisesti, ja paikallinen tila kulkeutetaan yhdistetyn aukonrajapinnan kautta; paljaat alustat voivat rekisteröidä `register_bare_tls_hook`:in kautta \"nykyinen ydinnumero + ydin-aukon osoite\" -kutsun; rekisteröimättömänä palautetaan ytimen 0 sisäänrakennettu statinen aukko.

## Tiedostorakenne

- `src/lib.rs`: Pakettitasoinen yleiskatsaus ja julkisten rajapintojen vienti.
- `src/task/`: Tehtäväotsakkeet, vinoutuneet käyttöluvut, tilakoneet ja alkuperäiset tehtäväkahvat.
- `src/slab.rs`: Jokaisen ytimen kokoluokkakohtaiset tehtäväkohdan välimuistit, 16 kt:n sivukohtaiset lohkot ja sivutasoinen kierrätys.
- `src/tls.rs`: Ydinpohjaisen tilan yhtenäiset kohdat, isäntäsaiekohtaiset tiedot ja natively-toimivien kohtien jälkitoiminnot.
- `src/cold_mutex.rs`: Kylmän polun yhteiskäyttö: isäntäsaieen `Mutex` tai natively-toimiva yksitavuinen pyörityslukko.
- `src/portable.rs`: Paniikin rajoittaminen, käyttöluvun ylivuodon päättäminen ja resurssien luovuttaminen takaisin.
- `src/waker.rs`: Kaksipolkuinen herätystaulukko, lainatut herättimet ja ydinten välisten lippujen vastaanottolaatikot.
- `src/queue/`: Valmiskehä, ylivuotolistat, yhteistyöbudjetti ja ydin kontekstit.
- `src/timer/`: Aikapyörät, nukkumis- ja aikakatkaisuprimitiivit, periodiset ajastimet ja kierrätyskoukut.
- `src/blocking.rs`: Tarpeen mukaan luotu ja tyhjyydessä sulkeutuva pysäytys säiekaappi (vain `std`).
- `src/exec/`: Suorittajasykli, järjestelmäkello ja sulkemisjärjestys.
- `src/join.rs`: Tehtävien yhdistämiskahvat ja tulosten laajennukset.
- `src/comb.rs`: Nollakierrättöiset `join`, `try_join`, `select` ja `Either`.
- `src/error.rs`: Tehtävien epäonnistumisen syyt.
- `examples/exec_loop.rs`: Täydellinen esittely: johdannaistehtävät, resurssien luovuttaminen, ajoitus, pysäytys ja sulkemisen aikainen siivous.

## Käyttö ja rajapinnat

```rust
//! Ohjaa `Executor`-instanssin deterministisellä mock-taustapalvelulla: luo tehtäviä,
//! koordinoitu antovapautus, odottaa sleep, interval ja timeout, siirrä
//! estävän sulke, asenna 1 Hz palautuskoukku ja osoita että
//! taustatehtävät peruutetaan kun suorittaja hylätään.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Laskee saadut palautussyklien määrän.
struct TickHook {
  /// Saa saadut syklien määrä.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Asettaa lippu kun sen omistava future hylätään.
struct DropProbe {
  /// Lippu jaetaan päälangan kanssa.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Osoittaa kerätyt arvot.
struct Summary {
  /// Luotun tehtävän tuloste, luettavissa `JoinResultExt`:in kautta.
  joined: u32,
  /// Tehtävän tuloste luotun vapaan sisäänpääsyn kautta.
  nested: u32,
  /// Estävän sulke tuloste.
  offloaded: u32,
  /// Palautussyklien määrä, joita juuressä futuren unen aikana.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // Luotun tehtävä antaa kolme kertaa ennen arvon tuottamista.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Vapaa sisäänpääsypinta viittaa tämän langan kontekstiin.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Estävä sulke suorittuu ytimen ulkopuolella ja raportoi tuloksen silmukalle.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Yksi sykli jaksoa kohden, jonka tarjoaa sama 4 KB aikakaikki.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Sisäinen sleep yltää määräajasta, joten kilpa aikaa ensimmäisenä.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Peruutettu tehtävä raportoi peruutuksen, ei palautusarvoa.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Kun mock-kello ylittää yhden jakson, 1 Hz koukku laukaisee.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Taustatehtävä pysähtyy tänne; suorittajan hylkääminen peruuttaa sen.
    // Koeaine kaapataan futureen, joten tehtävä, jota ei ole kysytty, hylätään silti.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

Täydellinen demo on tiedostossa `examples/exec_loop.rs` ja se suoritetaan deterministisellä testataustimella.

## Rajapinnat

### Suoritin

`Executor<D, C = SystemClock>` on `ExecutorWithClock<D, C>`:n alias `std`-ympäristössä, joka sitoo yhden ydinkontekstin yhteen ajuriin; paljalla alustalla ei ole järjestelmäkelloa, joten `Executor<D, C>` vaatii eksplisiittisen kellon tyypin. Yksi geneerinen rakenne kantaa molemmat rakennelmat, ja silmukka sekä sulkujärjestys kirjoitetaan vain kerran.

- `new`, `with_driver_clock`, `with_clock`: rakennetaan järjestelmäkellolla, ajurin omalla kellolla tai mielivaltaisella kellolla; `new` on käytettävissä vain `std`:ssä.
- `driver`, `ctx`, `local_wake`, `enter`: hakee ajurin, ydinkontekstin, silmukan herätyskäsitelijän tai sisälly kontekstiin.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: luo tehtäviä, lähettää estävän sulke ja asettaa sen konfiguraation ennen poolin luomista; kaksi viimeistä ovat vain `std`:ssä.
- `set_poll_budget`, `poll_budget`: asennetaan tai luetaan kyselybudjetti; `PollBudget` jakautuu koordinoitujen tehtävien budjetin ja käyttötason kiireellisen kyselyn budjetin välille; `from_mode` karttaa `PollMode::BusyPoll`:in enintään 50 µs pyörimaluukkuun, ja muut odotusstrategiat säilyttävät keskeytysbudjetin.
- `register_reclaim`, `unregister_reclaim`: lisää tai poistaa 1 Hz:n talteenotokoukun.
- `block_on`: ohjaa juuressä futureta. Jokaisella kierroksella ensin tyhjennetään ydinten välillä liput, etenee aikakaikkia ja palautussyklijä, ja suoritetaan yksi koordinoitu budjettikierros; yksiydinen pikareitti siirtyy suoraan seuraavaan kierrokseen kun paikallinen jonokäytännön, käsittelemättömät liput tai juuressä herätys vielä sisältää työtä, ja vain jos kaikki kolme on tyhjää, odotetaan. Ilman ajastimia ja kun ajurin `has_dirty_reclaim()` on väärä, luetaan `None`-arvona rajattoman odotuksen, muuten odotetaan lähimpänä määräajaa rajattuna. Paikallisen tyhjää jonon tarkistus lukee vain pituuden laskurin eikä etsi valmiusaikajonoa. Kierros ilman aikakaikki määräajaa, ilman palautuskoukku ja kun ajuri ei ole likainen, ohittaa kellon lukemisen; lukema jäädytetään edellisen etenevän kohdan kohdalle; sen jälkeen asennetut suhteelliset määräajat ja jakson syklit päivitetään ensin kellon lukemalla ja vasta sitten tulkitaan absoluuttisiksi ajaksi. Itsensä ohjaavan futuren sisällä uudelleen sisäänkäynti palauttaa suoran virheen.
- Toteuttaa `Clock` ja `LocalSpawn`; purkaminen sulkee signaalit, peruuttaa tehtäviä, yhdistää työlenkit ja vapauttaa ajurin kiinteässä järjestyksessä.

`SystemClock` käyttää `Instant`ia alkupisteenä; lukema on monotonista nanosekuntia, josta on vähennetty järjestelmän valmiusajat, ja se on saatavilla vain `std`:ssä. Paljaalla alustalla kutsuja välittää oman `Clock`:insa `with_clock`:in kautta.

### Ydinkonteksti ja tehtävät

`CoreContext` sisältää valmiusjonot, aktiivisten tehtävien taulukon, aikapyörän, ydintenvälisten lippulaatikon ja estopoolin.

- `new`, `with_now_ns`: luo nollasta tai annetulla lukemalla.
- `enter`: sisälly kontekstiin vartin purkamiseen saakka; `spawn` johda tehtävä.
- `drive_budget`, `drive_until_idle`, `drain_remote`: suorita yksi yhteistyön budjetin kierros, aja kunnes tyhjä tai käsittele vain etälippuja.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: etenee ja kysyy aikajana; `next_deadline_ns` lukee välimuistista, joka päivitetään jokaisessa asennuksessa, perukumoamisessa ja eteneessä; itse kysely ei lainaa aikakaikkia.
- `next_slab_reclaim_ns`: tehtäväaukkojen tyhjien palautusten seuraava 1 Hz sykli, palautetaan vain jos välistä blokkeita on olemassa.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` ovat saatavilla vain `std`:n alla.

Valmisjonon ohjaavat `CoreContext::drive_budget` ja `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` ja `clear` ovat crate-sisäisiä rakenneasioita. `drive_budget` palauttaa arvon `DriveStat { polled, has_more }`. `COOP_BUDGET` on julkinen yhteistyöbudjetti; rengaskapasiteetti, LIFO-jonon peräkkäisen poiston yläraja ja kiinteät muodot ovat crate-sisäisiä rakennevakioita, joille ei anneta ulkoisia nimiä.

`spawn_local` ja `try_spawn_local` luovat tehtäviä nykyinen sisäänpääsyn kontekstiin; `yield_now` antaa kerran ja jättää uudelleenjärjestelyn FIFO-päähän. `RawTask` tarjoaa tehtävätasoiset ajoituksen, peruutuksen, herättämisen ja yhdistämisen; `TaskSched` on tehtävän kantaaman ajoitussopimus, `TaskHdr` on kiinteän 56 tavun tehtävän otsake, ja `current_owner_id` palauttaa nykyisen langan omistajaidun.

Odottava `JoinHandle<T>`-tehtävä asetetaan valmistumisen ilmoituksella FIFO-päähän sen sijaan, että se laitetaan lähimpään herätysaukoon: juuri valmistuneen tehtävän saman tasoiset tehtävät päättyvät yleensä samalle kierrokselle, ja yhdistäjän ajaminen ensin saisi sen vain estymään uudelleen. `JoinHandle<T>` toteuttaa `Future<Output = ExecResult<T>>`; `std`-ympäristössä tämä alias on `io::Result<T>`, ja paljaalla alustalla allokointiin sidoton `hio_trait::IoResult<T>`; tarjoaa `is_finished`, `cancel`, `detach` ja `abort`. `JoinResultExt` tarjoaa tulokselle `exec_error`, `is_cancelled`, `is_panicked` ja `unwrap_or_cancel`, jotta peruutusta ja paniikkia voi erottaa toisistaan.

### Ajoitus

`TimerWheel` on nelitasoinen bitkartta-aikapyörä. `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` ja `next_deadline_ns` kattavat kiinnityksen, kumoamisen, etenemisen ja kyselyn. `SLOT_CNT` ja `WHEEL_SPAN` ovat crate-sisäisiä rakennevakioita, `NS_PER_TICK` on julkinen oletusasteikko ja `NS_PER_TICK_NZ` on sen `NonZeroU64`-muoto, jota asteikon rakennin käyttää. `tick_ns` ja `span_ns` ilmoittavat ajossa olevan asteikon ja edustettavissa olevan pisimmän ajan. `WHEEL_SPAN` lasketaan aina asteikkoyksiköinä (2²⁴ tickiä), joten `span_ns = WHEEL_SPAN × tick_ns`: oletusarvolla 1 ms vastaa noin 4,7 tuntia, 250 µs noin 70 minuuttia ja 125 µs noin 35 minuuttia.

`sleep` ja `sleep_until` palauttavat uppoimman `TimerNode`:n sisältävän `Sleep`:n ilman muistiallokaatiota; solmu alustetaan paikalleen ensimmäisessä kyselyssä, joten sisäfuturen ollessa valmiina ja kyselyitä koskaan tapahtumattomana `Timeout` kirjoittaa vain määräajan kuvauksen, ei rakenna solmua, ja `node` palauttaa `None`:n ennen ensimmäistä kyselyä. `timeout` ja `timeout_at` palauttavat `Timeout<F>:n`, ja aikakatkaisu raportoi `Elapsed`:in; `interval` palauttaa `Interval`:n, ja `tick` etenee jaksoittain ohittaen kertyneet syklit. `Deadline` hyväksyy `Instant`:in (vain `std`) tai nanosekuntilukeman.

`register_reclaim`, `try_register_reclaim` ja `unregister_reclaim` hallitsevat kontekstiin rekisteröidyitä 1 Hz:n kierrätyskoukkuja, joiden jakso on `RECLAIM_INTERVAL_NS`. `TimerStat { fired, reclaimed }` ilmoittaa yhden etenemisen aikana käynnistettyjen solmujen ja suoritettujen koukkujen määrät. Rekisteröinti kohdistuu kutsuhetkellä käytössä olevaan kontekstiin tai `Executor`/`CoreContext`-nimettyyn kontekstiin. Palautettava `ReclaimId` tallentaa omistajakontekstin sekä sukupolven mukaisen kohdan avaimen, ja se on `!Send`: poistamisessa tarkistetaan vain omistaja, eikä sillä ole merkitystä, mikä konteksti on parhaillaan käytössä; kun omistaja tuhotaan, palautetaan `false`.

`WeakReclaim<T>` laskee `Rc<T>`:n heikoksi viitteeksi ja rekisteröi sen; palautustakka ei pidennä omistajan elinikää: jokaisella takalla päivitetään vain kerran, ja kun omistaja on vapautettu, toiminnosta tulee tyhjäoperaatio; `is_alive` ja `has_reclaim` palauttavat molemmat arvon `false`, ja tyhjäsilmukka pysähtyy tämän perusteella pysyvästi. `new` kietoo omistajan, ja `is_alive` tarkistaa suoraan omistajan elollisuuden.

### Estopooli

Estopooli on kokonaan `std`-ominaisuuden alla. `BlockingPool` luo ensimmäisen työlankan vasta ensimmäisessä `spawn`:issa; tyhjyydessä `idle_timeout`:n ylittäneet langat poistuvat itse.

- `new(cfg)` ja `with_wake(cfg, wake)`: luodaan pooli annetun konfiguraation mukaan; jälkimmäinen sisältää lisäksi silmukan herätyslähteen.
- `spawn`: lähetä vajotus ja palauta `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: tarkkaile laskureita tai sulje pooli.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: oletusyrä `DEFAULT_MAX_THREAD`, oletustyhjiys `DEFAULT_IDLE_TIMEOUT`; `worker_init` on koukku, joka jokainen työlanka suorittaa kerran ennen ensimmäistä tehtävääan, oletuksena ei mitään; alusta voi käyttää sitä asettaakseen tehokkuusydin sidonnan tai taustan QoS:n.
- `BlockingHandle` toteuttaa `Future<Output = io::Result<R>>` ja tarjoaa `is_finished`, `cancel` ja `abort`; käsitelijän hylkääminen peruuttaa tehtävän.
- `spawn_blocking` ja `try_spawn_blocking`: lähetä vajotus nykyisesti sisällytyyn kontekstiin.

### Ydintenvälinen herätys ja virheet

`WakeDrainQueue` on omistajalankan puolella sijaitseva lippulaatikko; `set_remote_wake` asettaa silmukan herätyslähteen; `WakeReturn` on kaukolankalle toimitettava tuottajan kahva.

Ydinten välisten lippujen osoitteet kirjoitetaan suoraan tehtävärekisteröinnin vastaanottolaatikon osoittimeen, ilman rekisteritaulukkoa tai lukkoa. Vastaanottolaatikot kierrätetään sukupolven mukaan, ja väärän sukupolven liput palautetaan lähetäjälle sellaisinaan, joten myöhässä saapuvat herättimet eivät kirjoita uuteen kontekstiin. Kun konteksti tuhotaan, vastaanottolaatikot palautetaan prosessin sisäiseen kierrätyskaappiin eikä niitä rekisteristä poisteta.

`ExecError` erottaa tehtävän peruutuksen, tehtävän paniikin, suorittajan puutteen ja suorittajan sulkemisen; `std`-ympäristössä muunnetaan `std::io::Error`:ksi, ja paljaalla alustalla `hio_trait::IoError`:ksi, ja syy koodataan alkuperäisen järjestelmäkoodin kenttään, jolloin `JoinResultExt` voi edelleen erottaa peruutuksen paniikista. `TaskWakeRef` pysyy 8 tavun nollanomainen kädensija, ja `TaskHdr` pysyy 56 tavuna; molemmat lukittu käännösvaiheessa `assert_size!`:llä.

## Suorituskykyarvioinnin erittely

${ ./bench/detail.md }
