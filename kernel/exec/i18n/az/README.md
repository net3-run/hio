# hio_exec

hio-nun tək çəkrəli planlayıcı nüvəsi. Bir əməliyyat sistemi xətti bir icra çəkrəsini münhasırən saxlayır; tapşırıqlar, hazırlıq növbəsi, zaman təkəri və bloklanma havuzu həmin xəttə məxsusdur. Planlayıcının isti yolunda qəfəs qoyulmur, atomik əmr də verilmir.

O yuxarı qata üç xidmət təqdim edir: vəzifə yaratmaq və oyatmaq, məhdudiyyət vaxtına görə vəzifəni oyatmaq, bloklanmış çağırışları nüvə xarici iş parçacığına ötmək. Tamamlanma hadisələri çağıran tərəfin sürücüsü tərəfindən göndərilir, ona görə də eyni kernel həm həqiqi platforma sürücüləri üzərində, həm də saf yaddaşda deterministik test arx planında işləyə bilər.

## Performans qiymətləndirməsi

${ ./bench.md }

## Əsas xüsusiyyətlər

- Yerdəllənmiş istinad sayğacı: 56 bayt vəzifə başlığı malik iş parçacığında adi sayğacdan istifadə edir; yalnız nüvələr arası klonlanmış oyatıcılar uzaq sayğacdan keçir, lokal oyatma, klonlama və azad etmə adi oxuma-yazmadır.
- Səhifəli tapşırıq yuvası: 128-dən 2048 bayta qədər beş dərəcəli ölçü sinfləri 16 bayt hizalama ilə 16 KiB səhifələrindən kəsilir, hər çəkrə üçün boş blokların keşi saxlanılır; törəmə və tamamlanma isti yolunda atomik əmr verilmir, ünvan tapşırığın ömür müddətində dəyişmir; səhifə blokları tamamilə qaytarıldıqda səhifə birbaşa global təyinatçıya verilir, ardıcıl bir 1 Hz tempi istifadə olunmayan ölçü sinfinin keş blokları da səhifəyə geri yazılır, beləliklə boş çəkrələr yaddaşı uzun müddət tutmur. Hizalama tələbi 16 baytdan böyük olan future müstəqil yığın təyinatına geriyə dönüş edir.
- Sıfır atomik kök oyanış: `block_on` kök future-unun oyanıdıcısı istinad sayacını və oyanış bayrağını malik xəttin adətə vahidinə qoyur; lokal oyanış, klonlama və azad etmə heç atomik əmr vermir. Yalnız başqa xəttə klonlanmış oyanıdıcı güclü istinada yüksəldilir və atomik sahə vasitəsilə dövrə siqnal göndərilir. Çəkrələr arası oyanış qəfəsiz qancıq yuvası vasitəsilə göndərilir, hər oyanış üçün qəfəs artıq qoyulmur; bağlanma siqnalı zamanı əvvəlcə getirməkdə olan çəkrələr arası siqnalın bitməsi gözlənilir, sonra hələ mövcud olan lokal istinadlar güclü istinad sayacına çevrilir, geciken oyanıdıcı onu sonuncu azad edən xətt tərəfindən yığılır.
- Tək keçid dövrü: icraçı hər növbədə cəmi bir dəfə kontekstə girir; oyanış biletləri, zaman irəliçatması və tapşırıq sürücüsü eyni giriş vəziyyətindən istifadə edir. Zamanlayıcısız növbə 64 növbə tempi ilə tənbəl nümunə alaraq saati geri qaytarır; boşda və ya tam lokal dövr artıq hər növbədə saatı çağırmır.
- Uzaq oyanışa uyğunlaşan fırlanma: yalnız həqiqətən çəkrələr arası axan biletlər və ya kök future-un uzaq oyanış müşahidə etdiyi hallarda dayanma büdcəsi `SHORT_SPIN_CNT`-ə sıfırlanır; hər fırlanma iş gözləməzsə yarısı qədər azalır. Tam tək çəkrə I/O dövrü buna görə kernel gözləməsindən əvvəl sıfır fırlanma edir; uzaq istehsalçı partlaması zamanı isə dərhal ardınca növbəti oyanışı tutur.
- Tapşırıq istinad saxlamır: çəkrə konteksti vasitəsilə törədilən tapşırıq yalnız kontekst nömrəsini, giriş qutusu göstəricisini və nəsil işarəsini qeydə alır; yaradılış və azad etmə hər birində bir istinad sayacı azalır. Çəkrələr arası bilet birbaşa həmin giriş qutusuna düşür, global qeydiyyat artıq skanlanmır. Giriş qutusu nəsil üzrə yenidən istifadə olunur, qadcılmış biletlər göndərənlərə qaytarılır, buna görə geciken oyanıdıcı yeni kontekstə yazılmır.
- Sıfır ayırmalı hazırlıq növbəsi: 2 KB sabit halqa birincili yaddaşda daimi saxlanılır; əlavə olaraq son oyatma yeri və vəzifə başlığı sahələrini təkrar istifadə edən invaziv taşma zənciri var, zirvə keçdikdən sonra növbə sabit işğala qayıtır.
- Sabit vaxtlı zamanlama: dörd səviyyəli, 64 yuvalı bit xəritəli zaman çarxı cəmi 4 KB yer tutur; növbəti bitiş vaxtı bit xəritəsinin fırladılması və axırdakı sıfırların sayılması ilə bir dəfə hesablanır, boş yuvaların hamısı keçilir; ayrıca yerində yenidən quraşdırıla və ləğv edilə bilən müstəqil `TimerSlot` da təqdim olunur. `with_tick_ns` zaman qədəmini 250 µs və ya 500 µs-ə dəyişə bilər; dörd səviyyəli 64 yuvalı quruluş və 4 KB tutum dəyişməz qalır, tam dövrün ifadə edə biləcəyi müddət isə qədəmə uyğun qısaldılır. Alt qədəm bitiş vaxtları dəqiq nanosekund sürətli yolundan keçir; müddəti bitməyibsə siyahı dəyişməz saxlanılır, səviyyələr arası keçid zamanı isə bitmiş bütün siyahı toplu şəkildə yenidən paylanır və eyni yuvadakı elementlərin FIFO sırası qorunur. Toplu ləğv yalnız cari ən kiçik element çıxarıldıqdan sonra bir dəfə yenidən hesablama aparır, hər birini ayrıca yenidən yoxlama ehtiyacını aradan qaldırır.
- Gecikdirilmiş divar saatı və oyandırmadan sonrakı qarmaqlar: `now_ns` / `now_ms` hər dövr ərzində icraçının keşlədiyi monoton saatı oxuyur; `wall_clock_us` / `wall_clock_ms` isə yüksək tezlikli `clock_gettime` sistem çağırışlarından qaçmaq üçün gecikdirilmiş kalibrləmədən istifadə edir; `register_wake_hook` əlaqələndirici havuzlarının və ya vəziyyət maşınlarının nəsillər üzrə nüvədən oyandırmadan qayıtdıqdan sonra aşağı xərcli geri çağırışlar qeydiyyatdan keçirməsinə imkan verir.
- Çəkili qruplaşdırılmış planlaşdırma: köməkçi planlaşdırma qrupları ən kiçik miqyaslandırılmış virtual icra vaxtına görə seçim edir; payların çevrilməsi əvvəlcədən hesablanmış sabit nöqtəli tərs qiymətlərdən istifadə etməklə həyata keçirilir və hesablama üçün yalnız bir vurma-toplama əməliyyatı ilə bir sağa sürüşdürmə kifayətdir, tam ədəd bölməsinə ehtiyac qalmır; hər sorğuda divar saatı fərqinə görə hesablama aparılır, tək hesablamanın yuxarı həddi isə əməkdaşlıq dilimlənməsidir; nüvə treddinin əməliyyat sistemi tərəfindən ələ keçirildiyi vaxt ələ keçirilmiş qrupa daxil edilmir; `poll` daxilindəki real bloklaşma da yalnız bir dilim kimi hesablanır, çünki belə halda nüvə tamamilə tək istifadə olunur və bloklaşmış tapşırıqlar bloklaşma havuzuna verilməlidir; köməkçi qruplardan heç vaxt istifadə etməyən nüvələr boşalma sıfırlamalarını tamamilə keçir.
- Boş yaddaşın geri qaytarılması: 1 Hz geri qaytarma qancığı dövr irəliçatması ilə gedir; yuva cədvəli, bufer havuzu və ya sürücü bu vasitə ilə boş fiziki yaddaşı qaytara bilər, ixtisaslaşmış zaman tapşırığı tələb olunmur. Qancıq nəsil işarəli sıx yuva cədvəlində saxlanılır; ləğv və canlılıq yoxlaması sabit müddətdə olur, tempi sürətli şəkli eyni buferdən istifadə edir, sabit iş rejimində artıq təyin olunmur. Tapşırıq yuvası cədvəlindəki boş ölçü sinfi də bu tempiyə asılıdır və yalnız həqiqətən keş blokları olduqda növbəti geri qaytarma vaxtı dayanma həddinə daxil edilir.
- Tənbəl başlanğıc bloklanma havuzu: cəmi ilk bloklanma tapşırığı iş xətini yaradır; boşda möhut keçdikdə xətt öz-özünə çıxır, bloklanma qabiliyyətindən istifadə etməyən çəkrə xətt qatı qalmır. Nəticə qəfəsiz tək qiymət kanalı vasitəsilə qaytarılır; gözləyən sorğu zamanı qəfəs qoyulmur, ləğv və havuzun bağlanması aydın xətaya çevrilir.
- Sıralı bağlanma: icracı əvvəlcə kök oyatmanı bağlayır, sonra aktiv vəzifələri ləğv edir, zaman təkərini təmizləyir, iş iş parçacıklarını birləşdirir, sonda isə sürücünü azad edir; gecikmiş oyatmalar yalnız bağlanmış siqnalı hədəfləyir.
- `no_std` + `alloc` ikili yolu: standart `std` xüsusiyyəti sistem saati, bloklanma xətt havuzu və standart kitabxana xəta çevrilməsini təmin edir; standart xüsusiyyət bağlandıqda planlayıcı nüvə, zaman təkəri və bilet giriş qutusu tam kompilyasiya olunur, lokal vəziyyət bir bənzər yuva interfeysi ilə daşınır; səkkiz platformada `register_bare_tls_hook` vasitəsilə "cari çəkrə nömrəsi + hər çəkrə üçün yuva göstəricisi" geri çağırışı qeydə ala bilər, qeydə alınmadıqda çəkrə 0-in daxili statik yuvasına geriyə dönüş edilir.

