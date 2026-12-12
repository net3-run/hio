# hio_linux_sys

hio runtime'ining Linux'ga maxsus tizim primitivlari asosi, `io_uring` yakunlash turidagi backend va `epoll` tayyorlik turidagi backend tomonidan birga ishlatiladi: topologiya aniqlash, monoton soat, yadro TLS, katalogni massaviy skanerlash, jarayon yuritish, anonim umumiy xotira, signal dvigateli, hamda `inotify` va `pidfd` asosidagi fayl va jarayon kuzatuvi.

Ikkita Linux backend'ning yakunlash mexanizmi turlicha, lekin ostidagi tizim chaqirilishlari deyarli bir xil. Shu primitivlarni bir joyga to'plab, backend'da faqat voqea sikli va shartnoma bog'lanishlari saqlanadi, yadro farqlari `cfg` va xususiyat eshikchalari orqali ifodalanadi.

## Asosiy xususiyatlar

- Topologiya bir o'qishda to'liq o'qiladi: `probe_cpu_li` faqat yadro hisobotidagi yaqinlik maskasini va sysfs xususiyatlarini o'qiydi, konteyner cpuset va `taskset` cheklovlari tabiiy ravishda amalga kiradi; kichik va katta yadro, NUMA tugi va SMT xuddi yadro guruhi birga tahlil qilinadi, `LinuxTopo` va `LinuxClock` to'g'ridan-to'g'ri `Topology` va `Clock` ni amalga oshiradi.
- Yadroga bog'lash va soat ajratilgan: `pin_current` yaqinlik maskasini va xotira strategiyasini sozlaydi, `confine_current` potokni bir guruh CPU'da cheklaydi va jadval elastikligini saqlaydi, `pin_verify` joriy potok faqat maqsadli CPU'ga bog'langanini tekshiradi, `mono_now_ns` `CLOCK_MONOTONIC` nanosoni o'qiydi.
- Yadro TLS yadro ABI'ni o'z holida aks ettiradi: `TlsCryptoInfo` va uch xil yozuv kalit strukturasi `linux/tls.h` ga muvofiq baytma-bayt joylashgan, o'lcham, tekislanish va siljish kompilyatsiya davridagi da'vollar bilan tekshiriladi, kalit baytlari destruksiya paytida volatile yozuv orqali tozalantiriladi. `probe_kernel_tls` jarayon ichida bir marta aniqlash natijasini keshlaydi; kalit o'rnatilgach `TLS_TX_ZEROCOPY_RO` (5.19+) va `TLS_RX_EXPECT_NO_PAD` (6.0+) imkonini bera oladigan darajada ochiladi, eski yadrolardano rad etish o'rnatishga ta'sir qilmaydi.
- Jarayon darajadagi signal dvigateli: `sigaction` qayta ishlovchisi faqat qulflamas avlod hisoblagichini oshiradi va ro'yxatga olingan uyg'otish deskriptoriga yozadi; `LinuxSignalState` avlodga ko'ra yetkazishni kutilayotgan bitga yopib qo'yadi, `0 -> 1` o'rnatish va `1 -> 0` tiklash bir jarayon qonuniyati bilan baham ko'radi.
- Bitta yo'lda katalog skanerlash: `read_dir_bulk` bir katalog deskriptorida `getdents64` ni siklga kiritadi, har bir yozuv uchun xuddi shu deskriptordagi `statx` orqali metadateni to'ldiradi, eski yadro `fstatat` ga qaytadi; `volume_info` `statfs` va `FS_IOC_GETFLAGS` orqali hajm va katta-kichik harflar birikkanligini aniqlaydi.
- Poygali emas jarayon yuritish: yo'l qidiruv, muhit birlashtirish, parametr kodlash, meros qilingan deskriptorlarni tekshirish va standart oqim ulashlari hammasi `fork` dan oldin bajariladi; farzand jarayon faqat asinxron signal xavfsiz tizim chaqirilishlaridan foydalanadi, `execve` muvaffaqiyatsizligi close-on-exec xatolik kanali orqali qaytariladi va farzand jarayon yig'iladi.
- Muhrlangan anonim umumiy xotira: `shm_create` `memfd_create` orqali ajratadi va `F_SEAL_SHRINK` bilan muhrlaydi, `/dev/shm` nom to'qnashuvi va qulash qoldiqlaridan saqlanadi; `shm_from_raw` egallikka o'tishdan oldin deskriptor yaroqliligini aniqlaydi.
- Bitta deskriptor kuzatuvi: `LinuxDirWatch` faqat bitta bloklamas `inotify` deskriptorini va bir yadro watch identifikatorini ushlab turadi, voqea nomlari xom baytlar bo'yicha tahlil qilinadi; `open_pidfd` va `reap_pidfd` `pidfd` orqali farzand jarayon chiqishini kutadi, eski yadro `waitpid` ga qaytadi.

## Xususiyat eshikchalari

