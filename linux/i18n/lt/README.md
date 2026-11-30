[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio vykdymo aplinkos „Linux“ posistemis, įgyvendintas tiesiogiai naudojant žemiausio lygio `io_uring` branduolio sąsają; vieno branduolio vykdymo ciklui suteikia topologijos nustatymą, hibridinius pažadinimus, fiksuotus failų lizdus, TCP, branduolio TLS, UDP grupinį apdorojimą ir segmentų sujungimą, „Unix“ domeno lizdus bei asinchronines failų operacijų primityvas.

Užbaigimo tipo branduolio užklausos iki grįžimo išlaiko buferius ir deskriptoriaus būseną, o įprastos sistemos gijos nepriklauso jokiam žiedui. `hio_linux` žiedo egzempliorius, vykstančių operacijų lizdus ir buferių telkinius priskiria vienam darbiniam branduoliui; tarp gijų bendrinamas tik pažadinimo deskriptorius `LinuxWake`. Pažadinimui pirmiausia naudojama bendroji atominė budrumo vėliava, o to paties proceso darbiniai branduoliai gali tiesiogiai perduoti užbaigimo įvykį per pranešimų žiedą.

## Pagrindinės savybės

- Branduolio sąsaja be apvalkalų: pateikimo eilės elementai, užbaigimo eilės elementai ir bendrosios žiedo galvutės atvaizduojami baitas į baitą pagal branduolio ABI, o suderinamumą tikrina kompiliavimo metu atliekami dydžių ir poslinkių patvirtinimai; trečiųjų šalių apvalkalų bibliotekos nenaudojamos.
- Laipsniškas galimybių derinimas: inicijuojant žiedą, atsižvelgiant į branduolio versijos palaikymą, nuosekliai atsisakoma vėliavų, sukeliančių `EINVAL`; operacijų kodų tyrimas ir žiedo deskriptoriaus registravimas vykdomi stengiantis juos įjungti, o jų nesant grįžtama į bendrąjį kelią.
- Hibridinis pažadinimas tarp branduolių: `LinuxWake` saugo budrumo vėliavą, `eventfd` ir tikslinio žiedo deskriptorių; jei tikslinis branduolys nemiega, sistemos iškvietimas neatliekamas, tarp darbinių branduolių pirmenybė teikiama perdavimui per `IORING_OP_MSG_RING` be deskriptoriaus, o įprastos gijos naudoja `eventfd`.
- Asinchroninis atšaukimas ir našlaičių išteklių atsiėmimas: kai `OpFuture` sunaikinamas operacijai vis dar vykstant, buferio nuosavybė perduodama lizdo kontekstui ir į eilę įtraukiamas asinchroninis atšaukimas; branduoliui vėliau grįžus, atlaisvinamas buferis, buferių žiedo pasiskolintas blokas arba naujai gautas deskriptorius.
- Vienkartinis siuntimo laukimas: prabudimo apklausa ir stagedas siuntimas per tą patį `submit_and_wait(1, ...)` patenka į branduolį, laukimo ciklas nebeatlieka papildomo sisteminio skambučio siuntimui.
- Laikinų buferių iš naujo naudojimas: trumpo kelio atidarymas ir maži išsklaidyti/surinkti duomenys vairuotoje dalijasi `ScratchPool`, kelio buferis ir `iovec` lentelė iš naujo naudojamos kiekviename cikle, laisvu atveju atgaivinamos pagal išlaikymo limitą.
- Vieno langelio paieška: pabaigos įvykiai vienu `get_checked_mut` vienu metu patikrina kartą ir gauna langelį, išleisti arba pasibaigę pabaigos įvykiai tiesiog metami, kartotinės lentelės paieškos nevykdomos.
- Sinchroninis dekonstravimas: `LinuxFile` ir `LinuxSock` dalinasi vieno branduolio `Rc<OwnedFd>`, nebaigtos operacijos kiekviena laiko kloną; `Drop` per numatytą `file_drop` / `sock_drop` šaukiančioje gijoje atšaukimai saugiai išleidžia, uždavinių nededa į eilę.
- Sąlyginis laisvo laiko atgaivinimas: `has_dirty_reclaim` nustatomas tiesa tik tuomet, kai slab'e pasirodo atgaivinami puslapiai, registruota atgaivinimo kablis arba laikinas buferis viršija išlaikymo limitą, todėl tuščias ciklas gali begaline blokuojasi, bet nebebukla.
- Ortogonalios galimybių dalys: `net`, `tcp`, `udp`, `uds`, `fs` ir `ktls` kompiliavimas valdomas kiekvienai atskirai; kitos nei „Linux“ tikslinės platformos vis tiek kompiliuojamos įprastai ir eksportuoja tik `LinuxError`.

## Galimybių valdymas

| Galimybės pavadinimas            | Kartu įjungiama                   | Naujos galimybės                                                                                                                                                    |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Numatytoji tuščia galimybių aibė | Nėra                              | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                                                |
| `net`                            | Nėra                              | Reta fiksuotų failų lizdų lentelė, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                                                    |
| `tcp`                            | `net`                             | `TcpDriver` įgyvendinimas, valdomas paketų gavimas per buferių žiedą (įskaitant papildymą po `ENOBUFS`) ir atsarginis nulinio kopijavimo rašymo kelias su `SEND_ZC` |
| `ktls`                           | Nėra (būtina kartu įjungti `tcp`) | `SOL_TLS` / `TCP_ULP` raktų diegimas ir `AsKtlsFd`                                                                                                                  |
| `udp`                            | `net`                             | `UdpDriver` įgyvendinimas, 64 paketų grupinis gavimas ir siuntimas, GSO/GRO segmentų sujungimas ir neblokuojantis serijų greitasis kelias                           |
| `uds`                            | `net`                             | `UdsDriver` įgyvendinimas, asinchroninis `AF_UNIX` kelio ir abstrakčiųjų lizdų jungimasis, gavimas ir siuntimas                                                     |
| `fs`                             | Nėra                              | `LinuxFile`, `FsDriver` įgyvendinimas, skaitymas ir rašymas nurodytoje pozicijoje, `O_DIRECT`, `fsync`/`fdatasync`, išankstinis paskirstymas ir katalogų valdymas   |

Kartu įjungus `fs` ir `tcp`, `LinuxDriver` papildomai įgyvendina `SendFileDriver`: naudodamas vamzdžių telkinį ir `splice`, atlieka nulinio kopijavimo failo perdavimą į lizdą.

## Failų išdėstymas

- `src/lib.rs`: modulių organizavimas, galimybių valdymas ir vieši crate šaknies eksportai.
- `src/error.rs`: `LinuxError` ir konvertavimas į `io::Error`.
- `src/topo.rs`: `LinuxTopo` topologijos analizė (atsižvelgiama į cgroup/cpuset kvotas) ir `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` branduolio struktūros, konstantos, `op_code` ir sistemos iškvietimų apvalkalai.
- `src/uring/ring.rs`: žiedo atminties atvaizdavimas, pateikimo ir užbaigimo kursorių pastūmimas.
- `src/uring/mod.rs`: `LinuxPlatform` ir `LinuxDriver` įvykių ciklo įgyvendinimas.
- `src/wake.rs`: `LinuxWake`, įgyvendinantis pažadinimą atominės budrumo vėliavos, `eventfd` ir pranešimų žiedo pagalba.
- `src/cancel.rs`: `UringOp`, `OpFuture` atšaukimo ir išteklių atsiėmimo būsenų automatą bei skirtosios trukmės primityvos.
- `src/net.rs`: retieji fiksuoti failų lizdai, `LinuxSock`, `UnboundSock`, `LinuxBufPool` ir `NetDriver`.
- `src/bufring.rs`: branduolyje registruojamas buferių žiedas `PbufRing` ir lizdų atsiėmimas.
- `src/tcp.rs`: `TcpDriver`, vektorizuotas gavimas ir siuntimas bei jungimasis naudojant `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: valdomas paketų gavimas, buferių žiedo savitaisa po `ENOBUFS` ir nulinio kopijavimo siuntimas naudojant `SEND_ZC`.
- `src/ktls.rs`: `SOL_TLS` rakto struktūra ir `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO valdymo pranešimų kodavimas ir dekodavimas bei automatinis grįžimas į atsarginį kelią, kai branduolys nepalaiko reikiamų funkcijų.
- `src/uds.rs`: `UdsDriver` ir deskriptorių, gautų iš našlaičių jungčių, atsiėmimas.
- `src/fs.rs`: `LinuxFile` ir visas `FsDriver` asinchroninių failų, katalogų bei sinchronizavimo primityvų rinkinys.
- `src/splice.rs`: vamzdžių telkinio valdymas ir `SendFileDriver`.
- `examples/wake_cancel.rs`: pažadinimo tarp gijų, asinchroninės tuščiosios operacijos ir buferio grąžinimo pasibaigus skirtajai trukmei demonstracija.

## Naudojimas ir sąsajos

Toliau pateiktas visas veikiantis pavyzdys atitinka `examples/wake_cancel.rs`:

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

### Pagrindinė tvarkyklė ir pažadinimas tarp branduolių

- `LinuxPlatform` įgyvendina `Platform`, o `new_driver` sukuria su dabartine gija susietą `Rc<LinuxDriver>` ir tarp gijų perduodamą `LinuxWake`.
- `LinuxDriver` įgyvendina `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), ir pateikia `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` bei būsenos stebėjimo metodus (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` įgyvendina `RemoteWake`; `wake` skirta įprastoms gijoms, o `wake_from_core`, kai iškvietimo gija valdo tvarkyklę, pirmenybę teikia tiesioginiam perdavimui per pranešimų žiedą.
- `op_code` atskleidžia `io_uring` operacijų kodų konstantas, naudojamas vidinėms patikroms.

### Topologijos nustatymas ir laikrodis

- `LinuxTopo` įgyvendina `Topology`, nuskaito sistemos CPU, NUMA mazgų, hipergijų grupių ir cpuset/cgroup apribojimų informaciją bei leidžia pririšti prie branduolių pagal giminingumą.
- `LinuxClock` įgyvendina `Clock`, o `mono_now_ns` grąžina monotoninę nanosekundžių laiko žymę.
- `platform::IS_NATIVE` nurodo, ar dabartinė konstrukcija skirta „Linux“ platformai.

### Bendrieji lizdai ir fiksuotų failų lentelė

Reikia įjungti `net` galimybę.

- `UnboundSock` apgaubia žemesnio lygio lizdo deskriptorių, nepririštą prie konkretaus `io_uring` žiedo (įgyvendina `AsRawFd` ir `AsFd`, o `domain` / `sock_type` leidžia peržiūrėti protokolų šeimą ir tipą); `sock_adopt` leidžia jį perkelti į tikslinį branduolį.
- `LinuxSock` turi pasirenkamą fiksuoto failo lizdo indeksą (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`); sunaikinus objektą kartu su jo nuosavybe, lizdas automatiškai išregistruojamas, o deskriptorius uždaromas.
- `LinuxBufPool` ir `LinuxManagedBuf` suteikia puslapių arenomis valdomus gavimo buferius; palaikoma buferių žiedo registracija branduolyje (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` įgyvendina `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, numatytą `sock_drop`), ir pateikia fiksuotos failų lentelės stebėjimo ir apklausos sąsajas (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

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

- Įjungus `fs` savybę eksportuojamas `LinuxFile` (`raw_fd` ir `AsRawFd`), `LinuxDriver` įgyvendina `FsDriver`, pateikia `direct_supported` tyrimą, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` ir `SyncMode::Barrier` eina per `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, numatytą `file_drop`, bei `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Kartu įjungus `fs` ir `tcp`, `LinuxDriver` įgyvendina `SendFileDriver::send_file_raw`: podėlyje laiko branduolyje suporuotus vamzdžius ir per `splice` asinchroniškai perkelia failo intervalą į srautinį lizdą.

### Kryžminis kompiliavimas kitoms nei „Linux“ platformoms

Kitose nei „Linux“ tikslinėse platformose neeksportuojami tvarkyklės, tinklo ir failų tipai; išlieka tik `LinuxError` ir `From<LinuxError> for io::Error`, todėl aukštesniojo lygmens darbo sritį galima kompiliuoti ir tikrinti skirtingoms platformoms „macOS“, „Windows“ ir kitose aplinkose.
