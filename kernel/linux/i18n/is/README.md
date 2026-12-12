# hio_linux

Linux-eftirlitið fyrir hio-keyrishingarrúmið; veitir bæði `io_uring` lokiðskenndan atburðahring og `epoll` tæðskenndan atburðahring, og veitir einum kjarnavinnsluhringi tópuskynjun, kviknað milli þræða, fasta skráarsleiti, TCP, kjarna-TLS, UDP-boltavinnslu og spenndsköpun, Unix svæðissokkla og skráa-asynkronum prýmum.

Útgáfa veljar bakenda sjálkra eftir keyrsumhverfi: nýr kjarnar nota `io_uring`, eldri kjarnar eða takmörkuðir íbúðir falla aftur á `epoll`. Báðir hringir deila sömu opinberum tegundum; `LinuxDriver` og allir höndlar eru samsetningartímatölur bakenda, og samgögnalag þarf ekki að vera vitið við raunverulega framkvæmd.

Lokiðskenndir kjarnaöfnum halda í bússla og lýsandi ástand þar til þau eru skilað, og venjulegir kerfisleiðar tilheyra ekki nokkrum hringi. `hio_linux` festir hringdæmi, þreytandi sleiti og bússla við einn vinnukjarna og deilir aðeins kviknahöndlinum `LinuxWake` milli þræða; kviknun notar fyrst deilt atóm kviknamerki og vinnukjarnar í sama ferli geta skilað lokiðartíma beint með sendiferli.

## Helstu eiginleikar

