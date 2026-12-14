# hio_exec

hio'nun çekirdek başına tek çekirdek zamanlama çekirdeği. Bir işletim sistemi iş parçacığı tek bir yürütme çekirdeğini münhasıran kullanır; görevler, hazırlık kuyrukları, zaman tekerleği ve engelleme havuzu bu iş parçacığına aittir, zamanlama sıcak yolu kilitleme kullanmaz ve atomik komut yayınlamaz.

Üst katmana üç şey sağlar: görev oluşturma ve uyandırma, son kullanım tarihine göre görev uyandırma ve bloklayan çağrıları çekirdek dışı thread'lere devretme. Tamamlanma olayları çağıran tarafın sürücüsü tarafından iletilir; bu sayede aynı çekirdek hem gerçek platform sürücülerinde hem de saf bellek tabanlı deterministik test arka uçlarında çalışabilir.

## Performans Değerlendirmesi

${ ./bench.md }

## Çekirdek Özellikler

- Önyargılı referans sayacı: 56 baytlık görev başlığı sahip thread tarafından sıradan sayaçla kullanılır; yalnızca çekirdekler arası klonlanmış uyandırıcılar uzak sayaca yönlendirilir. Yerel uyandırma, klonlama ve serbest bırakma sıradan okuma/yazma işlemleridir.
- Sayfalı görev yuvası: 128 ile 2048 bayt aralığındaki beş boyut sınıfı, 16 bayt hizalamayla 16 KiB sayfalardan bölünerek kesilir; her çekirdek boş blokları önbellekleştirir, türetme ve tamamlama sıcak yolunda atomik komut yayınlamaz, adres görev yaşam süresi boyunca değişmez; sayfadaki tüm bloklar iade edildiğinde sayfa doğrudan küresel dağıtıcıya devredilir, ardışık bir 1 Hz atımda kullanılmayan boyut sınıfları da önbellekledikleri blokları sayfaya geri yazdırır, boşta çekirdekler dolayısıyla belleği uzun süre tutmaz. Hizalama gereksinimi 16 baytı aşan future'lar bağımsız yığın dağıtımına düşer.
- Sıfır atomik kök uyandırma: `block_on` kök future'unun uyandırıcısı referans sayacını ve uyandırma bitini sahip iş parçacığının sıradan birimlerine yerleştirir; yerel uyandırma, klonlama ve bırakma atomik komut yayınlamaz; yalnızca başka bir iş parçacığına klonlanan uyandırıcılar güçlü referansa yükseltilir ve atomik alanlar üzerinden döngüye bildirim yapılır. Çekirdekler arası uyandırma kilitli olmayan bir kancayı yuvası üzerinden yayınlanır, her uyandırmada kilitleme yapılmaz; kapatma sinyali verildiğinde önce yoldaki çekirdekler arası sinyallerin çıkması beklenir, ardından kalan yerel referanslar güçlü referans sayacına dönüştürülür, geç gelen uyandırıcılar onu son olarak bırakan iş parçacığı tarafından geri alınır.
- Tek giriş döngüsü: Yürütücü her turda yalnızca bir kez bağlam girişinde bulunur; uyandırma biletleri, zaman ileriye kaydırma ve görev sürümü aynı giriş durumunu paylaşır; zamanlayıcı olmayan bir tur, 64 tur atımıyla tembel örneklem yaparak saati geri alır, boşta veya salt yerel döngüler artık her turda saati çağırmaz.
- Uzak uyandırma sürümlü adaptif dönüş: Gerçekten çekirdekler arası geri akış yapan bir bilet varsa veya kök future uzak uyandırma gözlemlediğinde, bekleme bütçesi `SHORT_SPIN_CNT`'ye sıfırlanır; her dönüşte iş beklemezse bütçe yarıya iner. Salt tek çekirdekli I/O döngüsü dolayısıyla çekirdek beklemeden önce sıfır dönüş yapar, uzak üretici ani çıkışında ise hemen ardından gelen sonraki uyandırmayı yakalar.
- Görevler referans tutmaz: Çekirdek bağlamı üzerinden türetilen görevler yalnızca bağlam numarası, gelen kutusu işaretçisi ve nesil kaydeder; üretim ve bırakma her birinde bir referans sayısı azaltılır; çekirdekler arası biletler doğrudan bu gelen kutusuna düşer, küresel kayıt tablosu taranmaz. Gelen kutusu nesillere göre yeniden kullanılır, süresi geçen biletler gönderene döner, bu nedenle geç gelen uyandırıcılar yeni bağlama yazılmaz.
- Sıfır ayırmalı hazır kuyruk: 2 KB'lık sabit halka birinci seviye önbellekte kalıcıdır; ayrıca son uyandırma yuvası ve görev başlığı alanlarını yeniden kullanan invaziv taşma bağlı listesi bulunur. Zirve geçtikten sonra kuyruk sabit boyuta döner.
- Sabit zamanlı zamanlama: Dört seviyeli, 64 yuvalı bitmap zaman çarkı toplam 4 KB yer kaplar; bir sonraki bitiş süresi, bitmap döndürme ve sondaki sıfır sayımı ile tek seferde hesaplanır, boş yuvaların tümü atlanır. Ayrıca, yerinde yeniden yüklenebilen ve iptal edilebilen bağımsız bir `TimerSlot` da sunulur. `with_tick_ns` ile zaman dilimi 250 µs veya 500 µs olarak değiştirilebilir; dört seviyeli 64 yuvalı yapı ve 4 KB'lık kullanım değişmezken, tam bir turun temsil edebileceği süre zaman dilimiyle orantılı olarak kısalır. Alt ölçekli bitiş süreleri hassas nanosaniye yolundan ilerler; süre dolmadığında bağlı liste dokunulmaz kalır, seviyeler arası zincirleme olduğunda süresi dolmuş tüm bağlı liste toplu olarak yeniden dağıtılır ve aynı yuva içinde FIFO sırası korunur. Toplu iptal, yalnızca mevcut en küçük değer kaldırıldıktan sonra tek bir yeniden hesaplama yapar, böylece her birini tek tek yeniden taramaktan kaçınılır.
- Tembel duvar saati ve uyandırma sonrası kancalar: `now_ns` / `now_ms`, her turda yürütücü tarafından önbelleğe alınan monoton saati okur; `wall_clock_us` / `wall_clock_ms`, sık `clock_gettime` sistem çağrılarından kaçınmak için tembel kalibrasyon kullanır. `register_wake_hook`, bağlantı havuzlarının veya durum makinelerinin çekirdek uyandırma dönüşünden sonra düşük maliyetli geri çağırmaları nesil bazında kaydetmesine olanak tanır.
- Ağırlıklı grup zamanlaması: Yardımcı zamanlama grupları, en küçük ölçeklendirilmiş sanal çalışma süresine göre seçim yapar. Pay dönüşümü, önceden hesaplanmış sabit noktalı ters değerlere geçirilmiştir; ücretlendirme için tek bir çarpma-toplama ve bir sağa kaydırma yeterlidir, artık tamsayı bölme işlemi yapılmaz. Her sorgulama, duvar saati farkına göre ücretlendirilir; tek seferlik ücretlendirmenin üst sınırı iş birliği dilimlenmesidir ve çekirdek iş parçacığının işletim sistemi tarafından gasp edildiği süre, gasp edilen gruba kaydedilmez. `poll` içindeki gerçek blokajlar da yalnızca bir dilim olarak kaydedilir, çünkü bu durum tüm çekirdeği tek başına kullanır ve blokaj görevlerinin aslında blokaj havuzuna devredilmesi gerekir. Yardımcı grupları hiç kullanmamış çekirdekler, boşta kalma sıfırlama işlemini tamamen atlar.
- Boş bellek geri alma: 1 Hz geri alma kancısı döngüyle birlikte ilerler; yuva tablosu, tampon havuzu veya sürücü bu vesileyle boş fiziksel belleği iade edebilir, ayrı zamanlayıcı görevi gerekmez; kancalar nesil etiketli yoğun yuva tablosunda tutulur, kayıptan çıkarma ve canlı kontrolü sabit zamandır, atım anlık görüntüsü aynı tamponu paylaşır, kararlı çalışmada yeni dağıtım yapılmaz; görev yuva tablosunun boş boyut sınıfları da bu atıma asılıdır ve yalnızca gerçekten önbelleklendirilmiş blok varsa bir sonraki geri alma zamanı bekleme üst sınırına dahil edilir.
- Tembel başlatma engelleme havuzu: İlk engellenen görev çalıştığında iş parçacığı oluşturulur, boşta zaman aşımı sonrası iş parçacığı kendiliğinden çıkar, engelleme yeteneği kullanılmamış çekirdeklerde iş parçacığı kalmaz; sonuç kilitli tek değer kanalıyla geri teslim edilir, bekleyen taraf anket ederken kilit kullanmaz, iptal ve havuz kapanışı net hatalara dönüştürülür.
- Düzenli kapatma: Yürütücü önce kök uyandırmayı kapatır, ardından aktif görevleri iptal eder, zaman çarkını boşaltır, çalışma thread'lerini birleştirir ve son olarak sürücüyü serbest bırakır. Geç gelen uyandırmalar yalnızca kapatılmış sinyale düşer.
- `no_std` + `alloc` çift ray: Varsayılan `std` özelliği sistem saati, engelleme iş parçacığı havuzu ve standart kütüphane hata dönüşümünü sağlar; varsayılan özellik kapatıldığında, zamanlama çekirdeği, zaman tekerleği ve bilet gelen kutusu eksiksiz derlenir; yerel durum birleşik yuva arayüzü tarafından taşınır, çıplak metal platformlar `register_bare_tls_hook` ile "geçerli çekirdek numarası + çekirdek başına yuva işaretçisi" geri çağrısı kaydedebilir, kayıt yapılmamışsa çekirdek 0'ın yerleşik statik yuvasına düşer.

