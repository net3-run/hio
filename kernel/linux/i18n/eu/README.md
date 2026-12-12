# hio_linux

hio exekutatze-unearen Linux atzeko planoa, `io_uring` osatze-estilo gertaera-zikloa eta `epoll` prest-estilo gertaera-zikloa aldi berean emanez; nukle bakarreko exekuzio-zikloarentzat topo-detekzioa, hila arteko oihartzuna, fitxategi finko slotak, TCP, kernel TLS, UDP parteka-prozesatzea eta segmentu-agregazioa, Unix domeinu soketeak eta fitxategi asinkro primitiboak eskainiz.

Argitalpen bakoitzak exekuzio-ingurunearen arabera automatikoki atzeko planoa hautatzen du: kernel berriek `io_uring` erabiltzen dute, zaharrek edo murriztutako kontainerrek `epoll`-era itzultzen dira. Bi zikloek publizitza-ak mota berak partekatzen dituzte; `LinuxDriver` eta eskuineko euskarri guztiak konpilazio-unean atzeko planoko enum-ak dira, protokolo gerokatza ez du ezarpenaren zehaztasunik jakitea behar.

Osatze-estiloeko kernel eskaerek buferak eta deskribazio-egoera mantentzen dituzte itzulita arte; sistemaren hila arruntak ez du ziklorik. `hio_linux`-k ziklo-instantzia, zorian dauden slotak eta bufer-poola lan-nukle bakarrean finkatzen ditu, eta hila artean partekatzen den oihartzun-eskuineko euskarria `LinuxWake` da; oihartzuna lehenetsiz modu atomiko partekatuko esan-leiagatik doa, prozesu bereko lan-nukleak mezuen ziklotik gertaera-osatzea zuzenean bidali dezake.

## Ezaugarri nagusiak