- Sjálfvirk viðlagning beggja bakenda: `LinuxBackend` greinir sjálft, óhjálrætt `io_uring` og óhjálrætt `epoll`; sjálfvirkur hamur geymir skynjunarniðurstöður í ferlasviðs þristaða geymslu (óþekkt, tækt, ótækt). Þegar ástandið er óþekkt er `io_uring_disabled` skoðað fyrst og hringur reynir síðan að stofna; árangur merkt sem tækt, getnaþyggjandi merkt sem ótækt; þegar tækt er hringur stofnað beint, og ef ógilt í keyrslutíma er það endurmerkt sem ótækt; þegar ótækt er `epoll` notað beint. Hröskort endurskipar bakenda án þess að breyta geymslu.
- Fallið skiptir bakenda: þegar `io_uring_setup` skilar `ENOSYS`, `EPERM`, `EACCES` eða `EINVAL` er merkt sem varanlega ótækt og skipt yfir í `epoll`; kerfi með `io_uring_disabled=2` eru ekki skynjað. Önnur villu en hraðskortur eru skilað upphækkun án geymslu.
- Höndlun skiptir bakenda gefur spretta villu: þegar sockli eða skrá úr `epoll`-hringi er gefin `io_uring`-eftirliti fæst `InvalidInput`, og lýsari sem tilheyrir ekki hringinum er ekki snertið.
- Núll-húpakjarnalag: skipunarraðgreinir, lokaðraðgreinir og sameiginlegur hringhaus er skv. kjarna-ABI byte-fyrir-byte, staðfest með safntíma stærð og fráviks-skýringum, án þriðja ataka hús.
- Forfengjanlegur eiginleikaburður: hringupphaf er afturhæft eftir `EINVAL` merki miðað við kjarnaútgáfu stuðning, skilaboðaröðunargreining og hringlýskra skráning eru beðin að virkjun og afturhæfð í almennum brauð þegar vantar.
- Blönduð kjarnayfirborðsvökun: `LinuxWake` heldur vökumarki, `eventfd` og markhúslýsku; þegar markkjarninn hvíll ekki er kerfallið ekki spennt, yfir starfskjarna er `IORING_OP_MSG_RING` núll-handfangsskipting notuð fyrst, venjulegir þráðar afturhæfðir `eventfd`.
- Samhæmdur endurhleðsla og einingargjaf: `OpFuture` yfirfærir bússkipta eigandarétt í slóðsamhengi og raðstæður samhæmdri endurhleðslu þegar í gangi ástand er hulið, bússkipti, bússkiptahring lánsblock eða ný móttaklýska er freistað eftir kjarna seinkaða skilafærslu.
- Einfald innstillingar bíð: Vaknapólun og staðsett innstilling fara inn í kjarnann með sömu `submit_and_wait(1, ...)` boði – bíðsnúningur bærir ekki lengur viðbæðinn kerfabúskall fyrir innstillingu.
- Endurnýting tímabilsbifs: Stutt leið opnun og lítil dreift-samfærsla deila `ScratchPool` í stjórnanda; leiðarbíf og `iovec`-tafla endurnýtast milli snúninga og uppgagnun er þróttuð eftir geymsluhlið í hvíld.
- Einfald slóðleit: Fullnægingarátburður notar eitt `get_checked_mut`-kall til að staðfesta kynslóð og ná slóð samtímis; frekkuð eða útrunnin fullnæging er skorið burt án endurtekinna tafluleita.
- Samþýtt niðurgreining: `LinuxFile` og `LinuxSock` deila einum `Rc<OwnedFd>`; aðgerðir í ferðinni halda hver afrit; `Drop` losar hætta-öryggilega á köllandi þráði með sjálfgefnu `file_drop` / `sock_drop`, án þess að raða verkefni.
- Skilyrðabundin hvíld-uppgagnun: `has_dirty_reclaim` er sett í `true` aðeins þegar slab hefur endurnýjanlegar síður, uppgagna-krókur er skráður eða staðsett bíf er yfir geymsluhlið – tómi hringur getur því stoppað óendanlega án tóma hringdar.
- Högrétt eiginleikaskurðir: `uring`, `poll` og `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` eru hvert fyrir sig sjálfstæðar gáttir; non-Linux markmiðin eru samsett sem tómar skránir, þannig að ofanverkefni geti klárað krósplatforms-skoðun.
- Hagnýtar- og umhverfiskynjun: `tune` eining les `topology/core_type` og `cpu_capacity` til að greina Perf/Eff kjarna (þegar skrá vantar eða gildið er óþekkt eru allir taldir Perf), og fylgir upprunakeðju ferlisins í cgroup v2 `cpu.max` (eða `cpu.cfs_quota_us` undir v1 `cpu,cpuacct` skráningu) til að ákvarða CPU-hlutfall, og lesur orkumynstur af ACPI gildisskelmi eða rafhlöðustöðum; `profile_env` safnar niðurstöðum í `ProfileEnv`. `probe_eff_cpu_li` gefur orkuárangskjarna-lista í sömu skynjun, `confine_eff_cpu` takmarkar bíðandi vinnuliði við þetta mengi, `bind_local_numa` setur `MPOL_PREFERRED` fyrir NUMA-hnút fyrsta leyfða kjarna, aðildartíðir með tópu nota `bind_local_numa_node` til að tilgreina hnút beint; kerfi ótengt, skortur á réttindum eða hnút úti um skil molar skilar `false` án villu.
- Deildir Linux-prímur: tópur, klukkur, boðavelar, mörgreiningarsköpun, ferlasprenging, deild minni, skráaútgáði og kjarna-TLS eru samsett miðlaðar í [hio_linux_sys](https://docs.rs/hio_linux_sys); þessi crate gerir aðeins samsvarasamskipti og endurútboðun.

## Eiginleikahliðarræðsla

| Eiginleikanafn | Samvirkjandi    | Nýjar getur                                                                                   |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Sjálfgefnur eiginleiki | `uring`, `poll`     | Bæði bakendur valanlegir                                                                      |
| `uring`  | Engin                 | `io_uring` lokiðskenndur hringur, rauðir hringur-stýrikóðar `op_code`                        |
| `poll`   | `hio_epoll`           | `epoll` tæðskenndur hringur                                                                    |
| `net`    | Engin                 | `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` deildir beggja bakenda; `io_uring` fast skráarsleita-töfla |
| `tcp`    | `net`                 | `TcpDriver`; `io_uring` bússla-umsjón móttöku (með `ENOBUFS` endurgáfu) og `SEND_ZC`, `epoll` tæðskennandi sending og móttaka |
| `ktls`   | Engin                 | `SOL_TLS` / `TCP_ULP` lykilsetning; þegar `tcp` er líka virkt, `LinuxSock` framkvæmir `AsKtlsFd`  |
| `udp`    | `net`                 | `UdpDriver`, 64 pakka boltavinnsla og óstjórnað hraðleiðir; `io_uring` hefur líka GSO/GRO spenndsköpun |
| `uds`    | `net`                 | `UdsDriver` framkvæmd, `AF_UNIX` leiðir og samþættaðir sokklar asynkron tenging og sending/móttaka |
| `fs`     | Engin                 | `LinuxFile`, `FsDriver` staðbundið les/skrifa, `O_DIRECT`, `fsync`/`fdatasync`, fyrirfram úthlutun og málstofunarstýring |
| `signal` | Engin                 | `SignalDriver`, `LinuxSignal`; báðir bakendar deila `sigaction` hendi og kviknalýsara-sleita     |
| `shm`    | Engin                 | `ShmDriver` og `LinuxShm`                                                                       |
| `proc`   | Engin                 | `ProcSpawnDriver`, `proc_spawn` og `proc_kill`                                                  |
| `tty`    | Engin                 | `TtyDriver` og `LinuxRawGuard`                                                                   |
| `watch`  | Engin                 | `WatchDriver`, málstofunarútgáði, ferlauðgunarbið og rauðra lýsara bið                           |

Minnst einn af `uring` eða `poll` er nauðsynlegur, annars mistekst Linux-samsetning. Þegar bæði `fs` og `tcp` eru virk, `LinuxDriver` framkvæmir einnig `SendFileDriver`: `io_uring` notar leiðasla `splice`, `epoll` notar `sendfile`.

## Skráarlag

Þessi crate varðveitir aðeins bakenda-val og flæðandi höndlunslag; framkvæmdir atburðahringjanna liggja í hver sinnar bakenda-crate.

- `src/lib.rs`: eininga skipan, eiginleikahliðarræðsla og crate rót opinn útflutningur.
- `src/tune.rs`: Perf/Eff kjarnategundir og orkuárangskjarna-listi, cgroup CPU-hlutfall, lág orku ástand og NUMA staðbundin tengingar skynjun.
- `src/select/mod.rs`: `LinuxBackend` val, einu sinni skynjun, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` og samsvarasamskipti fyrir höndlar-talninga.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` deildir beggja bakenda, og `LinuxSock` `AsKtlsFd` lykilsetning.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: samsvarasamskipti fyrir hvert eftirlit send til `io_uring` eða `epoll` eftir semstandi bakenda.
- Tópur, klukkur, boðavelar, mörgreiningarsköpun, ferlasprenging, deild minni, skráaútgáði og kjarna-TLS eru framkvæmdir af hio_linux_sys; crate-rotið endurboðar aðeins `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` og kTLS-gáttir.
- `io_uring` lokiðskennd framkvæmd (kjarna-ABI, hringur, hætting, kviknun, sokklar, bússluhringur og skráaprímur) er í [hio_uring](https://docs.rs/hio_uring).
- `epoll` tæðskennd framkvæmd er í [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: yfir þráða vökun, samhæmd engin-hending og tímaútrunn bússkipti afturgjaf sýning.

## Notkun og gildi

Nánast fullkomin keyranleg dæmi samsvarar `examples/wake_cancel.rs`:

```rust
//! Blandað kviknun, asynkron þagnarskipti og tímauppgangsbússla-fyrirkomlun í einum Linux atburðahringi.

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

  /// Keyrslusýni.
  pub fn run() -> io::Result<()> {
    // Rauð þagnarskipti og tímauppgangssleiti finnast aðeins í lokiðskenndum bakenda.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Venjulegir kerfisleiðar halda ekki hringi, þannig að þeir geta aðeins hækkað atburðatal.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asynkront þagnarskipti fer í gegnum sama hring.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Tímauppgangur heldur bússlu í lifandi, og henni er skilað óbreytt þegar hún rennur út.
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

### Bakenda-val

- `LinuxBackend::Auto` skynjar sjálkra sjálfgefið: umhverfismál `HIO_LINUX_BACKEND` hefur forgang, síðan er lesið `/proc/sys/kernel/io_uring_disabled`, og að lokum er reynað með einni raunhæfri `io_uring_setup`; hringur sem reynist vel er beittur um leið án þess að stofna skynjunarhring.
- `HIO_LINUX_BACKEND` tekur við `auto`, `uring`, `io_uring`, `epoll` og `poll`; önnur gildi skila `InvalidInput`.
- `LinuxDriver::with_backend` getur óhjálrætt átt við bakenda; ósamsettur bakendi skilar `Unsupported`.
- `LinuxDriver::backend` skilar raunverulega notuðum `IoUring` eða `Epoll`.
- `LinuxPlatform::new_driver` er jafngilt við `LinuxDriver::new` og notar sjálfvirkum ham.

### Grunnstýri og yfir-kjarna vökun

- `LinuxPlatform` framkvæmir `Platform`, með `new_driver` erð myndar bindandi núverandi þráð `Rc<LinuxDriver>` og yfir þráða getur sendur `LinuxWake`.
- `LinuxDriver` framkvæmir `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) og veitir `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` og ástandsathugaslanir (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). `epoll`-bakendi hefur enga rauða hringur-sleita; þessar athugaslanir skila núlli eða `false`, og sendingaraðgerðir skila `Unsupported`.
- `LinuxWake` framkvæmir `RemoteWake`; `wake` er til venjulegra þræða, `wake_from_core` notar sendiferli beint þegar hringandi þráður heldur eftirlit og báðar endar eru `io_uring`, annars fellur aftur á `eventfd`.
- `op_code` ber fram innri ræðslu `io_uring` skipana fasta.

### Toppól greining og klukka

- `LinuxTopo` framkvæmir `Topology`, les kerfallið CPU, NUMA hnútar, yfirþráðshópar og cpuset/cgroup takmörkun og veitir kjarna nágranna festingu.
- `LinuxClock` framkvæmir `Clock`, `mono_now_ns` skilur einleiðandi núts sekúndu tíma merki.
- `platform::IS_NATIVE` sýnir hvort núverandi safn er stefnt að Linux vettvangi.

### Almenn takkaföt og fast skráatöfla

Kræfur `net` eiginleika.

- `UnboundSock` pakkar grunn sockla lýsara sem ekki er tengd viðtilteknum atburðahringi (framkvæmir `AsRawFd` og `AsFd`; `domain` / `sock_type` sýna samskiptafjölskyldu og tegund); hægt er að flytja á markkjarna með `sock_adopt`.
- `LinuxSock` samanstendur af `io_uring` eða `epoll` formi, veitir `raw_fd`, `domain`, `sock_type` og `detach_fd`; `io_uring` form hefur líka fasta skráarsleita-vistur `fixed_idx` og skráir sleituna og loka lýsaran sjálkra við eignargjörð.
- `LinuxBufPool` og `LinuxManagedBuf` veita móttökubússla stjórnaðar eftir síðu-keppnisvelli; athugaslanir `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; `io_uring` form hefur einnig `pbuf_active`, `enobuf_cnt` og beint `alloc`, `epoll` form leigir eftir þörf með kjarna-orðatillögu.
- Báðir `LinuxDriver` bakendar framkvæma `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, sjálfgefin `sock_drop`); fast skráartöflu athugaslanir (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) skila núlli undir `epoll`.

### TCP flutningur og kjarna dulkóðun

- Þegar `tcp` eiginleiki er virkaður, `LinuxDriver` framkvæmir `TcpDriver`, umfjallar `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO tenging stuðningur), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- Þegar bæði `tcp` og `ktls` eru virkuð, útflutningur `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` fastar og `TlsCryptoInfo` röð grip, `LinuxSock` veitir virka `AsKtlsFd` framkvæmd til að skjóta sendi/móttök lykla í kjarnann.

### UDP hópkjarla og skiptingarsöfnun

Kræfur `udp` eiginleika.

- `LinuxDriver` framkvæmir `UdpDriver`, inniheldur samhæmd stilling (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), samhæmt eina-pakka og batch skil-sending (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) og óhamlað hröðbraut (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Eitt batch hámark er 64 dátupakkar, GSO eina-pakka burðhámark samskiptahöfðingi samhæfð IPv4 65507 bæir / upprunalegur IPv6 65487 bæir (`gso_max_seg` ræsibrýði eða niðurfærsla skilar 1); þegar kjarninn styður ekki `UDP_SEGMENT` eða ofurmark villu sjálfvirk skipting eða `sendmmsg` braut sending.

### Unix svæðistakkaföt

Kræfur `uds` eiginleika.

- `LinuxDriver` framkvæmir `UdsDriver`, veitir `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`, stuðningur við braut og fræðileg navnasvæði takkaföt.

### Skráa aðgerðir og núll-skrefi sending

- Þegar `fs` eiginleiki er virkur er boðið upp á `LinuxFile` (`raw_fd` og `AsRawFd`), `LinuxDriver` framkvæmir `FsDriver`, `Cap::direct_io` satt, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (undir `io_uring` `SyncMode::Data` og `SyncMode::Barrier` ganga í gegnum `IORING_FSYNC_DATASYNC`, undir `epoll` samsvarar `fdatasync`, `SyncMode::Full` gangar í gegnum `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, sjálfgefin `file_drop`, og `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Þegar bæði `fs` og `tcp` eru virk, `LinuxDriver` framkvæmir `SendFileDriver::send_file_raw`: `io_uring` geymir kjarnanndri leiðapör og flytur skráarsvið sjálkra í straumsockla með `splice`, `epoll` notar `sendfile(2)` fyrir sömu núll-skjásendingu.
- `io_uring` styður fasta bússlu: `register_buf_li` skráir `IORING_REGISTER_BUFFERS` með `IoSliceRaw` lista, `file_read_fixed_at` og `file_write_fixed_at` ganga í gegnum `READ_FIXED` / `WRITE_FIXED` eftir sleita-vistum og sparar síðu-læsingarkostnað við hverja flutning; `unregister_buf_li` afskráir, og við eftirlitsgjörð er afskráð sjálkra áður en hringur er lokaður.
- `register_buf_li` er `unsafe` aðgerð: bússluvismur og lengd verða að vera gild í skráningarástandi, ekki hægt að leysa eða endurúthluta. `epoll`-bakendi hefur enga fasta bússlutöflu; skráning skilar `Unsupported`, afskráning er tóm.

### ÓLinux kryddisafn

Undir non-Linux markmiðum eru enga eftirlit, net og skráategundir boðin upp á; crate-höfuð er tómt, þannig að ofanverkefni geti klárað krósplatforms-samsetningu og skoðun í macOS, Windows o.s.frv.
