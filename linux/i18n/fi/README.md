[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio -ajonaikan Linux-backend, toteutettu suoraan `io_uring`-ydintalirajapinnan perusteella, tarjoaa yksiydys suoritusympyrälle topologian tunnistuksen, sekaherätyksen, kiinteät tiedostolohkot, TCP:n, ydin-TLS:n, UDP-erittelyn ja segmentointiyhdistämisen, Unix-domain-pistorasiat sekä tiedostojen asynkronit primiteetit.

Valmiistyyppi ydintason pyyntö pitää pusku- ja kuvauksen tilan hallinnassaan palautumiseen asti, kun taas tavalliset järjestelmäliikännät eivät kuulu mihinkään renkaaseen. `hio_linux` kiinnittää rengasinstanssit, kulkevat lohkot ja puskuimopuut yhteen työväreeseen, ja ainoastaan herätyksen käsite `LinuxWake` jaetaan liikännän yli; herätys käyttää ensisijaisesti jaettua atomista valmiuserää, ja samassa prosessissa olevat työväreet voivat lähettää valmiistapahtamien suoraan viestirenkaalla.

## Keskeiset ominaisuudet

- Ydintalirajapinta ilman käyttörakenteita: lähetysjono-erät, valmiistapahtuman erät ja jaettu rengaskirjasto kartoitetaan ydin-ABI:lle tavulta toiselle, validoidaan käännösaikaisilla koko- ja siirtymäassertioilla, ilman kolmannen osapuolen käyttörakenteita.
- Vaiheittain etenevä toiminnallisuusneuvottelu: rengasaloitus palauttaa `EINVAL`-merkin ydintason tukitason mukaan, toimintokoodien havaitseminen ja renkakuvausten rekisteröinti aktivoitavat parhaansa mukaan ja palautuvat yleistään polusta puuttuessa.
- Sekaherätys väreiden välillä: `LinuxWake` sisältää valmiuserän, `eventfd`-tunnuksen ja kohderengas kuvauksen; jos kohdeväre on valvova, järjestelmäpyyntöä ei käynnistetä, ja työväreiden välisessä yhteydessä viestirenkaan `IORING_OP_MSG_RING` käsittämätön toimitus on ensisijainen, tavallisille liikännöille palautetaan `eventfd`.
- Asynkronin perumisen ja orvottuneen palauttaminen: `OpFuture` siirtää puskuomistajuuden lohkokontekstiin, kun kulkeva tila hylätään, ja jonottaa asynkronin perumisen; ydintason viivästynyt palautus vapauttaa puskureiden, puskurengas lainalohkojen tai uusien vastaanotettujen kuvausten.
- Yksittäinen lähettys ja odotus: herätyspollinointi ja väliaikainen lähetys siirtyvät ydinteen samalla `submit_and_wait(1, ...)`-kutsulla, jolloin odotuskierros ei enää maksa erillistä järjestelmäkutsua lähtöön.
- Väliaikapuskien uudelleenkäyttö: lyhytpolun avaukset ja pienet hajautuskoot jakavat kuljettimen sisäinen `ScratchPool`; polkupuskut ja `iovec`-taulukot uudelleenkäytetään kierros kerrallaan, ja irtiotto valvotaan säilytysrajan mukaan.
- Yksittäinen slot-haku: valmiutustapahtumat käyttävät yhtä `get_checked_mut`-kutsua sukupolven validointiin ja slotin varaukseen samassa yhteydessä; vapautetut tai vanhentuneet valmiutukset hylätään suoraan ilman toista taulukkohakua.
- Synkroninen purkaminen: `LinuxFile` ja `LinuxSock` jakavat yhden `Rc<OwnedFd>`-kappaleen; meneillään olevat operaatiot pitävät kukin kloonin; `Drop` vapautaa kutsuväylällä peruutusturvallisesti oletus-`file_drop` / `sock_drop`-polun kautta ilman tehtäväjonottamista.
- Ehtomainen irtiotto: `has_dirty_reclaim` asetetaan toteen vain, kun slab-sivussa on palautettavia sivuja, palautushook on rekisteröity tai väliaikainen puskuri ylittää säilytysrajan; tyhjälle kierrosleikkaus voi siten lohkoa äärettömästi ilman tyhjäpyörimistä.
- Ortogoonaalinen toiminnallisuusleikkaus: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` kunkin itsenäinen ohjauksellinen käännös; ei-Linux-tavoitteet kääntyvät silti normaalisti, vain `LinuxError` viedään.

## Toiminnallisuuden ohjaus

| Toiminnallisuus | Liittyvä aktivointi                 | Uudet toiminnallisuudet                                                                                                                          |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Oletus tyhjä    | Ei                                  | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                             |
| `net`           | Ei                                  | Harvinaiset kiinteät tiedostolohkotaulut, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                          |
| `tcp`           | `net`                               | `TcpDriver`-toteutus, puskurengas hallinnassa oleva vastaanotto (sisältää `ENOBUFS`-täydennyksen) ja `SEND_ZC`-nollakopion kirjoituksen palautus |
| `ktls`          | Ei (vaatii `tcp`-toiminnallisuuden) | `SOL_TLS` / `TCP_ULP`-avainasennus ja `AsKtlsFd`                                                                                                 |
| `udp`           | `net`                               | `UdpDriver`-toteutus, 64-pakettien erittelylähetys ja -vastaanotto, GSO/GRO-segmentointiyhdistäminen ja ei-lokavan purkaussarjan suora polku     |
| `uds`           | `net`                               | `UdsDriver`-toteutus, `AF_UNIX`-polku ja abstraktien pistorasioiden asynkronin yhteyden luonti sekä lähetys ja vastaanotto                       |
| `fs`            | Ei                                  | `LinuxFile`, `FsDriver` paikallinen luku ja kirjoitus, `O_DIRECT`, `fsync`/`fdatasync`, ennakkovaraukset ja hakemistojen hallinta                |

Kun sekä `fs` että `tcp` ovat auki, `LinuxDriver` toteuttaa lisäksi `SendFileDriver`-toiminnallisuuden, käyttäen putkipuuta `splice`-operaatiolla tiedostosta pistorasiaan tapahtuvaan nollakopion siirtoon.

## Tiedostorakenne

- `src/lib.rs`: moduulirakenne, toiminnallisuuden ohjaus ja krasin juuren julkiset vientiä.
- `src/error.rs`: `LinuxError` ja muunnos `io::Error`:iin.
- `src/topo.rs`: `LinuxTopo` topologian purkaminen (noudattaen cgroup/cpuset-kvootteja) ja `LinuxClock`.
- `src/uring/abi.rs`: `io_uring`-ydinrakenteet, vakiot, `op_code` ja järjestelmäpyyntökääreet.
- `src/uring/ring.rs`: rengas muistinkartaus, lähetys- ja valmiuskursorin eteneminen.
- `src/uring/mod.rs`: `LinuxPlatform` ja `LinuxDriver` tapahtumasilmukan toteutus.
- `src/wake.rs`: atomisten valmiuserien, `eventfd`- ja viestirenkaan herätysten toteutus `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` perumisen ja palautuksen tilakone sekä aikakatkaisun primiteetit.
- `src/net.rs`: harvinaiset kiinteät tiedostolohkot, `LinuxSock`, `UnboundSock`, `LinuxBufPool` ja `NetDriver`.
- `src/bufring.rs`: ydinkäytön rekisteröity puskurengas `PbufRing` sekä lohkopaikan palautus.
- `src/tcp.rs`: `TcpDriver`, vektorilähetys ja -vastaanotto sekä `MSG_FASTOPEN`-yhteyden luonti.
- `src/tcp_zc.rs`: hallinnassa oleva vastaanotto, puskurengas `ENOBUFS`-itsenäinen palautus ja `SEND_ZC`-nollakopiolähetys.
- `src/ktls.rs`: `SOL_TLS`-avainrakenteet ja `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO-ohjausviestien koodaus ja purku sekä automaattinen palautus ei-tukeville ydintasoille.
- `src/uds.rs`: `UdsDriver` ja orvottuneiden yhteyksien vastaanotettujen kuvausten palautus.
- `src/fs.rs`: `LinuxFile` ja `FsDriver` koko asynkronien tiedostojen, hakemistojen ja synkronoinnin primiteettien joukko.
- `src/splice.rs`: putkipuun hallinta ja `SendFileDriver`.
- `examples/wake_cancel.rs`: liikännän yli tapahtuva herätys, asynkronin tyhjätoperaatiot ja aikakatkaisun puskuomistajuuden palautuksen esimerkki.

## Käyttö ja rajapinta

Seuraava täysi toimiva esimerkki vastaa `examples/wake_cancel.rs`:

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

### Perusdriveri ja väreiden välillä tapahtuva herätys

- `LinuxPlatform` toteuttaa `Platform`:in; `new_driver`-metodilla luodaan nykyisen liikännän yhteen kytkeytyneen `Rc<LinuxDriver>` sekä liikännän välillä siirrettävä `LinuxWake`.
- `LinuxDriver` toteuttaa `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) ja tarjoaa `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` sekä tilanvalvontamenetelmät (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` toteuttaa `RemoteWake`:n; `wake` on tarkoitettu tavallisille liikännöille, ja `wake_from_core` käyttää viestirenkaan suoramahdollisuuksia, kun kutsuva liikännee pitää driverin hallinnassa.
- `op_code` paljastaa sisäisen tutkailun käyttämät `io_uring`-toimintokoodivakiot.

### Topologian tunnistus ja kello

- `LinuxTopo` toteuttaa `Topology`:n; lukee järjestelmä-CPU:t, NUMA-solmut, hyperthreading-ryhmät ja cpuset/cgroup-rajoitukset sekä tarjoaa väreiden sitomisen.
- `LinuxClock` toteuttaa `Clock`:in; `mono_now_ns` palauttaa monotonisen nanosekunnin aikaleiman.
- `platform::IS_NATIVE` osoittaa, onko nykyinen käännös suunnattu Linux-alustalle.

### Yleiset pistorasiat ja kiinteät tiedostotaulut

Vaatii `net`-toiminnallisuuden.

- `UnboundSock` kapseloi pohjatyypin pistorasiakuvausmerkin, joka ei ole kytketty tiettyyn `io_uring`-renkaaseen (toteuttaa `AsRawFd` ja `AsFd`; `domain` / `sock_type` näyttää protokollaperheen ja tyypin); sen voidaan siirtää kohdeväreen `sock_adopt`-menetelmällä.
- `LinuxSock` liittää valinnaisen kiinteän tiedostolohkon indeksin (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), ja omistajuuden purkautuessa lohkorekisteri palautetaan ja kuvausmerkki suljetaan automaattisesti.
- `LinuxBufPool` ja `LinuxManagedBuf` tarjoavat sivualuetta hallitsevat vastaanotettavat puskuimot; tukee ydintason puskurengas rekisteröintiä (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` toteuttaa `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, oletus-`sock_drop`) ja tarjoaa kiinteän tiedostotaulun valvonnan ja pollinoinnin liittymän (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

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

- Kun `fs`-ominaisuus on käytössä, vientiin lisätään `LinuxFile` (`raw_fd` ja `AsRawFd`); `LinuxDriver` toteuttaa `FsDriver` ja tarjoaa `direct_supported`-tutkinnan, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` ja `SyncMode::Barrier` ohjataan `IORING_FSYNC_DATASYNC`-polun kautta), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, oletus-`file_drop` sekä `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Kun sekä `fs` että `tcp` ovat auki, `LinuxDriver` toteuttaa `SendFileDriver::send_file_raw`, cacheaa värikohtaiset putkiparit ja siirtää tiedostovälin virtaavaan pistorasiaan `splice`-operaatiolla.

### Ei-Linux-ristikäännökset

Ei-Linux-tavoitteissa driverin, verkko- ja tiedostotyyppejä ei viedä; vain `LinuxError` ja `From<LinuxError> for io::Error` säilytetään, jotta ylemmät työhakemistot voivat kääntyä ja tarkistaa macOS-, Windows- ja muilla alustoilla.
