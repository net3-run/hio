# hio_exec

hio-ren nukleozko zuzketa-nukleoa. OS-hileta batek nuklea bakarrik hartzen du; zeregina, prest-ilara, denbora-errua eta blokeo-pilak hileta horiarenak dira; zuzketa bide-beroetan sukurik ez da erabiltzen eta ordena atomikorik ez da emititzen.

Gailur-geruzari hiru gauza ematen dizkio: zereginak sortu eta piztea, muga-denborarekin zereginak piztea, eta blokeo deiak nukleo kanpoko hodeiari ematea. Betete-ekitaldiak deilearen gidariak bidaltzen ditu; beraz, nukleo berbera plataformaren gidari errealetan zein memorian soilik oinarritutako test-kate deterministikoetan funtziona dezake.

## Prestazio-evaluazioa

${ ./bench.md }

## Ezaugarri nagusiak

- Kontagarri biesatua: 56 byteko zeregin-goiburua hodei jabeak kontagarri normala erabiltzen du; nukleo arteko kloka pizgarriak baino ez du kanpoko kontagarria erabiltzen; toki-pizteak, klokeak eta askatzeak irakurpen-idazketa normalak dira.
- Zeregina-txoko orrialdekatuak: 128 eta 2048 byte arteko bost tamaina-klase 16 byte-ean lerrokatuak, 16 KiB orrialdeetatik ebakita; nukleoko cacheak hutsblokeak gordetzen ditu, sortze eta osatze bide-beroetan ordena atomikorik ez da emititzen, eta helbidea zeregina bizirik dagoen bitartean ez da aldatzen; orrialde osoko bloke guztiak itzultzen direnean orrialdea zuzenean banatzaile globalari ematen zaio, eta 1 Hz erritmo batez jarraian erabiltzen ez den tamaina-klaseak cacheko blokeak orrialdera itzultzen ditu, hutsen nukleoak ez duela memoria luze gordetzen. 16 byte baino handiagoa lerrokatzea eskatzen duen future banatze independentera bueltatzen da.
- Esnatzera zero-atomikoa: `block_on` raiz-are futurearen esnatzaleak erreferentzia-zenbaketa eta esnatzera-leioa hileta-jabearen solasean gordetzen ditu; lokal-esnatzera, kloka eta askapena ez du ordena atomikorik emititzen; bestelako hiletara klokatutako esnatzaleak erreferentzia handia bilakatzen da eta eremu atomikoaren bidez zikloa jakinarazten du. Nukleoen arteko esnatzera sukurik gabeko hama baten bidez emititzen da; ez da sukurik erabiltzen esnatzera bakoitzeko; itxiera seinalean lehenbizi nukleoen arteko seinaleak bukatzea zain egoten da, eta gero gainerako erreferentzia lokalak erreferentzia handiko zenbatarako bihurtzen dira, berretxiko esnatzaleak azken askatzaileak gordetzen ditu.
- Sarrera bakarreko zikloa: exekutoreak ziklo bakoitzean testuinguru-sarrera bakarra egiten du; esnatzera-tikeak, denbora-aurrerabidea eta zeregina-gobernuak sarrera-egoera bera erabiltzen dute; tenperiadun gabe zikloa 64 ziklorako erritmoan denbora-orria atzeratuta lagintzen du, hutsen edo lokal zikloak ez du ziklo bakoitzean denbora-orria deitzeko.
- Urruti-esnatzera gidatutako biraketa egokigarria: tikeak zuzenean nukleoen artean bueltatzen direnean edo raiz-are futureak urruti-esnatzera detektatzen duenean besterik ez, geldo-presupuestoa `SHORT_SPIN_CNT`-ra berrezarri behar da; biraketa bakoitzak lana itxaron gabe gertatzen bada erdibete bihurtzen da. Nukleozko I/O ziklo puruak kernel itxaron aurretik zero-biraketa egiten du, eta urruti-ehurgailuen ustiapenean hurrengo esnatzera harrapatzen du.
- Zereginak ez du erreferentziarik gordetzen: nukleoko testuinguruz sortutako zereginak testuinguru-zenbakia, posta-ontzi-apuntaldea eta edizioa erregistratzen ditu; sortzean eta askean erreferentzia-zenbaketa bat gutxiago egiten da; nukleoen arteko tikeak zuzenean posta-ontzi horretara erortzen dira, erregistro globala eskaniatu gabe. Posta-ontzia edizioz erabilera berrizten da, adina pasatutako tikeak igileari bueltatzen zaizkio, berretxiko esnatzaleak ezin du testuinguru berrikoan idazti.
- Banatze gabeko prestutasun ilara: 2 KB finkoko erloka lehen mailako cachean iraungarria da; gainera, azken pizte-leankea bat eta zeregin-goiburuko eremuen berrerabileran oinarritutako gainditutako esteka erasokorra daude; gorakada egin ondoren ilara finko erabilerara itzultzen da.
- Denbora konstanteko temporizazioa: lau mailako 64 zaku-irudizko denbora-birak guztira 4 KB hartzen ditu; hurrengo azken data irudia biratzearen eta amaierako zeroak zenbatzearen bidez behin bakarrik kalkulatzen da, eta zaku huts guztiak saltatzen dira; gainera, bere lekuan berrarmatu eta deuseztatu daitekeen `TimerSlot` independentea eskaintzen da. `with_tick_ns`-ek eskala 250 µs-ra edo 500 µs-ra alda dezake; lau mailako 64 zaku-egitura eta 4 KB-ko erabilera aldatu gabe mantentzen dira, eta birak osoan adieraz daitekeen iraupena eskalaren arabera laburtzen da. Azpieskaleko azken datenek nanosegundoen bide azkar zehatza erabiltzen dute; iritsi aurretik, zerrenda lotua aldatu gabe uzten da, eta mailen arteko kateak aktibatzean, iritsitako zerrenda osoa multzoka berrantolatzen da, zaku bereko elementuak FIFO ordenan mantenduz. Deuseztapen multzoak balio minimoa kendu ondoren berrkalkulatu bat baino ez du egiten, banan-banan berriro eskaneatzea saihesteko.
- Harresi-orlo laztea eta esnatze-ondoko karraskailuak: `now_ns` / `now_ms`-ek biraka betetzen den exekutzaileak aldi bakoitzean biltegiratutako orlo monotonikoa irakurtzen dute; `wall_clock_us` / `wall_clock_ms`-ek kalibrazio laztea erabiltzen dute `clock_gettime` sistema-deialdi maizak saihesteko; `register_wake_hook`-ek konexio-pilei edo egoera-makinei aukera ematen die nukleoaren esnatzearen ondoko kargu arinen karraskailuak belaunaldika erregistratzeko.
- Balio-pesoko taldekako programazioa: laguntza-programazio-taldeek eskala txikieneko denbora birtualaren arabera aukeratzen dute; kuota-eraldaketarako aurrekalkulatutako finko-puntu-alderrak erabiltzen dira, eta ordainketa kalkulatzeko biderkadura-gehiketa bat eta eskuineko desplazamendu bat besterik ez dira behar, zenbaki osoen zatiketa egin gabe. Buelta bakoitzean harresi-orloaren aldea erabiliz ordaintzen da; ordainketa bakarraren goi-muga zatikuntza lankidetzazkoa da, eta nukleoaren hariak eragile sistemak irauten duen denbora ez da irauten taldean kontabilizatzen. `poll` barruko benetako blokeoak ere zatikuntza bakarra kontabilizatzen du, nukleo osoa esklusiboki duelako; blokeatutako zereginak blokeo-pilari esleitu behar zaizkio. Inoiz talde laguntzaikorik erabili ez duten nukleoei atsedeneko berrezarpena guztiz saltatzen zaie.
- Hutsen memoria berriztea: 1 Hz berrizte-hamakak zikloarekin aurreratzen da, txoko-taulak, bufferra-pilak edo gidatzaileak hutsen memoria fisikoa itzul dezakete zeregina denbora-orri berezirik gabe; hamakak edizioz dotoretako txoko-taulan gordetzen dira, deskregistroa eta biderketa konstante-denborakoak dira, erritmo-snapshotak buffer bera erabiltzen du, egonkortu den uneetan ez da banaketarik egiten; zeregina-txoko taulako huts tamaina-klaseak erritmo honekin ere lotuta daude, eta cache-blokerik bada besterik ez, hurrengo berritze-denbora geldo-muga gorenean sartzen da.
- Blokeo-pila atzeratutako abioa: lehen zeregina blokeanteak lan-hileta sortzen du, hutsen muga denboran zehar hilabeteak bere buruaz amaitzen da; blokeo-ahalmenik erabiltzen ez duen nukleoak ez du hilabete gerorik gordetzen; emaitza sukurik gabeko balio bakarreko kanalaren bidez bueltatzen da, itxarailuak ez du sukurik erabiltzen; utzketa eta pila itxera akats esplizitzen bihurtzen dira.
- Itxiera ordenukatua: exekuziorak lehen goi-pizlea itxiten du, gero zeregin aktiboak utzita, denbora-errotak garbituta, hodei laneak biltzen, eta azkenik gidaria askatzen; beraz heldutako pizteak itxita dauden seinaleak baino ez du hartzen.
- `no_std` + `alloc` bikoitzeko ibilbidea: lehenetsita `std` ezaugarriak sistema-denbora, blokeo hilabete-pila eta liburutegi estandarraren akats-bihurketa ematen ditu; lehenetsi ezaugarria itxita, zuzketa-nukleoa, denbora-errua eta tike-posta-ontziak osorik konpilatu egiten dira, egoera lokala unificado txoko-azar batek kargatzen du, zutoin plataforma eragileak `register_bare_tls_hook` erabiliz "nukleu gaurkoko zenbakia + nukleo koetako txoko-apuntaldea" deialdia erregistratzen du, erregistratzen ez bada 0 nukleuko statico txoko barnean bueltatzen da.

