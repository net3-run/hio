# hio_linux_sys

hio çalışma zamanının Linux'a özgü sistem primitif tabanı; `io_uring` tamamlama tabanlı ve `epoll` hazırlık tabanlı arka uçlarca ortak olarak paylaşılan: topoloji keşfi, monoton saat, çekirdek TLS, dizin toplu taraması, süreç türetme, anonim paylaşımlı bellek, sinyal motoru, ayrıca `inotify` ve `pidfd` temelli dosya ve süreç dinleyicisi.

İki Linux arka ucunun tamamlama mekanizması farklıdır, ancak alttaki sistem çağrıları neredeyse aynıdır. Bu primitifleri tek bir noktada toplatarak arka uçlar yalnızca olay döngüsü ve sözleşme bağlamını korur; çekirdek farklılıklar `cfg` ve özellik kapıları ile ifade edilir.

## Temel Özellikler

- Topoloji tek seferde okunur: `probe_cpu_li` yalnızca çekirdeğin bildirdiği yakınlık maskesi ve sysfs özelliklerini okur, konteyner cpuset ve `taskset` kısıtlamaları doğal olarak geçerlidir; büyük/küçük çekirdekler, NUMA düğümleri ve SMT aynı çekirdek grupları birlikte ayrıştırılır, `LinuxTopo` ve `LinuxClock` doğrudan `Topology` ve `Clock` uygulamalarını gerçekleştirir.
- Çekirdek bağlama ve saat ayrılır: `pin_current` yakınlık maskesi ve bellek stratejisini ayarlar, `confine_current` iş parçacığını bir CPU grubunda sınırlar ve zamanlayış esnekliğini korur, `pin_verify` mevcut iş parçacığının yalnızca hedef CPU'ya bağlı olduğunu doğrular, `mono_now_ns` `CLOCK_MONOTONIC` nanosaniyelerini okur.
- Çekirdek TLS, çekirdek ABI'sini birebir haritalar: `TlsCryptoInfo` ve üç kayıt anahtar yapısı `linux/tls.h`'ye bayt bayt yerleşim olarak takip edilir; boyut, hizalama ve kaymalar derleme dönemine ait assertlerle doğrulanır, anahtar baytları sonlandırma sırasında volatile yazmayla sıfırlanır. `probe_kernel_tls` süreç içi önbellekte bir kez keşif sonucunu tutar; anahtar yerleştirme başarılı olduktan sonra `TLS_TX_ZEROCOPY_RO` (5.19+) ve `TLS_RX_EXPECT_NO_PAD` (6.0+) için en iyi çaba gösterilir, eski çekirdeklerin reddi yerleştirmeyi etkilemez.
- Süreç düzeyi sinyal motoru: `sigaction` işlemcisi yalnızca kilitli olmayan nesil sayacıyı artırır ve kayıtlı uyandırma betiğini yazar; `LinuxSignalState`, nesle göre teslimatı bekleyen birite kilitleyerek, `0 -> 1` kurulumu ve `1 -> 0` geri dönüşü bir süreç işlemini paylaşır.
- Tek geçiş dizin taraması: `read_dir_bulk` bir dizin betiği üzerinde `getdents64` döngüsü yapar, her girdi aynı betik üzerindeki `statx` ile meta verisini tamamlar, eski çekirdekler `fstatat`'a geri düşer; `volume_info`, `statfs` ve `FS_IOC_GETFLAGS` ile alan ve büyük/küçük harf katlamasını belirler.
- Yarışsız süreç türetme: yol arama, ortam birleştirme, parametre kodlama, devralma betiği doğrulama ve standart akış bağlantıları tümü `fork` öncesinde tamamlanır; alt süreç yalnızca asenkron sinyal güvenli sistem çağrılarını kullanır, `execve` başarısız olursa close-on-exec hata borusu üzerinden geri iletilir ve alt süreç geri toplanır.
- Mühürlenmiş anonim paylaşımlı bellek: `shm_create`, `memfd_create` ile ayırır ve `F_SEAL_SHRINK` ile mühürler, `/dev/shm` isim çakışması ve çökme artıklarını önler; `shm_from_raw`, mülkiyeti devralmadan önce betik geçerliliğini dener.
- Tek betik dinleyicisi: `LinuxDirWatch` yalnızca bir blok edilmemiş `inotify` betiği ve bir çekirdek watch kimliği tutar, olay adları ham baytlara göre ayrıştırılır; `open_pidfd` ve `reap_pidfd`, `pidfd` ile alt süreçlerin çıkışını bekler, eski çekirdekler `waitpid`'e geri düşer.

## Özellik Kapıları

