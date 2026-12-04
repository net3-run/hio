# hio_linux

hio runtimei Linuxi tagakood, mis pakub samaaegselt `io_uring` lõpetusbaasne sündmussõltu ja `epoll` valmisolekubaasne sündmussõltu, pakkudes ühe tuuma täitmistsõlu jaoks topoloogia tuvastamist, lõimedeüle ärkamise, fikseeritud failislotte, TCP-t, kärje TLS-i, UDP partitöötlust ja segmentide koondamist, Unixi domeni sokette ning faili asünkroonseid primaate.

Üks väljalase valib tagakoodi automaatselt töökeskkonna järgi: uued kärjed kasutavad `io_uring`-i, vanemad kärjed või piiratud konteinerid taanduvad `epoll`-ile. Mõlemad sündmussõlud jagavad sama avalikku tüüpide komplekti, `LinuxDriver` ja iga käsitlus on kompileerimisaegne tagakoodi enum, protokollikat ei pea tundma tegelikku implementatsiooni.

Lõpetusbaasne kärje päring hoiab buffert ja kirjelduse olekut kuni tagasipöördumiseni, tavapärane süsteemilõim aga ei kuulu ühegi rõnga alla. `hio_linux` fikseerib rõnga instantsid, transiidis olevad slotted ja bufferipude ühele töötuumale, jagades lõimedeüle ainult ärkamiskäsitluse `LinuxWake`; ärkamine eelistab jagatud aatomit ärkema märgi, sama protsessi töötud saavad otse sõnumrõnga kaudu esitada lõpuseündmusi.

## Põhitunnused