## Fitxategi-kokapena

- `src/lib.rs`: pakete-mailako ikuspegi orokorra eta interfaze publikoen esportazioa.
- `src/task/`: zereginen buruak, desplazamendudun erreferentzia-kontaketa, egoera-makinak eta zereginen jatorrizko atzaparrak.
- `src/slab.rs`: nukleo bakoitzeko tamaina-klaseetako zeregin-zakuen biltegiratze-kaxa, 16 KiB-ko orri-zatiak eta orri-mailako birziklatzea.
- `src/tls.rs`: nukleo-bakoitzeko egoera lokalerako zaku bateratua, ostalari-hariaren egoera lokala eta makina hutseko zakuetarako karraskailuak.
- `src/cold_mutex.rs`: bide hotzetako elkarrekiko bazterketa: ostalariaren `Mutex` bat edo makina hutseko byte bakarreko biraka-klusorea.
- `src/portable.rs`: panikaren konbergentzia, erreferentzia-kontaketaren gaindizainaren ondoko etenaldia eta baliabideak uzteko atzeraegitea.
- `src/waker.rs`: esnatze-taularen bi bideak, mailegian erabilitako esnatzaileak eta nukleoen arteko txartelen jasotzaileak.
- `src/queue/`: presteko biribila, gaindizaineko zerrenda lotua, lankidetzako aurrekontua eta nukleoaren testuingurua.
- `src/timer/`: denbora-birak, lo egiteko eta denbora-amaitzeko primitiboak, denbora periodikoa eta birziklatze-karraskailuak.
- `src/blocking.rs`: beharren arabera sortzen eta atseden hartzean irteten diren blokeo-hari-pila (`std`-ren pean soilik).
- `src/exec/`: exekutzailearen zikloa, sistema-orloa eta itxierako ordena.
- `src/join.rs`: zereginen lotura-atzaparrak eta emaitzen hedapena.
- `src/comb.rs`: banaketa bakoitzik gabeko `join`, `try_join`, `select` eta `Either`.
- `src/error.rs`: zereginen porrotaren arrazoiak.
- `examples/exec_loop.rs`: erakustaldi osoa: zeregin deribatuen sortzea, baliabideak uztea, temporizazioa, blokeoa eta itxierako garbiketa.