## Fayl düzülüşü

- `src/lib.rs`: paket səviyyəli ümumi baxış və açıq interfeyslərin ixracı.
- `src/task/`: tapşırıq başlıqları, ofsetli istinad sayı, vəziyyət maşınları və ilkin tapşırıq tutacaqları.
- `src/slab.rs`: nüvə başına ölçü sinfi üzrə tapşırıq yuvaları keşi, 16 KiB səhifə blokları və səhifə səviyyəli geri qaytarma.
- `src/tls.rs`: nüvəyəməxsus vəziyyətlər üçün vahid yuvalar, ev sahibi treddlərinə məxsus yuvalar və çılpaq maşın yuvaları üçün geri çağırışlar.
- `src/cold_mutex.rs`: soyuq yollar üçün qarşılıqlı istisna: ev sahibi `Mutex` və ya çılpaq maşın üçün bir baytlıq öz-özünə fırlanma kilidi.
- `src/portable.rs`: panikanın yığılması, istinad sayının daşması zamanı dayandırma və geri çəkilmə.
- `src/waker.rs`: iki yollu oyandırma cədvəli, ödünclənmiş oyandırıcılar və nüvələrarası biletlər üçün qəbuletmə qutuları.
- `src/queue/`: hazır dairəvi sıra, daşma siyahıları, əməkdaşlıq büdcəsi və nüvə kontekstləri.
- `src/timer/`: zaman çarxları, yuxu və zaman aşımı primitivləri, dövri zamanlama və geri qaytarma qarmaqları.
- `src/blocking.rs`: tələb üzrə yaradılan və boşaldıqda bağlanan bloklaşdırılmış tredd havuzu (yalnız `std`).
- `src/exec/`: icraçılar dövrü, sistem saatı və bağlanma ardıcıllığı.
- `src/join.rs`: tapşırıq birləşdirmə tutacaqları və nəticələrin genişləndirilməsi.
- `src/comb.rs`: sıfır ayırma ilə `join`, `try_join`, `select` və `Either`.
- `src/error.rs`: tapşırıq uğursuzluğunun səbəbləri.
- `examples/exec_loop.rs`: tam nümunə: törəmə tapşırıqlar, geri çəkilmə, zamanlama, bloklaşdırma və bağlanma zamanı təmizləmə.

