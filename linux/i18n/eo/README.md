# hio_linux

La Linuxa dorsparto de la hio-runtime; ĝi samtempe provizas `io_uring`-kompletan eventan ciklon kaj `epoll`-pretecan eventan ciklon, kaj liveras al la ununukla ekzeca ciklo: topologian esploron, inter-ĝetan vekiĝon, fiksitajn dosierajn sloatojn, TCP, kernan TLS, UDP-baĵadigon kaj segmentan agregadon, Unix-doman sokelojn kaj dosierajn asinkronajn primskojn.

Unu eldonajo aŭtomate elektas la dorsparton laŭ la ekzeca medio: nova kerno iras tra `io_uring`, malnova kerno aŭ limigita ujo revenas al `epoll`. Ambaŭ cikloj havas komunan arojn da publikaj tipoj; `LinuxDriver` kaj ĉiuj manipuloj estas kompilepokaj dorspartaj enumacioj, do la protokola nivelo ne bezonas agi pri la fakta impliro.

Kerntaj kompletaj petoj tenas la bufrerujon kaj la priskribilan staton ĝis la reveno, dum ordinaj sistemaj ĝetaroj ne apartenas al iu ajn ringo. `hio_linux` fiksas la ringajn instancojn, vojaĝantajn sloatojn kaj la bufrerujon al unu labora nuklo; nur la inter-ĝeta vekmanipulo `LinuxWake` estas komune kondukata. Vekiĝo preferas la komunan atomaran viglan flagon; labora nuklo en la sama procezo povas rekte per mesaĝa ringo liveri kompletajn eventojn.

## Esencaj trajtoj

