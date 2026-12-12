# hio_epoll

hio izpildes laika Linux gatavības tipa aizmugure. Tā izmanto vienu `epoll` deskriptoru, lai nes vienkodola notikumu ciklu, piedāvājot starpdaļītāja modināšanu, topoloģiju un pulksteni, ligzdu gatavības pārvaldību, TCP, UDP, Unix domēna ligzdas, failu darbības, signālu novērošanu un `sendfile` nosūtīšanu.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) var tieši izmantot šo crate, kā arī automātiskajā režīmā, ja kodols neatbalsta `io_uring` (piem., versija zemāka par 5.1) vai konteineru tiesības ir ierobežotas, atgriezties uz šo crate. Abi dalās ar vienu un to pašu publisko tipu kopu un [hio_trait](https://docs.rs/hio_trait) virzītāja līgumu, augšējā slāņa protokoliem nav jāatpazīst faktiskā aizmugure.

`epoll` nevar virzīt parastus failus, disku izsaukumus uztver pa pieprasījumu uzsākts koplietotais diska baseina daļītājs, pabeigšanas notikumi kopā ar modinājumu atgriežas notikumu ciklā.

## Galvenās īpašības

- Viena deskriptora notikumu cikls: `epoll_create1` izveido ciklu, `epoll_pwait2` ar nanosekunžu laika limitu apkopo gatavību (vecāki kodoli atkāpjas uz augšup noapaļotu milisekunžu `epoll_wait`), vienā kārtā maksimāli 128 notikumi, pēc brīvā laika atgūšanas saglabāti 32 sloti.
- Malas aktivizēšana: ligzdas pieņemšanas laikā reģistrē vienreiz `EPOLLIN | EPOLLET | EPOLLRDHUP` lasīšanas interesi, lasīšanas mala ziņo tikai par patiesām stāvokļa pārejām; `HIO_EPOLL_ET=0` ļauj cikla izveides laikā atkāpties uz līmeņa aktivizēšanu. `EPOLLOUT` paliek līmeņa aktivizēts un tiek ierīkots tikai tad, kad rakotājs ir apstājies, lai gandrīz vienmēr patiesais rakstāmais stāvoklis neļautu ciklam iet gulēt. Katrai ligzdai tiek reģistrēts kodolā reģistrētais interešu modelis, un `EPOLL_CTL_MOD` tiek nosūtīts tikai tad, ja modelis mainās; izmaiņu kļūda notīra kešatmiņas gatavības bitus un nodod kļūdu nākamajai gaidīšanai, nekad netiek uzskatīts par gatavību.
- Lasīšanas puses gatavības kešatmiņas vārti: ja viena lasīšana ir īsāka par bufera kapacitāti, tas pierāda, ka ligzda ir iztukšota, tūlīt notīra `RD_READY` / `RD_ASSUMED`, nākamā saņemšana apstājas `epoll_pwait2`; lasīšana pilnā logā saglabā kešatmiņas bitus, malas aktivizēts kodols vairs neziņo par to pašu lasāmo stāvokli, kešatmiņas bits ļauj nākamajai saņemšanai tieši iet kodolā, nevis pastāvīgi apstāties. Nulles bītes rezultāts (otra pusē pusāslaužts) saglabā kešatmiņas bitus, sekojošās lasīšanas turpina tieši atgriezt 0. Moduļa dokumentācija norāda šo "iztukšošanai līdz `EAGAIN` vai pilna loga saglabāšana" invarianti.
- Gatavības kešatmiņa un paaudzes validācija: rokas apšauj koplietojamā motora [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock`, tieši tur `Rc<SockReady>`, karstajā ceļā lasa kešatmiņas bitus, neaizņemas virzītājs ne arī neapskata tabulu; `SockReadyTable` katram slotam validē `ReadyKey` paaudzi, vēlīgie kodola notikumi neuztver atbrīvotus vai pārlietotus slotus.
- Pusāslaužts un novecojušu kļūdu izolācija: `EPOLLRDHUP` tiek reģistrēts kā `RD_EOF`, kas norāda tikai, ka otrā pusē ir aizslēgusi rakstīšanas pusi, nemodina rakstīšanas gaidītājus; sastopot `WouldBlock`, notīra kešatmiņas bitus un novecojušo `RD_ERR`, joprojām esošās kļūdas ziņo nākamais `EPOLLERR`.
- Bez signālu nosūtīšanas: `send` ceļi vienmēr nes `MSG_NOSIGNAL`, otrās puses reset atgriežas kā kļūda, nerodot `SIGPIPE`.
- Ligzdu aktīvā novērošana: ja `DriverCfg.net_busy_poll_us` nav nulle, pieņemtajām ligzdam (arī `sock_from_std_tcp` / `sock_from_std_udp`) vienreiz tiek iestatīts `SO_BUSY_POLL`, un atbilstoši izsaukuma daļītāja pašreizējam kodolam iestatīts `SO_INCOMING_CPU`, lai tīkla stacks šīs ligzdas saņemšanas soft interrupts paliktu tajā pašā kodolā. Ja kodols neatbalsta vai noraida kādu no opcijām, paliek noklusējuma pārtraukumu ceļš, pieņemšana joprojām ir veiksmīga.
- Starpdaļītāja modināšana: `EpollWake` sastāv no `eventfd` un koplietotā `AwakeFlag`. Mērķa cikla darbības laikā tiek tikai iestatīts karogs, rakstītājs raksta skaitītāju tikai tad, kad mērķis ir gandrīz iet gulēt; cikla aizslēgšanas pēc modināšana ir tukša operācija.
- Tīras kārtas nulles aizņēmums: signālu aprīkojuma stāvoklis kešatmiņā uz `EpollDriver`, ja nav monitoru, visa kārta izlaiž signālu stāvokļa aizņēmumu; četri daļītāja lokālie aizkavētās atbrīvošanas rindu vispirms pārbauda tukšumu, tukša kārta neveic vājas atsauces degradāciju ne neaizņemas rindu aizņēmumu.
- Paaudžu slotu tabulas atkārtota izmantošana: kataloga / procesa / izejošo deskriptoru monitoru un piekļūdes monitoru sloti tiek uzturēti [hio_slab](https://docs.rs/hio_slab) `GenSlab` pa indeksa un paaudzes O(1) pozicionēšanu, vēlīgie kodola notikumi neuztver atbrīvotus vai pārlietotus slotus.
- Koplietoto pamatdaļu atkārtota izmantošana: [hio_posix](https://docs.rs/hio_posix) piedāvā failu baseinu un ligzdu palīgus, [hio_linux_sys](https://docs.rs/hio_linux_sys) piedāvā topoloģiju, pulksteni, signālu motoru, sērijas kataloga skenēšanu, procesa atvasināšanu, koplietoto atmiņu, failu monitoru un izejošo deskriptoru novērošanu, divi Linux aizmugures dalās ar vienu un to pašu implementāciju.
- Nulles kopēt kodolā: vienlaicīgi ieslēdzot `fs` un `tcp`, tiek implementēts `SendFileDriver`, caur `libc::sendfile` faila intervāls tiek ievietots plūsmas ligzdā, vienā reizē maksimāli 1 MiB, nosūtīšanas bufera pilnībā apstājas uz rakstāmās gatavības, lai turpinātu.
- Sinhrona iznīcināšana: `EpollSock` `Drop` izsaukuma daļītājā droši atceļ reģistrāciju, atgriež slotu, aizslēdz deskriptoru un modina apstātos uzdevumus; `EpollFile` ar `Rc<OwnedFd>` koplieto deskriptoru, ceļa uzdevumi tur kopijas, pēdējais turētājs aizslēdz. Augšējais slānis ar noklusējuma `sock_drop` / `file_drop` tieši izmet rokas, atbrīvošana neizsūta uzdevumus.
- Ortonālas īpašības šķēles: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` — katra ar saviem vārtiem, atbilstoši nepieciešamībai ieviešot attiecīgos primitīvus; ne-Linux mērķi joprojām ir kompilējami.

## Īpašību slāgi

| Īpašības nosaukums     | Vienaiz ieslēgtais | Jaunās spējas |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Noklusētā tukša īpašība | Nav       | `EpollPlatform`, `EpollDriver`, `EpollWake` |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, ligzdas gatavības stāvoklis un `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | `TcpDriver` realizācija, vektoru sūtīšana un saņemšana, pārvaldīta pakšu saņemšana ar bloku īri pēc pielāgojamām izmēra klasēm                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | `UdpDriver` realizācija, 64 pakšu sērijveida sūtīšana/saņemšana, ECN sūtīšana/saņemšana un segmentēta sūtīšana                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | `UdsDriver` realizācija, ceļa un abstraktās vārdnīcas ligzdas                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, kopīgs [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) dzinējs                              |
| `ktls`     | `hio_linux_sys/ktls` | Ja vienlaikus ieslēgts `tcp`, `EpollSock` realizē `AsKtlsFd`: `ktls_supported` ziņo par izpētes rezultātu, `install_ktls` caur `install_ktls_stream` instalē sūtīšanas/saņemšanas atslēgas |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, signālu rokturis ir hio_linux_sys `LinuxSignal`                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` un `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` un `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` un `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, direktoriju uzraudzība, procesa beigu gaidīšana, neapstrādātu aprakstītāju gaidīšana un montāžas tabulas uzraudzība `EpollMountWatch`            |

Vienlaicīgi ieslēdzot `fs` un `tcp`, `EpollDriver` papildus implementē `SendFileDriver`.

## Failu izkārtojums

- `src/lib.rs`: moduļu organizācija, īpašību slāgi un crate saknes publiskā eksportēšana.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` notikumu cikls, kopīgs gatavības stāvoklis `ReactorInner`, palīgiztukšošana un `hio_slab::DeferQueue` atliktā rinda (rakstīšanas interešu izmaiņas, ligzdu/lausas atbrīvošana).
- `src/wake.rs`: `EpollWake`, kas sastāv no `eventfd` un `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` implementācija, `NetDriver` / `NetStdDriver` pārsūtīšana uz koplietojamo motoru, kā arī lasīšanas puses gatavības kešatmiņas vārti (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` pārsūtīšana un `StreamVecHost` `MSG_NOSIGNAL` izkliedētā nosūtīšana.
- `src/udp.rs`: `UdpDriver` pārsūtīšana un `UdpBatchHost` pakše pa paksei atkāpe.
- `src/uds.rs`: `UdsDriver` pārsūtīšana; ceļš un abstraktā nosaukuma telpa tiek kodēti ar koplietojamā motora palīdzību.
- `src/fs.rs`: neaizsargāts `EpollFile` roka, `FsBlockHost` saiste un `FsDriver` pārsūtīšana; vispārīgās darbības nodrošina `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, izkliedētā/apkopotā lasīšana/rakstīšana, intervālu slēdzene, saites un laika zīmogumi.
- `src/fs_bulk.rs`: hio_linux_sys sērijas kataloga skenēšanu un datu nesēja informācijas vaicājumus nodod diska baseinam izpildīšanai.
- `src/signal.rs`: `SignalDriver`, kas savieno ar hio_linux_sys procesa līmeņa signālu reģistru.
- `src/watch.rs`: `WatchDriver` un uz `GenSlab` balstīta žetona slotu tabula; kataloga monitori, procesa iziešanas gaidīšana un izejošo deskriptoru gaidīšana.
- `src/mount.rs`: piekļūdes tabulas monitors `EpollMountWatch` un uz `GenSlab` balstīta gaidīšanas slotu tabula.
- `src/proc.rs`: `ProcSpawnDriver`, saistīts ar hio_linux_sys procesa atvasināšanas implementāciju.
- `src/shm.rs`: `ShmDriver` un `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, caur `libc::sendfile` faila intervālu pārvietošana.
- `src/net_ext.rs`: `NetExtDriver` ligzdu vadīšana un natīvās rokas eksportēšana.
- `src/uds_pass.rs`: daudzu deskriptoru pārsūtīšana, `MAX_PASS_FD` un nosūtīšanas/saņemšanas palīgus sniedz koplietotais motors.
- `src/tty.rs`: termināļa neapstrādātais režīms un izmēra lasīšana/rakstīšana.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` un `epoll.rs` aptver gatavības vārtus, sprāgu tabulu un atliktās rindas; integrācijas testus atrod `tests/` saknē.
- Topoloģiju un pulksteni sniedz hio_linux_sys, šis crate tos neatkārtoti neeksportē.

## Izmantošana un saskarne

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Citi daļītāji var klonēt EpollWake un tad izsaukt wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Pamatvirzītājs un starpdaļītāja modināšana

- `EpollPlatform` implementē `Platform`: `probe_topo` atgriež hio_linux_sys `LinuxTopo`, `new_driver` izveido saistojošo šī daļītāja `Rc<EpollDriver>` un starpdaļītāja klonējamo `EpollWake`. `EpollDriver::new` ir privāts, konstruēšana vienmērnotiek caur šo izeju.
- `EpollDriver` implementē `IoDriver`: `flush_submit` (gatavības modelī nav nosūtīšanas rindas, atgriež šajā kārtā atslēgto signālu piegādes skaitu), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (atgriež `epoll` deskriptoru) un `local_wake`.
- `EpollDriver::cfg()` atgriež konstruēšanas laikā lietoto `DriverCfg`; `register_aux_drain` reģistrē vājās atsauces palīgiztukšošanas āķi; ieslēdzot `fs`, `fs_pool_started` un `fs_pool` atbilstoši ziņo par un uzsāk šī cikla diska baseinu.
- `EpollWake` implementē `RemoteWake`, `wake` var izsaukt jebkurā daļītājā. Rokas ģenerē `new_driver`, klonas koplieto vienu un to pašu `eventfd`; cikla aizslēgšanas pēc izsaukums kļūst par tukšu operāciju.
- `hio_posix::aux::AuxDrain::drain` atgriež šajā kārtā apstrādāto ierakstu skaitu. `submit_wait` pirms miega un pēc atgriešanās katru reizi iztukšo reģistrētos avotus, kodola daļītāja ievadītie ieraksti nav jāgaida no timerim.

### Topoloģija un pulkstenis

- hio_linux_sys `LinuxTopo` implementē `Topology`, lasa atļautos lietoto loģisko CPU un piedāvā `pin_current`, `pin_verify` kodola piesaisti.
- hio_linux_sys `LinuxClock` implementē `Clock`, `now_ns` lasa monoto pulksteni; `mono_now_ns` atgriež tā paša pulkstenī nanosekunžu laika zīmogumu.
- `platform::IS_NATIVE` norāda, vai pašreizējā kompilācija ir domāta Linux platformai.

### Ligzdas un buferi

Nepieciešams ieslēgt `net` īpašību.

- `UnboundSock` apšauj vēl nesaistītu ar kādu ciklu deskriptoru, implementē `AsRawFd` un `AsFd`, ar `domain` un `sock_type` var apskatīt protokola saimi un tipu, un pārvietot pa vērtību uz mērķa kodolu.
- `EpollSock` ir cikla pieņemtā ligzda, kas sniedz `raw_fd`, `domain`, `sock_type` un `AsRawFd`. Šis tips nav pārneseams starp daļītājiem; aizslēgšanas pēc `raw_fd` atgriež `-1`.
- `EpollBufPool` un `EpollManagedBuf` ir attiecīgi [hio_buf](https://docs.rs/hio_buf) `ManagedBufPool` un `ManagedBuf` tipa aliasi, kas koplieto vienu un to pašu implementāciju ar citām aizmugurēm.
- `EpollDriver` implementē `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` un noklusējuma `sock_drop`; turpmāk implementē `NetStdDriver`, kas sniedz `sock_from_std_tcp` un `sock_from_std_udp`.
- Jauni izveidotie deskriptori vienm tiek iestatīti kā neblokējoši un ar `FD_CLOEXEC`, un pēc `SockCfg` tiek piemērotas adreses atkārtošana, nosūtīšanas/saņemšanas buferi un `IPV6_V6ONLY` u. c. opcijas.

### TCP un failu nosūtīšana

Nepieciešams ieslēgt `tcp` īpašību.

- `EpollDriver` implementē `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` un `tcp_shutdown`.
- `tcp_connect_with` vispirms pabeidz parasto savienošanu un tad nosūta pirmo paketi; asinhronā savienošanai rakstāmās gatavības signāls, un `SO_ERROR` atšķir veiksmi no atteikuma.
- `tcp_recv_managed` akceptē tikai kodola piegādāto lasīšanas gatavību, katras ligzdas 3 bitu adaptīvo izmēra klasi (K1/K2/K4/K16/K64, sākotnēji K4) rezervē baseina blokus: lasot pilnu bloku kapacitāti, kāpj vienu pakāpi, pēc nepārtrauktām īsām lasīšanasām, krist vienu pakāpi, `EAGAIN` saglabā pakāpi. Karstajā ceļā vairs neizsauc `FIONREAD` un vairs nav nepieciešams `MSG_PEEK`, lai pārbaudītu novecojušas malas; `FIONREAD` paliek tikai kā `NetExtDriver::sock_fionread` publiskais spēju vaicājuma saskarne.
- Vektoru saņemšanai lieto `readv`, vektoru nosūtīšanai `sendmsg` ar `MSG_NOSIGNAL`, līdz 16 `iovec` tiek novietoti uz kaites, to virsotne pārvietota uz kaudzi un ierobežota ar `UIO_MAXIOV`. `tcp_send_zc` `epoll` nav nulles kopēšanas ceļš, tā ir tāda pati kā `tcp_send`.
- Vienlaicīgi ieslēdzot `fs` un `tcp`, `SendFileDriver::send_file_raw` ar `sendfile` pārvieto faila intervālu; nobīde, kas pārsniedz `i64` attēlojamo diapazonu, izraisa kļūdu, garums tiek apgriezts pēc atlikušā attēlojamā diapazona, nulles garuma pieprasījums tieši atgriežas.
- Ieslēdzot `ktls`, `EpollSock` `AsKtlsFd` realizācija ar `ktls_supported` ziņo par `probe_kernel_tls` kešēto rezultātu, `install_ktls` caur `install_ktls_stream` noraidot neplūsmas rokturus, instalē sūtīšanas/saņemšanas atslēgas; neieslēdzot šo īpašību, `AsKtlsFd` ir tukša realizācija, spējas bit ir fals.

### UDP pārsūtīšana

Nepieciešams ieslēgt `udp` īpašību.

- `EpollDriver` realizē `UdpDriver`: sinhrona konfigurācija `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asinhrona sūtīšana/saņemšana `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; nebloķējošā ātrā ceļa `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Vienas sērijas augšējais limits ir 64 datapacketes. Sērijas nosūtīšana/saņemšana vispirms mēģina ar vienu `recvmmsg`, `sendmmsg` pabeigt veselu sēriju, ja kodols nav implementējis, atkāpjas uz pakši pa pakšu `recvmsg`, `sendmsg`.
- `set_gro` iestatīt `UDP_GRO`; `gso_max_seg` ar vienu izmēģinājuma iestatīšanu izpēta `UDP_SEGMENT` atbalstu, atgriež maksimālo nākslavas augšējo limitu pēc adreses saimes (IPv4 65507, IPv6 65487), izmēģinājuma kļūmes vai atiestatīšanas kļūmes gadījumā atgriež 1; `udp_send_gso` apvieno maksimāli 64 segmenkus vienā `sendmsg` ar `UDP_SEGMENT`.
- Saistītas ligzdas mērķa adrese tiek validēta pieņemšanas un `udp_connect` kešatmiņā saglabātais pretinieks, sērijas nosūtīšana neizsauc `getpeername` katru sēriju; mērķa adreses neatbilstības gadījumā joprojām tiek atteikts ar `EISCONN`.

### Unix domēna ligzdas

Nepieciešams ieslēgt `uds` īpašību.

- `EpollDriver` implementē `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` un `uds_shutdown`, atbalsta failu sistēmas ceļu un abstraktu nosaukumu, kura pirmais simbols ir NUL.
- `uds_bind` sastopot `EADDRINUSE` vispirms izpēta ceļu; tikai senie ieraksti, kas joprojām ir ligzdas faili un kur savienojums tika noraidīts, tiek dzēsti un mēģināti atkārtoti, aktīvi monitori un parastie faili paliek neskarti.

### Failu darbības

Nep

- `EpollFile` sniedz `raw_fd`, `AsRawFd` un `Debug`. Aizslēgšanas pēc `raw_fd` atgriež `-1`.
- `EpollDriver` implementē `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, noklusējuma `file_drop`, kā arī `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` atbalsta `O_DIRECT` un kešatmiņas izslēgšanas padomu; norādītas pozīcijas lasīšana/rakstīšana izmanto `pread` un `pwrite`, nepārvietojot koplietoto faila kursoru; `file_sync` `SyncMode::Data` un `Barrier` izmanto `fdatasync`, `Full` izmanto `fsync`.
- `EpollDriver` implementē `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` un `fs_set_time`.

### Signāli

Nepieciešams ieslēgt `signal` īpašību.

- `EpollDriver` implementē `SignalDriver`, `Cap::signal` ir `POSIX_SUPPORTED`, un sniedz `signal_open`, `signal_next` un `signal_close`; signālu roka ir `hio_linux_sys::signal::LinuxSignal`, kas koplieto vienu un to pašu procesa līmeņa signālu reģistrāciju un apstrādātāju ar `io_uring` aizmuguri.
- Aprīkojuma stāvoklis kešatmiņā uz virzītāja, `signal_open` iestatīta uz patiesu, `signal_close` un cikla aizslēgšanas laikā atsvaidzota pēc reālā stāvokļa; kārta bez monitoriem neaizņemas signālu stāvokli.

### Krossplatformas kompilācija

Ne-Linux mērķos crate pamatdaļa ir tukša, virzītāja, tīkla, failu un signālu tipi neeksistē. Augšējā darba telpa tāpēc var pabeigt krossplatformas kompilāciju un pārbaudi macOS, Windows u. c. vidēs.