## İstifadə və interfeys

```rust
//! Deterministik mock arxa tərəfdə bir `Executor`-u idarəetmə: tapşırıq törətmə,
//! koordinasiya ilə imtina, sleep, interval və timeout gözləmə, bloklanma qapanması yükləmə,
//! 1 Hz geri qaytarma qancığı asılma və icracının parçalanması zamanı
//! fon tapşırıq ləğv olunduğunun nümunəsi.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Alınan geri qaytarma tempi sayını say.
struct TickHook {
  /// Alınan tempi sayı.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Onu saxlayan future atıldıqda bir bayrağı qoy.
struct DropProbe {
  /// Əsas xətt ilə ortaq bayraq.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Nümayiş etdirilən yığılan qiymət.
struct Summary {
  /// Törənilmiş tapşırığın çıxışı, `JoinResultExt` ilə oxunur.
  joined: u32,
  /// Sərbəst girişdən törəndiyi tapşırığın çıxışı.
  nested: u32,
  /// Yüklənmiş bloklanma qapanmasının çıxışı.
  offloaded: u32,
  /// Kök future yuxu müddətində alınan geri qaytarma tempi sayı.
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
    // Törənilmiş tapşırıq qiymət çıxarmadan əvvəl üç dəfə imtina edir.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Sərbəst giriş bu xəttin girdiyi kontekstə işarə edir.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Bloklanma qapanması çəkrə xaricində icra olunur, nəticəni dövr vasitəsilə qaytarar.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Hər dövrdə bir tempi, eyni 4 KB zaman təkəri tərəfindən təmin olunur.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Daxili sleep son addım vaxtını keçdiyi üçün yarışıq əvvəlcə möhut olur.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Ləğv olunmuş tapşırıq qiymət deyil, ləğvi məlumat verir.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Simulyasiya saati bir aralığı keçdikdə 1 Hz qancığı tetiklənir.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Fon tapşırığı burada dayanır; icraçı atılsa onu ləğv edər.
    // Probe future tərəfindən tutulur, buna görə sorğulanmamış tapşırıq onu yenə də atar.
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

Tam nümayiş üçün `examples/exec_loop.rs` faylına baxın, deterministik test arx planında işlədir.

## Interfeys

### İcraçı

`Executor<D, C = SystemClock>` `std` altında `ExecutorWithClock<D, C>`-nin aliasıdır; bir çəkrə kontekstini bir sürücü ilə bağlayır. Səkkizdə sistem saati olmadığına görə `Executor<D, C>`-də saat növü açıq şəkildə verilməlidir. Tək ümumi strukturlu iki quruluşu eyni vaxtda daşıyır, dövr və bağlanma ardıcıllığı bir dəfə yazılır.

- `new`, `with_driver_clock`, `with_clock`: ayrı-ayrılıqla sistem saati, sürücünün öz saati və ya istənilən saatla qurma; `new` yalnız `std` altında əlçatandır.
- `driver`, `ctx`, `local_wake`, `enter`: sürücünü, nüvə kontekstini, dövrü oyatma sapını almaq və ya kontekstə daxil olmaq.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: tapşırıq törətmə, bloklanma qapanması təqdimi, havuz yaradılmadan əvvəl onun konfiqurasiyasını qurma; son ikisi yalnız `std` altında mövcuddur.
- `set_poll_budget`, `poll_budget`: sorğu büdcəsini qurma və ya oxuma; `PollBudget` koordinasiya tapşırığı büdcəsi və istifadəçi modunda məşğul sorğu büdcəsindən ibarətdir, `from_mode` `PollMode::BusyPoll`-u 50 µs-dən çox olmayan fırlanma pəncərəsinə çevrir, qalan gözləmə strategiyaları qırılma büdcəsini saxlayır.
- `register_reclaim`, `unregister_reclaim`: 1 Hz geri qaytarma qancığını əlavə və silmək.
- `block_on`: kök future-u idarəetmə. Hər növbədə əvvəlcə çəkrələr arası biletlər təmizlənir, zaman təkəri və geri qaytarma tempi irəliçatdırılır, bir koordinasiya büdcəsi icra olunur; tək çəkrə sürətli yolunda lokal növbədə, emal gözləyən biletlərdə və ya kök oyanışda hələ iş olduqda birbaşa növbəti növbəyə keçilir, yalnız üçü də boş olduqda gözləmə edilir. Zamanlamasız və sürücünün `has_dirty_reclaim()` yalandır halda `None` ötürülüb sonsuz bloklanma edilir, əks halda ən yaxın son addım vaxtı ilə məhdud gözləmə edilir. Lokal boş növbə yoxlaması yalnız uzunluq sayacını oxuyur, hazırlıq halqasını skanlamır. Zaman təkərində son addım yox, geri qaytarma qancığı yox və sürücü çirkli deyilsə növbə saatı oxumağı atlayır; oxunma son irəliçatma mövqeyində dayanır. Bundan sonra asılmış nisbi son addım vaxtları və dövr tempi əvvəlcə saatla həmin oxunmanı yeniləyir, sonra mütləq vaxta təhlil edir. Öz sürücüləndiyi future daxilində yenidən giriş birbaşa xəta verir.
- `Clock` və `LocalSpawn` tədbiq olunur; məhv etmə sabit ardıcıllıqla siqnalı bağlayır, vəzifələri ləğv edir, iş iş parçacıklarını birləşdirir və sürücünü azad edir.

`SystemClock` `Instant`-ı orijin kimi götürür; oxunma monoton nanosekunddur, sistem yuxu müddəti istisna olunur; yalnız `std` altında təklif olunur. Səkkizdə çağıran tərəf `with_clock` vasitəsilə öz `Clock`-unu ötürür.

### Nüvə konteksti və vəzifələr

`CoreContext` hazırlıq növbəsini, aktiv vəzifə cədvəlini, zaman təkərini, nüvələr arası bilet poçt qutusunu və bloklama hövüzünü saxlayır.

- `new`, `with_now_ns`: sıfırdan və ya verilmiş oxunmadan yaratmaq.
- `enter`: qoruyucu məhv olana qədər kontekstə daxil olmaq; `spawn` vəzifə törətmək.
- `drive_budget`, `drive_until_idle`, `drain_remote`: bir əməkdaşlıq büdcəsi icra etmək, boş qədər işlətmək və ya yalnız uzaq biletləri emal etmək.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: zaman xəttinin irəliçatdırılması və sorğusu; `next_deadline_ns` hər asılma, ləğv və irəliçatdırmada yenilənən keşi oxuyur; sorğunun özü zaman təkərindən istifadə etmir.
- `next_slab_reclaim_ns`: tapşırıq yuvasının boşda geri qaytarılmasının növbəti 1 Hz tempi; yalnız keş blokları olduqda qaytarılır.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` yalnız `std` altında mövcuddur.