## Dosya Düzeni

- `src/lib.rs`: Paket düzeyinde genel bakış ve halka açık arayüzlerin dışa aktarılması.
- `src/task/`: Görev başlıkları, sapmalı referans sayımları, durum makineleri ve ham görev tutamacaları.
- `src/slab.rs`: Çekirdek başına boyut sınıfı görev yuvası önbellekleri, 16 KiB'lık sayfa parçaları ve sayfa düzeyinde geri kazanım.
- `src/tls.rs`: Çekirdek yerel durumları için birleşik yuvalar, ana makine iş parçacığı yerel verileri ve ham donanım yuvası geri çağırmaları.
- `src/cold_mutex.rs`: Soğuk yol eşzamanlılığı: Ana makine `Mutex`'i veya ham donanım tek baytlık spin kilidi.
- `src/portable.rs`: Panik yakınsaması, referans sayımı taşması sonlandırması ve devretme geri çekilmesi.
- `src/waker.rs`: Çift yollu uyandırma tablosu, ödünç alınan uyandırıcılar ve çekirdekler arası bilet gelen kutuları.
- `src/queue/`: Hazır halkası, taşma bağlı listesi, iş birliği bütçesi ve çekirdek bağlamı.
- `src/timer/`: Zaman çarkı, uyku ve zaman aşımı ilkel işlemleri, periyodik zamanlama ve geri kazanım kancaları.
- `src/blocking.rs`: İsteğe bağlı oluşturma ve boşta kalınca çıkış yapan blokaj iş parçacığı havuzu (yalnızca `std`).
- `src/exec/`: Yürütücü döngüsü, sistem saati ve kapatma sırası.
- `src/join.rs`: Görev birleştirme tutamacıları ve sonuç genişletmeleri.
- `src/comb.rs`: Sıfır tahsisli `join`, `try_join`, `select` ve `Either`.
- `src/error.rs`: Görev başarısızlık nedenleri.
- `examples/exec_loop.rs`: Tam bir gösterim: türetilen görevler, devretme, zamanlama, blokaj ve kapatma sırasında temizleme.

