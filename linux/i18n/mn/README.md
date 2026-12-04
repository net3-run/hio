# hio_linux

hio хөдөлгөөний Linux хойд тал, `io_uring` гүйцэтгэл түрхэн үйл явдлын мөчир болон `epoll` бэлэн түрхэн үйл явдлын мөчир нэгтгэн, нэг цонхны гүйцэтгэлд тополуцийн илрүүлэлт, хэсэг хоорондын ямаралтын үйлдэл, тогтмол файл цонхны байрлал, TCP, цөмний TLS, UDP цөөнлөг боловсруулалт болон хуваалт нэгтгэл, Unix мужийн зохил болон файлын асинхрон анхан эдллийг хангадаг.

Нэг төлбөр нь хөдөлгөөний орчинд автоматаар хойд талыг сонгодог: шинэ цөм нь `io_uring` замаар, хуучин цөм эсвэл хязгаарлагдмал бүрхүүлэгч нь `epoll` руу буцна. Хоёр мөчир нь нэг хуваагддаг нээлттэй төрлийг хуваасан, `LinuxDriver` болон бүх зэрэглэл нь компиляцийн үеийн хойд талын тоолол, протоколын давхарга нь бодит гүйцэтгэлийг мэдэх шаардлагагүй.

Гүйцэтгэл түрхэн цөмний хүсэлт буцаахаас өмнө хэсэг хугацаанд дутуулагдмол болон тайлбарын төлвийг барьсаар байна, энгийн системийн хэсэг нь аль ч гэрэнд багтдаггүй. `hio_linux` нь гэрний загвар, дундаас явсан цонх болон дутуулагдмолын цөөнлийг нэг ажиллалт цонхны хөдөлгөөнд тогтмол болгож, зөвхөн хэсэг хоорондын ямаралтын зэрэглэл `LinuxWake`-ийг хуваалдаг; ямаралт нь түрхүүн атомич ямаралтын тэмдэглэлийг ухаж, нэг процессийн ажиллалт цонх нь шууд мессежийн гэрээр гүйцэтгэл үйл явдлыг хэргэлдэж чадна.

## Үндсэн онцлогууд