| Xususiyat nomi    | Birga ochiladigan         | Yangi qobiliyatlar                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Kiritilgan bo'sh xususiyat | Yo'q              | `LinuxSysError`, `topo` moduli (topologiya, yadroga bog'lash, monoton soat)                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Yo'q               | Bo'sh xususiyat; `SOL_TLS`, `TCP_ULP`, `TLS_*` doimiy qiymatlar, yozuv kalit strukturasi va `install_ktls_key` Linux'da har doim kompilyatsiya qilinadi |
| `proc`    | Yo'q               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Yo'q               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` va qayta eksport qilingan `POSIX_SUPPORTED`                                |
| `watch`   | Yo'q               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Linux bo'lmagan maqsadlar uchun faqat xato moduli va `LinuxSysError` kompilyatsiya qilinadi, qolgan modullarning barchasi `cfg` orqali chiqarib tashlanadi, crate hali ham odatiy quriladi, butun ish sohasi bo'yicha kesim tekshiruvi oson.

## Fayl joylashuvi

- `src/lib.rs`: modul tashkiloti va xususiyat eshikchalari.
- `src/error.rs`: `LinuxSysError` va `IoError` ga o'tkazish.
- `src/topo.rs`: yaqinlik maskasi, sysfs katta-kichik yadro va NUMA tahlili, yadroga bog'lash, `parse_cpu_list`, joriy CPU, `LinuxTopo`, `LinuxClock` va `mono_now_ns`.
- `src/eventfd.rs`: ikkala Linux backend uchun umumiy uyg'otish hisoblagichini yaratish va bo'shatish.
- `src/volume.rs`: hajm blok geometriyasi va katta-kichik harflar birikkanligi aniqlash, massaviy katalog skanerlash va montaj snapshot'lar uchun umumiy.
- `src/ktls.rs`: yadro TLS doimiy qiymatlari, yozuv kalit strukturasi, `probe_kernel_tls` va `install_ktls_key` (Linux'da har doim kompilyatsiya qilinadi, `ktls` xususiyati bog'liqlik diagrammasi perpendikulyarligini saqlash uchun bo'sh qoldiriladi).
- `src/signal.rs`: `sigaction` qayta ishlovchisi, uyg'otish deskriptor sloti, jarayon darajasidagi reyestri va signal qo'lli (`signal` xususiyati).
- `src/fs_bulk.rs`: `getdents64` massaviy skanerlash va `statx` metadateni (`fs` xususiyati).
- `src/proc.rs`: poygali emas `fork`/`execve` yuritish, deskriptor oq ro'yxati va signal yetkazish (`proc` xususiyati).
- `src/shm.rs`: `memfd` muhrlangan umumiy xotirani ajratish, import qilish va xaritalash (`shm` xususiyati).
- `src/watch.rs`: `inotify` katalogini kuzatish, `pidfd` jarayonining chiqishini kutish va raw deskriptorlarni polling qilish maskasi (`watch` xususiyati); `drive_dir_watch`, `wait_proc_exit` va `wait_raw_fd` ikkita Linux backendida qolgan kutish jarayonidagi yagona farqlarni jamlaydi.
- `src/mount.rs`: `/proc/self/mountinfo` snapshoti, saralangan farqlar va montaj kuzatuvi (`watch` xususiyati).

## Ishlatish va interfeys

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Faqat yadro yaqinlik maskasi ruxsat etgan mantiqiy yadro qaytaradi, konteyner cpuset va taskset tabiiy ravishda amalga kiradi.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Joriy potokni bog'laydi va o'qib chiqish orqali tekshiradi.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monoton nanosekund soat, boshlanish nuqtasi ixtiyoriy, faqat xuddi shu soat o'qimlari bilan taqqoslanishi mumkin.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologiya va soat

`probe_cpu_li` ruxsat etgan mantiqiy yadro qaytaradi; `LinuxTopo` va `LinuxClock` mos ravishda `Topology` va `Clock` ni amalga oshiradi. `pin_current` potokni bog'laydi, `confine_current` potokni bir guruh yadroda cheklaydi va jadval elastikligini saqlaydi, `pin_verify` o'qib chiqish orqali tekshiradi.

### Yadro TLS

`TlsCryptoInfo` va yuborish/qabul qilish yozuv kalitlari `linux/tls.h` joylashuviga muvofiq, `probe_kernel_tls` bir marta aniqlash natijasini keshlaydi, `install_ktls_key` soketda kalitni o'rnatadi.

### Katalog va jarayon kuzatuvi

`LinuxDirWatch::open` `inotify` kuzatuvini yaratadi, `drain_event_li` xom baytlar bo'yicha voqealarni tahlil qiladi; `open_pidfd` va `reap_pidfd` farzand jarayon chiqishini kutadi, eski yadro `waitpid` ga qaytadi.

### Umumiy xotira

`shm_create` `memfd_create` orqali ajratadi va `F_SEAL_SHRINK` bilan muhrlaydi, `shm_from_raw` deskriptorga o'tishdan oldin yaroqliligini tekshiradi.
