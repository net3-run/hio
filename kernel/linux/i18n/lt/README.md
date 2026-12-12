# hio_linux

hio vykdymo laikas Linux galinė, kartu teikianti `io_uring` baigties tipo įvykių ciklą ir `epoll` paruošties tipo įvykių ciklą; vieno branduolio vykdymo ciklui teikia topologijos aptikimą, tarp gijų budinimą, fiksuotus failų slotus, TCP, branduolio TLS, UDP partinį apdorojimą ir segmentų agregavimą, Unix srities socetukus bei failų asinchronines pirmines operacijas.

Viena paskelbta versija pagal vykdomą aplinką automatiškai renka galinę: naujas branduolys naudojasi `io_uring`, senas branduolys ar apribota konteinerio aplinka pereina prie `epoll`. Abi ciklai dalijasi tomis pačiomis viešais tipais; `LinuxDriver` ir kiekvienas rankenėlis yra kompiliacijos laikotarpiu galinės enumas, protoklo sluoksnis nereikia žinoti faktinio įgyvendinimo.

Baigties tipo branduolio užklausos iki grąžinimo visada laiko buferį ir aprašymo būseną, o įprastos sistemos gijos nepriklauso jokiame žiede. `hio_linux` žiedo įstatybą, bėgančius slotus ir buferių baseiną fiksuoja viename darbo branduolyje, tarp gijų bendrinama tik budinimo rankenėlis `LinuxWake`; budinimui prioritetu teikiamas bendras atomiškas budrumo ženklinys, to paties proceso darbo branduoliai gali tiesiogiai per žinutės žiedą pristatyti baigimo įvykius.

## Pagrindinės savybės

