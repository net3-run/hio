[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Die Linux-agterkant van die hio-ruimtetyd, direk gebaseer op die ruwe `io_uring`-kernkoppelvlak, verskaf topologie-onderkenning, gemengde wekker, vaste lêersleuie, TCP, kern TLS, UDP-batchedeling en segment-aggregasie, Unix-gebiedsokkels en lêerasink-primitiewe aan 'n enkele kern-uitvoersiklus.

Voltooi-tipe kernvrae hou buffer- en beskrywingstoed vas tot hulle terugkeer; gewone stelseldrede is nie aan enige ring toegewys nie. `hio_linux` vas die ring-instantie, op-pad-sleuie en bufferpoel aan 'n enkele werk-kern, en deel slegs die wekkerhandvating `LinuxWake` oor drade; wek prioritiseer die gedeelde atomêre wak-kenteken, en werk-kerne in dieselfde proses kan voltooi-gebeurtenisse direk via die boodskap-ring verskaf.

## Kernkenmerke

- Nul-omwikkeling kernkoppelvlak: stoor-ry-items, voltooi-ry-items en gedeelde ring-koppe word byte-vir-byte volgens kern ABI gemap, geverifieer deur kompiltietyd-grootte- en verskuiwingsassessies, sonder derde-party omwikkelbibliotek.
- Graduele eienskaps-sonderhandeling: ring-inisialisering val terug op `EINVAL`-vlagte volgens kernweergawe-ondersteuning; ops-kode-onderkenning en ringbeskrywerregistrasie word insgediens aktief gestel en val terug op 'n universele pad indien ontbrekend.
- Gemengde tussenskerf-wek: `LinuxWake` hou die wak-kenteken, `eventfd` en teiken-ringbeskrywer; as die teikenkern nie in slaap is nie, word geen stelselaanroeping aangestoot nie; tussenswerf-wek prioritiseer `IORING_OP_MSG_RING` nul-handvating-verskaffing, en gewone drade val terug op `eventfd`.
- Asinkrone kansellasie en wees-opruiming: `OpFuture` oordra buffer-eienaarskap na die sleu-konteks en rangskik asinkrone kansellasie as dit in op-pad-toestand weggegooi word; buffer-areas, buffer-ring geleende blokke of nuwe ontvang-beskrywers word slegs na die kern se vertraagde terugkeer vrygestel.
- Enkele stuur-wag: Ontwaak-poling en opgestapelde stuur betree die kernalik via dieselfde `submit_and_wait(1, ...)`, die wagronde betaal nie meer 'n ekstra stelseloproep vir die stuur nie.
- Herbruik van skrabkussings: Kortpad-oopmaak en klein versprei-samel deel die drywer se `ScratchPool`; padyenkussing en `iovec`-tabel word per ronde hergebruik; herwinning by onaktiwiteit word gedrempel binne die retensieplafon.
- Enkele slot-opsoek: Voltooi-gebeurtenisse gebruik een `get_checked_mut` om generasie te valideer en die slot gelyktydig te verkry; vrygemaakte of verouderde voltooiings word direk verwerp, sonder herhaalde tabelopsoek.
- Sinchronie destruksie: `LinuxFile` en `LinuxSock` deel 'n enkele `Rc<OwnedFd>`; lopende operasies hou elk 'n kloon; `Drop` via standaard `file_drop` / `sock_drop` vrylaai veilig en kanselselwig op die aanroepdraad, queue geen take nie.
- Kondisionele onaktiewe herwinning: `has_dirty_reclaim` word slegs waar gestel wanneer herwinbare bladsies in die slab verskyn, 'n herwinninghok geregistreer is, of die opgestapelde kussing die retensieplafon oorskry; draylusse kan dan onbegrensd blokkeer sonder dray.
- Ortogonale eienskap-slice: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` word elkeen onafhanklik deur poort-kompilering gebeheer; nie-Linux-teikens kan steeds normaalweg gekompileer word, met slegs `LinuxError` geëksporteer.

## Eienskappoorte

| Eienskapnaam         | Gekoppelde aktivering     | Nuwe vermoëns                                                                                                          |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Verstek-leë eienskap | Geen                      | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                   |
| `net`                | Geen                      | Sparse vaste lêersleu-tabel, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                             |
| `tcp`                | `net`                     | `TcpDriver`-implementasie, buffer-ring-beheerde ontvang (met `ENOBUFS` herbvul) en `SEND_ZC` nul-kopie-skryfval        |
| `ktls`               | Geen (benodig `tcp` saam) | `SOL_TLS` / `TCP_ULP` sleutelinstallasie en `AsKtlsFd`                                                                 |
| `udp`                | `net`                     | `UdpDriver`-implementasie, 64-pak batch-ontvang/stuur, GSO/GRO segment-aggregasie en nie-blokkerende burst-vinnige pae |
| `uds`                | `net`                     | `UdsDriver`-implementasie, `AF_UNIX`-pae en abstrakte sokkel asinkrone verbindings/ontvang/stuur                       |
| `fs`                 | Geen                      | `LinuxFile`, `FsDriver` vaste-punt-lees/skryf, `O_DIRECT`, `fsync`/`fdatasync`, voor-toewysing en gidsbestuur          |

Wanneer `fs` en `tcp` saam geaktiveer word, implementeer `LinuxDriver` addisioneel `SendFileDriver`, wat via 'n pyp-pool `splice` gebruik om nul-kopie-oordrag van lêer na sokkel te voltooi.

## Lêerindeling

- `src/lib.rs`: moduleorganisasie, eienskappoorte en crate-wortel publieke eksport.
- `src/error.rs`: `LinuxError` en omsetting na `io::Error`.
- `src/topo.rs`: `LinuxTopo` topologie-ontleding (volg cgroup/cpuset kwotas) en `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` kernstrukture, konstantes, `op_code` en stelselaanroep-omwikkeling.
- `src/uring/ring.rs`: ring-geheugemapping, stoor- en voltooi-kursor-vordering.
- `src/uring/mod.rs`: `LinuxPlatform` en `LinuxDriver` gebeurtenissiklus-implimentasie.
- `src/wake.rs`: atomêre wak-kenteken, `eventfd` en boodskap-ring wek-implimentasie `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` kansellasie-opruiming toestemaskien en timeout-primitiewe.
- `src/net.rs`: sparse vaste lêersleu, `LinuxSock`, `UnboundSock`, `LinuxBufPool` en `NetDriver`.
- `src/bufring.rs`: kern-geregistreerde buffer-ring `PbufRing` en sleu-opruiming.
- `src/tcp.rs`: `TcpDriver`, vektor-ontvang/stuur en `MSG_FASTOPEN`-verbinding.
- `src/tcp_zc.rs`: beheerde ontvang, buffer-ring `ENOBUFS` selfherstel en `SEND_ZC` nul-kopie-stuur.
- `src/ktls.rs`: `SOL_TLS` sleutelstruktuur en `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO beheerboodskap-enkodeer/dekodeer en outomatiese terugval vir onbeskikbare kerne.
- `src/uds.rs`: `UdsDriver` en wees-verbinding-ontvang-beskrywer opskudding.
- `src/fs.rs`: `LinuxFile` en `FsDriver` volledige asinkrone lêer, gids en sinkronisasie-primitiewe.
- `src/splice.rs`: pyp-poelbestuur en `SendFileDriver`.
- `examples/wake_cancel.rs`: oor-draad-wek, asinkrone no-op en timeout-buffer-tergawing demo.

## Gebruik en koppelvlakke

Die volgende volledige uitvoerbare voorbeeld stem ooreen met `examples/wake_cancel.rs`:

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

### Basiese stuurprogram en tussenskerf-wek

- `LinuxPlatform` implementeer `Platform`, en skep via `new_driver` 'n `Rc<LinuxDriver>` gebind aan die huidige draad, asook 'n `LinuxWake` wat oor drade oorgedra kan word.
- `LinuxDriver` implementeer `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), en verskaf `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` asook staat-aanskou-metodes (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` implementeer `RemoteWake`; `wake` is vir gewone drade, en `wake_from_core` prioritiseer direkte boodskap-ring-verskaffing wanneer die roep-draad die stuurprogram hou.
- `op_code` blootgestel die `io_uring` ops-kode konstantes wat deur interne sondes gebruik word.

### Topologie-onderkenning en klok

- `LinuxTopo` implementeer `Topology`, lees stelsel CPU, NUMA-knope, hiperdraad-groepe en cpuset/cgroup-beperkinge, en bied kerf-affiniteitsbinding.
- `LinuxClock` implementeer `Clock`; `mono_now_ns` retourneer 'n monotoen nanosekonde-tydstempel.
- `platform::IS_NATIVE` dui aan of die huidige bou vir die Linux-platform is.

### Universele sokkels en vaste lêertabel

Benodig `net`-eienskap geaktiveer.

- `UnboundSock` omsluit 'n onderliggende sokkel-beskrywer wat nie aan 'n spesifieke `io_uring`-ring gebind is nie (implementeer `AsRawFd` en `AsFd`; `domain` / `sock_type` wys protokol-familie en tipe), en kan via `sock_adopt` na die teikenkern verskuif word.
- `LinuxSock` het 'n opsionele vaste lêersleu-indeks (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`); by eienaarskap-ontbinding word die sleu outomaties ongereistreer en die beskrywer gesluit.
- `LinuxBufPool` en `LinuxManagedBuf` verskaf ontvang-buffers bestuur per bladsy-arena; ondersteun kern buffer-ring-registrasie (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` implementeer `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, standaard `sock_drop`), en verskaf vaste lêertabel-aanskou en poling-interfaces (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### TCP-oordrag en kern-versleuteling

- Nadat die `tcp`-eienskap geaktiveer is, implementeer `LinuxDriver` `TcpDriver`, wat `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (ondersteun TFO-verbinding), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` en `tcp_shutdown` dek.
- Wanneer `tcp` en `ktls` saam geaktiveer word, word `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*`-konstantes en die `TlsCryptoInfo`-reeks strukture geëksporteer; `LinuxSock` bied 'n werkende `AsKtlsFd`-implementasie om stuur/ontvang-sleutels in die kern in te spuit.

### UDP-batchedeling en segment-aggregasie

Benodig `udp`-eienskap geaktiveer.

- `LinuxDriver` implementeer `UdpDriver`, wat sinkron konfigurasie (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinkrone enkelpak- en batch-ontvang/stuur (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) en nie-blokkerende vinnige pae (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) insluit.
- 'n Enkele batch se boonste grens is 64 datagrams; GSO se enkelpak-lys-laadjie limiet konvergeer per protokol-familie na IPv4 65507 bajte / inheems IPv6 65487 bajte (`gso_max_seg`-sonde fal of aftroom, terugkeer 1); as die kern `UDP_SEGMENT` nie ondersteun nie of oor-limiet foute, word outomaties opgedeeld of die `sendmmsg`-pad gebruik.

### Unix-gebiedsokkels

Benodig `uds`-eienskap geaktiveer.

- `LinuxDriver` implementeer `UdsDriver`, wat `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` en `uds_shutdown` verskaf, en ondersteun paadjie- en abstrakte naamruimte-sokkels.

### Lêeroperasies en nul-kopie-stuur

- Met die `fs`-eigenskap geactiveer word `LinuxFile` geëksporteer (`raw_fd` en `AsRawFd`), `LinuxDriver` implementeer `FsDriver`, verskaf `direct_supported`-sondering, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` en `SyncMode::Barrier` gebruik `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standaard `file_drop`, asook `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Wanneer `fs` en `tcp` saam geaktiveer word, implementeer `LinuxDriver` `SendFileDriver::send_file_raw`, wat in-kern gepaarde pype kas en via `splice` asinkroon lêer-intervalle na stroomsokkels oorbring.

### Nie-Linux kruis-bou

Op nie-Linux-teikens word geen stuurprogramme, netwerk- of lêer-tipes geëksporteer nie; slegs `LinuxError` en `From<LinuxError> for io::Error` bly bewaar, sodat hoër-liggaam werksruimtes kruis-platvorm kompilering en inspeksie op macOS, Windows en ander omgewings kan voltooi.
