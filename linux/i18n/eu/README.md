[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio exekuzio-denborako Linux atzeko-atala, zuzenean `io_uring` nukleo-interface zurinetan oinarritua; nukle bakarreko exekuzio-ziklorako topologia detekzioa, despertaketa hibridoa, fitxategi-txoko finkoak, TCP, nukleo TLS, UDP partida-prozesamendua eta segmentu-elkartzea, Unix domeinu socketak eta fitxategi asinkro-primitiboak ematen ditu.

Osatutako nukleo-eskaerek buferak eta deskribatzaile-egoera izaten jarraitzen dute itzuli arte, eta ohiko sistema-hileek ez dute errikik eramatean. `hio_linux` erre-instantzia, airean dauden txokoak eta bufer-pila nukle lan bakarrean finko ditu; `LinuxWake` esnari-ekoizpena hile artean partekatzen da soilik; despertaketa lehentasunez atomo partekatutako esnari-ikurraren bidez doa, prozesu bereko nukle lanei mesu-errearen bidez osapen-gertaerak zuzenean bidali ahal izaten zaie.

## Ezaugarri nagusiak

- Nukleo-interface zuriak, zaparraztakerik gabe: bidalketa-ilarako elementuak, osapen-ilarako elementuak eta partekatutako erre-habeak nukleo ABIan byte-z-byte mapatuak, konpilazio-denborako tamaina eta desplazamendu-asserzioek egiaztatuz, hirugarrenen inguratze-libururik gabe.
- Ezaugarri hitzartze graduala: erre-hasieratzeak nukleo-bertsioaren euskararen arabera `EINVAL` banderak atzera erakusten ditu, eragiketa-kode detekzioa eta erre-deskribatzaile erregistroa ahal den heinean gaituta, falta bada bide orokorrera itzulita.
- Nukle arteko despertaketa hibrida: `LinuxWake`-k esnari-ikurra, `eventfd` eta helburu erre-deskribatzailea edaten ditu; helburu nuklea lo egonez gero ez du deitu-sistema eragiten, nukle lan artean `IORING_OP_MSG_RING` zero-ekoizpen mezuen bidez gureago da, ohiko hilek `eventfd`-ra itzultzen dira.
- Asinkro-utzi eta orpha-berreskuratzea: `OpFuture` airean dagoen egoera baztertzean bufer-jabetza txoko-testuingurura igarotzen du eta asinkro-utzi ilaratzen du, nukleo-atzerapen-itzulian buferak, bufer-erre maletak edo jasotze-deskribatzaile berriak askatzen ditu.
- Bidalketa bakarreko itxaroten: dezarpen-polinkea eta behin-behineko bidalketa `submit_and_wait(1, ...)` deitu berean sartzen dira nukleora; itxaroten rola ez du bidalketak sistema-deitura gehigarri bat ordaintzen.
- Buffer behin-behinekoak berriro erabiltzea: bide laburreko irekierak eta sakabanatu-pilatu txikiak gidatzaileko `ScratchPool` partekatzen dute; bide-buffer eta `iovec` taulak rolen arabera berriro erabiltzen dira, eta inaktiboan mantentze-mugara arte berreskurtzen dira.
- Slot bakarreko bilaketa: amaitu-gertaerak `get_checked_mut` deitu bakarriz kudea aldi berean egiaztatzen du eta slot lortzen du; askatutako edo iraungitutako amaituak zuzenean baztertzen dira, taula berriro bilatu gabe.
- Desagerpen sinkronikoa: `LinuxFile`-k eta `LinuxSock`-k nukle bakarreko `Rc<OwnedFd>` partekatzen dute; bidalean dauden eragiketa bakoitzak kopuru bat darama; `Drop`-k lehenetsitako `file_drop` / `sock_drop` bidez deitu-hiletan seguru deuseztatzen du, ez du zereginak ilaratzen.
- Inaktibo-baldintzatuko berreskura: `has_dirty_reclaim` soilik egia jartzen da slab-ek berreskura daitekeen orriak agertzen direnean, berreskura-hookak erregistratuta badaude, edo behin-behineko buffer-a mantentze-muga gainditzen duenean; bukle hutsa mugagabe blokeatu dezake huts egin gabe.
- Ortogonal ezaugarri-tarteak: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` bakoitza banakako banderak kontrolatutako konpilazioa; Linux ez den helburuak modu normala konpilatzen ditu, `LinuxError` soilik esportatzen.

## Ezaugarri-banderek

| Ezaugarri-izena             | Elkarrekin gaituta              | Gaitasun berriak                                                                                                                     |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Lehenetsita huts ezaugarria | Ezer ez                         | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                 |
| `net`                       | Ezer ez                         | Zilindro fitxategi-txoko taula esparrua, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                               |
| `tcp`                       | `net`                           | `TcpDriver` inplementazioa, bufer-erre jasotze kudeaketa (`ENOBUFS` berrizpina barne) eta `SEND_ZC` zero-kopiatze idatzi-itzulia     |
| `ktls`                      | Ezer ez (`tcp` ere gaitu behar) | `SOL_TLS` / `TCP_ULP` gakoen instalazioa eta `AsKtlsFd`                                                                              |
| `udp`                       | `net`                           | `UdpDriver` inplementazioa, 64 paka partida bidalketa/jasotzea, GSO/GRO segmentu-elkartzea eta blokeatze-gabea laster bidea          |
| `uds`                       | `net`                           | `UdsDriver` inplementazioa, `AF_UNIX` bide eta abstraktu socketen asinkro elkarrizketa-igorpena                                      |
| `fs`                        | Ezer ez                         | `LinuxFile`, `FsDriver` kokatu irakurketa/idazketa, `O_DIRECT`, `fsync`/`fdatasync`, aurretik-erreserbaketa eta direktorio kudeaketa |

`fs` eta `tcp` elkarrekin gaituta, `LinuxDriver`-k `SendFileDriver`-en inplementazio gainerakoa ematen du, hodi-pilaren bidez `splice` erabiliz fitxategitik socketa zero-kopiatze-transferentzia betetzeko.

## Fitxategi antolaketa

- `src/lib.rs`: moduluen antolaketa, ezaugarri-banderek eta crate erroaren esportazio publikoak.
- `src/error.rs`: `LinuxError` eta `io::Error`-ra transposizioa.
- `src/topo.rs`: `LinuxTopo` topologia-azterketa (cgroup/cpuset aurreztak jarraituz) eta `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` nukleo-egiturak, konstanteak, `op_code` eta deitu-sistema inguratzeak.
- `src/uring/ring.rs`: erre-memoria mapaketa, bidalketa eta osapen kursore aurreratzea.
- `src/uring/mod.rs`: `LinuxPlatform` eta `LinuxDriver` gertaera-ziklo inplementazioa.
- `src/wake.rs`: atomo esnari-ikurra, `eventfd` eta mesu-erre despertaketa inplementazioa, `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` utzi-berreskuratze egoera-makina eta muga-ordura primitiboak.
- `src/net.rs`: fitxategi-txoko esparru taula, `LinuxSock`, `UnboundSock`, `LinuxBufPool` eta `NetDriver`.
- `src/bufring.rs`: nukleo erregistro bufer-erre `PbufRing` eta txoko berreskuratzea.
- `src/tcp.rs`: `TcpDriver`, bektore bidalketa/jasotzea eta `MSG_FASTOPEN` elkarrizketa.
- `src/tcp_zc.rs`: kudeatutako jasotzea, bufer-erre `ENOBUFS` auto-osaketa eta `SEND_ZC` zero-kopiatze bidalketa.
- `src/ktls.rs`: `SOL_TLS` gako-egiturak eta `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO kontrol-mesuen kodetzeketa/ekodetzeketa eta euskaririk gabeko nukleoak auto-itzulia.
- `src/uds.rs`: `UdsDriver` eta orpha elkarrizketa jasotze-deskribatzaile berreskuratzea.
- `src/fs.rs`: `LinuxFile` eta `FsDriver` fitxategi, direktorio eta sinkronizazio asinkro-primitiboak guztiak.
- `src/splice.rs`: hodi-pilaren kudeaketa eta `SendFileDriver`.
- `examples/wake_cancel.rs`: hile arteko despertaketa, asinkro egin-ezera eta muga-ordura bufer bueltaren adibidea.

## Erabileraren eta interfazeak

Hurrengo osoko funtzionamenduko adibidea `examples/wake_cancel.rs`-rekin bat dator:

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

### Oinarrizko gidaria eta nukle arteko despertaketa

- `LinuxPlatform`-k `Platform` inplementatzen du, `new_driver` bidez hile unearrari lotutako `Rc<LinuxDriver>` eta hile artean pasatzen den `LinuxWake` sortzen ditu.
- `LinuxDriver`-k `IoDriver` inplementatzen du (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), eta `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` eta egoera-ikusmen metodoak ematen ditu (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake`-k `RemoteWake` inplementatzen du, `wake` ohiko hileentzako, `wake_from_core` gidaria deitzen den hilean mantentzen denean mesu-errearen bidez zuzeneko bidalketa bultzatzen du.
- `op_code` barneko probak erabiltzen dituen `io_uring` eragiketa-kode konstanteak erakusten ditu.

### Topologia detekzioa eta erlojua

- `LinuxTopo`-k `Topology` inplementatzen du, sisteman CPUak, NUMA nodoak, gaindun taldeak eta cpuset/cgroup murrizketak irakurtzen ditu eta nuklo-afinitate lotura eskaintzen du.
- `LinuxClock`-k `Clock` inplementatzen du, `mono_now_ns` mono-toniko nano-segundo zigilu-tenbora ematen du.
- `platform::IS_NATIVE` uneko eraikuntza Linux plataforma helburu duen edo ez adierazten du.

### Unibertsal socketak eta fitxategi-taula finkoa

`net` ezaugarria gaitu behar da.

- `UnboundSock`-k `io_uring` errerik ez duen oinarrizko socket-deskribatzailea inguratzen du (`AsRawFd` eta `AsFd` inplementatuz, `domain` / `sock_type` protokolo familia eta mota ikusteko), `sock_adopt` bidez helburu nuklerako migrazioa egiten daiteke.
- `LinuxSock`-k aukera-kide fitxategi-txoko indeixe lotua darama (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), jabetza-deserafektaketan automatikoki txoko erregistroa ezabatzen eta deskribatzailea ixten du.
- `LinuxBufPool` eta `LinuxManagedBuf` orrialde eremategi menpeko jasotze-bufferak ematen ditu; nukleo bufer-erre erregistroa euskaratzen du (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver`-k `NetDriver` inplementatzen du (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` lehenetsia), eta fitxategi-taula finkoaren ikusmen- eta polinkeo-interfazea ematen du (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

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

- `fs` ezaugarria gaitzean `LinuxFile` (`raw_fd` eta `AsRawFd`) esportatzen da; `LinuxDriver`-k `FsDriver` inplementatzen du eta `direct_supported` detekzioa, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` eta `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` bidez), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` lehenetsia, eta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` ematen ditu.
- `fs` eta `tcp` elkarrekin gaituta, `LinuxDriver`-k `SendFileDriver::send_file_raw` inplementatzen du, nuklo-barne hodi bikoteak cachean mantenduz eta `splice` bidez fitxategi-tartea streaming socketa arte asinkro transferitzen du.

### Linux ez dena xutara-eraikuntza

Linux ez den helburuetan gidariak, sareak eta fitxategi-motak ez dira esportatzen, `LinuxError` eta `From<LinuxError> for io::Error` soilik mantentzen dira, goiko lan-gunea macOS, Windows etab. inguruetan plataforma arteko konpilazioa eta egiaztaketa burutzea bermatzeko.