## Erabilera eta interfezeak

```rust
//! Mock atzealde deterministiko baten gainean `Executor` bat gidatzea: zeregina sortzea,
//! elkarlanean utzi, sleep, interval eta timeout itxaroten, blokeo
//! itxura kargatuta, 1 Hz berrizte-hama gehituta, eta exekutorea suntsitzean
//! atze-leroko zereginak utzitako erakusteko.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Jaso den berrizte-erritmonen kopurua zenbatzen du.
struct TickHook {
  /// Jasotako erritmo kopurua.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Bere futurea baztertu denean leioa ezartzen du。
struct DropProbe {
  /// Hileta nagusiarekin partekatutako leioa.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Demonstrazioaren bidez bildutako balioa.
struct Summary {
  /// Sortutako zereginaren irteera, `JoinResultExt` bidez irakurria.
  joined: u32,
  /// Sarrera libreak sortutako zereginaren irteera.
  nested: u32,
  /// Kargatutako blokeo itxuraren irteera.
  offloaded: u32,
  /// Raiz-are futurea lo dagoen bitartean jasotako berrizte-erritmonen kopurua.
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
    // Sortutako zereginak balioa eman aurretik hiru aldiz uzten du.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Sarrera librea hileta honen sarrera-testuingurura doaz.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Blokeo itxurak nukleoaz kanpo exekutatzen da, eta zikloak emaitza bueltatzen du.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Ziklo bakoitzean erritmo bat, 4 KB denbora-erru bereak emana.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Barne sleep-a muga-denboraz gainditzen du, beraz lasterketak lehenbizi muga gainditzen du.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Utzitako zereginak utzketa ematen du balio itzultzea baino.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Simulatu denbora-orriak tarte bat gainditzen duenean, 1 Hz hamak aktibatzen da.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Atze-leroko zereginak hemen gelditzen da; exekutorea baztertzen badu, utziko da.
    // Probak futurek harrapatzen ditu, beraz ez da polatzen zereginak hala ere baztertuko du.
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

Erakustaldia osoa `examples/exec_loop.rs`-ean aurkitzen da, test-kate deterministikoan funtzionatzen duena.

## Interfezeak

### Exekuziorak

`Executor<D, C = SystemClock>` `ExecutorWithClock<D, C>`-ren `std`-peko izendapena da, nukleu-testuinguru bat gidatzaile batekin lotzen duena; zutoin plataformaek ez dute sistema-denbora orri, beraz `Executor<D, C>`-k orri mota esplizizio emateko beharra du. Unibertsal egitura bakarra eraikpen biak kargatzen ditu, zikloa eta itxera ordena behin bakarrik idazita.

- `new`, `with_driver_clock`, `with_clock`: hurrenez hurren sistemaren denbora orri, gidatzailearen orri edo edozein orri eraikitzeko; `new` `std`-pekan bakarrik erabilgarria da.
- `driver`, `ctx`, `local_wake`, `enter`: gidaria, nukleo mendekotasuna, ziklo-pizte manipulua hartu, edo mendekotasunaren barruan sartu.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: zeregina sortzea, blokeo itxura bidaltzea, pila sortu aurretik bere konfigurazioa ezartzea; azken biak `std`-pekan bakarrik daude.
- `set_poll_budget`, `poll_budget`: polatze-presupuestoa ezartzea edo irakurtea; `PollBudget` elkarlanean zeregina-presupuestoa eta erabiltzaile-egoerako lan-polatze-presupuestoan banatuta dago, `from_mode`-k `PollMode::BusyPoll` 50 µs baino handiago ez den biraketa-leihoa bihurtzen du, gainontzeko itxaronerako estrategiek ekitaldi-presupuestoa mantentzen dute.
- `register_reclaim`, `unregister_reclaim`: 1 Hz berreskuratu-hazkiak gehitu eta kendu.
- `block_on`: raiz-are futurea gidatzen du. Ziklo bakoitzean lehenbizi nukleoen arteko tikeak garbitzen ditu, denbora-errua eta berrizte-erritmoa aurreratzen ditu, eta ziklo baten elkarlanean presupuestoa exekutatzen du; nukleozko bide azkarrak lokal ilaran, prozesatuko tikeetan edo raiz-esnatzeran lana bada zuzenean hurrengo ziklorako sartzen da, hiruak hutsak direnean besterik ez itxaroten du. Tenperiadun gabe eta gidatzaileak `has_dirty_reclaim()` gezka duenean `None` pasatzen da muga gabe blokeatzeko, ez bada hurbilenean muga-denborara mugatutako itxarona egiten da. Lokal ilara hutsa detektatzeko luzera zenbaketa soilik irakurten da, prest-zirrikulua ez da eskaniatzen. Denbora-erruak muga-denborarik ez du, berrizte-hamarik ez du eta gidatzailea zikin ez bada, zikloak denbora orria irakurtzea saltatzen du, irakurketa azken aurrerabidearen posizioan gelditzen da; gero gehitutako muga-denbora erlatiboak eta periodiko erritmoek lehenbizi orria erabiltzen dute irakurketa berrizteko, gero denbora absolututzat deskodetzen dituzte. Bere gidatzailearen future barruan berriro sartzeko akatsa zuzenean ematen da.
- `Clock` eta `LocalSpawn` inplementatzen ditu; deskonstruktorea ordena finkoan seinaleak itxi, zereginak utzi, hodei laneak bildu eta gidaria askatu.

`SystemClock`-k `Instant` jatorritzat hartzen du, irakurketak nanosegundo monotonoak dira, sistema-lo egonda denbora baztertuta, `std`-pekan bakarrik eskuragarri dago. Zutoin plataformaetan deialdilek `with_clock` bidez beren `Clock` pasatzen dute.

### Nukleo mendekotasuna eta zereginak

`CoreContext` prestutasun ilara, zeregin aktibo taula, denbora-errotua, nukleo arteko sartzailuko tikiak eta blokeo-poola gordetzen ditu.

- `new`, `with_now_ns`: zerotik edo irakurketa emandutik sortu.
- `enter`: mendekotasunaren barruan sartu zaindariak deskonstruitu arte; `spawn` zereginak eratorri.
- `drive_budget`, `drive_until_idle`, `drain_remote`: elkarlan aurrekontu bat exekutatu, atzealderoraino aurreratu, edo kanpoko tikiak baino ez prozesatu.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: denbora-lerroa aurreratzeko eta kontsultatzeko; `next_deadline_ns` gehitzean, deskonformean eta aurreratzean berriztutako cachea irakurten du, kontsultak bera ez du denbora-errua mailekatzen.
- `next_slab_reclaim_ns`: zeregina-txoko huts berriztearen hurrengo 1 Hz erritmoa, cache-blokerik badagunean bakarrik ematen da.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt` eta `has_blocking_pool` `std`-ren pean soilik daude.