- Atzeko planen bikoiztze automatikoa: `LinuxBackend`-k automatikoa, `io_uring` behartua eta `epoll` behartua bereizten ditu; auto-moduak detekzio-emaia prozesu mailako hirutasuneko lehenetsi-biltegian gordetzen du (ezezaguna, erabilgarria, erabilgarri ez). Ezezaguna denean, `io_uring_disabled` lehenik egiaztatu eta gero ziklo erreal bat sortu; arrakastaz, erabilgarri gisa idatzi, gaitasun ukera erabilgarri ez gisa; erabilgarra denean zikloa zuzenean sortu, exekuzio-unean desgaituta badago erabilgarri ez gisa idatzi; erabilgarri ez denean zuzenean `epoll`-ra jo. Baliabide faltun bat-batena bakarrik itzulera egiten du, lehenetsi-biltegia ez aldatuz.
- Failarekin itzulera: `io_uring_setup`-ek `ENOSYS`, `EPERM`, `EACCES` edo `EINVAL` itzuliko badu, irazteke erabilgarri ez gisa markatu eta `epoll`-ra aldatu; `io_uring_disabled=2` duten sistemetan ez da detekziorik egiten. Baliabide faltun bestelako erroreak alda gabe gora igotzen dira eta ez dira lehenetsi-biltegian gordetzen.
- Euskarriek atzeko planen artean berehala akatsa: `epoll` zikloaren sokeeta edo fitxategi bat `io_uring` gidariari ematea `InvalidInput` ematen du; ziklo horrenak ez diren deskriptorerak ukitu gabe.
- Nukleo-interface zuriak, zaparraztakerik gabe: bidalketa-ilarako elementuak, osapen-ilarako elementuak eta partekatutako erre-habeak nukleo ABIan byte-z-byte mapatuak, konpilazio-denborako tamaina eta desplazamendu-asserzioek egiaztatuz, hirugarrenen inguratze-libururik gabe.
- Ezaugarri hitzartze graduala: erre-hasieratzeak nukleo-bertsioaren euskararen arabera `EINVAL` banderak atzera erakusten ditu, eragiketa-kode detekzioa eta erre-deskribatzaile erregistroa ahal den heinean gaituta, falta bada bide orokorrera itzulita.
- Nukle arteko despertaketa hibrida: `LinuxWake`-k esnari-ikurra, `eventfd` eta helburu erre-deskribatzailea edaten ditu; helburu nuklea lo egonez gero ez du deitu-sistema eragiten, nukle lan artean `IORING_OP_MSG_RING` zero-ekoizpen mezuen bidez gureago da, ohiko hilek `eventfd`-ra itzultzen dira.
- Asinkro-utzi eta orpha-berreskuratzea: `OpFuture` airean dagoen egoera baztertzean bufer-jabetza txoko-testuingurura igarotzen du eta asinkro-utzi ilaratzen du, nukleo-atzerapen-itzulian buferak, bufer-erre maletak edo jasotze-deskribatzaile berriak askatzen ditu.
- Bidalketa bakarreko itxaroten: dezarpen-polinkea eta behin-behineko bidalketa `submit_and_wait(1, ...)` deitu berean sartzen dira nukleora; itxaroten rola ez du bidalketak sistema-deitura gehigarri bat ordaintzen.
- Buffer behin-behinekoak berriro erabiltzea: bide laburreko irekierak eta sakabanatu-pilatu txikiak gidatzaileko `ScratchPool` partekatzen dute; bide-buffer eta `iovec` taulak rolen arabera berriro erabiltzen dira, eta inaktiboan mantentze-mugara arte berreskurtzen dira.
- Slot bakarreko bilaketa: amaitu-gertaerak `get_checked_mut` deitu bakarriz kudea aldi berean egiaztatzen du eta slot lortzen du; askatutako edo iraungitutako amaituak zuzenean baztertzen dira, taula berriro bilatu gabe.
- Desagerpen sinkronikoa: `LinuxFile`-k eta `LinuxSock`-k nukle bakarreko `Rc<OwnedFd>` partekatzen dute; bidalean dauden eragiketa bakoitzak kopuru bat darama; `Drop`-k lehenetsitako `file_drop` / `sock_drop` bidez deitu-hiletan seguru deuseztatzen du, ez du zereginak ilaratzen.
- Inaktibo-baldintzatuko berreskura: `has_dirty_reclaim` soilik egia jartzen da slab-ek berreskura daitekeen orriak agertzen direnean, berreskura-hookak erregistratuta badaude, edo behin-behineko buffer-a mantentze-muga gainditzen duenean; bukle hutsa mugagabe blokeatu dezake huts egin gabe.
- Ezaugarri ortogonaleen mataldiak: `uring`, `poll` eta `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` konpilatzen dira bereizita; ez-Linux helburuetan liburu hutsa konpilatzen da, goiko mailako lan-guneak platforma arteko egiaztapena burutzeko.
- Hardware eta ingurune detekzioa: `tune` modulak `topology/core_type` eta `cpu_capacity` irakurtzen ditu Perf/Eff nukleak bereizteko (fitxategia falta bada edo balioa ezezaguna bada, guztia Perf gisa tratatzen da), prozesu honen cgroup v2-ren `cpu.max`-en (edo v1 `cpu,cpuacct` muntaipean `cpu.cfs_quota_us`) aintzinda katean CPU kotaketa egiaztatzen du, eta ACPI plataforma mailatik edo bateria egoeratik bide baxuko modua detektatzen du; `profile_env` emaitza `ProfileEnv` gisa osatzen du. `probe_eff_cpu_li` detekzio berean energia-efizientziako nukle zerrenda ematen du, `confine_eff_cpu` blokeatutako langileak multzo horretan mugatzen ditu, `bind_local_numa` lehen onartutako nuklearen NUMA nodoarentzat `MPOL_PREFERRED` ezartzen du, topologia dagoen deilek `bind_local_numa_node` erabiltzen dute nodoa zuzenean adierazteko; kernelak ez badu eusten, baimen eskasi edo nodoa muga kanpoan bada `false` itzultzen du, failatu gabe.
- Linux primitibo partekatuek: topologia, ordua, seinale motorra, zuzeneko direktorio eskanatzea, prozesu jaiotzea, memoria partekatua, fitxategi-ikuskapena eta kernel TLS [hio_linux_sys](https://docs.rs/hio_linux_sys) moduan zentralizatuta inplementatuta daude; crate honek kontratu lotura eta berriro esportazioa egiten ditu soilik.

## Ezaugarri-banderek

| Ezaugarri izena | Loturazkoa | Gaitasun berria |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Lehenetsitako ezaugarriak | `uring`, `poll` | Atzeko planen bikoiztzea aukeragarria |
| `uring` | Ez | `io_uring` osatze-estilo zikloa, ziklo eragiketa kode arrunta `op_code` |
| `poll` | `hio_epoll` | `epoll` prest-estilo zikloa |
| `net` | Ez | Bi atzeko planek partekatzen duten `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`; `io_uring` fitxategi finko slota-taula |
| `tcp` | `net` | `TcpDriver`; `io_uring` bufer ziklo kudeatutako jasotzea (`ENOBUFS` berri-belarketa barne) eta `SEND_ZC`, `epoll` prest-motordun bidalketa-jasotzea |
| `ktls` | Ez | `SOL_TLS` / `TCP_ULP` giltza ezarpena; `tcp` aldi berean aktibatuta badago `LinuxSock` `AsKtlsFd` inplementatzen du |
| `udp` | `net` | `UdpDriver`, 64 pakuete parteka bidalketa-jasotzea eta blokeatze-esteko azpikarra; `io_uring`-rek GSO/GRO segmentu-agregazioa ere badu |
| `uds` | `net` | `UdsDriver` inplementazioa, `AF_UNIX` bide eta abstraktu soketen asinkro konexio eta bidalketa-jasotzea |
| `fs` | Ez | `LinuxFile`, `FsDriver` posizio finkoko irakurketa-idiotzea, `O_DIRECT`, `fsync`/`fdatasync`, aurre-esaera eta direktorio kudeaketa |
| `signal` | Ez | `SignalDriver`, `LinuxSignal`; bi atzeko planek `sigaction` prozesalari eta oihartzun deskriptore slotak partekatzen dituzte |
| `shm` | Ez | `ShmDriver` eta `LinuxShm` |
| `proc` | Ez | `ProcSpawnDriver`, `proc_spawn` eta `proc_kill` |
| `tty` | Ez | `TtyDriver` eta `LinuxRawGuard` |
| `watch` | Ez | `WatchDriver`, direktorio-ikuskapena, prozesu amaiera itxaroten eta deskriptore arrunta itxaroten |

Gutxienez `uring` edo `poll` bat behar da, bestela Linux helburua konpilazioan failatuko du. `fs` eta `tcp` aldi berean aktibatuta badira, `LinuxDriver`-rek `SendFileDriver` berriago inplementatzen du: `io_uring`-rek pipeline-pool bidez `splice` egiten du, `epoll`-rek `sendfile` erabiltzen du.

## Fitxategi antolaketa

Crate honek atzeko planaren aukeraketa eta euskarri portable geroka mantentzen ditu soilik; bi gertaera-zikloen inplementazioak berauten atzeko plan crateetan daude.

- `src/lib.rs`: moduluen antolaketa, ezaugarri-banderek eta crate erroaren esportazio publikoak.
- `src/tune.rs`: P/E nukle mota eta energia-efizientziako nukle zerrenda, cgroup CPU kotaketa, bide baxuko egoera eta NUMA lokal lotura detekzioa.
- `src/select/mod.rs`: `LinuxBackend` aukeraketa, detekzio bakarrekoa, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` eta euskarri enumerazio guztien kontratu aurrebidalketa.
- `src/select/net.rs`: Bi atzeko planek partekatzen duten `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, eta `LinuxSock`-ren `AsKtlsFd` giltza ezarpena.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: gidari kontratu bakoitza atzeko plan uneko arabera `io_uring` edo `epoll`-ra aurrebidaltzen du.
- Topologia, ordua, seinale motorra, zuzeneko direktorio eskanatzea, prozesu jaiotzea, memoria partekatua, fitxategi-ikuskapena eta kernel TLS hio_linux_sys-ek inplementatzen ditu; crate goitik `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` eta kTLS interfazeak berriro esportatzen ditu soilik.
- `io_uring` osatze-estilo inplementazioa (kernel ABI, zikloa, uzte-egitea, oihartzuna, sokeetak, bufer zikloa eta fitxategi primitiboak) [hio_uring](https://docs.rs/hio_uring) daude.
- `epoll` prest-estilo inplementazioa [hio_epoll](https://docs.rs/hio_epoll) daude.
- `examples/wake_cancel.rs`: hile arteko despertaketa, asinkro egin-ezera eta muga-ordura bufer bueltaren adibidea.

## Erabileraren eta interfazeak

Hurrengo osoko funtzionamenduko adibidea `examples/wake_cancel.rs`-rekin bat dator:

```rust
//! Linux gertaera-ziklo bakarrean nahasita oihartzuna, asinkro egin-rik egin ez eta muga bufer itzulketa.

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

  /// Demo funtzioa.
  pub fn run() -> io::Result<()> {
    // Egin-rik egin ez arrunta eta muga slotak osatze-estilo atzeko planan soilik daude.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Sistemaren hila arruntak ez du ziklorik, beraz gertaera-zenbaketa igo soilik egin dezake.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asinkro egin-rik ekin ez ziklo berean osatzen da.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Mugak bufer bizirik mantentzen du, iritsita ondoren alda gabe itzultzen du.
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

### Atzeko planaren aukeraketa

- `LinuxBackend::Auto` lehenetsi detekzioa: ingurumen aldagai `HIO_LINUX_BACKEND` lehenetsiz, ondoren `/proc/sys/kernel/io_uring_disabled` irakurten da, azkenik `io_uring_setup` erreal batek balioztatzen du; arrakastaz sortutako zikloa zuzenean erabiltzen da, detekzio-ziklo gehigarria sortu gabe.
- `HIO_LINUX_BACKEND`-k `auto`, `uring`, `io_uring`, `epoll` eta `poll` onartzen ditu; beste balioek `InvalidInput` itzultzen dute.
- `LinuxDriver::with_backend`-ek atzeko planoa zuzenean behar daiteke; konpilatu gabeko atzeko planoa eskatzeak `Unsupported` itzultzen du.
- `LinuxDriver::backend`-ek erabiltzen den `IoUring` edo `Epoll` itzultzen du.
- `LinuxPlatform::new_driver` `LinuxDriver::new` baliokidea da, auto modua erabiltzen du.

### Oinarrizko gidaria eta nukle arteko despertaketa

- `LinuxPlatform`-k `Platform` inplementatzen du, `new_driver` bidez hile unearrari lotutako `Rc<LinuxDriver>` eta hile artean pasatzen den `LinuxWake` sortzen ditu.
- `LinuxDriver`-k `IoDriver` inplementatzen du (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), eta `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` eta egoera behaketa moduak (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) eskaintzen ditu. `epoll` atzeko planak ez du ziklo slot arruntik; behaketa modu hauek zerua edo `false` itzultzen dute, bidalketa moduek `Unsupported` itzultzen dute.
- `LinuxWake`-k `RemoteWake` inplementatzen du; `wake` hila arruntentzat, `wake_from_core` deileak gidaria du eta bi aldeak `io_uring` badira mezuen ziklo zuzeneko mezuekin lehenetsi egiten du, bestela `eventfd`-era itzultzen da.
- `op_code` barneko probak erabiltzen dituen `io_uring` eragiketa-kode konstanteak erakusten ditu.

### Topologia detekzioa eta erlojua

- `LinuxTopo`-k `Topology` inplementatzen du, sisteman CPUak, NUMA nodoak, gaindun taldeak eta cpuset/cgroup murrizketak irakurtzen ditu eta nuklo-afinitate lotura eskaintzen du.
- `LinuxClock`-k `Clock` inplementatzen du, `mono_now_ns` mono-toniko nano-segundo zigilu-tenbora ematen du.
- `platform::IS_NATIVE` uneko eraikuntza Linux plataforma helburu duen edo ez adierazten du.

### Unibertsal socketak eta fitxategi-taula finkoa

`net` ezaugarria gaitu behar da.

- `UnboundSock` gertaera-ziklo zehatz batean ez lotutako sokeeta deskriptore oina inguratzen du (`AsRawFd` eta `AsFd` inplementatuz, `domain` / `sock_type` protocoloaren familia eta mota ikusteko); `sock_adopt` bidez helburu nukleara migratu daiteke.
- `LinuxSock` `io_uring` edo `epoll` aldakizunak osatzen du; `raw_fd`, `domain`, `sock_type` eta `detach_fd` eskaintzen ditu. `io_uring` aldakizunak fitxategi finko slot indezia `fixed_idx` ere badu; jabetza destruitzean slot-a automatikoki deskisteatzen eta deskriptorea itxiten du.
- `LinuxBufPool` eta `LinuxManagedBuf` orrialde areto menpe kudeatutako jaso-buferak eskaintzen dituzte; `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt` behatzen dira. `io_uring` aldakizunak `pbuf_active`, `enobuf_cnt` eta zuzeneko `alloc` ere baditu; `epoll` aldakizunak kernel byte adierazpen bidez beharrezka aranditzen du.
- `LinuxDriver`-ren bi atzeko planek `NetDriver` inplementatzen dute (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, lehenetsitako `sock_drop`); fitxategi taula finko behaketa (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll`-n zerua itzultzen du.

### TCP transferentzia eta nukleo-zifratzea

- `tcp` ezaugarria gaituta, `LinuxDriver`-k `TcpDriver` inplementatzen du, `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO elkarrizketa euskaratuz), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` eta `tcp_shutdown` barne.
- `tcp` eta `ktls` elkarrekin gaituta, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` konstanteak eta `TlsCryptoInfo` seriea esportatzen dira, `LinuxSock`-k erabilgarri `AsKtlsFd` inplementazioa eskaintzen du nukleoan bidalketa/jasotze gakoak injeztaatzeko.

### UDP partida-prozesamendua eta segmentu-elkartzea

`udp` ezaugarria gaitu behar da.

- `LinuxDriver`-k `UdpDriver` inplementatzen du, konfigurazio sinkronoak (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinkro paka bakarra eta partidak (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) eta blokeatze-gabea laster bidea (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Partida baten goier mugak 64 datagramekin, GSO paka-paketa goier mugak protokolo familiaren arabera IPv4 65507 byte / natibo IPv6 65487 byte-ra biltzen dira (`gso_max_seg` proba huts egitean edo behera joanean 1 itzultzen da); nukleoak `UDP_SEGMENT` ez badago euskaratzen edo muga-erromea gertatzen bada, automatikoki zatitzen edo `sendmmsg` bidera aldatzen du.

### Unix domeinu socketak

`uds` ezaugarria gaitu behar da.

- `LinuxDriver`-k `UdsDriver` inplementatzen du, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` eta `uds_shutdown` eskaintzen, bide eta abstraktu izen-espazio socketak euskaratuz.

### Fitxategi eragiketak eta zero-kopiatze bidalketa

- `fs` ezaugarria aktibatuta `LinuxFile` esportatzen da (`raw_fd` eta `AsRawFd`); `LinuxDriver`-k `FsDriver` inplementatzen du, `Cap::direct_io` egia denean, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring`-n `SyncMode::Data` eta `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` bidez, `epoll`-n dagokion `fdatasync`, `SyncMode::Full` `fsync` bidez), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, lehenetsitako `file_drop`, eta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `fs` eta `tcp` aldi berean aktibatuta badira, `LinuxDriver`-k `SendFileDriver::send_file_raw` inplementatzen du: `io_uring`-k nukle barruko pipeline-pareak cachean gordetzen ditu eta `splice` bidez fitxategi tartea asinkro gisa itsasteko sokeetara garatzen du; `epoll`-k `sendfile(2)` erabiltzen du zero-kopia bide bera burutzeko.
- `io_uring`-k bufer finkoak onartzen ditu: `register_buf_li` `IoSliceRaw` zerrenda bidez `IORING_REGISTER_BUFFERS` erregistratzen du, `file_read_fixed_at` eta `file_write_fixed_at` slot indeiziaren bidez `READ_FIXED` / `WRITE_FIXED` bidez joaten dira, transferentzia bakoitzeko orrialde-muine gastua ekidetzeko; `unregister_buf_li` deskisteatzen du, gidari destruitzean zikloa itxi aurretik automatikoki deskisteatuko da.
- `register_buf_li` `unsafe` modua da: erregistro denburuan bufer helbidea eta luzeak baliozkoak izan behar dira, askatu edo berri-berdezina ezin dira. `epoll` atzeko planak ez du bufer finko taularik; erregistroak `Unsupported` itzultzen du, deskisteak huts-egintza da.

### Linux ez dena xutara-eraikuntza

Ez-Linux helburuetan gidariak, sare eta fitxategi motak ez dira esportatzen; crate gorputza hutsa da, goiko lan-guneak macOS, Windows eta antzeko inguruneetan platforma arteko konpilazioa eta egiaztapena burutzeko.
