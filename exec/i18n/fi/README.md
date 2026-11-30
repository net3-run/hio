[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hion yksiydinsäädellystöydin. Yksi käyttöjärjestelmän lanka käyttää suoritusydintä yksinomaan, ja tehtävät, valmiusjonot, aikapyörä sekä estopooli ovat kyseisen langan omistuksessa. Säädelyn kuumareitillä ei ole lukkoja eikä atomiohjelmakomentoja.

Se tarjoaa ylemmille tasolle kolmea asiaa: tehtävien luominen ja herättäminen, tehtävien herättäminen viimeisessä määräajassa ja estovajojen luovuttaminen ytimen ulkopuolelle oleville lenkeille. Valmiilähetetyt saapuvat kutsujan ajurin kautta, joten sama ydin toimii sekä todellisten alustan ajurien että puhtaasti muistipohjaisten determinististen testataustimien kanssa.

## Ydintoiminnallisuudet

- Poikkeuksellinen referenssilaskenta: 56 tavun tehtävän otsikkolehto käyttää omistavan langan tavallista laskuria, vain ydintenvälinen kloonaus herättelijän osalta käyttää etälaskurille; paikallinen herätys, kloonaus ja vapautus ovat tavallisia luku- ja kirjoitusoperaatioita.
- Tehtävät eivät pidä referenssejä: ydinkontekstin kautta johdetut tehtävät rekisteröivät vain omistavan langan ja kontekstin tunnuksen, mikä vähentää luomista ja vapauttamista kerran referenssilaskennasta; lippulaatikko hakee tunnuksen mukaan vasta lippujen paluussa.
- Järjestämätön valmiusjono: 2 KiB kiinteä rengas pysyy ensisijaisessa välimuistissa, lisäksi on yksi äskettäin herätty lokasoittelu ja invasiivinen ylivuotolinkkilista, joka käyttää tehtävän otsikkolehden kenttiä; huippuvaiheen jälkeen jono palautuu kiinteään käyttöön.
- Vakioaikain ajoitus: nelitason 64-lokaation bittikartta-aikapyörä vie yhteensä 4 KiB, seuraava viimeinen määräaika ratkaistaan bittikartan kiertämisellä ja peräpäät nollien laskennalla kerralla; tyhjät lokat ohitetaan kokonaan.
- Tyhjien muistikappaleiden talteenotto: 1 Hz:n talteenotokoukku etenee silmukan myötä, ja lokitaulukko, bufferipooli tai ajuri voivat näin palauttaa tyhjää fyysistä muistia ilman omistettua ajastettua tehtävää.
- Laiska estopoolin käynnistys: työlenkki luodaan vasta, kun ensimmäinen estovajo syntyy; inaktiivisuusaikakatkaisun jälkeen lanka lopettaa itsenäisesti, ja ytimet, jotka eivät käytä esto-ominaisuuksia, eivät jätä lankojen jälkiä.
- Järjestelmällinen sulkeminen: suoritin sulkee ensin juuren herätyslähteen, sitten peruuttaa aktiiviset tehtävät, tyhjentää aikapyörän, yhdistää työlenkit ja lopuksi vapauttaa ajurin; myöhässä tulleet herättelyt osuivat vain suljettuun signaaliin.

## Tiedostorakenne

| Tiedosto                | Sisältö                                                                                      |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Paketin tason yleiskatsaus ja julkisten rajapintojen vienti.                                 |
| `src/task.rs`           | Tehtävän otsikkolehto, poikkeuksellinen referenssilaskenta, tilakone ja tehtävän raakakahva. |
| `src/waker.rs`          | Kaksireititteinen herätystaulukko, lainattu herätettäjä ja ydintenvälinen lippulaatikko.     |
| `src/queue.rs`          | Valmiusrengas, ylivuotolinkkilista, yhteistyön budjetti ja ydinkonteksti.                    |
| `src/timer.rs`          | Aikapyörä, unen ja aikakatkaisun perusoperaatiot, jaksottainen ajoitus ja talteenotokoukku.  |
| `src/blocking.rs`       | Tarvittaessa luotava, inaktiivisuudessa lopettava estopooli.                                 |
| `src/exec.rs`           | Suorittimen silmukka, järjestelmäkkello ja sulkemisen järjestys.                             |
| `src/join.rs`           | Tehtävän yhdistämiskäsitelija ja tuloksen laajennus.                                         |
| `src/error.rs`          | Tehtävän epäonnistumisen syyt.                                                               |
| `examples/exec_loop.rs` | Täydellinen demo: tehtävien johtaminen, vuorotus, ajoitus, esto ja sulkemisen siivous.       |

## Käyttö ja rajapinnat

```rust
//! Drives one `Executor` on the deterministic mock backend: spawns tasks,
//! yields cooperatively, waits on a sleep, an interval and a timeout, offloads
//! a blocking closure, arms the 1 Hz reclaim hook and shows that a background
//! task is cancelled when the executor drops.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Counts the reclaim ticks it receives.
struct TickHook {
  /// Number of offered ticks.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Sets a flag when the future holding it is dropped.
struct DropProbe {
  /// Flag shared with the main thread.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Values collected by the demonstration.
struct Summary {
  /// Output of a spawned task, read through `JoinResultExt`.
  joined: u32,
  /// Output of a task spawned through the free entry point.
  nested: u32,
  /// Output of the offloaded blocking closure.
  offloaded: u32,
  /// Reclaim ticks received while the root future slept.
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
    // A spawned task yields three times before it produces a value.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // The free entry point targets the context entered on this thread.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // A blocking closure runs off core and reports back through the loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // One tick per period, served by the same 4 KB wheel.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // The inner sleep outlives the deadline, so the race expires first.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // A cancelled task reports the cancellation instead of a value.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // The 1 Hz hook fires once the simulated clock passes one interval.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // A background task stays parked here; dropping the executor cancels it.
    // The probe is captured by the future, so an unpolled task still drops it.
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

`Executor<D, C = SystemClock>` sitoo yhteen ydinkontekstin ja ajurin.

- `new`, `with_driver_clock`, `with_clock`: luo järjestelmäkkellon, ajurin oman kellon tai mielivaltaisen kellon kanssa.
- `driver`, `ctx`, `local_wake`, `enter`: hakee ajurin, ydinkontekstin, silmukan herätyskäsitelijän tai sisälly kontekstiin.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: johda tehtävä, lähetä estovajo ja aseta poolin konfiguraatio luomisen ennen.
- `register_reclaim`, `unregister_reclaim`: lisää tai poistaa 1 Hz:n talteenotokoukun.
- `block_on`: Ajaa juurifuturea. Jokaisella kierroksella ensin tyhjennetään ydinten väliset liput, edistetään aikapyörää ja palautustahdin sykkeitä ja suoritetaan yksi kooperatiivinen työbudjettikausi; yhden ytimen nopealla polulla siirrytään suoraan seuraavaan kierrokseen, jos paikallinen jono, odottavat liput tai juuriherätys sisältävät edelleen työtä, ja odotetaan vasta silloin, kun kaikki kolme ovat tyhjiä. Jos aikastimia ei ole ja ajon `has_dirty_reclaim()` on epätosi, siirretään `None`-arvo loputtoman blokkauksen saavuttamiseksi, muuten odotetaan rajattuna lähimmän eräpäivän mukaan. Paikallisen tyhjän jonon tarkistus lukee vain pituuden laskurin eikä skannaus valmiusringaa. Jos funktiota kutsutaan uudelleen itsensä ajan futuren sisällä, virhe heitetään välittömästi.
- Toteuttaa `Clock` ja `LocalSpawn`; purkaminen sulkee signaalit, peruuttaa tehtäviä, yhdistää työlenkit ja vapauttaa ajurin kiinteässä järjestyksessä.

`SystemClock` käyttää `Instant`ia alupisteekseen; lukemat ovat monotonit nanosekunnit, jotka eivät sisällä järjestelmyjen lepotilan aikaa.

### Ydinkonteksti ja tehtävät

`CoreContext` sisältää valmiusjonot, aktiivisten tehtävien taulukon, aikapyörän, ydintenvälisten lippulaatikon ja estopoolin.

- `new`, `with_now_ns`: luo nollasta tai annetulla lukemalla.
- `enter`: sisälly kontekstiin vartin purkamiseen saakka; `spawn` johda tehtävä.
- `drive_budget`, `drive_until_idle`, `drain_remote`: suorita yksi yhteistyön budjetin kierros, aja kunnes tyhjä tai käsittele vain etälippuja.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: ajan viivan eteneminen ja kysely.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` on järjestämätön valmiusjono, joka tarjoaa `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` ja pituuskyselyn; `drive_budget` palauttaa `DriveStat { polled, has_more }`. Kiinteä muoto määritellään vakioiden `L1_RING_CAP`, `LIFO_STREAK_MAX` ja `COOP_BUDGET` avulla.

`spawn_local` ja `try_spawn_local` johtavat tehtävän nykyisesti sisällytyyn kontekstiin; `yield_now` luovuttaa vuoron ja jättää uudelleenjärjestelyn FIFO-päähän. `RawTask` ja `LocalWakeHandle` tarjoavat tehtäväosoitteen säädelyn, peruutuksen, herätyksen ja yhdistämisen; `TaskSched` on tehtävän mukana kulkeva säädelyn sopimus, `TaskHdr` on kiinteän 56 tavun tehtävän otsikkolehto ja `current_owner_id` palauttaa nykyisen langan omistajan tunnuksen.

`JoinHandle<T>` toteuttaa `Future<Output = io::Result<T>>` ja tarjoaa `is_finished`, `cancel`, `detach` ja `abort`. `JoinResultExt` tarjoaa tulokselle `exec_error`, `is_cancelled`, `is_panicked` ja `unwrap_or_cancel`, jotta peruutus ja paniikki voidaan erottaa toisistaan.

### Ajoitus

`TimerWheel` on nelitason bittikartta-aikapyörä; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` kattavat asennuksen, peruutuksen, eteneämisen ja kyselyn; `TOTAL_SLOT`, `WHEEL_SPAN` ja `NS_PER_TICK` määrittävät sen kiinteän asteistuksen.

`sleep` ja `sleep_until` palauttavat upotetun `TimerNode`n `Sleep`in ilman muistin jakamista; `timeout` ja `timeout_at` palauttavat `Timeout<F>`in, jossa aikakatkaisu raportoi `Elapsed`; `interval` palauttaa `Interval`in, jonka `tick` etenee jaksoittain ja ohittaa kertyneet tahtit. `Deadline` hyväksyy `Instant`in tai nanosekuntilukeman.

`register_reclaim`, `try_register_reclaim` ja `unregister_reclaim` hallitsevat kontekstiin sisältyviä 1 Hz:n talteenotokoukuja, jakso on `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` raportoi yhdessä eteneemisessä laukaisten solmujen lukumäärän ja suoritettujen koukkujen lukumäärän.

### Estopooli

`BlockingPool` luo ensimmäisen työlangan vasta ensimmäisessä `spawn`-kutsussa; inaktiivisuusajan `idle_timeout` ylittävät lenkit lopettaa itsenäisesti.

- `new`, `with_wake`: luo ilman tai silmukan herätyslähteen kanssa.
- `spawn`: lähetä vajotus ja palauta `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: tarkkaile laskureita tai sulje pooli.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: oletusraja `DEFAULT_MAX_THREAD`, oletus inaktiivisuus `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` toteuttaa `Future<Output = io::Result<R>>` ja tarjoaa `is_finished`, `cancel` ja `abort`; käsitelijän hylkääminen peruuttaa tehtävän.
- `spawn_blocking` ja `try_spawn_blocking`: lähetä vajotus nykyisesti sisällytyyn kontekstiin.

### Ydintenvälinen herätys ja virheet

`WakeDrainQueue` on omistavan langan lippulaatikko; `set_remote_wake` asettaa silmukan herätyslähteen; `WakeReturn` on etälankaan luovutettu tuottajan käsitelija; `WakerRef` on lainattu herätettäjä, joka ei kasvata laskureita.

Jokaisen ydinkontekstin lippulaatikko on rekisteröity sivullisessa rekisterissä omistavan langan ja kontekstin tunnuksen mukaan; tehtävän paluava lippu hakee tuottajan käsitelijän tunnuksen mukaan vasta paluussa. Lippulaatikko poistetaan rekisteristä vasta sulkemisen yhteydessä; myöhässä tulleet liput lähettäjä vapauttaa paikallaan.

`ExecError` erottaa tehtävän peruutuksen, tehtävän paniikin, puuttuvan suorittimen ja suljetun suorittimen, ja se voidaan muuntaa `std::io::Error`iksi.
