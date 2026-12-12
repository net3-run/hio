# hio_mac

hio-ajonkerroksen macOS-takapää, toteutettu suoraan `kqueue`:n `kevent64`-rajapintaan perustuen; tarjoaa yksiydysajonahalle topologian ja laatutasojen hallinnat, poikkijäisen herättämisen, socket-valmiusvälimuistin, TCP-, UDP- ja Unix-domain-socketin sekä tarpeen mukaan käynnistettävän tiedostopoolin.

macOS:issa ei ole `eventfd`:tä eikä asynkroniaa lähetystä voi lähettää socketteihin. `hio_mac` käyttää yhtä `kqueue`-kuvaa ajonauteen; lähetys, keräys ja herättäminen tuodaan samalle polulle. Tavallisia tiedostoja ei voi ohjata `kqueue`:lla, joten ne luovutetaan tarpeen mukaan käynnistettävälle tiedostopooli-säärille.

## Ydintoiminnot

- Yksideskriptoristapohjainen tapahtumakierto: alutukset, keräykset ja herätykset jakavat saman `kqueue`:n; muutokset jaetaan 128 kohdan erinä ytimelle ja luetaan `EV_ERROR`-vastaukset, tapahtuerajana on myös 128.
- Reunatriggertoiminen valmius: ensimmäisessä adossiassa väliaikaisesti tallennetaan `EVFILT_READ` ja `EVFILT_WRITE` (`EV_CLEAR`); seuraavassa `submit_wait`-kierrossa lähetetään erärekisteröinti, vakiintuneessa välitilassa muutoksia ei enää lähetetä; käsittely käärii yhteisen moottorin `hio_reactor::Sock`-tyypin, suora yhteys `Rc<SockReady>`-yksiydysvälimuistiin, kuumapolulla ei lukkoja. Lähetysmenestyksen jälkeen kirjoitetaan suoraan `set_registered(true)` kulutetun etuliiton perusteella, `udata`:ta ei enää dekoodata eikä tauluun haeta, parittamien suodattimien merkkauksen kustannus ei riipu muutoksen pituudesta; kulutettu etuliitto etenee `change_head`-osoittimella, hakaan ei enää siirretä. Jos etuliitto katkaistaan parin keskeltä, pari pysyy odottavana ja vain kulutettu määrä vähennetään; socketin vapauttamisessa vain sen muutokselle asettaan hautakivimerkki ja vastaava odottava kohde poistetaan, halkan tiivistetään kerralla seuraavassa lähetysvaiheessa, ei enää järjestetä muita indeksejä socketikohtaisesti.
- Viivästetty vapautus partioina: kun kuva on lainassa kierron sulkemisen hetkellä, vapautettavat kohtaat lajitellaan kierron mukaan jonoon; joka kierroksella otetaan vain oman kierron partio, muiden partioiden odottavat vapautukset eivät osallistu skannaukseen, katoaneiden partioiden ryhmät vapautetaan samassa säärissä ennen ydinkirjauksen valmistumista.
- Peruslehtien ja kohdistuksen sopeuttaminen: `getattrlistbulk`:n eräpusku pyöristetään yläsuuntaan `hio_buf::page_byte()`-arvoon, välitietoa haetaan `statfs`-raportin puutteessa peruslehtiin; `F_PREALLOCATE`-välialue pyöristetään `hio_buf::io_align()`-arvoon (ei pienempi kuin 4 KiB peruslehti) ulospäin, 4 KiB:tä ei enää tulkita Apple Siliconin lehden kokoksi.
- Erikkylmäinen herätys: `MacWake` pitää yhteisen herätyssuurteen ja rekisteröidyn `EVFILT_USER`:n; kun kohdekierros on käynnissä, muuttuu vain lippu, ja `NOTE_TRIGGER` lähetetään ytimelle vasta silloin, kun kohde on unessa tai aikanunee.
- Laatutasojen sijoittaminen: `MacTopo` tulkistaa suorituskyky- ja tehoefektiivisytydinten `hw.perflevel*`-arvoista, sijoitettaessa asetetaan `pthread`:n laatutasoluokat ja lisätään Mach-välitunnisteen kohdistusvihje; ajonauha käyttää `QOS_CLASS_USER_INTERACTIVE`:ää, estävät työjäset voivat hakea `QOS_CLASS_UTILITY`:n `background_worker_init`:n kautta, ydinkirjauksen hylkäyessä vain peritty luokka säilytetään; tiedostopoolin järsen luokat havaitsee `hio_fsblock` itsenäisesti.
- Valinnainen tiedostopooli: `hio_fsblock::FsPool` käynnistyy ensimmäisessä tiedostotoiminnossa, työjäset asettuvat suorituskykyydilleen `QOS_CLASS_USER_INITIATED`-luokalla välttääkseen synkronipurkausten poikkiryhmien herättämisviiveet; ydin ja työjäset kommunikoivat kahden 128 tavun kohdistetun yksittäisen tuottajan-yksittäisen kuluttajan renkaan välityksellä, renkaan slotit rajataan yhteen välikohteeseen (`FsOp` ≤ 48 tavua, `SubJob` ja `DoneJob` ≤ 64 tavua), tyhjät `OpenPath`- ja `IovSet`-kotelo palautetaan pooliin toisokäyttöön.
- Synkroninen hajotus: `MacFile`:n ja `MacSock`:n `Drop` vapauttaa deskriptorin ja valmiusrekisteröinnin suoraan kutsuvassa säikeessä oletusarvoisten `file_drop` / `sock_drop` -toimintojen kautta eikä varaa tehtäviä tai edellytä silmukan olevan käynnissä.
- Oikeuskulmaisten ominaisuuksien viipalointi: `net`, `tcp`, `udp`, `uds` ja `fs` ovittavat erikseen, ja vastaavat primitiivit tuodaan mukaan tarpeen mukaan.

