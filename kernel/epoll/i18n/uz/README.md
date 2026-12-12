# hio_epoll

hio ish vaqti uchun Linux tayyorlik orqa qismi. U bitta `epoll` deskriptori asosida yagona yadroli hodisalar siklini ta'minlaydi, cross-thread uyg'otish, topologiya va soat, soket tayyorlik boshqaruvi, TCP, UDP, Unix soha soketlari, fayl amallari, signal kuzatuvi va `sendfile` orqali yuborish imkoniyatlarini taqdim etadi.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) crate'ni bevosita qo'llash mumkin, shuningdek avtomatik rejimda yadro `io_uring` ni qo'llab-quvmagan taqdorda (masalan, 5.1 versiyasidan past) yoki konteyner ruxsatlari cheklangan bo'lsa, shu crate'ga qaytish mumkin. Ikkalari ham yagona ochiqlangan tiplar va [hio_trait](https://docs.rs/hio_trait) haydovchi shartnomasini umumiy qilib ishlatadi, yuqori qatlam protokollari haqiqiy orqa qimni farq qilishi shart emas.

`epoll` oddiy fayllarni harakatlantira olmaydi, disk bilan bog'liq chaqirishlar zarur bo'lganda ishga tushiriladigan umumiy disk pool paravoniga yo'naltiriladi, tamomiy hodisalar uyg'otish orqali hodisalar sikliga qaytadi.

## Asosiy xususiyatlar