| Özellik Adı | Bağlantılı Açılan | Yeni Yetenek                                                                                  |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Varsayılan boş özellik | Yok | `LinuxSysError`, `topo` modülü (topoloji, çekirdek bağlama, monoton saat)                        |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Yok              | Boş özellik; `SOL_TLS`, `TCP_ULP`, `TLS_*` sabitleri, kayıt anahtar yapıları ve `install_ktls_key` Linux'ta her zaman derlenir |
| `proc`    | Yok              | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | Yok              | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` ve yeniden dışa aktarılan `POSIX_SUPPORTED`                   |
| `watch`   | Yok              | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Linux dışı hedeflerde yalnızca hata modülü ve `LinuxSysError` derlenir, diğer tüm modüller `cfg` ile hariç tutulur; crate normal şekilde derlenebilir ve tüm çalışma alanı dilim denetimini kolaylaştırır.

## Dosya Düzeni

- `src/lib.rs`: Modül organizasyonu ve özellik kapıları.
- `src/error.rs`: `LinuxSysError` ve `IoError` dönüşümü.
- `src/topo.rs`: Yakınlık maskesi, sysfs büyük/küçük çekirdek ve NUMA ayrıştırma, çekirdek bağlama, `parse_cpu_list`, mevcut CPU, `LinuxTopo`, `LinuxClock` ve `mono_now_ns`.
- `src/eventfd.rs`: İki Linux arka ucunun ortak olarak kullandığı uyandırma sayaç oluşturma ve boşaltma.
- `src/volume.rs`: Birim blok geometrisi ve büyük/küçük harf katlama keşfi; toplu dizin taraması ve bağlama görüntüsü ile ortak kullanım.
- `src/ktls.rs`: Çekirdek TLS sabitleri, kayıt anahtar yapıları, `probe_kernel_tls` ve `install_ktls_key` (Linux'ta her zaman derlenir, `ktls` özelliği bağımlılık grafiğinin dikliğini korumak için boş tutulur).
- `src/signal.rs`: `sigaction` işlemcisi, uyandırma betiği yuvası, süreç düzeyi kayıt tablosu ve sinyal tutamacı (`signal` özelliği).
- `src/fs_bulk.rs`: `getdents64` toplu taraması ve `statx` meta verisi (`fs` özelliği).
- `src/proc.rs`: Yarışsız `fork`/`execve` türetme, betik beyaz listesi ve sinyal teslimi (`proc` özelliği).
- `src/shm.rs`: `memfd` mühürlü paylaşımlı belleğin ayrılması, ithalatı ve eşlemesi (`shm` özelliği).
- `src/watch.rs`: `inotify` dizin izleme, `pidfd` süreç çıkışı bekleme ve ham tanımlayıcı yoklama maskesi (`watch` özelliği); `drive_dir_watch`, `wait_proc_exit` ve `wait_raw_fd`, iki Linux arka ucu arasında kalan bekleme akışı farklılıklarını bir araya toplar.
- `src/mount.rs`: `/proc/self/mountinfo` görüntüsü, sıralı fark ve bağlama dinleyicisi (`watch` özelliği).

## Kullanım ve Arayüz

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Sadece çekirdek yakınlık maskesinin izin verdiği mantıksal çekirdekleri döndürür, konteyner cpuset ve taskset doğal olarak geçerlidir.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Mevcut iş parçacığını bağlar ve geri okuyarak doğrular.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monoton nanosaniye saati, orijini keyfidir, yalnızca aynı saatin okumalarıyla karşılaştırılabilir.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topoloji ve Saat

`probe_cpu_li` izin verilen mantıksal çekirdekleri döndürür; `LinuxTopo` ve `LinuxClock` sırasıyla `Topology` ve `Clock` uygulamalarını gerçekleştirir. `pin_current` iş parçacığını bağlar, `confine_current` iş parçacığını bir çekirdek grubunda sınırlar ve zamanlayış esnekliğini korur, `pin_verify` geri okuyarak doğrular.

### Çekirdek TLS

`TlsCryptoInfo` ve gönderim/alma kayıt anahtarları `linux/tls.h` yerleşimini izler, `probe_kernel_tls` keşif sonucunu bir kez önbelleğe alır, `install_ktls_key` anahtarı soket üzerinde yerleştirir.

### Dizin ve Süreç Dinleyicisi

`LinuxDirWatch::open` bir `inotify` dinleyicisi oluşturur, `drain_event_li` olayları ham baytlara göre ayrıştırır; `open_pidfd` ve `reap_pidfd` alt süreçlerin çıkışını bekler, eski çekirdekler `waitpid`'e geri düşer.

### Paylaşımlı Bellek

`shm_create`, `memfd_create` ile ayırır ve `F_SEAL_SHRINK` ile mühürler, `shm_from_raw` betiği devralmadan önce geçerliliğini doğrular.
