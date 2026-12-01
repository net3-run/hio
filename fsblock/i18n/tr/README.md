# hio_fsblock

hio'nun readiness tabanlı geri uçlarının paylaştığı bloklayan dosya motoru; Linux `epoll` ve macOS `kqueue` üzerinden yeniden kullanılır: tembel başlatılan tek iş parçacıklı disk havuzu, iş parçacıkları arası iptal güvenli dosya kolları ve `FsDriver` ile `FsExtDriver`'in jenerik uygulamaları.

Readiness döngüsü sıradan dosyaları doğrudan sürüyemez; bu nedenle tüm potansiyel olarak bloklayan çağrılar disk havuzunun iş parçacıklarına devredilir. Motor tek bir yerde toplandığında iki geri uç yalnızca olay döngüsü ve readiness tablosunu korur; artık ayrı ayrı dosya sistemi kodu tutulmaz.

## Çekirdek Özellikler

- Tembel başlatılan disk havuzu: `FsPool` yalnızca ilk dosya işleminde tek iş parçacığını oluşturur; saf ağ döngüsü disk iş parçacığı ve halka belleği işgal etmez; `start_with_hook`, iş parçacığı başlatılırken çalışma sınıfı istenmesine veya çekirdeğe bağlanmaya olanak tanır.
- Tahliye kancaları: `FsPool` hem `hio_posix::aux::AuxDrain` hem de `hio_trait::AuxDrain` sözleşmesini uygular; readiness döngüsü uykuya geçmeden önce tamamlanan öğeleri herhangi bir sözleşmeyle tahliye edebilir.
- Tek önbellek satırı halka yuvası: Çekirdek ve iş parçacığı, iki 128 B hizalı tek üretici/tek tüketici halka üzerinden görevleri devreder; `FsOp`, `SubJob` ve `DoneJob` hepsi tek önbellek satırıyla sınırlıdır.
- İptal güvenli kollar: `BlockFile`, tanımlayıcıyı `Rc<OwnedFd>` ile paylaşır; ileride atılsa dahi uçuştaki işlemler tanımlayıcıyı sabit tutar, yalnızca son sahip gerçekten kapatır.
- Yüklemler ait oldukları çekirdekte kalır: Parçalanan tamponlar [hio_slab](https://docs.rs/hio_slab) yeniden inşa koruyucusu tarafından tamamlama veya iptal anında yeniden oluşturulup serbest bırakılır; terk edilen yükler yuvalarının yanında bekletilir ve her zaman onu oluşturan çekirdekte çöpe atılır.
- birleşik dosya sözleşmesi: `FsBlockHost`, geri uç döngüsünü ve disk havuzunu soyutlar; `op` modülü open/read/write/sync/alloc/advise/stat, dizin işlemleri, dağınık-toplu okuma/yazma, bayt aralığı kilidi ve bağlantı işlemlerini jenerik olarak uygular.
- Ekleme yazma semantiği: Ekleme kollarının dağınık-toplu yazmaları `writev` üzerinden gider; `O_APPEND`, XNU'da `pwritev` nedeniyle düşmez, ofset parametresi de mevcut içeriğin üzerine yazmaz.
- Platform farkları tek noktada toplanır: `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` gibi Linux ve Darwin farkları `hio_posix`'in `cfg` dallarında tutulur; bu paket yalnızca zamanlama ve kol yaşam döngüsünden sorumludur.

## Özellik Kapıları

| Özellik adı     | Birlikte açılan | Yeni yetenek                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Varsayılan boş özellik | Yok       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost` |

Non-Unix hedeflerinde hiçbir modül derlenmez; crate yine de normal biçimde derlenir, böylece tüm çalışma alanı dilim kontrolü kolaylaşır.

## Dosya Düzeni

- `src/lib.rs`: Modül organizasyonu ve platform kapıları.
- `src/pool.rs`: Tembel başlatılan disk havuzu, iki SPSC halka, gönderim, iptal, geri dönüşüm ve iş parçacığı.
- `src/file.rs`: İptaller arasında paylaşılan tanımlayıcıya sahip `BlockFile` kolu.
- `src/op.rs`: `FsBlockHost`, jenerik `FsDriver`/`FsExtDriver` işlem uygulamaları ve geri uç yönlendirmesi için `fs_driver_impl!` / `fs_ext_driver_impl!` makroları.

## Kullanım ve Arayüz

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimal uyandırma kolu: Disk havuzu işlemi tamamladıktan sonra ait olduğu olay döngüsünü uyandırmak için kullanılır.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Yapılandırma iş parçacığını başlatır; sonraki dosya işlemleri iki SPSC halkaya topluca gönderilir.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Disk Havuzu

`FsPool::start` tek iş parçacığını başlatır; `start_with_hook`, iş parçacığı başlatılırken çalışma sınıfı çalıştırmaya veya çekirdeğe bağlamaya olanak tanır; `submit` ve `submit_batch` `FsFuture` döndürür, future atılırsa işlem iptal edilir. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` ve `worker_qos` çalışma durumunu gösterir; `reclaim_idle` boşta kalan yuvaları geri kazanır.

### Dosya Kolu

`BlockFile::from_owned_fd` tanımlayıcıyı sarmalar; `cloned_fd` uçuştaki her işlem için bir `Rc<OwnedFd>` tutar; `detach_fd` kapatmadan önce tanımlayıcıyı ayıklar; `belongs_to`, kolun mevcut sürücüye ait olup olmadığını belirler.

### Sürücü İşlemleri

`FsBlockHost`, geri uç döngüsünü ve disk havuzunu soyutlar; `hio_fsblock::op` içindeki `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` gibi jenerik işlevler istekleri havuza gönderir ve eksiksiz `FsDriver`/`FsExtDriver` uygulamalarını geri verir.
