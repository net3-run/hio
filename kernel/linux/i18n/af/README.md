# hio_linux

die Linux-agterkant van hio se uitvoertyd, wat gelyktydig 'n `io_uring`-voltooiingsgebaseerde gebeurtenissiklus en 'n `epoll`-bereidheidsgebaseerde gebeurtenissiklus verskaf, en aan die enkeldraad-uitvoersiklus topologiese ontdekkings, interdraad-ontwekkings, vaste lêerslots, TCP, kern-TLS, UDP-batchverwerking en segmentasie-aggregasie, Unix-domein-sokkels en asinkrone lêerprimitiwe verskaf.

Elke vrystellingspak kies outomaties die agterkant op grond van die omgewing: nuwe kerne gebruik `io_uring`, terwyl ouer kerne of beperkte konteneiers terugval na `epoll`. Beide siklusse deel dieselfde stel openbare tipes; `LinuxDriver` en alle handvatsels is kompilieringstyd-agterkant-enums, en die protokol-lag hoef nie van die daadwerklike implementasie besked te hê nie.

Voltooiingsgebaseerde kernversoeke hou die buffer en beskrywerstand tot terugkeer vas, terwyl gewone stelseldraade nie aan enige ring geaffilieer is nie. `hio_linux` vas die ringinstansie, in-vaarre slots en bufferpoel aan 'n enkele werk-kern, en deel slegs die interdraad-ontwekkerhandvatsel `LinuxWake`; ontwekking gaan verhooglik deur die gedeelde atoomwakevlag, en werk-kerne in dieselfde proses kan voltooi-gebeurtenisse direk deur die boodskapring oorplaas.

## Kernkenmerke

