# hio_linux

Linux pozadina hio runtime-a, koja istovremeno obezbeđuje `io_uring` petlju događaja zasnovanu na završavanju i `epoll` petlju događaja zasnovanu na spremnosti, nudeći jedno-jezgrenom izvođenju otkrivanje topologije, preklopno-jezgreno buđenje, fiksne slotove za fajlove, TCP, kernel TLS, UDP grupnu obradu i agregaciju segmenata, Unix domenske soketove i asinhronske fajlne primitive.

Jedan release automatski bira pozadinu prema okruženju: novi kerneli koriste `io_uring`, stariji kerneli ili ograničeni kontejneri se vraćaju na `epoll`. Obe petlje dele isti skup javnih tipova; `LinuxDriver` i svi handle su enum-ovi pozadina definisani na nivou kompajliranja, sloj protokola ne mora znati za stvarnu implementaciju.

Completion kernel zahtevi drže buffere i opisni status sve do povratka, a obični sistemski threadovi ne pripadaju nijednom prstenu. `hio_linux` fiksira instance prstena, u-toku slotove i pool buffera na jedan radni core, preko threadova deli isključivo handle za buđenje `LinuxWake`; buđenje priorituje deljeni atomski flag budnosti, radni core u istom procesu može direktno isporučiti completion event preko message prstena.

## Кључне карактеристике

