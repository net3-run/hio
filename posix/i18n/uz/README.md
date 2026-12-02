# hio_posix

hio runtime POSIX umumiy asosi — Linux va macOS orqa qismlari o'rtasidagi umumiy Unix qobiliyatlarni o'z ichiga oladi: tizim chaqiriqlarini takrorlash, soket manzillari va parametrlari, Unix domen soketlari, fayl tizimi chaqiriqlari va signal xaritalash. Linux'ga xos topologiya aniqlash, signal dvigateli, jihatlangan katalog skanerlash, jarayon hosil qilish va fayl kuzatish [hio_linux_sys](https://docs.rs/hio_linux_sys) tomonidan ta'minlanadi; umumlashtirilgan xotira xaritasi va bola jarayon muhit kodlashining ko'chiriladigan qismi shu yerda qoladi; bloklanadigan fayl puuli va umumiy fayl shartnomasi [hio_fsblock](https://docs.rs/hio_fsblock) tomonidan ta'minlanadi.

Ikki tizim orqa qismining tayyorlik sikllari turlicha bo'lsa-da, pastki tizim chaqiriqlari deyarli bir xil. Ushbu kodlar bitta joyda jamlanadi; har bir orqa qism faqat o'z tugash mexanizmini saqlab qoladi, yadro moslashidagi farqlar esa `cfg` tarmoqlari orqali markazlashtirib ifodalangan.

## Asosiy xususiyatlar

- Soket manzilini bitta marta kodlash: `SockAddrBuf` Linuxning o'lchami berilgan manzillari hamda Darvin `sin_len` old qismini bir vaqtda qo'llab-quvvatlaydi; bind, connect, accept va nom so'rovlari uchta ham bir xil bug'ishdan foydalanadi.
- Unix domen soketlarining uch nusxasini yo'q qilish: `SockAddrUn`, `bind_fd`, `reclaim_stale` fayl yo'li, Linux abstrakt nomlash katalozi va qoldiq soketlarni aniqlashni bitta joyda ishlaydi.
- Bir xil signal xaritalash: POSIX signal raqamlari va `SignalKind` o'rtasidagi konversiya faqat bitta nusxada saqlanadi. Linux `sigaction` ishlovchi, uyg'otish deskriptor joyi va jarayon darajadagi ro'yxatdan o'tish hio_linux_sys da; macOS `kqueue` o'z o'rnatish va uzatish mexanizmini saqlab qoladi.
- Ko'chiriladigan umumlashgan xotira: `PosixShm` `MAP_SHARED` xaritasi, zaxira obyekt uzunligini tekshirish, deskriptorlarni qabul qilish va chiqarishni bitta joyda amalga oshiradi; yaratish usuli har bir orqa qism tomonidan ta'minlanadi.
- Bola jarayon asosi: `encode_env_pair` / `build_envp` fork yoki `posix_spawn` dan oldin muhit kodlashni yakunlaydi; `proc_kill` standart signal yetkazishni bitta joyda amalga oshiradi.
- Zaif huk ro'yxati: `AuxList` [hio_slab](https://docs.rs/hio_slab) ning `WeakHookList` yordamida tozalash hukkalarini saqlaydi; har siklda jonli hukkani `Rc` ga o'tkazib chaqiruvchiga topshiradi; qaytmani qabul qilish ishlash tugashidan keyin bajariladi va qayta kirishlik sikliga ega; o'lgan hukkalar bir xil tozalashda olib tashlanadi.

## Xususiyatlar boshqaruvi

| Xususiyat nomi | Birga yoqiladigan | Yangi qobiliyat |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Standart (xususiyatlar yo'q) | Yo'q | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec` |
| `net` | Yo'q | `SockAddrBuf`, `sock_name`, butun sonli soket parametrlari, nobloklanadigan sozlamalar, dinimchilar va aniq `sock_fionread` |
| `tcp` | `net` | `iov_dst` va `class_for_hint` |
| `udp` | `net` | Paket oqimi sinif qabul parametri |
| `uds` | `net` | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale` |
| `fs` | Yo'q | POSIX ochish/sinxronlash/oldindan ajratish/taklif/interval qulflari/yordamchi aloqa |
| `signal` | Yo'q | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind` |
| `shm` | Yo'q | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd` |
| `proc` | Yo'q | `encode_env_pair`, `build_envp`, `proc_kill` |

No' Unix maqsadlar uchun hech qanday modul kompilyatsiya qilinmaydi; crate normal qurilishni davom ettiradi, butun ish maydoni uchun qirqish tekshiruvi osonlashadi.

## Fayllar joylashuvi

- `src/lib.rs`: Modul tashkili va xususiyatlar boshqaruvi.
- `src/err.rs`: Xatolik qabuli, signal uzilishini takrorlash va noto'g'ri argumentlarni tuzish.
- `src/aux.rs`: Yordamchi tugash huk ro'yxati `AuxList` (pastki qatlam `hio_slab::WeakHookList`) va uyg'otish ro'yxatini to'plash.
- `src/guard.rs`: Xom deskriptor yordamchi `check_raw_fd` va `set_cloexec`.
- `src/net.rs`: Soket manzillari, nom so'rovi, butun sonli parametrlar va yuborish/olish o'lchamini siniflash.
- `src/uds.rs`: Unix domen soket manzillari, ochish, bog'lash va qoldiq fayllarni to'plash.
- `src/fs.rs`: POSIX fayl va katalog tizim chaqiriqlari yordamchi.
- `src/signal.rs`: POSIX signal raqamlari va signal turlarini xaritalash; har bir orqa qism va hio_linux_sys uchun umumiy.
- `src/shm.rs`: `MAP_SHARED` xaritasi va umumlashgan xotira deskriptorlarini qabul qilish.
- `src/proc.rs`: Bola jarayon muhit kodlashi va signal yetkazish.

## Ishlatish va interfeys

Quyidagi misol uchun `net` xususiyati yoqilishi kerak:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // IPv4 va IPv6 manzillarni bitta marta kodlash; bind, connect, accept bitta bug'ishdan foydalanadi.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Tizim chaqiriqi signal tomonidan uzilsa, takrorlanadi; boshqa xatolar o'z holatida qaytariladi.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Yopilgan deskriptorlarni rad etadi, -1 ni yadroga topshirishdan ehtiyotlanadi.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Soket manzillari

`SockAddrBuf` Linuxning o'lchami berilgan manzillari hamda Darvin `sin_len` old qismini bir vaqtda sig'diradi; `from_addr`, `as_ptr`, `addr_len` va `to_addr` bind, connect, accept va nom so'rovlarini qamrab oladi.

### Tizim chaqiriqlarini takrorlash

`retry_eintr` `EINTR` qaytarsa, funksiyani qayta ishlaydi; `retry_eintr_size` `isize` qaytaruvchi tizim chaqiriqlarini qamrab oladi; boshqa xatolar darhol `IoError` sifatida qaytariladi; `interrupted` va `would_block` takrorlash va tayyorlikni farqlash uchun ishlatiladi.

### Deskriptor yordamchi

`check_raw_fd` yadroga topshirishdan oldin yopilgan deskriptorlarni rad etadi; `set_cloexec` deskriptorni yopilganda avtomatik chiqariladigan deb belgilaydi.

### Zaif huk ro'yxati

`AuxList` `Weak<dyn AuxDrain>` yordamida tozalash hukkalarini ro'yxatdan o'tkazadi; `register` qo'shadi; `reclaim_idle` sig'im bo'yicha o'lganlarni olib tashlaydi; `has_idle_capacity` hodisa sikli tozalash kerakligini aniqlash uchun ishlatiladi.