## Kullanım ve Arayüz

```rust
//! Belirli bir sahte arka uçta bir `Executor` sürülür: görev türetme,
//! işbirlikçi kredisyon, sleep/interval/timeout bekleme, bir
//! engellenmiş kapatmayı dışa aktarma, 1 Hz geri alma kancası takma ve
//! yürütücü ayrıştırma sırasında arka plan görevinin iptal edilmesi gösterilir.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Geri alınan atım sayısını sayar.
struct TickHook {
  /// Alınan atım sayısı.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Onu tutan future atıldığında bir bayrağı konumlandırır.
struct DropProbe {
  /// Ana iş parçacığıyla paylaşılan bayrak.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Toplanan değerin örneği.
struct Summary {
  /// Türetilen görev çıktısı, `JoinResultExt` üzerinden okunur.
  joined: u32,
  /// Serbest giriş üzerinden türetilen görev çıktısı.
  nested: u32,
  /// Dışa aktarılan engellenmiş kapatma çıktısı.
  offloaded: u32,
  /// Kök future uykusunda alınan geri alma atımı sayısı.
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
    // Türetilen görev değerini üretmeden önce üç kez kredisyon.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Serbest giriş, bu iş parçacığının girdiği bağlama işaret eder.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Engellenmiş kapatma çekirdek dışında çalışır ve döngüye sonuç verir.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Her periyotta bir atım, aynı 4 KB zaman tekerleği tarafından sağlanır.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // İç sleep son tarihden aşar, bu nedenle yarış önce zaman aşımına uğrar.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // İptal edilen görev geri değerini değil iptali raporlar.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Sahte saat bir aralığı aştığında 1 Hz kancası tetiklenir.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Arka plan görevi burada beklemededir; yürütücü atıldığında iptal edilir.
    // Sondalar future tarafından yakalandığından, anket edilmemiş görev bile onu atar.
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

Tam demo `examples/exec_loop.rs` dosyasındadır; deterministik test arka ucunda çalışır.

## Arayüz

### Yürütücü

`Executor<D, C = SystemClock>`, `std` altında `ExecutorWithClock<D, C>`'nin takma adıdır; bir çekirdek bağlamını bir sürücüyle birleştirir; çıplak metalde sistem saati olmadığından `Executor<D, C>` saat tipini açıkça belirtmek zorundadır. Tek generic yapı hem iki yapılandırmayı taşır, döngü ve kapatma sırası yalnızca bir kez yazılır.

- `new`, `with_driver_clock`, `with_clock`: sırasıyla sistem saati, sürücünün kendi saati veya herhangi bir saatle oluşturur; `new` yalnızca `std` altında kullanılabilir.
- `driver`, `ctx`, `local_wake`, `enter`: sürücü, çekirdek bağlamı, döngü uyandırma tutamacı geri alınır veya bağlama girilir.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: görev türetme, engellenmiş kapatma gönderme, havuz oluşturulmadan önce yapılandırmasını ayarlama; son ikisi yalnızca `std` altında mevcuttur.
- `set_poll_budget`, `poll_budget`: anket bütçesini kurma veya okuma; `PollBudget` işbirlikçi görev bütçesi ve kullanıcı modu meşgul anket bütçesini ayrır, `from_mode` `PollMode::BusyPoll`'u en fazla 50 µs dönüş penceresine eşler, diğer bekleme stratejileri kesinti bütcesini korur.
- `register_reclaim`, `unregister_reclaim`: 1 Hz geri kazanım kancası ekler veya kaldırır.
- `block_on`: Kök future'u sürer. Her turda önce çekirdekler arası biletleri boşaltır, zaman tekerleğini ve geri alma atımını ilerletir, bir tur işbirlikçi bütçe çalıştırır; tek çekirdek hızlı yolu, yerel kuyruk, bekleyen bilet veya kök uyandırma hâlâ iş varsa doğrudan bir sonraki tura geçer, yalnızca üçü de boşken bekleme yapar. Zamanlayıcı yok ve sürücü `has_dirty_reclaim()` sahteysse `None` sınırsız engelleme için geçirilir, değilse en yakın son tarihe göre sınırlı bekleme yapılır. Yerel boş kuyruk kararı yalnızca uzunluk sayacını okur, hazırlık halkasını taramaz. Zaman tekerleğinin son tarihi yok, geri alma kancası yok ve sürücü temizse saat okuması atlanır, okuma son ileri kaydırma konumunda kalır; ardından eklenen göreli son tarihler ve periyodik atımlar önce saati bu okumayla tazeleyip mutlak zamana çevirir. Kendi sürdüğü future içinde yeniden giriş doğrudan hata döner.
- `Clock` ve `LocalSpawn` uygular; bozunma işlemi sabit sırada sinyali kapatır, görevleri iptal eder, çalışma thread'lerini birleştirir ve sürücüyü serbest bırakır.

`SystemClock` `Instant`'ı başlangıç olarak alır, okuması tek artan nanosaniyedir, sistem uyku süresini hariç tutar, yalnızca `std` altında sunulur. Çıplak metalde çağırı, `with_clock` üzerinden kendi `Clock`'unu verir.

### Çekirdek Bağlamı ve Görevler

`CoreContext`, hazır kuyruğu, aktif görev tablosu, zaman çarkı, çekirdekler arası bilet gelen kutusu ve bloklu havuzu tutar.

- `new`, `with_now_ns`: sıfırdan veya verilmiş okumayla oluşturur.
- `enter`: gardiyan bozunana kadar bağlama girer; `spawn` görev türetir.
- `drive_budget`, `drive_until_idle`, `drain_remote`: bir tur işbirlikçi bütçe çalıştırır, boşta kalana kadar sürer veya yalnızca uzak biletleri işler.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: zaman çizgisini ilerletme ve sorgulama; `next_deadline_ns` her kurulum, kaldırma ve ileri kaydırmada tazelenen önbelleği okur, sorgu zaman tekerleğini ödünç almaz.
- `next_slab_reclaim_ns`: Görev yuvası boş geri almanın bir sonraki 1 Hz atımı, yalnızca önbelleklendirilmiş blok varsa döner.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` yalnızca `std` altında mevcuttur.

