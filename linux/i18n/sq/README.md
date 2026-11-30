[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Backend Linux i runtime-t hio, i implementuar drejtpërdrejt mbi interfacedet origjinale të brendshme `io_uring`, ofron ciklit të ekzekutimit në një bërës të vetëm: zbulim topologjie, ndezje e përzierë, vende fikse skedarësh, TCP, TLS brendshëm, lote UDP dhe grumbullim segmentesh, soketa domeni Unix dhe origina asinkrone skedarësh.

Kërkesat e përfunduara të brendshme mbajnë buferet dhe gjendjen e përshkruesit deri në rikthim, ndërsa gërmat e zakonshme të sistemit nuk i përkasin asnjë unaze. `hio_linux` fiksos instance-t e unazës, vendet në pritje dhe pushtin e buferëve në një bërës të vetëm pune, duke ndarë midis gërmave vetëm dorën e ndezjes `LinuxWake`; ndezja prioriteton shenjën atomike e ndarë e ndezur, bërësit e punës në të njëjtën proces mund të depozitojnë ngjarjet e përfundimit direkt përmes unazës së mesazheve.

## Karakteristika kryesore

- Interfacedet e brendshme pa mbështjellje: itemet e radhës së dërgimit, itemet e radhës së përfundimit dhe koka e ndarë e unazës mapohen bajt-për-bajt sipas ABI-s së brendshme, të verifikuara nga assert-et e madhësisë dhe zhvendosjes në kohën e kompilimit, pa kaluar te bibliotekat e mbështjelljes së palëve të treta.
- Negociim progresiv i veçorive: initializimi i unazës rëzikon shenjën `EINVAL` sipas nivelit të mbështetjes së versionit të brendshme; skanimi i kodeve operacioni dhe regjistrimi i përshkruesve të unazës aktivizohen me përpjekje dhe kthehen te rruga e përgjithshme kur mungojnë.
- Ndezje e përzierë midis bërësve: `LinuxWake` mban shenjën e ndezur, `eventfd` dhe përshkruesin e unazës së objektivit; kur bërësi i objektivit nuk është në gjumë, nuk aktivizohet thirrje sistemet; midis bërësve të punës prioriteton depozitimin me dorë zero përmes `IORING_OP_MSG_RING`, gërmat e zakonshme rëzikon `eventfd`.
- Anulim asinkron dhe grumbullim i gërmave të palidhura: `OpFuture` kur gjendja në pritje hiqet, transferon pronësinë e buferit te konteksti i vendit dhe radhon anulimin asinkron; pas rikthimit të vonuar nga brendshmi, çlihon buferin, bllokun e huaxhe unazës së buferëve ose përshkruesin e ri të marrjes.
- Ndalim i vetëm: rrjedha e zgjuarit dhe dorëzimi i përkohshëm hyjnë në bërthorë bashkë me të njëjtin `submit_and_wait(1, ...)`; cikli i pritjes nuk pagjon më një thirrje sistemi shtesë për dorëzimin.
- Përdorim përsëri i buferave të përkohshëm: hapja e rrugëve të shkurtra dhe grumbullimi i shpërndarë i vogël ndajnë `ScratchPool` brenda drivurit; buferi i rrugës dhe tabela `iovec` ri-përdoren nga cikli në cikel, ndërsa në pranim të lirë riciklohen me kufizim sipas kufirit të rezervës.
- Kërkim i vetëm vendi: ngjarjet e përfundimit përdorin një thirrje të `get_checked_mut` që njëkohësisht verifikon brezin dhe merr vendin; përfundimet e liruara ose të skaduara hedhen direkt, pa ripërsëritje kërkimi në tabelë.
- Dekonstrukim sinkron: `LinuxFile` dhe `LinuxSock` ndajnë `Rc<OwnedFd>` me bërthorë të vetme; veprimet në progres mbajnë secila një kopje; `Drop` liron në mënyrë të sigurt kundrejt anulimit në golin e thirrjes përmes `file_drop` / `sock_drop` të parapërcaktuarit, pa futur punë në radhë.
- Riciklim kushtor në pranim të lirë: `has_dirty_reclaim` vërtetohet vetëm kur në slab ka faqe të riciklueshme, kur është regjistruar hook ricikrimi ose kur buferi i përkohshëm tejetë kufirin e rezervës; cikli i zbrazët prandaj mund të bllokojë pafundsisht pa bërë punë zbrazët.
- Pjesëzim ortogonale i veçorive: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` secila kompilohet me portë të pavarur; objektivat jo-Linux vazhdojnë të kompilojnë siç duhet, duke eksportuar vetëm `LinuxError`.

## Portat e veçorive

| Emri i veçorisë            | Aktivizon gjithashtu                       | Aftësi të reja                                                                                                                                           |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Veçori e bosh e parazgjedh | Asnjë                                      | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                                     |
| `net`                      | Asnjë                                      | Tabela sparsa e vendeve fikse të skedarëve, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                                |
| `tcp`                      | `net`                                      | Implementimi i `TcpDriver`, marrja e menaxhuar me unazën e buferëve (përmbajdhur ripërshtatjen `ENOBUFS`) dhe rëziku i `SEND_ZC` për shkruarje pa kopjim |
| `ktls`                     | Asnjë (kërkon hapjen e `tcp` njëkohësisht) | Vendosja e çelësve `SOL_TLS` / `TCP_ULP` dhe `AsKtlsFd`                                                                                                  |
| `udp`                      | `net`                                      | Implementimi i `UdpDriver`, lote 64 pakosh, grumbullimi GSO/GRO dhe rruga e shpejtë jo-blokuale për rënie                                                |
| `uds`                      | `net`                                      | Implementimi i `UdsDriver`, rrugët `AF_UNIX` dhe soketat abstrakte asinkrone për lidhje dhe dërgim-marrje                                                |
| `fs`                       | Asnjë                                      | `LinuxFile`, `FsDriver` me lexim/shkrim në pikë fiks, `O_DIRECT`, `fsync`/`fdatasync`, parapraktizim dhe menaxhim direktorish                            |

Kur `fs` dhe `tcp` hapen njëkohësisht, `LinuxDriver` implementon shtesë `SendFileDriver`, duke përdorur pushtin e qylave për të kryer transferim pa kopjim nga skedar në soket përmes `splice`.

## Ndarrja e skedarëve

- `src/lib.rs`: organizimi i modulave, portat e veçorive dhe eksportet e hapura të rrënjës së crate-it.
- `src/error.rs`: `LinuxError` dhe konvertimi te `io::Error`.
- `src/topo.rs`: analiza e topologjisë `LinuxTopo` (sipas kufijve cgroup/cpuset) dhe `LinuxClock`.
- `src/uring/abi.rs`: strukturat, konstantet, `op_code` dhe mbështjelljet e thirrjeve sistemet të brendshme `io_uring`.
- `src/uring/ring.rs`: mapimi i memorisë së unazës, dërgimi dhe shtymja e treguesve të dërgimit dhe përfundimit.
- `src/uring/mod.rs`: implementimi i ciklit të ngjarjeve të `LinuxPlatform` dhe `LinuxDriver`.
- `src/wake.rs`: shenjën atomike e ndezur, `eventfd` dhe implementimi i ndezjes me unazë mesazhesh `LinuxWake`.
- `src/cancel.rs`: mašina e gjendjes së anulimit dhe grumbullimit `UringOp`, `OpFuture` dhe origina me kufizim kohe.
- `src/net.rs`: vende sparsa fikse skedarësh, `LinuxSock`, `UnboundSock`, `LinuxBufPool` dhe `NetDriver`.
- `src/bufring.rs`: unaza e buferëve e regjistruar te brendshmi `PbufRing` dhe rikthimi i vendeve.
- `src/tcp.rs`: `TcpDriver`, dërgim-marrje me vektor dhe lidhje `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: marrja e menaxhuar, vetë-shërimi `ENOBUFS` me unazën e buferëve dhe dërgim pa kopjim `SEND_ZC`.
- `src/ktls.rs`: strukturat e çelësve `SOL_TLS` dhe `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, kodim-dekodim i mesazheve të kontrollit GSO/GRO dhe rëziku automatik kur brendshmi nuk është i disponueshëm.
- `src/uds.rs`: `UdsDriver` dhe grumbullimi i përshkruesve të marrjes së lidhjeve të palidhura.
- `src/fs.rs`: `LinuxFile` dhe `FsDriver` me origina të plota asinkrone skedarësh, direktorish dhe sinkronizimi.
- `src/splice.rs`: menaxhimi me pusht qylave dhe `SendFileDriver`.
- `examples/wake_cancel.rs`: demonstrim i ndezjes midis gërmave, operacioni asinkron i bosh dhe kthim i buferit me kufizim kohe.

## Përdorimi dhe interfacedet

Shembull i plotë i ekzekutueshëm më poshtë përket `examples/wake_cancel.rs`:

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

### Drejtuesi bazë dhe ndezja midis bërësve

- `LinuxPlatform` implementon `Platform`, duke krijuar me `new_driver` një `Rc<LinuxDriver>` të lidhur me gërmën aktuale dhe një `LinuxWake` të transferueshme midis gërmave.
- `LinuxDriver` zbaton `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) dhe ofron `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` si dhe metoda vëzhgimi gjendjeje (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` implementon `RemoteWake`, `wake` për gërmat e zakonshme, `wake_from_core` kur gërma thirrëse mban drejtuesin prioriteton depozitim direkt me unazë mesazhesh.
- `op_code` eksponon konstantet e kodeve operacioni `io_uring` të përdorura nga sondat e brendshme.

### Zbulimi i topologjisë dhe ora

- `LinuxTopo` implementon `Topology`, lexon CPU-ta sistemit, nodet NUMA, grupet e hiperthelës dhe kufizimet cpuset/cgroup dhe ofron lidhjen e afinitetit të bërësve.
- `LinuxClock` implementon `Clock`, `mono_now_ns` kthen shenjën monotonike të nanosekondave.
- `platform::IS_NATIVE` tregon nëse ndërtimi aktual është i orientuar për platformën Linux.

### Soketat e përgjithshme dhe tabela fikse e skedarëve

Kërkon hapjen e veçorisë `net`.

- `UnboundSock` mbështjell dorën e soketosë së poshtme që nuk është lidhur me një unazë `io_uring` konkrete (implementon `AsRawFd` dhe `AsFd`, `domain` / `sock_type` për familjen dhe llojin e protokollit), mund të transferohet te bërësi objektiv me `sock_adopt`.
- `LinuxSock` mban një tregues opsional të vendit fiks të skedarit (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), duke e deregjistruar automatikisht vendin dhe duke mbyllur dorën gjatë shkompozimit të pronësisë.
- `LinuxBufPool` dhe `LinuxManagedBuf` ofrojnë bufera marrjeje të menaxhuara me arenë faqesh; mbështet regjistrimin e unazës së buferëve të brendshme (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` zbaton `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` e parapërcaktuar) dhe ofron ndërfaqe vëzhgimi të tabelës fiks të skedarëve dhe të rrjedhës (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### Transporti TCP dhe kodimi i brendshëm

- Pas hapjes së veçorisë `tcp`, `LinuxDriver` implementon `TcpDriver`, duke përfshirë `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (mbështes lidhjen TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` dhe `tcp_shutdown`.
- Kur `tcp` dhe `ktls` hapen njëkohësisht, eksportohen `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, konstantet `TLS_CIPHER_*` dhe strukturat `TlsCryptoInfo`, `LinuxSock` ofron implementim `AsKtlsFd` të disponueshëm për vendosjen e çelësve të dërgim-marrjes te brendshmi.

### Lote UDP dhe grumbullimi i segmenteve

Kërkon hapjen e veçorisë `udp`.

- `LinuxDriver` implementon `UdpDriver`, duke përfshirë konfigurimin sinkron (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), dërgim-marrje asinkrone me pako të vetme dhe lote (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) dhe rrugat e shpejta jo-blokuale (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Kufiri i lotesë është 64 paketa, kufiri i mbartjes GSO për pako të vetme konvergjohet sipas familjes protokolit te 65507 bajta IPv4 / 65487 bajta IPv6 nativë (probe `gso_max_seg` dështon ose rëzikon te 1); kur brendshmi nuk mbështet `UDP_SEGMENT` ose raporton gabim kufiri, ndahet automatikisht ose kalohet te rruga `sendmmsg`.

### Soketa Unix

Kërkon hapjen e veçorisë `uds`.

- `LinuxDriver` implementon `UdsDriver`, ofron `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` dhe `uds_shutdown`, mbështes soketat me rrugë dhe me hapësira emrimit abstrakt.

### Operacionet e skedarëve dhe dërgim pa kopjim

- Pas aktivizimit të veçorisë `fs` eksportohet `LinuxFile` (`raw_fd` dhe `AsRawFd`); `LinuxDriver` zbaton `FsDriver` dhe ofron zbulim `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` dhe `SyncMode::Barrier` ekinë përmes `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` e parapërcaktuar, si dhe `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Kur `fs` dhe `tcp` hapen njëkohësisht, `LinuxDriver` implementon `SendFileDriver::send_file_raw`, kastron qyla në çiftë brenda bërësit dhe transporton asinkronisht intervale skedarësh te soketa me rrugë përmes `splice`.

### Ndërtimi i kryqëzuar jo-Linux

Për objektivat jo-Linux, nuk eksportohen drejtuesi, rrjeti dhe skedarët, mbahet vetëm `LinuxError` dhe `From<LinuxError> for io::Error`, duke garantuar se hapësirat e punës të sipërm mund të përfundojnë ndërtimin dhe verifikimin ndërplatformë në macOS, Windows etj.
