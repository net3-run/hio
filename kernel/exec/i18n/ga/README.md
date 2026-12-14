# hio_exec

Carnál sceideal inearraigh amháin do hio. Inearraí amháin an Córais Oibriúchta a bhaineann úsáid as carn ghníomhaithe amháin; tá tascanna, ceantair ghlac, rothail ama agus poolaí blocáilte uile in éigean don inearraí sin; níl aon chlaoch ar an bcos teas sceideal, agus níl aon ordur atomach.

Cuireann sé trí rud ar fáil do na sraitheanna uile: cruthú agus dlúithe tascanna, dlúithe tascanna de réir na teidime deiridh, agus seachadadh gcur isteach bacaithe chuig snáitheanna lasmuigh den chroí. Déantar imeachtaí críochnaithe a thabhairt isteach ag an tiomáint iarrthóra, ionas gur féidir leis an gcroílár céanna a bheith ag rith ar thiomáintí ardáin fíor nó ar chúlraí tástála deimhnitheacha atá i memori amháin.

## Tomhas Feidhmíochta

${ ./bench.md }

## Príomhgnéithe

- Comhaireamh tagartha atá claonta: úsáideann ceann tasc 56 chlóimh comhaireamh cuinge de ghnáth ar an snáithe úinéireachta, agus ní hionann agus comhaireamh iargúlta ach do mhodhanna dlúithe a chlónaíonn idir croíláir; is léamh agus scríobh de ghnáth iad dlúithe, clónáil agus scaoileadh áitiúla.
- Sleafhanna tascanna peagáilte: cúig mhéarlíne ó 128 go 2048 bhipéad, tairseach ó phágáin 16 KiB ailínithe ar 16 bhipéad; cnuasach bloic saor ar gach carn; níl aon ordur atomach ar an bcos teas an díorthaithe agus an chríochnaithe; ní athraíonn seoladh le linn saolré an táisc; nuair a fhilleann gach bloc ar fhad páigín, filleann an páigín go díreach ar an eilítíomadóir ginearálta; méarlíne nach bhfuil i n-úsáid ar feadh beart 1 Hz a leanunna tairgeann a cnuasach bloic ar an bpágán, mar sin ní choinníonn carnaí saora cuimhne ar feadh ama fada. Athra le h-ailíniú thar 16 bhipéad: naas chun eilítíomáin áireach iompraíoch.
- Gacháil nialasatomach bun: cuireann gacaí an athra bun do `block_on` na huimhrithe tagartha agus na bitheanna gachála i gcealla plána an inearraigh atá i bhfeidhm; níl aon ordur atomach ag gacháil áitiúil, ag cóipeáil ná ag scaoite; is é an gacaí atá curtha ar inearraí eile amháin a fheascfaítear ina thagartha láidir agus a thugann fógra trí réimse adamach. Seoltar gacháil idircharnach trí shleabh gada gan chlaoca; níl aon chlaoch in aghaidh gach gachála an tuath; ar shínéid díghníomhaithe, fanann sé ar shínéid idircharnach a bhfuil i lár a fheachtaithe ar dtús, ansin athraítear na tagarthaí áitiúla atá fós ann ina huimhrithe tagartha láidre, agus tarchuireann an t-inearraí deireanach a scaoileann iad na gcacaí atá moill.
- Faisnéis chomhthéacs aonair: tagann an gnéitheach isteach sa chomhthéacs uair amháin in aghaidh an timphill; úsáideann bileoga gachála, aghaidheacht ama agus tarrthú tascanna an staid isteach chéanna; timpeall gan athróirí a shamplaigh go mall an chloic an athchúlaíochta ar bheart 64 thimpill, agus níl aon ghlaoch ar an gclóc in aghaidh an timphill ar fháinníocht nó ar fháinníocht iomlán áitiúil.
- Gáinne oibrithe ag gacháil i gcéin: díreach nuair a shiubhail bileog i ndáirí idircharnach, nó nuair a fheiceann an t-athra bun gacháil i gcéin, athshocraítear an buiséad fanachta go `SHORT_SPIN_CNT`; gach gáinne nach bhfaigheann oibre a fhágann leath. Mar sin tá fáinníocht I/O inearraigh amháin gan gáinne ar bith roimh fháinníocht an chairn, agus nuair a bhfíonn táirgeoir i gcéin scoipe, glacann sé an chéad gacháil ina dhiaidh díreach.
- Níl tagarthaí ag tascanna: tascanna a dhíorthaítear trí chomhthéacs carnaí a chuir i gcomhartha uimhir an chomhthéacs, comhartha an bhosca isteach agus gearnán; sábháiltear uimhreacht tagartha amháin ar chruthú agus ar scaoite; tagann bileoga idircharnach go díreach ar an mbosca isteach sin, gan an cláras ginearálta a scannáil an tuath. Úsáidtear boscaí isteach de réir gearnáin, filleann bileoga atá caite ar an seoltóir, mar sin ní scríobhann gcacaí atá moill isteach sa chomhthéacs nua.
- Ciorcal réidh le scéal nialasach: ciorcal seasta 2 KB atá i gcónaí i mbac-chóireála cinéil, áit ar leith le láriona dlúithe is déanaí agus srait inmheánach sár-réimse a athúsáideann réimsí an cheann tasc; tar éis don mhargadh a bhogadh cúl, filleann an ciorcal ar a úsáid seasta.
- Tionól ama le hamas: tá roth ama le léarscáil bhit 64 shliotán agus ceithre leibhéal ina 4 KB san iomlán. Ríomhtar an chéad sprioc-am eile uair amháin trí rothlú na léarscáile bhit agus comhaireamh na n-núl ag an deireadh, agus fágtar na slotaí folmha ar fad ar lár; soláthraítear freisin `TimerSlot` neamhspleách ar féidir a athshuiteáil agus a chur ar ceal in situ. Is féidir le `with_tick_ns` an scála ama a athrú go 250 µs nó 500 µs; fanann an leagan amach ceithre leibhéal, 64 shliotán agus an t-úsáid 4 KB mar an gcéanna, ach gearrann sé an fad is féidir a léiriú thar roth iomlán de réir an scála. Baineann sprioc-amanna fo-scaile le bealach tapa nanasoicindí beachta; sula sroichtear iad, fágtar an liosta cheangailte gan athrú. Nuair a théann siad thar theorainn idirleibhéil, athdháiltear an liosta iomlán d’earcaí atá le himeartha go buaile, agus coinnítear ord FIFO laistigh den tsliotán céanna. Nuair a dhéantar cealú buaile, déantar athríomh amháin tar éis an luach is lú reatha a bhaint, rud a sheachnaíonn ath-scanadh gach ceann ar leith.
- Uaireadóir balla leisciúil agus crocaí tar éis dúise: léitear `now_ns` / `now_ms` an t-uaireadóir monatónach atá stóráilte i gcache an fheidhmí gach timthrialla; úsáideann `wall_clock_us` / `wall_clock_ms` coigeartú leisciúil chun glaonna córais `clock_gettime` ard-aimhreit a sheachaint; ceadaíonn `register_wake_hook` do phoill nascphointí nó meaisíní stádais crocaí íseal-íospartach a chlárú de réir ghlúine don fhillte ó dhúiseadh an chroí.
- Scaoileadh grúpaí meáite: roghnaíonn an grúpa scaoilteachta cúnta de réir an ama fhoirmiúil feidhmithe is lú; athraítear an t-athrú cotaí go buncheantair shainaitheanta réamh-ríofa, agus is leor iolrú-suimiú amháin agus gluaiseacht dheas amháin chun cuntas a dhéanamh, gan roinnt slánuimhreacha a thuilleadh; déantar cuntas gach poll de réir dhifríocht an uaireadóir bhalla, agus cuirtear teorainn uachtair ar gach cuntas le sleamhnán comhoibríoch; ní chuirtear am a ghabhann próiseas snáithíne an chroí faoi chois ag an gcóras oibriúcháin leis an ngrúpa a gabhadh; fiú má bhíonn blocáil fhíor laistigh de pholl, ní chuirtear ach sleamhnán amháin leis, mar tá sé ag úsáid an chroí ar fad go heisiach, agus ba cheart an tasc blocáilte a thabhairt don pholl blocála; fágann croíanna nach n-úsáideann grúpaí cúnta riamh an t-athshocrú folmha ar lár go hiomlán.
- Athchúlaíocht cuimhne saora: tairgtir gada 1 Hz le fáinníocht, is féidir le táibléid sleabh, poolaí buafra nó treoluas a úsáid chun cuimhne fhisiciúil shaora a fhilleadh, gan tasc amach amhain; tá na tairgthe i dtáibléad sleabh dlúithe le gearnán, is tairiseach ama an díchóimeáil agus an seiceáil beoite, agus úsáideann snap shna gada an buafar céanna, gan aon ailíniú sa stát seasta; tá méarlíne saora na táiblíde sleabh tascanna cuarsa ar an ngada sin freisin, agus ní chuirtear an chéad am athchúlaíochta sa choinníoll fanachta ach nuair a bhíonn bloic chnuasachta fíor ann.
- Polla blocáilte aonbharraithe: cruthaítear inearraí oibre nuair a thagann an chéad tasc blocáilte; éiríonn an t-inearraí féin tar éis damáiste fáinníochta; níl aon inearraí fágtha ar charnaí nach bhfuil an cumas blocála á n-úsáid; filleann toradh trí sheoladh luach amháin gan chlaoca, agus níl aon chlaoch ag an seiceáil sa fháinníocht; is earráid shocair a thagann as cealú agus as díghníomhú an pholla.
- Dúnadh in eagar: dúnann an execútálaí dlúithe bonn ar dtús, ansin cuireann sé tascanna gníomhacha ar ceal, glanann sé an roth ama, aghaidh leis an snáithe oibriúcháin, agus scaoileann sé an tiomáint i ndeireadh na bhfear; ní bhaineann dlúithe déanach ach le comhartha atá dúnta cheana.
- Dá dhra `no_std` + `alloc`: tugann an gné réamhshocraithe `std` cloic chórais, polla inearraí blocáilte agus aistriú earráide leabharlann caighdeánach; nuair a dhíghníomhaítear na gnéithe réamhshocraithe, compaillítear carnál an scéil, an rothla ama agus an bosca isteach bileoga go hiomlán; iompraíonn comhéagair sleabh aonair an staid áitiúil, is féidir le huasghraith neamhnósúil `register_bare_tls_hook` a úsáid chun cálibhí "uimhir an charnaú faoi láthyr + comhartha sleabh gach carnaú" a chláradh, le tairiseach statach charnaú 0 mar thuaim deighilte nuair nach bhfuil cláraithe.