Hazır kuyruğu, `CoreContext::drive_budget` ve `has_queued` tarafından yönlendirilir; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop` ve `clear` crate içi düzen ayrıntılarıdır. `drive_budget`, `DriveStat { polled, has_more }` döndürür. `COOP_BUDGET`, halka açık iş birliği bütçesidir; halka kapasitesi, LIFO ardışık alma sınırı ve sabit şekil gibi değerler crate içi düzen sabitleridir ve dışarıdan adlandırılmazlar.

`spawn_local` ve `try_spawn_local` geçerli girdi bağlamına görev türetir, `yield_now` bir kez kredisyon eder ve yeniden sıralamayı FIFO ucuna bırakır. `RawTask` görev düzeyi zamanlama, iptal, uyandırma ve bağlantı sağlar; `TaskSched` görevin taşıdığı zamanlayıcı sözleşmesidir, `TaskHdr` sabit 56 baytlık görev başlığıdır, `current_owner_id` geçerli iş parçacığının sahip numarasını döndürür.

`JoinHandle<T>` bekleyen birleşme görevi, tamamlanma bildirimiyle FIFO ucuna değil son uyandırma yuvasına sıralanır: Tamamlanan bir görevin aynı seviyedeki kardeşleri genellikle aynı turda biter, önce birleşen tarafı çalıştırmak onu tekrar engeller. `JoinHandle<T>` `Future<Output = ExecResult<T>>` uygular, `std` altında bu takma ad `io::Result<T>`'dür, çıplak metalde dağıtımsız `hio_trait::IoResult<T>`; `is_finished`, `cancel`, `detach` ve `abort` sağlar. `JoinResultExt` sonuç üzerinde `exec_error`, `is_cancelled`, `is_panicked` ve `unwrap_or_cancel` sunarak iptal ile panik ayrımını hâlâ korur.

### Zamanlama

`TimerWheel`, dört seviyeli bitmap bir zaman çarkıdır; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear` ve `next_deadline_ns` bağlama, iptal etme, ilerletme ve sorgulama işlemlerini kapsar. `SLOT_CNT` ve `WHEEL_SPAN` crate içi düzen sabitleridir; `NS_PER_TICK` halka açık varsayılan zaman dilimidir, `NS_PER_TICK_NZ` ise zaman dilimi oluşturucuları tarafından kullanılan `NonZeroU64` biçimidir. `tick_ns` ve `span_ns`, çalışma anındaki zaman dilimini ve temsil edilebilen en uzun süreyi bildirir. `WHEEL_SPAN` her zaman zaman dilimi biriminden sayılır (2²⁴ pikosaniye), bu nedenle `span_ns = WHEEL_SPAN × tick_ns`: varsayılan 1 ms yaklaşık 4,7 saat, 250 µs yaklaşık 70 dakika, 125 µs ise yaklaşık 35 dakikaya karşılık gelir.

