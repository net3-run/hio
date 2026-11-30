[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Linuxov backend za izvajalno okolje hio, izpeljan neposredno na surovenem jedrskem vmesniku `io_uring`, ki enojemu jedrskemu izvedbenemu zanki zagotavlja topološko raziskovanje, mešano bujenje, fiksne datotečne režke, TCP, jedrsko TLS, UDP pošiljanje in sekciranje, Unix domenske vtičnice in asinhroni datotečni primitivi.

Zaključni jedrski zahtevki do vrnitve neprekinjeno držijo pušterje in opisno stanje, običajni sistemski niti pa ne pripadajo nobenemu koloboru. `hio_linux` koloborske instance, v teku režke in pušterne police pripne na eno delovno jedro, med niti pa deli le ročej za bujenje `LinuxWake`; bujenje prednostno poteka prek skupne atomske zastavice zavednega stanja, jedra v istem procesu pa lahko neposredno prek kolobora za sporočila dostavijo zaključna dogodka.

## Ključne značilnosti

- Vmesnik jedra brez ovojov: vnosni predmeti pošiljanja, vnosni predmeti zaključev in skupne koloborske glave so bajto-za-bajto preslikane v jedrski ABI, preverjene z zgradbenimi trditvami o velikosti in odmikih, brez ovojnih knjižnic tretjih.
- Postopno pregovarjanje funkcionalnosti: inicializacija kolobora po stopnji podpornosti jedrske različice povrne zastavico `EINVAL`, raziskovanje operacijskih kod in registracija koloborskih opisovalcev se po najboljših močeh omogoči in v primeru manjkanja se povrne v splošno pot.
- Mešano medjedrsko bujenje: `LinuxWake` nosi zastavico zavednosti, `eventfd` in ciljni koloborski opisovalec; ko ciljno jedro ne spi, se klic sistema ne sproži, med delovnimi jedri pa prednostno poteka dostava brez ročejja prek `IORING_OP_MSG_RING`, običajne niti pa se vrnejo na `eventfd`.
- Asinhroni preklic in odprta revizija: ko se `OpFuture` zavrne v teku, lastnina pušterja prenese na kontekst režka in v vrsto se postavi asinhroni preklic; po zamudni vrnitvi jedra se sprostijo pušterji, koloborskemu pušterju izposojeni bloki ali novi sprejeti opisuvalci.
- Enkratna oddaja z čakanjem: Bujenje kroglaščenja in začasovana oddaja vstopata v jedro prek istega `submit_and_wait(1, ...)`, krog čakanja ne zahteva več dodatnega klica sistema za oddajo.
- Ponovna uporaba začasnih predpomnilnikov: Odpiranje kratkih poti in majhno razpršeno-zbiranje skupaj uporabljata `ScratchPool` v gonilniku; predpomnilnik poti in tabela `iovec` se med krogi ponovno uporabljata, ob prostem času pa se po zgornji meji rezervacije zasnovno črpata.
- Enkratno iskanje mesta: Dogodek dokončanja z enim klicem `get_checked_mut` hkrati preveri generacijo in pridobi mesto, sprosčene ali potekle dokona se neposredno zavrnejo, brez ponovnega iskanja v tabeli.
- Sinkrona razgradnja: `LinuxFile` in `LinuxSock` skupaj uporabljata en `Rc<OwnedFd>`, operacije v teku vsaka drži kopijo; `Drop` prek privzeti `file_drop` / `sock_drop` varno sprosti v klicni niti (varno tudi ob prekinitvi), brez vrstitve opravil.
- Pogojeno črpkanje ob prostem času: `has_dirty_reclaim` postane resnično le, ko slab ima obnovljive strani, ko je registrirana kljuka za črpkanje ali ko začasovani predpomnilnik preseže zgornjo mejo rezervacije; krog brez dela zato lahko neskončno čaka, ne da bi bil v prostem teku.
- Pravokotni rezki funkcionalnosti: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` so vsak ločen vklopljen za gradnjo; ne-Linux cilji se lahko normalno gradijo, izvožen je le `LinuxError`.

## Vklapljanje funkcionalnosti

| Ime funkcionalnosti            | Samodejno vklopi           | Novе funkcionalnosti                                                                                                                              |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Privzeta prazna funkcionalnost | Ni                         | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                              |
| `net`                          | Ni                         | Razrednjena tabela fiksnih datotečnih režkov, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                       |
| `tcp`                          | `net`                      | Izpeljava `TcpDriver`, upravljano sprejemanje prek koloborskega pušterja (vklj. ponovna dopolnitev `ENOBUFS`) in `SEND_ZC` pisanje brez kopičenja |
| `ktls`                         | Ni (zahteva sovklop `tcp`) | Namestitev ključev `SOL_TLS` / `TCP_ULP` in `AsKtlsFd`                                                                                            |
| `udp`                          | `net`                      | Izpeljava `UdpDriver`, pošiljanje in sprejemanje po 64 paketov, sekciranje in agregacija GSO/GRO ter neblokirajoča hitra pot za izbruhe           |
| `uds`                          | `net`                      | Izpeljava `UdsDriver`, `AF_UNIX` poti in asinhrono vzpostavljanje, sprejemanje in pošiljanje abstraktnih vtičnic                                  |
| `fs`                           | Ni                         | `LinuxFile`, `FsDriver` z branjem in pisanjem na točkah, `O_DIRECT`, `fsync`/`fdatasync`, prednalaganje in upravljanje katalogov                  |

Ko sta vklopljeni `fs` in `tcp`, `LinuxDriver` dodatno izpelja `SendFileDriver`, ki s pomočjo pipe poola prek `splice` izvede prenos datotek v vtičnico brez kopičenja.

## Razporeditev datotek

- `src/lib.rs`: organizacija modulov, vklaplanje funkcionalnosti in javni izvoz na korenu crate.
- `src/error.rs`: `LinuxError` in pretvorba v `io::Error`.
- `src/topo.rs`: razčlenjevanje topologije `LinuxTopo` (upošteva kvote cgroup/cpuset) in `LinuxClock`.
- `src/uring/abi.rs`: jedrske strukture, konstante, `op_code` in ovoj klicev sistema za `io_uring`.
- `src/uring/ring.rs`: preslikava kolobora v pomnilnik, postopki pošiljanja in premikanje kazalcev zaključev.
- `src/uring/mod.rs`: izpeljava dogodkovne zanke za `LinuxPlatform` in `LinuxDriver`.
- `src/wake.rs`: atomska zastavica zavednosti, `eventfd` in izpeljava bujenja prek kolobora za sporočila za `LinuxWake`.
- `src/cancel.rs`: stanjski stroj za preklic in revizijo `UringOp`, `OpFuture` ter primitivi za čakanje.
- `src/net.rs`: razrednjene fiksne datotečne režke, `LinuxSock`, `UnboundSock`, `LinuxBufPool` in `NetDriver`.
- `src/bufring.rs`: v jedru registriran koloborski pušter `PbufRing` in revizija režkov.
- `src/tcp.rs`: `TcpDriver`, vektorsko pošiljanje in sprejemanje ter vzpostavljanje povezave `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: upravljano sprejemanje paketov, samopoprava `ENOBUFS` koloborskega pušterja in pošiljanje brez kopičenja `SEND_ZC`.
- `src/ktls.rs`: strukture ključev `SOL_TLS` in `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, kodiranje in odkodiranje nadzornih sporočil GSO/GRO ter samodejna povrnitev na nedostopna jedra.
- `src/uds.rs`: `UdsDriver` in revizija sprejemnih opisovalcev odprtih povezav.
- `src/fs.rs`: `LinuxFile` in `FsDriver` z celovitim nizom asinhronih datotečnih, katalogskih in sinhronizacijskih primitivov.
- `src/splice.rs`: upravljanje pipe poola in `SendFileDriver`.
- `examples/wake_cancel.rs`: demonstracija mednitnega bujenja, asinhronih praznih operacij in vrnitve pušterjev ob izteku časa.

## Uporaba in vmesnik

Naslednji popoln, zagon primer koderj ustreza `examples/wake_cancel.rs`:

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

### Osnovni gonilnik in medjedrsko bujenje

- `LinuxPlatform` izpelja `Platform`, prek `new_driver` ustvari `Rc<LinuxDriver>` pripeto trenutni niti in `LinuxWake`, ki ga je mogoče posredovati med niti.
- `LinuxDriver` implementira `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) in ponuja `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` ter metode opazovanja stanja (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` izpelja `RemoteWake`, `wake` je namenjen običajnim niti, `wake_from_core` pa v primeru, da kličoča nit drži gonilnik, prednostno dostavi neposredno prek kolobora za sporočila.
- `op_code` izpostavi konstante operacijskih kod `io_uring`, ki jih uporabljajo notranji raziskovalci.

### Raziskovanje topologije in ura

- `LinuxTopo` izpelja `Topology`, bere sistemske CPE, NUMA vozla, skupine pretiravanja in omejitve cpuset/cgroup ter zagotavlja vezavo jedrskih pripetosti.
- `LinuxClock` izpelja `Clock`, `mono_now_ns` vrne monotono nanosekundno časovno žago.
- `platform::IS_NATIVE` označi, ali je trenutna gradnja usmerjena na Linux platformo.

### Splošne vtičnice in tabela fiksnih datotek

Potrebuje vklop funkcionalnosti `net`.

- `UnboundSock` ovije osnovni opisovalec vtičnice, ki ni pripet določenemu koloboru `io_uring` (izpelja `AsRawFd` in `AsFd`, `domain` / `sock_type` za ogled protokolske družine in vrste), ga pa je mogoče s `sock_adopt` prenesti na ciljno jedro.
- `LinuxSock` nosi izbirni indeks fiksne datotečne režka (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), ob uničenju lastnine samodejno odpiše režek in zapre opisovalec.
- `LinuxBufPool` in `LinuxManagedBuf` zagotavljata sprejemne pušterje, upravljane po stranevskem arneni; podpirata registracijo jedrskega koloborskega pušterja (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` implementira `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, privzeti `sock_drop`) in ponuja opazovanje in kroglašenje trdne mize datotek (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### TCP prenos in jedrsko šifriranje

- Po vklopu funkcionalnosti `tcp` `LinuxDriver` izpelja `TcpDriver`, ki zajema `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (podpira vzpostavljanje TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` in `tcp_shutdown`.
- Ko sta vklopljeni `tcp` in `ktls`, se izvozijo `install_ktls_key`, konstante `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` ter serija struktur `TlsCryptoInfo`; `LinuxSock` ponuja uporabno izpeljavo `AsKtlsFd` za vnos sprejemnih in pošiljateljskih ključev v jedro.

### UDP pošiljanje in sekciranje

Potrebuje vklop funkcionalnosti `udp`.

- `LinuxDriver` izpelja `UdpDriver`, vključno s sinhronim nastavljanjem (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinhronim pošiljanjem in sprejemanjem enega paketa ter pošiljanjem (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ter neblokirajočo hitro pot (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Gornja meja na pošiljanje je 64 datagramov, gornja meja samostojnega paketa GSO se po protokolski družini omeji na 65507 bajtov IPv4 / 65487 bajtov rodnega IPv6 (če raziskovalka `gso_max_seg` ne uspe ali se zniža, vrne 1); če jedro ne podpira `UDP_SEGMENT` ali je dosežena meja, se samodejno razdeli ali preklopi na pot `sendmmsg`.

### Unix domenske vtičnice

Potrebuje vklop funkcionalnosti `uds`.

- `LinuxDriver` izpelja `UdsDriver`, ponuja `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` in `uds_shutdown`, podpira vtičnice z potjo in abstraktnim imenskim prostorom.

### Datotečne operacije in pošiljanje brez kopičenja

- Ob vklopljeni lastnosti `fs` se izvozi `LinuxFile` (`raw_fd` in `AsRawFd`), `LinuxDriver` implementira `FsDriver` in ponuja raziskavo `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` in `SyncMode::Barrier` potujeta prek `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, privzeti `file_drop` ter `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Ko sta vklopljeni `fs` in `tcp`, `LinuxDriver` izpelja `SendFileDriver::send_file_raw`, v jedru predpomni par pipe in prek `splice` asinhrono prenese datotečne območja v točkovni vtičnici.

### Križna gradnja za ne-Linux

Na ne-Linux ciljih se ne izvozijo gonilniki, omrežni in datotečni tipi, ohranjen je le `LinuxError` in `From<LinuxError> for io::Error`, kar zagotavlja, da zgornji deli delovnega prostora dokončajo krosplatformsko gradnjo in preverjanje v okoljih kot so macOS, Windows itd.
