# hio_linux

hio runtime'ining Linux backendi, bir vaqtda `io_uring` tugash turlidagi va `epoll` tayyorlik turlidagi hodisa sikllarini taqdim etadi; bitta yadorda ishlaydigan ijro sikli uchun topologiya aniqlash, potoklararo uyg'otish, doimiy fayl o'rni, TCP, yadro TLS, UDP partiya qayta ishlash va bo'limlashuv jamlash, Unix soha soketlari hamda fayl asinxron primitivlarini taqdim etadi.

Bir release runtime muhiti asosida backendni avtomatik tanlaydi: yangi yadro `io_uring` dan foydalanadi, eski yadro yoki cheklangan konteynerlar `epoll` ga orqaga qaytadi. Ikkala sikl bir xil ochiq turlarni ulashadi; `LinuxDriver` va har bir handle kompilyatsiya davridagi backend enum'iga teng, protokoli qatlam real implementatsiyani anglash majburiyatiga ega emas.

Tugash turlidagi yadro so'rovlari qaytishgacha bufer va tavsif holatini ushlab turadi, oddiy tizim potoki esa hech qanday halqaga tegishli emas. `hio_linux` halqa instansiya, yo'lda bo'lgan slotlar va bufer havuzini bitta ish yadrosiga mahkamlaydi, faqat potoklararo uyg'otish handle `LinuxWake` ni ulashadi; uyg'otish birinchi navbatda umumiy atomik uyg'onish belgisi orqali amalga oshiriladi, bir jarayondagi ish yadrosi to'g'ridan-to'g'ri xabar halqasi orqali tugash hodisalarini yetkazadi.

## Asosiy xususiyatlar

