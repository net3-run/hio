# hio_epoll

Backend s detekcí připravenosti pro Linux v běhovém prostředí hio. Jednojádrovou smyčku událostí nese na jediném deskriptoru `epoll`; poskytuje probuzení mezi vlákny, topologii a hodinové údaje, správu připravenosti soketů, TCP, UDP, Unix doménové sokety, operace se soubory, naslouchání signálům a odesílání přes `sendfile`.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) lze tento crate používat přímo, nebo v automatickém režimu, pokud jádro nepodporuje `io_uring` (např. verze nižší než 5.1) nebo jsou oprávnění kontejneru omezená, spadat na tento crate. Oba sdílejí stejnou sadu veřejných typů a smluvu o ovládání [hio_trait](https://docs.rs/hio_trait); vrstvy protokolu nemusí znát skutečný backend.

`epoll` nedokáže ovládat běžné soubory; volání týkající se disku se svěřují sdílenému vláknku diskového poolu spuštěnému na vyžádání, dokončovací události se vracejí do smyčky událostí prostřednictvím probuzení.

## Klíčové vlastnosti

- Smyčka událostí s jediným deskriptorem: `epoll_create1` vytvoří smyčku, `epoll_pwait2` s nanosekundovým časováním sklízí připravené události (na starších jádrech se spadne na `epoll_wait` zaokrouhlený nahoru na milisekundy), v jednom kole maximálně 128 událostí, po neaktivním rekvilování se zachová 32 slotů.
- Okrajové spouštění: při převzetí soketu se jednou naregistruje zájem o čtení `EPOLLIN | EPOLLET | EPOLLRDHUP`; okrajová událost čtení hlásí pouze skutečný přechod stavu; `HIO_EPOLL_ET=0` umožňuje při vytvoření smyčky spadnout na hladinovové spouštění. `EPOLLOUT` zůstává hladinovové a aktivuje se pouze při zastavení zapisovače, aby se předešlo téměř vždy platnému stavu zapisovatelnosti znemožňujícímu usnutí smyčky. Pro každý soket se zaznamenává režim zájmu registrovaný v jádře a `EPOLL_CTL_MOD` se odesílá pouze při změně režimu; při neúspěchu úpravy se smaže uložená poloha bity připravenosti a chyba se předá následujícímu čekání, nikdy se neinterpretuje jako připravenost.
- Bránění mezipaměti připravenosti čtení: jedno čtení kratší než kapacita buforu prokazuje vyprázdnění soketu, okamžitě se smažou `RD_READY` / `RD_ASSUMED`, další příjem se zastaví na `epoll_pwait2`; při plném čtení okna se mezipaměťové bity zachovají, okrajově spouštěné jádro neohlásí stejný stav čitelnosti opakovaně, mezipaměťové bity umožní dalšímu přijmu přímý vstup do jádra bez trvalého zastavení. Výsledek o nulových bajtech (poloviční uzavření vzdálenou stranou) také zachová mezipaměťové bity, následující čtení se nadále vrací 0. Dokumentace modulu explicitně uvádí tuto invariantu „vypráznit do `EAGAIN` nebo zachovat plné okno“.
- Mezipaměť připravenosti a generická validace: handle obaluje [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock` sdíleného enginu přímo s `Rc<SockReady>`, horká cesta čte mezipaměťové bity, nebere driver na půjčku ani nevyhledává tabulku; `SockReadyTable` pro každý slot validuje generaci `ReadyKey`, opožděné jádrové události nedorazí na uvolněný nebo znovu vyuzitý slot.
- Izolace polovičního uzavření a expirovaných chyb: `EPOLLRDHUP` se označí jako `RD_EOF`, označuje pouze uzavření zapisovací strany vzdálenou stranou, neprobouzí čekající zapisovatele; při `WouldBlock` se smaže mezipaměťová poloha bity a expirovaný `RD_ERR`, přetrvávající chyby se oznámí dalším `EPOLLERR`.
- Odesílání bez signálů: cesta `send` jednotně nese `MSG_NOSIGNAL`, reset vzdálenou stranou se vrátí jako chyba, nevzniká `SIGPIPE`.
- Hlídaní soketů s aktivním opovládáním: je `DriverCfg.net_busy_poll_us` nenulové, přejaté sokety (včetně `sock_from_std_tcp` / `sock_from_std_udp`) nastaví `SO_BUSY_POLL` jednorázově a podle aktuálního jádra volajícího vlákna nastaví `SO_INCOMING_CPU`, takže síťová vrstva nechá soft-IRQ příjmu paketů daného soketu na stejném jádru. Když jádro nepodporuje nebo zamítne libovolnou volbu, ponechá se výchozí cesta přerušení, převzetí nadále uspěje.
- Probuzení mezi vlákny: `EpollWake` se skládá z `eventfd` a sdíleného `AwakeFlag`. Během běhu cílové smyčky se pouze nastaví flag, zápis do počítadla se provede až při blížícím se uspání cílové smyčky; po uzavření smyčky je probuzení prázdnou operací.
- Čisté kolo bez půjček: stav nasazení signálů se ukládá na `EpollDriver`, při absenci naslouchání se celé kolo signalizačních půjček přeskočí; čtyři vláknem lokální zpožděné uvolňovací fronty nejprve zkontrolují prázdnost, prázdné kolo neudělá degradaci slabé referencí ani nebere frontu na půjčku.
- Reuse generických slotů: sloty pro naslouchání adresářům / procesům / surovým deskriptorům a naslouchání přípojení spravuje `GenSlab` z [hio_slab](https://docs.rs/hio_slab), lokalizace podle indexu a generace v O(1), opožděné jádrové události nedorazí na uvolněný nebo znovu vyuzitý slot.
- Reuse sdíleného základu: [hio_posix](https://docs.rs/hio_posix) poskytuje vláknou pool souborů a soketové pomocné funkce, [hio_linux_sys](https://docs.rs/hio_linux_sys) poskytuje topologii, hodiny, signálový engine, hromadné skenování adresářů, spouštění procesů, sdílenou paměť, naslouchání souborům a opovládání surových deskriptorů; oba Linux backendy sdílejí stejnou implementaci.
- Zero-copy v jádře: při současném zapnutí `fs` a `tcp` se implementuje `SendFileDriver`, přes `libc::sendfile` se posílá souborový rozsah do streamového soketu, za jeden volání maximálně 1 MiB, při plném odesílacím bufferu se zastaví na připravení zapisu pro pokračování.
- Synchronní destruktor: `Drop` na `EpollSock` v volajícím vláknu bezpečně zruší zájmy, vrátí slot, zavře deskriptor a probudí zastavené úlohy; `EpollFile` sdílí deskriptor přes `Rc<OwnedFd>`, operace v průběhu drží každý svůj klon, poslední držitel uzavře. Vrchní vrstva přes výchozí `sock_drop` / `file_drop` přímo zahodí handle, uvolnění neposílá úlohy.
- Orthogonální feature slice: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` – každý je samostatně gate-ovaný, odpovídající prymity se přinášejí podle potřeby; ne-Linuxové cíle se pořád dají kompilovat.

## Bránění vlastností

| Název vlastnosti | Související aktivace | Nové funkce |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Výchozí prázdná vlastnost | Ne | `EpollPlatform`, `EpollDriver`, `EpollWake` |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, stavy připravenosti socketu a `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | Implementace `TcpDriver`, vektorové odesílání a přijímání, spravované přijímání s bloky alokovanými dle adaptivní velikostní třídy                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | Implementace `UdpDriver`, dávkové odesílání a přijímání 64 paketů, ECN odesílání/přijímání a segmentované odesílání                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | Implementace `UdsDriver`, sockety cesty a abstraktního namespace                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, sdílený engine [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs)                              |
| `ktls`     | `hio_linux_sys/ktls` | Při zapnutém `tcp` `EpollSock` implementuje `AsKtlsFd`: `ktls_supported` hlásí výsledek prozkoumání, `install_ktls` instaluje klíče pro odesílání a přijímání přes `install_ktls_stream` |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, popisovač signálu je `LinuxSignal` z hio_linux_sys                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` a `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` a `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` a `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, monitorování adresářů, čekání na ukončení procesu, čekání na raw deskriptor a sledování montážní tabulky `EpollMountWatch`            |

Při současném zapnutí `fs` a `tcp` implementuje `EpollDriver` navíc `SendFileDriver`.

## Struktura souborů

- `src/lib.rs`: organizace modulů, bránění vlastností a veřejné exporty kořene crate.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, událostní smyčka `epoll`, sdílený stav připravenosti `ReactorInner`, pomocné vyprazdňování a odkládací fronta `hio_slab::DeferQueue` (změna zájmu o zápis, uvolnění socketu/listenera).
- `src/wake.rs`: `EpollWake` složený z `eventfd` a `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, implementace `ReactorHost`, forward `NetDriver` / `NetStdDriver` do sdíleného enginu a bránění mezipaměti připravenosti čtení (`note_stream_read`).
- `src/tcp.rs`: forward `TcpDriver` a rozprostřené odesílání s `MSG_NOSIGNAL` pro `StreamVecHost`.
- `src/udp.rs`: forward `UdpDriver` a packet-by-packet zádrž pro `UdpBatchHost`.
- `src/uds.rs`: forward `UdsDriver`; souborová cesta a abstraktní jmenný prostor jsou kódovány sdíleným enginem.
- `src/fs.rs`: nepřímořené handle `EpollFile`, bind `FsBlockHost` a forward `FsDriver`; obecné operace poskytuje `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, scatter-gather čtení/zapisování, rozsahové zámky, odkazy a časové otisky.
- `src/fs_bulk.rs`: svěřuje hromadné skenování adresářů a dotazy na svazky z hio_linux_sys do diskového poolu.
- `src/signal.rs`: `SignalDriver`, propojuje procesní signálový registr z hio_linux_sys.
- `src/watch.rs`: `WatchDriver` a tokenová slotová tabulka založená na `GenSlab`; adresáře, ukončení procesů a čekání na surové deskriptory.
- `src/mount.rs`: naslouchání tabulce přípojení `EpollMountWatch` a čekací slotová tabulka založená na `GenSlab`.
- `src/proc.rs`: `ProcSpawnDriver`, binduje implementaci spouštění procesů z hio_linux_sys.
- `src/shm.rs`: `ShmDriver` a `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, přesun souborového rozsahu přes `libc::sendfile`.
- `src/net_ext.rs`: ladění soketů a export nativních handle pro `NetExtDriver`.
- `src/uds_pass.rs`: přenos více deskriptorů, `MAX_PASS_FD` a pomocné funkce odesílání/příjmu pocházejí ze sdíleného enginu.
- `src/tty.rs`: raw režim terminálu a čtení/zapisování rozměrů.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` a `epoll.rs` pokrývají gating připravenosti, slotovou tabulku a odkládací frontu; integrační testy jsou ve kořenovém adresáři `tests/`.
- Topologii a hodiny poskytuje hio_linux_sys, tento crate je neexportuje znovu.

## Použití a rozhraní

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Jiná vlákna mohou zklonovat EpollWake a zavolat wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Základní driver a probuzení mezi vlákny

- `EpollPlatform` implementuje `Platform`: `probe_topo` vrací `LinuxTopo` z hio_linux_sys, `new_driver` vytvoří `Rc<EpollDriver>` vázaný na aktuální vlákno a mezi vlákny klonovatelné `EpollWake`. `EpollDriver::new` je privátní, konstrukce jednotně prochází tímto vstupem.
- `EpollDriver` implementuje `IoDriver`: `flush_submit` (model připravenosti nemá odesílací frontu, vrací počet signálových odeslání uzamčených v tomto kole), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (vrací deskriptor `epoll`) a `local_wake`.
- `EpollDriver::cfg()` vrací `DriverCfg` z konstrukce; `register_aux_drain` registruje hook pomocného vyprázdnění slabé reference; po zapnutí `fs` hlásí `fs_pool_started` a spouští `fs_pool` diskový pool této smyčky.
- `EpollWake` implementuje `RemoteWake`, `wake` lze zavolat z libovolného vlákna. Handle generuje `new_driver`, klony sdílejí stejný `eventfd`; po zavření smyčky se volání stane prázdnou operací.
- `hio_posix::aux::AuxDrain::drain` vrací počet položek zpracovaných v tomto kole. `submit_wait` před uspáním a po návratu vyprázdní každou registrovanou frontu, položky zapsané jádrem v jádrovém vláknu nečekají na časovače.

### Topologie a hodiny

- `LinuxTopo` z hio_linux_sys implementuje `Topology`, čte povolená logická CPU a poskytuje `pin_current` a `pin_verify` pro vázání na jádro.
- `LinuxClock` z hio_linux_sys implementuje `Clock`, `now_ns` čte monotónní hodiny; `mono_now_ns` vrací nanosekundový časový razítko stejné hodiny.
- `platform::IS_NATIVE` označuje, zda je aktuální build cílen na Linux platformu.

### Sokety a bufery

Vyžaduje zapnutí vlastnosti `net`.

- `UnboundSock` inkapsuluje deskriptory ještě nezařazené do smyčky, implementuje `AsRawFd` a `AsFd`, lze zobrazit protokol a typ pomocí `domain` a `sock_type` a migrovat na cílové jádro jako hodnotu.
- `EpollSock` je soket již přejatý smyčkou, poskytuje `raw_fd`, `domain`, `sock_type` a `AsRawFd`. Tento typ nelze sdílet mezi vlákny; po zavření `raw_fd` vrací `-1`.
- `EpollBufPool` a `EpollManagedBuf` jsou typové aliasy pro `ManagedBufPool` a `ManagedBuf` z [hio_buf](https://docs.rs/hio_buf), sdílejí stejnou implementaci jako ostatní backendy.
- `EpollDriver` implementuje `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` a výchozí `sock_drop`; dále implementuje `NetStdDriver`, poskytující `sock_from_std_tcp` a `sock_from_std_udp`.
- Nově vytvořené deskriptory se jednotně nastaví na neblokující a `FD_CLOEXEC`, a podle `SockCfg` se aplikují volby jako reuse adres, odesílací/přijímací bufery a `IPV6_V6ONLY`.

### TCP a odesílání souborů

Vyžaduje zapnutí vlastnosti `tcp`.

- `EpollDriver` implementuje `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`.
- `tcp_connect_with` nejprve dokončí běžné připojení a poté odešle první paket; asynchronní připojení signalizuje připravenost zapisu a pomocí `SO_ERROR` rozlišuje úspěch od odmítnutí.
- `tcp_recv_managed` přijímá pouze jádrem dodaná read-ready událení, půjčuje pool bloky podle 3-bitové adaptivní velikostní třídy na soket (K1/K2/K4/K16/K64, počáteční K4): při plném čtení kapacity bloku se stoupne o jedno, po souvislých krátkých čteních se sníž o jedno, `EAGAIN` zachová tředu. Horká cesta již `FIONREAD` nvolá ani nepotřebuje `MSG_PEEK` pro kontrolu zastaralého okraje; `FIONREAD` zůstává pouze jako veřejné rozhraní pro dotazování `NetExtDriver::sock_fionread`.
- Vektorové příjímání používá `readv`, vektorové odesílání používá `sendmsg` s `MSG_NOSIGNAL`, do 16 `iovec` se umístí na stack, nad toho se přesune na heap a je omezeno `UIO_MAXIOV`. `tcp_send_zc` na `epoll` nemá zero-copy cestu, je totožné s `tcp_send`.
- Při současném zapnutí `fs` a `tcp` přesouvá `SendFileDriver::send_file_raw` souborový rozsah přes `sendfile`; když offset překročí rozsah `i64`, vrací chybu, délka se ořízne na zbývající představitelný rozsah, nulová délka vrací okamžitě.
- Po zapnutí `ktls` implementace `AsKtlsFd` u `EpollSock` hlásí přes `ktls_supported` cachovaný výsledek `probe_kernel_tls`, `install_ktls` odmítne nestreaming popisovače přes `install_ktls_stream` a poté nainstaluje klíče pro odesílání a přijímání; pokud feature není zapnutá, `AsKtlsFd` je prázdná implementace s kapabilitním bitem nastaveným na false.

### UDP přenos

Vyžaduje zapnutí vlastnosti `udp`.

- `EpollDriver` implementuje `UdpDriver`: synchronní konfigurace `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asynchronní odesílání/přijímání `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; neblokující fast path `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Maximální velikost batch je 64 datagramů. Batch odesílání/příjímání dává přednost jednomu `recvmmsg`/`sendmmsg` pro celý batch, při neimplementaci v jádře se spadne na packet-by-packet `recvmsg`/`sendmsg`.
- `set_gro` nastaví `UDP_GRO`; `gso_max_seg` prozkoumá podporu `UDP_SEGMENT` jedním testovacím nastavením a podle adresní rodiny vrací omezení payloadu (IPv4 65507, IPv6 65487), při neúspěchu zkoumání nebo resetu vrací 1; `udp_send_gso` sloučí maximálně 64 segmentů do jednoho `sendmsg` s `UDP_SEGMENT`.
- Cílová adresa připojeného soketu se validuje kachem vzdálené strany uloženým při převzetí a `udp_connect`, batch odesílání nepovolá `getpeername` batch po batch; při neshodě cílové adresy se nadále zamítne jako `EISCONN`.

### Unix doménové sokety

Vyžaduje zapnutí vlastnosti `uds`.

- `EpollDriver` implementuje `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`, podpora souborových cest a abstraktních jmen s NUL prvním bytem.
- `uds_bind` při `EADDRINUSE` nejprve prozkoumá cestu; pouze staré položky, které jsou nadále soubor soketu a odmítají připojení, se smažou a zopakuje, aktivní naslouchače a běžné soubory zůstávají beze změny.

### Operace se soubory

Vyžaduje zapnutí vlastnosti `fs`.

- `EpollFile` poskytuje `raw_fd`, `AsRawFd` a `Debug`. Po zavření `raw_fd` vrací `-1`.
- `EpollDriver` implementuje `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, výchozí `file_drop`, dále `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` podporuje `O_DIRECT` a nápovědu k vyřazení cache; positionální čtení/zapisování používá `pread` a `pwrite` bez posouvání sdíleného souborového kurzoru; `SyncMode::Data` a `Barrier` v `file_sync` jdou přes `fdatasync`, `Full` přes `fsync`.
- `EpollDriver` implementuje `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` a `fs_set_time`.

### Signály

Vyžaduje zapnutí vlastnosti `signal`.

- `EpollDriver` implementuje `SignalDriver`, `Cap::signal` je `POSIX_SUPPORTED` a poskytuje `signal_open`, `signal_next` a `signal_close`; signálové handle je `hio_linux_sys::signal::LinuxSignal`, sdílí stejný procesní signálový registr a procesor jako backend `io_uring`.
- Stav nasazení se ukládá na driveru, `signal_open` nastaví true, `signal_close` a uzavření smyčky osvěží podle skutečného stavu; kolo bez naslouchání nepoužije signálový stav.

### Cross-platform build

Pod ne-Linux cílem je tělo crate prázdné, typy driverů, sítě, souborů a signálů neexistují. Vrchní workspace díky tomu dokončí cross-platform kompilaci a kontrolu v macOS, Windows a dalších prostředích.
