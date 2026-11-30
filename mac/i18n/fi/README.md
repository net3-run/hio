[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio-ajoympäristön macOS-taustatoteutus on rakennettu suoraan `kqueue`:n `kevent64`-rajapinnan päälle, ja se tarjoaa yksiytimiselle suoritussilmukalle topologian ja palvelunlaadun hallinnan, säikeiden väliset herätykset, sokettien valmiusvälimuistin, TCP:n, UDP:n, Unix-domain-soketit sekä tarvittaessa käynnistyvän tiedostopoolin.

macOS:ssa ei ole `eventfd`:ä, eikä soketeille voida tehdä asynkronisia submit-operaatioita. `hio_mac` ajaa silmukkaa yhdellä `kqueue`-deskriptorilla, ja submitointi, valmistuneiden operaatioiden keräys sekä herätykset kulkevat samaa polkua; tavallisia tiedostoja ei voida ohjata `kqueue`:lla, joten ne annetaan tarvittaessa käynnistyvän tiedostopoolin säikeille.

## Ydintoiminnot

- Yksideskriptoristapohjainen tapahtumakierto: alutukset, keräykset ja herätykset jakavat saman `kqueue`:n; muutokset jaetaan 128 kohdan erinä ytimelle ja luetaan `EV_ERROR`-vastaukset, tapahtuerajana on myös 128.
- Reunaliipaisut valmiusilmoitukset: ensimmäisen adoptioinnin yhteydessä `EVFILT_READ` ja `EVFILT_WRITE` (`EV_CLEAR`) valmistellaan väliaikaisesti ja rekisteröidään eränä seuraavan `submit_wait`-kierroksen yhteydessä, joten vakaassa tilassa lähetys ja vastaanotto eivät enää lähetä muutoksia; jokainen soketti on suoraan yhteydessä yksiytimiseen `Rc<SockReady>`-välimuistiin, eikä kuumalla polulla ole lukituksia.
- Erikkylmäinen herätys: `MacWake` pitää yhteisen herätyssuurteen ja rekisteröidyn `EVFILT_USER`:n; kun kohdekierros on käynnissä, muuttuu vain lippu, ja `NOTE_TRIGGER` lähetetään ytimelle vasta silloin, kun kohde on unessa tai aikanunee.
- Palvelulaadun sijoittaminen: `MacTopo` lukee suorituskyky- ja tehokkuusydint `hw.perflevel*`-asetuksista, asettaa `pthread`-palvelulaadun luokat sijoitustyöskentelyn yhteydessä ja lisää Mach-välimuistisidonnaisuu­den vinkin.
- Valinnainen levypooli: `FsPool` käynnistyy ensimmäisen tiedosto-operaation yhteydessä, ja työnsäikeet pysyvät suorituskykyytimissä `QOS_CLASS_USER_INITIATED`-luokassa, jotta synkroniset purskeet eivät aiheuta klusterien välisen herätyksen viivettä; ydin ja työnsäikeet kommunikoivat kahden 128 tavuun kohdistetun yhden tuottajan ja yhden kuluttajan renkaan kautta, ja renkaan paikat mahtuvat yhteen välimuistiriviin (`FsOp` ≤ 48 tavua, `SubJob` ja `DoneJob` ≤ 64 tavua), kun taas vapaat `OpenPath`- ja `IovSet`-boksit palautetaan pooliin uudelleenkäyttöä varten.
- Synkroninen hajotus: `MacFile`:n ja `MacSock`:n `Drop` vapauttaa deskriptorin ja valmiusrekisteröinnin suoraan kutsuvassa säikeessä oletusarvoisten `file_drop` / `sock_drop` -toimintojen kautta eikä varaa tehtäviä tai edellytä silmukan olevan käynnissä.
- Oikeuskulmaisten ominaisuuksien viipalointi: `net`, `tcp`, `udp`, `uds` ja `fs` ovittavat erikseen, ja vastaavat primitiivit tuodaan mukaan tarpeen mukaan.

## Ominaisuuksien ovitus

| Ominaisuus   | Mukana kytkeytetään | Uudet toiminnallisuudet                                                                                          |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Tyhjä oletus | Ei                  | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`, `MacError`  |
| `net`      | Ei                  | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, socketien valmiustaulukko                                |
| `tcp`      | `net`               | `TcpDriver`-toteutus, `connectx`-yhteys, vektoripohjainen I/O, `kevent64_s::data`-ohjeiden mukainen hallittu pakettien vastaanotto                    |
| `udp`      | `net`               | `UdpDriver`-toteutus, 64 paketin erälähetys/-vastaanotto, ECN-lähetys/-vastaanotto, yhdistetyn socketin kohdettarkistus                                        |
| `uds`      | `net`               | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS`:llä usean handleen atomisen siirron)                                    |
| `fs`       | Ei                  | `MacFile`, `FsOp`, `FsPool`, asynkroniset tiedosto-operaatiot, `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)    |
| `watch`    | Ei                  | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/putki) ja `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Ei                  | `ShmDriver` ja `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | Ei                  | `ProcSpawnDriver` (`posix_spawnp`-valkolistaperintö, `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | Ei                  | `TtyDriver` ja `MacRawGuard`                                                                         |
| `signal`   | Ei                  | `SignalDriver` ja `MacSignal` (`EVFILT_SIGNAL`)                                                     |