- Aŭtomata adaptado de la du dorspartoj: `LinuxBackend` distingas aŭtomaton, forton `io_uring` kaj forton `epoll`. En aŭtomata reĝimo la esplora konkludo estas konservata en proceza tri-stata kaĉmemoro (nekonata, uzebla, ne-uzebla). Kiam nekonata: unue kontrolas `io_uring_disabled`, poste rekte kreas ringon — sukceso estas registrita kiel uzebla, kapabla rifuzo kiel ne-uzebla. Kiam uzebla: rekte kreas ringon; se dum ekzekuto ĝi estas malaktivigita, ŝanĝas al ne-uzebla. Kiam ne-uzebla: rekte iras tra `epoll`. Momenta resursa manko nur kaŭzas revenon, ne ŝanĝas la kaĉmemoron.
- Fareblando kaŭzas laŭan revenon: kiam `io_uring_setup` revenu `ENOSYS`, `EPERM`, `EACCES` aŭ `EINVAL`, ĝi estas registrata kiel permanente ne-uzebla kaj ŝanĝas al `epoll`; sistemoj kun `io_uring_disabled=2` ne estas esplorate. Aliaj eraroj ol momenta manko estas laŭ origine plualtigitaj kaj ne kaĉmemorate.
- Manipuloj trans dorspartoj tuj donas eraron: doni `epoll`-ciklan sokelon aŭ dosieron al `io_uring`-kondukilo rezultigas `InvalidInput`; priskribiloj kiuj ne apartenas al tiu ciklo ne estas tuŝataj.
- Sen enpakiga fasaĵo de kernilaj interfacoj: submetaj elementoj, kompletaj elementoj kaj komuna ringa kapo estas mapezitaj laŭbajte laŭ la kernila ABI, kontrolitaj per kompiltempaj dimensiaj kaj deklivaj asertoj, sen ekstera enpakigbiblioteko.
- Progresiva trajta konsultado: ringa inicigo reiras al `EINVAL`-flagoj laŭ la kernila versia subteno; operkodaj detektoj kaj ringa priskribo-registroj estas aktivantaj laŭ ebleco kaj reiras al la ĝenerala vojo ĉe manko.
- Miksita trans-tera vekigo: `LinuxWake` tenas la vekflagon, `eventfd`-n kaj la celan ringan priskribon; ĉe nedaŭranta celtero, neniu sistemo-voko estas lanĉita; trans-teraj laboraj teroj preferas `IORING_OP_MSG_RING`-n senmanĝeran liveradon, kutimaj fadenoj reiras al `eventfd`.
- Asinkrona nuligo kaj orfana reprenego: `OpFuture`, kiam la en-voja stato estas forlasita, transdonas la bufra posedaĵon al la loka kunteksto kaj enkrasigas asinkronan nuligon; post la kernila malfrua reveno, liberigas la bufrojn, bufra ringa pruntitan blokon aŭ novan ricevitan priskribon.
- Unuopa send-atendo: vek-sondado kaj deponitaj sendoj eniras la kernon kune en unu `submit_and_wait(1, ...)`; atendaj rondoj ne plu pagas kroman sistemvokon pro la sendado.
- Reuzo de provizoraj bufroj: malfermo per mallongaj vojoj kaj malgrandaj disĵet-kolektaj operacioj kune uzas la `ScratchPool` en la pelilo; vojbufroj kaj `iovec`-tabeloj estas reuzataj inter rondoj, kaj dum senokupo la rekuperado estas moderigata laŭ la retena supra limo.
- Unuopa fakoserĉado: kompletigaj eventoj per unu `get_checked_mut` samtempe kontrolas la generacion kaj akiras la fakon; jam liberigitaj aŭ kadukaj kompletigoj estas rekte forĵetataj, sen ripeta tabeloserĉado.
- Sinkrona detruo: `LinuxFile` kaj `LinuxSock` kunhavas unukernan `Rc<OwnedFd>`, kaj survojaj operacioj ĉiu tenas klonon; `Drop` per la defaŭltaj `file_drop` / `sock_drop` liberigas nuligsekure en la vokanta fadeno, sen enviciigi taskojn.
- Kondiĉa senokupa rekuperado: `has_dirty_reclaim` veriĝas nur kiam aperas rekupereblaj paĝoj en slab, rekupera hoko estas registrita, aŭ la provizora bufro superas la retenan supran limon; la senokupa ciklo tial povas bloki senlime sen vana turniĝado.
- Ortagaj trajtagrupoj: `uring`, `poll` kaj `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` estas ĉiu indepena pordigita kompilo. Ne-Linux celoj kompiliĝas kiel malplenaj bibliotekoj, garantante ke supraj laborfendoj povas fini transplatformajn kontrolon.
- Harvareta kaj media esplorado: la `tune`-modulo legas `topology/core_type` kaj `cpu_capacity` por distingi Perf/Eff nuklojn (kiam dosiero mankas aŭ la valoro estas nekonata, ĉiuj estas konsiderataj Perf), sekvas la antaŭula ĉenon de la proceza cgroup v2 `cpu.max` (aŭ v1 `cpu,cpuacct` montita `cpu.cfs_quota_us`) por ĵudi pri CPU-kvoto, kaj de ACPI-platforma nivelo aŭ bateria stato por ĵudi pri malmatura-puta reĝimo; `profile_env` komponas la rezultojn en `ProfileEnv`. `probe_eff_cpu_li` donas la liston de energia-efikaj nukloj en la sama esploro; `confine_eff_cpu` limigas blokantajn laborilojn al tiu aro; `bind_local_numa` agordiĝas al la NUMA-nodo de la unua permesita nuklo per `MPOL_PREFERRED`; vokantoj kiuj jam havas topologion uzas `bind_local_numa_node` por rekte indiki la nodon. Kiam la kerno ne subtenas, rajto malabundas aŭ la nodo estas for de la gamo, revenu `false` sen fiasko.
- Komunaj Linux-primskoj: topologio, horloĝo, signala inĝeno, grupara dosierumuja skanado, proca derivado, komuna memorigo, dosiera viglado kaj kerna TLS estas kole impligitaj de [hio_linux_sys](https://docs.rs/hio_linux_sys); tiu crate nur faras kontraktajn ligojn kaj reeksportojn.

## Trajta pordo

| Trajno | Kun-eŭkludo | Nova kapableco |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Defaŭta trajto | `uring`, `poll` | Du dorspartojn eblas elekti |
| `uring`  | Neniu | `io_uring`-kompletanta ciklo, kruda ringa oper-kodko `op_code` |
| `poll`   | `hio_epoll` | `epoll`-preteca ciklo |
| `net`    | Neniu | `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` komuna al ambaŭ dorspartoj; `io_uring` fiksita dosiera sloato-tabelo |
| `tcp`    | `net` | `TcpDriver`; `io_uring` bufringaj administrataj eniroj (inkluzive `ENOBUFS`-replenigo) kaj `SEND_ZC`; `epoll` preteca kondukilo por eniro kaj eliro |
| `ktls`   | Neniu | `SOL_TLS` / `TCP_ULP` ŝlosila instalo; kiam `tcp` estas samtempe aktiva, `LinuxSock` implementas `AsKtlsFd` |
| `udp`    | `net` | `UdpDriver`, 64-paka baĵa en- kaj eliro kaj ne-bloka ekzulta rapida vojo; `io_uring` havas ankaŭ GSO/GRO-segmentan agregadon |
| `uds`    | `net` | `UdsDriver`-impliro, `AF_UNIX`-vojoj kaj abstraktaj sokeloj por asinkrona konektado kaj en-eliro |
| `fs`     | Neniu | `LinuxFile`, `FsDriver` por fiksitpunktaj legadoj kaj skriboj, `O_DIRECT`, `fsync`/`fdatasync`, antaŭ-alokigo kaj dosierumuja administrado |
| `signal` | Neniu | `SignalDriver`, `LinuxSignal`; ambaŭ dorspartoj komune uzas `sigaction`-procesilon kaj vekiĝan priskribilan sloaton |
| `shm`    | Neniu | `ShmDriver` kaj `LinuxShm` |
| `proc`   | Neniu | `ProcSpawnDriver`, `proc_spawn` kaj `proc_kill` |
| `tty`    | Neniu | `TtyDriver` kaj `LinuxRawGuard` |
| `watch`  | Neniu | `WatchDriver`, dosierumuja viglado, proca eliro-atendado kaj kruda priskribila atendado |

Almenaŭ unu el `uring` aŭ `poll` estas necesa; alie la kompilo por Linux-celo fiaskas. Kiam `fs` kaj `tcp` estas samtempe aktivigitaj, `LinuxDriver` plie implementas `SendFileDriver`: `io_uring` uzas kanalan poŝon per `splice`; `epoll` uzas `sendfile`.

## Dosiera dispoziĝo

Tiu crate konservas nur la dorspartan elektan nivelon kaj la portablan manipulan nivelon; la impliroj de la du eventaj cikloj estas en siaj respektivaj dorspartaj crate-oj.

- `src/lib.rs`: modula organizo, trajta pordo kaj kruta radika publika eksporto.
- `src/tune.rs`: P/E nukla tipo kaj energia-efika nukla listo, cgroup CPU-kvoto, malalta-puta stato kaj NUMA-loka ligita esplorado.
- `src/select/mod.rs`: `LinuxBackend`-elektado, unufoja esplorado, kontraktaj transdonoj por `LinuxDriver` / `LinuxWake` / `LinuxPlatform` kaj ĉiuj manipolaj enumacioj.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` komuna al ambaŭ dorspartoj, kaj la ŝlosila instalo de `LinuxSock` tra `AsKtlsFd`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: transdonas ĉiujn kondukilajn kontraktojn laŭ la nuna dorsparto al `io_uring` aŭ `epoll`.
- Topologio, horloĝo, signala inĝeno, grupara dosierumuja skanado, proca derivado, komuna memorigo, dosiera viglado kaj kerna TLS estas impligitaj de hio_linux_sys; la crate-rako nur reeksportas `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` kaj la kTLS-interfaces.
- `io_uring`-kompleta impliro (kerna ABI, ringo, nuligo, vekiĝo, sokeloj, bufring kaj dosieraj primskoj) estas en [hio_uring](https://docs.rs/hio_uring).
- `epoll`-preta impliro estas en [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: transfadena vekigo, asinkrona nulo-operacio kaj tempolimita bufro-remetema demonstrado.

## Uzado kaj interfacoj

La jena kompleta ege ekzemplebla ekzemplo kongruas al `examples/wake_cancel.rs`:

```rust
//! Miksita vekiĝo, asinkrona nulo-operacio kaj antaŭtempa bufra redono sur unu Linux eventa ciklo.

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

  /// Ekzemplo de ekzekuto.
  pub fn run() -> io::Result<()> {
    // Krudaj nulo-operacioj kaj antaŭtempaj sloatoj ekzistas nur en la kompletanta dorsparto.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Ordinaj sistemaj ĝetaroj ne tenas ringon, do ili povas nur altni eventajn nombrojn.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asinkrona nulo-operacio kompletiĝas tra la sama ciklo.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Antaŭtempo tenas la bufron vivanta; post la tempo ĝi estas redonata kiel estis.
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

### Dorsparta elektado

- `LinuxBackend::Auto` defaŭte aŭtomate esploras: la ambienta variablo `HIO_LINUX_BACKEND` havas prioritaton, poste oni legas `/proc/sys/kernel/io_uring_disabled`, kaj fine kontrolas per unu vera `io_uring_setup`; suksese kreita ringo estas rekte metata uzon, sen krei alian esploran ringon.
- `HIO_LINUX_BACKEND` akceptas `auto`, `uring`, `io_uring`, `epoll` kaj `poll`; aliaj valoroj revenu `InvalidInput`.
- `LinuxDriver::with_backend` eblas klare forton dorsparton; peto por ne-kompilita dorsparto revenu `Unsupported`.
- `LinuxDriver::backend` revenu la fakte uzitan `IoUring` aŭ `Epoll`.
- `LinuxPlatform::new_driver` estas ekvivalenta al `LinuxDriver::new`, uzante aŭtomatan reĝimon.

### Baza ŝofilo kaj trans-tera vekigo

- `LinuxPlatform` realigas `Platform`, per `new_driver` krei al la nuna fadeno ligitan `Rc<LinuxDriver>`-n kaj tra-fadene transdonabile `LinuxWake`-n.
- `LinuxDriver` implementas `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) kaj provizas `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` kaj statojn observajn metodojn (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). La `epoll` dorsparto ne havas krudajn ringajn sloatojn; tiuj observaj metodoj revenu nulo aŭ `false`, submetaj metodoj revenu `Unsupported`.
- `LinuxWake` implementas `RemoteWake`; `wake` estas por ordinaj ĝetaroj; `wake_from_core` preferas mesaĝan ringon por rekta livero kiam la vokanta ĝetaro tenas la kondukilon kaj ambaŭ flanke estas `io_uring`, alie revenas al `eventfd`.
- `op_code` ekspozas la `io_uring` operkodajn konstantojn uzitajn de internaj detektiloj.

### Topologia detektado kaj horo

- `LinuxTopo` realigas `Topology`, legas sisteman CPU-n, NUMA-nodojn, supertonajn grupojn kaj cpuset/cgroup limojn, kaj provizas teran afinecon-ligadon.
- `LinuxClock` realigas `Clock`; `mono_now_ns` revenas la monotone nanosekundan tempomarkon.
- `platform::IS_NATIVE` indikas ĉu la nuna konstruo celas la Linuxan platformon.

### Ĝenerala soĝeto kaj fiksita dosiertablo

Postulas aktivigo de la `net`-trajto.

- `UnboundSock` enkapsulas subajn sokelajn priskribilojn kiuj ankoraŭ ne estas ligitaj al specifa eventa ciklo (implementante `AsRawFd` kaj `AsFd`; `domain` / `sock_type` por vidi la protokolan familion kaj tipon), kaj povas esti transloĝita al la celnuklo per `sock_adopt`.
- `LinuxSock` konsistas el `io_uring` aŭ `epoll` variantoj, kaj provizas `raw_fd`, `domain`, `sock_type` kaj `detach_fd`; la `io_uring`-varianto havas ankaŭ fiksitan dosieran sloatan indikon `fixed_idx`; ĉe posedeca anstataŭo la sloato estas aŭtomate forregistrata kaj la priskribilo fermita.
- `LinuxBufPool` kaj `LinuxManagedBuf` provizas enirajn bufrerujojn administratajn per paĝaj arenoj; observante `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`. La `io_uring`-varianto havas ankaŭ `pbuf_active`, `enobuf_cnt` kaj rektan `alloc`; la `epoll`-varianto lernas kernajn bytajn indikojn laŭ bezono.
- Ambaŭ la dorspartoj de `LinuxDriver` implementas `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, defaŭte `sock_drop`); fiksita dosiera tabelo observante (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) revenu nulo sub `epoll`.

### TCP-transporto kaj kernila ĉifrado

- Post aktivigo de la `tcp`-trajto, `LinuxDriver` realigas `TcpDriver`, kovrante `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (subtenante TFO-konekton), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` kaj `tcp_shutdown`.
- Kiam `tcp` kaj `ktls` estas samtempe aktivitaj, eksportas `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*`-konstantojn kaj `TlsCryptoInfo`-seriojn; `LinuxSock` provizas uzeblan `AsKtlsFd`-realon por enmeti send-ricev ŝlosilojn al la kernilo.

### UDP lotara traktado kaj sekcia agregado

Postulas aktivigo de la `udp`-trajto.

- `LinuxDriver` realigas `UdpDriver`, enhavante sinkronajn agordojn (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinkronajn ŝupakajn kaj lotajn sendo-ricevojn (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) kaj neblova rapidvojojn (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- La maksimuma lota limo estas 64 datogramoj; la GSO ŝupaka ŝarga limo konverĝas laŭ protokola familio al IPv4 65507 bajtoj / nativa IPv6 65487 bajtoj (`gso_max_seg` detektileco aŭ malaltigo revenas 1); kiam la kernilo ne subtenas `UDP_SEGMENT` aŭ superliman eraron, aŭtomate dividas aŭ ŝanĝas al `sendmmsg`-vojo por sendi.

### Unix-domenaj soĝetoj

Postulas aktivigo de la `uds`-trajto.

- `LinuxDriver` realigas `UdsDriver`, provizante `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` kaj `uds_shutdown`, subtenante vojaĵajn kaj abstraktajn nomspacajn soĝetojn.

### Dosieraj operacioj kaj nul-kopia sendado

- Kiam la `fs`-trajto estas aktiva, oni eksportas `LinuxFile` (`raw_fd` kaj `AsRawFd`); `LinuxDriver` implementas `FsDriver`: `Cap::direct_io` estas vera, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (sub `io_uring`, `SyncMode::Data` kaj `SyncMode::Barrier` iras tra `IORING_FSYNC_DATASYNC`; sub `epoll` koresponde `fdatasync`; `SyncMode::Full` iras tra `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, defaŭte `file_drop`, kaj `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Kiam `fs` kaj `tcp` estas samtempe aktivigitaj, `LinuxDriver` implementas `SendFileDriver::send_file_raw`: `io_uring` kaĉmemoras nuklajn parajn kanalojn kaj per `splice` asinkrone translokas dosieran intervalon al flusa sokelo; `epoll` ŝanĝas al `sendfile(2)` por fari la saman nul-kopian sendon.
- `io_uring` subtenas fiksitajn bufrerujojn: `register_buf_li` registras `IORING_REGISTER_BUFFERS` per `IoSliceRaw`-listo; `file_read_fixed_at` kaj `file_write_fixed_at` iras laŭ sloata indiko tra `READ_FIXED` / `WRITE_FIXED`, evitante la paĝan ŝlosan koston por ĉiu transiro; `unregister_buf_li` forregistras; ankaŭ ĉe kondukila anstataŭo, forregistado aŭtomate okazas antaŭ la ringa fermo.
- `register_buf_li` estas `unsafe`-metodo: dum la registado, la bufra adreso kaj longo devas resti validaj, ne liberigeblaj aŭ realokeblaj. La `epoll` dorsparto ne havas fiksitan bufrerujan tabelon; registado revenu `Unsupported`, forregistado estas nulo-operacio.

### Ne-Linuxa kruc-konstruo

Sub ne-Linux celoj, kondukilaj, retaj kaj dosieraj tipoj ne estas eksportataj; la crate-korpo estas malplena, garantante ke supraj laborfendoj povas fini transplatforman kompilon kaj kontrolon en medioj kiel macOS, Windows ktp.