## Ominaisuuksien ovitus

| Ominaisuus   | Mukana kytkeytetään | Uudet toiminnallisuudet                                                                                          |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| Oletus: ei toiminnoilla | Ei       | `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`         |
| `net`      | Ei       | `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `hio_reactor` yhteinen valmiustaulu                    |
| `tcp`      | `net`               | `TcpDriver`-toteutus, `connectx`-yhteys, vektoripohjainen I/O, `kevent64_s::data`-ohjeiden mukainen hallittu pakettien vastaanotto                    |
| `udp`      | `net`               | `UdpDriver`-toteutus, 64 paketin erälähetys/-vastaanotto, ECN-lähetys/-vastaanotto, yhdistetyn socketin kohdettarkistus                                        |
| `uds`      | `net`               | `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS`:llä usean handleen atomisen siirron)                                    |
| `fs`       | Ei       | `MacFile`, `hio_fsblock`:n `FsOp`/`FsPool`, täysi asynkroninen tiedostotoiminto ja `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | Ei                  | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/putki) ja `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | Ei                  | `ShmDriver` ja `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | Ei                  | `ProcSpawnDriver` (`posix_spawnp`-valkolistaperintö, `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | Ei                  | `TtyDriver` ja `MacRawGuard`                                                                         |
| `signal`   | Ei                  | `SignalDriver` ja `MacSignal` (`EVFILT_SIGNAL`)                                                     |

Kun sekä `fs` että `tcp` on otettu käyttöön, `MacDriver` toteuttaa lisäksessä `SendFileDriver`:n, joka siirtää tiedostoväliteen sovitintaan Darwinin `sendfile`:n avulla.

## Tiedostorakenne

- `src/lib.rs`: moduulirakenne, ominaisuuksien ovitus ja crate-juuren julkiset vientit.
- `src/tune.rs`: alustariippomatonta puhtaa johtopäätöstä: laatutasoluokkien kartoitus, odotusaikojen pyöristys asteikon mukaan, `io_align`-välialueiden pyöristys ja havaitsemisen palautus, testattavissa ei-Darwin-isäntäjärsissä.
- `src/topo.rs`: `MacTopo`-topologian tulkinta ja laatutasojen sijoittaminen, peruslehden ja matalan tehon havaitseminen, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: yhteinen herätyssuurre ja `EVFILT_USER`:in perusteella toteutettu `MacWake`:n herätys.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` ja `kevent64`-ajonauha, yhteinen valmiustila `ReactorInner`; väliaikainen lista poistaa socketikohtaiset siirrot `change_head`-osoittimella ja hautakivimerkinnöillä, apujärjestelmän tyhjennysrekisteröinti käyttää `hio_posix::aux`-moduulia.
- `src/watch.rs`: hakemistojen, prosessien lopetus- ja raakkuvien seurantaa varten toteutettu `WatchDriver`; slotitaulu käyttää `hio_slab::GenSlab`-tyypin uudelleenkäyttöä, seurantamerkin yläbitiin varataan watch-merkki.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`-toteutukset sekä `NetDriver` / `NetStdDriver` -ohjaukset yhteiseen moottoriin.
- `src/tcp.rs`: `TcpDriver`-ohjaus, `connectx`-yhteys, `sendfile` ja `StreamVecHost`:n `writev`-hajautettu lähetys.
- `src/udp.rs`: `UdpDriver`-ohjaus ja `UdpBatchHost`:n `recvmsg_x`/`sendmsg_x`-eräkäsittely sekä paketikohtainen palautus.
- `src/uds.rs`: `UdsDriver`-ohjaus; Unix-domain-osoitteet, sitoutukset ja vanhentuneiden polkujen palautus yhteisen moottorin ja `hio_posix::uds`-moduulin kautta.
- `src/fs.rs`: läpikuuluton `MacFile`-käsittely, `FsBlockHost`-siteet, `FsDriver` ja `SendFileDriver`-ohjaus; `file_alloc` pyöristää välialueen `io_align`:iin ennen tiedostopoolille luovuttamista, tiedostopooli ja yleiset tiedostotoiminnot tulevat `hio_fsblock`:sta, POSIX-tiedostojärjestelmän apuvälineet tulevat `hio_posix`:stä.
- `src/fs_bulk.rs`: `FsBulkDirDriver`:n `getattrlistbulk`-eräskannaus ja välitietojen luku; eräpusku pyöristetään peruslehteen yläsuuntaan.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat`-asennustaulun otanta ja erien yhdistäminen (käytetään `hio_trait::diff_mount_li`:tä, jäljellä oleva ja kokonaiskapasiteetin muutokset eivät lasketa uudelleen asennukseksi); käsittelyslotit käyttävät `hio_slab::GenSlab`:tä, välin lohkon puuttuessa palautetaan `hio_buf::page_byte()`:hin.
- `examples/wake_cancel.rs`: erikkylmäisen herätyksen, avustavan tyhjennyksen, vaiheittaisen alutuksen ja tyhjennyksen talteenoton esittely.

## Käyttö ja rajapinnat

Seuraava täydellinen suoritettava esimerkki vastaa tiedostoa `examples/wake_cancel.rs`:

```rust
//! Poikkijäisen herättäminen, apujärjestelmän tyhjennys ja väliaikainen lähetys yhdellä macOS-ajonaudalla.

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

  /// Demolle sallittu aika lähettäjän toimimiseksi.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Väli lähettäjän kahden herättämisen välillä.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Lyhyt odotusraja demon lopettamiseen.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Tuottajan jokaisella herättämisellä lisättyjen kohteiden määrä.
  const ITEM_CNT: usize = 3;

  /// Apujärjestelmän lähteet, jotka ajonauha tyhjentää ennen ja jälkeen jokaisen odotuksen.
  struct DrainHook {
    /// Tuottajan lisätyt mutta ajonaudalla vielä vapauttamattomat kohteiden määrä.
    pending: Arc<AtomicUsize>,
    /// Kohteiden määrä, jotka tämä koukku vapauttaa ajonaudan elinkaaren aikana.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Suorita demo.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS ei voi kiinnittää säärin tunnistetta, sijoitettaessa pyydetään valitun ytimen laatutasoluokat,
    // ja lisätään Mach-välitunnisteen kohdistusvihje sen viereen.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Ajonauha pitää vain heikon viittauksen, lähde hallinsee omaa elinkaartaan itsenäisesti.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Tavallinen käyttöjärjestelmän sääri ei pidä ajonauta, joten se nostaa vain herättämislaskurin,
    // ja lisää apujärjestelmän tyhjennyksen työkohteen.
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
    // Herättäminen, joka saapuu ennen ajonaudan nollauttamista tyhjään,
    // muuttaa vain seuraavan kierroksen ei-synkroniseksi skannaukseksi ilman ydintapahtumia, joten lähettäjä herättää jatkuvasti, kunnes todellinen herättämistapahtuma kerätään.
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

    // Perusrakennus ei väliaikaisesti tallenna ydintapahtumia, joten huuhtelu ei lähetä mitään.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Rajattu odotus palaa aikakellon päätyttyä, vaikka tehtäviä ei olisi suoritettu.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Tyhjien toipuminen vapauttaa purkausviiveistä jääneet puskuja.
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

- `MacPlatform` toteuttaa `Platform`:n, `probe_topo` palauttaa `MacTopo`:n, `new_driver` luo nykyiselle säärille sidotun `Rc<MacDriver>`-tyypin ja poikkijäisesti siirrettävän `MacWake`:n, ja yrittää asettaa nykyisen säärin `QOS_CLASS_USER_INTERACTIVE`-luokkaan. `MacDriver::new` on vastineksessä käytettävissä; `new_with_tick` vastaanottaa odotusasteikon suoraan.
- `MacDriver` toteuttaa `IoDriver`:n ja tarjoaa `flush_submit`, `submit_wait`, `reclaim_idle` ja `local_wake`. `submit_wait(None)` odottaa valmiutta, herättämistä tai signaalia, `Some(d)` rajoittaa odotuksen keston; asennetun asteikon jälkeen nollaa suuremmat odotukset pyöristetään ylöspäin siihen, asettamaton asteikko tai nollaodotus säilyttää alkuperäisen keston, `i32::MAX`-sekuntia suurempi aikakatkaisu taltietaan.
- `MacDriver`:llä on lisäksi `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` ja `register_aux_drain`. `net`-ominaisuudella saatavilla `ready_live_cnt`, `ready_seg_cnt`; `fs`-ominaisuudella saatavilla `fs_pool_started` ja `fs_pool`.
- `AuxDrain::drain` palauttaa tällä kierroksella käsitellyt kohtien määrän. `submit_wait` tyhjennä rekisteröidyt lähteet kerran ennen nukkumista ja kerran paluun jälkeen, joten ydinvielle syötetyt kohdat eivät tarvitse odottaa ajastinta; muiden vielle syötetyt kohdat saapuvat herätyksen yhteydessä.
- `MacWake` toteuttaa `RemoteWake`:n, ja `wake`:a voi kutsua millä viellä tahansa. Käsittimen sulkemisen jälkeen kutsu on tyhjätoiminto; kun kohdekierros on käynnissä, asetetaan vain yhteinen lippu; `EVFILT_USER` aktivoituu vasta, kun kohde on tyhjällä.

### Topologian havaitseminen ja kellot

- `MacTopo` toteuttaa `Topology`:n, lukee `hw.nperflevels`- sekä `hw.perflevel{level}.logicalcpu`- ja `hw.perflevel{level}.physicalcpu`-arvot, merkitsee tason 0 suorituskykyydimeksi ja loput tehokkuusydimeksi; puuttuessa palataan `hw.logicalcpu`:hin, `hw.ncpu`:hin ja `hw.physicalcpu`:hin.
- `pin_current` asettaa ydintyyppien perusteella `QOS_CLASS_USER_INTERACTIVE`:n tai `QOS_CLASS_UTILITY`:n ja kirjoittaa välimuistisidonnaisustunnisteen `thread_affinity_policy`:n kautta; `pin_verify` lukee sidonnaisuus­strategian takaisin, ja jos ydin ei tue kyselyä, käytetään tämän vielen palvelulaadun vinkkiä.
- `probe_page_byte` lukee ensin `hw.pagesize`:n, epäonnistuessaan palaa `hio_buf::page_byte()`:hin, sitten 4 KiB:hin; `probe_low_power` lukee vain `HIO_LOW_POWER`:n, puuttuva tai `0` tarkoittaa `false`, ei vahingossa aktivoi pakkopyöritystä havaitsemisen epäonnistuessa.
- `profile_env` yhdistää peruslehden, matalan tehon ja esiasetuksen `ProfileEnv`:ksi; macOS:issa ei ole NUMA:ta eikä cgroup-ryhmiä, molemmat pysyvät sammutettuina.
- `background_worker_init` voidaan syöttää suoraan `hio_exec::BlockingCfg::with_worker_init`:iin; kun `MacDriver` luodaan, sama perusalku asettaa nykyisen säie-olion interaktiiviseksi luokaksi. Molemmat käyttävät `pthread_set_qos_class_np`-perusalkua nykyisen säie-olion asettamiseen, ja epäonnistumisen tapauksessa vain peritty luokka säilytetään.
- `MacClock` toteuttaa `Clock`:in, ja sekä `now_ns` että `mono_now_ns` lukevat `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Tämä kello on commpage:ssa, näytteenotto ei mene järjestelmäkutsuun, ja se pysyy monotonisena prosessin elinkaaren ajan.
- `platform`-moduuli on olemassa vain macOS-kootuksissa, ja `IS_NATIVE` on aina tosi.

### Laitteiston sopeuttavat tasot

- Lehden koko seuraa `hw.pagesize`:tä, `io_align` ottaa `max(4 KiB, page_byte)`; Apple Siliconin 16 KiB -lehdet rajoittavat siten sekä suoraa I/O-puskuja että esivarauksenvälialueita.
- Ajonauha oletuksena säilyttää kutsujan tarkan odotuksen; kun `new_with_tick`:iin syötetään nollasta poikkeava asteikko, rajattu aikakatkaisu pyöristetään ylöspäin siihen, nollaaikakatkaisu suorittaa silti yhden ei-synkronisen skannauksen.
- P/E-ytimet määrätään `hw.perflevel*`-arvojen perusteella, puuttuessa kaikki palautetaan suorituskykyydiksi; ajonauha käyttää interaktiivista luokkaa, estävät säärät voivat asettaa työkaluluokan, asetukset voivat epäonnistua turvallisesti ajon aikana, ydinsidonnaiset säärät säilyttävät ydinsidontansa.
- Matala teho ilmoitetaan käynnistäjän kautta `HIO_LOW_POWER`-muuttujalla (ei tyhjä ja ei `0` tarkoittaa päälle); asetettaessa ajonkerrus pakottaa `Interrupt`:in ja sammuttaa NAPI:n, macOS-takapää ei itse arvioi akuntilan tilaa.

### Yleiset sovittimet ja puskit

Vaatii `net`-ominaisuuden käytössä.

- `UnboundSock` kapseloi deskriptorin, joka ei ole vielä sidottu kierrokseen, toteuttaa `AsRawFd`:n ja `AsFd`:n; protokollaperheen ja tyypin voi tarkastaa `domain`:n ja `sock_type`:n kautta, ja sen voi siirtää vielen välillä arvopohjaisesti.
- `MacSock` on kierrokseen kiinnitetty sovitin; se tarjoaa `raw_fd`, `domain`, `sock_type` ja `AsRawFd`. Tyyppiä ei voi siirtää eri vielle, ja tuhoamisessa palautetaan valmiuspaikka.
- `MacBufPool` ja `MacManagedBuf` ovat tyyppialiasit `hio_buf::ManagedBufPool`:lle ja `ManagedBuf`:lle, jaetaan sama toteutus muiden takapäiden kanssa. Pooli tarjoaa `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ja `mapped_byte_cnt`; puskurointi tarjoaa `len`, `cap`, `is_empty`, `class`, `as_slice` ja toteuttaa `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` ja `SetLen`.
- `MacDriver` toteuttaa `NetDriver`:n ja tarjoaa `sock_open`-, `sock_adopt`-, `sock_from_std_tcp`-, `sock_from_std_udp`-, `buf_pool_new`- ja `sock_close`-toiminnot sekä oletusarvoisen `sock_drop`:n. Uudet deskriptorit asetetaan yhtenäisesti ei-blokkaaviksi sekä `FD_CLOEXEC`- ja `SO_NOSIGPIPE`-tiloihin, ja `SockCfg`:n mukaisesti otetaan käyttöön osoitteen uudelleenkäyttö, `TCP_NODELAY`, lähetys- ja vastaanottopuskurit sekä `IPV6_V6ONLY`.
- Osoitteen koodauksessa kirjoitetaan `sin_len`- tai `sin6_len`-arvo; dekoodauksessa tarkistetaan ensin, että pituus riittää kattamaan osoiteruudun ja vastaavan variantin, ja vasta sitten lukee kentät.

### TCP-siirto ja tiedostojen lähetys

- Kun `tcp`-ominaisuus on käytössä, `MacDriver` toteuttaa `TcpDriver`:n: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ja `tcp_shutdown`.
- `tcp_connect_with` yrittää ensin kutsua `connectx`:ää ja lähettää ensimmäisen paketin SYN:n mukana; jos ydin hylkää kutsun, palataan tavalliseen `connect`:iin ja lähetystoimintoon. Asynkronisen yhteyden rakentamisen jälkeen onnistuminen ja hylkääminen eristetään `SO_ERROR`:n perusteella.
- Vektorilähetys ja -vastaanotto käyttävät `readv`:ä ja `writev`:ä; enintään 16 `iovec`-elementtiä tallennetaan pinoon, yli siirretään keräksylle ja rajoitetaan `IOV_MAX`:illa. `tcp_send_zc` Darwiniin ei tarjoa nollakopiointireittiä, vaan se on sama kuin `tcp_send`.
- `tcp_recv_managed` lukee valmiustapahtuman mukana kulkevan tavun vinkin, tarkistaa tarvittaessa `FIONREAD`:in ja yhden `MSG_PEEK`:n avulla, ja lainaa sitten pienimmän mahdollisen poolilokin vinkin perusteella; jos vinkki osuu tyhjää, poolilokki palautetaan ja kierros nukkui uudelleen.
- Kun sekä `fs` että `tcp` on aktivoitu, `MacDriver::send_file_fd` ja `SendFileDriver::send_file_raw` käyttävät `sendfile`:tä tiedostovälialueiden siirtämiseen. Ydin kirjoittaa myös edistyneen tavumäärän `EAGAIN`:in tai signaalin keskeytyessä, ajonauha edistää siirtoa vastaavasti; nollapituiset pyynnöt palautetaan kutsun ennen, ei-putkistosocketit raportoi `InvalidInput`-virheen.

### UDP-erä­kä­sit­te­ly ja ECN

Vaatii `udp`-ominaisuuden käytössä.

- `MacDriver` toteuttaa `UdpDriver`:n, joka sisältää synkroniset asetukset (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynkroniset yksittäispaketti- ja erälähetys- sekä -vastaanotot (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) sekä ei-estotavat lyhyt­reitit (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Erän rajana on 64 datagrammia. `recvmsg_x` ja `sendmsg_x` ratkaistaan `dlsym(RTLD_DEFAULT, ...)`-kutsulla ensimmäisellä käytöllä ja välimuistetaan prosessin tasolla; jos symboli puuttuu tai palauttaa `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`, palataan paketikohtaiseen `recvmsg`- ja `sendmsg`:hen. Vianhakurakennuksessa `HIO_MAC_UDP_NO_MSG_X`-muuttujan asettaminen pakottaa palautuspolun, muuttuja luetaan kerran prosessissa.
- `udp_send_connected` ja `try_send_connected` jättävät kohteosoitteen pois sitoutetuilla socketeilla, välttäen XNU:n hylkäämisen eksplisiittisiä osoitteita kohtaan `EISCONN`:lla.
- `MsghdrX` julistetaan XNU:n `struct msghdr_x`:n mukaisesti, ja käännösajan väitteet kiinnittävät julkisen `msghdr`-rakenteen jokaisen kentän offsetin sekä koko rakenteen koon ja alignerin XNU-rakenteeseen.
- Vastaanottaja lukee paketittaisen liikenneluokan `IP_RECVTOS`- tai `IPV6_RECVTCLASS`-ominaisuudella ja ottaa alimmat kaksi bittiä ECN-merkiksi; `set_tos_ecn` kirjoittaa `IP_TOS`:iin ja `IPV6_TCLASS`:iin.
- Liitetyn sovitin­ta kohdistuvan erälähetyksen yhteydessä `getpeername`-kutsulla luetaan vastapuoli ja verrataan paketti kerrallaan; epä­sovitu­su­teessa raportoidaan `EISCONN`, jotta `sendmsg_x` ei hiljaisesti ohita kohde­osoitetta liitettyn polulla.
- `set_gro` hyväksyy pyynnön mutta ei suorita yhteen­liit­tämistä; `gso_max_seg` palauttaa 1; `udp_send_gso` luovuttaa jokaisen osan erillisen datagrammin­a erä­kutsulle.

### Unix-domain-sovittimet

Vaatii `uds`-ominaisuuden käytössä.

- `MacDriver` toteuttaa `UdsDriver`:n ja tarjoaa `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ja `uds_shutdown`.
- Polun on oltava tyhjää eroava tiedostojärjestelmän polku: abstrakti nimi, jonka ensimmäinen tavu on NUL, hylätään, sisäinen NUL tai polku, joka yhdessä loppu-NUL:in kanssa ei mahdu `sun_path`:in pituuteen, tuottavat virheen; koodauksessa kirjoitetaan `sun_len`, ja pituus kattaa osoiteruudun, polun ja loppu-NUL:n.
- `uds_bind`-toiminnossa `EADDRINUSE`-virheen kohdalla suoritetaan ensin datagrammi­vilkaisu polkua kohti: vain vanhentunut merkintä, joka on yhä sovitintiedosto ja palauttaa `ECONNREFUSED`:n, poistetaan ja yritetään uudelleen; aktiivinen kuuntelija, tavallinen tiedosto, hakemisto ja symbolinen linkki jätetään sellaisiksi.

### Seurattavien käsittelyjen viivästetty vapautus

- Hakemiston seuran ja asennuksen seuran käsittelyjen rakenteiden purkaminen, kun ajonaudun tilaa on lainassa, luovuttaa slotit ja kuvat säärikohtaiseen viivästettyyn jonoon, suljetaan seuraavassa `submit_wait`-kierroksessa; kuva pidetään auki `EV_DELETE`-toiminnon valmiiksiast, vältäten poiston uudelleenkäytöstä samalla kuvakoodilla uuteen seurantaa varten.
- Kun socketien vapautusjono on tyhjä, ohitetaan heikkojen viittausten aleneminen ja omistajan vertailu, tyhjät kierrokset eivät enää maksa tätä ylikustannusta.

### Tiedostotoiminnot ja levytyöpohja

Vaatii `fs`-ominaisuuden käytössä.

- `MacFile` tarjoaa `raw_fd`, `AsRawFd` ja `Debug`. Deskriptori tallennetaan `Rc<OwnedFd>`-muodossa; käynnissä olevat toiminnot pitävät omia kopioitaan, ja tulevaisuuden kappaleen peruuttamisen sekä käsittimen hylkäämisen jälkeen sulkeminen hoituu viimeisen haltijan toimesta.
- `hio_fsblock::FsPool` käynnistyy tarpeen mukaan `MacDriver::fs_pool`:n kautta. `submit` palauttaa `FsFuture`:n, `submit_batch` palauttaa syöttöjärjestyksessä järjestetyn `Vec<FsFuture<R>>`:n, tulokset ovat kaikki `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` ja `worker_qos` tarkkailua varten.
- `FsOp` tarjoaa `nop`:in, `callback`:in sekä epäturvalliset rakennus­menetelmät `read_at` ja `write_at`, jotka edellyttävät kutsujan varmistavan deskriptorin ja puskurin eloonjäämisen. Jos tulevaisuuden kappale hylätään liian aikaisin, renkaan paikan peruutuksilippu katkaisee suorituksen, ja hylätty taakka pysäytetään paikan viereen, missä ydinviela vapauttaa sen, kun valmiustapahtumat tyhjennetään.
- Ydin- ja työvielen välillä on kaksi 256 paikan yksituottaja-yksikuluttaja-renkautta, joiden kaksi indeksiä kukin vie yhden 128 tavun välimuistirivin; työviela suorittaa `SeqCst`-aitauksen ennen nukkumista ja ydinviela ennen ovikello­kutsua, jotta ARM64:llä ei tapahtu tallennuksen ja latauksen uudelleenjärjestelyä, joka menettäisi herätyksen. Työviela käsittelee operaation panikoinnin ja julistaa virhevalmiuden, jotta renkaan paikka ei menetetäisi pysyvästi.
- `MacDriver` toteuttaa `FsDriver`:n: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, oletus `file_drop`, sekä `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwinissa ei ole `O_DIRECT`:iä, `Cap::direct_io` on tosi, avattaessa `F_NOCACHE` asetetaan sulkeakseen kuvan yhdistetty välimuisti, vihjeen hylkäys aiheuttaa avauksen epäonnistumisen; `no_cache` sulkee välimuistin vain parhaan tietämän mukaan. Tavalliset luvut ja kirjoitukset annetaan työjärsille `pread`- ja `pwrite`-kutsujen kautta, yksittäinen pituus ei ylitä `i32::MAX`:iä; `O_APPEND`-lisäyksiä käyttävät käsittelyt käyttävät `write`:tä, koska XNU hylkää lisäyksen merkityksen `pwrite`:ssä.
- `file_sync`:ssä `SyncMode::Data` ja `SyncMode::Barrier` käyttävät `F_BARRIERFSYNC`:ää ja `SyncMode::Full` käyttää `F_FULLFSYNC`:ää; jos levyosio ei tue kyseistä komentoa, palataan `fsync`:iin. `fs_sync_dir` avaa hakemiston `O_DIRECTORY`-lipulla ja suorittaa `F_FULLFSYNC`:n.
- `file_alloc` pyöristää ensin `[off, off + len)`:n ulospäin `io_align`-arvolla, sitten käyttää `F_PREALLOCATE`:tä ja `F_PEOFPOSMODE`:a varataksensa kohteen loppuun, vaatiin yhtenäisyyden ensin, epäonnistuessaan poistaen yhtenäisyyden ja yrittäen uudelleen; pyöristyksen ylittäessä `i64::MAX`:n alkuperäinen välialue säilytetään rajan tarkistusta varten, alun perin rajan ulkopuolelle joutuvat pyynnöt palauttavat virheellisyyden, ei kiertymistä.
- `F_NOCACHE`:lla avatut kuvat eivät kulje yhdistettyä välimuistia, luku- ja kirjoituspuskuja sekä tiedostovälialueita tulisi sijoittaa `io_align`-rajoille; pusku puolelle taataan `hio_buf::AlignedBuf`:lla, `file_advise` käyttää `F_RDAHEAD`:tä jatkuvaa esilukua varten, `Advise::DontNeed` palautuu suoraan.

### Ei-macOS-ristikohtaus

Muuilla kuin macOS-tavoitteilla takapää-, verkkomoduuli ja tiedostomoduuli eivät käännellä, `platform`-moduuli puuttuu, crate sisältää vain tyhjän juurimoduulin. Ylätyöpöytä voi siten tehdä alustojen välisen käännöksen ja tarkistukset Linux-, Windows- ym. ympäristöissä.