- Dubbel-agterkant-outomasie: `LinuxBackend` onderskei outomaties, gedwonge `io_uring` en gedwonge `epoll`; outomatiese modus stoor die ontdekkingskonklusie in 'n proseskategorie-driestadige kas (onbekend, beskikbaar, onbeskikbaar). Onbekend: eers `io_uring_disabled` nagaan en dan 'n daadwerklike ring skep; sukses word as beskikbaar geregistreer, vermoë-weiering as onbeskikbaar; beskikbaar: ring direk skep, indien tydens uitvoering gedeaktiveer, word dit as onbeskikbaar herregistreer; onbeskikbaar: gaan direk na `epoll`. Tydelike hulpbrakgebrek val slegs terug, maar verander nie die kas nie.
- Faling beteken terugval: wanneer `io_uring_setup` `ENOSYS`, `EPERM`, `EACCES` of `EINVAL` teruggee, word dit as permanent onbeskikbaar geregistreer en na `epoll` geskakel; stelsels met `io_uring_disabled=2` word nie ondervrag nie. Foute wat nie tydelike hulpbrakgebrek is nie, word ongewysig omhoog gegee en nie gekas nie.
- Handvatsels meld onmiddellik foute oor agterkante: 'n `epoll`-siklus se sokkel of lêer aan 'n `io_uring`-driver oorgee gee `InvalidInput`, en raak nie beskrywers wat nie aan dié siklus hoort nie.
- Nul-omwikkeling kernkoppelvlak: stoor-ry-items, voltooi-ry-items en gedeelde ring-koppe word byte-vir-byte volgens kern ABI gemap, geverifieer deur kompiltietyd-grootte- en verskuiwingsassessies, sonder derde-party omwikkelbibliotek.
- Graduele eienskaps-sonderhandeling: ring-inisialisering val terug op `EINVAL`-vlagte volgens kernweergawe-ondersteuning; ops-kode-onderkenning en ringbeskrywerregistrasie word insgediens aktief gestel en val terug op 'n universele pad indien ontbrekend.
- Gemengde tussenskerf-wek: `LinuxWake` hou die wak-kenteken, `eventfd` en teiken-ringbeskrywer; as die teikenkern nie in slaap is nie, word geen stelselaanroeping aangestoot nie; tussenswerf-wek prioritiseer `IORING_OP_MSG_RING` nul-handvating-verskaffing, en gewone drade val terug op `eventfd`.
- Asinkrone kansellasie en wees-opruiming: `OpFuture` oordra buffer-eienaarskap na die sleu-konteks en rangskik asinkrone kansellasie as dit in op-pad-toestand weggegooi word; buffer-areas, buffer-ring geleende blokke of nuwe ontvang-beskrywers word slegs na die kern se vertraagde terugkeer vrygestel.
- Enkele stuur-wag: Ontwaak-poling en opgestapelde stuur betree die kernalik via dieselfde `submit_and_wait(1, ...)`, die wagronde betaal nie meer 'n ekstra stelseloproep vir die stuur nie.
- Herbruik van skrabkussings: Kortpad-oopmaak en klein versprei-samel deel die drywer se `ScratchPool`; padyenkussing en `iovec`-tabel word per ronde hergebruik; herwinning by onaktiwiteit word gedrempel binne die retensieplafon.
- Enkele slot-opsoek: Voltooi-gebeurtenisse gebruik een `get_checked_mut` om generasie te valideer en die slot gelyktydig te verkry; vrygemaakte of verouderde voltooiings word direk verwerp, sonder herhaalde tabelopsoek.
- Sinchronie destruksie: `LinuxFile` en `LinuxSock` deel 'n enkele `Rc<OwnedFd>`; lopende operasies hou elk 'n kloon; `Drop` via standaard `file_drop` / `sock_drop` vrylaai veilig en kanselselwig op die aanroepdraad, queue geen take nie.
- Kondisionele onaktiewe herwinning: `has_dirty_reclaim` word slegs waar gestel wanneer herwinbare bladsies in die slab verskyn, 'n herwinninghok geregistreer is, of die opgestapelde kussing die retensieplafon oorskry; draylusse kan dan onbegrensd blokkeer sonder dray.
- Ortognale funksie-snywerke: `uring`, `poll` en `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` word elk onafhanklik deur kompilasiegates gebeheer; nie-Linux-teikens word as leë libraries gekompileer, wat seker maak dat die bo-afwerkruimte kruisplattvormkontroles kan voltooi.
- Hardeware- en omgewingontdekking: die `tune`-module lees `topology/core_type` en `cpu_capacity` om Perf/Eff-kerne te onderskei (indien die lêers afwesig of die waarde onbekend is, word alles as Perf beskou), volg die cgroup v2 `cpu.max` (of v1 `cpu,cpuacct`-mont se `cpu.cfs_quota_us`) voorouerketting om CPU-kwotas te bepaal, en bepaal lae-verbruikmodus vanaf die ACPI-platvormvlak of batterystaat; `profile_env` stel die resultate saam in 'n `ProfileEnv`. `probe_eff_cpu_li` verskaf die energie-doeltreffende kernlys binne dieselfde ontdekkingsloop, `confine_eff_cpu` beperk die blokkerende werkers aan dié versameling, `bind_local_numa` stel `MPOL_PREFERRED` vir die eerste toegelate kern se NUMA-knoop in, en roepers met bestaande topologie gebruik `bind_local_numa_node` om die knoop direk te spesifiseer; as die kern dit nie ondersteun nie, toestemming ontbreek, of die knoop buite die reeks is, word `false` teruggegee in plaas van 'n fout.
- Gedeelde Linux-primitiwe: topologie, ure, sein-enjins, batch-gidsverwerking, prosessies, gedeelde geheue, lêer-aanskou en kern-TLS word in [hio_linux_sys](https://docs.rs/hio_linux_sys) sentraal geïmplementeer; hierdie crate doen slegs kontrakbinding en heruitvoering.

## Eienskappoorte

| Funksienaam   | Saam geaktiveer              | Nuwe vermoëns                                                                                       |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Standaard-funksies | `uring`, `poll`       | Dubbel-agterkant-kiesbaarheid                                                                                   |
| `uring`  | Geen                    | `io_uring`-voltooiingsiklus, rou ring-opkodes `op_code`                                                  |
| `poll`   | `hio_epoll`           | `epoll`-bereidheidsiklus                                                                             |
| `net`    | Geen                    | `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` wat deur beide agterkante gedeel word; `io_uring`-vaste lêerslottabel |
| `tcp`    | `net`                 | `TcpDriver`; `io_uring` buffer-ring-gebeheerde ontvangs (insluitende `ENOBUFS`-heraanvulling) en `SEND_ZC`, `epoll`-bereidheidsaangedrewe stuuring en ontvangs   |
| `ktls`   | Geen                    | `SOL_TLS` / `TCP_ULP` sleutelinstallasie; wanneer `tcp` gelyktydens aktief is, `LinuxSock` implementeer `AsKtlsFd`                      |
| `udp`    | `net`                 | `UdpDriver`, 64-pakket batch-stuiring/ontvangs en nie-blokkerende skiet-snelbaan; `io_uring` het bykomende GSO/GRO segmentasie-aggregasie                   |
| `uds`    | `net`                 | `UdsDriver`-implementasie, `AF_UNIX`-paaie en abstrakte sokkels se asinkrone verbindings en verkeer                                       |
| `fs`     | Geen                    | `LinuxFile`, `FsDriver` vas-punt lees/skryf, `O_DIRECT`, `fsync`/`fdatasync`, voorreservering en gidsbeheer            |
| `signal` | Geen                    | `SignalDriver`, `LinuxSignal`; beide agterkante deel die `sigaction`-afhandelaar en ontwekker-beskrywerslot                   |
| `shm`    | Geen                    | `ShmDriver` en `LinuxShm`                                                                      |
| `proc`   | Geen                    | `ProcSpawnDriver`, `proc_spawn` en `proc_kill`                                                  |
| `tty`    | Geen                    | `TtyDriver` en `LinuxRawGuard`                                                                 |
| `watch`  | Geen                    | `WatchDriver`, gids-aanskou, proses-eindewag en rou beskrywer-wag                                           |

Ten minste een van `uring` of `poll` is vereis, anders faal die Linux-teikenskompilering. Wanneer `fs` en `tcp` gelyktydens aktief is, implementeer `LinuxDriver` bykomend `SendFileDriver`: `io_uring` gebruik pyp-pool `splice`, `epoll` gebruik `sendfile`.

## Lêerindeling

Hierdie crate hou slegs die agterkantkeuse en draagbare handvatsellaag; die implementasies van beide gebeurtenissikluses is in hul onderskeie agterkant-crates.

- `src/lib.rs`: moduleorganisasie, eienskappoorte en crate-wortel publieke eksport.
- `src/tune.rs`: P/E-kerntipes en energie-doeltreffende kernlys, cgroup CPU-kwotas, lae-verbruikstatus en NUMA-lokaal binding-ontdekking.
- `src/select/mod.rs`: `LinuxBackend`-keuse, eenmalige ontdekking, kontrakoorvoer van `LinuxDriver` / `LinuxWake` / `LinuxPlatform` en alle handvat-enums.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` wat deur beide agterkante gedeel word, en `LinuxSock` se `AsKtlsFd` sleutelinstallasie.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Voer die individue driver-kontrakte oor na die huidige agterkant, `io_uring` of `epoll`.
- Topologie, ure, sein-enjins, batch-gidsverwerking, prosessies, gedeelde geheue, lêer-aanskou en kern-TLS word deur hio_linux_sys geïmplementeer; die crate-wortel heruitvoer slegs `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` en die kTLS-interfaces.
- `io_uring`-voltooiingsgebaseerde implementasie (kern-ABI, ring, kansellasie, ontwekking, sokkels, buffer-ring en lêerprimitiwe) is in [hio_uring](https://docs.rs/hio_uring).
- `epoll`-bereidheidsgebaseerde implementasie is in [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: oor-draad-wek, asinkrone no-op en timeout-buffer-tergawing demo.

## Gebruik en koppelvlakke

Die volgende volledige uitvoerbare voorbeeld stem ooreen met `examples/wake_cancel.rs`:

```rust
//! Gemengde ontwekking, asinkrone nie-gebeurtenis en tyduitloop-buffer-teruggewing op 'n enkele Linux-gebeurtenissiklus.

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

  /// Voer die demodemonstrasie uit.
  pub fn run() -> io::Result<()> {
    // Rou nie-gebeurtenis en tyduitloopslotte bestaan slegs op die voltooiingsgebaseerde agterkant.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Gewone stelseldraade hou nie 'n ring, dus kan dit slegs die gebeurtenistegetal verhoog.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asinkrone nie-gebeurtenis word deur dieselfde siklus voltooi.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Tyduitloop hou die buffer lewend en word na verloop ongewysig teruggegee.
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

### Agterkantkeuse

- `LinuxBackend::Auto` gebruik outomatiese ontdekking as verstek: die omgewingvariabele `HIO_LINUX_BACKEND` het prioriteit, dan word `/proc/sys/kernel/io_uring_disabled` gelees, en laastens word een werklike `io_uring_setup`-verifikasie gedoen; 'n suksesvol geskep ring word direk in gebruik geneem sonder om 'n bykomende ontdekkingsring te skep.
- `HIO_LINUX_BACKEND` aanvaar `auto`, `uring`, `io_uring`, `epoll` en `poll`; ander waardes gee `InvalidInput`.
- `LinuxDriver::with_backend` kan die agterkant eksplisiet dwing; 'n agterkant wat nie gekompileer is nie, gee `Unsupported`.
- `LinuxDriver::backend` gee die daadwerklik gebruikte `IoUring` of `Epoll` terug.
- `LinuxPlatform::new_driver` is ekwivalent aan `LinuxDriver::new` en gebruik outomatiese modus.

### Basiese stuurprogram en tussenskerf-wek

- `LinuxPlatform` implementeer `Platform`, en skep via `new_driver` 'n `Rc<LinuxDriver>` gebind aan die huidige draad, asook 'n `LinuxWake` wat oor drade oorgedra kan word.
- `LinuxDriver` implementeer `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), en bied `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` asook statuswaarnemingsmetodes (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). Die `epoll`-agterkant het geen rou ring-slotte nie; hierdie waarnemingsmetodes gee nul of `false` terug, en opslagmetodes gee `Unsupported`.
- `LinuxWake` implementeer `RemoteWake`; `wake` word deur gewone draade gebruik, en `wake_from_core` gebruik verhooglik die boodskapring vir direkte inskakeling as die roepende draad 'n driver hou en beide eindes `io_uring` is, anders val dit terug na `eventfd`.
- `op_code` blootgestel die `io_uring` ops-kode konstantes wat deur interne sondes gebruik word.

### Topologie-onderkenning en klok

- `LinuxTopo` implementeer `Topology`, lees stelsel CPU, NUMA-knope, hiperdraad-groepe en cpuset/cgroup-beperkinge, en bied kerf-affiniteitsbinding.
- `LinuxClock` implementeer `Clock`; `mono_now_ns` retourneer 'n monotoen nanosekonde-tydstempel.
- `platform::IS_NATIVE` dui aan of die huidige bou vir die Linux-platform is.

### Universele sokkels en vaste lêertabel

Benodig `net`-eienskap geaktiveer.

- `UnboundSock` inkapsuleer die onderliggende sokkelbeskrywer wat nog nie aan 'n spesifieke gebeurtenissiklus gebind is nie (implementeer `AsRawFd` en `AsFd`, `domain` / `sock_type` toon die protokolgeslag en -tipe), en kan via `sock_adopt` na die teiken-kern oorgeplaas word.
- `LinuxSock` bestaan uit 'n `io_uring`- of `epoll`-variant en bied `raw_fd`, `domain`, `sock_type` en `detach_fd`; die `io_uring`-variant het bykomend 'n vaste lêerslots-indeks `fixed_idx`, wat outomaties die slot afteken en die beskrywer sluit by eieganse dekonstruksie.
- `LinuxBufPool` en `LinuxManagedBuf` verskaf blads-arena-beheerde ontvangsbuffers, met waarneming van `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; die `io_uring`-variant het bykomend `pbuf_active`, `enobuf_cnt` en direkte `alloc`, terwyl die `epoll`-variant op kern-straataanwysings op vraag huur.
- Beide `LinuxDriver`-agterkante implementeer `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, verstek `sock_drop`); vaste lêertabel-waarneming (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) gee onder `epoll` nul terug.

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

- Met die `fs`-funksie aktief word `LinuxFile` (met `raw_fd` en `AsRawFd`) geëksporteer; `LinuxDriver` implementeer `FsDriver`, `Cap::direct_io` is waar, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (onder `io_uring`: `SyncMode::Data` en `SyncMode::Barrier` gebruik `IORING_FSYNC_DATASYNC`, onder `epoll`: die ooreenstemmende `fdatasync`; `SyncMode::Full` gebruik `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, verstek `file_drop`, asook `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Wanneer `fs` en `tcp` gelyktydens aktief is, implementeer `LinuxDriver` `SendFileDriver::send_file_raw`: `io_uring` kas in-kern paar-pyppe en gebruik `splice` om lêerintervalle asinkroon na stroomsokkels te verskuif; `epoll` gebruik `sendfile(2)` vir dieselfde nul-kopie stuur.
- `io_uring` ondersteun vaste buffers: `register_buf_li` registreer `IORING_REGISTER_BUFFERS` met 'n `IoSliceRaw`-lys, `file_read_fixed_at` en `file_write_fixed_at` gebruik die slotsindeks vir `READ_FIXED` / `WRITE_FIXED`, wat die bladselk-oorhead per oordrag voorkom; `unregister_buf_li` teken af, en by driver-dekonstruksie word dit outomaties afgeteken voordat die ring gesluit word.
- `register_buf_li` is 'n `unsafe`-metode: tydens registrasie moet buffer-addrasse en lengtes geldig bly, hulle kan nie vrygestel of hertoeken word nie. Die `epoll`-agterkant het geen vaste buffertabel nie; registrasie gee `Unsupported` terug, afteken is 'n leëoperasie.

### Nie-Linux kruis-bou

Onder nie-Linux-teikens word nie drivers, net- en lêertipes geëksporteer nie; die crate-hoofstuk is leeg, wat seker maak dat die bo-afwerkruimte op macOS, Windows en ander omgewings kruisplattvormkompilering en kontroles kan voltooi.
