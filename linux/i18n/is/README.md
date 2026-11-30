[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Linux-bakenda hio-framkvæmdarsviðsins, beint framkvæmdur á `io_uring` frumkjaralagi, veitir einþráðs framkvæmdarslími toppólgreiningu, blönduðri vökun, fastum skráarslóðum, TCP, kjarna-TLS, UDP-hópkjarla og skiptingarsöfnun, Unix-svæðistakkafötum og skráareinsamræmdum forritunareiningum.

Lokið kjarnaboen heldur bússkiptum og lýskirætti fram að skilafærslu, en venjulegir kerfallar þjónustar engum hringi. `hio_linux` festir hringdæmi, í gangi slóðir og bússkiptapól á einn starfskjarna, deilir einungis vökunarhandfangi `LinuxWake` yfir þráða; vökun notar fyrst sameiginlegt atómt vakandi merki, starfskjarna sömu ferlar geta beint skilað lokið atburðum í gegnum skilaboðahring.

## Helstu eiginleikar

- Núll-húpakjarnalag: skipunarraðgreinir, lokaðraðgreinir og sameiginlegur hringhaus er skv. kjarna-ABI byte-fyrir-byte, staðfest með safntíma stærð og fráviks-skýringum, án þriðja ataka hús.
- Forfengjanlegur eiginleikaburður: hringupphaf er afturhæft eftir `EINVAL` merki miðað við kjarnaútgáfu stuðning, skilaboðaröðunargreining og hringlýskra skráning eru beðin að virkjun og afturhæfð í almennum brauð þegar vantar.
- Blönduð kjarnayfirborðsvökun: `LinuxWake` heldur vökumarki, `eventfd` og markhúslýsku; þegar markkjarninn hvíll ekki er kerfallið ekki spennt, yfir starfskjarna er `IORING_OP_MSG_RING` núll-handfangsskipting notuð fyrst, venjulegir þráðar afturhæfðir `eventfd`.
- Samhæmdur endurhleðsla og einingargjaf: `OpFuture` yfirfærir bússkipta eigandarétt í slóðsamhengi og raðstæður samhæmdri endurhleðslu þegar í gangi ástand er hulið, bússkipti, bússkiptahring lánsblock eða ný móttaklýska er freistað eftir kjarna seinkaða skilafærslu.
- Einfald innstillingar bíð: Vaknapólun og staðsett innstilling fara inn í kjarnann með sömu `submit_and_wait(1, ...)` boði – bíðsnúningur bærir ekki lengur viðbæðinn kerfabúskall fyrir innstillingu.
- Endurnýting tímabilsbifs: Stutt leið opnun og lítil dreift-samfærsla deila `ScratchPool` í stjórnanda; leiðarbíf og `iovec`-tafla endurnýtast milli snúninga og uppgagnun er þróttuð eftir geymsluhlið í hvíld.
- Einfald slóðleit: Fullnægingarátburður notar eitt `get_checked_mut`-kall til að staðfesta kynslóð og ná slóð samtímis; frekkuð eða útrunnin fullnæging er skorið burt án endurtekinna tafluleita.
- Samþýtt niðurgreining: `LinuxFile` og `LinuxSock` deila einum `Rc<OwnedFd>`; aðgerðir í ferðinni halda hver afrit; `Drop` losar hætta-öryggilega á köllandi þráði með sjálfgefnu `file_drop` / `sock_drop`, án þess að raða verkefni.
- Skilyrðabundin hvíld-uppgagnun: `has_dirty_reclaim` er sett í `true` aðeins þegar slab hefur endurnýjanlegar síður, uppgagna-krókur er skráður eða staðsett bíf er yfir geymsluhlið – tómi hringur getur því stoppað óendanlega án tóma hringdar.
- Lóðréttnis eiginleikasnið: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` eru hver á sinn vegur hliðarræðsla; óLinux mark getur þó komið í safn, aðeins `LinuxError` er útflutt.

## Eiginleikahliðarræðsla

| Eiginleikanafn               | Samhliðun              | Ný eiginleikur                                                                                                  |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Sjálfgefinn tómur eiginleiki | Enginn                 | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                            |
| `net`                        | Enginn                 | Þynnl fast skráarslóðatöfla, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                      |
| `tcp`                        | `net`                  | `TcpDriver` framkvæmd, bússkiptahring móttaka (með `ENOBUFS` endurhleðslu) og `SEND_ZC` núll-skrefi afturfærsla |
| `ktls`                       | Enginn (kræfist `tcp`) | `SOL_TLS` / `TCP_ULP` lykla skráning og `AsKtlsFd`                                                              |
| `udp`                        | `net`                  | `UdpDriver` framkvæmd, 64 pakkabatch skil-sending, GSO/GRO skiptingarsöfnun og ósamhæmd sprettsbraut            |
| `uds`                        | `net`                  | `UdsDriver` framkvæmd, `AF_UNIX` braut og fræðileg svæðistakkaföt samhæmd tengjaskil-sending                    |
| `fs`                         | Enginn                 | `LinuxFile`, `FsDriver` fastskref les-skrif, `O_DIRECT`, `fsync`/`fdatasync`, forskipting og skráamagn          |

Þegar bæði `fs` og `tcp` eru virkuð, `LinuxDriver` framkvæmir að auki `SendFileDriver`, með pípupól og `splice` til að klára núll-skrefi skráa-til-takkaföt flutning.

## Skráarlag

- `src/lib.rs`: eininga skipan, eiginleikahliðarræðsla og crate rót opinn útflutningur.
- `src/error.rs`: `LinuxError` og umbreyting til `io::Error`.
- `src/topo.rs`: `LinuxTopo` toppól greining (samkvæmt cgroup/cpuset fjöldi) og `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` kjarnagrip, fastar, `op_code` og kerfallið hús.
- `src/uring/ring.rs`: hring minni samsögn, skipan og lokið vísi farþróun.
- `src/uring/mod.rs`: `LinuxPlatform` og `LinuxDriver` atburðaslið framkvæmd.
- `src/wake.rs`: atómt vakandi merki, `eventfd` og skilaboðahring vökun framkvæmd `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` afturhleðsla og einingargjaf stillistólmótor og tímaútrunnar forritunareining.
- `src/net.rs`: þynnl fast skráarslóðir, `LinuxSock`, `UnboundSock`, `LinuxBufPool` og `NetDriver`.
- `src/bufring.rs`: kjarnaskráður bússkiptahringur `PbufRing` og slóðeiningargjaf.
- `src/tcp.rs`: `TcpDriver`, vektor skil-sending og `MSG_FASTOPEN` tenging.
- `src/tcp_zc.rs`: stjórnt móttaka, bússkiptahring `ENOBUFS` sjálfvirk lækning og `SEND_ZC` núll-skrefi sending.
- `src/ktls.rs`: `SOL_TLS` lyklagrip og `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO stjórnunarskilaboða kóðun/afkóðun og ófær kjarni sjálfvirk afturfærsla.
- `src/uds.rs`: `UdsDriver` og einingartengj móttaklýsku einingargjaf.
- `src/fs.rs`: `LinuxFile` og `FsDriver` allur samhæmd skráa, möppu og samhæðslu forritunareining.
- `src/splice.rs`: pípa pól stjórnun og `SendFileDriver`.
- `examples/wake_cancel.rs`: yfir þráða vökun, samhæmd engin-hending og tímaútrunn bússkipti afturgjaf sýning.

## Notkun og gildi

Nánast fullkomin keyranleg dæmi samsvarar `examples/wake_cancel.rs`:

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

### Grunnstýri og yfir-kjarna vökun

- `LinuxPlatform` framkvæmir `Platform`, með `new_driver` erð myndar bindandi núverandi þráð `Rc<LinuxDriver>` og yfir þráða getur sendur `LinuxWake`.
- `LinuxDriver` frumvistar `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) og veitir `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` ásamt stöðufarseindum (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` framkvæmir `RemoteWake`, `wake` fyrir venjulega þráða, `wake_from_core` þegar kalliðri þráður heldur stýri fer fyrst yfir skilaboðahring bein-sending.
- `op_code` ber fram innri ræðslu `io_uring` skipana fasta.

### Toppól greining og klukka

- `LinuxTopo` framkvæmir `Topology`, les kerfallið CPU, NUMA hnútar, yfirþráðshópar og cpuset/cgroup takmörkun og veitir kjarna nágranna festingu.
- `LinuxClock` framkvæmir `Clock`, `mono_now_ns` skilur einleiðandi núts sekúndu tíma merki.
- `platform::IS_NATIVE` sýnir hvort núverandi safn er stefnt að Linux vettvangi.

### Almenn takkaföt og fast skráatöfla

Kræfur `net` eiginleika.

- `UnboundSock` húsum óbundið undirgögn takkaföt lýska (framkvæmir `AsRawFd` og `AsFd`, `domain` / `sock_type` skoða samskiptahöfðing og tegund), getur færð til markkjarna með `sock_adopt`.
- `LinuxSock` hefur valfrjálst fast skráarslóðarvís (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), með eigendæmi niðurbroti sjálfvirkt skráa slóðina loka lýsku.
- `LinuxBufPool` og `LinuxManagedBuf` veita síðuskjöl stjórnt móttaksbússkipti; stuðningur við kjarna bússkiptahring skráning (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` frumvistar `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, sjálfgefið `sock_drop`) og veitir fastar skrártöflufarseindir og pólunarviðmót (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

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

- Þegar `fs` eiginleiki er virkaður er `LinuxFile` útflutt (með `raw_fd` og `AsRawFd`), `LinuxDriver` frumvistar `FsDriver` og veitir `direct_supported`-greiningu, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` og `SyncMode::Barrier` fara um `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, sjálfgefið `file_drop`, auk `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Þegar bæði `fs` og `tcp` eru virkuð, `LinuxDriver` framkvæmir `SendFileDriver::send_file_raw`, cachar kjarnainnri pól pípur og færir með `splice` samhæmt skráabil til streymi takkaföt.

### ÓLinux kryddisafn

Í óLinux marki er ekki útflutt stýri, net og skráa tegundir, aðeins `LinuxError` og `From<LinuxError> for io::Error` verður eftir, tryggir að efri svæði geti klárað yfir-vettvang safn og skoðun á macOS, Windows o.s.frv umhverfi.