Presteko ilara `CoreContext::drive_budget` eta `has_queued`-ek bultzatzen dute; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` eta `clear` crate barruko diseinu-xehetasunak dira. `drive_budget`-ek `DriveStat { polled, has_more }` itzultzen du. `COOP_BUDGET` lankidetzako aurrekontu publikoa da; biribilaren edukiera, LIFO bidez jarraian hartu daitekeen gehieneko kopurua eta forma finkoa crate barruko diseinu-konstanteak dira, eta kanpotik ez dira izendatzen.

`spawn_local` eta `try_spawn_local` gaur sartu den testuingurura zeregina sortzen dute, `yield_now`-k behin uzten du eta berriztatzea FIFO alderari ematen dio. `RawTask`-k zeregina-leroko zuzketa, utzketa, esnatzera eta konektorea eskaintzen ditu; `TaskSched` zeregina eramateko zuzkaria-akordioa da, `TaskHdr` 56 byte finkoko zeregina-goiburua da, `current_owner_id` gaur hiletaren jabe-zenbakia ematen du.

`JoinHandle<T>` itxaroteko lotura-zereginak osatze-ekitaldiak FIFO alderari ordenatzen ditu, azken esnatzera-txokoan ez: osatutako zereginaren mailakoak normalean ziklo berean amaitzen dira, lotura aldia lehenbizi exekutatzeak berriro blokeatuko luke. `JoinHandle<T>`-k `Future<Output = ExecResult<T>>` betetzen du, `std`-pekan izendapen hori `io::Result<T>` da, zutoin plataformaetan banaketa independentea den `hio_trait::IoResult<T>`; `is_finished`, `cancel`, `detach` eta `abort` eskaintzen ditu. `JoinResultExt`-k emaitzan `exec_error`, `is_cancelled`, `is_panicked` eta `unwrap_or_cancel` ematen ditu, utzketa eta panika bereiztuz.

### Denboreztatzea

`TimerWheel` lau mailako irudizko denbora-bira da; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` eta `next_deadline_ns` funtzioek muntaketa, deuseztapena, aurrerapena eta kontsulta biltzen dituzte. `SLOT_CNT` eta `WHEEL_SPAN` crate barruko diseinu-konstanteak dira; `NS_PER_TICK` eskala lehenetsi publikoa da, eta `NS_PER_TICK_NZ` eskala-hautatzaileek erabiltzeko `NonZeroU64` bertsioa. `tick_ns` eta `span_ns`-ek erabilera-unean denbora-eskala eta adieraz daitekeen gehieneko iraupena ematen dituzte. `WHEEL_SPAN` beti eskalekin zenbatzen da (2²⁴ txinparta), eta, beraz, `span_ns = WHEEL_SPAN × tick_ns`: lehenetsitako 1 ms-ek gutxi gorabehera 4,7 ordu irauten du; 250 µs-ek, 70 minutu inguru; eta 125 µs-ek, 35 minutu inguru.