Hazır gözləmə sırası `CoreContext::drive_budget` və `has_queued` tərəfindən idarə olunur; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` və `clear` kret daxilindəki yerləşdirmə təfərrüatlarıdır. `drive_budget` `DriveStat { polled, has_more }` qaytarır. `COOP_BUDGET` açıq əməkdaşlıq büdcəsidir; dairəvi tutum, LIFO ardıcıl çıxarma həddi və sabit formalı parametrlər kret daxilindəki yerləşdirmə sabitləridir və xaricdən adlandırılmır.

`spawn_local` və `try_spawn_local` cari girdiyi kontekstə tapşırıq törədirir; `yield_now` bir dəfə imtina edər və yenidən tərtib etməni FIFO tərəfə ötürür. `RawTask` tapşırıq səviyyəsində planlama, ləğv, oyanış və bağlantı təqdim edir; `TaskSched` tapşırığın daşıdığı planlayıcı müqaviləsidir, `TaskHdr` sabit 56 baytlıq tapşırıq başlığıdır, `current_owner_id` cari xəttin malik nömrəsini qaytarır.

`JoinHandle<T>` gözləyən birləşmə tapşırığı tamamlanma siqnalına görə son oyanış yuvasına deyil, FIFO tərəfə qoyulur: təzə tamamlanmış tapşırığın həmkarları adətən eyni növbədə bitəcək, birləşməni əvvəlcə icra etmək onu yenidən bloklamağa gətirib çıxarar. `JoinHandle<T>` `Future<Output = ExecResult<T>>` implementasiya edir; `std` altında bu alias `io::Result<T>`-dur, səkkizdə isə təyinatsız `hio_trait::IoResult<T>`-dur; `is_finished`, `cancel`, `detach` və `abort` təqdim olunur. `JoinResultExt` nəticə üzərində `exec_error`, `is_cancelled`, `is_panicked` və `unwrap_or_cancel` təqdim edir, beləliklə ləğv və panikanı fərqləndirməklə işlənir.

### Zamanlama

`TimerWheel` dörd səviyyəli bit xəritəli zaman çarxıdır; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` qoşma, ləğv etmə, irəlilətmə və sorğu funksiyalarını əhatə edir; `SLOT_CNT` və `WHEEL_SPAN` kret daxilindəki yerləşdirmə sabitləridir; `NS_PER_TICK` açıq standart zaman qədəmidir, `NS_PER_TICK_NZ` isə onun qədəm konstruktoru üçün istifadə olunan `NonZeroU64` formasıdır; `tick_ns` və `span_ns` iş zamanının qədəmini və ifadə edilə bilən ən uzun müddəti bildirir. `WHEEL_SPAN` həmişə zaman qədəmləri ilə sayılır (2²⁴ dövr), buna görə də `span_ns = WHEEL_SPAN × tick_ns`: standart 1 ms təxminən 4.7 saat, 250 µs təxminən 70 dəqiqə, 125 µs isə təxminən 35 dəqiqəyə uyğun gəlir.