## Fáillíocht comhaid

- `src/lib.rs`: forbhreathnú ar leibhéal an phacáiste agus easpórtáil na dcomhéadan poiblí.
- `src/task/`: ceann an tasg, comhaireamh tagartha le cothromaíocht, meaisín stádais agus láimhseálaithe bun-thasg.
- `src/slab.rs`: cache slotaí tasc de réir ghrád méide in aghaidh an chroí, bloic 16 KiB ar leathanaigh agus athchúrsáil ar leibhéal an leathanaigh.
- `src/tls.rs`: slota aontaithe do staid áitiúil an chroí, staid áitiúil an tsnáithín óstach agus crocaí slota do mheaisín fholamh.
- `src/cold_mutex.rs`: comhthráthacht don chonair fhuar: `Mutex` óstach nó glas rothair aon-bheart do mheaisín fholamh.
- `src/portable.rs`: comhchuibheas panice, deireadh le sáruithe comhaireamh tagartha agus cúlscaoileadh trí thabhairt suas.
- `src/waker.rs`: tábla dúise dhá chonair, údar dúise ar iasacht agus bosca isteach ticéad idir chroíthe.
- `src/queue/`: fáinne réidh, liosta sáraithe, buiséad comhoibríoch agus comhthéacs an chroí.
- `src/timer/`: roth ama, bunphrimití codlata agus sáruithe ama, tionól tréimhsiúil agus crocaí athchúrsaíochta.
- `src/blocking.rs`: poll snáithíní blocála a cruthaítear de réir mar is gá agus a dhéanann éirí nuair a bhíonn sé folamh (nó `std` amháin).
- `src/exec/`: timthriall an fheidhmí, uaireadóir an chórais agus ord an dúnta.
- `src/join.rs`: láimhseálaithe nasc tasg agus leathnú toradh.
- `src/comb.rs`: `join`, `try_join`, `select` agus `Either` gan aon leithdháileadh.
- `src/error.rs`: cúiseanna teip tasg.
- `examples/exec_loop.rs`: léiriú iomlán: tasganna díorthaithe, tabhairt suas, tionól, blocáil agus glanadh ag an dúntas.