- Kahetagekoodne automaatne kohanemine: `LinuxBackend` eristab automaatset, sunnituslikku `io_uring`-i ja sunnituslikku `epoll`-i; automaatrežiim salvestab tuvastamise tulemuse protsessitasandi kolmefaasilisse puhvreisse (tundmatu, kasutatav, kasutamata). Tundmatu juures küsitleb esmalt `io_uring_disabled`-i ja seejärel ehitab tegeliku rõnga, edukas märkib kasutatavaks, võimekuskeeld kasutamatuks; kasutatava juures ehitab otse rõnga, kui käitamisel keelatakse, muudab märkuse kasutamatuks; kasutamata juures kasutab otse `epoll`-i. Ajutine ressurssipuudus taandub ainult, muutmata puhverd.
- Ebaõnnestumisel taanduta: kui `io_uring_setup` tagastab `ENOSYS`, `EPERM`, `EACCES` või `EINVAL`, märgitakse püsivalt kasutamatuks ja lülitatakse `epoll`-ile; süsteemides, kus `io_uring_disabled=2`, ei toimu tuvastamist. Kõik muud vead, välja arvatud hetkeline puudus, heitatakse edasi muutmata ja ei kasseta.
- Käsitlused tekitavad kohesed veateated üle tagakoodide: `epoll` sõlme soketi või faili andmine `io_uring` juhtimisele tagastab `InvalidInput` ega puuduta mitte sellele rõngale kuuluvat kirjeldajat.
- Nulldimensiooniline tuumaliides: esitamise jada item, täitumise jada item ja jagatud ringipea on kaardistatud tuuma ABI järgi baidliviis, kontrollitakse kompileerimiseajaliste mõõtme- ja nihkeväidmetega, ilma kolmanda osapoole kimpude kasutamata.
- Astmeline funktsioonide läbirääkimised: ringi initialiseerimine taandab `EINVAL` lipud vastavalt tuuma versiooni toetusastmele; operatsioonikoodide tuvastamine ja ringi deskriptorite registreerimine püütavad lubada maksimaalset funktsionaalsust ning taanduvad puudumisel üldisele radale.
- Segatud tuumadevaheline ärkustamine: `LinuxWake` hoiab ärkvelipud, `eventfd`-i ja siimringi deskriptorit; kui siimtuum ei ole unis, ei käivita süsteemikõne, tuumadevaheline eelistab `IORING_OP_MSG_RING` nullkärake kättetoimetamist, tavalised niidid taanduvad `eventfd`-le.
- Asünkroonne tühistamine ja orvaanuritsamine: `OpFuture` edastab puferduse omandi salvi konteksti ja seab asünkroonse tühistamise järjekorda, kui lennul olekut kaotatakse; tuuma hilinenud tagasipöördumisel vabastatakse puferdus, puferdusringi laenatud klott või uuesti vastuvõetud deskriptor.
- Ühekordne esitamine-ootamine: ärkusepollimine ja ettevalmistatud esitamine sisenevad tuuma ühe sama `submit_and_wait(1, ...)` kaudu; ootamistsükkel ei maksa enam esitamise eest lisasüsteemkõudet.
- Kordustrüki baasi: lühitee avamine ja väike haja-kogumine jagavad draiveri sees olevat `ScratchPool`i; teepaferid ja `iovec` tabelid taanduvad kordumisi järgi, tühikäigul taastamine piiratakse säilituspiiranguga kohandatud sagedusega.
- Üksikordne slotti otsimine: lõppu sündmused kasutavad ühte `get_checked_mut` kutse, mis korraga kontrollib põlvkonda ja hõivab slotti; vabastatud või aegunud lõppu visatakse otse välja, taandatud lauaotsinguid ei tehta.
- Sünkroonne destruktor: `LinuxFile` ja `LinuxSock` jagavad ühe tuuma `Rc<OwnedFd>`; iga käimasolev operatsioon hoiab oma kloonide; `Drop` vabastab kutsuvates lõigatus tühistamiskindlalt vaikesed `file_drop` / `sock_drop` kaudu, ilma ülesandeid ridamata.
- Kontingentne tühikäigu taastamine: `has_dirty_reclaim` seatatakse tõeseks ainult siis, kui slabil ilmub taastatav leht, registreeritakse taastamise kinnitus või ettevalmistatud baas ületab säilituspiirangu; tühikäigu tsükkel saab seega lõputult blokeeruda ilma tühikäiguta.
- Ortogonaalsed omaduseliigendid: `uring`, `poll` ning `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` kompileeritakse sõltumatult; mittelinuxsi sihtmärk kompileeritakse tühjaks teekonnaks, tagades ülemise tööala platvormiülese kontrolli.
- Esivara ja keskkonna tuvastamine: `tune` moodul loeb `topology/core_type` ja `cpu_capacity`, et eristada Perf/Eff tuuma (puuduv fail või tundmatu väärtus loetakse kõik Perfiks), jälgib käimasoleva protsessi cgroup v2 `cpu.max` (või v1 `cpu,cpuacct` paigalduse all `cpu.cfs_quota_us`) esiõlle, et määrata CPU kvoot, ning tuvastab madala võimsuse režiimi ACPI platvormi tasemelt või aku olekust; `profile_env` koondab tulemused `ProfileEnv`-iks. `probe_eff_cpu_li` annab sama tuvastuse sises energiatõhususeliste tuumade nimekirja, `confine_eff_cpu` piirab blokeerivad töölõimed selle hulga peale, `bind_local_numa` seadistab esimese lubatud tuuma NUMA sõlmekohale `MPOL_PREFERRED`-i; topoloogia omanikud kasutavad `bind_local_numa_node`-i, et otseselt määrata sõlme; kui kärge ei toeta, volitused puuduvad või sõlm on piirest väljas, tagastatakse `false` ilma veata.
- Jagatud Linuxi primaadid: topoloogia, kellaajastus, signaalimootor, massilised kaustascanid, protsessi päritolu, jagatud mälu, failijälgimine ja kärje TLS on keskel implementeeritud [hio_linux_sys](https://docs.rs/hio_linux_sys), käesolev crate teeb ainult lepingulised seosed ja uuesteksportimise.

## Funktsioonide lukustus

| Omadus     | Koos lukub         | Uued võimekused                                                                              |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Vaikimisi  | `uring`, `poll`    | Kahe tagakoodi valik                                                                         |
| `uring`    | Puudub             | `io_uring` lõpetusbaasne sündmussõlt, toorsed rõnga opkodid `op_code`                        |
| `poll`     | `hio_epoll`        | `epoll` valmisolekubaasne sündmussõlt                                                         |
| `net`      | Puudub             | Kahele tagakoodile ühised `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`; `io_uring` fikseeritud failislottide tabel |
| `tcp`      | `net`              | `TcpDriver`; `io_uring` bufferirõnga hallatav paketite vastuvõtt (kaasa `ENOBUFS` täiendusega) ja `SEND_ZC`, `epoll` valmisolekubaasne saatmine/vastuvõtt |
| `ktls`     | Puudub             | `SOL_TLS` / `TCP_ULP` võtme paigaldamine; koos `tcp`-ga `LinuxSock` implementeerib `AsKtlsFd` |
| `udp`      | `net`              | `UdpDriver`, 64 paketti partris saatmine/vastuvõtt ja mitteblokeeriv katkestuslik kiirtee; `io_uring` lisaks GSO/GRO segmentide koondamine |
| `uds`      | `net`              | `UdsDriver` implementatsioon, `AF_UNIX` asukohad ja abstraktsete soketite asünkroonsed ühendused ja saatmine/vastuvõtt |
| `fs`       | Puudub             | `LinuxFile`, `FsDriver` täpplugemine/kirjutamine, `O_DIRECT`, `fsync`/`fdatasync`, ettevaru ja kaustahaldus |
| `signal`   | Puudub             | `SignalDriver`, `LinuxSignal`; kahele tagakoodile ühised `sigaction` käsitlejad ja ärkamiskirjeldaja slotted |
| `shm`      | Puudub             | `ShmDriver` ja `LinuxShm`                                                                       |
| `proc`     | Puudub             | `ProcSpawnDriver`, `proc_spawn` ja `proc_kill`                                                   |
| `tty`      | Puudub             | `TtyDriver` ja `LinuxRawGuard`                                                                    |
| `watch`    | Puudub             | `WatchDriver`, kaustajälgimine, protsessi väljumise ootamine ja toorsed kirjeldajate ootamine    |

Vähemalt üks `uring` või `poll` on kohustuslik, muidu Linuxi sihtmärgi kompileerimine ebaõnnestub. Kui `fs` ja `tcp` on mõlemad sisse lülitatud, `LinuxDriver` implementeerib lisaks `SendFileDriver`-i: `io_uring` kasutab toruvaru `splice`-i, `epoll` kasutab `sendfile`-i.

## Failide paigutus

Käesolev crate hoiab ainult tagakoodi valikut ja portatiivse käsitluskihi, mõlema sündmussõlme implementatsioon asub vastavates tagakoodi cratetes.

- `src/lib.rs`: moodulite korraldus, funktsioonide lukustus ja crate juureka avalikud eksportid.
- `src/tune.rs`: P/E tuumatüübid ja energiatõhususeliste tuumade nimekiri, cgroup CPU kvoot, madala võimsuse olek ja NUMA lokaalse sidumise tuvastamine.
- `src/select/mod.rs`: `LinuxBackend` valik, ühekordne tuvastamine, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` ja iga käsitluse enumi lepingu edastamine.
- `src/select/net.rs`: Kahele tagakoodile ühised `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` ning `LinuxSock` `AsKtlsFd` võtme paigaldamine.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Edastavad iga juhtimise lepingu jooksvale tagakoodile, kas `io_uring` või `epoll`.
- Topoloogia, kellaajastus, signaalimootor, massilised kaustascanid, protsessi päritolu, jagatud mälu, failijälgimine ja kärje TLS on implementeeritud hio_linux_sys-is, crate juur eksportib ainult `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` ja kTLS liidese.
- `io_uring` lõpetusbaasne implementatsioon (kärje ABI, rõngad, tühistamine, ärkamine, soketid, bufferirõngad ja faili primaadid) asub [hio_uring](https://docs.rs/hio_uring).
- `epoll` valmisolekubaasne implementatsioon asub [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: lõbudevaheline ärkustamine, asünkroonne tühioperatsioon ja aegumise puferduse tagastamise demonstratsioon.

## Kasutamine ja liidesed

Järgmine täielikult tööandav näidis vastab `examples/wake_cancel.rs`-le:

```rust
//! Ühel Linuxi sündmussõlmel segasündmus, asünkroonsed tühjaoperatsioonid ja aegumisega bufferi tagastamine.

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

  /// Demo käivitamine.
  pub fn run() -> io::Result<()> {
    // Toorsed tühjaoperatsioonid ja aegumisslotted on ainult lõpetusbaasne tagakoodis.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Tavapärane süsteemilõim ei omada rõnga, seega saab ainult tõsta sündmusarvestit.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asünkroonsed tühjaoperatsioonid läbivad sama sündmussõlme.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Aegumine hoiab buffert elus, aegumisel tagastatakse muutmata.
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

### Tagakoodi valik

- `LinuxBackend::Auto` vaikimisi automaatne tuvastamine: keskkonnamuutuja `HIO_LINUX_BACKEND` esmalt, seejärel `/proc/sys/kernel/io_uring_disabled` lugemine, lõpuks üks tegelik `io_uring_setup` kontroll; edukalt loodud rõngas kasutatakse otse, lisatuvastusrõnga ei looda.
- `HIO_LINUX_BACKEND` aktsepteerib `auto`, `uring`, `io_uring`, `epoll` ja `poll`, muud väärtused tagastavad `InvalidInput`.
- `LinuxDriver::with_backend` saab selgesõnaliselt sunnitada tagakoodi; mittekompileeritud tagakoodi nõudmine tagastab `Unsupported`.
- `LinuxDriver::backend` tagastab tegelikult kasutatud `IoUring` või `Epoll`.
- `LinuxPlatform::new_driver` on võrdne `LinuxDriver::new`-ga, kasutab automaatset režiimi.

### Põhjajuht ja tuumadevaheline ärkustamine

- `LinuxPlatform` rakendab `Platform`-i, loodud `new_driver` kaudu käesolevale niidile sidutud `Rc<LinuxDriver>` ja lõbudevaheliselt edasiandmatav `LinuxWake`.
- `LinuxDriver` implementeerib `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) ja pakub `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` ning olekuobservatsiooni meetodeid (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). `epoll` tagakoodil puudub toorsed rõnga slotted, need observatsioonimeetodid tagastavad nulli või `false`, saatmismeetodid tagastavad `Unsupported`.
- `LinuxWake` implementeerib `RemoteWake`, `wake` on tavapäraste lõimede kasutamiseks, `wake_from_core` eelistab sõnumrõnga otseset saatmist, kui kutsuv lõim omab juhtimist ja mõlemad on `io_uring`, muul juhul taandub `eventfd`-ile.
- `op_code` palgastab sisemiste proovide kasutatavad `io_uring` operatsioonikoodide konstandid.

### Topoloogia tuvastamine ja kell

- `LinuxTopo` rakendab `Topology`-d, lugedes süsteemi CPU, NUMA sõlmed, ületuuma rühmad ja cpuset/cgroup piirangud ning pakkudes tuuma afiinsuse sidumist.
- `LinuxClock` rakendab `Clock`-i, `mono_now_ns` tagastab monotoonse nanosekundiajandese.
- `platform::IS_NATIVE` märgib, kas kehtiv kompileerimine on suunatud Linuxi platvormile.

### Üldised soketid ja fikseeritud failitabel

Nõuab `net` funktsiooni lubamist.

- `UnboundSock` mahutab veel konkreetsele sündmussõlmele mittesidumata alumise soketi kirjeldaja (implementeerib `AsRawFd` ja `AsFd`, `domain` / `sock_type` kuvab protokolliperekonda ja tüüpi), saab `sock_adopt` kaudu migrerida sihttuumale.
- `LinuxSock` koosneb `io_uring` või `epoll` variandist, pakub `raw_fd`, `domain`, `sock_type` ja `detach_fd`; `io_uring` variantil on ka fikseeritud failislotti indeks `fixed_idx`, mis omavillumuse lõppedes automaatselt tühistab slotti ja sulgeb kirjeldaja.
- `LinuxBufPool` ja `LinuxManagedBuf` pakuvad lehevaru haldatud vastuvõtubuffereid, observeeritakse `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; `io_uring` variantil on ka `pbuf_active`, `enobuf_cnt` ja otsene `alloc`, `epoll` variant rendib vajadusel kärje baidinõude abil.
- `LinuxDriver` mõlemad tagakoodid implementeerivad `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, vaikimisi `sock_drop`); fikseeritud failitabeli observatsioon (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) tagastab `epoll`-il nulli.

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

- Kui `fs` omadus on sisse lülitatud, eksportitakse `LinuxFile` (`raw_fd` ja `AsRawFd`), `LinuxDriver` implementeerib `FsDriver`-i, `Cap::direct_io` tõene, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring`-il `SyncMode::Data` ja `SyncMode::Barrier` läbivad `IORING_FSYNC_DATASYNC`-i, `epoll`-il vastavalt `fdatasync`, `SyncMode::Full` läbib `fsync`-i), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, vaikimisi `file_drop`, ning `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Kui `fs` ja `tcp` on mõlemad sisse lülitatud, `LinuxDriver` implementeerib `SendFileDriver::send_file_raw`-i: `io_uring` vahendab tuuma sees paaris torusid ja kasutab `splice`-i asünkroonseks failivahemiku liikmiseks voo soketi, `epoll` kasutab `sendfile(2)`-t sama nullkope saatmise jaoks.
- `io_uring` toetab fikseeritud buffereid: `register_buf_li` registreerib `IoSliceRaw` nimekirjaga `IORING_REGISTER_BUFFERS`-i, `file_read_fixed_at` ja `file_write_fixed_at` läbivad slotti indeksiga `READ_FIXED` / `WRITE_FIXED`-i, säästes iga edastuse leheküljelukustumise kulud; `unregister_buf_li` tühistab, juhtimise lõppemisel registreerimine ka automaatselt tühistatakse enne rõnga sulgemist.
- `register_buf_li` on `unsafe` meetod: registreerimise ajal bufferi aadress ja pikkus peavad jääma kehtivaks, neid ei tohi vabastada ega ümber jagada. `epoll` tagakoodil puudub fikseeritud bufferitabel, registreerimine tagastab `Unsupported`, tühistamine on tühjaoperatsioon.

### Mitte-Linuxi ristkompilatsioon

Mittelinuxsi sihtmärgil ei eksportita juhtimise, võrgu ega faili tüüpe, crate peal on tühi, tagades ülemise tööala platvormiülese kompileerimise ja kontrolli macOS, Windows jne keskkondades.