Kun sekä `fs` että `tcp` on otettu käyttöön, `MacDriver` toteuttaa lisäksessä `SendFileDriver`:n, joka siirtää tiedostoväliteen sovitintaan Darwinin `sendfile`:n avulla.

## Tiedostorakenne

- `src/lib.rs`: moduulirakenne, ominaisuuksien ovitus ja crate-juuren julkiset vientit.
- `src/error.rs`: `MacError` ja muunnos `io::Error`:iin.
- `src/topo.rs`: `MacTopo`:n topologian tulkinta ja palvelulaadun sijoittaminen, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: yhteinen herätyssuurre ja `EVFILT_USER`:in perusteella toteutettu `MacWake`:n herätys.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` ja `kevent64`:n perusteella toteutettu tapahtumakierto.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, sovittimen osoitteen koodaus ja valmiustila­odotus.
- `src/tcp.rs`: `TcpDriver`, `connectx`-liittymä, vektori-lähetys ja -vastaanotto, hallittu paketinvastaanotto ja `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x`-erätuotanto ja paketti kerrallaan -paluu.
- `src/uds.rs`: `UdsDriver`, Unix-domain-osoitteen koodaus ja vanhentuneiden polkujen talteenotto.
- `src/fs_pool.rs`: `FsPool`, yksituottaja-yksikuluttaja-renkaat, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` ja `SendFileDriver`.
- `examples/wake_cancel.rs`: erikkylmäisen herätyksen, avustavan tyhjennyksen, vaiheittaisen alutuksen ja tyhjennyksen talteenoton esittely.

## Käyttö ja rajapinnat