## Úsáid agus comhéadan

```rust
//! Draenáiltear `Executor` ar bhuaicín mock shocraithe: tascanna díorthaithe,
//! ligean comhpháirteach, fanacht ar sleep, interval agus timeout, tarrthú ciorcail blocáilte,
//! cuarsú tairg 1 Hz athchúlaíochta, agus taispeánat go gcealaítear tascanna cúla nuair a scriosar an t-earnáil,
//! tascanna cúla a chealaítear.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Áiríonn líon na n-adhmaid athchúlaíochta a fuair.
struct TickHook {
  /// Líon na n-adhmaid a fuair.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Snaidhmtear flág nuair a chaitear an t-athra atá aige.
struct DropProbe {
  /// Flág comhroinnte leis an inearraí príomha.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Luach bailithe don taispeáint.
struct Summary {
  /// Amhail ghearrán don tasc díorthaithe, arna léamh trí `JoinResultExt`.
  joined: u32,
  /// Amhail ghearrán don tasc a dhíorthaítear trí ionad saor.
  nested: u32,
  /// Amhail ghearrán don chiorcal blocáilte a tharraingíodh amach.
  offloaded: u32,
  /// Líon na n-adhmaid athchúlaíochta a fuair le linn codladh an athra bun.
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
    // Ligean triarú ag an tasc díorthaithe roimh an luach a thabhairt.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Léiríonn an t-ionad saor an comhthéacs a raibh an t-inearraí isteach ann.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Oibríonn an ciorcal blocáilte lasmuigh den charn, agus filleann an toradh trí fháinníocht.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Adhmaid amháin in aghaidh tráth, ón rothla ama 4 KB chéanna.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Tá an codladh inmheánach os cionn an cheadú amach, mar sin cealaíonn an rith ar dtús.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Is earráid chealaithe a shealbhóidh an tasc cealaith, seachas an luach a fhilleadh.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Nuair a thríonann an chloic mhock gach beart, taitníonn an tairg 1 Hz.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Fanann an tasc cúla anseo; cealaíonn scriosadh an t-earnáil é.
    // Cuimhnítear an phróin ag an t-athra, mar sin tarchuireonn tascanna gan pollú próin é fós.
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

Féach ar `examples/exec_loop.rs` le haghaidh taispeána iomlán, atá á rith ar chúlra tástála deimhnitheach.

## Comhéadan

### An Execútálaí

Is é `Executor<D, C = SystemClock>` ainm eile do `ExecutorWithClock<D, C>` faoi `std`, a cheanglaíonn comhthéacs carnaú le treoluas; níl aon chloic chórais ag uasghraith neamhnósúil, mar sin caithfear an t-earnáil cloic a thabhairt go soiléir ag `Executor<D, C>`. Comhcheanglaíonn aon tsonra ginearálta na dhá chumadh, agus scríobhtar an t-ordú fáinníochta agus díghníomhaithe uair amháin.

- `new`, `with_driver_clock`, `with_clock`: cumtha de réir cloic chórais, cloic an treolua feinsin, nó aon chloic; níl `new` ar fáil ach faoi `std`.
- `driver`, `ctx`, `local_wake`, `enter`: fáil ar an tiomáint, comhthéacs croí, lámhleabhar dlúithe ciorcal, nó dul isteach i gcomhthéacs.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: díorthaigh tasc, cuir ciorcal blocáilte isteach, socraigh a ghné le dul an pholla a chruthú; níl an dá cheann dheireanach ann ach faoi `std`.
- `set_poll_budget`, `poll_budget`: suiteáil nó léamh buiséad pollú; roinn `PollBudget` buiséad tascanna comhpháirteacha agus buiséad pollú busa ar leibhéal úsáideoir, mapálann `from_mode` `PollMode::BusyPoll` ina bhfuinne gáinní nach bhfuil os cionn 50 µs, agus fanann straitéise fanachta eile le buiséad heisteir.
- `register_reclaim`, `unregister_reclaim`: cloig athchúrsála 1 Hz a chur leis nó a bhaint de.
- `block_on`: draenáil an t-athra bun. In aghaidh an timphill, nualáithrigh bileoga idircharnaigh ar dtús, aghaigh an rothla ama agus an gada athchúlaíochta, rith buiséad comhpháirteach amháin; ar an gcóis mhóthreoch carnaí amháin, nuair a bhíonn oibre fós sa cheantar áitiúil, i mbileoga ar feitheamh, nó i ngacháil an bhun, téann sé isteach sa thimpill eile díreach, ní fanann sé ach nuair a bhíonn na trí cheann riartha. Gan taimhnéirí agus an t-ardán `has_dirty_reclaim()` bréagach: cuir `None` isteach chun fáinníocht i bhfolait, má mhéid, fanacht teoranta de réir an cheadú amach is gana. Seiceáil ceantair folaigh áitiúil ar uimhreacht faid amháin, gan an fánna ghlac a scannáil. Timpeall gan cheadú, gan tairg athchúlaíochta agus an t-ardán glan: scaipeann sé léamh na gcloice, fanann an léamh ag suíomh an aghaidh deireanaigh; ceadú amach coibhéiseach agus bearta tréimhsiúla a chuirtear an sin i gcéanna ar an gclóc chun an léamh sin a nuashná, ansin déantaar ina am absalóideach. Má theabhaíonn tú isteach sa t-athra atá á draeáil agat féin, gheobhaidh tú earráid díreach.
- Cuireann sé `Clock` agus `LocalSpawn` i bhfeidhm; dúnann sé na comharthaí, cuireann sé tascanna ar ceal, aghaidh leis an snáithe oibriúcháin agus scaoileann sé an tiomáint i gcomhthéacs dólaim díghéar.

Is é `Instant` bunphointe `SystemClock`, is tairsí aonair iad na léamha i ngéin-athaise, agus éirítear ó am caite an chórais; ní thugtar ach faoi `std`. Ar uasghraith neamhnósúil, cuireann an glaoiche a cheann féin `Clock` isteach trí `with_clock`.

### Comhthéacs Croí agus Tascanna

Coimeádann `CoreContext` ciorcal réidh, tábla tascanna gníomhacha, roth ama, bosca ionchuir ticéad idir chroíláir agus linéal bacaithe.

- `new`, `with_now_ns`: tógtar iad ó thosaigh zero nó ó léamh a sholáthraítear.
- `enter`: dul isteach i gcomhthéacs go dtí go mbíonn gléas diolamaithe; tascanna a chruthú le `spawn`.
- `drive_budget`, `drive_until_idle`, `drain_remote`: buiséad comhoibrithe a fhorghníomhú, rith go dtí folacht, nó próiseáil ticéad iargúlta amháin.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: aghaidheacht agus seiceáil líne ama; léann `next_deadline_ns` cnuasach a nuashnáithear ag gach cuarsú, nochtadh agus aghaidheacht, ní ionchaitheann an seiceáil féin ar an rothla ama.
- `next_slab_reclaim_ns`: an chéad bheart 1 Hz eile d'athchúlaíocht saor sleabhanna tascanna, a fhilltear ach nuair a bhíonn bloic chnuasachta ann.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` — níl siad ann ach faoi `std`.