`sleep` ve `sleep_until` gömülü `TimerNode` içeren `Sleep` döndürür, bellek dağıtmaz; düğüm ilk anketle yerinde başlatılır, bu nedenle iç future zaten hazırsa ve hiç anket edilmeyen `Timeout` yalnızca son tarih betimini yazar, düğüm oluşturmaz, `node` ilk anketinden önce `None` döner. `timeout` ve `timeout_at` `Timeout<F>` döndürür, zaman aşımı `Elapsed` raporlar; `interval` `Interval` döndürür, `tick` periyotla ilerler ve biriken atımları atlar. `Deadline` `Instant` (yalnızca `std`) veya nanosaniye okuması kabul eder.

`register_reclaim`, `try_register_reclaim` ve `unregister_reclaim`, bağlama giren 1 Hz'lik geri kazanım kancalarını yönetir; periyot `RECLAIM_INTERVAL_NS`'dir. `TimerStat { fired, reclaimed }`, bir ilerletme sırasında tetiklenen düğüm sayısını ve yürütülen kancaların sayısını bildirir. Kayıt, çağırma anında girilen bağlama veya `Executor`/`CoreContext` tarafından adlandırılan bağlama yapılır. Dönen `ReclaimId`, sahip olduğu bağlamı ve nesil tabanlı yuva anahtarını kaydeder ve `!Send`'dir: iptal işlemi yalnızca sahibini kontrol eder ve o an girilen bağlamdan bağımsızdır; sahip silindiğinde `false` döndürülür.