`sleep` və `sleep_until` daxili `TimerNode` daşıyan `Sleep` qaytarır; yaddaş təyin olunmur. Düyün ilk sorquda yerindəcə başa düşülür, buna görə daxili future artıq hazırdırsa və heç sorğulanmamış `Timeout` yalnız son addım vaxtı təsvirini yazır, düyün qurmur; `node` ilk sorqusundan əvvəl `None` qaytarır. `timeout` və `timeout_at` `Timeout<F>` qaytarır; möhut `Elapsed` məlumat verir. `interval` `Interval` qaytarır; `tick` dövr üzrə irəliçatdıra və yığılan tempiləri atlayır. `Deadline` `Instant` (yalnız `std`) və ya nanosekund oxuması qəbul edir.

`register_reclaim`, `try_register_reclaim` və `unregister_reclaim` kontekstə daxil olan 1 Hz geri qaytarma qarmaqlarını idarə edir; dövr `RECLAIM_INTERVAL_NS`-dir. `TimerStat { fired, reclaimed }` bir irəlilətmə ərzində tetiklənən düyünlərin və icra olunan qarmaqların sayını bildirir. Qeydiyyat çağırış zamanı daxil olunan kontekstə və ya `Executor`/`CoreContext` adlandırılmış kontekstə yerləşdirilir; qaytarılan `ReclaimId` sahib konteksti və nəsillə birlikdə yuva açarını qeyd edir və `!Send` tipindədir: ləğv yalnız sahib konteksti yoxlayır və hazırda hansı kontekstə daxil olunduğundan asılı deyil; sahib məhv edildikdə `false` qaytarılır.

