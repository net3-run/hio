# hio_exec

hio yadroli yechilishkernel. Bir operatsion tizim treadi bajarish yadrosini eksklyuziv egallaydi; vazifalar, tayyor navbat, vaqt gʻilmini va bloklovchi havuz shu treadga tegishli. Yechilish issik yoʻlida qulf qoʻllanilmaydi, atomariy buyruqlar ham berilmaydi.

U yuqori qatlamga uchta narsani taqdim etadi: vazifalarni yaratish va uyg'otish, vazifalarni belgilangan muddat bo'yicha uyg'otish, bloklovchi chaqiruvlarni yadrodan tashqari iplarga topshirish. Tugash hodisalari chaqiruvchi tomonning drayveri orqali kiritiladi, shuning uchun bir xil yadro ham real platforma drayverlarida, ham butunlay xotiradagi deterministik test backendida ishlay oladi.

## Samaradorlik baholash

${ ./bench.md }

## Asosiy xususiyatlar

- Biaslangan havola hisoblagichi: 56 baytli vazifa sarlavhasi ega ipda oddiy hisobdan foydalanadi, faqat yadrolararo klonlangan uyg'otgich masofaviy hisobga o'tadi; mahalliy uyg'otish, klonlash va bo'shatish oddiy o'qish/yozishdir.
- Sahifalang vazifa sloti: 128 dan 2048 baytgacha beshta oʻlcham sinfi 16 baytga moslashtirib, 16 KiB sahifadan kesiladi. Har bir yadro boʻsh bloklarni keshlaydi; yaratish va yakunlanish issik yoʻllarida atomariy buyruqlar berilmaydi; manzil vazifa hayot davomida oʻzgarmaydi. Butun sahifa bloklari qaytarilganda sahifa toʻgʻridan-toʻgʻri global tayanchchiga topshiriladi; 1 Hz zarb davomida ishlatilmagan oʻlcham sinfi ham kesh blokini sahifaga qaytaradi, shu sababli boʻsh yadrolar xotirani uzoq vaqt ushlab turmaydi. Moslashtirish talabi 16 baytdan oshgan future mustaqil toʻrtli tayanchga qaytariladi.
- Nol atomariy ildiz oʻygʻitish: `block_on` ildiz future oʻygʻituvchisi referent hisoblagichi va oʻygʻitish bitini egalar treadning oddiy birliklarida saqlaydi; mahalliy oʻygʻitish, klonlash va chiqarishda atomariy buyruqlar berilmaydi; faqat boshqa treadga klonlangan oʻygʻituvchilar kuchli referentga koʻtariladi va atomariy maydonlar orqali xabar beradi. Yadro oralari oʻygʻitish qulfisiz qoʻshuvchi sloti orqali beriladi, har bir oʻygʻitish uchun qulf qoʻllanilmaydi; yopish signali yoʻlda boʻlgan yadro oralari signal chiqishini kutadi, qolgan mahalliy referentlarni esa kuchli referent hisoblagichiga aylantiradi; kechikkan oʻygʻituvchini soʻnggi uni chiqargan tread qayta tiklaydi.
- Bir martalik kirish sikli: haydovchi har bir davrda bir marta kontekstga kiradi; oʻygʻitish chekka, vaqt siljitish va vazifa haydovchisi bir xil kirish holatidan foydalanadi; taymersiz davr 64 davrlik zarb bilan soatni katta usulida qayta tiklaydi, boʻsh yoki toʻliq mahalliy sikllar har davrda soatni chaqirmaydi.
- Uzoq oʻygʻitish boshqaruvidagi adaptiv aylanish: chekka yadro orali haqiqatan qaytish yoki ildiz future uzoq oʻygʻitish kuzatilganda, toʻxtash byudjeti `SHORT_SPIN_CNT` ga qayta oʻrnatiladi; har bir ish kutilmagan aylanish yarimiga tushadi. Toʻliq yadroli I/O sikllari shu sababdan yadro kutishidan oldin nol aylanishda boʻladi, uzoq ishlab chiqaruvchi portlashida esa darhol keyingi oʻygʻitishni ushlaydi.
- Vazifalar referent ushlamaydi: yadro konteksti orqali yaratilgan vazifalar faqat kontekst raqami, qabul qutisi kursori va avlodni yozib qoʻyadi; yaratish va chiqarishda referent hisoblagichi bir martadan kamayadi; yadro oralari chekka toʻgʻridan-toʻgʻri shu qabul qutisiga tushadi, global reyest skanirlanmaydi. Qabul qutisi avlod boʻyicha qayta ishlatiladi, muddati oʻtgan chekka yuboruvchiga qaytariladi, shu sababdan kechikkan oʻygʻituvchi yangi kontekstga yozmaydi.
- Allokatsiyasiz tayyor navbat: 2 KB qat'iy halqa birinchi darajali keshda doimiy turadi, yana yaqinda uyg'otilgan uyacha va vazifa sarlavhasi maydonlarini qayta ishlatadigan intruziv to'lib-toshish bog'langan ro'yxati mavjud; cho'qqi so'nggach, navbat qat'iy bandligiga qaytadi.
- Doimiy vaqt taymeri: toʻrt darajali 64 slotli bit xaritasi vaqt gʻilmini jami 4 KB egallaydi; keyingi muddat bit xaritasi aylantirish va oxirgi nol hisoblagichi bilan bir marta hisoblanadi, boʻsh slotlar butunlay oʻtkaziladi. `with_tick_ns` shkalani 250 µs yoki 500 µs ga oʻzgartirishga imkon beradi; toʻrt darajali 64 slotli joylashuv va 4 KB egallash oʻzgarmaydi, gʻilmining ifodalash mumkin boʻlgan davomiylik shkala qisqachiga nisbatan qisqaradi; sub-shkala muddati aniq nanosekund tezkor yoʻli orqali oʻtadi, muddati yetmagan holatda tizimli roʻyxat oʻzgarmaydi, kaskad oʻtishida butun muddati oʻtgan tizimli roʻyxat partiya boʻlib qayta taqsimlanadi, bir xil slotda FIFO saqlanadi. Partiyaviy bekor qilish faqat joriy eng kichik qiymat koʻchirilgandan soʻng bir marta qayta hisoblaydi, har birini alohida qayta skanirlashdan qochadi.
- Ochkova guruhli yechilish: yordamchi yechilish guruhlari minimal masshtablangan virtual ishlash vaqti boʻyicha eng yaxshisini tanlaydi; ulushni aylantirish oldindan hisoblangan oʻzgaruvchan teskari qiymatlar orqali amalga oshiriladi — bir marta koʻpaytirish-qoʻshish va bir marta oʻngga surish yoki, butun son boʻlishi emas; hisob-kitob har 8 vazifada bir marta monoton soat namunalaydi, partiya oʻrtachasi boʻyicha har bir vazifaga yoziladi, ulush qayta aloqasini saqlab qoʻyib soat chaqiruvlarini kamaytiradi; yordamchi guruhdan hech qachon foydalanmagan yadrolar boʻsh holatga qaytarishni butunlay oʻtkazadi.
- Boʻsh xotira qayta tiklash: 1 Hz qayta tiklash qoʻshuvchisi sikl bilan oldinga yuradi; slot jadvallari, bufer havuzlari yoki haydovchilar boʻsh fizik xotirani shu yoʻl bilan qaytarishi mumkin, maxsus taymer vazifasi talab qilinmaydi; qoʻshuvchilar avlodli zich slot jadvalida saqlanadi, roʻxdan chiqarish va jonli tekshirish doimiy vaqtda amalga oshiriladi, zarb snapshoti bir xil buferdan foydalanadi, barqaror ish paytida tayanch berilmaydi; vazifa slot jadvalining boʻsh oʻlcham sinflari ham shu zargan osilgan, faqat haqiqatan kesh blok borida keyingi qayta tiklash vaqti toʻxtash yuqori chegarasiga kiritiladi.
- Katta bloklovchi havuz: birinchi bloklovchi vazifa ishchi treadlarni yaratadi; boʻsh muddat oʻtishidan soʻng treadlar oʻz-oʻzini yakunlaydi; bloklovchi imkoniyatdan foydalanmagan yadrolarda qolgan treadlar boʻlmaydi; natijalar qulfisiz yagona qiymat kanali orqali qaytariladi, kutayotgan tomon qulf ishlamagan holda soʻrov qiladi, bekor qilish va havuz yopilishi aniq xatolarga aylantiriladi.
- Tartibli yopish: ijrochi avval ildiz uyg'otishni yopadi, so'ng faol vazifalarni bekor qiladi, taymer g'ildiragini tozalaydi, ishchi iplarni kutib birlashtiradi va oxirida drayverni bo'shatadi; kechikkan uyg'otishlar faqat yopilgan signalga tushadi.
- `no_std` + `alloc` ikki yoʻnalishli: standart `std` xususiyati tizim soati, bloklovchi tread havuzi va standart kutubxona xato aylantirishini taqdim etadi; standart xususiyatlar oʻchirilganda, yechilishkernel, vaqt gʻilmini va chekka qabul qutisi toʻliq kompilyatsiya qilinadi; mahalliy holat yagona slot interfeysi orqali olib boriladi; yalqin mashina platformalari `register_bare_tls_hook` orqali "joriy yadro raqami + har yadro slot kursori" qaytib chaqiruvchisini roʻyxatga olishi mumkin, roʻyxatga olinmaganda yadro 0 ichki statik slotiga qaytadi.