Seuraava täydellinen suoritettava esimerkki vastaa tiedostoa `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one macOS loop.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS cannot pin a thread id, so placement asks for the QoS class of the
    // chosen core instead and adds a Mach cache-affinity hint beside it.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel event, so the sender keeps
    // ringing until one wake event was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // A base build stages no kernel change, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation releases the buffers a drained burst left behind.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Perusohjain ja erikkylmäinen herätys

- `MacPlatform` toteuttaa `Platform`:n, `probe_topo` palauttaa `MacTopo`:n, `new_driver` luo nykyiselle vielle sidotun `Rc<MacDriver>`:n ja erikkylmäisesti siirrettävän `MacWake`:n. `MacDriver::new` on vastaava vaihtoehto.
- `MacDriver` toteuttaa `IoDriver`:n ja tarjoaa `flush_submit`, `submit_wait`, `reclaim_idle` ja `local_wake`. `submit_wait(None)` odottaa valmistumista, herätystä tai signaalia; `Some(d)` rajaa odotusajan; `i32::MAX`-sekuntia suurempi aikakatkaisu leikataan.
- `MacDriver` sisältää myös `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` ja `register_aux_drain`. Kun `net` on käytössä, tarjolla on `ready_live_cnt` ja `ready_seg_cnt`; kun `fs` on käytössä, tarjolla on `fs_pool_started` ja `fs_pool`.
- `AuxDrain::drain` palauttaa tällä kierroksella käsitellyt kohtien määrän. `submit_wait` tyhjennä rekisteröidyt lähteet kerran ennen nukkumista ja kerran paluun jälkeen, joten ydinvielle syötetyt kohdat eivät tarvitse odottaa ajastinta; muiden vielle syötetyt kohdat saapuvat herätyksen yhteydessä.
- `MacWake` toteuttaa `RemoteWake`:n, ja `wake`:a voi kutsua millä viellä tahansa. Käsittimen sulkemisen jälkeen kutsu on tyhjätoiminto; kun kohdekierros on käynnissä, asetetaan vain yhteinen lippu; `EVFILT_USER` aktivoituu vasta, kun kohde on tyhjällä.

### Topologian havaitseminen ja kellot

- `MacTopo` toteuttaa `Topology`:n, lukee `hw.nperflevels`- sekä `hw.perflevel{level}.logicalcpu`- ja `hw.perflevel{level}.physicalcpu`-arvot, merkitsee tason 0 suorituskykyydimeksi ja loput tehokkuusydimeksi; puuttuessa palataan `hw.logicalcpu`:hin, `hw.ncpu`:hin ja `hw.physicalcpu`:hin.
- `pin_current` asettaa ydintyyppien perusteella `QOS_CLASS_USER_INTERACTIVE`:n tai `QOS_CLASS_UTILITY`:n ja kirjoittaa välimuistisidonnaisustunnisteen `thread_affinity_policy`:n kautta; `pin_verify` lukee sidonnaisuus­strategian takaisin, ja jos ydin ei tue kyselyä, käytetään tämän vielen palvelulaadun vinkkiä.
- `MacClock` toteuttaa `Clock`:in, ja sekä `now_ns` että `mono_now_ns` lukevat `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Tämä kello on commpage:ssa, näytteenotto ei mene järjestelmäkutsuun, ja se pysyy monotonisena prosessin elinkaaren ajan.
- `platform`-moduuli on olemassa vain macOS-kootuksissa, ja `IS_NATIVE` on aina tosi.

### Yleiset sovittimet ja puskit

Vaatii `net`-ominaisuuden käytössä.