- Yagona deskriptorli hodisalar sikli: `epoll_create1` orqali sikl yaratiladi, `epoll_pwait2` nanosekundlik o'tish muddati bilan tayyorlikni yig'adi (eski yadrolarda millisekundlarga yaxlitlangan `epoll_wait` ga qaytadi), bitta aylanishda ko'p bo'lsa 128 ta hodisa, bo'sh qaytarilgandan so'ng 32 ta slot saqlanadi.
- Chet tetiklash: soket qabul qilinishda `EPOLLIN | EPOLLET | EPOLLRDHUP` o'qish qiziqishi bir marta ro'yxatga olinadi, o'qish tomoni cheti faqat haqiqiy holat o'zgarishlarini qaytaradi; `HIO_EPOLL_ET=0` sikl yaratishda tekis tetiklash rejimiga qaytish imkonini beradi. `EPOLLOUT` tekis tetiklashda qoladi va faqat yozuvchi to'xtab qolganda jihozlanadi, deyarli doimiy haqiqiy yozilish holati siklning uxlab qolishini oldini oladi. Har bir soket uchun yadro ro'yxatga olingan qiziqish naqshi yozib olinadi, faqat naqsh o'zgarganda `EPOLL_CTL_MOD` yuboriladi; o'zgartirish muvaffaqiyatsiz bo'lsa, keshlangan tayyorlik bitlari tozalansadi va xato keyingi kutishga topshiriladi, hech qachon tayyorlik deb qaralmaydi.
- O'qish tomonidagi tayyorlik keshi eshigi: bir o'qish bufer sig'imidan qisqa bo'lsa, soket bo'shatilgani isbotlanadi, darhol `RD_READY` / `RD_ASSUMED` tozalanadi, keyingi qabul `epoll_pwait2` da to'xtaydi; o'qish to'liq oynani to'lsa, kesh bitlari saqlanadi, chet tetiklovchi yadro bir xil o'qilish holati uchun qayta qaytarmaydi, kesh bitlari keyingi qabulning yadroga bevosita kirishini ta'minlaydi va doimiy to'xtab qolishdan qutqaradi. Nul bayt natija (qarshi taraf yarim yopish) ham kesh bitlarini saqlaydi, keyingi o'qishlar to'g'ridan-to'g'ri 0 qaytaradi. Modul hujjatlarida bu "bo'shatish `EAGAIN` gacha yoki to'liq oynani saqlash" invarianti aniq yozilgan.
- Tayyorlik keshi va avlod tekshiruvi: qo'l umumiy dvigatel [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) ning `Sock` ini o'rab oladi, bevosita `Rc<SockReady>` ni tutadi, issiq yo'lak kesh bitlarini o'qiydi, haydovchidan ijaraga olmaydi va jadvalni tekshirmaydi; `SockReadyTable` har bir slot uchun `ReadyKey` avlodini tekshiradi, kechikkan yadro hodisalari bo'shatilgan yoki qayta ishlatilgan slotlarni tutmaydi.
- Yarim yopish va muddati o'tgan xatolarni ajratish: `EPOLLRDHUP` `RD_EOF` deb belgilanadi, bu faqat qarshi taraf yozish tomonini yopgani bildiradi, yozish kutuvchilarini uyg'otmaydi; `WouldBlock` uchrashganda kesh bitlari va muddati o'tgan `RD_ERR` tozalanadi, hali mavjud xatolar keyingi `EPOLLERR` orqali xabar qilinadi.
- Signalsiz yuborish: `send` yo'li barchasida `MSG_NOSIGNAL` bilan birga keltiriladi, qarshi taraf reseti xato sifatida qaytadi, `SIGPIPE` hosil qilinmaydi.
- Soket shoshilinch poll: `DriverCfg.net_busy_poll_us` nol bo'lmasa, qabul qilingan soketlar (shu jumladan `sock_from_std_tcp` / `sock_from_std_udp`) bir marta `SO_BUSY_POLL` ni o'rnatadi va chaqiruvchi paravonning joriy yadrosi bo'yicha `SO_INCOMING_CPU` ni sozlaydi, shunda tarmoq stog'i ushbu soket uchun qabul qilish soft-interruptsini bir xil yadroda qoldiradi. Yadro ixtiyori birortasini qo'llab-quvmagan yoki rad etgan bo'lsa, faqat muqobil interrupt yo'li saqlanadi, qabul qilish hali ham muvaffaqiyatli bo'ladi.
- Cross-thread uyg'otish: `EpollWake` `eventfd` va umumiy `AwakeFlag` dan iborat. Maqsad sikli ishlashda faqat bayroq o'rnatiladi, maqsad uxlash arafasida hisoblagich yoziladi; sikl yopilgandan keyin uyg'otish bo'sh amal bo'ladi.
- Toza aylanishda nol ijarasi: signal qo'riqlash holati `EpollDriver` da keshlanadi, kuzatuv bo'lmasa butun aylanish signal holatidan ijaraga olmaydi; to'rtta paravon mahalliy kechiktirilgan bo'shatish navbati avval bo'shligini tekshiradi, bo'sh aylanishda zaif referens pasaytirilmasi ham qilinmaydi va navbat ijarasi olinmaydi.
- Avlodli slot jadvalini qayta ishlatish: katalog / jarayon / xom deskriptor kuzatuvi va montaj kuzatuvi slotlari [hio_slab](https://docs.rs/hio_slab) ning `GenSlab` orqali boshqariladi, indeks va avlod bo'yicha O(1) aniqliqda joylanadi, kechikkan yadro hodisalari bo'shatilgan yoki qayta ishlatilgan slotlarni tutmaydi.
- Umumiy poydevorni qayta ishlatish: [hio_posix](https://docs.rs/hio_posix) fayl paravonlari guri va soket yordamchilarini taqdim etadi, [hio_linux_sys](https://docs.rs/hio_linux_sys) topologiya, soat, signal dvigateli, to'plamli katalog skanirlash, jarayon hosil qilish, umumiy xotira, fayl kuzatuvi va xom deskriptor pollni taqdim etadi, ikkala Linux orqa qismi bir xil amalni qo'llaydi.
- Yadro ichida nol nusxalash: `fs` va `tcp` bir vaqtda yon bo'lganda `SendFileDriver` amalga oshiriladi, `libc::sendfile` orqali fayl oralig'i oqim soketiga yuboriladi, bitta chaqiruvda ko'p bo'lsa 1 MiB, yuborish buferi to'lganda yozilish tayyorligida to'xtab davom ettiriladi.
- Sinxron yemirish: `EpollSock` ning `Drop` chaqiruvchi paravonda bekhof qilib qiziqishni ro'yxatdan olib tashlaydi, slotni qaytaradi, deskriptorni yopadi va to'xtagan vazifalarni uyg'otadi; `EpollFile` `Rc<OwnedFd>` orqali deskriptorni baham ko'radi, davom etayotgan amallar har biri nusxasini tutadi, oxirgi egalovchi yopadi. Yuqori qatlam muqobil `sock_drop` / `file_drop` orqali qo'lni to'g'ridan-to'g'ri tashlaydi, yemirish vazifa yo'naltirmaydi.
- Ortoqonional xususiyat bo'limlari: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` har biri alohida eshiklanadi, kerak bo'lganda mos primitivlar qo'shiladi; Linux bo'lmagan maqsadlarda ham kompilyatsiya qilingan.

## Xususiyatlar eshiklari

| Xususiyat nomi     | Birga yonadi | Yangi qobiliyat                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Muqobil bo'sh xususiyat | Yo'q       | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                   |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, soket tayyorlik holati va `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | `TcpDriver` implementatsiyasi, vektor qabul-yuborish, moslashuvchan o'lchamlar sinfidagi ijaraga berilgan bloklar orqali boshqariladigan qabul qilingan paketlar                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | `UdpDriver` implementatsiyasi, 64 paketli partiya qabul-yuborish, ECN qabul-yuborish va bo'linib yuborish                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | `UdsDriver` implementatsiyasi, yo'l va abstrakt nomlash fazosidagi soketlar                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, umumiy [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) dvigateli                              |
| `ktls`     | `hio_linux_sys/ktls` | `tcp` birga yoqilganda `EpollSock` `AsKtlsFd` ni implementatsiya qiladi: `ktls_supported` tekshiruv natijalarini hisobot qiladi, `install_ktls` `install_ktls_stream` orqali qabul-yuborish kalitlarini o'rnatadi |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, signal darajasi hio_linux_sys ning `LinuxSignal`                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` va `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` va `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` va `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, katalog kuzatuv, jarayon tugashini kutish, xom deskriptor kutish va mount jadvali kuzatuv `EpollMountWatch`            |

`fs` va `tcp` bir vaqtda yon bo'lganda, `EpollDriver` qo'shimcha `SendFileDriver` ni amalga oshiradi.

## Fayl joylashuvi

- `src/lib.rs`: modul tashkiloti, xususiyat eshiklari va crate ildiz ochiqlangan eksportlar.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` hodisalar sikli, umumiy tayyorlik holati `ReactorInner`, yordamchi bo'shatish va `hio_slab::DeferQueue` kechiktirilgan navbat (yozish maroqi o'zgarishlari, soket/monitoring bo'shatish).
- `src/wake.rs`: `eventfd` va `AwakeFlag` dan iborat `EpollWake`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` amali, `NetDriver` / `NetStdDriver` umumiy dvigatelga yo'naltirish, shuningdek o'qish tomonidagi tayyorlik keshi eshigi (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` yo'naltirish va `StreamVecHost` ning `MSG_NOSIGNAL` bilan sochib yuborish.
- `src/udp.rs`: `UdpDriver` yo'naltirish va `UdpBatchHost` ning paketma-paket qaytish.
- `src/uds.rs`: `UdsDriver` yo'naltirish; yo'l va abstrakt nomlash fazosini umumiy dvigatel kodoirlaydi.
- `src/fs.rs`: shaffof `EpollFile` qo'li, `FsBlockHost` bog'lanish va `FsDriver` yo'naltirish; universal amallar `hio_fsblock::op` orqali taqdim etiladi.
- `src/fs_ext.rs`: `FsExtDriver`, sochib/ajratib o'qish-yozish, oralig' qulfalari, havolalar va vaqt mohlari.
- `src/fs_bulk.rs`: hio_linux_sys ning to'plamli katalog skanirlash va hajm ma'lumotlari so'rovlarni disk poolga yo'naltiradi.
- `src/signal.rs`: `SignalDriver`, hio_linux_sys ning jarayon darajasidagi signal ro'yxatidan foydalanadi.
- `src/watch.rs`: `WatchDriver` va `GenSlab` asosidagi token slot jadvali; katalog, jarayon yakun va xom deskriptor kutilishi.
- `src/mount.rs`: montaj jadvali kuzatuvi `EpollMountWatch` va `GenSlab` asosidagi kutilish slot jadvali.
- `src/proc.rs`: `ProcSpawnDriver`, hio_linux_sys ning jarayon hosil qilish amali bilan bog'lanadi.
- `src/shm.rs`: `ShmDriver` va `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, `libc::sendfile` orqali fayl oralig'ini ko'chiradi.
- `src/net_ext.rs`: `NetExtDriver` ning soket sozlash va xom qo'l eksporti.
- `src/uds_pass.rs`: ko'p deskriptor uzatish, `MAX_PASS_FD` va yuborish/qabul qilish yordamchilari umumiy dvigateldan olinadi.
- `src/tty.rs`: terminal xom rejim va o'lcham o'qish-yozish.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` va `epoll.rs` tayyorlik eshiklashi, slot jadvali va kechiktirilgan navbatni qamrab oladi; integratsion testlar `tests/` ildiz papkasida joylashgan.
- Topologiya va soat hio_linux_sys orqali taqdim etiladi, bu crate ularni qayta eksport qilmaydi.

## Foydalanish va interfeys

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Boshqa paravon EpollWake ni klonlab wake ni chaqirishi mumkin.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Asosiy haydovchi va cross-thread uyg'otish

- `EpollPlatform` `Platform` ni amalga oshiradi: `probe_topo` hio_linux_sys ning `LinuxTopo` si qaytaradi, `new_driver` joriy paravonga bog'langan `Rc<EpollDriver>` va cross-thread klonlanadigan `EpollWake` ni yaratadi. `EpollDriver::new` maxsus, konstruksiyalar barchasi ushbu kirish nuqtasi orqali amalga oshiriladi.
- `EpollDriver` `IoDriver` ni amalga oshiradi: `flush_submit` (tayyorlik modelida submit navbati yo'q, aylanishda qulflangan signal yetkazish sonini qaytaradi), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (`epoll` deskriptorini qaytaradi) va `local_wake`.
- `EpollDriver::cfg()` konstruksiyadagi `DriverCfg` ni qaytaradi; `register_aux_drain` zaif referens yordamchi bo'shatish iligini ro'yxatga oladi; `fs` yoqilganda, `fs_pool_started` va `fs_pool` mos ravishda ushbu siklning disk poolini hisobot va ishga tushiradi.
- `EpollWake` `RemoteWake` ni amalga oshiradi, `wake` ixtiyoriy paravonda chaqirilishi mumkin. Qo'l `new_driver` tomonidan yaratiladi, klon bir xil `eventfd` ni baham ko'radi; sikl yopilgandan keyin chaqirish bo'sh amalga aylanadi.
- `hio_posix::aux::AuxDrain::drain` aylanishda ishlangan bandlar sonini qaytaradi. `submit_wait` uxlashdan oldin va qaytgach ro'yxatlangan manbalarni bir martadan bo'shatadi, yadro paravonlari to'lgan bandlar taymer kutishini talab qilmaydi.

### Topologiya va soat

- hio_linux_sys ning `LinuxTopo` si `Topology` ni amalga oshiradi, ishlatilishga ruxs etilgan mantiqiy CPU larni o'qiydi va `pin_current`, `pin_verify` orqali yadroga bog'lashni taqdim etadi.
- hio_linux_sys ning `LinuxClock` i `Clock` ni amalga oshiradi, `now_ns` monoton soatni o'qiydi; `mono_now_ns` bir xil soatning nanosekundli timestampini qaytaradi.
- `platform::IS_NATIVE` joriy qurilishning Linux platformasi uchun yo'qligini ko'rsatadi.

### Soketlar va buferlar

`net` xususiyati yoni bo'lishi kerak.

- `UnboundSock` biror siklga qabul qilinmagan deskriptorni o'rab oladi, `AsRawFd` va `AsFd` ni amalga oshiradi, `domain`, `sock_type` orqali protokol oilasi va turini ko'rish mumkin, qiymat bo'yicha maqsad yadrosiga ko'chiriladi.
- `EpollSock` sikl tomonidan qabul qilingan soket, `raw_fd`, `domain`, `sock_type` va `AsRawFd` ni taqdim etadi. Ushbu tur cross-thread bo'lmaydi; yopilgandan keyin `raw_fd` `-1` qaytaradi.
- `EpollBufPool` va `EpollManagedBuf` [hio_buf](https://docs.rs/hio_buf) da mos ravishda `ManagedBufPool` va `ManagedBuf` tiplik aliaskalari, boshqa orqa qismlar bilan bir xil amalni baham ko'radi.
- `EpollDriver` `NetDriver` ni amalga oshiradi: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` va muqobil `sock_drop`; shuningdek `NetStdDriver` ni amalga oshiradi, `sock_from_std_tcp` va `sock_from_std_udp` ni taqdim etadi.
- Yangi deskriptorlar barchasi bloksiz va `FD_CLOEXEC` ga sozlanadi, `SockCfg` bo'yicha manzil qayta ishlatish, yuborish/qabul qilish buferlari va `IPV6_V6ONLY` kabi sozlamalar qo'llanadi.

### TCP va fayl yuborish

`tcp` xususiyati yoni bo'lishi kerak.

- `EpollDriver` `TcpDriver` ni amalga oshiradi: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` va `tcp_shutdown`.
- `tcp_connect_with` avval oddiy ulanishni yakunlaydi, keyin birinchi paketni yuboradi; asinxron ulanish yozilish tayyorligini signal sifatida oladi, `SO_ERROR` orqali muvaffaqiyat va rad etishni ajratadi.
- `tcp_recv_managed` faqat yadro tomonidan yetkazilgan o'qish tayyorligini qabul qiladi, har bir soket uchun 3 bitli moslashuvchan o'lcham sinfi (K1/K2/K4/K16/K64, boshlang'ich K4) bo'yicha pool blokini ijaraga oladi: blok sig'imi to'liq o'qilganda sinfni ko'taradi, uzluksiz qisqa o'qishlarda sinfni pasaytiradi, `EAGAIN` da sinfni saqlaydi. Issiq yo'lakda `FIONREAD` chaqirilmaydi va eskirgan chet uchun `MSG_PEEK` tekshiruvi talab qilinmaydi; `FIONREAD` faqat `NetExtDriver::sock_fionread` ochiqlangan qobiliyat so'rov interfeysi sifatida saqlanadi.
- Vektorli qabul `readv`, vektorli yuborish `MSG_NOSIGNAL` bilan `sendmsg` dan foydalanadi, 16 tadan kam `iovec` stackda joylashtiriladi, ortig'i heapga ko'chiriladi va `UIO_MAXIOV` bilan cheklanadi. `tcp_send_zc` `epoll` da nol nusxalash yo'liga ega emas, `tcp_send` bilan bir xil.
- `fs` va `tcp` bir vaqtda yon bo'lganda, `SendFileDriver::send_file_raw` `sendfile` orqali fayl oralig'ini ko'chiradi; siljish `i64` ifodalanish oralig'idan oshsa xato qaytariladi, uzunlik qolgan ifodalanish oralig'i bo'yicha kesiladi, nol uzunlikli so'rov to'g'ridan-to'g'ri qaytadi.
- `ktls` yoqilgandan so'ng, `EpollSock` ning `AsKtlsFd` implementatsiyasi `ktls_supported` orqali `probe_kernel_tls` ning keshlangan natijalarini hisobot qiladi, `install_ktls` `install_ktls_stream` orqali oqimsiz darajalarni rad etgach qabul-yuborish kalitlarini o'rnatadi; ushbu xususiyat o'chiq bo'lmasa `AsKtlsFd` bo'sh implementatsiya bo'ladi, imkoniyat bitlari yolg'on bo'ladi.

### UDP uzatish

`udp` xususiyati yoni bo'lishi kerak.

- `EpollDriver` `UdpDriver` ni implementatsiya qiladi: sinxron sozlash `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asinxron qabul-yuborish `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; bloksiz tezkor yo'l `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Bir to'plamda ko'p bo'lsa 64 ta datagram. To'plamli yuborish/qabul qilish avval bir `recvmmsg`, `sendmmsg` bilan butun to'plamni bajirmoqchi bo'ladi, yadro bu amallarni qo'llab-quvmagan bo'lsa paketma-paket `recvmsg`, `sendmsg` ga qaytadi.
- `set_gro` `UDP_GRO` ni o'rnatadi; `gso_max_seg` bir sinov o'rnatish orqali `UDP_SEGMENT` qo'llab-quvvatlashini aniqlaydi, manzil oilasiga ko'ra yuk cheklovi qaytaradi (IPv4 65507, IPv6 65487), aniqlash muvaffaqiyatsiz yoki reset muvaffaqiyatsiz bo'lsa 1 qaytaradi; `udp_send_gso` ko'p bo'lsa 64 ta segmentni bir `UDP_SEGMENT` bilan `sendmsg` ga birlashtiradi.
- Ulangan soketning manzil manzilini qabul qilish va `udp_connect` keshlangan qarshi taraf bilan tekshiriladi, to'plamli yuborish to'plamma-to'plam `getpeername` chaqirmaydi; manzil mos kelmasa ham `EISCONN` bilan rad etiladi.

### Unix soha soketlari

`uds` xususiyati yoni bo'lishi kerak.

- `EpollDriver` `UdsDriver` ni amalga oshiradi: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` va `uds_shutdown`, fayl tizimi yo'li va birinchi belgisi NUL bo'lgan abstrakt nomlarni qo'llab-quvvatlaydi.
- `uds_bind` `EADDRINUSE` uchrashganda avval yo'lni tekshiradi; faqat hali ham soket fayli bo'lib qolgan va ulanishni rad etgan eskirgan yozuvlar o'chirilib qayta uriladi, faol kuzatuvchilar va oddiy fayllar o'zgarmas qoldiriladi.

### Fayl amallari

`fs` xususiyati yoni bo'lishi kerak.

- `EpollFile` `raw_fd`, `AsRawFd` va `Debug` ni taqdim etadi. Yopilgandan keyin `raw_fd` `-1` qaytaradi.
- `EpollDriver` `FsDriver` ni amalga oshiradi: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, muqobil `file_drop`, shuningdek `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` `O_DIRECT` va keshni o'chirish ko'rsatmalarini qo'llab-quvvatlaydi; aniq o'rinlashtirilgan o'qish-yozish `pread` va `pwrite` dan foydalanadi, umumiy fayl kursorini siljitmaydi; `file_sync` ning `SyncMode::Data` va `Barrier` rejimlari `fdatasync` orqali, `Full` rejimi `fsync` orqali ishlaydi.
- `EpollDriver` `FsExtDriver` ni amalga oshiradi: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` va `fs_set_time`.

### Signal

`signal` xususiyati yoni bo'lishi kerak.

- `EpollDriver` `SignalDriver` ni amalga oshiradi, `Cap::signal` `POSIX_SUPPORTED` qiymatiga teng, shuningdek `signal_open`, `signal_next` va `signal_close` ni taqdim etadi; signal qo'li `hio_linux_sys::signal::LinuxSignal` hisoblanadi, `io_uring` orqa qismi bilan bir xil jarayon darajasidagi signal ro'yxati va qayta ishlovchini baham ko'radi.
- Qo'riqlash holati haydovchida keshlanadi, `signal_open` halqani true ga o'tkazadi, `signal_close` va siklni yopishda haqiqiy holatga ko'ra yangilanadi; kuzatuv bo'lmagan aylanishlarda signal holatidan ijaraga olinmaydi.

### Cross-platform qurilish

Non-Linux maqsadlarda crate asosiy qismi bo'sh, haydovchi, tarmoq, fayl va signal tiplari mavjud emas. Yuqori qatlam ishma yoki muhitlar shu sababli macOS, Windows kabi muhitlarda cross-platform kompilyatsiya va tekshiruvni yakunlashi mumkin.
