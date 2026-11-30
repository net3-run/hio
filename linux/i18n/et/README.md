[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio täitekeskkonna Linuxi tagatse, mis on otseselt rajatud `io_uring` alguprisele tuumaliidesele, pakkudes ühtuuma täitmistsükile topoloogia tuvastust, segatud ärkustamist, fikseeritud failisalve, TCP-d, tuum TLS-i, UDP-partitsioneerimist ja segmentide agregeerimist, Unixi domeni sokette ning faili asünkroonseid primaase.

Täitumistüüpi tuumapäringud hoiavad tagasipöördumiseni puferdus- ja deskriptoriseisundit, tavapärased süsteeminiidid aga ei kuulu ühegi ringi alla. `hio_linux` fikseerib ringi instantsi, lennul olevad salved ja puferduspaagi ühele töötuulele, jagades lõbudevaheliselt ainult ärkustamise kärake `LinuxWake`; ärkustamine eelistab jagatud atomaarset ärkvelipud ja sama protsessi töötuumad suudavad otse sõnumiringu kaudu kättetoimetada täitumissündmused.

## Põhitunnused

- Nulldimensiooniline tuumaliides: esitamise jada item, täitumise jada item ja jagatud ringipea on kaardistatud tuuma ABI järgi baidliviis, kontrollitakse kompileerimiseajaliste mõõtme- ja nihkeväidmetega, ilma kolmanda osapoole kimpude kasutamata.
- Astmeline funktsioonide läbirääkimised: ringi initialiseerimine taandab `EINVAL` lipud vastavalt tuuma versiooni toetusastmele; operatsioonikoodide tuvastamine ja ringi deskriptorite registreerimine püütavad lubada maksimaalset funktsionaalsust ning taanduvad puudumisel üldisele radale.
- Segatud tuumadevaheline ärkustamine: `LinuxWake` hoiab ärkvelipud, `eventfd`-i ja siimringi deskriptorit; kui siimtuum ei ole unis, ei käivita süsteemikõne, tuumadevaheline eelistab `IORING_OP_MSG_RING` nullkärake kättetoimetamist, tavalised niidid taanduvad `eventfd`-le.
- Asünkroonne tühistamine ja orvaanuritsamine: `OpFuture` edastab puferduse omandi salvi konteksti ja seab asünkroonse tühistamise järjekorda, kui lennul olekut kaotatakse; tuuma hilinenud tagasipöördumisel vabastatakse puferdus, puferdusringi laenatud klott või uuesti vastuvõetud deskriptor.
- Ühekordne esitamine-ootamine: ärkusepollimine ja ettevalmistatud esitamine sisenevad tuuma ühe sama `submit_and_wait(1, ...)` kaudu; ootamistsükkel ei maksa enam esitamise eest lisasüsteemkõudet.
- Kordustrüki baasi: lühitee avamine ja väike haja-kogumine jagavad draiveri sees olevat `ScratchPool`i; teepaferid ja `iovec` tabelid taanduvad kordumisi järgi, tühikäigul taastamine piiratakse säilituspiiranguga kohandatud sagedusega.
- Üksikordne slotti otsimine: lõppu sündmused kasutavad ühte `get_checked_mut` kutse, mis korraga kontrollib põlvkonda ja hõivab slotti; vabastatud või aegunud lõppu visatakse otse välja, taandatud lauaotsinguid ei tehta.
- Sünkroonne destruktor: `LinuxFile` ja `LinuxSock` jagavad ühe tuuma `Rc<OwnedFd>`; iga käimasolev operatsioon hoiab oma kloonide; `Drop` vabastab kutsuvates lõigatus tühistamiskindlalt vaikesed `file_drop` / `sock_drop` kaudu, ilma ülesandeid ridamata.
- Kontingentne tühikäigu taastamine: `has_dirty_reclaim` seatatakse tõeseks ainult siis, kui slabil ilmub taastatav leht, registreeritakse taastamise kinnitus või ettevalmistatud baas ületab säilituspiirangu; tühikäigu tsükkel saab seega lõputult blokeeruda ilma tühikäiguta.
- Ortogonaalsed funktsioonilõigud: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` on igaüks sõltumatult funktsioonilukustatud; mitte-Linux siimudel kompileerib endiselt korrektsest, eksportides ainult `LinuxError`.

## Funktsioonide lukustus

| Funktsiooninimi           | Kaasav lülitus                   | Uus funktsionaalsus                                                                                                                                     |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Vaikimisi tühi funktsioon | Pole                             | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                                    |
| `net`                     | Pole                             | Hõreda fikseeritud failisalvade tabel, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                                    |
| `tcp`                     | `net`                            | `TcpDriver` rakendus, puferdusringu haldatud vastuvõtmine (kaasa arvatud `ENOBUFS` täiendamine) ja `SEND_ZC` nullkoopia kirjutamise tagasi              |
| `ktls`                    | Pole (nõuab samaaegselt `tcp`-d) | `SOL_TLS` / `TCP_ULP` võtme paigaldus ja `AsKtlsFd`                                                                                                     |
| `udp`                     | `net`                            | `UdpDriver` rakendus, 64-pakiline partitsioneerimine saatmiseks/vastuvõtmiseks, GSO/GRO segmentide agregeerimine ja mitteblokkeeruva purse kiirteerajam |
| `uds`                     | `net`                            | `UdsDriver` rakendus, `AF_UNIX` teekondade ja abstraktsete soketite asünkroonne ühenduse loomine, saatmine ja vastuvõtmine                              |
| `fs`                      | Pole                             | `LinuxFile`, `FsDriver` fikseeritud positsiooniga lugemine/kirjutamine, `O_DIRECT`, `fsync`/`fdatasync`, eelvaru ja kataloogide haldus                  |

Kui `fs` ja `tcp` on samal ajal lubatud, rakendab `LinuxDriver` lisaks `SendFileDriver`-i, kasutades torupaid `splice`-i kaudu failist soketini nullkoopia ülekannet.

## Failide paigutus

- `src/lib.rs`: moodulite korraldus, funktsioonide lukustus ja crate juureka avalikud eksportid.
- `src/error.rs`: `LinuxError` ja `io::Error`-iks teisendamine.
- `src/topo.rs`: `LinuxTopo` topoloogia analüüs (cgroup/cpuset kvoodide järgi) ja `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` tuumastruktuurid, konstandid, `op_code` ja süsteemikõnede kimp.
- `src/uring/ring.rs`: ringi mälukaardistamine, esitamise ja täitumise kursorite edasiliigutamine.
- `src/uring/mod.rs`: `LinuxPlatform` ja `LinuxDriver` sündmuselülituse rakendus.
- `src/wake.rs`: atomaarne ärkvelipp, `eventfd` ja sõnumiringu ärkustamise rakendus `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` tühistamise ja anuritsamise olekumasin ning aegumise primaadid.
- `src/net.rs`: hõredad fikseeritud failisalvad, `LinuxSock`, `UnboundSock`, `LinuxBufPool` ja `NetDriver`.
- `src/bufring.rs`: tuumaregistreeritud puferdusring `PbufRing` ja salvide anuritsamine.
- `src/tcp.rs`: `TcpDriver`, vektoriline saatmine/vastuvõtmine ja `MSG_FASTOPEN` ühenduse loomine.
- `src/tcp_zc.rs`: haldatud vastuvõtmine, puferdusringu `ENOBUFS` iseparandumine ning `SEND_ZC` nullkoopia saatmine.
- `src/ktls.rs`: `SOL_TLS` võimesstruktuurid ja `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO juhisõnumite kodeerimine/dekodeerimine ja automaatne tagasivietamine, kui tuum pole saadaval.
- `src/uds.rs`: `UdsDriver` ja orvaühenduste vastuvõtusdeskriptorite anuritsamine.
- `src/fs.rs`: `LinuxFile` ja `FsDriver` täielik asünkroonne failide, kataloogide ja sünkroniseerimise primaadide komplekt.
- `src/splice.rs`: torude paigahaldus ja `SendFileDriver`.
- `examples/wake_cancel.rs`: lõbudevaheline ärkustamine, asünkroonne tühioperatsioon ja aegumise puferduse tagastamise demonstratsioon.

## Kasutamine ja liidesed

Järgmine täielikult tööandav näidis vastab `examples/wake_cancel.rs`-le:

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

### Põhjajuht ja tuumadevaheline ärkustamine

- `LinuxPlatform` rakendab `Platform`-i, loodud `new_driver` kaudu käesolevale niidile sidutud `Rc<LinuxDriver>` ja lõbudevaheliselt edasiandmatav `LinuxWake`.
- `LinuxDriver` rakendab `IoDriver`i (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) ja pakub `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` ning olekuvaatlusmeetodeid (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` rakendab `RemoteWake`-i, `wake` on ette nähtud tavaniididele, `wake_from_core` eelistab sõnumiringu otsest kättetoitamist, kui kutsuv niidine hoiab juhti.
- `op_code` palgastab sisemiste proovide kasutatavad `io_uring` operatsioonikoodide konstandid.

### Topoloogia tuvastamine ja kell

- `LinuxTopo` rakendab `Topology`-d, lugedes süsteemi CPU, NUMA sõlmed, ületuuma rühmad ja cpuset/cgroup piirangud ning pakkudes tuuma afiinsuse sidumist.
- `LinuxClock` rakendab `Clock`-i, `mono_now_ns` tagastab monotoonse nanosekundiajandese.
- `platform::IS_NATIVE` märgib, kas kehtiv kompileerimine on suunatud Linuxi platvormile.

### Üldised soketid ja fikseeritud failitabel

Nõuab `net` funktsiooni lubamist.

- `UnboundSock` kimpib konkreetsele `io_uring` ringile mittesidumata alussocketi deskriptori (rakendab `AsRawFd` ja `AsFd`, `domain` / `sock_type` näitab protokolliperet ja tüüpi), mida saab `sock_adopt` kaudu siimtuulele viia.
- `LinuxSock` on lisatud valikuline fikseeritud failisalu indeksi (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), omandi hävimisel tühistatakse salv automaatselt ja sulgatakse deskriptor.
- `LinuxBufPool` ja `LinuxManagedBuf` pakuvad lehearreeni haldatud vastuvõtupuferdusi; toetab tuumapuferdusringu registreerimist (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` rakendab `NetDriver`i (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, vaikimisi `sock_drop`) ja pakub fikseeritud failitauba vaatlus- ja pollimiliidesed (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### TCP ülekanne ja tuumakrüütograafia

- `tcp` funktsiooni lubamisel rakendab `LinuxDriver` `TcpDriver`-i, hõlmates `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (toetab TFO ühendust), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ja `tcp_shutdown`.
- Kui `tcp` ja `ktls` on samal ajal lubatud, eksportitakse `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` konstandid ja `TlsCryptoInfo` struktuuride sari; `LinuxSock` pakub kasutatavat `AsKtlsFd` rakendust tuumasse saatmis- ja vastuvõtmevõtmete paigutamiseks.

### UDP partitsioneerimine ja segmentide agregeerimine

Nõuab `udp` funktsiooni lubamist.

- `LinuxDriver` rakendab `UdpDriver`-i, sisaldades sünkroonset seadistust (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asünkroonset ühepaki ja partii saatmist/vastuvõtmist (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ning mitteblokkeerivaid kiirteid (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Ühe partii maksimum on 64 datagrammi; GSO ühepaki maksimaalne kooremajem tihjeneb protokollipereliku järgi IPv4 65507 baityt / natiivse IPv6 65487 baityt (`gso_max_seg` proovi ebaõnnestumisel või taandamisel tagastatakse 1); kui tuum ei toeta `UDP_SEGMENT`-i või piiriülekirjeel esineb vea, jagatakse automaatselt või lülitatakse `sendmmsg` teedele saatmiseks.

### Unixi domeni soketid

Nõuab `uds` funktsiooni lubamist.

- `LinuxDriver` rakendab `UdsDriver`-i, pakkudes `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ja `uds_shutdown`, toetades teekonna- ja abstraktse nimeruumi sokette.

### Failitehingud ja nullkoopia saatmine

- `fs` omaduse lubamisel eksportitakse `LinuxFile` (`raw_fd` ja `AsRawFd`), `LinuxDriver` rakendab `FsDriver`i, pakub `direct_supported` tuvastust, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` ja `SyncMode::Barrier` kasutavad `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, vaikimisi `file_drop` ning `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Kui `fs` ja `tcp` on samal ajal lubatud, rakendab `LinuxDriver` `SendFileDriver::send_file_raw`, keesitades tuumas paarituid torusid ja kasutades `splice`-i, et asünkroonselt veeta failivahemikku voogesoketisse.

### Mitte-Linuxi ristkompilatsioon

Mitte-Linuxi siimudel ei eksportita juhtreid, võrgu- ega failitüüpe, säilitatakse ainult `LinuxError` ja `From<LinuxError> for io::Error`, tagamaks, et kõrgemataseme tööpiirkond suudab lõpetada platvormidevahelise kompileerimise ja kontrolli macOS-i, Windowsi jt keskkondades.