Rialaítear an scuaine réidh le `CoreContext::drive_budget` agus `has_queued`; is sonraí leagan amach laistigh den crate iad `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` agus `clear`. Tugann `drive_budget` `DriveStat { polled, has_more }` ar ais. Is é `COOP_BUDGET` an buiséad comhoibríoch poiblí; is tairisigh leagan amach laistigh den crate iad an toilleadh fáinne, an teorainn ar leithligh LIFO agus an fhoirm sheasta, agus ní ainmnítear iad ón taobh amuigh.

Díorthaíonn `spawn_local` agus `try_spawn_local` tascanna sa chomhthéacs atá faoi láthyr; ligean `yield_now` uair amháin agus cur leathnaithe leis an bport FIFO. Cuireann `RawTask` sceideal, cealú, gacháil agus ceangal ar leibhéal an táisc; is é `TaskSched` an comhshaoradóra atá ag an tasc, is é `TaskHdr` ceann tasc 56 bhipéad ghearrtha, agus filltear uimhir an tsoibhne faoi láthyr ag `current_owner_id`.

Cuirtear tasc cumhaire a fhann ar `JoinHandle<T>` ar an bport FIFO ag fógra críochnaithe, seachas sleabh gacháin is déanaí: de ghnáth chríochnaíonn comhthasc an chéid a d'chríochnaigh díreach sa chéad thimpill, agus rith an chomhghairm ar dtús a choinníodh ina bhaile arís. Cuireann `JoinHandle<T>` `Future<Output = ExecResult<T>>` faoi bhreith; faoi `std` is é `io::Result<T>` an t-ainm eile, agus ar an ghuth is é `hio_trait::IoResult<T>` gan bhrath ar ailíniú; cuireann sé `is_finished`, `cancel`, `detach` agus `abort` ar fáil. Cuireann `JoinResultExt` `exec_error`, `is_cancelled`, `is_panicked` agus `unwrap_or_cancel` ar an toradh, chun cealú agus foighne a dhéanamh a aithint.

