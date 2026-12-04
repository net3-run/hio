# hio_epoll

hio-runtimejärjestelmän Linux-valmiustilataksan toteutus. Yhden `epoll`-kuvausmerkin avulla se toteuttaa yksiydintä tapahtelakiertoa ja tarjoaa kielien välistä herätystä, topologian ja kellon, sokettivalmiushallintaa, TCP:ttä, UDP:tä, Unix-domain-soketteja, tiedostotoimintoja, signaalikuuntelua ja `sendfile`-lähetyksen.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) voidaan käyttää suoraan tässä crate-prototyypissä tai automaattitilassa palautuu tähän crate-prototyyppiin, kun ydin ei tue `io_uring`ia (esim. alle 5.1) tai astekojuohteet ovat rajoitettu. Molemmat jakavat samat julkiset tyypit ja [hio_trait](https://docs.rs/hio_trait) -ajastajansopimuksen; ylempitason protokollat eivät tarvitse tietää, mikä takana on käytössä.

`epoll` ei voi ajaa tavallisia tiedostoja; levyn tiedostoihin liittyvät kutsut luovutetaan tarpeessa käynnistyväksi jaetulle levyketjulle, ja valmiistapahtumat palaavat tapahtelakiertoon herätyksen myötä.

## Ydinominaisuudet

- Yksittäisen kuvausmerkin tapahtelakierto: `epoll_create1` luo kierroksen, `epoll_pwait2` poimii valmiudet nanosekunnin aikakatkaisulla (vanhemmat ytimet palautuvat kokonaiseksi millisekunniksi pyöristettyyn `epoll_wait`iin), enintään 128 tapahtumaa kierrosta kohti, varattomien palautuksen jälkeen varataan 32 paikkaa.
- Laakehdytys: soketin adoptiolla rekisteröidään kerran `EPOLLIN | EPOLLET | EPOLLRDHUP`-lukuhalu; lukupinnan laakehdytys raportoi vain todelliset tilanmuutokset; `HIO_EPOLL_ET=0` voi palauttaa tasorehdytykseen kierroksen luonnissa. `EPOLLOUT` pysyy tasorehdytettynä ja varustetaan vain kirjoittajan pysähdessä, välttääksesi lähes aina totta olevan kirjoitettavuustilan, joka estäisi kierroksen nukkumisen. Jokaiselle soketille kirjataan ytimessä rekisteröity halu-tila; `EPOLL_CTL_MOD` lähetetään vain kun tila muuttuu; muokkausvirhe tyhjentää cacheatyt valmiusbitit ja luovuttaa virheen seuraavaan odotukseen, ei koskaan tulkita valmiudeksi.
- Lukupinnan valmiuscache-ovitus: kun yksittäinen luku on lyhyempi kuin puskurin kapasiteetti, se osoittaa sokin tyhjennetyksi, ja `RD_READY` / `RD_ASSUMED` tyhjennetään heti; seuraava vastaanotto pysähtyy `epoll_pwait2`:hin; kun koko ikkuna luetaan, cachebitit säilytetään, laakeripohjainen ydin ei raportoi samaa luettavissa-tilaa uudelleen, ja cachebitit mahdollistavat seuraavan vastaanoton siirtymisen suoraan ytimeen pysyvän pysähdytykseen. Nollatulos (kumppanin puolisulkeminen) säilyttää myös cachebitit, ja myöhemmät luet palauttavat suoraan 0:n. Moduulin dokumentaatiossa mainitaan tämä "tyhjennä `EAGAIN`:iin tai säilytä täysi ikkuna" invarianti.
- Valmiuscache ja polvinäyttö: käsitteet kietovat jaetun moottorin [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock`:n, pitävät suoraan `Rc<SockReady>`:n, kuumapolku lukee cachebistejä ilman ajastajaviittausta eikä taulukohakuja; `SockReadyTable` näyttää `ReadyKey`-polven jokaiselle paikkaan, viivyttelyytymet eivät osu vapautettuihin tai uudelleenkäytettymiin paikkoihin.
- Puolisulkeminen ja vanhentuneiden virheiden eristys: `EPOLLRDHUP` kirjataan `RD_EOF`:ksi, mikä kertoo vain kumppanin kirjoituspinnan sulkemisesta, ei herätä kirjoitusodottajia; `WouldBlock` tyhjentää cachebitit ja vanhentuneet `RD_ERR`:t, edelleen olemassa olevat virheet raportoidaan seuraavalla `EPOLLERR`:llä.
- Signaalittomuus: `send`-polku käyttää johdonmukaisesti `MSG_NOSIGNAL`:ia, kumppanin reset palautuu virheenä, ei synny `SIGPIPE`:tä.
- Sokettien kiirekierto: kun `DriverCfg.net_busy_poll_us` on nollasta poikkeava, adoptoidut soketit (myös `sock_from_std_tcp` / `sock_from_std_udp`) asettavat `SO_BUSY_POLL`:in kerralla, ja `SO_INCOMING_CPU`:n kutsuvaiheen kierron mukaan, jotta verkkopino pitää sokin vastaanottopehmosisäyksen samalla ytimellä. Jos ydin ei tue tai hylkää jokaista valintaa, vain oletuspehmosisäyspolku säilytetään, adoptio onnistuu silti.
- Kielenvälinen herätys: `EpollWake` koostuu `eventfd`:stä ja jaetusta `AwakeFlag`:sta. Kohdekierto pyöriessä asetetaan vain lippu; laskuri kirjoitetaan vasta kun kohde on nukkumaan; kierroksen sulkemisen jälkeen herätys on tyhjätoiminto.
- Siisti kierros ilman lainauksia: signaaliaktivoinnin tila cacheataan `EpollDriver`:ssä; ilman kuuntelijoita koko kierroksen signaalitilan lainaus ohitetaan; neljä kierven lokaalivapautusjonoa tarkistetaan ensin tyhjyyden, tyhjässä kierroksessa ei tehdä heikkoa viittaustasoa eikä jonon lainausta.
- Polvinäyttöpaikkien uudelleenkäyttö: hakemistojen / prosessien / raakakuvausten kuuntelut ja liitännäiskuituuden kuuntelun paikat ylläpidetään [hio_slab](https://docs.rs/hio_slab) `GenSlab`:issa, O(1)-sijoitus indeksi- ja polvinäyttöjen perusteella, viivyttelyytymet eivät osu vapautettuihin tai uudelleenkäytettymiin paikkoihin.
- Jaetun pohjan uudelleenkäyttö: [hio_posix](https://docs.rs/hio_posix) tarjoaa tiedostoketjun ja sokettien avustajat, [hio_linux_sys](https://docs.rs/hio_linux_sys) tarjoaa topologian, kellon, signaalimoottorin, koodihakemistotarkistuksen, prosessiluomisen, jaetun muistin, tiedostoseurannan ja raakakuvausten kiertelyn, molemmat Linux-takanat jakavat samaa toteutusta.
- Ytimen nollakopiointi: kun sekä `fs` että `tcp` on aktivoitu, toteutetaan `SendFileDriver` joka käyttää `libc::sendfile`:tä siirtämään tiedostoalueita virtaussokeille, enintään 1 MiB kutsua kohti, kirjoituspuskurin täyttyessä pysähtyy kirjoitettavuusvalmiuteen ja jatkaa.
- Synkroninen tuhoaminen: `EpollSock`:n `Drop` purkee kiinnikkeet, palauttaa paikan, sulkee kuvausmerkin ja herättyy pysähtyneet tehtävä kutsuvaiheessa; `EpollFile` jakaa kuvausmerkin `Rc<OwnedFd>`:llä, käynnissä olevat operaatiot pitävät kloonin, viimeinen haltija sulkee. Ylempi taso hylkää käsitteet suoraan oletusarvoisilla `sock_drop` / `file_drop`-toimilla, vapautus ei alusta tehtäviä.
- Ortogonaaliset ominaisuusleikkaukset: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` – kukin on portittu, ja vastaavat primitiivit tuodaan tarvittaessa; ei-Linux-kohdetta varten käännös onnistuu silti.

## Ominaisuusovitus

| Ominaisuus | Mukaan aktivoi | Uudet kyvykkyys                                                                                              |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Oletus tyhjä ominaisuus | Ei       | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                   |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, sokettien valmiustila sekä `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | `TcpDriver`-toteutus, vektorilähetys ja -vastaanotto sekä adaptiivisen kokoluokan mukaisesti vuokraavat hallitut vastaanottopuskurit                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | `UdpDriver`-toteutus, 64 paketin erätoimitus, ECN-lähetys ja -vastaanotto sekä segmentoitu lähetys                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | `UdsDriver`-toteutus, polku- ja abstraktin nimitilan soketit                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, yhteinen [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) -moottori                              |
| `ktls`     | `hio_linux_sys/ktls` | Kun `tcp` on samanaikaisesti käytössä, `EpollSock` toteuttaa `AsKtlsFd`:n: `ktls_supported` raportoi kartoituksen tuloksen, ja `install_ktls` asentaa lähetys- ja vastaanottotunnukset `install_ktls_stream`:n kautta |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, signaalin kahva on hio_linux_sysin `LinuxSignal`                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` ja `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` ja `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` ja `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, hakemiston valvonta, prosessien päättymisen odotus, raaka-kuvailejien odotus sekä liitäntätaulujen valvonta `EpollMountWatch`            |

Kun sekä `fs` että `tcp` on aktivoitu, `EpollDriver` toteuttaa lisäksi `SendFileDriver`:in.

## Tiedostoasettelu

- `src/lib.rs`: moduulien organisaatio, ominaisuusovitus ja crate-juurien julkiset eksportit.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll`-tapahtelakierto, yhteinen valmiustila `ReactorInner`, apurityhjennys ja `hio_slab::DeferQueue`:n viivästetty joukko (kirjoituskiinnostuksen muutokset, sokettien/kuuntelijoiden vapauttaminen).
- `src/wake.rs`: `eventfd`- ja `AwakeFlag`-perusteinen `EpollWake`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost`-toteutus, `NetDriver` / `NetStdDriver` jaetun moottorin puolelle, sekä lukupinnan valmiuscache-ovitus (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver`-siirto ja `StreamVecHost`:n `MSG_NOSIGNAL`-hajautuslähetykset.
- `src/udp.rs`: `UdpDriver`-siirto ja `UdpBatchHost`:n paketti-paketti palautus.
- `src/uds.rs`: `UdsDriver`-siirto; polku ja abstraktinimiavaruus koodataan jaetussa moottorissa.
- `src/fs.rs`: opakiin `EpollFile`-käsite, `FsBlockHost`-linkki ja `FsDriver`-siirto; yleiset operaatiot tarjotaan `hio_fsblock::op`:issa.
- `src/fs_ext.rs`: `FsExtDriver`, hajautettu/kerätty luku/kirjoitus, välilukot, linkit ja aikaleimat.
- `src/fs_bulk.rs`: hio_linux_sys:n erähakemistotarkistus ja levytietokysely luovutetaan levyketjulle suoritettavaksi.
- `src/signal.rs`: `SignalDriver`, yhdistää hio_linux_sys:n prosessin tason signaalirekisterin.
- `src/watch.rs`: `WatchDriver` ja `GenSlab`-pohjainen token-paikkataulu; hakemistot, prosessien lopputapahtumat ja raakakuvausten odotus.
- `src/mount.rs`: liitännäiskuituuden kuuntelu `EpollMountWatch` ja `GenSlab`-pohjainen odotuspaikkataulu.
- `src/proc.rs`: `ProcSpawnDriver`, linkkaa hio_linux_sys:n prosessiluontototeutuksen.
- `src/shm.rs`: `ShmDriver` ja `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, siirtää tiedostoalueita `libc::sendfile`:n kautta.
- `src/net_ext.rs`: `NetExtDriver`:n sokettisäädöt ja natiivikäsittelyiden eksportti.
- `src/uds_pass.rs`: monikuvausmentäys, `MAX_PASS_FD` ja lähetys/vastausavustajat tulevat jaetusta moottorista.
- `src/tty.rs`: terminaalin raakamoodi ja kokojen luku/kirjoitus.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` ja `epoll.rs` kattavat valmiusportit, paikkataulun ja viivästetyn jonon; integraatiotestit sijaitsevat `tests/`-juuressa.
- Topologia ja kello tarjotaan hio_linux_sys:stä, tämä crate ei uudelleeneksportoi niitä.

## Käyttö ja liitin

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Muita kiertoja voi kloona EpollWake ja kutsua wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Perusajastaja ja kielenvälinen herätys

- `EpollPlatform` toteuttaa `Platform`: `probe_topo` palauttaa hio_linux_sys:n `LinuxTopo`:n, `new_driver` luo tämän kierron kiinnitetyksi `Rc<EpollDriver>`:ksi ja kielenvälisesti kloonoitavaksi `EpollWake`:ksi. `EpollDriver::new` on yksityinen, konstruktio kulkee aina tätä kautta.
- `EpollDriver` toteuttaa `IoDriver`: `flush_submit` (valmiusmallissa ei ole lähetysjonoa, palauttaa tämän kierroksen lukittuna olevat signaalien lähetysluvut), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (palauttaa `epoll`-kuvausmerkin) ja `local_wake`.
- `EpollDriver::cfg()` palauttaa konstruktiossa käytetyn `DriverCfg`:n; `register_aux_drain` rekisteröi heikon viittauksen avustavan tyhjennyshuukun; kun `fs` on aktivoitu, `fs_pool_started` ja `fs_pool` raportoi ja käynnistää tämän kierroksen levyketjun.
- `EpollWake` toteuttaa `RemoteWake`, `wake` voidaan kutsua mistä kierrosta tahansa. Käsite luodaan `new_driver`:ssä, kloonit jakavat saman `eventfd`:n; kierroksen sulkemisen jälkeen kutsu on tyhjätoiminto.
- `hio_posix::aux::AuxDrain::drain` palauttaa tämän kierroksen käsiteltyjen kirjojen lukumäärän. `submit_wait` tyhjentää rekisteröidyt lähteet kerran ennen nukkumista ja kerran paluun jälkeen, kierron kierron kirjoittamat kirjot eivät vaadi ajastinta.

### Topologia ja kello

- hio_linux_sys:n `LinuxTopo` toteuttaa `Topology`:n, lukee käytettävissä olevat loogiset CPU:t ja tarjoaa `pin_current`, `pin_verify` kiinnityksen.
- hio_linux_sys:n `LinuxClock` toteuttaa `Clock`:n, `now_ns` lukee monotonikellon; `mono_now_ns` palauttaa saman kellon nanosekunnin aikaleiman.
- `platform::IS_NATIVE` osoittaa, onko nykyinen kompioituutus Linux-alustalle.

### Soketit ja puskurit

Vaatii `net`-ominaisuuden aktivoitumisen.

- `UnboundSock` kapseloi kuvausmerkin joka ei ole vielä kierron omistama, toteuttaa `AsRawFd` ja `AsFd`, `domain` ja `sock_type` näyttää protokollaperheen ja tyypin, ja siirtyy arvoittain kohteytimelle.
- `EpollSock` on kierron adoptoima soketti, tarjoaa `raw_fd`, `domain`, `sock_type` ja `AsRawFd`. Tätä tyyppiä ei voi siirtää kierron välillä; sulkemisen jälkeen `raw_fd` palauttaa `-1`.
- `EpollBufPool` ja `EpollManagedBuf` ovat [hio_buf](https://docs.rs/hio_buf) -kirjastossa `ManagedBufPool`in ja `ManagedBuf`in tyyppialiaseet, ja ne jakavat saman toteutuksen muiden backendien kanssa.
- `EpollDriver` toteuttaa `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` ja oletus `sock_drop`; toteuttaa myös `NetStdDriver`, tarjoaa `sock_from_std_tcp` ja `sock_from_std_udp`.
- Uudet deskriptorit asetetaan yhtenäisesti ei-blockaaviksi ja `FD_CLOEXEC`:llä, ja `SockCfg`:n perusteella sovelletaan valintoja kuten osoitteen uudelleenkäyttö, lähetyksen ja vastaanoton bufferointi sekä `IPV6_V6ONLY`.

### TCP ja tiedoston lähetykset

Vaatii `tcp`-ominaisuuden aktivoitumisen.

- `EpollDriver` toteuttaa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ja `tcp_shutdown`.
- `tcp_connect_with` suorittaa tavallisen yhteyden ja lähettää sitten ensimmäisen paketin; asynkroninen yhteys käyttää kirjoitettavuusvalmiutta signaalina, ja `SO_ERROR` erottaa onnistumisen ja hylkäyksen.
- `tcp_recv_managed` hyväksyy vain ytimen toimittaman lukuvalmiuden, jokaiselle soketille 3 bitin itsenäisesti soviteltu kokoluokka (K1/K2/K4/K16/K64, alkuluku K4) vuokranuttiin puskurin lohko: kun lohkot täytetään kokonaan, siirrytään ylemmäs luokkaan, peräkkäisten lyhyiden lukujen jälkeen alaspäin, `EAGAIN` pitää luokan. Kuumapolku ei enää kutsu `FIONREAD`:iä eikä `MSG_PEEK` vanhentuneiden laakerien uudelleentarkistusta; `FIONREAD` säilytetään vain `NetExtDriver::sock_fionread`-julkisena kyvykkyyskyselynä.
- Vektorivastaukset käyttävät `readv`:tä, vektori-lähetykset `MSG_NOSIGNAL`:iä sisältävää `sendmsg`:ä, enintään 16 `iovec`-alkiota pinoon, ylittyessä siirrettyä varastoon ja `UIO_MAXIOV`:n rajattua. `tcp_send_zc` ei `epoll`:issa ole nollakopiointipolkua, sama kuin `tcp_send`.
- Kun sekä `fs` että `tcp` on aktivoitu, `SendFileDriver::send_file_raw` siirtää tiedostoalueita `sendfile`:llä; offsetin ylittäessä `i64` esitettävän alueen palautuu virhe, pituus katkaistaan jäljellä olevaan esitettävään alueeseen, nollapituinen pyyntö palautuu suoraan.
- Kun `ktls` on käytössä, `EpollSock`in `AsKtlsFd`-toteutus raportoi `probe_kernel_tls`:n välimuistituloksen `ktls_supported`:lla, ja `install_ktls` hylkää ei-virtauskahvat `install_ktls_stream`:iä kautta ja asentaa lähetys- ja vastaanottotunnukset; kun ominaisuutta ei ole käytössä, `AsKtlsFd` on tyhjä toteutus ja ominaisuusbiti on epätosi.

### UDP-lähetys

Vaatii `udp`-ominaisuuden aktivoitumisen.

- `EpollDriver` toteuttaa `UdpDriver`:n: synkroninen konfigurointi `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asynkroninen lähetys ja vastaanotto `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; ei-estävä pikapolku `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Yhden erän maksimi on 64 datagrammaa. Erälähetys/vastaus käyttää ensisijaisesti yhden `recvmmsg`/`sendmmsg`-kutsun koko erän suorittamiseksi, ytimen ei-toimeksiantona palautuu paketti-paketti `recvmsg`/`sendmsg`:ksi.
- `set_gro` asettaa `UDP_GRO`:n; `gso_max_seg` tutkii `UDP_SEGMENT`-tuen yhden kokeilullisen asetuksen kautta, palauttaa kuorman rajan osoitteen perheen mukaan (IPv4 65507, IPv6 65487), kokeilun tai palautuksen epäonnistuessa palauttaa 1; `udp_send_gso` yhdistää enintään 64 osuutta yhteen `UDP_SEGMENT`:iä sisältävään `sendmsg`:iin.
- Yhdistetyn sokin kohde-osoite tarkistetaan adoptiolla ja `udp_connect`:illa cacheatun kumppanin perusteella; erälähetys ei kutsu `getpeername`:tä erää kohti; kohdeosoitteen ei-osuma hylätään silti `EISCONN`:llä.

### Unix-domain-soketit

Vaatii `uds`-ominaisuuden aktivoitumisen.

- `EpollDriver` toteuttaa `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ja `uds_shutdown`, tukee tiedostojärjestelmäpolkuja ja abstrakteja nimiä, joiden ensimmäinen merkki on NUL.
- Kun `uds_bind` kohdataa `EADDRINUSE`:n, se tutkii ensin polun; vain vanhentuneet sisäänpäin suuntautuneet esineet, jotka ovat edelleen sokettitiedostoja ja hylkäävät yhteydet, poistetaan ja toistetaan; aktiiviset kuuntelijat ja tavalliset tiedostot jätetään koskematta.

### Tiedostotoiminnot

Vaatii `fs`-ominaisuuden aktivoitumisen.

- `EpollFile` tarjoaa `raw_fd`:n, `AsRawFd`:n ja `Debug`:n. Sulkemisen jälkeen `raw_fd` palauttaa `-1`.
- `EpollDriver` toteuttaa `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, oletus `file_drop` sekä `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` ja `fs_read_dir`.
- `file_open` tukee `O_DIRECT`:iä ja cachetta sammutuksen ohjeita; osoitetut luvut ja kirjoitukset käyttävät `pread`:iä ja `pwrite`:tä eivätkä siirrä jaettua tiedostokursoria; `file_sync`:n `SyncMode::Data` ja `Barrier` kulkevat `fdatasync`:n kautta, `Full` `fsync`:n kautta.
- `EpollDriver` toteuttaa `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` ja `fs_set_time`.

### Signaalit

Vaatii `signal`-ominaisuuden aktivoitumisen.

- `EpollDriver` toteuttaa `SignalDriver`:n, `Cap::signal` on `POSIX_SUPPORTED` ja tarjoaa `signal_open`:n, `signal_next`:n ja `signal_close`:n; signaalin käsite on `hio_linux_sys::signal::LinuxSignal`, joka jakaa saman prosessin tason signaalirekisteröinnin ja käsittelijän `io_uring`-takaosien kanssa.
- Signaaliaktivoinnin tila cacheataan ajastajassa; `signal_open` asettaa tosiarvon, `signal_close` ja kierroksen sulkeminen päivittävät todellisen tilan mukaan; kierrokset ilman kuuntelijoita eivät lainaa signaalitilaa.

### Monialustakompilaatio

Ei-Linux-tavoitteissa crate:n runko on tyhjä; ajastajat, verkkotyypit, tiedostotyypit ja signaalityyppit eivät ole olemassa. Ylempi työtila voi näin suorittaa monialustakompilaation ja tarkistuksen macOS-, Windows- ja muissa ympäristöissä.