## Fayl tuzilishi

| Fayl                    | Mazmuni                                                                                         |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Paket darajasidagi umumiy tavsif va ommaviy interfeys eksporti.                                 |
| `src/task/`             | Vazifa sarlavhasi, offsetlangan referens sanagichi, holat avtomati va asl vazifa tutqichi.       |
| `src/slab.rs`           | Har yadro oʻlcham sinfi vazifa sloti keshi, 16 KiB sahifali kesish va sahifa darajasidagi qayta tiklash.  |
| `src/tls.rs`            | Yadro mahalliy holat yagona sloti, yordamchi tread mahalliy yoki yalqin mashina slot qaytib chaqiruvchisi.   |
| `src/cold_mutex.rs`     | Sovuq yoʻl qulfi: yordamchi `Mutex` yoki yalqin mashina bir baytlik aylanish qulfi.      |
| `src/portable.rs`       | Panika yigʻish, referent hisoblagichi toshishi yakunlash va oʻtkazib yuborish qaytarish.             |
| `src/waker.rs`          | Ikki yo'lli uyg'otish jadvali, qarzga olingan uyg'otgich va yadrolararo chipta kiruvchi qutisi. |
| `src/queue/`            | Tayyor halqa, toshib ketgan zanjirli roʻyxat, hamkorlik byudjeti va yadro konteksti.             |
| `src/timer/`            | Vaqt gʻildiragi, uxlash va muddat oʻtish primitivlari, davriy taymerlash va qayta olish ilmoqlari.       |
| `src/blocking.rs`       | Kerak boʻlganda yaratiladigan, boʻsh holatda yakunlanadigan bloklovchi tread havuzi (faqat `std`).       |
| `src/exec/`             | Ijrochi sikli, tizim soati va yopish tartibi.                   |
| `src/join.rs`           | Vazifa ulanish tutqichi va natija kengaytmasi.                                                  |
| `src/comb.rs`           | Nol tayanchli `join`, `try_join`, `select` va `Either`. |
| `src/error.rs`          | Vazifa muvaffaqiyatsizligi sababi.                                                              |
| `examples/exec_loop.rs` | To'liq namoyish: vazifa yaratish, topshirish, taymer, bloklash va yopishda tozalash.            |

