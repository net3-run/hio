# hio_epoll

hio veikimo Linux paruoštumo backendas. Su vienu `epoll` deskryptoriuku nešioja vieno procesoriaus branduolio įvykių ciklą, teikia tarpinių gijų budinimą, topologiją ir laiką, skabinių paruoštumo valdymą, TCP, UDP, Unix srities skabinius, failų operacijas, signalų stebėjimą ir `sendfile` siuntimą.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) galima naudoti tiesiogiai šiam crate, o automatinėje režime, kai branduolys nepalaiko `io_uring` (pvz., žemiau 5.1) arba konteinerio teisės ribotos, galima pereiti į šį crate. Abu dalinasi tais pačiais viešais tipais ir [hio_trait](https://docs.rs/hio_trait) vairuotojo sandara, aukštesnės pakopos protokolams nereikia žinoti, kuris backendas naudojamas.

`epoll` negveda įprastus failus – su disku susiję paskvimai pavedami bendrojo disko baseino gijoms, kurios paleidžiamos pagal poreikį, o baigimo įvykiai su budinimu grįžta į įvykių ciklą.

## Pagrindinės savybės

- Vieno deskryptoriaus įvykių ciklas: `epoll_create1` sukuria ciklą, `epoll_pwait2` su nanosekundių laiko limitu renka paruoštus (senesniame branduolyje perjungama į suapvalinto iki milisekundės `epoll_wait`), viename rate daugiausia 128 įvykiai, po neaktyvios atkaimos išlaikomi 32 slotai.
- Kraštinių sužadinimas: skabinį perimant vienkartinai registruojama `EPOLLIN | EPOLLET | EPOLLRDHUP` skaitymo domas, skaitymo pusės kraštinė praneša tik apie tikrą būsena perėjimą; `HIO_EPOLL_ET=0` ciklo kūrimo metu leidžia pereiti prie lygio sužadinimo. `EPOLLOUT` lieka lygio sužadinimas ir įrengiamas tik tada, kai rašytojai palaukia, kad beveik visada tikra rašomo būsena neužkristų ciklo miegui. Kiekvienam skabiniam fiksuojamas branduolyje registruotas domo variantas, `EPOLL_CTL_MOD` siunčiama tik pasikeitus variantui; pakeitimo klaida išvalo kešinio paruoštumo bitus ir klaidą perduoda sekančiam laukimui, niekada nelaikoma paruoštumu.
- Skaitymo paruoštumo kešo vartojimas: kai skaitymas trumpesnis už buferio talpą, tai įrodo, kad skabinis ištuštintas – iš karto išvalomi `RD_READY` / `RD_ASSUMED`, kitas priėmimas sustoja prie `epoll_pwait2`; perskaitytą visą langą kešo bitai išlaikomi – kraštinio sužadinimo branduolys to paties skaitymo būsenos nebepraneša, kešo bitai leidžia kitą priėmimą tiesiai į branduolį, nebesustojant. Nulinis rezultatas (kaimynas uždaro skaitymo pusę) taip pat išlaiko kešo bitus, vėlesni skaitymai toliau tiesiog grąžina 0. Modulio dokumente nurodyta ši „ištuštinti iki `EAGAIN` arba išlaikyti pilną langą" invarianta.
- Paruoštumo kešas ir kartos patikra: rankena apgaubia bendro variklio [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock`, tiesiogiai laiko `Rc<SockReady>`, karštojo kelio skaitymas kešo bitų, neperima vairuotojo ir neieško lentelės; `SockReadyTable` kiekvienam slotui patikrina `ReadyKey` kartą, vėluojantys branduolio įvykiai nepasiekia nei išlaisvintų, nei perpanaudo slotų.
- Pusutvarimas ir pasenusių klaidų izoliacija: `EPOLLRDHUP` registruojamas kaip `RD_EOF`, reiškia tik tai, kad kaimynas uždėjo rašymo pusę, rašymo laukėjų nebudi; susidūrus su `WouldBlock`, išvalomi kešo bitai ir pasenęs `RD_ERR`, vis dar esančias klaidas praneša sekanči `EPOLLERR`.
- Signalų nesigiminimas: `send` kelias vieningai su `MSG_NOSIGNAL`, kaimyno resetas grąžinamas kaip klaida, `SIGPIPE` nesigamina.
- Skabinių aktyvus ciklinis tikrinimas: kai `DriverCfg.net_busy_poll_us` nėra nulis, perimti skabiniai (įskaitant `sock_from_std_tcp` / `sock_from_std_udp`) vieną kartą nustato `SO_BUSY_POLL` ir pagal skambinančios gijos esamą branduolį nustato `SO_INCOMING_CPU`, kad tinklo stakas laiko skabinio gavimo minkštuosius pertraukimus tame pačiame branduolyje. Kai branduolys nepalaiko arba atmeta kurį nors variantą, išlieka numatyta pertraukimų kelias, perėmimas vis tiek sėkmingas.
- Tarpinių gijų budinimas: `EpollWake` sudarytas iš `eventfd` ir bendro `AwakeFlag`. Tikslinis ciklas veikiant tik statomas žymuo, prieš miegą rašomas skaitliuoklis; budinimas uždarame cikle – tuščias veiksmas.
- Švarus rate nulis perimamų: signalų pasiruošimo būsena kešuojama `EpollDriver`, neklausant visą ratą praleidžia signalų būsenos perėmimą; keturios gijos lokalios vėluojamo atkaimo eilės pirmiausia tikrina ar tuščios – tuščias rate netaiso silpną nuorodą ir neperima eilės.
- Kartų slotų lentelės panaudojimas: katalogų, procesų ir žemos deskryptoriaus stebėjimo bei mount stebėjimo slotus adminstruoja [hio_slab](https://docs.rs/hio_slab) `GenSlab`, pagal indeksą ir kartą O(1) identifikavimas, vėluojantys branduolio įvykiai nepasiekia nei išlaisvintų, nei perpanaudo slotų.
- Bendro pagrindo panaudojimas: [hio_posix](https://docs.rs/hio_posix) teikia failų gijų baseiną ir skabinių pagalbininkus, [hio_linux_sys](https://docs.rs/hio_linux_sys) teikia topologiją, laiką, signalų variklį, masinę katalogų skenavimą, proceso atsimainymą, bendrą atmintį, failų stebėjimą ir žemos deskryptoriaus ciklinį tikrinimą – abu Linux backendai dalinasi ta pačia implementacija.
- Branduolyje nulio kopijavimo: įjungus ir `fs`, ir `tcp` realizuojamas `SendFileDriver`, per `libc::sendfile` failo intervalas perkeliamas į srauto skabinį, vieną kartą daugiausia 1 MiB, užpildžius siųsto buferį sustojama rašomo paruoštume ir siuntimas tęsiamas.
- Sincroninis destruktorius: `EpollSock` `Drop` skambinančiojoje gijoje atšaukimui saugiai panaikina domą, grąžina slotą, uždaro deskryptorių ir budina palaukiančius uždavinius; `EpollFile` per `Rc<OwnedFd>` dalijasi deskryptoriumi, vykdomos operacijos kiekviena laiko kopiją, paskutinis turėtojas uždaro. Viršutinis sluoksnis per numatytus `sock_drop` / `file_drop` tiesiog numeta rankenas, atleidimo metu užduočių nesiunčia.
- Ortogonaliai funkcijų pjūviai: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` – kiekvienas atskirai valdomas, atitinkami pirminiai vienetai įtraukiami pagal poreikį; ne Linux tikslai vis tiek kompiliuojami.

## Savybių valdymas

| Savybės pavadinimas | Įjungiami kartu | Naujos galimybės |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Numatyta tuščia savybė | Nėra | `EpollPlatform`, `EpollDriver`, `EpollWake` |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, skirties parengimo būsena bei `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | `TcpDriver` įgyvendinimas, vektorinis siuntimas/gavimas, valdomas paketo gavimas su adaptyviu dydžio klasės bloku                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | `UdpDriver` įgyvendinimas, 64 paketų partinis siuntimas/gavimas, ECN siuntimas/gavimas ir segmentuotas siuntimas                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | `UdsDriver` įgyvendinimas, kelio ir abstrakaus pavadinimo erdvės skirtys                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, bendrinamas [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) variklis                              |
| `ktls`     | `hio_linux_sys/ktls` | Atidarius kartu su `tcp`, `EpollSock` įgyvendina `AsKtlsFd`: `ktls_supported` praneša tyrinėjimo rezultatą, `install_ktls` per `install_ktls_stream` įrengia siuntimo/gavimo raktus |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, signalo rankena – hio_linux_sys `LinuxSignal`                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` ir `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` ir `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` ir `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, katalogų stebėjimas, proceso baigies laukimas, pirminių aprašiklių laukimas ir montavimo lentelės stebėjimas `EpollMountWatch`            |

Įjungus ir `fs`, ir `tcp`, `EpollDriver` papildomai realizuoja `SendFileDriver`.

## Failų išdėstymas

- `src/lib.rs`: modulių organizavimas, savybių valdymas ir crate šaknies viešieji eksportai.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` įvykių ciklas, bendrinama pasirengimo būsena `ReactorInner`, pagalbinis ištuštinimas ir `hio_slab::DeferQueue` vėlinimo eilė (rašymo interesų pokyčiai, skirties/stebėjimo išleidimas).
- `src/wake.rs`: iš `eventfd` ir `AwakeFlag` sudarytas `EpollWake`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` realizacija, `NetDriver` / `NetStdDriver` perdavimas bendram varikliui, bei skaitymo paruoštumo kešo vartojimas (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` perdavimas ir `StreamVecHost` `MSG_NOSIGNAL` iškalauskimas siuntimui.
- `src/udp.rs`: `UdpDriver` perdavimas ir `UdpBatchHost` paketu po paketo atkrentimas.
- `src/uds.rs`: `UdsDriver` perdavimas; kelias ir abstraktinė erdvė koduojamos bendro variklio.
- `src/fs.rs`: nepermatoma `EpollFile` rankena, `FsBlockHost` prisiuntimas ir `FsDriver` perdavimas; bendrosios operacijos teikiamos per `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, išsklaidyto ir suvesto skaitymo-rasio, intervalo raktų, nuorodų ir laiko žymenų.
- `src/fs_bulk.rs`: hio_linux_sys masinį katalogų skenavimą ir disko informacijos užklausas perduoda disko baseinui vykdyti.
- `src/signal.rs`: `SignalDriver`, prijungtas prie hio_linux_sys proceso lygio signalų registro.
- `src/watch.rs`: `WatchDriver` ir `GenSlab` pagrindu grindta žetonų slotų lentelė; katalogai, proceso baigimas ir žemos deskryptoriaus laukimas.
- `src/mount.rs`: mount lentelės stebėjimas `EpollMountWatch` ir `GenSlab` pagrindu grindta laukimo slotų lentelė.
- `src/proc.rs`: `ProcSpawnDriver`, prijungtas prie hio_linux_sys proceso atsimainymo realizacijos.
- `src/shm.rs`: `ShmDriver` ir `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, failo intervalą perkeliantį per `libc::sendfile`.
- `src/net_ext.rs`: `NetExtDriver` skabinių derinimas ir nativinių rankenų eksportas.
- `src/uds_pass.rs`: daugelio deskryptorių perdavimas, `MAX_PASS_FD` ir siuntimo-gavimo pagalbininkai – iš bendro variklio.
- `src/tty.rs`: terminalo žemos režimo ir dydžių skaitymas-rašymas.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` ir `epoll.rs` apima pasirengimo vartijimą, lizdų lentelę ir vėlinimo eilę; integruotieji testai yra `tests/` šaknyje.
- Topologija ir laikas teikiami per hio_linux_sys, šis crate jų neatkartotai neeksportuoja.

## Naudojimas ir sąsaja

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Kitos gijos gali kopijuoti EpollWake ir paskambinti wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Pagrindinis vairuotojas ir tarpinių gijų budinimas

- `EpollPlatform` realizuoja `Platform`: `probe_topo` grąžina hio_linux_sys `LinuxTopo`, `new_driver` sukuria prie dabartinės gijos prisiuntą `Rc<EpollDriver>` ir tarp gijų kopijuojamą `EpollWake`. `EpollDriver::new` – privataus, kūrimas vykdomas tik per šį įėjimą.
- `EpollDriver` realizuoja `IoDriver`: `flush_submit` (paruoštumo modelyje nėra pateikimo eilės, grąžina šiame rate užrakintų signalų pateikimų skaičių), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (grąžina `epoll` deskryptorių) ir `local_wake`.
- `EpollDriver::cfg()` grąžina kūrimo metu nustatytą `DriverCfg`; `register_aux_drain` registruoja silpnos nuorodos pagalbinį ištuštinimo kabliuką; įjungus `fs`, `fs_pool_started` ir `fs_pool` atitinkamai praneša apie ir paleidžia šio ciklo disko baseiną.
- `EpollWake` realizuoja `RemoteWake`, `wake` galima paskambinti iš bet kurios gijos. Rankeną sukuria `new_driver`, kopijuoja dalinasi tuo pačiu `eventfd`; po ciklo uždarymo paskambinimas tampa tuščiu veiksmu.
- `hio_posix::aux::AuxDrain::drain` grąžina šiame rate apdorotų įrašų skaičių. `submit_wait` prieš miegą ir po grįžimo vieną kartą ištuština registruotas šaltinius, branduolinės gijos įrašyti įrašai laukti laiko valdiklio nepadeda.

### Topologija ir laikas

- hio_linux_sys `LinuxTopo` realizuoja `Topology`, skaito leistinas loginius procesorius ir teikia `pin_current` bei `pin_verify` branduoliui prisiūmimui.
- hio_linux_sys `LinuxClock` realizuoja `Clock`, `now_ns` skaito monotoninį laikrodį; `mono_now_ns` grąžina to paties laiko ženklo nanosekundių reikšmę.
- `platform::IS_NATIVE` nurodo, ar esama kompiliacija skirta Linux platformai.

### Skabiniai ir buferiai

Reikia įjungti `net` savybę.

- `UnboundSock` apgaubia deskryptorių, dar neprijungtą prie kurio nors ciklo, realizuoja `AsRawFd` ir `AsFd`, galima `domain` bei `sock_type` peržiūrėti protokolo šeimą ir tipą, bei pervertinamai perkelti į tikslinį branduolį.
- `EpollSock` – skabinis, jau perimtas ciklo, teikia `raw_fd`, `domain`, `sock_type` ir `AsRawFd`. Šis tipas negali pereiti tarp gijų; po uždarymo `raw_fd` grąžina `-1`.
- `EpollBufPool` ir `EpollManagedBuf` – atitinkamai [hio_buf](https://docs.rs/hio_buf) `ManagedBufPool` ir `ManagedBuf` tipų pseudonimai, su kitais backendais dalinasi ta pačia realizacija.
- `EpollDriver` realizuoja `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` ir numatytą `sock_drop`; taip pat realizuoja `NetStdDriver`, teikiantį `sock_from_std_tcp` ir `sock_from_std_udp`.
- Nauji deskryptoriai vieningai nustatomi neblokuojantys su `FD_CLOEXEC`, pagal `SockCfg` taikomi adreso panaudojimas, siuntimo-gavimo buferiai ir `IPV6_V6ONLY` bei kiti variantai.

### TCP ir failų siuntimas

Reikia įjungti `tcp` savybę.

- `EpollDriver` realizuoja `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ir `tcp_shutdown`.
- `tcp_connect_with` pirmiausia užbaigia įprastą sujungimą, tada siunčia pirmąjį paketą; asinhroninis sujungimas naudoja rašomo paruoštumą kaip signalą, o `SO_ERROR` atskiria sėkmę nuo atmetimo.
- `tcp_recv_managed` priima tik branduolio perduotą skaitymo paruoštumą, pagal kiekvieno skabinio 3 bitų adaptatyvų dydžio klasę (K1/K2/K4/K16/K64, pradinė K4) nuomoja baseino blokelius: perskaityti visą bloką – pakelti klasę, iš eilės trumpi skaitymai – sumažinti, `EAGAIN` – išlaikyti klasę. Karštas kelias nebekvietė `FIONREAD` ir nebelemia patikrinti senų kraštinių `MSG_PEEK`; `FIONREAD` palikta tik kaip viešas `NetExtDriver::sock_fionread` galimybių užklausos sąsajas.
- Vektorius gavimas naudoja `readv`, vektorius siuntimas – `sendmsg` su `MSG_NOSIGNAL`, iki 16 `iovec` paliekama ant stakano, daugiau perkeliamą ant krūvos ir ribojama `UIO_MAXIOV`. `tcp_send_zc` `epoll` neturi nulio kopijavimo kelio, veikia kaip `tcp_send`.
- Įjungus ir `fs`, ir `tcp`, `SendFileDriver::send_file_raw` perkelia failo intervalą per `sendfile`; poslinkis, viršijantis `i64` išreiškiamą diapazoną, grąžina klaidą, ilgis pertrunamas pagal likusį išreiškiamą intervalą, nulio ilgio prašymas tiesiog grąžinamas.
- Atidarius `ktls`, `EpollSock` `AsKtlsFd` įgyvendinimas per `ktls_supported` praneša `probe_kernel_tls` kešo rezultatą, `install_ktls` per `install_ktls_stream` atmetus ne srautines raskenas įrengia siuntimo/gavimo raktus; neatidarius šios funkcijos `AsKtlsFd` yra tuščias įgyvendinimas, gebėjimo bitas – neteisingas.

### UDP perdavimas

Reikia įjungti `udp` savybę.

- `EpollDriver` įgyvendina `UdpDriver`: sinchroninė konfigūracija `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asinchroninis siuntimas/gavimas `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; neblokuojantis greitas kelias `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Vieno rinkmens riba – 64 datagramos. Rinkmeninis siuntimas ir gavimas pirmiausia visą rinkmeną apdorotų vienu `recvmmsg` ar `sendmmsg`; kai branduolys to nepalaiko, perjungama į paketu po paketo `recvmsg` ir `sendmsg`.
- `set_gro` nustato `UDP_GRO`; `gso_max_seg` vienu bandymo nustatymu ištiriamina `UDP_SEGMENT` palaikymą, pagal adreso šeimą grąžina duomenų ribą (IPv4 65507, IPv6 65487), bandymo ar atstatymo klaidos – grąžinamas 1; `udp_send_gso` daugiausia 64 segmentus sujungia į vieną `UDP_SEGMENT` `sendmsg`.
- Prijungto skabinio tikslinio adreso patikrinama per perėmimo ir `udp_connect` kešuojamą kaimyną, rinkmeninis siuntimas kiekvieno rinkmens neieško `getpeername`; nesutampant tiksliniam adresui atmetamas pagal `EISCONN`.

### Unix srities skabiniai

Reikia įjungti `uds` savybę.

- `EpollDriver` realizuoja `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ir `uds_shutdown`, palaiko failų sistemos kelius ir abstraktų pavadinimą, kurio pirmasis baitas – NUL.
- `uds_bind` susidūrus su `EADDRINUSE` pirmiausia tikrina kelią; tik tai, kas dar skabinis failas ir senas atmetimo įrašas, šalinamas ir bandymas kartojamas, aktyvūs klausytojai ir įprasti failai lieka nepaliesti.

### Failų operacijos

Reikia įjungti `fs` savybę.

- `EpollFile` teikia `raw_fd`, `AsRawFd` ir `Debug`. Po uždarymo `raw_fd` grąžina `-1`.
- `EpollDriver` realizuoja `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, numatytą `file_drop`, bei `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` palaiko `O_DIRECT` ir kešo uždarymo įsakymą; posietis skaitymas ir rašymas naudoja `pread` ir `pwrite`, bendro failo žymeklio nenenumo; `file_sync` `SyncMode::Data` ir `Barrier` eina `fdatasync` keliu, `Full` – `fsync` keliu.
- `EpollDriver` realizuoja `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` ir `fs_set_time`.

### Signalai

Reikia įjungti `signal` savybę.

- `EpollDriver` realizuoja `SignalDriver`, `Cap::signal` – `POSIX_SUPPORTED`, teikia `signal_open`, `signal_next` ir `signal_close`; signalų rankena yra `hio_linux_sys::signal::LinuxSignal`, su `io_uring` backendu dalinasi ta pačia proceso lygio signalų registracija ir apdorojimu.
- Pasiruošimo būsena kešuojama vairuotojelyje, `signal_open` nustato tiesą, `signal_close` ir ciklo uždarymas atnaujina pagal tikrąją būseną; neklausant rate signalų būsenos neperima.

### Tarpplatinis suradimas

Ne-Linux tiksluose crate kūnas tuščias, vairuotojų, tinklo, failų ir signalų tipų nėra. Viršutinis darbastalys galimi macOS, Windows ir kt. aplinkose atlikti tarpplatinį kompiliavimą ir patikrinimą.
