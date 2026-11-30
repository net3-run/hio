[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio runtimeining Linux orqasi, to'g'ridan-to'g'ri `io_uring` asl yadro interfeysi asosida amalga oshirilgan bo'lib, yadro bajarish aylanmasiga topologiya aniqlash, aralash uyg'otish, mustahamlashgan fayl slotlari, TCP, yadro TLS, UDP to'plamlash va segment birlashtirish, Unix domen soketlari hamda fayl asinxron primitivlarni taqdim etadi.

Komplekslash turlidagi yadro so'rovlari qaytarilguncha buffer va deskriptor holatini saqlab turadi, oddiy tizim potoklari esa hech qanday halqaga tegishli emas. `hio_linux` halqa namunasini, yo'ldagi slotlarni va buffer havuzini bitta ishchi yadrosiga mustahamlashtiradi, faqat potoklar orasida umumiy uyg'otish qo'li `LinuxWake` ni ulashadi; uyg'otish birinchi navbatda umumiy atom uyg'ongan bayroq orqali amalga oshadi, xuddi bir jarondagi ishchi yadro to'g'ridan-to'g'ri xabar halqasi orqali kompletsiya hodisalarini yetkazishi mumkin.

## Asosiy xususiyatlar

- Qoplamsiz yadro interfeysi: submit navbat bandlari, complete navbat bandlari va umumiy halqa boshi yadro ABI ga mos ravishda baytma-bayt xaritalanadi, kompilyatsiya davridagi o'lcham va offset da'voslari orqali tekshiriladi, uchinchi tomon qoplam kutubxonalari orqali o'tmaydi.
- Bosqichma-bosqich xususiyat muzolari: halqa tashkil etish yadro versiyasining qo'llab-quvvatlash darajasiga qarab `EINVAL` bayroqlarini ortga qaytaradi, operatsiya kodlarini aniqlash va halqa deskriptorlarini ro'yxatdan o'tkazish mumchin darajada yoqiladi, mavjud bo'lmaganda umumiy yo'lga qaytadi.
- Aralash inter-yadro uyg'otish: `LinuxWake` uyg'ongan bayroq, `eventfd` va maqsad halqa deskriptorini saqlaydi; maqsad yadro uxlamagan holda tizim chaqiruv ishlatilmaydi, ishchi yadrolar orasida `IORING_OP_MSG_RING` nol-handle yetkazish afzal ko'riladi, oddiy potoklar esa `eventfd` ga qaytadi.
- Asinxron bekor qilish va yetim qaytarish: `OpFuture` yo'ldagi holatda tashlanganda buffer egalligini slot kontekstiga o'tkazadi va asinxron bekor qilishni navbatiga qo'shadi, yadro kechikib qaytargach buffer, buffer halqasidan olingan blok yoki yangi qabul deskriptori bo'shatiladi.
- Yagona submit-wait: wake-polling va staged submit bitta `submit_and_wait(1, ...)` orqali kernelga kiradi; kutish raftari endi submit uchun qo'shimcha tizim chaqiruvini to'lamaydi.
- Vaqtinchalik buffer qayta ishlatish: qisqa yo'l ochish va kichik scatter-gather haydovchi ichidagi `ScratchPool` ni ulashadi; yo'l bufferi va `iovec` jadvali raftarlar bo'yicha qayta ishlatiladi, bo'sh holatda saqlash chegarasi bo'yicha sekinlashtirilgan tarqatish.
- Bir martalik slot qidiruv: completion event bitta `get_checked_mut` orqali generatsiyani tekshirib slotni oladi; ochilgan yoki muddati o'tgan yakuniy hodisalar to'g'ridan-to'g'ri tashlanadi, jadval qayta so'ralmaydi.
- Sinxron destruksiya: `LinuxFile` va `LinuxSock` yadro `Rc<OwnedFd>` ni ulashadi, yo'ldagi amallar har biri klonni ushlaydi; `Drop` default `file_drop` / `sock_drop` orqali chaqiruvchi thread'da bekor qilishga xavfsiz tarqatadi, vazifa navbatiga qo'shilmaydi.
- Shartli bo'sh tarqatish: `has_dirty_reclaim` faqat slab'da qayta tarqatish mumkin bo'lgan sahifa paydo bo'lganda, tarqatish hook ro'yxatga olinganda yoki vaqtinchalik buffer saqlash chegarasidan oshganda true qilinadi; bo'sh aylanish avarasi shuning uchun cheksiz bloklini ham bo'sh aylanmaydi.
- Perpendikulyar xususiyat bo'limlari: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` har biri mustaqil gate kompilyatsiya orqali boshqariladi; Linux bo'lmagan maqsadlar ham normal kompilyatsiya qilinishi mumkin, faqat `LinuxError` eksport qilinadi.

## Xususiyat gate'lari

| Xususiyat nomi          | Birga yoqiladigan                  | Yangi qobiliyatlar                                                                                                                                          |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Default bo'sh xususiyat | Yo'q                               | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                                        |
| `net`                   | Yo'q                               | Siyrak mustahamlashgan fayl slotlari jadvali, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                                 |
| `tcp`                   | `net`                              | `TcpDriver` implementatsiyasi, buffer halqasi orqali boshqariladigan paket qabuli (ichida `ENOBUFS` qayta to'ldirish) va `SEND_ZC` nol-copy yozish fallback |
| `ktls`                  | Yo'q (`tcp` ni birga yoqish kerak) | `SOL_TLS` / `TCP_ULP` kalip o'rnatish va `AsKtlsFd`                                                                                                         |
| `udp`                   | `net`                              | `UdpDriver` implementatsiyasi, 64 paket to'plam qabul-yuborish, GSO/GRO segment birlashtirish va bloksiz shafa tez yo'l                                     |
| `uds`                   | `net`                              | `UdsDriver` implementatsiyasi, `AF_UNIX` yo'l va abstrakt soketlar orqali asinxron ulanish qabul-yuborish                                                   |
| `fs`                    | Yo'q                               | `LinuxFile`, `FsDriver` aniq nuqta o'qish-yozish, `O_DIRECT`, `fsync`/`fdatasync`, oldindan ajratish va katalog boshqaruvi                                  |

`fs` va `tcp` ni birga yoqilganda, `LinuxDriver` qo'shimcha ravishda `SendFileDriver` ni implementatsiya qilib, conduit havuzi yordamida `splice` orqali fayldan soketga nol-copy transferni amalga oshiradi.

## Fayl tuzilishi

- `src/lib.rs`: modul tuzilishi, xususiyat gate'lari va crate ildizidagi ochiq eksport.
- `src/error.rs`: `LinuxError` va `io::Error` ga o'tkazish.
- `src/topo.rs`: `LinuxTopo` topologiya tahlili (cgroup/cpuset kvotalariga rioya) va `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` yadro strukturalari, konstantalar, `op_code` va tizim chaqiruv qoplami.
- `src/uring/ring.rs`: halqa xotira xaritalashi, submit va complete kursorlarini surish.
- `src/uring/mod.rs`: `LinuxPlatform` va `LinuxDriver` hodisa aylanmasi implementatsiyasi.
- `src/wake.rs`: atom uyg'ongan bayroq, `eventfd` va xabar halqasi orqali uyg'otish implementatsiyasi `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` bekor qilish va qaytarish holat mexanizmi hamda timeout primitivi.
- `src/net.rs`: siyrak mustahamlashgan fayl slotlari, `LinuxSock`, `UnboundSock`, `LinuxBufPool` va `NetDriver`.
- `src/bufring.rs`: yadro ro'yxatidan o'tgan buffer halqasi `PbufRing` va slotlarni qaytarib olish.
- `src/tcp.rs`: `TcpDriver`, vektor qabul-yuborish va `MSG_FASTOPEN` ulanish.
- `src/tcp_zc.rs`: boshqariladigan paket qabuli, buffer halqasi `ENOBUFS` o'zi tuzalishi va `SEND_ZC` nol-copy yuborish.
- `src/ktls.rs`: `SOL_TLS` kalip strukturalari va `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO boshqaruv xabarlarini kodlash-dekodlash va mavjud bo'lmagan yadro uchun avtomatik fallback.
- `src/uds.rs`: `UdsDriver` va yetim ulanish qabul deskriptorlarini qaytarib olish.
- `src/fs.rs`: `LinuxFile` va `FsDriver` to'liq asinxron fayl, katalog va sinkronizatsiya primitivlari.
- `src/splice.rs`: conduit havuzlash boshqaruvi va `SendFileDriver`.
- `examples/wake_cancel.rs`: potoklar orasida uyg'otish, asinxron nop va timeout buffer qaytarish demo.

## Ishlatish va interfeys

Quyida keltirilgan to'liq ishlatish mumkin bo'lgan misol `examples/wake_cancel.rs` ga mos keladi:

```rust
//! Hybrid wake, async no-op and buffer-returning timeout on one Linux loop.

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

  use hio_linux::LinuxPlatform;
  use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let (driver, wake) = LinuxPlatform::new_driver(&DriverCfg::new())?;

    // A plain operating-system thread owns no ring, so it raises the counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // The async no-op resolves through the same loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // The timeout keeps the buffer alive and hands it back on expiry.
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

### Asosiy driver va inter-yadro uyg'otish

- `LinuxPlatform` `Platform` ni implementatsiya qiladi, `new_driver` orqali joriy potokka bog'langan `Rc<LinuxDriver>` va potoklar orasida uzatiladigan `LinuxWake` ni yaratadi.
- `LinuxDriver` `IoDriver` ni amalga oshiradi (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), shuningdek `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` hamda holat kuzatuvi usullarini (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) taqdim etadi.
- `LinuxWake` `RemoteWake` ni implementatsiya qiladi, `wake` oddiy potoklar uchun mo'ljallangan, `wake_from_core` chaqiruvchi potok driverga ega bo'lganda xabar halqasi orqali to'g'ridan-to'g'ri yetkazishni afzal ko'radi.
- `op_code` ichki probe ishlatadigan `io_uring` operatsiya kodlari konstantalarini ochiq ko'rsatadi.

### Topologiya aniqlash va soat

- `LinuxTopo` `Topology` ni implementatsiya qiladi, tizim CPU, NUMA tugunlari, giperthrading guruhlari va cpuset/cgroup cheklovlarni o'qib, yadro affinlash bog'lashini taqdim etadi.
- `LinuxClock` `Clock` ni implementatsiya qiladi, `mono_now_ns` monoton nanosekund vaqt belgisini qaytaradi.
- `platform::IS_NATIVE` joriy build Linux platformasiga yo'naltirilganligini ko'rsatadi.

### Universal soket va mustahamlashgan fayl jadvali

`net` xususiyati yoqilishi shart.

- `UnboundSock` aniqli `io_uring` halqasiga bog'lanmagan asl soket deskriptorini qoplaydi (`AsRawFd` va `AsFd` ni implementatsiya qiladi, `domain` / `sock_type` orqali protocol familiya va turini ko'rish mumkin), `sock_adopt` orqali maqsad yadroga ko'chirilishi mumkin.
- `LinuxSock` ixtiyoriy mustahamlashgan fayl slot indeksi (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`) ni o'rnatgan bo'lib, egallik shakllanishda slotni avtomatik ro'yxatdan olib chiqadi va deskriptorni yopadi.
- `LinuxBufPool` va `LinuxManagedBuf` sahifa arena asosida boshqariladigan qabul bufferlarini taqdim etadi; yadro buffer halqasi ro'yxatidan o'tkazishni qo'llaydi (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` `NetDriver` ni amalga oshiradi (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, default `sock_drop`), shuningdek doimiy fayl jadvali kuzatuvi va polling interfeysini (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`) taqdim etadi.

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

- `fs` xususiyati yoqilganda `LinuxFile` (`raw_fd` va `AsRawFd`) eksport qilinadi, `LinuxDriver` `FsDriver` ni amalga oshiradi: `direct_supported` tekshiruvi, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` va `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` dan o'tadi), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, hamda `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `fs` va `tcp` ni birga yoqilganda, `LinuxDriver` `SendFileDriver::send_file_raw` ni implementatsiya qiladi, yadro ichidagi juft conduitlarni keshda saqlaydi va `splice` orqali fayl oralig'ini stream soketga asinxron ko'chiradi.

### Linux bo'lmagan cross-build

Linux bo'lmagan maqsadlarda driver, tarmoq va fayl turlari eksport qilinmaydi, faqat `LinuxError` va `From<LinuxError> for io::Error` saqlanadi, yuqori darajadagi workspace ni macOS, Windows va boshqa muhitlarda cross-platform kompilyatsiya va tekshiruvni amalga oshirishini kafolatlaydi.