### Am

Is roth ama léarscáile bhit ceithre leibhéal é `TimerWheel`; clúdaíonn `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` agus `next_deadline_ns` an ceangal, an dícheangal, an dul chun cinn agus an tseiceáil; is tairisigh leagan amach laistigh den crate iad `SLOT_CNT` agus `WHEEL_SPAN`; is é `NS_PER_TICK` an scála réamhshocraithe poiblí, agus is é `NS_PER_TICK_NZ` a fhoirm `NonZeroU64` do thógálaithe scála; tuairiscíonn `tick_ns` agus `span_ns` an scála reatha agus an fad is faide is féidir a léiriú. Ríomhtar `WHEEL_SPAN` i gcónaí i scálaí (2²⁴ pic), mar sin `span_ns = WHEEL_SPAN × tick_ns`: faoin réamhshocrú, is ionann 1 ms agus thart ar 4.7 uaire an chloig, 250 µs agus thart ar 70 nóiméad, agus 125 µs agus thart ar 35 nóiméad.

Filltear `Sleep` le `TimerNode` inmharaithe ag `sleep` agus `sleep_until`, gan aon chomhaire; déanann an nód a chomhshó in aice a chéad phollú, mar sin ní scríobhann `Timeout` le hathra inmheánach atá réidh agus nach ndéanann polladh aon uair ach an cheadú amach a mhíniú, gan nód a thógáil, agus filltear `None` ag `node` roimh a chéad phollú. Filltear `Timeout<F>` ag `timeout` agus `timeout_at`, agus tá `Elapsed` mar fhógra damáiste; filltear `Interval` ag `interval`, agus aghaigh `tick` de réir tráth agus léimfead bearta cist. Glacann `Deadline` `Instant` (an `std` amháin) nó léamh nanais gheina.