- Automatska adaptacija dve pozadine: `LinuxBackend` razlikuje automatski, prinudni `io_uring` i prinudni `epoll`; automatski mod čuva rezultat otkrivanja u procesnom trostanju kešu (nepoznat, dostupan, nedostupan). Kada je nepoznat, prvo se proverava `io_uring_disabled`, zatim se stvarno pravi prsten; uspeh se beleži kao dostupan, odbijanje sposobnosti kao nedostupan; kada je dostupan, prsten se pravi direktno, ako se u runtime onemogući, status se menja na nedostupan; kada je nedostupan, ide se direktno na `epoll`. Privremeni nedostatak resursa samo povlači, ne menja keš.
- Neuspeh znači povlačenje: kada `io_uring_setup` vrati `ENOSYS`, `EPERM`, `EACCES` ili `EINVAL`, beleži se kao trajno nedostupan i prebacuje se na `epoll`; sistemi sa `io_uring_disabled=2` ne vrše otkrivanje. Ostale greške osim privremenog nedostatka prosleđuju se nepromenjene i ne keširaju.
- Handle preko pozadina odmah vraća grešku: predaja soketa ili fajla iz `epoll` petlje `io_uring` driveru vraća `InvalidInput`, ne dira deskriptor koji ne pripada toj petlji.
- Нула-инкапсулација кернел интерфејса: ставки подносног реда, ставки завршног реда и заједничке врхове прстена мапирају се бита-по-бита према кернел ABI, валидирани компилацијским асерцијама величине и помераја, без трећостручних завојних библиотека.
- Прогресивна преговарачка способност: иницијализација прстена повлака `EINVAL` знакове према степеноу подршке кернел верзије, детекција оперативних кодова и регистрација описива прстена укључују се у меру могућности и повлаче се на генеричке путање када недостају.
- Хибридно међу-језгро будњење: `LinuxWake` држи флаг будности, `eventfd` и циљани описник прстена; када циљани језгро није у спавању, не активира се системски позив, међу радним језгрима приоритетно се користи `IORING_OP_MSG_RING` нула-ручка достављање, обични нитови повлаче на `eventfd`.
- Асинхрона отмена и повлачење сироса: `OpFuture` када се в-полету стање одбаци преноси власништво буфера на контекст слота и поставља асинхрону отмену у ред, након кашњења кернела вратања ослобађа се буфер, позајмљени блок прстена буфера или нови примајући описник.
- Jednostruko čekanje pri slanju: polling za buđenje i stagirani slanje ulaze u jezgro istom `submit_and_wait(1, ...)` pozivom; krug čeka više ne plaća dodatni sistemski poziv radi slanja.
- Ponovna upotreba privremenog međuspremnika: otvaranje kratkim putanjama i mali scatter-gather dele `ScratchPool` unutar drajvera; bufer putanje i `iovec` tabela se ponovo koriste po krugovima, a opuštanje u praznom hodu se prigušuje po zadržanom maksimumu.
- Jednostruko traženje slota: događaj završavanja koristi jedan poziv `get_checked_mut` da istovremeno proveri generaciju i uzme slot; već oslobođene ili istekle završnice se direktno oducaju, bez ponovnog traženja po tabeli.
- Sinhrono uništavanje: `LinuxFile` i `LinuxSock` dele zajednički `Rc<OwnedFd>`; operacije u toku svake drže klon; `Drop` preko podrazumevanog `file_drop` / `sock_drop` bezbedno oslobađa na nitko poziva, bez stavljanja zadataka u red.
- Uslovno opuštanje u praznom hodu: `has_dirty_reclaim` postavlja istinu samo kada u slabu ima oporavljivih stranica, kada je registrovan oporavljivi hak ili kada stagirani bufer prelazi zadržani maksimum; prazan krug može neograničeno da blokira bez praznog kruganja.
- Ortogonalni feature rezovi: `uring`, `poll` i `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` — svaki se nezavisno gate-uje pri kompajliranju; ne-Linux ciljevi se kompajlišu kao prazna biblioteka, obezbeđujući da gornja radna oblast može završiti cross-platform provere.
- Otkrivanje hardvera i okruženja: `tune` modul čita `topology/core_type` i `cpu_capacity` da razlikuje Perf/Eff coreove (kada fajl nedostaje ili je vrednost nepoznata, svi se tretiraju kao Perf), prati ancestor lanac cgroup v2 `cpu.max` (ili v1 `cpu,cpuacct` mount `cpu.cfs_quota_us`) da odredi CPU kvotu, i iz ACPI platformskog nivoa ili statusa baterije određuje nisko-moćni mod; `profile_env` slaže rezultate u `ProfileEnv`. `probe_eff_cpu_li` u istom otkrivanju daje listu energy-efficiency coreova, `confine_eff_cpu` ograničava blocking workere na taj skup, `bind_local_numa` postavlja `MPOL_PREFERRED` za NUMA čvor prvog dozvoljenog corea; pozivaoci koji već imaju topologiju koriste `bind_local_numa_node` da direktno navedu čvor; kada kernel ne podržava, nema dozvole ili je čvor izvan granica, vraća se `false` bez greške.
- Deljene Linux primitive: topologija, sat, signalni inžin, grupno skeniranje direktorijuma, procesno izvođenje, deljena memorija, fajl posmatranje i kernel TLS su centralno implementirani u [hio_linux_sys](https://docs.rs/hio_linux_sys), ovaj crate samo vrši ugovorno vezivanje i preusmeravanje.

## Гати карактеристика

| Ime featurea | Uključuje          | Nova sposobnost                                                                               |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Podrazumevano | `uring`, `poll`   | Obe pozadine su izabirane                                                                     |
| `uring`  | Ništa               | `io_uring` completion petlja, raw prsten operacije `op_code`                                  |
| `poll`   | `hio_epoll`           | `epoll` readiness petlja                                                                        |
| `net`    | Ništa               | Zajednički za obe pozadine: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`; `io_uring` fiksna tabela fajl slotova |
| `tcp`    | `net`                 | `TcpDriver`; `io_uring` buffer-managed primanje (uključujući `ENOBUFS` dopunu) i `SEND_ZC`, `epoll` readiness-driven send/recv |
| `ktls`   | Ništa               | `SOL_TLS` / `TCP_ULP` instaliranje ključeva; kada je istovremeno uključen `tcp`, `LinuxSock` implementira `AsKtlsFd` |
| `udp`    | `net`                 | `UdpDriver`, batch od 64 paketa i non-blocking burst fast path; `io_uring` dodatno ima GSO/GRO segmentnu agregaciju |
| `uds`    | `net`                 | `UdsDriver` implementacija, `AF_UNIX` putanje i apstraktni soketovi za asinhrono uspostavljanje i send/recv |
| `fs`     | Ništa               | `LinuxFile`, `FsDriver` random read/write, `O_DIRECT`, `fsync`/`fdatasync`, prealokacija i upravljanje direktorijumima |
| `signal` | Ništa               | `SignalDriver`, `LinuxSignal`; obe pozadine dele `sigaction` handler i wake deskriptor slot    |
| `shm`    | Ništa               | `ShmDriver` i `LinuxShm`                                                                       |
| `proc`   | Ništa               | `ProcSpawnDriver`, `proc_spawn` i `proc_kill`                                                  |
| `tty`    | Ništa               | `TtyDriver` i `LinuxRawGuard`                                                                   |
| `watch`  | Ništa               | `WatchDriver`, direktorijski watcher, čeka na izlazak procesa i čekanje na raw deskriptor       |

Potrebno je bar `uring` ili `poll`, u suprotnom Linux ciljanje ne uspeva. Kada su istovremeno uključeni `fs` i `tcp`, `LinuxDriver` dodatno implementira `SendFileDriver`: `io_uring` koristi pipe pool `splice`, `epoll` koristi `sendfile`.

## Структура датотека

Ovaj crate zadržava samo izbor pozadine i portabilan sloj handleova; implementacije obe petlje događaja nalaze se u odgovarajućim pozadinskim crate-ovima.

- `src/lib.rs`: организација модула, гати карактеристика и јавни извоз корена крејта.
- `src/tune.rs`: P/E tipovi coreova i lista energy-efficiency coreova, cgroup CPU kvota, nisko-moćni status i otkrivanje NUMA lokalnog vezivanja.
- `src/select/mod.rs`: izbor `LinuxBackend`, jednokratno otkrivanje, ugovorno preusmeravanje `LinuxDriver` / `LinuxWake` / `LinuxPlatform` i svih handle enumova.
- `src/select/net.rs`: zajednički za obe pozadine `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, kao i `AsKtlsFd` instaliranje po ključu na `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: svaki driver ugovor se preusmerava na `io_uring` ili `epoll` prema trenutnoj pozadini.
- Topologija, sat, signalni inžin, grupno skeniranje direktorijuma, procesno izvođenje, deljena memorija, fajl posmatranje i kernel TLS su implementirani u hio_linux_sys; koren crate-a samo re-eksportuje `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` i kTLS interfejs.
- `io_uring` completion implementacija (kernel ABI, prsten, cancel, wake, soketovi, buffer prsten i fajlne primitive) nalazi se u [hio_uring](https://docs.rs/hio_uring).
- `epoll` readiness implementacija nalazi se u [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: демо међунитовског будњења, асинхроних нула-операција и повраћања буфера по истеку.

## Користење и интерфејс

Следећи комплетан изводљив пример одговара `examples/wake_cancel.rs`:

```rust
//! Pomešano buđenje, asinhrono no-op i timeout vraćanje buffera na jednoj Linux petlji događaja.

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

  /// Pokaži demo.
  pub fn run() -> io::Result<()> {
    // Raw no-op i timeout slotovi postoje samo u completion pozadini.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Obični sistemski thread ne poseduje prsten, pa može samo da podigne event count.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asinhroni no-op se završava preko iste petlje.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Timeout drži buffer živi, po isteku se vraća nepromenjen.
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

### Izbor pozadine

- `LinuxBackend::Auto` podrazumevano automatski otkriva: environment variable `HIO_LINUX_BACKEND` ima prioritet, zatim se čita `/proc/sys/kernel/io_uring_disabled`, na kraju se validira jednim pravim `io_uring_setup`; uspešno kreiran prsten se koristi direktno, ne kreira se dodatni probe prsten.
- `HIO_LINUX_BACKEND` prihvata `auto`, `uring`, `io_uring`, `epoll` i `poll`; ostale vrednosti vraćaju `InvalidInput`.
- `LinuxDriver::with_backend` može eksplicitno prisiliti pozadinu; traženje ne-compileovanog backend-a vraća `Unsupported`.
- `LinuxDriver::backend` vraća stvarno korišćeni `IoUring` ili `Epoll`.
- `LinuxPlatform::new_driver` je ekvivalent `LinuxDriver::new`, koristi automatski mod.

### Основни драйвер и међу-језгро будњење

- `LinuxPlatform` имплементира `Platform`, преко `new_driver` креира `Rc<LinuxDriver>` везан за текући нит и `LinuxWake` који се може пренети међу нитовима.
- `LinuxDriver` implementira `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) i nude `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` kao i status opserviranje metode (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). `epoll` pozadina nema raw prsten slotove; ove opserviranje metode vraćaju nulu ili `false`, submit metode vraćaju `Unsupported`.
- `LinuxWake` implementira `RemoteWake`; `wake` za obične threadove, `wake_from_core` priorituje message prsten direktno kada pozivaći thread poseduje driver i obe strane su `io_uring`, inače se vraća na `eventfd`.
- `op_code` излаже константе оперативних кодова `io_uring` које користе интерне пробе.

### Детекција топологије и сат

- `LinuxTopo` имплементира `Topology`, чита системске CPU, NUMA чворове, хипер-тред групе и cpuset/cgroup ограничења и обезбеђује везивање афинитета језгра.
- `LinuxClock` имплементира `Clock`, `mono_now_ns` враћа монотону наносекундну временску ознаку.
- `platform::IS_NATIVE` означава да ли је тренутна изградња усмерена на Linux платформу.

### Генерички сокетови и табела фиксних датотека

Потребно укључити `net` карактеристику.

- `UnboundSock` enkapsulira raw socket deskriptor još uvek nevezan za konkretnu petlju događaja (implementira `AsRawFd` i `AsFd`, `domain` / `sock_type` prikazuju protokol familiju i tip), može se migrirati na ciljni core preko `sock_adopt`.
- `LinuxSock` se sastoji od `io_uring` ili `epoll` varijante, nudeći `raw_fd`, `domain`, `sock_type` i `detach_fd`; `io_uring` varijanta ima fiksni fajl slot indeks `fixed_idx`, koji se automatski deregistriše i zatvara deskriptor pri drop.
- `LinuxBufPool` i `LinuxManagedBuf` nude page-arena upravljanje primarnih buffera, opserviraju `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; `io_uring` varijanta dodatno ima `pbuf_active`, `enobuf_cnt` i direktni `alloc`, `epoll` varijanta uzima po potrebi preko kernel byte hint.
- Obe pozadine `LinuxDriver` implementiraju `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, default `sock_drop`); fiksna fajl tabela opserviranje (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) vraća nulu pod `epoll`.

### TCP трансфер и кернел енкрипција

- Након укључивања `tcp` карактеристике, `LinuxDriver` имплементира `TcpDriver`, обухвата `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (подржава TFO повезивање), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` и `tcp_shutdown`.
- Када су истовремено укључени `tcp` и `ktls`, извозе се `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` константе и `TlsCryptoInfo` серијске структуре, `LinuxSock` обезбеђује употребљив `AsKtlsFd` за убацивање примајућих/слајућих кључева у кернел.

### UDP батчно прање и сегментна агрегација

Потребно укључити `udp` карактеристику.

- `LinuxDriver` имплементира `UdpDriver`, укључујући синхрону конфигурацију (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхрону једно-пакет и батчно прање/слање (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) и неблокеријуће брзе путање (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Максимум по батчу је 64 датаграма, GSO једно-пакетно оптерећење максимум по породици протокола конвергира на IPv4 65507 бајта / нативни IPv6 65487 бајта (`gso_max_seg` проба неуспех или повлачење враћа 1); када кернел не подржава `UDP_SEGMENT` или грешка преко лимита, аутоматски се дели или пребацује на `sendmmsg` путање слања.

### Unix домен сокетови

Потребно укључити `uds` карактеристику.

- `LinuxDriver` имплементира `UdsDriver`, обезбеђује `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` и `uds_shutdown`, подржава путање и апстрактни називни простор сокетова.

### Операције над датотекама и нула-копирање слање

- Kada je uključen `fs` feature, eksportuje se `LinuxFile` (`raw_fd` i `AsRawFd`); `LinuxDriver` implementira `FsDriver`: `Cap::direct_io` je true, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (pod `io_uring` `SyncMode::Data` i `SyncMode::Barrier` idu na `IORING_FSYNC_DATASYNC`, pod `epoll` odgovara `fdatasync`, `SyncMode::Full` ide na `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, kao i `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Kada su istovremeno uključeni `fs` i `tcp`, `LinuxDriver` implementira `SendFileDriver::send_file_raw`: `io_uring` kešira per-core par pipeova i korišćenjem `splice` asinhrono prenosi fajl range do stream socketa, `epoll` umesto toga koristi `sendfile(2)` za isti zero-copy send.
- `io_uring` podržava fiksne buffere: `register_buf_li` registruje `IORING_REGISTER_BUFFERS` sa `IoSliceRaw` listom, `file_read_fixed_at` i `file_write_fixed_at` idu na `READ_FIXED` / `WRITE_FIXED` po slot indeksu, uštedevši lock-page overhead po transferu; `unregister_buf_li` deregistriše, driver析构 takođe automatski deregistriše pre zatvaranja prstena.
- `register_buf_li` je `unsafe` metoda: tokom registracije adresa i dužina buffera moraju ostati validni, ne mogu biti oslobođeni niti re-allocirani. `epoll` pozadina nema fiksnu buffer tablicu; registracija vraća `Unsupported`, deregistracija je no-op.

### Не-Linux крос-изградња

Na ne-Linux ciljevima se ne eksportuju driveri, mrežni ni fajlni tipovi; telo crate-a je prazno, obezbeđujući da gornja radna oblast može završiti cross-platform kompajliranje i provere na macOS, Windows i sličnim okruženjima.