## Foydalanish va interfeys

```rust
//! Aniqli mock orqa qismda `Executor` haydash: vazifa yaratish,
//! hamkorlikda oʻtkazib yuborish, sleep, interval va timeout kutish, bitta
//! bloklovchi yopish funksiyasini yuklab tashlash, 1 Hz qayta tiklash qoʻshuvchisini oʻrnatish va haydovchi
//! soʻndirilishida fon vazifasining bekor qilinishini namoyish qilish.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Qabul qilingan qayta tiklash zarblari sonini hisoblash.
struct TickHook {
  /// Qabul qilingan zarblar soni.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Uni ushlab turadigan future tashlab yuborilganda bir belgini oʻrnatadi.
struct DropProbe {
  /// Asosiy tread bilan umumiy belgi.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Namoyish uchun yigʻilgan qiymat.
struct Summary {
  /// Yaratilgan vazifa chiqish, `JoinResultExt` orqali oʻqiladi.
  joined: u32,
  /// Erkin kirish nuqtasi orqali yaratilgan vazifa chiqish.
  nested: u32,
  /// Yuklab tashlangan bloklovchi yopish funksiyasi chiqish.
  offloaded: u32,
  /// Ildiz future uxlashi davomida qabul qilingan qayta tiklash zarblari soni.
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
    // Yaratilgan vazifa qiymat hosil qilishdan oldin uchi marta oʻtkazib yuboradi.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // Erkin kirish nuqtasi shu tread kirgan kontekstga ishoratadi.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // Bloklovchi yopish funksiyasi yadro tashqarisida ishlaydi va natijani sikl orqali qaytaradi.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // Har bir davr uchun bir zarb, bir xil 4 KB vaqt gʻilmini orqali taqdim etiladi.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // Ichki sleep muddatdan oshib ketgani uchun poygada avval timeout boʻladi.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // Bekor qilingan vazifa qiymat oʻrniga bekor qilishni hisobot qiladi.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // Imitatsiya soati bir oraliqdan oshib oʻtgach, 1 Hz qoʻshuvchi faollanadi.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // Fon vazifasi shu yerda toʻxtaydi; haydovchini tashlab yuborish uni bekor qiladi.
    // Probe future tomonidan ushlangani uchun soʻrov qilinmagan vazifa uni baribir tashlab yuboradi.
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

To'liq namoyish `examples/exec_loop.rs` da, deterministik test backendida ishlaydi.

## Interfeys

### Ijrochi

`Executor<D, C = SystemClock>` — `std` ostida `ExecutorWithClock<D, C>` ning aliasi; bitta yadro kontekstini bitta haydovchiga bogʻlaydi; yalqin mashinada tizim soati boʻlmagani uchun `Executor<D, C>` da soat turini aniq koʻrsatish shart. Bitta umumiy struktura ikkala qurilmani ham tashiydi; sikl va yopish tartibi faqat bir marta yoziladi.

- `new`, `with_driver_clock`, `with_clock`: mos ravishda tizim soati, haydovchi oʻz soati yoki ixtiyoriy soat bilan quriladi; `new` faqat `std` ostida mavjud.
- `driver`, `ctx`, `local_wake`, `enter`: drayverni, yadro kontekstini, sikl uyg'otish tutqichini qaytarib oladi yoki kontekstga kiradi.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: vazifa yaratish, bloklovchi yopish funksiyasini topshirish, havuz yaratilishidan oldin uning sozlamalarini oʻrnatish; oxirigi ikkitasi faqat `std` ostida mavjud.
- `set_poll_budget`, `poll_budget`: soʻrov byudjetini oʻrnatish yoki oʻqish; `PollBudget` hamkorlik vazifa byudjeti va foydalanuvchi holatidagi band soʻrov byudjetiga boʻlinadi; `from_mode` `PollMode::BusyPoll` ni 50 µsdan oshmaydigan aylanish oynasiga xaritalaydi, qolgan kutish strategiyalari uzilish byudjetini saqlaydi.
- `register_reclaim`, `unregister_reclaim`: 1 Hz qayta yig'ish ilgagini qo'shadi yoki o'chiradi.
- `block_on`: ildiz future haydash. Har davrda avval yadro oralari chekka tozalaydi, vaqt gʻilmini va qayta tiklash zarbini siljitadi, bir martalik hamkorlik byudjetini bajaradi; yadro tezkor yoʻli mahalliy navbat, kutishdagi chekka yoki ildiz oʻygʻitishda ish borligini koʻrib, keyingi davrga toʻgʻridan-toʻgʻri kiradi, uchala boʻsh boʻlsa kutadi. Taymersiz va haydovchi `has_dirty_reclaim()` yolgʻon boʻlsa `None` uzluksiz bloklovchi boʻlib beriladi, aks holda eng yaqin muddatga chegaralanuvchi kutish. Mahalliy boʻsh navbat tekshiruvi faqat uzunlik hisoblagichini oʻqiydi, tayyor halqani skanirlamaydi. Vaqt gʻilmining muddati, qayta tiklash qoʻshuvchisi yoʻq va haydovchi toza boʻlgan davr soat oʻqishdan oʻtadi; oʻqim oxirgi siljitish nuqtasida qoladi; shundan soʻng oʻrnatilgan nisbiy muddat va davr zarblari avval soat oʻqimini yangilaydi, keyin mutlaq vaqtga tahlil qiladi. Oʻz haydovchi future ichida qayta kirish toʻgʻridan-toʻgʻri xato beradi.
- `Clock` va `LocalSpawn` ni amalga oshiradi; destruktor qat'iy tartib bilan signallarni yopadi, vazifalarni bekor qiladi, ishchi iplarni kutib birlashtiradi va drayverni bo'shatadi.

`SystemClock` `Instant` ni boshlangʻich nuqta qilib oladi; oʻqimi monoton nanosekund, tizim uxlash vaqtini chiqaradi; faqat `std` ostida mavjud. Yalqin mashinada chaqiruvchi `with_clock` orqali oʻz `Clock` ini oʻtkazadi.

### Yadro konteksti va vazifalar

`CoreContext` tayyor navbatni, faol vazifalar jadvalini, taymer g'ildiragini, yadrolararo chipta kiruvchi qutisini va bloklash hovuzini saqlaydi.

- `new`, `with_now_ns`: noldan yoki berilgan ko'rsatkichdan yaratadi.
- `enter`: qo'riqchi destruktorga qadar kontekstga kiradi; `spawn` vazifa yaratadi.
- `drive_budget`, `drive_until_idle`, `drain_remote`: bir tur hamkorlik byudjetini bajaradi, bo'sh holatgacha ishlaydi yoki faqat masofaviy chiptalarni qayta ishlaydi.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: vaqt chizigʻini siljitish va soʻrov; `next_deadline_ns` har oʻrnatish, bekor qilish va siljitishda yangilanadigan keshni oʻqiydi, soʻrov oʻzi vaqt gʻilmini olib ishlamaydi.
- `next_slab_reclaim_ns`: vazifa sloti boʻsh qayta tiklashning keyingi 1 Hz zarbi; faqat kesh blok borida qaytaradi.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `ready`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` faqat `std` ostida mavjud.