`WeakReclaim<T>`, `Rc<T>`-ni zəif referansa endirdikdən sonra qeydiyyatdan keçir; geri qaytarma addımı sahibin ömrünü uzatmır: hər addımda yalnız bir dəfə yüksəldməyə cəhd göstərilir, sahib azad edildikdə bu, boş əməliyyata çevrilir, `is_alive` və `has_reclaim` hər ikisi `false` qaytarır, boş döngü buna əsasən sərhədsiz dayanır. `new` sahibini qəfəsə alır, `is_alive` birbaşa canlılığa baxır.

### Bloklama hövüzü

Bloklanma havuzu tamamilə `std` xüsusiyyəti altındadır. `BlockingPool` ilk `spawn` zamanı cəmi ilk iş xətini yaradır; `idle_timeout`-dan çox boşda qalan xətt öz-özünə çıxır.

- `new(cfg)`, `with_wake(cfg, wake)`: konfiqurasiyaya əsasən hovuz yaradır, ikincisi dövrü oyaq mənbəyini əlavə edir.
- `spawn`: fənləri təqdim edib `BlockingHandle<R>` qaytarmaq.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: sayğı müşahidə etmək və ya hövüzü bağlamaq.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: standart üst hədd `DEFAULT_MAX_THREAD`, standart boşda `DEFAULT_IDLE_TIMEOUT`; `worker_init` hər iş xəttinin ilk tapşırıqdan əvvəl bir dəfə icra etdiyi qancıqdır; standart heç nə etmir, platforma onu enerji səmərəliliyi çəkrəsi əlaqəsi və ya fon QoS qurmaq üçün istifadə edə bilər.
- `BlockingHandle` `Future<Output = io::Result<R>>` tədbiq edir; `is_finished`, `cancel` və `abort` təqdim edir; sap atıldıqda vəzifə ləğv olunur.
- `spawn_blocking` və `try_spawn_blocking`: hazırda daxil olunan kontekstə fənləri təqdim etmək.