Rialaíonn `register_reclaim`, `try_register_reclaim` agus `unregister_reclaim` na crocaí athchúrsaíochta 1 Hz a théann isteach sa chomhthéacs, le tréimhse `RECLAIM_INTERVAL_NS`; tuairiscíonn `TimerStat { fired, reclaimed }` líon na nód a spreagadh le linn dul chun cinn amháin agus líon na gcrocaí a riteadh. Tarlaíonn an clárú sa chomhthéacs isteach ag an nóiméad glaonna nó i gcomhthéacs ainmnithe ag `Executor`/`CoreContext`; taifeadaíonn an `ReclaimId` a thugtar ar ais an comhthéacs úinéara agus an eochair shliotáin le glúin, agus tá sé `!Send`: nuair a dhéantar é a dhíchlárú, seiceáiltear an t-úinéir amháin, gan aird ar an gcomhthéacs atá isteach faoi láthair; tar éis an t-úinéir a scriosadh, tugtar `false` ar ais.

Cláraíonn `WeakReclaim<T>` tar éis `Rc<T>` a lagú go réabairt lag; ní shíneann creith na hathchuing saol an chumtaigh: gach creith, ní dhéanann sé ach iarracht amháin é a uasghrádú, nuair a bhíonn an cumtaí scaoilte bíonn sé mar oibríocht nialasach, faigheann `is_alive` agus `has_reclaim` `false` araon, agus deirtear leis an imlíbhe folmha a stad gan teorainn de bharr seo. Cuimsíonn `new` an cumtaí, agus seiceáil `is_alive` beo go díreach.