`ReadyQueue` nol tayanch tayyor navbat; `CoreContext::ready` orqali tegish, ichida `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` va uzunlik soʻrovidan tashkil topadi; `drive_budget` `DriveStat { polled, has_more }` qaytaradi. Doimiy shakl `L1_RING_CAP`, `LIFO_STREAK_MAX` va `COOP_BUDGET` doimiy qiymatlar orqali tasvirlanadi.

`spawn_local` va `try_spawn_local` joriy kirgan kontekstga vazifa yaratadi; `yield_now` bir marta oʻtkazib yuboradi va qayta tartiblashni FIFO uchiga qoldiradi. `RawTask` vazifa darajasidagi yechilish, bekor qilish, oʻygʻitish va ulanishni taqdim etadi; `TaskSched` vazifa tashiydigan yechilish shartnomasi; `TaskHdr` 56 baytli doimiy vazifa sarlavhasi; `current_owner_id` joriy treadning egalar raqamini qaytaradi.

`JoinHandle<T>` ni kutayotgan uchrashuv vazifasi yakunlanish xabarnomasi orqali FIFO uchiga, eng yaqin oʻygʻitish slotiga emas joylashtiriladi: yangi yakunlangan bir darajali vazifalar odatda bir xil davrda tugaydi; uchrashuv tomonini avval ishga tushirish uni yana bloklovchi holatga olib keladi. `JoinHandle<T>` `Future<Output = ExecResult<T>>` ni amalga oshiradi; `std` ostida bu alias `io::Result<T>`; yalqin mashinada tayanchga bogʻliq boʻlmagan `hio_trait::IoResult<T>`; `is_finished`, `cancel`, `detach` va `abort` taqdim etiladi. `JoinResultExt` natijalar ustida `exec_error`, `is_cancelled`, `is_panicked` va `unwrap_or_cancel` ni taqdim etadi, bekor qilish va panikani ajratib ishlaydi.