`sleep` eta `sleep_until` barnean `TimerNode` duen `Sleep` ematen dute, ez dute memoriarik banatzen; nodoa lehen polatzean in-situ hasieratzen da, beraz barne futurea prest badago, inoiz ez da polatzen `Timeout`-k muga-denbora deskribapena soilik idazten du, nodoa ez du eraikitzen, `node`-k lehen polatze aurretik `None` ematen du. `timeout` eta `timeout_at` `Timeout<F>` ematen dute, muga gainditzeko `Elapsed` ematen du; `interval`-k `Interval` ematen du, `tick` zikloz aurreratzen du eta atzeratutako erritmoak saltatzen ditu. `Deadline`-k `Instant` (`std` bakarrik) edo nanosegundo irakurketa onartzen du.

`register_reclaim`, `try_register_reclaim` eta `unregister_reclaim` funtzioek testuingurura sartzen diren 1 Hz-ko birziklatze-karraskailuak kudeatzen dituzte; periodoa `RECLAIM_INTERVAL_NS` da. `TimerStat { fired, reclaimed }`-ek aurrerapen bakar batean aktibatutako nodoen eta exekutatutako karraskailuen kopurua ematen du. Erregistroa deialdia egiten denean sartutako testuinguruan edo `Executor`/`CoreContext`-ek izendatutako testuinguruan egiten da. Itzulitako `ReclaimId`-k testuinguru jabea eta belaunaldia duen zaku-klabea erregistratzen ditu, eta `!Send` da: deuseztapenak jabea bakarrik egiaztatzen du, gaur egun sartutako testuinguruaren araberarik gabe; jabea suntsitzen denean, `false` itzultzen da.

