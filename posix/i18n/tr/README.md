# hio_posix

hio çalışma zamanının POSIX ortak tabanı, Linux ve macOS geri uçlarında paylaşılan standart Unix yetkinliklerini toplar: sistem çağrısı yeniden denemesi, soket adresleri ve seçenekleri, Unix domain soketleri, dosya sistemi çağrıları ve sinyal eşlemesi. Linux'a özgü topoloji keşfi, sinyal motoru, toplu dizin tarama, süreç türetme ve dosya dinleme [hio_linux_sys](https://docs.rs/hio_linux_sys) tarafından sağlanır; ortak bellek eşlemesi ve alt süreç ortam kodlamasının taşınabilir kısmı burada bırakılır; bloklayan dosya havuzu ve genel dosya sözleşmesi [hio_fsblock](https://docs.rs/hio_fsblock) tarafından sağlanır.

İki sistem geri ucunun hazırlık döngüsü farklıdır, ancak alt katman sistem çağrıları neredeyse aynıdır. Bu kodları tek bir yerde toplayarak geri uçların yalnızca kendi tamamlama mekanizmalarını korumasını sağlanır; çekirdek uyum farkları `cfg` dallarında merkezi olarak ifade edilir.

## Temel Özellikler

- Soket adresini tek seferde kodlama: `SockAddrBuf`, hem Linux'un sabit uzunluklu adreslerini hem de Darwin'in `sin_len` önekini destekler; bind, connect, accept ve ad sorgusu ortak kullanır.
- Üç Unix domain soket kopyasını ortadan kaldırma: `SockAddrUn`, `bind_fd` ve `reclaim_stale` dosya yollarını, Linux soyut ad alanını ve kalan soket algılama işini tek çatı altında toplar.
- Sinyal eşlemesinin birleştirilmesi: POSIX sinyal numaraları ile `SignalKind` dönüşümü yalnızca tek bir yerde sürdürülür. Linux'un `sigaction` işleyicileri, uyarım descriptörü yuvaları ve süreç düzeyi kayıt defteri hio_linux_sys tarafından taşınır; macOS `kqueue` kendi kurulum ve aktarım mekanizmasını korur.
- Taşınabilir ortak bellek: `PosixShm`, `MAP_SHARED` eşlemesini, yedek nesne uzunluk doğrulamasını, descriptör devralma ve serbest bırakmayı birleştirir; oluşturma yöntemi hâlâ her geri uç tarafından sağlanır.
- Alt süreç temeli: `encode_env_pair` / `build_envp`, fork veya `posix_spawn` öncesinde ortam kodlamasını tamamlar; `proc_kill` standart sinyal gönderimini birleştirir.
- Zayıf kanca kayıt defteri: `AuxList`, [hio_slab](https://docs.rs/hio_slab) içindeki `WeakHookList` ile boşaltma kancalarını saklar; her turda canlı kancaları `Rc`'ye yükselterek çağıran tarafa verir; geri çağırma ödünç kullanım bitiminde çalışır ve döngüye yeniden girebilir, ölü kancalar aynı boşaltma işlemiyle budanır.

## Özellik Kapıları

| Özellik Adı | Birlikte Açılan | Yeni Yetkinlik |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Varsayılan boş özellik | Yok | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec` |
| `net` | Yok | `SockAddrBuf`, `sock_name`, tamsayım soket seçenekleri, bloklayamayan yapılandırma, dinleme yardımcısı ve açık `sock_fionread` |
| `tcp` | `net` | `iov_dst` ve `class_for_hint` |
| `udp` | `net` | Datagram trafik sınıfı alma seçeneği |
| `uds` | `net` | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale` |
| `fs` | Yok | POSIX açma/denklemleme/ön ayırma/öneri/aralık kilidi/bağlantı yardımcıları |
| `signal` | Yok | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind` |
| `shm` | Yok | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd` |
| `proc` | Yok | `encode_env_pair`, `build_envp`, `proc_kill` |

Unix dışı hedeflerde hiçbir modül derlenmez; crate yine de başarıyla oluşturulur, böylece tüm çalışma alanı dilim kontrolü kolaylaşır.

## Dosya Düzeni

- `src/lib.rs`: Modül organizasyonu ve özellik kapıları.
- `src/err.rs`: Hata yakalama, sinyal kesintisi yeniden denemesi ve geçersiz parametre inşası.
- `src/aux.rs`: Yardımcı tamamlama kanca kayıt defteri `AuxList` (alt katman `hio_slab::WeakHookList`) ve uyarım listesinin geri kazanımı.
- `src/guard.rs`: Ham descriptör yardımcıları `check_raw_fd` ve `set_cloexec`.
- `src/net.rs`: Soket adresi, ad sorgusu, tamsayım seçenekleri ve iletme/algılama boyut sınıflandırması.
- `src/uds.rs`: Unix domain soket adresi, açma, bağlama ve kalan dosya geri kazanımı.
- `src/fs.rs`: POSIX dosya ve dizin sistem çağrısı yardımcıları.
- `src/signal.rs`: POSIX sinyal numarası ve sinyal türü eşlemesi; her geri uç ve hio_linux_sys tarafından ortak kullanılır.
- `src/shm.rs`: `MAP_SHARED` eşlemesi ve ortak bellek descriptörü devralma.
- `src/proc.rs`: Alt süreç ortam kodlaması ve sinyal gönderimi.

## Kullanım ve Arayüz

Aşağıdaki örnek `net` özelliğinin etkinleştirilmesini gerektirir:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // IPv4 ve IPv6 adreslerini tek seferde kodlar; bind, connect, accept aynı tamponu paylaşır.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Sistem çağrması sinyal tarafından kesintiye uğrarsa yeniden dener; diğer hataları olduğu gibi döndürür.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Kapatılmış descriptörleri reddeder, -1 değerini çekirdeğe iletmez.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Soket Adresi

`SockAddrBuf`, hem Linux'un sabit uzunluklu adreslerini hem de Darwin'in `sin_len` önekini barındırır; `from_addr`, `as_ptr`, `addr_len` ve `to_addr` bind, connect, accept ve ad sorgusunu kapsar.

### Sistem Çağrısı Yeniden Denemesi

`retry_eintr`, `EINTR` döndüğünde kapanı yeniden çalıştırır; `retry_eintr_size`, `isize` döndüren sistem çağrılarını işler; diğer hatalar derhal `IoError` olarak döndürülür; `interrupted` ve `would_block` yeniden deneme ile hazırlığı ayırt etmek için kullanılır.

### Descriptör Yardımcıları

`check_raw_fd`, çekirdeğe iletmeden önce kapatılmış descriptörleri reddeder; `set_cloexec`, descriptörü kapatınca serbest bırakılacak şekilde işaretler.

### Zayıf Kanca Kayıt Defteri

`AuxList`, `Weak<dyn AuxDrain>` ile boşaltma kancalarını kaydeder; `register` ekler, `reclaim_idle` kapasiteye göre ölü öğeleri budar, `has_idle_capacity` olay döngüsünün boşaltma gerekip gerekmediğine karar vermesi için kullanılır.