### Taymer

`TimerWheel` toʻrt darajali bit xaritasi vaqt gʻilmini; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` oʻrnatish, bekor qilish, siljitish va soʻrovni qamrab oladi; `SLOT_CNT`, `WHEEL_SPAN` va `NS_PER_TICK` doimiy slotlar va standart shkalani tasvirlaydi; `tick_ns` va `span_ns` joriy shkala va ifodalash mumkin boʻlgan eng uzun davomiylikni hisobot qiladi. `WHEEL_SPAN` doim shkala boʻyicha hisoblanadi (2²⁴ zarb); shuning uchun `span_ns = WHEEL_SPAN × tick_ns`: standart 1 ms taxminan 4,7 soat, 250 µs taxminan 70 daqiqa, 125 µs taxminan 35 daqiqa.

`sleep` va `sleep_until` ichkari `TimerNode` bor `Sleep` ni qaytaradi; xotira ajratilmaydi; tizim birinchi soʻrovda joyida boshlaydi, shu sababdan ichki future tayyor boʻlsa yoki hech qachon soʻrov qilinmagan `Timeout` faqat muddat tasvirini yozadi, tizim qurilmaydi, `node` birinchi soʻrovidan oldin `None` qaytaradi. `timeout` va `timeout_at` `Timeout<F>` ni qaytaradi, timeout `Elapsed` hisobot qiladi; `interval` `Interval` ni qaytaradi, `tick` davr boʻyicha siljitadi va toʻplangan zarblarni oʻtkazadi. `Deadline` `Instant` (faqat `std`) yoki nanosekund oʻqimini qabul qiladi.

`register_reclaim`, `try_register_reclaim` va `unregister_reclaim` kontekstga kiradigan 1 Hz qaytarib olish xoklarini boshqaradi, davri `RECLAIM_INTERVAL_NS`, ro'yxatdan o'tish avlod bilan `ReclaimId` qaytaradi; `TimerStat { fired, reclaimed }` bir qadamda tetilgan tugunlar soni va bajarilgan xoklar sonini hisobot qilib beradi.

`WeakReclaim<T>` `Rc<T>` ni zaif havolaga tushirib so'ng ro'yxatdan o'tkazadi, qaytarib olish ritmi egalning umrini uzaytirmaydi: har bir ritmda faqat bir bor kuchli havolaga o'tishga urinadi, egal qo'yib yuborilganda bekor ishga aylanadi, `is_alive` va `has_reclaim` ikkalasi ham `false` qaytaradi, bo'sh sikl shunga asosan cheksiz kutadi. `new` egalni o'raydi, `is_alive` to'g'ridan-to'g'ri jonli holatini tekshiradi.

### Bloklash hovuzi

Bloklovchi havuz butunlay `std` xususiyati ostida joylashgan. `BlockingPool` birinchi `spawn` da birinchi ishchi treadni yaratadi; `idle_timeout` dan ortiq boʻsh holatdagi treadlar oʻz-oʻzini yakunlaydi.

- `new(cfg)`, `with_wake(cfg, wake)`: sozlamasiga ko'ra hovuzni yaratadi, ikkinchisi sikli uyg'onish manbaini o'z ichiga oladi.
- `spawn`: yopiq funksiyani topshiradi va `BlockingHandle<R>` qaytaradi.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: hisoblarni kuzatadi yoki hovuzni yopadi.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: standart chek `DEFAULT_MAX_THREAD`, standart boʻsh holat `DEFAULT_IDLE_TIMEOUT`; `worker_init` har bir ishchi tread birinchi vazifadan oldin bir marta bajariladigan qoʻshuvchi; standart hech narsa; platforma energiya samaradorligi yadrosi bogʻlash yoki fon QoS sozlashi uchun foydalanishi mumkin.
- `BlockingHandle` `Future<Output = io::Result<R>>` ni amalga oshiradi, `is_finished`, `cancel` va `abort` ni taqdim etadi, tutqichni tashlab yuborish vazifani bekor qiladi.
- `spawn_blocking` va `try_spawn_blocking`: yopiq funksiyani joriy kirilgan kontekstga topshiradi.

### Yadrolararo uyg'otish va xatolar

`WakeDrainQueue` egal trayining tomonidagi chipta qabul qutisi, `set_remote_wake` sikli uyg'onish manbaini o'rnatadi; `WakeReturn` uzoq trayga beriladigan ishlab chiqaruvchi qo'li.

Har bir yadro kontekstining kiruvchi qutisi ega ip va kontekst raqami bo'yicha shardlangan reyestrda ro'yxatga olinadi, vazifa chiptani qaytargandagina raqam bo'yicha ishlab chiqaruvchi tutqichni oladi. Kiruvchi quti faqat yopilganda ro'yxatdan chiqariladi, kechikkan chiptalarni yuboruvchi o'z joyida bo'shatadi.

`ExecError` vazifa bekor qilish, vazifa panikasi, haydovchi yoʻqligi va haydovchi yopilishini ajratadi; `std` ostida `std::io::Error` ga, yalqin mashinada `hio_trait::IoError` ga aylantiriladi va aniq sabab asl tizim kodi maydonida kodlanadi; shu sababdan `JoinResultExt` bekor qilish va panikani hali ham ajratib ishlaydi. `TaskWakeRef` 8 baytli nol atomariy ushlab turishni, `TaskHdr` 56 baytli doimiylikni saqlaydi; ikkalasi ham kompilyatsiya davri `assert_size!` bilan mahkamlangan.

## Samaradorlik baholash tafsilotlari

${ ./bench/detail.md }
