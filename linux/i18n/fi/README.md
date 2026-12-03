# hio_linux

hio:n Linux-tausta ajonaikaiselle, joka tarjoaa sekä `io_uring`-perusteen suorituskeskeisen tapahtusilmukan että `epoll`-perusteen valmiuspohjaisen tapahtusilmukan. Yhden ydinmoodin suorituslenkille tarjotaan topologian tunnistus, lankojen välinen herättäminen, kiinnitetty tiedostolokero, TCP, ydin-TLS, UDP:n erätoiminto ja segmenttien aggregointi, Unix-domain-pistorasiat sekä tiedostojen asynkroniset primitiivit.

Julkaisu valitsee taustan automaattisesti ajoympäristön mukaan: uusi ydin käyttää `io_uring`iä, vanha ydin tai rajoitettu konttori palauttaa `epoll`:iin. Molemmat silmukat jakavat samat julkiset tyypit; `LinuxDriver` ja kaikki kahvat ovat käännösajankoodissa taustojen luetelmia, joten protokollataso ei tarvitse tietää, mikä toteutus on käytössä.

Suorituskeskeinen ydinpyyntö pitää puuressa puskurit ja kuvauksen tilan palautuessa asti, ja tavallinen järjestelmälanga ei kuulu mihinkään rengas. `hio_linux` kiinnittää rengasinstanssin, käynnissä olevat lokerot ja puskuripoolin yhteen työydinelle ja jakaa lankojen välillä ainoastaan herätyskahvasen `LinuxWake`; herättäminen käyttää etusijassa jaettua atomista herätysmerkkiä, ja saman prosessin työydin voi välittää suoritustapahtumia suoraan viestirenkaan kautta.

## Keskeiset ominaisuudet