- Хоёр хойд талын автоматаар тохиргох: `LinuxBackend` нь автоматаар, шаардлагатай `io_uring` болон шаардлагатай `epoll`-ийг ялгаж; автоматаар нь илрүүлэлтийн дүнг process түвшний гурван төлвийн хаяхад (мэдэгдэжгүй, боломжтой, боломжгүй) хадгалдаг. Мэдэгдэжгүй үед эхлээд `io_uring_disabled`-ийг шалгаж дараа нь бодит гэр барьж, амжилттай бол боломжтой гэж тэмдэглэж, чадварын таслалтаар боломжгүй гэж тэмдэглэх; боломжтой үед шууд гэр барьж, хөдөлгөөний үед таслалт бол боломжгүй гэж дахин тэмдэглэх; боломжгүй үед шууд `epoll` замаар. Түрхүүн нөөцнүүдийн цэлүүр зөвхөн буцаж, хаягаа өөрчлөхгүй.
- Алдаагаар буцаах: `io_uring_setup` нь `ENOSYS`, `EPERM`, `EACCES` эсвэл `EINVAL`-ийг буцаах үед тогтмол боломжгүй гэж тэмдэглэж `epoll`-д шилжүүлнэ; `io_uring_disabled=2` систем илрүүлэлт хийхгүй. Түрхүүн цэлүүргээс бус өөр алдаа бүтэн дээш буцааж хаягддаггүй.
- Зэрэглэл хоёр хойд талын хооронд шууд алдаа: `epoll` мөчирний зохил эсвэл файл нь `io_uring` хөдөлгөөнд өгөгдөх үед `InvalidInput` авах ба тухайн мөчирний тайлбартай хоцрохгүй.
- Wrapper-гүй kernel интерфейс: SQE, CQE болон shared ring head-ийг kernel ABI-д байт бүрээрээ тодорхойлж, compile-time size болон offset assertion-аар шалгадаг, гуравдугаар талын wrapper library-г ашиглахгүй.
- Нэг алхам алхамаар feature negotiation: ring init-ийн үед kernel version-ийн дэмжлэгийн түвшинд тулгуурлан `EINVAL` flag-аар буцна, opcode probe болон ring descriptor registration-ийг бүрэн ашиглахыг оролдсон бөгөөд барагдахгүй үед нийтлэг замд буцна.
- Nэгдсэн cross-core wake: `LinuxWake` нь wake flag, `eventfd` болон target ring descriptor-ийг агуулна; target core хэвтээгүй үед syscall үүсгэхгүй, cross work-core-д эхний ээлжээр `IORING_OP_MSG_RING` zero-handle delivery-г ашиглах бөгөөд энгийн thread нь `eventfd`-д буцна.
- Асинхрон cancel болон orphan reclaim: `OpFuture` in-flight төлөвт хаягдах үед buffer ownership-ийг slot context-д шилжүүлж async cancel-ыг queue-д оруулна, kernel delay-тэй return болсноос хойш buffer, buffer ring-ийн borrow block эсвэл шинэ receive descriptor-ийг чөлөөлнө.
- Нэг удаагийн илгээлтийн хүлээлт: Ямар polling ба түр хугацааны илгээлт нэг `submit_and_wait(1, ...)`-ээр нийлүүлэгдэн kernel-д орж, хүлээх тойрог илгээлтийн нэмэлт syscall хийхгүй.
- Бичил бүфферийг дахин ашиглах: Богион зам дарааллыг нээх болон жижиг scatter-gather нь driver доторх `ScratchPool`-ийг хамтын ашигладаг; зам бүффер болон `iovec` хүснэгт тойрог бүрт дахин ашиглагдаж, сул байх үед хадгалалтын дээд хэмжээгээр хяналттайгаар чөлөөлөгддөг.
- Нэг удаагийн slot хайлт: Бүрэн дуусах үйл явдал нэг `get_checked_mut`-ээр нэгэн зэрэг үеийг баталгаажуулж slot-ийг авдаг; чөлөөлсөн эсвэл хугацаа нь дууссан бүрэн дуусах үйл явдлыг шууд хаяж, хүснэгтийг давтлан хайхгүй.
- Нийлбэрлэгдсэн задгайлт: `LinuxFile` ба `LinuxSock` нь нэг `Rc<OwnedFd>`-ийг хамтын ашигладаг, явдалтай үйлдлүүд тус бүр нь clone барьдаг; `Drop` нь анхны `file_drop` / `sock_drop`-ээр дуудагч урсгал дотор аюулгүйгаар чөлөөлөгдөн, даалгавар дараалалд оруулахгүй.
- Нөхцөлт сул байдал дахь чөлөөлөлт: `has_dirty_reclaim` нь зөвхөн slab-д чөлөөлж болох хуудас гарсан, чөлөөлөлтийн hook бүртгэгдсэн эсвэл түр хугацааны бүффер хадгалалтын дээд хэмжээг дагаж хэтэрсэн үед л true болгоно; тул сул байдлын хугарч нь хязгааргүйгээр block хийж хугаралгүй явах боломжтой.
- Зэргэлцээгүй онцлог хэсэг: `uring`, `poll` болон `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` тус бүр тусдаа хяналттайгаар компиляц хийгдэж; Linux бус зорилтууд хоосон сан болж, дээд давхаргын ажлын орон зайг нэг цонхны шалгалтыг дуусгах боломжийг баталгаажуулна.
- Жилбэрлэг болон орчны илрүүлэлт: `tune` модуль нь `topology/core_type` болон `cpu_capacity`-ийг уншиж Perf/Eff цонхуудыг ялгаж (файл байхгүй эсвэл утга мэдэгдэжгүй үед бүгдийг Perf гэж үзнэ), энэ процессын cgroup v2-ийн `cpu.max` (эсвэл v1 `cpu,cpuacct` суухын доорх `cpu.cfs_quota_us`) өвчлөгч мөчлэгт CPU хуваарийг тодорхойлж, ACPI платформын түвшин эсвэл батарейн төлөгөөр бага идэвхлэгдлийн горимыг тодорхойлно; `profile_env` нь үр дүнг `ProfileEnv` болгон багтаах. `probe_eff_cpu_li` нь нэг илрүүлэлтэд бага идэвхлэгдлийн цонхны жагсаалтыг өгч, `confine_eff_cpu` нь барих ажиллалт хэсэгүүдийг тухайн цуглуулгад хязгаарлаж, `bind_local_numa` нь эхний зөвшөөрөгдсөн цонхын NUMA цэгт `MPOL_PREFERRED` тохиргож, тополуцийг өмнө нь барсан дуудлагч `bind_local_numa_node`-ээр шууд цэгийг зааж чадна; цөм дэмжлэггүй, эрх зүйлгүй эсвэл цэг хэтэрхий үед `false` буцааж алдаа гарахгүй.
- Хуваагддаг Linux анхан эдлэл: топологи, цаг, дохионы хөдөлгүүр, цөөнлөг хүснэгтийн скан, процессын ялгаварлалт, хуваагддаг дутуулагдмол, файлын чухлуулт болон цөмний TLS нь [hio_linux_sys](https://docs.rs/hio_linux_sys)-д нэгтгэн гүйцэтгэгдэж, энэ crate зөвхөн гэрээ холболт болон дахин гаргахыг хийх.

## Feature gate-үүд

| Онцлогийн нэр   | Хамаарч нээх              | Шинэ чадвар                                                                                       |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Хуваагддаг онцлог | `uring`, `poll`       | Хоёр хойд талыг сонгох боломж                                                                                   |
| `uring`  | Үгүй                    | `io_uring` гүйцэтгэл түрхэн мөчир, анхан гэр үйлдлийн код `op_code`                                                  |
| `poll`   | `hio_epoll`           | `epoll` бэлэн түрхэн мөчир                                                                             |
| `net`    | Үгүй                    | Хоёр хойд тал хуваах `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`; `io_uring` тогтмол файл цонхны хуудас |
| `tcp`    | `net`                 | `TcpDriver`; `io_uring` дутуулагдмол гэр гэрэгтэй зөөлөн авдал ( `ENOBUFS` дахин хангах ба `SEND_ZC`), `epoll` бэлэн түрхэн хөдөлгүүрээр илгээх ба авах   |
| `ktls`   | Үгүй                    | `SOL_TLS` / `TCP_ULP` түлхүүр суулгах; `tcp`-ийг нэгтгэн нээх үед `LinuxSock` нь `AsKtlsFd` гүйцэтгэнэ                      |
| `udp`    | `net`                 | `UdpDriver`, 64 пакет цөөнлөг илгээх ба авах болон блокгүй дүрвэх хурдан замаар; `io_uring` нь нэмэлтээр GSO/GRO хуваалт нэгтгэл                   |
| `uds`    | `net`                 | `UdsDriver` гүйцэтгэл, `AF_UNIX` зам болон абстракт зохилын асинхрон холболт, илгээх ба авах                                       |
| `fs`     | Үгүй                    | `LinuxFile`, `FsDriver` цэгт унших ба бичих, `O_DIRECT`, `fsync`/`fdatasync`, урьдчилан зааглах болон хүснэгтийн удирдлага            |
| `signal` | Үгүй                    | `SignalDriver`, `LinuxSignal`; хоёр хойд тал хуваах `sigaction` боловсруулагч болон ямаралтын тайлбар цонхны байрлал                   |
| `shm`    | Үгүй                    | `ShmDriver` болон `LinuxShm`                                                                      |
| `proc`   | Үгүй                    | `ProcSpawnDriver`, `proc_spawn` болон `proc_kill`                                                  |
| `tty`    | Үгүй                    | `TtyDriver` болон `LinuxRawGuard`                                                                 |
| `watch`  | Үгүй                    | `WatchDriver`, хүснэгтийн чухлуулт, процесс дуусах хүлээлт болон анхан тайлбарын хүлээлт                                           |

`uring` эсвэл `poll`-ын аль нэгэн нь хамгийн багадаа шаардагдах ба өөр эсвэл Linux зорилт компиляц алдаа гарах. `fs` болон `tcp`-ийг нэгтгэн нээх үед `LinuxDriver` нь нэмэлтээр `SendFileDriver`-ийг гүйцэтгэнэ: `io_uring` нь хөргүүрлэг цонхны `splice` замаар, `epoll` нь `sendfile` замаар.

## Файлын бүтэц

Энэ crate нь зөвхөн хойд талын сонголты болон шилжих зэрэглэлийн давхаргыг хадгалж, хоёр үйл явдлын мөчрийн гүйцэтгэл нь тус тусын хойд талын crate-д байрладаг.

- `src/lib.rs`: module organization, feature gate болон crate root public export.
- `src/tune.rs`: P/E цонхны төрөл болон бага идэвхлэгдлийн цонхны жагсаалт, cgroup CPU хуваари, бага идэвхлэгдлийн төлөв болон NUMA орон нутгийн холболтын илрүүлэлт.
- `src/select/mod.rs`: `LinuxBackend` сонголт, нэг удаагийн илрүүлэлт, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` болон бүх зэрэглэлийн тоололын гэрээ дамжуулалт.
- `src/select/net.rs`: Хоёр хойд тал хуваах `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` болон `LinuxSock`-ийн `AsKtlsFd` түлхүүрээр суулгах.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Тус бүрийн хөдөлгүүрийн гэрээг одоо хэрэглэж буй хойд талыгаар `io_uring` эсвэл `epoll`-д дамжуулах.
- Топологи, цаг, дохионы хөдөлгүүр, цөөнлөг хүснэгтийн скан, процессын ялгаварлалт, хуваагддаг дутуулагдмол, файлын чухлуулт болон цөмний TLS-ийг hio_linux_sys гүйцэтгэж, crate гаргац нь зөвхөн `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` болон kTLS гэж хамтаг дамжуулна.
- `io_uring` гүйцэтгэл түрхэн гүйцэтгэл (цөмний ABI, гэр, цуцлах, ямаралт, зохил, дутуулагдмол гэр болон файлын анхан эдлэл) нь [hio_uring](https://docs.rs/hio_uring)-д байрладаг.
- `epoll` бэлэн түрхэн гүйцэтгэл нь [hio_epoll](https://docs.rs/hio_epoll)-д байрладаг.
- `examples/wake_cancel.rs`: cross-thread wake, async nop болон timeout buffer return demo.

## Хэрэглээ болон interface

Дараах бүрэн ажиллах жишээ нь `examples/wake_cancel.rs`-тэй мөн бүрт:

```rust
//! Нэг Linux үйл явдлын мөчир дээр холимог ямаралт, асинхрон хоосон үйлдэл болон хугацаа хэтэрсэн дутуулагдмол буцаах.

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

  /// Хөдөлгөөний демонстраци.
  pub fn run() -> io::Result<()> {
    // Анхан хоосон үйлдэл болон хугацаа хэтэрсэн цонхны байрлал зөвхөн гүйцэтгэл түрхэн хойд талд байдаг.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Энгийн системийн хэсэг нь гэр барьдаггүй учраас зөвхөн үйл явдлын тооллыг дээшлүүлж чадна.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Асинхрон хоосон үйлдэл нь ижил мөчрөөр гүйцэтгэгдэнэ.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Хугацаа хэтэрх нь дутуулагдмолыг амьд болгож, хугацаа дуусаж хүрсэн үед өгөгдсөн байдалдаа буцаана.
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

### Хойд талын сонголт

- `LinuxBackend::Auto` нь дефолтаар автоматаар илрүүлдэг: орчны хувьсагч `HIO_LINUX_BACKEND` эхний байр, дараа нь `/proc/sys/kernel/io_uring_disabled`-ийг унших, эцэст нь нэг бодит `io_uring_setup`-ээр баталгаажуулах; амжилттай барьсан гэрийг шууд хэрэглэх бөгөөд нэмэлт илрүүлэлтын гэр үүсгэхгүй.
- `HIO_LINUX_BACKEND` нь `auto`, `uring`, `io_uring`, `epoll` болон `poll`-ийг хүлээн авч, бусад утга нь `InvalidInput` буцаана.
- `LinuxDriver::with_backend` нь хойд талыг харагдахуйд шаардаж чадна; компиляцдаггүй хойд талыг хүсвэл `Unsupported` буцаана.
- `LinuxDriver::backend` нь бодит хэрэглэж буй `IoUring` эсвэл `Epoll`-ийг буцаана.
- `LinuxPlatform::new_driver` нь `LinuxDriver::new`-тэй адил бөгөөд автоматаар горим хэрэглэнэ.

### Үндсэн driver болон cross-core wake

- `LinuxPlatform` нь `Platform`-ыг гүйцэтгэнэ, `new_driver`-ээр одоогийн thread-д холбогдсон `Rc<LinuxDriver>` болон thread хооронд дамжуулах боломжтой `LinuxWake`-ийг бүрдүүлнэ.
- `LinuxDriver` нь `IoDriver`-ийг гүйцэтгэнэ (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) бөгөөд `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` болон төлөвийн ажиглалтын арга (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) хангана. `epoll` хойд талд анхан гэр цонхны байрлал байхгүй тул эдгээр ажиглалтын аргаас тэг эсвэл `false` буцаж, илгээх арга нь `Unsupported` буцаана.
- `LinuxWake` нь `RemoteWake`-ийг гүйцэтгэнэ, `wake` нь энгийн хэсэгт зориулсан, `wake_from_core` нь дуудлага хийсэн хэсэг нь хөдөлгүүр барьсан бөгөөд хоёр тал нь `io_uring` үед эхлээд мессежийн гэрийн шууд хэрэгслээр дамжуулж, өөрөөр бол `eventfd`-д буцна.
- `op_code` нь дотоод probe ашиглах `io_uring` opcode constant-уудыг ил гаргадаг.

### Толологийн илрүүлэлт болон цаг

- `LinuxTopo` нь `Topology`-ийг гүйцэтгэнэ, системийн CPU, NUMA node, SMT group болон cpuset/cgroup хязгаарыг уншина, core affinity binding-ийг бий болгоно.
- `LinuxClock` нь `Clock`-ийг гүйцэтгэнэ, `mono_now_ns` нь монотонон наносекунд хугацааны шинж тэмдгийг буцаана.
- `platform::IS_NATIVE` нь үүнийг Linux платформд зориулсан гэдгийг илэрхийлнэ.

### Нийтлэг socket болон тогтмол файл хуудас

`net` feature-ийг нээх шаардлагатай.

- `UnboundSock` нь одоо тодорхой үйл явдлын мөчрэд холбогдөөгүй үндсэн зохилын тайлбарыг хаалгана (`AsRawFd` болон `AsFd` гүйцэтгэх, `domain` / `sock_type`-ээр протоколын аил болон төрлийг харах) бөгөөд `sock_adopt`-ээр зорилт цонх руу шилжүүлж чадна.
- `LinuxSock` нь `io_uring` эсвэл `epoll` хувилгаар бүрдэж, `raw_fd`, `domain`, `sock_type` болон `detach_fd` хангана; `io_uring` хувилгад нэмэлтээр тогтмол файл цонхны индекс `fixed_idx` бөгөөд эзэн зааглагдмолын зааглагдах үед цонхны байрлалыг автоматаар цуцлаж тайлбарыг хаана.
- `LinuxBufPool` болон `LinuxManagedBuf` нь хуудасны аранд удирдагддаг авсан дутуулагдмол хангаж, `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt` ажиглана; `io_uring` хувилгад нэмэлтээр `pbuf_active`, `enobuf_cnt` болон шууд `alloc`, `epoll` хувилга нь цөмний баяртай мэдэгдэлийн ачаар шаардлагын дагуу зээлдэнэ.
- `LinuxDriver`-ийн хоёр хойд тал нь `NetDriver`-ийг гүйцэтгэнэ (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, дефолт `sock_drop`); тогтмол файл хуудасны ажиглалт (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) нь `epoll`-д тэг буцаана.

### TCP дамжуулалт болон kernel encryption

- `tcp` feature нээсний дараа `LinuxDriver` нь `TcpDriver`-ийг гүйцэтгэнэ, `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO connect-ийг дэмждэг), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` болон `tcp_shutdown`-ийг агуулна.
- `tcp` болон `ktls`-ийг нэгэн зэрэг нээсэн үед `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` constant-ууд болон `TlsCryptoInfo` struct үе-ийг экспортлож, `LinuxSock` нь ашиглах боломжтой `AsKtlsFd`-ийг гүйцэтгэн kernel-д收发 key injection хийх боломжийг олгоно.

### UDP багын боловсруулалт болон сегментийн нэгжлэлт

`udp` feature-ийг нээх шаардлагатай.

- `LinuxDriver` нь `UdpDriver`-ийг гүйцэтгэнэ, sync config (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single-packet болон batch I/O (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) болон non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) агуулна.
- Нэг batch-ийн дээд хязгаар нь 64 датаграм, GSO single-packet payload хязгаар нь protocol family-д тулгуурлан IPv4 65507 byte / native IPv6 65487 byte руу нэгжлөгдөнө (`gso_max_seg` probe хэцүү эсвэл downgrade хийсний дараа 1 буцана); kernel нь `UDP_SEGMENT`-ийг дэмжэхгүй эсвэл хязгаарыг бэхлээгүй үед автоматаар хувааж эсвэл `sendmmsg` замд шилжинэ.

### Unix доменний socket

`uds` feature-ийг нээх шаардлагатай.

- `LinuxDriver` нь `UdsDriver`-ийг гүйцэтгэнэ, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` болон `uds_shutdown`-ийг бий болгоно, path болон abstract namespace socket-ийг дэмждэг.

### Файл үйлдэл болон zero-copy илгээ

- `fs` онцлогийг нээсний дараа `LinuxFile` (`raw_fd` болон `AsRawFd`) гаргана, `LinuxDriver` нь `FsDriver`-ийг гүйцэтгэнэ, `Cap::direct_io` шинжээ, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring`-д `SyncMode::Data` болон `SyncMode::Barrier` нь `IORING_FSYNC_DATASYNC` замаар, `epoll`-д харьцуулбал `fdatasync`, `SyncMode::Full` нь `fsync` замаар), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, дефолт `file_drop` болон `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `fs` болон `tcp`-ийг нэгтгэн нээх үед `LinuxDriver` нь `SendFileDriver::send_file_raw`-ийг гүйцэтгэнэ: `io_uring` нь цонхны доторх хосуудыг хөргүүрлэг цонхуудаар хаяглан `splice`-ээр асинхрон зөөлж файлын бүсийг орсон зохилд шилжүүлнэ, `epoll` нь ижилхэн нууц хуурах илгээлтийг `sendfile(2)`-ээр гүйцэтгэнэ.
- `io_uring` нь тогтмол дутуулагдмолыг дэмжнэ: `register_buf_li` нь `IoSliceRaw` жагсаалтаар `IORING_REGISTER_BUFFERS`-ийг бүртгэлд, `file_read_fixed_at` болон `file_write_fixed_at` нь цонхны индексээр `READ_FIXED` / `WRITE_FIXED` замаар явж, зөрүү бүрээр барьцлах хуудасны зардлыг хураана; `unregister_buf_li` нь цуцлаж, хөдөлгүүр зааглагдах үед гэрийг хаахаас өмнө автоматаар цуцлах.
- `register_buf_li` нь `unsafe` арга: бүртгэлийн явцад дутуулагдмолын хаяг ба урт нь хүчинтэй байх ёстой, чөлөөлөгдөх эсвэл дахин зааглагдахгүй байх. `epoll` хойд талд тогтмол дутуулагдмолын хуудас байхгүй, бүртгэл нь `Unsupported` буцаж, цуцлалт нь хоосон үйлдэл болно.

### Linux биш cross-build

Linux бус зорилт дор хөдөлгүүр, сүлжээ болон файлын төрлүүд гаргахгүй, crate-ийн гол хэсэг нь хоосон бөгөөд дээд давхаргын ажлын орон зай macOS, Windows гэх мэт орчинд нэг цонхны компиляц ба шалгалтыг дуусгах боломжийг баталгаажуулна.