### Nüvələr arası oyatma və xətalar

`WakeDrainQueue` sahib thread tərəfindəki bilet poçt qutusudur, `set_remote_wake` dövrü oyaq mənbəyini quraşdırır; `WakeReturn` uzaq thread-ə təhvil verilən istehsalçı tutmağıdır.

Nüvələrarası biletlər heç bir qeydiyyat cədvəli və ya kilid vasitəsilə keçmədən birbaşa tapşırıq qeydlərindəki qəbuletmə qutusu göstəricisinə çatır; qəbuletmə qutuları nəsillər üzrə yenidən istifadə olunur, nəsli uyğun gəlməyən biletlər göndərən tərəfə olduğu kimi qaytarılır, buna görə gecikmiş oyandırıcılar yeni kontekstə yazılmır; kontekst məhv edildikdə qəbuletmə qutusu ləğv edilmək əvəzinə proses daxilindəki yenidən istifadə havuzuna qaytarılır.

`ExecError` tapşırıq ləğvi, tapşırıq paniki, icracı çatışmazlığı və icracı bağlanmasını ayırır; `std` altında `std::io::Error`-a, səkkizdə `hio_trait::IoError`-a çevrilir və konkret səbəb xam sistem kodu sahəsində kodlanır; `JoinResultExt` buna görə ləğv və panikanı hələ də fərqləndirə bilir. `TaskWakeRef` 8 baytlıq sıfır atomik məhdəni saxlayır, `TaskHdr` 56 baytı saxlayır; ikisi də kompilyasiya vaxtı `assert_size!` ilə sabitləşdirilib.

## Performans qiymətləndirməsi detalları

${ ./bench/detail.md }