- Kaksoistaustan automaattinen sopeutuminen: `LinuxBackend` erottaa automaattisen, pakotetun `io_uring`:n ja pakotetun `epoll`:n; automaattinen tila tallentaa tunnistustuloksen prosessin tasoisella kolmen tilan välimuistiin (tuntematon, käytettävissä, käytettämätön). Tuntemattoman tilan tapauksessa ensin katsotaan `io_uring_disabled`, sitten luodaan rengas todella: onnistuminen merkitään käytettäväksi, kyvyn hylkäys merkitään käytettämättömäksi; käytettävissä-tilassa rengas luodaan suoraan, ja jos se kielletään ajonaikana, se merkitään käytettämättömäksi; käytettämättömässä tilassa siirrytään suoraan `epoll`:iin. Ohimenevä resurssipuute palauttaa vain, muuttamatta välimuistia.
- Hylkäys virheessä: jos `io_uring_setup` palauttaa `ENOSYS`, `EPERM`, `EACCES` tai `EINVAL`, se merkitään pysyvästi käytettämättömäksi ja siirrytään `epoll`:iin; `io_uring_disabled=2` -järjestelmässä ei suoriteta tunnistusta. Ohimenevän resurssipuetten lisäkkeet välitetään yläpäähän sellaisenaan eikä niitä tallenneta välimuistiin.
- Kahvojen taustojen välinen välitön virhe: jos `epoll`-silmukan pistorasia tai tiedosto annetaan `io_uring`-ajajalle, palautetaan `InvalidInput`, eikä kosketa kyseisen silmukan kuulumattomia kuvaajia.
- Ydintalirajapinta ilman käyttörakenteita: lähetysjono-erät, valmiistapahtuman erät ja jaettu rengaskirjasto kartoitetaan ydin-ABI:lle tavulta toiselle, validoidaan käännösaikaisilla koko- ja siirtymäassertioilla, ilman kolmannen osapuolen käyttörakenteita.
- Vaiheittain etenevä toiminnallisuusneuvottelu: rengasaloitus palauttaa `EINVAL`-merkin ydintason tukitason mukaan, toimintokoodien havaitseminen ja renkakuvausten rekisteröinti aktivoitavat parhaansa mukaan ja palautuvat yleistään polusta puuttuessa.
- Sekaherätys väreiden välillä: `LinuxWake` sisältää valmiuserän, `eventfd`-tunnuksen ja kohderengas kuvauksen; jos kohdeväre on valvova, järjestelmäpyyntöä ei käynnistetä, ja työväreiden välisessä yhteydessä viestirenkaan `IORING_OP_MSG_RING` käsittämätön toimitus on ensisijainen, tavallisille liikännöille palautetaan `eventfd`.
- Asynkronin perumisen ja orvottuneen palauttaminen: `OpFuture` siirtää puskuomistajuuden lohkokontekstiin, kun kulkeva tila hylätään, ja jonottaa asynkronin perumisen; ydintason viivästynyt palautus vapauttaa puskureiden, puskurengas lainalohkojen tai uusien vastaanotettujen kuvausten.
- Yksittäinen lähettys ja odotus: herätyspollinointi ja väliaikainen lähetys siirtyvät ydinteen samalla `submit_and_wait(1, ...)`-kutsulla, jolloin odotuskierros ei enää maksa erillistä järjestelmäkutsua lähtöön.
- Väliaikapuskien uudelleenkäyttö: lyhytpolun avaukset ja pienet hajautuskoot jakavat kuljettimen sisäinen `ScratchPool`; polkupuskut ja `iovec`-taulukot uudelleenkäytetään kierros kerrallaan, ja irtiotto valvotaan säilytysrajan mukaan.
- Yksittäinen slot-haku: valmiutustapahtumat käyttävät yhtä `get_checked_mut`-kutsua sukupolven validointiin ja slotin varaukseen samassa yhteydessä; vapautetut tai vanhentuneet valmiutukset hylätään suoraan ilman toista taulukkohakua.
- Synkroninen purkaminen: `LinuxFile` ja `LinuxSock` jakavat yhden `Rc<OwnedFd>`-kappaleen; meneillään olevat operaatiot pitävät kukin kloonin; `Drop` vapautaa kutsuväylällä peruutusturvallisesti oletus-`file_drop` / `sock_drop`-polun kautta ilman tehtäväjonottamista.
- Ehtomainen irtiotto: `has_dirty_reclaim` asetetaan toteen vain, kun slab-sivussa on palautettavia sivuja, palautushook on rekisteröity tai väliaikainen puskuri ylittää säilytysrajan; tyhjälle kierrosleikkaus voi siten lohkoa äärettömästi ilman tyhjäpyörimistä.
- Ristiintyvät ominaisuusviipaleet: `uring`, `poll` sekä `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` voidaan kääntää itsenäisesti; ei-Linux-tavoitteilla koodi kääntyy tyhjäksi kirjastoksi, jotta yläpäädyn työtila voi suorittaa alustojen väliset tarkistukset.
- Laitteen ja ympäristön tunnistus: `tune`-moduuli lukee `topology/core_type`:n ja `cpu_capacity`:n erottaakseen Perf/Eff-ytimet (tiedoston puuttuessa tai arvon ollessa tuntematon kaikki tulkistaan Perfiksi), seuraa nykyisen prosessin cgroup v2 `cpu.max`-kotipolun (tai v1 `cpu,cpuacct`-liittymän alla olevan `cpu.cfs_quota_us`:n) esi-isäketjua CPU-kantoihin ja määrittää matalan tehon tilan ACPI-alustan tasosta tai akkutilasta; `profile_env` kokoaa tulokset `ProfileEnv`-olennoksi. `probe_eff_cpu_li` antaa energiatehokkaiden ytimien luettelon samassa tunnistuksessa, `confine_eff_cpu` rajoittaa blokkautuneen työntekijän kyseiseen joukkoon, `bind_local_numa` asettaa `MPOL_PREFERRED`:n ensisijalle sallitulle ydintä vastaavalle NUMA-solmulle, ja kutsuilla joilla on topologia käytössä, `bind_local_numa_node` määrää solmun suoraan; jos ydin ei tue, oikeudet puuttuvat tai solmu on rajan ulkopuolella, palautetaan `false` eikä tapahtu virhettä.
- Jaetut Linux-primitiivit: topologia, kello, signaalimoottori, eräkohtainen hakemistonskan, prosessin lohdotus, jaettu muisti, tiedoston valvonta ja ydin-TLS on toteutettu keskittämällä [hio_linux_sys](https://docs.rs/hio_linux_sys) -kirjastoon; tämä crate toimii vain sopimusten sitomisena ja uudelleenviitteenä.

## Toiminnallisuuden ohjaus

| Ominaisuus | Mukaan kytkeytetty | Uusi kyky |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Oletusominaisuudet | `uring`, `poll` | Kaksi taustaa valittavissa |
| `uring` | Ei | `io_uring`-suorituskeskeinen silmukka, raaka rengaskomentokoodi `op_code` |
| `poll` | `hio_epoll` | `epoll`-valmiuspohjainen silmukka |
| `net` | Ei | Molempien taustojen yhteiset `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`; `io_uring` kiinnitetyn tiedostolokeron taulukko |
| `tcp` | `net` | `TcpDriver`; `io_uring` puskurirenkaan hoitaminen vastaanotto (sisältää `ENOBUFS`-täydennys) ja `SEND_ZC`, `epoll` valmiuspohjainen lähetys-vastaanotto |
| `ktls` | Ei | `SOL_TLS` / `TCP_ULP` avaimen asennus; kun `tcp` on samalla käytössä, `LinuxSock` toteuttaa `AsKtlsFd`:n |
| `udp` | `net` | `UdpDriver`, 64 pako erälähetys-vastaanotto ja ei-estävän burstin lyhyt polku; `io_uring` lisäksi GSO/GRO segmenttien aggregointi |
| `uds` | `net` | `UdsDriver`-toteutus, `AF_UNIX`-polku ja abstraktien pistorasioiden asynkroninen yhteyden muodostus ja lähetys-vastaanotto |
| `fs` | Ei | `LinuxFile`, `FsDriver` kiinnitetyn pisteen luku-kirjoitus, `O_DIRECT`, `fsync`/`fdatasync`, ennakkuvapaan ja hakemiston hallinta |
| `signal` | Ei | `SignalDriver`, `LinuxSignal`; molemmissa taustoissa jaettu `sigaction`-käsittelijä ja herättämisen kuvausten lokero |
| `shm` | Ei | `ShmDriver` ja `LinuxShm` |
| `proc` | Ei | `ProcSpawnDriver`, `proc_spawn` ja `proc_kill` |
| `tty` | Ei | `TtyDriver` ja `LinuxRawGuard` |
| `watch` | Ei | `WatchDriver`, hakemiston valvonta, prosessin lopputilan odotus ja raakan kuvauksen odotus |

Vähintään `uring` tai `poll` toinen tarvitaan, muuten Linux-tavoite käännös epäonnistuu. Kun sekä `fs` että `tcp` on käytössä, `LinuxDriver` toteuttaa lisäksi `SendFileDriver`:n: `io_uring` käyttää putkipoolin `splice`iä, `epoll` käyttää `sendfile`iä.

## Tiedostorakenne

Tämä crate sisältää ainoastaan taustan valinnan ja siirrettävän kahvatason; molempien tapahtusilmukoiden toteutukset sijaitsevat omien taustojen crateissa.

- `src/lib.rs`: moduulirakenne, toiminnallisuuden ohjaus ja krasin juuren julkiset vientiä.
- `src/tune.rs`: P/E-ytimen tyyppi ja energiatehokkaiden ytimien luettelo, cgroup CPU-kanto, matalan tehon tila ja NUMA-paikkaisen sitoutuksen tunnistus.
- `src/select/mod.rs`: `LinuxBackend`-valinta, yksisuuntainen tunnistus, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` ja kahvojen luetelmien sopimusten uudelleenviite.
- `src/select/net.rs`: Molempien taustojen yhteiset `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` sekä `LinuxSock`:n `AsKtlsFd`-avaimen asennus.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Kunkin ajajan sopimus ohjataan nykyisen taustan mukaan joko `io_uring`- tai `epoll`:iin.
- Topologia, kello, signaalimoottori, eräkohtainen hakemistonskan, prosessin lohdotus, jaettu muisti, tiedoston valvonta ja ydin-TLS on toteutettu hio_linux_sys -kirjastossa; crate:n juuressa on ainoastaan uudelleenviitteenä `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` ja kTLS-rajapinnat.
- `io_uring`-suorituskeskeinen toteutus (ydin ABI, rengas, peruutus, herättäminen, pistorasiat, puskurirengas ja tiedostoprimitiivit) on [hio_uring](https://docs.rs/hio_uring) -kirjastossa.
- `epoll`-valmiuspohjainen toteutus on [hio_epoll](https://docs.rs/hio_epoll) -kirjastossa.
- `examples/wake_cancel.rs`: liikännän yli tapahtuva herätys, asynkronin tyhjätoperaatiot ja aikakatkaisun puskuomistajuuden palautuksen esimerkki.

## Käyttö ja rajapinta

Seuraava täysi toimiva esimerkki vastaa `examples/wake_cancel.rs`:

```rust
//! Yhden Linux-tapahtusilmukan yhdistetty herättäminen, asynkroninen tyhjätoiminto ja aikakatkaisun puskurin palautus.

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

  /// Suoritusdemonstratio.
  pub fn run() -> io::Result<()> {
    // Raaka tyhjätoiminto ja aikakatkaiselokero ovat ainoastaan suorituskeskeisessä taustassa.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Tavallinen järjestelmälanga ei omista rengasta, joten se voi ainoastaan nostaa tapahtumalaskurin arvoa.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asynkroninen tyhjätoiminto suoritetaan saman silmukan kautta.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Aikakatkaisu pitää puskurin elossa ja palauttaa sen muuttumattomana ajon päätyttyä.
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

### Taustan valinta

- `LinuxBackend::Auto` tunnistaa oletuksena automaattisesti: ympäristömuuttuja `HIO_LINUX_BACKEND` ensin, sitten `/proc/sys/kernel/io_uring_disabled`:n lukeminen, ja lopuksi todellisen `io_uring_setup`:n suoritus; onnistuneesti luotu rengas otetaan suoraan käyttöön ilman erillistä tunnistusrenkaan luomista.
- `HIO_LINUX_BACKEND` hyväksyy arvot `auto`, `uring`, `io_uring`, `epoll` ja `poll`; muut arvot palauttavat `InvalidInput`:n.
- `LinuxDriver::with_backend` voi pakottaa taustan eksplisiittisesti; koodissa ei ole käännetty taustaa pyydetäessä palautetaan `Unsupported`.
- `LinuxDriver::backend` palauttaa käytössä olevan `IoUring`- tai `Epoll`-arvon.
- `LinuxPlatform::new_driver` on ekvivalentti `LinuxDriver::new`:lle ja käyttää automaattista tilaa.

### Perusdriveri ja väreiden välillä tapahtuva herätys

- `LinuxPlatform` toteuttaa `Platform`:in; `new_driver`-metodilla luodaan nykyisen liikännän yhteen kytkeytyneen `Rc<LinuxDriver>` sekä liikännän välillä siirrettävä `LinuxWake`.
- `LinuxDriver` toteuttaa `IoDriver`-rajapinnan (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) ja tarjoaa `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` sekä tilan havainnoinnin menetelmät (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). `epoll`-taustassa ei ole raaka renkaan lokeroita; nämä havainnoinnin menetelmät palauttavat nollia tai `false`:n, ja lähetyksen menetelmät palauttavat `Unsupported`:in.
- `LinuxWake` toteuttaa `RemoteWake`:n; `wake` on käytettävissä tavallisille lankojen, ja `wake_from_core` käyttää etusijassa viestirenkaan suoraa lähetystä, kun kutsuva langa omistaa ajajan ja molemmat päät ovat `io_uring`-taustalla, muuten palautetaan `eventfd`:iin.
- `op_code` paljastaa sisäisen tutkailun käyttämät `io_uring`-toimintokoodivakiot.

### Topologian tunnistus ja kello

- `LinuxTopo` toteuttaa `Topology`:n; lukee järjestelmä-CPU:t, NUMA-solmut, hyperthreading-ryhmät ja cpuset/cgroup-rajoitukset sekä tarjoaa väreiden sitomisen.
- `LinuxClock` toteuttaa `Clock`:in; `mono_now_ns` palauttaa monotonisen nanosekunnin aikaleiman.
- `platform::IS_NATIVE` osoittaa, onko nykyinen käännös suunnattu Linux-alustalle.

### Yleiset pistorasiat ja kiinteät tiedostotaulut

Vaatii `net`-toiminnallisuuden.

- `UnboundSock` kapseloi pohjapistorasioiden kuvaajan, joka ei ole sitoutunut tiettyyn tapahtusilmukka (toteuttaa `AsRawFd`:n ja `AsFd`:n, `domain` / `sock_type` näyttää protokollaperheen ja tyypin), ja sen siirto määräydelle ydille tapahtuu `sock_adopt`in kautta.
- `LinuxSock` koostuu `io_uring`- tai `epoll`-muunnelmasta ja tarjoaa `raw_fd`, `domain`, `sock_type` ja `detach_fd`; `io_uring`-muunnelmassa on kiinnitetyn tiedostolokeron indeksi `fixed_idx`, joka poistuu automaattisesti omistuksen purkautuessa ja sulkee kuvaajan.
- `LinuxBufPool` ja `LinuxManagedBuf` tarjoavat sivupeltojen hallinnoinnin vastaanotuspuskureita, havainnoinnilla `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; `io_uring`-muunnelmassa lisäksi `pbuf_active`, `enobuf_cnt` ja suora `alloc`, `epoll`-muunnelma vuokraa ytimen bytes-vihjeen mukaisesti tarpeen mukaan.
- `LinuxDriver`:n molemmat taustat toteuttavat `NetDriver`:n (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, oletus `sock_drop`); kiinnitetyn tiedostotaulukon havainnointi (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) palauttaa nollan `epoll`:issa.

### TCP-siirto ja ydintason kryptaus

- Kun `tcp`-toiminnallisuus on auki, `LinuxDriver` toteuttaa `TcpDriver`:n, kattaa `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (tukee TFO-yhteyden luontoa), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ja `tcp_shutdown`.
- Kun sekä `tcp` että `ktls` ovat auki, viedään `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*`-vakiot ja `TlsCryptoInfo`-sarjarakenteet; `LinuxSock` tarjoaa käyttökelpoisen `AsKtlsFd`-toteutuksen ydintasolle lähetys- ja vastaanottoavaimien asennukseen.

### UDP-erittely ja segmentointiyhdistäminen

Vaatii `udp`-toiminnallisuuden.

- `LinuxDriver` toteuttaa `UdpDriver`:n, sisältäen synkronin asetukset (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynkronin yksittäisen ja erittelyn lähetys- ja vastaanoton (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) sekä ei-lokavan suoran polun (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Yksittäisen erittelyn ylära on 64 datagrammia; GSO-yksittäisen paketin maksimikuorma supistetaan protokollaperheen mukaan IPv4:lle 65 507 tavua / natiivial IPv6:lle 65 487 tavua (`gso_max_seg`-tutkailun epäonnistuessa tai alentuessa palautetaan 1); jos ydintaso ei tue `UDP_SEGMENT`-toiminnallisuutta tai ylimitoista, paketit jaetaan automaattisesti tai siirretään `sendmmsg`-polkua pitkin.

### Unix-domain-pistorasiat

Vaatii `uds`-toiminnallisuuden.

- `LinuxDriver` toteuttaa `UdsDriver`:n, tarjoaa `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ja `uds_shutdown`; tukee polkua ja abstraktin tilaverron pistorasioita.

### Tiedosto-operaatiot ja nollakopion lähetys

- Kun `fs`-ominaisuus on käytössä, `LinuxFile` viitataan (jossa `raw_fd` ja `AsRawFd`), `LinuxDriver` toteuttaa `FsDriver`:n, `Cap::direct_io` on tosi, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring`:ssä `SyncMode::Data` ja `SyncMode::Barrier` käyttää `IORING_FSYNC_DATASYNC`iä, `epoll`:ssä vastaava `fdatasync`, `SyncMode::Full` käyttää `fsync`:iä), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, oletus `file_drop`, sekä `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Kun sekä `fs` että `tcp` on käytössä, `LinuxDriver` toteuttaa `SendFileDriver::send_file_raw`:n: `io_uring` välimuistii ydin sisäpariputket ja siirtää tiedoston alueen virtauspistorasiaan asynkronisesti `splice`illä, `epoll` käyttää `sendfile(2)`iä samanlaisen nollakopioisen lähetyksen suorittamiseen.
- `io_uring` tukee kiinnitettyjä puskureita: `register_buf_li` rekisteröi `IoSliceRaw`-luettelon `IORING_REGISTER_BUFFERS`iin, `file_read_fixed_at` ja `file_write_fixed_at` käyttää lokeroindexin perusteella `READ_FIXED` / `WRITE_FIXED`iä säästäen sivujen lukitus kulutuksen jokaiselta siirrolta; `unregister_buf_li` poistaa rekisteröinnin, ja ajajan purkautuessa ne poistetaan automaattisesti ennen renkaan sulkemista.
- `register_buf_li` on `unsafe`-menetelmä: rekisteröinnin aikana puskurin osoite ja pituus täytyy pysyä voimassa, niitä ei saa vapauttaa tai uudelleenallooida. `epoll`-taustassa ei ole kiinnitettyä puskuripöytää, rekisteröinti palauttaa `Unsupported`:in ja poisto on tyhjätoiminto.

### Ei-Linux-ristikäännökset

Ei-Linux-tavoitteilla ei viitata ajajiin, verkkotyyppien ja tiedostotyyppien, crate:n pääosa on tyhjä, jotta yläpäädyn työtila voi suorittaa alustojen väliset käännös ja tarkistukset macOS:llä, Windows:llä yms. ympäristöissä.