`WeakReclaim<T>`, `Rc<T>`'yi zayıf referansa düşürdükten sonra kaydeder; geri kazanım ritmi sahibin ömrünü uzatmaz: her ritimde yalnızca bir kez yükseltme denemesi yapılır, sahibi serbest bırakılmışsa işlem boşuna gider, `is_alive` ve `has_reclaim` ikisi de `false` döner, boşta döngü buna dayanarak sonsuza dek duraklar. `new` sahibini sarmalar, `is_alive` canlılığı doğrudan sorgular.

### Bloklu Havuz

Engelleme havuzu tamamen `std` özelliği altındadır. `BlockingPool` ilk `spawn`'da birinci iş parçacığını oluşturur, `idle_timeout`'u aşan boşta iş parçacığı kendiliğinden çıkar.

- `new(cfg)`, `with_wake(cfg, wake)`: yapılandırmaya göre havuz oluşturur; ikincisi döngü uyarı kaynağıyla birlikte gelir.
- `spawn`: kapatma fonksiyonu gönderir ve `BlockingHandle<R>` döndürür.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: sayacı gözlemleyin veya havuzu kapatın.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: varsayılan üst sınır `DEFAULT_MAX_THREAD`, varsayılan boşta `DEFAULT_IDLE_TIMEOUT`; `worker_init` her iş parçacığının ilk görevden önce bir kez çalıştığı kancadır, varsayılan hiçbir şey yapmaz, platform bununla enerji verimliliği çekirdekine bağlama veya arka plan QoS ayarlayabilir.
- `BlockingHandle`, `Future<Output = io::Result<R>>` uygular; `is_finished`, `cancel` ve `abort` sağlar, tutamacı atmak görevi iptal eder.
- `spawn_blocking` ve `try_spawn_blocking`: geçerli bağlama kapatma fonksiyonu gönderir.

### Çekirdekler Arası Uyandırma ve Hatalar

`WakeDrainQueue`, sahiplik iş parçacığı tarafındaki bilet gelen kutusudur; `set_remote_wake`, döngü uyarı kaynağını kurar; `WakeReturn`, uzak iş parçacığına devredilen üretici kancasıdır.

Çekirdekler arası biletler, herhangi bir kayıt defterinden geçmeden veya kilitlenmeden doğrudan görev kaydındaki gelen kutusu işaretçisine düşer. Gelen kutuları nesil bazında yeniden kullanılır; nesli uyuşmayan biletler olduğu gibi göndericiye geri döndürülür, bu nedenle gecikmiş uyandırıcılar yeni bağlama yazılmaz. Bağlam silindiğinde gelen kutusu, iptal edilmek yerine süreç içi yeniden kullanım havuzuna geri döner.

`ExecError` görev iptali, görev paniği, yürütücü yok ve yürütücü kapatılmış durumlarını ayırt eder; `std` altında `std::io::Error`'a, çıplak metalde `hio_trait::IoError`'a dönüştürülür ve belirli neden ham sistem kodu alanında kodlanır, böylece `JoinResultExt` iptal ile panik ayrımını hâlâ korur. `TaskWakeRef` 8 baytlık sıfır atomik sap olarak kalır, `TaskHdr` 56 baytlık kalır, ikisi derleme zamanı `assert_size!` ile sabitlenir.

## Performans Değerlendirmesi Ayrıntıları

${ ./bench/detail.md }