### Linéal bacaithe

Tá an polla blocáilte iomlán faoin ghné `std`. Ní chruthaíonn `BlockingPool` an chéad inearraí oibre ach ag an gcéad `spawn`; éiríonn inearraí a bhí saor thar `idle_timeout` féin.

- Cruthaíonn `new(cfg)`, `with_wake(cfg, wake)` poil de réir na socrú, agus tá foinse tógáil imlíbhe ag an dara ceann.
- `spawn`: cumradh bacaithe a chomhlánú agus `BlockingHandle<R>` a thabhairt ar ais.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: línte a fhiosrú nó an linéal a dhúnadh.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: teorainn réamhshocraithe `DEFAULT_MAX_THREAD`, fáinníocht réamhshocraithe `DEFAULT_IDLE_TIMEOUT`; is é `worker_init` an tairg a ríonann gach inearraí oibre uair amháin roimh a chéad tasc, gan aon oibriú faoi réamhshocraíocht, is féidir le platfóir é a úsáid chun carnaí éifeachta fuinnimh a cheangal nó QoS cúla a shocrú.
- Cuireann `BlockingHandle` `Future<Output = io::Result<R>>` i bhfeidhm, ag soláthraí `is_finished`, `cancel` agus `abort`; má fhágtar an lámhleabhar, cuirtear an tasc ar ceal.
- `spawn_blocking` agus `try_spawn_blocking`: cumradh bacaithe a chomhlánú go dtí an comhthéacs atá istigh faoi láthair.

### Dlúithe idir chroíláir agus earráidí

Is bosca isteach tairseach é `WakeDrainQueue` ar thaobh an chumtaigh; cinníonn `set_remote_wake` foinse tógáil imlíbhe; is é `WakeReturn` lámhshlabhra an táirgtheora a chuirtear ar an snáithín i gcéin.

Tagann ticéid idir chroíthe go díreach chuig pointeoir bhosca isteach an taifid tasg, gan dul trí thaifeadán ná gan glas a chur air; athúsáidtear an bosca isteach de réir ghlúine, agus seoltar ticéid nach n-oir dóibh ar ais chuig an seoltóir mar atá, mar sin ní scríobhann údar dúise mall isteach sa chomhthéacs nua; nuair a scriostar an comhthéacs, filleann an bosca isteach ar pholl athchúrsaíochta an phróisis, seachas a bheith díchláraithe.

Aithníonn `ExecError` cealú tasc, foighne tasc, easpa t-earnálaí agus an t-earnáil árasach. Aistrítear go `std::io::Error` faoi `std` agus go `hio_trait::IoError` ar an ghuth, agus cuirtear an chúis ar leith isteach ar an réimse cód córais amh, mar sin is féidir le `JoinResultExt` fós cealú agus foighne a aithint. Coinníonn `TaskWakeRef` 8 bhipéad gan aon ordur atomach, agus `TaskHdr` 56 bhipéad; pinnítear an dá cheann le `assert_size!` ar an am chomhpiú.

## Mionsonraí Tomhais Feidhmíochta

${ ./bench/detail.md }