- `UnboundSock` kapseloi deskriptorin, joka ei ole vielä sidottu kierrokseen, toteuttaa `AsRawFd`:n ja `AsFd`:n; protokollaperheen ja tyypin voi tarkastaa `domain`:n ja `sock_type`:n kautta, ja sen voi siirtää vielen välillä arvopohjaisesti.
- `MacSock` on kierrokseen kiinnitetty sovitin; se tarjoaa `raw_fd`, `domain`, `sock_type` ja `AsRawFd`. Tyyppiä ei voi siirtää eri vielle, ja tuhoamisessa palautetaan valmiuspaikka.
- `MacBufPool` tarjoaa `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ja `mapped_byte_cnt`; `MacManagedBuf` tarjoaa `len`, `cap`, `is_empty`, `class`, `as_slice` ja toteuttaa `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` ja `SetLen`.
- `MacDriver` toteuttaa `NetDriver`:n ja tarjoaa `sock_open`-, `sock_adopt`-, `sock_from_std_tcp`-, `sock_from_std_udp`-, `buf_pool_new`- ja `sock_close`-toiminnot sekä oletusarvoisen `sock_drop`:n. Uudet deskriptorit asetetaan yhtenäisesti ei-blokkaaviksi sekä `FD_CLOEXEC`- ja `SO_NOSIGPIPE`-tiloihin, ja `SockCfg`:n mukaisesti otetaan käyttöön osoitteen uudelleenkäyttö, `TCP_NODELAY`, lähetys- ja vastaanottopuskurit sekä `IPV6_V6ONLY`.
- Osoitteen koodauksessa kirjoitetaan `sin_len`- tai `sin6_len`-arvo; dekoodauksessa tarkistetaan ensin, että pituus riittää kattamaan osoiteruudun ja vastaavan variantin, ja vasta sitten lukee kentät.

### TCP-siirto ja tiedostojen lähetys

- Kun `tcp`-ominaisuus on käytössä, `MacDriver` toteuttaa `TcpDriver`:n: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ja `tcp_shutdown`.
- `tcp_connect_with` yrittää ensin kutsua `connectx`:ää ja lähettää ensimmäisen paketin SYN:n mukana; jos ydin hylkää kutsun, palataan tavalliseen `connect`:iin ja lähetystoimintoon. Asynkronisen yhteyden rakentamisen jälkeen onnistuminen ja hylkääminen eristetään `SO_ERROR`:n perusteella.
- Vektorilähetys ja -vastaanotto käyttävät `readv`:ä ja `writev`:ä; enintään 16 `iovec`-elementtiä tallennetaan pinoon, yli siirretään keräksylle ja rajoitetaan `IOV_MAX`:illa. `tcp_send_zc` Darwiniin ei tarjoa nollakopiointireittiä, vaan se on sama kuin `tcp_send`.
- `tcp_recv_managed` lukee valmiustapahtuman mukana kulkevan tavun vinkin, tarkistaa tarvittaessa `FIONREAD`:in ja yhden `MSG_PEEK`:n avulla, ja lainaa sitten pienimmän mahdollisen poolilokin vinkin perusteella; jos vinkki osuu tyhjää, poolilokki palautetaan ja kierros nukkui uudelleen.
- Kun sekä `fs` että `tcp` on käytössä, `MacDriver::send_file_fd` ja `SendFileDriver::send_file_raw` käyttävät `sendfile`:ä tiedostoväliteen siirtämiseen. Ydin kirjoittaa etenevät tavut myös `EAGAIN`-virheen tai signaalikeskeytyksen yhteydessä, ja kierros etenee siirto­osoitteen mukaisesti; nollapituinen pyyntö palautetaan suoraan ennen kutsua.

### UDP-erä­kä­sit­te­ly ja ECN

Vaatii `udp`-ominaisuuden käytössä.

- `MacDriver` toteuttaa `UdpDriver`:n, joka sisältää synkroniset asetukset (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynkroniset yksittäispaketti- ja erälähetys- sekä -vastaanotot (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) sekä ei-estotavat lyhyt­reitit (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Yhden erän yläraja on 64 datagrammaa. `recvmsg_x` ja `sendmsg_x` ratkaistaan `dlsym(RTLD_DEFAULT, ...)`-kutsuilla ensimmäisellä käytöllä ja cache­ta­an prosessin tasolla; jos symboli puuttuu tai palauttaa `ENOSYS`, `ENOTSUP` tai `EOPNOTSUPP`, palataan paketti kerrallaan `recvmsg`:iin ja `sendmsg`:iin. Debug-kootuksessa `HIO_MAC_UDP_NO_MSG_X`:in määrittäminen pakottaa paluun perus­poluille.
- `MsghdrX` julistetaan XNU:n `struct msghdr_x`:n mukaisesti, ja käännösajan väitteet kiinnittävät julkisen `msghdr`-rakenteen jokaisen kentän offsetin sekä koko rakenteen koon ja alignerin XNU-rakenteeseen.
- Vastaanottaja lukee paketittaisen liikenneluokan `IP_RECVTOS`- tai `IPV6_RECVTCLASS`-ominaisuudella ja ottaa alimmat kaksi bittiä ECN-merkiksi; `set_tos_ecn` kirjoittaa `IP_TOS`:iin ja `IPV6_TCLASS`:iin.
- Liitetyn sovitin­ta kohdistuvan erälähetyksen yhteydessä `getpeername`-kutsulla luetaan vastapuoli ja verrataan paketti kerrallaan; epä­sovitu­su­teessa raportoidaan `EISCONN`, jotta `sendmsg_x` ei hiljaisesti ohita kohde­osoitetta liitettyn polulla.
- `set_gro` hyväksyy pyynnön mutta ei suorita yhteen­liit­tämistä; `gso_max_seg` palauttaa 1; `udp_send_gso` luovuttaa jokaisen osan erillisen datagrammin­a erä­kutsulle.

### Unix-domain-sovittimet

Vaatii `uds`-ominaisuuden käytössä.

- `MacDriver` toteuttaa `UdsDriver`:n ja tarjoaa `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ja `uds_shutdown`.
- Polun on oltava tyhjää eroava tiedostojärjestelmän polku: abstrakti nimi, jonka ensimmäinen tavu on NUL, hylätään, sisäinen NUL tai polku, joka yhdessä loppu-NUL:in kanssa ei mahdu `sun_path`:in pituuteen, tuottavat virheen; koodauksessa kirjoitetaan `sun_len`, ja pituus kattaa osoiteruudun, polun ja loppu-NUL:n.
- `uds_bind`-toiminnossa `EADDRINUSE`-virheen kohdalla suoritetaan ensin datagrammi­vilkaisu polkua kohti: vain vanhentunut merkintä, joka on yhä sovitintiedosto ja palauttaa `ECONNREFUSED`:n, poistetaan ja yritetään uudelleen; aktiivinen kuuntelija, tavallinen tiedosto, hakemisto ja symbolinen linkki jätetään sellaisiksi.