`WeakReclaim<T>` `Rc<T>` ahul-erreferentziara jaitsi eta erregistratzen du; berreskuratze erritmok ez du jabearen bizitza luzatzen: erritmo bakoitzean behin bakarrik saiatzen da igoera egiten, jabea askatuta badago huts-eragiketa bihurtzen da, `is_alive` eta `has_reclaim` biek `false` itzultzen dute, eta atsedin zikloak horrela mugagabe gelditzen da. `new` jabea biltzen du, eta `is_alive` bizitasuna zuzenean egiaztatzen du.

### Blokeo-poola

Blokeo-pila guztiz `std` ezaugarriaren pean dago. `BlockingPool`-k lehen `spawn`-ean lan-hileta lehenengoa sortzen du, `idle_timeout`-a gainditzen duen hileta bere buruaz amaitzen da.

- `new(cfg)` eta `with_wake(cfg, wake)`: konfigurazioaren arabera poloa sortzen dute; bigarrekiko ziklo-egortze iturri bat gehitzen du.
- `spawn`: itxiera bidali eta `BlockingHandle<R>` bueltatu.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: zenbakiak behatu edo poola itxi.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: lehenetsitako muga `DEFAULT_MAX_THREAD`, lehenetsitako hutsena `DEFAULT_IDLE_TIMEOUT`; `worker_init` lan-hileta bakoitza lehen zereginaren aurretik behin bakarrik exekutatzen den hama da, lehenetsita ezer egiten ez duena, plataforma erabil dezake energia-efizientzia nukleo lotura edo atze-leroko QoS ezartzeko.
- `BlockingHandle` `Future<Output = io::Result<R>>` inplementatzen du, `is_finished`, `cancel` eta `abort` ematen dituena; manipulua baztertzeak zeregin utzitzen du.
- `spawn_blocking` eta `try_spawn_blocking`: uneko mendekotasun barruko itxierak bidali.

