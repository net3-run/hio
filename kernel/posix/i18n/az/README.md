# hio_posix

hio runtime-ın POSIX ümumi təməli, Linux və macOS backendlərinin ortaq adi Unix qabiliyyətlərini əhatə edir: sistem çağırışlarının təkrarlanması, socket ünvanları və parametrləri, Unix domeni socketləri, fayl sistemi çağırışları və siqnal xəritəməsi. Linux-a xas topologiya kəşfiyyatı, siqnal mühərriki, partlayış kataloq skanlaması, proses yaradılması və fayl monitorinqi [hio_linux_sys](https://docs.rs/hio_linux_sys) tərəfindən təmin edilir; ortaq yaddaş xəritələməsi və alt proses mühit kodlaşdırmasının portativ hissəsi burada saxlanılır; bloklama fayl hovuzu və ümumi fayl müqaviləsi [hio_fsblock](https://docs.rs/hio_fsblock) tərəfindən təmin edilir.

İki sistem backendinin hazırlıq dövrü fərqlidir, lakin əsas sistem çağırışları demək olar ki, eynidir. Bu kodları bir yerdə saxlamaqla backendlər yalnız öz tamamlanma mexanizmlərini saxlayırlar, kernel uyğunluq fərqləri `cfg` şaxələri ilə mərkəzləşdirilmiş şəkildə ifadə olunur.

## Əsas xüsusiyyətlər

- Bir dəfə kodlanmış socket ünvanı: `SockAddrBuf` həm Linux-un sabit uzunluq ünvanlarını, həm də Darwin-in `sin_len` önbəndini dəstəkləyir; bind, connect, accept və ad sorğuları ortaq istifadə olunur.
- Üç Unix domeni socket nüsxəsinin ləğvi: `SockAddrUn`, `bind_fd`, `reclaim_stale` fayl yolları, Linux abstrakt ad sahəsi və qalıq socket axtarışını bərkidilmiş şəkildə işləyir.
- Bərkidilmiş siqnal xəritəməsi: POSIX siqnal nömrələri ilə `SignalKind` arasında çevirmə yalnız bir yerdə saxlanılır. Linux-un `sigaction` prosessoru, oyanma deskriptor slotları və proses səviyyəli qeydiyyat hio_linux_sys-da daşınır; macOS `kqueue` öz quraşdırma və ötürmə mexanizmlərini saxlayır.
- Portativ ortaq yaddaş: `PosixShm` `MAP_SHARED` xəritələməsi, dəstək obyektinin uzunluq yoxlaması, deskriptor qeydiyyatı və sərbəst buraxılmasını bərkidilmiş şəkildə işləyir; yaradma üsulu hələ də hər backend tərəfindən təmin edilir.
- Alt proses təməli: `encode_env_pair` / `build_envp` fork və ya `posix_spawn`-dan əvvəl mühit kodlaşdırmasını tamamlayır, `proc_kill` standart siqnalları bərkidilmiş şəkildə göndərir.
- Zəif hook qeydiyyatı: `AuxList` [hio_slab](https://docs.rs/hio_slab)-ın `WeakHookList`-indən istifadə edərək boşaltma hook-larını saxlayır, hər turda canlı hook-ları `Rc`-ə yüksəldərək çağıran tərəfə verir; callback-lər istifleme bitdikdən sonra icra olunur, dövriyəyə yenidən giriş mümkündür, ölü hook-lar eyni boşaltma zamanı kəsilir.

## Xüsusiyyət qapıları

| Xüsusiyyət adı | Birgə aktivləşdirmə | Yeni qabiliyyətlər                                                                   |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Default boş xüsusiyyət   | Yox       | `retry_eintr`、`AuxDrain`、`AuxList`、`check_raw_fd`、`set_cloexec`        |
| `net`        | Yox       | `SockAddrBuf`、`sock_name`、tam ədəd socket parametrləri, bloklamadan azad konfiqurasiya, dinləmə köməkçiləri və açıq `sock_fionread` |
| `tcp`        | `net`    | `iov_dst` və `class_for_hint`                                              |
| `udp`        | `net`    | Datagram axın sinifləri qəbul parametrləri                                                     |
| `uds`        | `net`    | `SockAddrUn`、`open_unix`、`bind_fd`、`reclaim_stale`                      |
| `fs`         | Yox       | POSIX açma/sinkronlaşdırma/önçədən ayırma/tövsiyə/diapazon qublağı/keçid köməkçiləri                                |
| `signal`     | Yox       | `POSIX_SUPPORTED`、`kind_to_sig`、`sig_to_kind`                            |
| `shm`        | Yox       | `PosixShm`、`check_shm_len`、`map_shared_fd`、`shm_from_raw_fd`             |
| `proc`       | Yox       | `encode_env_pair`、`build_envp`、`proc_kill`                               |

Unix-dan başqa hədəflərdə heç bir modul tərcümə olunmur, crate normal şəkildə quraşdırıla bilər, bu da bütün workspace üçün dilim yoxlaması əlverişli edir.

## Fayl düzilişi

- `src/lib.rs`: modul quruluşu və xüsusiyyət qapıları.
- `src/err.rs`: xəta tutma, siqnal kəsilməsi təkrarlanması və keçid argumenti quruluşu.
- `src/aux.rs`: köməkçi tamamlanma hook qeydiyyatı `AuxList` (əsası `hio_slab::WeakHookList`) və oyanma siyahısının geri qaytarılması.
- `src/guard.rs`: xam deskriptor köməkçiləri `check_raw_fd` və `set_cloexec`.
- `src/net.rs`: socket ünvanları, ad sorğuları, tam ədəd parametrlər və göndəriş/qəbula ölçü dərəcələndirməsi.
- `src/uds.rs`: Unix domeni socket ünvanları, açma, bağlama və qalıq fayl geri qaytarılması.
- `src/fs.rs`: POSIX fayl və kataloq sistem çağırışları köməkçiləri.
- `src/signal.rs`: POSIX siqnal nömrələri və siqnal növü xəritəməsi, bütün backendlər və hio_linux_sys üçün ortaq istifadə.
- `src/shm.rs`: `MAP_SHARED` xəritələməsi və ortaq yaddaş deskriptorlarının qeydiyyatı.
- `src/proc.rs`: alt proses mühit kodlaşdırması və siqnal göndərməsi.

## İstifadə və interfeys

Aşağıdakı nümunə üçün `net` xüsusiyyəti aktiv olmalıdır:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // IPv4 və IPv6 ünvanlarını bir dəfə kodla, bind, connect, accept eyni buferi ortaq istifadə edir.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Sistem çağırışları siqnal ilə kəsildikdə təkrarla, digər xətlər olduğu kimi qaytarılır.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Bağlanmış deskriptorları rədd et, -1-in kernelə ötürülməsinə mane ol.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Socket ünvanları

`SockAddrBuf` həm Linux-un sabit uzunluq ünvanlarını, həm də Darwin-in `sin_len` önbəndini eyni vaxtda əhatə edir; `from_addr`, `as_ptr`, `addr_len` və `to_addr` bind, connect, accept və ad sorğularını örtür.

### Sistem çağırışlarının təkrarlanması

`retry_eintr` `EINTR` qaytarıldığında closure-u yenidən işlədir, `retry_eintr_size` `isize` qaytaran sistem çağırışlarını işləyir; digər xətlər dərhal `IoError` kimi qaytarılır, `interrupted` və `would_block` təkrarlama ilə hazırlığı fərqləndirmək üçün istifadə olunur.

### Deskriptor köməkçiləri

`check_raw_fd` kernelə ötürülməzdən əvvəl bağlanmış deskriptorları rədd edir, `set_cloexec` deskriptoru bağlananda sərbəst buraxma kimi işarə edir.

### Zəif hook qeydiyyatı

`AuxList` `Weak<dyn AuxDrain>` vasitəsilə boşaltma hook-larını qeydiyyatdan keçirir, `register` əlavə edir, `reclaim_idle` tutum əsasınca ölü elementləri kəsir, `has_idle_capacity` hadisə dövrünün boşaltma tələb edib-etməməsini müəyyən etməsinə xidmət edir.