- Ikkala backend avtomatik moslashuvi: `LinuxBackend` avtomatik, majburiy `io_uring` va majburiy `epoll` ni farqlaydi; avtomatik rejim aniqlash natijasini jarayon darajasidagi uch holatli keshga saqlaydi (noma'lum, mavjud, mavjud emas). Noma'lum bo'lganda avval `io_uring_disabled` ni tekshiradi, so'ng real halqa yaratadi; muvaffaqiyat mavjud deb, qobiliyatsizlik rad etish mavjud emas deb yoziladi; mavjud bo'lganda to'g'ridan-to'g'ri halqa yaratiladi, runtime'da bloklansa mavjud emas deb o'zgartiriladi; mavjud emas bo'lganda to'g'ridan-to'g'ri `epoll` ga o'tiladi. Vaqtinchalik resurs yetishmasligi faqat orqaga qaytish, keshni o'zgartirmaydi.
- Muvaffaqiyatsizlik darhol orqaga qaytish: `io_uring_setup` `ENOSYS`, `EPERM`, `EACCES` yoki `EINVAL` qaytarsa doimiy mavjud emas deb belgilanadi va `epoll` ga o'tiladi; `io_uring_disabled=2` tizimida aniqlash o'tkazilmaydi. Vaqtinchalik yetishmaslikdagi qolgan xatolar o'z holicha yuqoricha tashlatiladi va keshlanmaydi.
- Handlelar orasidagi backendlarda darhol xato: `epoll` sikli soket yoki faylni `io_uring` haydovchisiga topshirsangiz `InvalidInput` qaytadi, shu siklgan tegishli bo'lmagan deskriptorlarga tegilmaydi.
- Qoplamsiz yadro interfeysi: submit navbat bandlari, complete navbat bandlari va umumiy halqa boshi yadro ABI ga mos ravishda baytma-bayt xaritalanadi, kompilyatsiya davridagi o'lcham va offset da'voslari orqali tekshiriladi, uchinchi tomon qoplam kutubxonalari orqali o'tmaydi.
- Bosqichma-bosqich xususiyat muzolari: halqa tashkil etish yadro versiyasining qo'llab-quvvatlash darajasiga qarab `EINVAL` bayroqlarini ortga qaytaradi, operatsiya kodlarini aniqlash va halqa deskriptorlarini ro'yxatdan o'tkazish mumchin darajada yoqiladi, mavjud bo'lmaganda umumiy yo'lga qaytadi.
- Aralash inter-yadro uyg'otish: `LinuxWake` uyg'ongan bayroq, `eventfd` va maqsad halqa deskriptorini saqlaydi; maqsad yadro uxlamagan holda tizim chaqiruv ishlatilmaydi, ishchi yadrolar orasida `IORING_OP_MSG_RING` nol-handle yetkazish afzal ko'riladi, oddiy potoklar esa `eventfd` ga qaytadi.
- Asinxron bekor qilish va yetim qaytarish: `OpFuture` yo'ldagi holatda tashlanganda buffer egalligini slot kontekstiga o'tkazadi va asinxron bekor qilishni navbatiga qo'shadi, yadro kechikib qaytargach buffer, buffer halqasidan olingan blok yoki yangi qabul deskriptori bo'shatiladi.
- Yagona submit-wait: wake-polling va staged submit bitta `submit_and_wait(1, ...)` orqali kernelga kiradi; kutish raftari endi submit uchun qo'shimcha tizim chaqiruvini to'lamaydi.
- Vaqtinchalik buffer qayta ishlatish: qisqa yo'l ochish va kichik scatter-gather haydovchi ichidagi `ScratchPool` ni ulashadi; yo'l bufferi va `iovec` jadvali raftarlar bo'yicha qayta ishlatiladi, bo'sh holatda saqlash chegarasi bo'yicha sekinlashtirilgan tarqatish.
- Bir martalik slot qidiruv: completion event bitta `get_checked_mut` orqali generatsiyani tekshirib slotni oladi; ochilgan yoki muddati o'tgan yakuniy hodisalar to'g'ridan-to'g'ri tashlanadi, jadval qayta so'ralmaydi.
- Sinxron destruksiya: `LinuxFile` va `LinuxSock` yadro `Rc<OwnedFd>` ni ulashadi, yo'ldagi amallar har biri klonni ushlaydi; `Drop` default `file_drop` / `sock_drop` orqali chaqiruvchi thread'da bekor qilishga xavfsiz tarqatadi, vazifa navbatiga qo'shilmaydi.
- Shartli bo'sh tarqatish: `has_dirty_reclaim` faqat slab'da qayta tarqatish mumkin bo'lgan sahifa paydo bo'lganda, tarqatish hook ro'yxatga olinganda yoki vaqtinchalik buffer saqlash chegarasidan oshganda true qilinadi; bo'sh aylanish avarasi shuning uchun cheksiz bloklini ham bo'sh aylanmaydi.
- Ortogon xususiyat bo'limlari: `uring`, `poll` va `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` har biri mustaqil eshik kontrolli bilan kompilyatsiya qilinadi; Linux bo'lmagan maqsadlar bo'sh kutubxona sifatida kompilyatsiya qilinadi, bu yuqori darajadagi ish maydonining kross-platform tekshiruvini amalga oshirishini ta'minlaydi.
- Qattiq qism va muhit aniqlashi: `tune` moduli `topology/core_type` va `cpu_capacity` ni o'qib Perf/Eff yadrolarini farqlaydi (fayl yo'q yoki qiymat noma'lum bo'lsa barchasi Perf deb olinadi), ushbu jarayonning cgroup v2 `cpu.max` (yoki v1 `cpu,cpuacct` o'rnatishidagi `cpu.cfs_quota_us`) ajdod zanjiri orqali CPU kvotasini aniqlaydi, ACPI platforma darajasi yoki batareya holati asosida past quvvat rejimini aniqlaydi; `profile_env` natijalarni `ProfileEnv` ga yig'adi. `probe_eff_cpu_li` bir xoni aniqlash ichida energo samarali yadrolar ro'yxatini beradi, `confine_eff_cpu` bloklovchi worker'ni ushbu to'plamga cheklaydi, `bind_local_numa` birinchi ruxsat etilgan yadro uchun NUMA tuguni `MPOL_PREFERRED` ni o'rnatadi, topologiyaga ega bo'lgan chaqiruvchi to'g'ridan-to'g'ri `bind_local_numa_node` orqali tugunni ko'rsatadi; yadro qo'llab-quvvatlamasa, ruxsat yetarli bo'lmasa yoki tugun chegaradan tashqarida bo'lsa `false` qaytariladi va xato chiqmaydi.
- Umumiy Linux primitivlari: topologiya, soat, signal dvigateli, partiya katalog skanerlashi, jarayon hosil qilish, umumiy xotira, fayl kuzatuv va yadro TLS [hio_linux_sys](https://docs.rs/hio_linux_sys) da markazlashgan holda implementatsiya qilinadi, ushbu crate faqat shartnoma bog'lash va qayta eksportni bajaradi.

## Xususiyat gate'lari

| Xususiyat nomi | Birga yoqiladigan | Yangi qobiliyat |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Standart xususiyat | `uring`, `poll` | Ikkala backend ham tanlanadi |
| `uring` | Yo'q | `io_uring` tugash turlidagi sikl, xom halqa operatsiya kodi `op_code` |
| `poll` | `hio_epoll` | `epoll` tayyorlik turlidagi sikl |
| `net` | Yo'q | Ikkala backendda umumiy `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`; `io_uring` doimiy fayl o'rni jadvali |
| `tcp` | `net` | `TcpDriver`; `io_uring` bufer halqa boshqaruvidagi qabul qilish (`ENOBUFS` qayta to'ldirish bilan) va `SEND_ZC`, `epoll` tayyorlik haydovchisi orqali yuborish-qabul qilish |
| `ktls` | Yo'q | `SOL_TLS` / `TCP_ULP` kalib o'rnatish; `tcp` bilan birga yoqilganda `LinuxSock` `AsKtlsFd` ni implementatsiya qiladi |
| `udp` | `net` | `UdpDriver`, 64 paket partiya qabul-yuborish va bloklovmasi yo'q pulslash tez yo'li; `io_uring` da qo'shimcha GSO/GRO bo'limlashuv jamlash |
| `uds` | `net` | `UdsDriver` implementatsiyasi, `AF_UNIX` yo'l va abstrak soket asinxron ulanish-qabul-yuborish |
| `fs` | Yo'q | `LinuxFile`, `FsDriver` aniq nuqtadagi o'qish-yozish, `O_DIRECT`, `fsync`/`fdatasync`, oldindan ajratish va katalog boshqaruvi |
| `signal` | Yo'q | `SignalDriver`, `LinuxSignal`; ikkala backendda umumiy `sigaction` processor va uyg'otish deskriptor sloti |
| `shm` | Yo'q | `ShmDriver` va `LinuxShm` |
| `proc` | Yo'q | `ProcSpawnDriver`, `proc_spawn` va `proc_kill` |
| `tty` | Yo'q | `TtyDriver` va `LinuxRawGuard` |
| `watch` | Yo'q | `WatchDriver`, katalog kuzatuv, jarayon tugash kutishi va xom deskriptor kutishi |

Kamida `uring` yoki `poll` dan biri kerak, aks holda Linux maqsadi uchun kompilyatsiya muvaffaqiyatsiz bo'ladi. `fs` va `tcp` ni bir vaqtda yoqishda, `LinuxDriver` qo'shimcha `SendFileDriver` ni implementatsiya qiladi: `io_uring` pipe havuzi orqali `splice` ishlatadi, `epoll` `sendfile` dan foydalanadi.

## Fayl tuzilishi

Ushbu crate faqat backend tanlash va portativ handle qatlamini saqlaydi, ikkala hodisa siklining implementatsiyasi alohida backend crate'larda joylashgan.

- `src/lib.rs`: modul tuzilishi, xususiyat gate'lari va crate ildizidagi ochiq eksport.
- `src/tune.rs`: P/E yadro turlari va energo samarali yadrolar ro'yxati, cgroup CPU kvotasi, past quvvat holati va NUMA lokal bog'lash aniqlashi.
- `src/select/mod.rs`: `LinuxBackend` tanlash, bir martalik aniqlash, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` va har bir handle enum'lari uchun shartnoma forwardlash.
- `src/select/net.rs`: Ikkala backendda umumiy `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, shuningdek `LinuxSock` uchun `AsKtlsFd` kalib o'rnatish.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Har bir haydovchi shartnomasini joriy backend bo'yicha `io_uring` yoki `epoll` ga oldiradi.
- Topologiya, soat, signal dvigateli, partiya katalog skanerlashi, jarayon hosil qilish, umumiy xotira, fayl kuzatuv va yadro TLS hio_linux_sys tomonidan implementatsiya qilinadi, crate ildizi faqat `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` va kTLS interfeyslarini qayta eksport qiladi.
- `io_uring` tugash turlidagi implementatsiya (yadro ABI, halqa, bekor qilish, uyg'otish, soketlar, bufer halqasi va fayl primitivlari) [hio_uring](https://docs.rs/hio_uring) da joylashgan.
- `epoll` tayyorlik turlidagi implementatsiya [hio_epoll](https://docs.rs/hio_epoll) da joylashgan.
- `examples/wake_cancel.rs`: potoklar orasida uyg'otish, asinxron nop va timeout buffer qaytarish demo.

## Ishlatish va interfeys

Quyida keltirilgan to'liq ishlatish mumkin bo'lgan misol `examples/wake_cancel.rs` ga mos keladi:

```rust
//! Bitta Linux hodisa sikli ustida aralash uyg'otish, asinxron noop va muddati o'tgan bufer qaytarish.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// Ishlatish namoyishi.
  pub fn run() -> io::Result<()> {
    // Xom noop va muddat sloti faqat tugash turlidagi backendda mavjud.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Oddiy tizim potoki halqa ushlab turmaydi, shuning uchun faqat hodisa sonini oshiradi.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asinxron noop xuddi shu sikl orqali bajariladi.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Muddat bufer tirik qoldiradi, muddati o'tgach o'z holicha qaytariladi.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Backend tanlash

- `LinuxBackend::Auto` standart ravishda avtomatik aniqlaydi: muhit o'zgaruvchisi `HIO_LINUX_BACKEND` birinchi navbatda, so'ng `/proc/sys/kernel/io_uring_disabled` o'qiladi, oxirg'ida bitta real `io_uring_setup` orqali tasdiqlanadi; muvaffaqiyatli yaratilgan halqa to'g'ridan-to'g'ri ishga qo'yiladi, qo'shimcha aniqlash halqasi yaratilmaydi.
- `HIO_LINUX_BACKEND` `auto`, `uring`, `io_uring`, `epoll` va `poll` qiymatlarini qabul qiladi, boshqa qiymatlar uchun `InvalidInput` qaytariladi.
- `LinuxDriver::with_backend` orqali backendni aniq ko'rsatish mumkin; kompilyatsiya qilinmagan backend so'roviga `Unsupported` qaytariladi.
- `LinuxDriver::backend` haqiqatan ishlatilayotgan `IoUring` yoki `Epoll` ni qaytaradi.
- `LinuxPlatform::new_driver` `LinuxDriver::new` ga teng, avtomatik rejim ishlatiladi.

### Asosiy driver va inter-yadro uyg'otish

- `LinuxPlatform` `Platform` ni implementatsiya qiladi, `new_driver` orqali joriy potokka bog'langan `Rc<LinuxDriver>` va potoklar orasida uzatiladigan `LinuxWake` ni yaratadi.
- `LinuxDriver` `IoDriver` ni implementatsiya qiladi (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) va `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` hamda holat kuzatuv usullarini (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) taqdim etadi. `epoll` backendida xom halqa slotlari yo'q, shu kuzatuv usullari nol yoki `false` qaytaradi, yuborish usullari `Unsupported` qaytaradi.
- `LinuxWake` `RemoteWake` ni implementatsiya qiladi, `wake` oddiy potoklar uchun, `wake_from_core` chaqiruvchi potok haydovchini ushlab turib ikkala uch ham `io_uring` bo'lsa xabar halqasi orqali to'g'ridan-to'g'ri yetkazishga afzallik beradi, aks holda `eventfd` ga orqaga qaytadi.
- `op_code` ichki probe ishlatadigan `io_uring` operatsiya kodlari konstantalarini ochiq ko'rsatadi.

### Topologiya aniqlash va soat

- `LinuxTopo` `Topology` ni implementatsiya qiladi, tizim CPU, NUMA tugunlari, giperthrading guruhlari va cpuset/cgroup cheklovlarni o'qib, yadro affinlash bog'lashini taqdim etadi.
- `LinuxClock` `Clock` ni implementatsiya qiladi, `mono_now_ns` monoton nanosekund vaqt belgisini qaytaradi.
- `platform::IS_NATIVE` joriy build Linux platformasiga yo'naltirilganligini ko'rsatadi.

### Universal soket va mustahamlashgan fayl jadvali

`net` xususiyati yoqilishi shart.

- `UnboundSock` aniq hodisa sikliga bog'lanmagan quvvat soket deskriptorini o'raydi (`AsRawFd` va `AsFd` ni implementatsiya qiladi, `domain` / `sock_type` orqali protokoli oilasi va turini ko'rish mumkin), `sock_adopt` orqali maqsad yadrosiga ko'chirish mumkin.
- `LinuxSock` `io_uring` yoki `epoll` variantlaridan tashkil topadi, `raw_fd`, `domain`, `sock_type` va `detach_fd` ni taqdim etadi; `io_uring` varianti doimiy fayl o'rni indeksi `fixed_idx` ga ega, ega huquqini bekor qilganda slot avtomatik ro'yxatdan o'tkaziladi va deskriptor yopiladi.
- `LinuxBufPool` va `LinuxManagedBuf` sahifa arena boshqaruvi orqali qabul buferlarini taqdim etadi, kuzatuv: `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; `io_uring` varianti qo'shimcha `pbuf_active`, `enobuf_cnt` va to'g'ridan-to'g'ri `alloc` ga ega, `epoll` varianti yadro bit tavsiyalari orqali zaroratiga qarab ijaraga oladi.
- `LinuxDriver` ning ikkala backend ham `NetDriver` ni implementatsiya qiladi (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, standart `sock_drop`); doimiy fayl jadvali kuzatuvi (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll` ostida nol qaytaradi.

### TCP transfer va yadro shifrlash

- `tcp` xususiyati yoqilgach, `LinuxDriver` `TcpDriver` ni implementatsiya qiladi, `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO ulanishni qo'llaydi), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` va `tcp_shutdown` ni o'z ichiga oladi.
- `tcp` va `ktls` ni birga yoqilganda, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` konstantalar va `TlsCryptoInfo` seriya strukturalari eksport qilinadi, `LinuxSock` `AsKtlsFd` orqali yadroga qabul-yuborish kaliplarini kiritish implementatsiyasini taqdim etadi.

### UDP to'plamlash va segment birlashtirish

`udp` xususiyati yoqilishi shart.

- `LinuxDriver` `UdpDriver` ni implementatsiya qiladi, sinkron sozlamalar (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinxron yagona paket va to'plam qabul-yuborish (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) va bloksiz tez yo'l (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) ni o'z ichiga oladi.
- Yagona to'plam chegarasi 64 datagram, GSO yagona paket yuklama chegarasi protocol familiya bo'yicha IPv4 uchun 65507 bayt / native IPv6 uchun 65487 bayt gacha moslashadi (`gso_max_seg` probe muvaffaqiyatsiz yoki pasaytirilgandan so'ng 1 qaytaradi); yadro `UDP_SEGMENT` ni qo'llamasa yoki chegara oshib chiqish xatosi yuzaga kelsa, avtomatik bo'ladi yoki `sendmmsg` yo'liga o'tib yuboradi.

### Unix domen soketlari

`uds` xususiyati yoqilishi shart.

- `LinuxDriver` `UdsDriver` ni implementatsiya qiladi, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` va `uds_shutdown` ni taqdim etadi, yo'l va abstrakt namespace soketlarini qo'llaydi.

### Fayl operatsiyalari va nol-copy yuborish

- `fs` xususiyati yoqilgach `LinuxFile` (`raw_fd` va `AsRawFd`) eksport qilinadi, `LinuxDriver` `FsDriver` ni implementatsiya qiladi: `Cap::direct_io` haqiqiy bo'lganda, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring` da `SyncMode::Data` va `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` orqali, `epoll` da mos ravishda `fdatasync`, `SyncMode::Full` `fsync` orqali), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standart `file_drop`, shuningdek `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `fs` va `tcp` ni bir vaqtda yoqishda, `LinuxDriver` `SendFileDriver::send_file_raw` ni implementatsiya qiladi: `io_uring` yadro ichidagi jujli pipe'larni keshga oladi va `splice` orqali fayl oralig'ini oqim soketiga asinxron ko'chiradi, `epoll` xuddi shunday nol nusxalash yuborishni `sendfile(2)` orqali bajaradi.
- `io_uring` doimiy buferlarni qo'llab-quvvatlaydi: `register_buf_li` `IoSliceRaw` ro'yxati orqali `IORING_REGISTER_BUFFERS` ni ro'yxatga oladi, `file_read_fixed_at` va `file_write_fixed_at` slot indeksi bo'yicha `READ_FIXED` / `WRITE_FIXED` dan foydalanadi, har bir uzatishdagi sahifa qulflash xarajatini yo'qotadi; `unregister_buf_li` ro'yxatdan chiqaradi, haydovchi bekor qilinganda halqa yopilishidan oldin avtomatik ro'yxatdan chiqariladi.
- `register_buf_li` `unsafe` usul: ro'yxatga olish davomida bufer manzili va uzunligi faol bo'lishi shart, ozod qilish yoki qayta ajratish mumkin emas. `epoll` backendida doimiy bufer jadvali yo'q, ro'yxatga olish `Unsupported` qaytaradi, ro'yxatdan chiqarish bo'sh amaliyot.

### Linux bo'lmagan cross-build

Linux bo'lmagan maqsadlarda haydovchi, tarmoq va fayl turlari eksport qilinmaydi, crate tana qismi bo'sh, bu yuqori darajadagi ish maydoni macOS, Windows va boshqa muhitlarda kross-platform kompilyatsiya va tekshiruvni amalga oshirishini ta'minlaydi.