### Tiedostotoiminnot ja levytyöpohja

Vaatii `fs`-ominaisuuden käytössä.

- `MacFile` tarjoaa `raw_fd`, `AsRawFd` ja `Debug`. Deskriptori tallennetaan `Rc<OwnedFd>`-muodossa; käynnissä olevat toiminnot pitävät omia kopioitaan, ja tulevaisuuden kappaleen peruuttamisen sekä käsittimen hylkäämisen jälkeen sulkeminen hoituu viimeisen haltijan toimesta.
- `FsPool` käynnistyy tarpeen mukaan `MacDriver::fs_pool`:in kautta. `submit` palauttaa `FsFuture`:n, `submit_batch` palauttaa syöttöjärjestyksessä olevan `Vec<FsFuture<R>>`:n, joiden tulokset ovat `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` ja `worker_qos` ovat havainnollistamiskäyttöön.
- `FsOp` tarjoaa `nop`:in, `callback`:in sekä epäturvalliset rakennus­menetelmät `read_at` ja `write_at`, jotka edellyttävät kutsujan varmistavan deskriptorin ja puskurin eloonjäämisen. Jos tulevaisuuden kappale hylätään liian aikaisin, renkaan paikan peruutuksilippu katkaisee suorituksen, ja hylätty taakka pysäytetään paikan viereen, missä ydinviela vapauttaa sen, kun valmiustapahtumat tyhjennetään.
- Ydin- ja työvielen välillä on kaksi 256 paikan yksituottaja-yksikuluttaja-renkautta, joiden kaksi indeksiä kukin vie yhden 128 tavun välimuistirivin; työviela suorittaa `SeqCst`-aitauksen ennen nukkumista ja ydinviela ennen ovikello­kutsua, jotta ARM64:llä ei tapahtu tallennuksen ja latauksen uudelleenjärjestelyä, joka menettäisi herätyksen. Työviela käsittelee operaation panikoinnin ja julistaa virhevalmiuden, jotta renkaan paikka ei menetetäisi pysyvästi.
- `MacDriver` toteuttaa `FsDriver`:n: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, oletusarvoisen `file_drop`:n sekä `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` ja `fs_read_dir`.
- Darwiniin ei ole `O_DIRECT`:ää, mutta `direct_supported` palauttaa tosi: avauksessa `F_NOCACHE`-lipulla suljetaan kyseisen deskriptorin yhteinen puskuri­välimuisti; jos vinkki hylätään, avaus epäonnistuu; `no_cache` tekee parhaansa. Tavallinen luku- ja kirjoitustoiminto luovutetaan työvielle `pread`:in ja `pwrite`:n kautta, yhden kerran pituudella enintään `i32::MAX`; `O_APPEND`-lippuinen käsittely käyttää `write`:ä, koska XNU hylkää liitteen semantiikan `pwrite`:ssä.
- `file_sync`:ssä `SyncMode::Data` ja `SyncMode::Barrier` käyttävät `F_BARRIERFSYNC`:ää ja `SyncMode::Full` käyttää `F_FULLFSYNC`:ää; jos levyosio ei tue kyseistä komentoa, palataan `fsync`:iin. `fs_sync_dir` avaa hakemiston `O_DIRECTORY`-lipulla ja suorittaa `F_FULLFSYNC`:n.
- `file_alloc` varaa `F_PREALLOCATE`:n ja `F_PEOFPOSMODE`:n avulla tilaa kohtaan asti: ensin vaaditaan jatkuvuutta, ja epäonnistumisen jälkeen yritetään ilman jatkuvuutta; `file_advise` kytkkee `F_RDAHEAD`:lla jatkuvaa esilukua, ja `Advise::DontNeed` palautuu suoraan.

### Ei-macOS-ristikohtaus

Ei-macOS-tavoitteessa ohjain-, verkko- ja tiedostomoduuleja ei koota, vaan vientinä on vain `MacError` ja `From<MacError> for io::Error`, eikä `platform`-moduulia ole olemassa. Näin ylemmät työpisteet voivat suorittaa alustat­yli­tyyppisen käännöksen ja tarkistuksen mm. Linuxissa ja Windowsissa.