- Dubliuotos galinės automatinis prisitaikymas: `LinuxBackend` skiria automatines, priverstinį `io_uring` ir priverstinį `epoll`; automatiniame režime aptikimo išvada įrašoma į proceso lygio trijų būsenų kešą (nežinoma, pasiekiama, nepasiekiama). Nebesant žinomai, pirmiausia tikrinamas `io_uring_disabled`, tada faktiškai sukuriama žiedas; sėkmė žymima kaip pasiekiama, galios atmetimas – kaip nepasiekiama; esant pasiekiamai, tiesiogiai sukuriama žiedas, jei vykdymo metu neįtraukta – keičiama į nepasiekiamą; nepasiekiamai – tiesiogiai naudojamas `epoll`. Trumpalaikis išteklių trūkumas tik nukreipia, kešo nekeičia.
- Klaida – ir nukreipimas: kai `io_uring_setup` grąžina `ENOSYS`, `EPERM`, `EACCES` ar `EINVAL`, žymima kaip visam laikui nepasiekiama ir perjungiama į `epoll`; sistemose, kur `io_uring_disabled=2`, aptikimas neatliekamas. Kiti klaidos, išskyrus trumpalaikį trūkumą, perduodamos nekeičiant ir nekešuojamos.
- Rankenėlių klaidos tarp galinių kyla iškart: perduodant `epoll` ciklo socetuką ar failą į `io_uring` variklį gauti `InvalidInput`, nepriklausančio šiam ciklui aprašymo neliečiama.
- Branduolio sąsaja be apvalkalų: pateikimo eilės elementai, užbaigimo eilės elementai ir bendrosios žiedo galvutės atvaizduojami baitas į baitą pagal branduolio ABI, o suderinamumą tikrina kompiliavimo metu atliekami dydžių ir poslinkių patvirtinimai; trečiųjų šalių apvalkalų bibliotekos nenaudojamos.
- Laipsniškas galimybių derinimas: inicijuojant žiedą, atsižvelgiant į branduolio versijos palaikymą, nuosekliai atsisakoma vėliavų, sukeliančių `EINVAL`; operacijų kodų tyrimas ir žiedo deskriptoriaus registravimas vykdomi stengiantis juos įjungti, o jų nesant grįžtama į bendrąjį kelią.
- Hibridinis pažadinimas tarp branduolių: `LinuxWake` saugo budrumo vėliavą, `eventfd` ir tikslinio žiedo deskriptorių; jei tikslinis branduolys nemiega, sistemos iškvietimas neatliekamas, tarp darbinių branduolių pirmenybė teikiama perdavimui per `IORING_OP_MSG_RING` be deskriptoriaus, o įprastos gijos naudoja `eventfd`.
- Asinchroninis atšaukimas ir našlaičių išteklių atsiėmimas: kai `OpFuture` sunaikinamas operacijai vis dar vykstant, buferio nuosavybė perduodama lizdo kontekstui ir į eilę įtraukiamas asinchroninis atšaukimas; branduoliui vėliau grįžus, atlaisvinamas buferis, buferių žiedo pasiskolintas blokas arba naujai gautas deskriptorius.
- Vienkartinis siuntimo laukimas: prabudimo apklausa ir stagedas siuntimas per tą patį `submit_and_wait(1, ...)` patenka į branduolį, laukimo ciklas nebeatlieka papildomo sisteminio skambučio siuntimui.
- Laikinų buferių iš naujo naudojimas: trumpo kelio atidarymas ir maži išsklaidyti/surinkti duomenys vairuotoje dalijasi `ScratchPool`, kelio buferis ir `iovec` lentelė iš naujo naudojamos kiekviename cikle, laisvu atveju atgaivinamos pagal išlaikymo limitą.
- Vieno langelio paieška: pabaigos įvykiai vienu `get_checked_mut` vienu metu patikrina kartą ir gauna langelį, išleisti arba pasibaigę pabaigos įvykiai tiesiog metami, kartotinės lentelės paieškos nevykdomos.
- Sinchroninis dekonstravimas: `LinuxFile` ir `LinuxSock` dalinasi vieno branduolio `Rc<OwnedFd>`, nebaigtos operacijos kiekviena laiko kloną; `Drop` per numatytą `file_drop` / `sock_drop` šaukiančioje gijoje atšaukimai saugiai išleidžia, uždavinių nededa į eilę.
- Sąlyginis laisvo laiko atgaivinimas: `has_dirty_reclaim` nustatomas tiesa tik tuomet, kai slab'e pasirodo atgaivinami puslapiai, registruota atgaivinimo kablis arba laikinas buferis viršija išlaikymo limitą, todėl tuščias ciklas gali begaline blokuojasi, bet nebebukla.
- Statmenos funkcijų dalys: `uring`, `poll` bei `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` – kiekviena nepriklausomai vartuota kompiliacija; ne-Linux tikslais kompiliuojama tuščia biblioteka, užtikrinant, kad viršutinė darbo erdvė galėtų atlikti tarp platformų patikras.
- Aparatinės ir aplinkos aptikimas: `tune` modulis skaito `topology/core_type` ir `cpu_capacity`, kad atskirtų Perf/Eff branduolius (jei failas neegzistuoja arba reikšmė nežinoma – visi laikomi Perf), per šio proceso cgroup v2 `cpu.max` (arba v1 `cpu,cpuacct` montavimo `cpu.cfs_quota_us`) protėvių grandinę nustato CPU kvotą, o iš ACPI platformos lygio ar baterijos būsenos nustato žemos galios režimą; `profile_env` rezultatus surašo į `ProfileEnv`. `probe_eff_cpu_li` tame pačiame aptikime duoda energiją taupančių branduolių sąrašą, `confine_eff_cpu` blokuojančius darbininkus riboja šia aibe, `bind_local_numa` pirmajam leidžiamam branduoliui nustato `MPOL_PREFERRED` jo NUMA mazgams; šoninkai, jau turintys topologiją, `bind_local_numa_node` tiesiogiai nurodo mazgą; kai branduolys nepalaiko, teisės nepakankamos arba mazgas už ribų – grąžinama `false`, klaida nekyla.
- Bendros Linux pirminės operacijos: topologija, laikrodis, signalų variklis, partinis katalogų nuskaitymas, proceso kūrimas, bendra atmintis, failų stebėjimas ir branduolio TLS centralizuotai įgyvendinti [hio_linux_sys](https://docs.rs/hio_linux_sys); šis crate atlieka tik kontrakto prisijungimą ir pakartotinį eksportavimą.

## Galimybių valdymas

| Funkcijos pavadinimas | Kartu įjungiami | Nauji gebėjimai |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Numatytos funkcijos | `uring`, `poll` | Galima pasirinkti dvi galines |
| `uring` | – | `io_uring` baigties tipo ciklas, žali žiedo operacijų kodai `op_code` |
| `poll` | `hio_epoll` | `epoll` paruošties tipo ciklas |
| `net` | – | Abiem galinėms bendri `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`; `io_uring` fiksuota failų lentelė |
| `tcp` | `net` | `TcpDriver`; `io_uring` buferių žiedo prižiūrimi priėmimai (įskaitant `ENOBUFS` papildymą) ir `SEND_ZC`, `epoll` paruošties varomi siuntimai ir priėmimai |
| `ktls` | – | `SOL_TLS` / `TCP_ULP` raktų įrengimas; įjungus kartu `tcp`, `LinuxSock` įgyvendina `AsKtlsFd` |
| `udp` | `net` | `UdpDriver`, 64 paketų partinis siuntimas ir priėmimas, neblokuojantis smūgio greitas kelias; `io_uring` dar GSO/GRO segmentų agregavimas |
| `uds` | `net` | `UdsDriver` įgyvendinimas, `AF_UNIX` keliai ir abstraktūs socetukai, asinchroninis kūrimas ir siuntimas-priėmimas |
| `fs` | – | `LinuxFile`, `FsDriver` fiksuotų taškų skaitymas ir rašymas, `O_DIRECT`, `fsync`/`fdatasync`, rezervavimas ir katalogų valdymas |
| `signal` | – | `SignalDriver`, `LinuxSignal`; abiem galinėms bendri `sigaction` apdorotuvai ir budinimo aprašymo slotai |
| `shm` | – | `ShmDriver` ir `LinuxShm` |
| `proc` | – | `ProcSpawnDriver`, `proc_spawn` ir `proc_kill` |
| `tty` | – | `TtyDriver` ir `LinuxRawGuard` |
| `watch` | – | `WatchDriver`, katalogo stebėjimas, proceso baigimo laukimas ir žalių aprašymų laukimas |

Būtina bent viena – `uring` ar `poll` –, kitaip Linux tikslais kompiliacija pavyks. Įjungus tiek `fs`, tiek `tcp`, `LinuxDriver` papildomai įgyvendina `SendFileDriver`: `io_uring` naudoja vamzdžių baseino `splice`, `epoll` – `sendfile`.

## Failų išdėstymas

Šis crate palaiko tik galinės pasirinkimą ir portuojamą rankenėlių sluoksnį; abiejų įvykių ciklų įgyvendinimai yra atitinkamų galinių crate'uose.

- `src/lib.rs`: modulių organizavimas, galimybių valdymas ir vieši crate šaknies eksportai.
- `src/tune.rs`: P/E branduolių tipai ir energiją taupančių branduolių sąrašas, cgroup CPU kvota, žemos galios būsena ir NUMA vietinio prisijungimo aptikimas.
- `src/select/mod.rs`: `LinuxBackend` pasirinkimas, vienkartinis aptikimas, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` ir rankenėlių enumų kontrakto perdavimas.
- `src/select/net.rs`: Abiem galinėms bendri `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, taip pat `LinuxSock` `AsKtlsFd` raktų įrengimas.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Kiekvieno variklio kontraktai pagal dabartinę galinę perkeliami į `io_uring` arba `epoll`.
- Topologija, laikrodis, signalų variklis, partinis katalogų nuskaitymas, proceso kūrimas, bendra atmintis, failų stebėjimas ir branduolio TLS įgyvendinti hio_linux_sys; crate šaknis tik pakartotinai eksportuoja `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` ir kTLS sąsajas.
- `io_uring` baigties tipo įgyvendinimas (branduolio ABI, žiedas, atšaukimas, budinimas, socetukai, buferių žiedas ir failų pirminės operacijos) yra [hio_uring](https://docs.rs/hio_uring).
- `epoll` paruošties tipo įgyvendinimas yra [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: pažadinimo tarp gijų, asinchroninės tuščiosios operacijos ir buferio grąžinimo pasibaigus skirtajai trukmei demonstracija.

## Naudojimas ir sąsajos

Toliau pateiktas visas veikiantis pavyzdys atitinka `examples/wake_cancel.rs`:

```rust
//! Mišrus budinimas, asinchroninis tuščias veiksmas ir laiko limito buferio grąžinimas viename Linux įvykių cikle.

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

  /// Demonstracijos vykdymas.
  pub fn run() -> io::Result<()> {
    // Žali tuščias veiksmas ir laiko limito slotai egzistuoja tik baigties galinėje.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Įprastos sistemos gijos nevaldo žiedo, todėl gali tik didinti įvykių skaitiklį.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asinchroninis tuščias veiksmas baigiamas per tą patį ciklą.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Laiko limitas laiko buferį gyvą, pasibaigus terminui grąžinamas nekeičiant.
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

### Galinės pasirinkimas

- `LinuxBackend::Auto` numatyta – automatinis aptikimas: aplinkos kintamasis `HIO_LINUX_BACKEND` turi prioritetą, tada skaitomas `/proc/sys/kernel/io_uring_disabled`, galiausiai atliekama viena faktinė `io_uring_setup` patikra; sėkmingai sukurtas žiedas iškart naudojamas, papildomas aptikimo žiedas nesukurti.
- `HIO_LINUX_BACKEND` priima `auto`, `uring`, `io_uring`, `epoll` ir `poll`; kitos reikšmės grąžina `InvalidInput`.
- `LinuxDriver::with_backend` leidžia eksplicitiškai pasirinkti galinę; neįtraukta kompiliacijos metu galinė grąžina `Unsupported`.
- `LinuxDriver::backend` grąžina faktiškai naudojamą `IoUring` ar `Epoll`.
- `LinuxPlatform::new_driver` ekvivalentu `LinuxDriver::new`, naudojamas automatinis režimas.

### Pagrindinė tvarkyklė ir pažadinimas tarp branduolių

- `LinuxPlatform` įgyvendina `Platform`, o `new_driver` sukuria su dabartine gija susietą `Rc<LinuxDriver>` ir tarp gijų perduodamą `LinuxWake`.
- `LinuxDriver` įgyvendina `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), taip pat `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` bei būsenos stebėjimo metodus (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). `epoll` galinėje nėra žaliųjų žiedo slotų – šie stebėjimo metodai grąžina nulį arba `false`, siuntimo metodai – `Unsupported`.
- `LinuxWake` įgyvendina `RemoteWake`; `wake` skirta įprastoms gijoms, `wake_from_core` – kai skambučio gija valdo variklį ir abu galai yra `io_uring` – prioritetu tiesiogiai per žinutės žiedą, kitaip – nukreipimas į `eventfd`.
- `op_code` atskleidžia `io_uring` operacijų kodų konstantas, naudojamas vidinėms patikroms.

### Topologijos nustatymas ir laikrodis

- `LinuxTopo` įgyvendina `Topology`, nuskaito sistemos CPU, NUMA mazgų, hipergijų grupių ir cpuset/cgroup apribojimų informaciją bei leidžia pririšti prie branduolių pagal giminingumą.
- `LinuxClock` įgyvendina `Clock`, o `mono_now_ns` grąžina monotoninę nanosekundžių laiko žymę.
- `platform::IS_NATIVE` nurodo, ar dabartinė konstrukcija skirta „Linux“ platformai.

### Bendrieji lizdai ir fiksuotų failų lentelė

Reikia įjungti `net` galimybę.

- `UnboundSock` apsupa dar neprisijungtą prie konkretaus įvykių ciklo žemi socetuko aprašymą (įgyvendina `AsRawFd` ir `AsFd`, `domain` / `sock_type` – protoklo šeima ir tipas), per `sock_adopt` gali būti perkeltas į tikslinį branduolį.
- `LinuxSock` sudaryta iš `io_uring` arba `epoll` variantų, teikia `raw_fd`, `domain`, `sock_type` ir `detach_fd`; `io_uring` variantas dar turi fiksuoto failo sloto indeksą `fixed_idx`, savininkystės destrukcijos metu sloto registracija automatiškai panaikinama ir aprašymas uždaromas.
- `LinuxBufPool` ir `LinuxManagedBuf` teikia puslapio areno valdomą priėmimo buferių valdymą, stebima `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; `io_uring` variantas dar turi `pbuf_active`, `enobuf_cnt` ir tiesioginį `alloc`, `epoll` variantas pagal poreikį per branduolio baitų užuominas.
- Abi `LinuxDriver` galinės įgyvendina `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, numatytas `sock_drop`); fiksuotos failų lentelės stebėjimas (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll` po grąžina nulį.

### TCP perdavimas ir branduolio šifravimas

- Įjungus `tcp` galimybę, `LinuxDriver` įgyvendina `TcpDriver`, apimantį `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (palaiko jungimąsi naudojant TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ir `tcp_shutdown`.
- Kartu įjungus `tcp` ir `ktls`, eksportuojami `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` konstantos ir `TlsCryptoInfo` struktūrų šeima; `LinuxSock` suteikia tinkamą `AsKtlsFd` įgyvendinimą gavimo ir siuntimo raktams į branduolį įrašyti.

### UDP grupinis apdorojimas ir segmentų sujungimas

Reikia įjungti `udp` galimybę.

- `LinuxDriver` įgyvendina `UdpDriver`, apimantį sinchroninę konfigūraciją (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinchroninį vieno paketo ir grupinį gavimą bei siuntimą (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ir neblokuojančius greituosius kelius (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Vienoje grupėje daugiausia 64 datagramos; GSO vieno paketo naudingosios apkrovos riba pagal protokolų šeimą suvedama į 65507 baitus IPv4 / 65487 baitus grynajame IPv6 (nepavykus `gso_max_seg` patikrai arba perėjus į apribotą režimą, grąžinama 1); jei branduolys nepalaiko `UDP_SEGMENT` arba dėl ribos viršijimo grąžina klaidą, duomenys automatiškai skaidomi arba siunčiami per `sendmmsg` kelią.

### „Unix“ domeno lizdai

Reikia įjungti `uds` galimybę.

- `LinuxDriver` įgyvendina `UdsDriver`, suteikiantį `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ir `uds_shutdown`; palaikomi kelio ir abstrakčiosios vardų srities lizdai.

### Failų operacijos ir nulinio kopijavimo siuntimas

- Įjungus `fs` funkciją eksportuojamas `LinuxFile` (`raw_fd` ir `AsRawFd`), `LinuxDriver` įgyvendina `FsDriver`, `Cap::direct_io` yra true, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring` po `SyncMode::Data` ir `SyncMode::Barrier` naudoja `IORING_FSYNC_DATASYNC`, `epoll` po atitinka `fdatasync`, `SyncMode::Full` – `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, numatytas `file_drop`, taip pat `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Įjungus tiek `fs`, tiek `tcp`, `LinuxDriver` įgyvendina `SendFileDriver::send_file_raw`: `io_uring` kešuoja branduolio viduje suporuotus vamzdelius ir per `splice` asinchroniškai perneša failo intervalą į srauto socetuką, `epoll` naudoja `sendfile(2)` to paties nulio kopijos siuntimui.
- `io_uring` palaiko fiksuotus buferius: `register_buf_li` su `IoSliceRaw` sąrašas registruoja `IORING_REGISTER_BUFFERS`, `file_read_fixed_at` ir `file_write_fixed_at` per sloto indeksą naudoja `READ_FIXED` / `WRITE_FIXED`, taupant puslapių rakinimo kaštus kiekvienam pernešimui; `unregister_buf_li` atregistruoja, variklio destrukcijos metu prieš žiedo uždarymą atregistruojama automatiškai.
- `register_buf_li` yra netikslus metodas: registracijos metu buferio adresas ir ilgis turi likti galiojantys, negali būti atleisti ar perkainoti. `epoll` galinėje fiksuotų buferių lentelės nėra – registracija grąžina `Unsupported`, atregistracija – tuščias veiksmas.

### Kryžminis kompiliavimas kitoms nei „Linux“ platformoms

Ne-Linux tikslais varikliai, tinklo ir failų tipai neeksportuojami, crate kūnas tuščias, užtikrinant, kad viršutinė darbo erdvė galėtų atlikti tarp platformų kompiliaciją ir patikras macOS, Windows ir kitose aplinkose.