### Nukleo arteko piztea eta akatsak

`WakeDrainQueue` jabearen hilen aldeko txartel-ontzia da; `set_remote_wake` ziklo-egortze iturria ezartzen du; `WakeReturn` urruneko hilari ematen zaion ekoizle-kudeatzailea da.

Nukleoen arteko txartelak zereginen erregistroetako jasotzaile-adresez zuzenean iristen dira, inolako erregistro-taulatik igaro gabe eta blokeorik gabe. Jasotzaileak belaunaldien arabera berrerabiltzen dira; belaunaldia bat ez datorren txartel bat bidaltzaileari jatorrizko moduan itzultzen zaio, eta, beraz, berandu iritsitako esnatzaileek ez dute testuinguru berrian idazten. Testuingurua suntsitzean, jasotzailea prozesu barruko berrerabilera-pilara itzultzen da, ezta deuseztatu ere.

`ExecError` zereginaren utzketa, zereginaren panika, exekutorea falta da eta exekutorea ixita bereizten ditu; `std`-pekan `std::io::Error` bihurtzen da, zutoin plataformaetan `hio_trait::IoError` bihurtzen da, eta zehazki adina sisteman kode-sistema eremuan kodetuta, `JoinResultExt`-k oraindik utzketa eta panika bereizten ditu. `TaskWakeRef`-k 8 byte zero-atomiko eskaintza mantentzen du, `TaskHdr`-k 56 byte mantentzen ditu, biak konpilazio-unean `assert_size!`-k finkatuta.

## Prestazio-evaluazio xehetasunak

${ ./bench/detail.md }
