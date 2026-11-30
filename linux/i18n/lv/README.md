[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio izpildes laika Linux ainas daļa, tieši realizēta uz `io_uring` kodola saskarnes, nodrošinot viena kodola izpildes ciklam topoloģijas noteikšanu, jauktu modināšanu, fiksētus faila spraudņus, TCP, kodola TLS, UDP partiju apstrādi un segmentu agregāciju, Unix domēna ligzdas un failu asinhronās primitīvus.

Pabeigti kodola pieprasījumi līdz atgriešanai turpina turēt buferi un apraksta stāvokli, savukārt parastās sistēmas vītnes nenorīt nevienam gredzenam. `hio_linux` fiksē gredzena instanci, ceļā esošos spraudņus un buferu rezervu uz viena darba kodola, vienīgi starp vītnēm koplietojot modināšanas rokturus `LinuxWake`; modināšana prioritāri izmanto kopīgo atomāro modrības karoti, tā paša procesa darba kodols var tieši caur ziņu gredzenu piegādāt pabeigtības notikumu.

## Galvenās iezīmes

- Nulles enkapsulācijas kodola saskarne: sūtījuma rindas ieraksti, pabeigtības rindas ieraksti un kopīgais gredzena galvene ir kodola ABI byte-līmenī kartēti, validēti ar kompilācijas laika izmēra un nobīdes apgalvojumiem, bez trešo pušu enkapsulācijas bibliotēkām.
- Pakāpenīga īpašumu saskaņošana: gredzena inicializēšana atkarībā no kodola versijas atbalsta līmeņa atgriežas pie `EINVAL` zīmēm; operatora kodu izpēte un gredzena aprakstītāju reģistrācija tiek centīgi aktivizētas, un trūkuma gadījumā atgriežas pie universālā ceļa.
- Jauktā starp-kodolu modināšana: `LinuxWake` tur modrības karoti, `eventfd` un mērķa gredzena aprakstītāju; ja mērķa kodols nav bezdarbībā, sistēmas izsaukums netiek aktivizēts, starp darba kodoliem prioritāri izmanto `IORING_OP_MSG_RING` nulles roktura piegādi, parastās vītnes atgriežas pie `eventfd`.
- Asinhrona atcelšana un bāreņu atgūšana: `OpFuture` ceļā esošajā stāvoklī, kad tiek atlaists, nodod bufera īpašuma tiesas spraudņa kontekstam un izveido asinhronu atcelšanas rindu, pēc kodola aizkavētā atgriešanas izlaiž bufera zonu, buferu gredzena aizņēmuma bloku vai jauno saņemšanas aprakstītāju.
- Vienreizējā iesniegšanas gaida: atmodināšanas polinga un starpprodukta iesniegums nonāk kodolā kopā ar to pašu `submit_and_wait(1, ...)`; gaidīšanas kārtas vairs nenošauj papildu sistēmas izsaukumu iesniegumam.
- Pagaidu buferu atkārtota izmantošana: īsa ceļa atvēršana un maza izkliedētā apvienošana koplieto vadītājā esošo `ScratchPool`; ceļa buferi un `iovec` tabula tiek atkārtoti izmantoti katra kārtā, un bezdarbības laikā atpakaļgūšana notiek ar plūsmas regulējumu pēc rezervēšanas limitam.
- Vienreizēja vietas meklēšana: pabeigšanas notikums izmanto vienu `get_checked_mut`, vienlaikus pārbaudot paaudzi un iegūstot vietu; atbrīvotas vai beigušās pabeigšanas tiek tieši izmestas, tabulu netiek saskata otrreiz.
- Sinhrona destrukcija: `LinuxFile` un `LinuxSock` koplieto vienkodola `Rc<OwnedFd>`; katra procesa darbība tur klonu; `Drop` caucam noklusējuma `file_drop` / `sock_drop` atcelšanas drošībā atbrīvo izsauces vārtā, neiekļaujot uzdevumus rindā.
- Kondicionāla bezdarbības atpakaļgūšana: `has_dirty_reclaim` tiek iestatīta kā patiesa tikai tad, ja slānī ir atbrīvojamas lapas, reģistrēta atpakaļgūšanas āķa, vai starpprodukta buferis pārsniedz rezervēšanas limitu; tukšgājiņa cikls līdz ar to var bezgalīgi bloķēties, ne tukšgājot.
- Ortogonālas īpašumu sekcijas: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` katrs atsevišķi vārtu kontrolēts kompilēšanā; ne-Linux mērķi joprojām tiek veiksmīgi kompilēti, izlaistā tikai `LinuxError`.

## Īpašumu vārtu kontrole

| Īpašuma nosaukums           | Kopā ieslēgts                            | Jaunas iespējas                                                                                                                                                    |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Noklusējuma tukšais īpašums | Nav                                      | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                                               |
| `net`                       | Nav                                      | Reti fiksēto faila spraudņu tabula, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                                                  |
| `tcp`                       | `net`                                    | `TcpDriver` realizācija, buferu gredzena pārvaldīta saņemšana (ieskaitot `ENOBUFS` pārpilnības aizpildīšanu) un `SEND_ZC` nulles kopēšanas rakstīšanas atgriešanās |
| `ktls`                      | Nav (prasīt vienlaikus iedarbināt `tcp`) | `SOL_TLS` / `TCP_ULP` atslēgu uzstādīšana un `AsKtlsFd`                                                                                                            |
| `udp`                       | `net`                                    | `UdpDriver` realizācija, 64 pakšu partiju sūtīšana un saņemšana, GSO/GRO segmentu agregācija un neblokējošā sprādziena ātrā ceļa                                   |
| `uds`                       | `net`                                    | `UdsDriver` realizācija, `AF_UNIX` ceļi un abstrakto ligzdu asinhrona savienojuma izveide un saziņa                                                                |
| `fs`                        | Nav                                      | `LinuxFile`, `FsDriver` fiksēta punkta lasīšana un rakstīšana, `O_DIRECT`, `fsync`/`fdatasync`, iepriekšēja rezervēšana un katalogu pārvaldība                     |

Vienlaikus ieslēdzot `fs` un `tcp`, `LinuxDriver` papildus realizē `SendFileDriver`, izmantojot cauruļu rezervu, lai ar `splice` veic nulles kopēšanas pārsūtīšanu no faila uz ligzdu.

## Failu izkārtojums

- `src/lib.rs`: moduļu organizācija, īpašumu vārtu kontrole un crate saknes publiskā izlaiste.
- `src/error.rs`: `LinuxError` un pāreja uz `io::Error`.
- `src/topo.rs`: `LinuxTopo` topoloģijas interpretācija (sekojot cgroup/cpuset kvotām) un `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` kodola struktūras, konstantes, `op_code` un sistēmas izsaukumu enkapsulācija.
- `src/uring/ring.rs`: gredzena atmiņas kartēšana, sūtījuma un pabeigtības kursoru virzīšana.
- `src/uring/mod.rs`: `LinuxPlatform` un `LinuxDriver` notikumu cikla realizācija.
- `src/wake.rs`: atomārā modrības karote, `eventfd` un ziņu gredzena modināšanas realizācija `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` atcelšanas atgūšanas stāvokļa mašīna un laika limitu primitīvas.
- `src/net.rs`: reti fiksētie faila spraudņi, `LinuxSock`, `UnboundSock`, `LinuxBufPool` un `NetDriver`.
- `src/bufring.rs`: kodolā reģistrēts buferu gredzens `PbufRing` un spraudņu atgūšana.
- `src/tcp.rs`: `TcpDriver`, vektoru sūtīšana un saņemšana un `MSG_FASTOPEN` savienojuma izveide.
- `src/tcp_zc.rs`: pārvaldīta saņemšana, buferu gredzena `ENOBUFS` pašatjaunošana un `SEND_ZC` nulles kopēšanas sūtīšana.
- `src/ktls.rs`: `SOL_TLS` atslēgu struktūras un `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO vadības ziņu kodēšana un atkodēšana un automatizēta atgriešanās pie neticamajiem kodoliem.
- `src/uds.rs`: `UdsDriver` un bāreņu savienojumu saņemšanas aprakstītāju atgūšana.
- `src/fs.rs`: `LinuxFile` un `FsDriver` pilna asinhrono failu, katalogu un sinhronizācijas primitīvu kopums.
- `src/splice.rs`: cauruļu rezerves pārvaldība un `SendFileDriver`.
- `examples/wake_cancel.rs`: starp-vītnes modināšana, asinhrona tukša darbība un laika limita bufera atgriešanas demonstrācija.

## Lietošana un saskarnes

Tālāk izvērstais pilnībā izpildāms piemērs atbilst `examples/wake_cancel.rs`:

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

### Pamata vadītājs un starp-kodolu modināšana

- `LinuxPlatform` realizē `Platform`, ar `new_driver` izveido šai vītnei piesaistītu `Rc<LinuxDriver>` un starp vītnēm pārnēsājamo `LinuxWake`.
- `LinuxDriver` implementē `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) un sniedz `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` kā arī stāvokļa novērošanas metodes (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` realizē `RemoteWake`, `wake` paredzēts parastām vītņām, `wake_from_core` izsaukošajā vītnē, kas tur vadītāju, prioritāri izmanto ziņu gredzena tiešo piegādi.
- `op_code` atklāj iekšējos uztvereķus izmantojamās `io_uring` operatora kodu konstantes.

### Topoloģijas noteikšana un pulkstenis

- `LinuxTopo` realizē `Topology`, lasa sistēmas CPU, NUMA mezglus, hiperšķēluma grupas un cpuset/cgroup ierobežojumus un sniedz kodola afinitātes piesaisti.
- `LinuxClock` realizē `Clock`, `mono_now_ns` atgriež monotono nanosekundo laika zīmogu.
- `platform::IS_NATIVE` norāda, vai pašreizējā uzbūve ir vērsta uz Linux platformu.

### Vispārīgas ligzdas un fiksēto failu tabula

Nepieciešams ieslēgt `net` īpašumu.

- `UnboundSock` enkapsulē konkrētam `io_uring` gredzenam neiespiedumu pamatligzdas aprakstītāju (realizē `AsRawFd` un `AsFd`, `domain` / `sock_type` parāda protokola ģimeni un tipu), ko var pārvietot uz mērķa kodolu ar `sock_adopt`.
- `LinuxSock` piesaistījis izvēles fiksētus faila spraudņu indeksus (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), ar īpašuma tiesu destrukciju automātiski dēlējot spraudni un aizverot aprakstītāju.
- `LinuxBufPool` un `LinuxManagedBuf` sniedz lapu arēnā pārvaldītu saņemšanas buferu; atbalsta kodola buferu gredzena reģistrāciju (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` implementē `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, noklusējuma `sock_drop`) un sniedz fiksēta failu tabulas novērošanas un polinga saskarni (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### TCP pārsūtīšana un kodola šifrēšana

- Ieslēdzot `tcp` īpašumu, `LinuxDriver` realizē `TcpDriver`, kas ietver `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (atbalstot TFO savienojuma izveidi), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` un `tcp_shutdown`.
- Vienlaikus ieslēdzot `tcp` un `ktls`, izlaistā `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` konstantes un `TlsCryptoInfo` struktūru sērija, `LinuxSock` sniedz pieejamo `AsKtlsFd` realizāciju, lai kodolā ievietotu sūtīšanas un saņemšanas atslēgas.

### UDP partiju apstrāde un segmentu agregācija

Nepieciešams ieslēgt `udp` īpašumu.

- `LinuxDriver` realizē `UdpDriver`, kas ietver sinhrono konfigurāciju (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinhronu vienas pakš un partiju sūtīšanu un saņemšanu (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) un neblokējošo ātro ceļu (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Vienas partijas augšējā robeža ir 64 datograme, GSO vienas pakš slodzes augšējā robeža saskaņo ar protokola ģimeni uz IPv4 65507 baītēm / natīvo IPv6 65487 baītēm (`gso_max_seg` uztvereķa neizdošana vai degraderēšanas gadījumā atgriež 1); ja kodols neatbalsta `UDP_SEGMENT` vai pārsniegšanas kļūdu, automātiski sadala vai pārtērā `sendmmsg` ceļu sūtīšanai.

### Unix domēna ligzdas

Nepieciešams ieslēgt `uds` īpašumu.

- `LinuxDriver` realizē `UdsDriver`, sniedzot `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` un `uds_shutdown`, atbalstot ceļa un abstraktā telpas ligzdas.

### Failu darbības un nulles kopēšanas sūtīšana

- Īpašības `fs` iekļaušanā tiek eksportēts `LinuxFile` (`raw_fd` un `AsRawFd`); `LinuxDriver` implementē `FsDriver`, sniedzot `direct_supported` noteikšanu, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` un `SyncMode::Barrier` izmanto `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, noklusējuma `file_drop`, kā arī `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Vienlaikus ieslēdzot `fs` un `tcp`, `LinuxDriver` realizē `SendFileDriver::send_file_raw`, kešo kodolī pāru cauruļvados un ar `splice` asinhroni pārnēsā faila intervālu uz plūstošo ligzdu.

### Ne-Linux krusteniskā uzbūve

Ne-Linux mērķos neizlaista vadītāji, tīkla un failu tipi, saglabā tikai `LinuxError` un `From<LinuxError> for io::Error`, garantējot, ka augšlīmeņa darbviete var pabeigt starppatformu kompilēšanu un pārbaudi macOS, Windows un citās vidēs.
