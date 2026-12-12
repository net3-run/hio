# hio_linux

Linux backend hio runtime poskytuje jak `io_uring` kompletační událostní smyčku, tak `epoll` událostní smyčku podle připravenosti; jednonukleové výkonné smyčce nabízí detekci topologie, probuzení napříč vlákny, pevné souborové sloty, TCP, jaderný TLS, UDP sbalování a agregaci segmentů, Unix doménové sockety a asynchronní souborové prvoznaky.

Uvolnění podle běhového prostředí automaticky vybere backend: nová jádra používají `io_uring`, stará jádra nebo omezené kontejnery přepadnou na `epoll`. Obě smyčky sdílejí stejnou sadu veřejných typů, `LinuxDriver` i jednotlivé handlery jsou enumerace podle kompilačního backendu; protokolská vrstva nemusí znát skutečnou implementaci.

Kompletační požadavky jádra drží bufer i stav popisu do jejich vrácení, běžná systémová vlákna však k žádné smyčce nepřiřazená. `hio_linux` připevní instanci smyčky, in-flight sloty a buferové pooly na jedno pracovní jádro; napříč vlákny se sdílí pouze probuzovací handler `LinuxWake`. Probuzení preferuje sdílenou atomární flag připravenosti, pracovní jádro ve stejném procesu může kompletační události doručit přímo přes message smyčku.

## Klíčové vlastnosti

- Automatické přizpůsobení dvou backendů: `LinuxBackend` rozlišuje automatický režim, nucený `io_uring` a nucený `epoll`; automatický režim ukládá závěr detekce do procesní trojstavové cache (neznámé, dostupné, nedostupné). Při neznámém nejdřív zkontroluje `io_uring_disabled`, pak skutečně vytvoří smyčku – úspěch zapíše jako dostupné, odmítnutí funkcí jako nedostupné; při dostupném vytvoří smyčku přímo, pokud je v době běhu zakázána, přejde na nedostupné; při nedostupném jde rovnou na `epoll`. Dočasné nedostatky zdrojů způsobí jen přepad, cache se nezmění.
- Selhání = přepad: pokud `io_uring_setup` vrátí `ENOSYS`, `EPERM`, `EACCES` nebo `EINVAL`, zapíše se trvale nedostupné a přepne se na `epoll`; systém s `io_uring_disabled=2` se nedetekuje. Zbývající chyby kromě dočasného nedostatku se vrací bez změny a neukládají se do cache.
- Handlery napříč backendy okamžitě chybová: předání socketu nebo souboru z `epoll` smyčky do `io_uring` driveru vrátí `InvalidInput` a nedotkne deskriptor, který dané smyčce nepatří.
- Jádrové rozhraní bez obalu: položky fronty odesílání, položky fronty dokončení a sdílené záhlaví prstence jsou po bajt mapovány podle jádrového ABI, ověřovány kompilačními tvrzeními o velikosti a posunech, bez obalovacích knihoven třetích stran.
- Postupná dohoda o vlastnostech: inicializace prstence se podle míry podpory dané verze jádra vrací na flagy `EINVAL`, detekce operátorů a registrace deskriptorů prstence se usilovně povolují a při nedostupnosti se vrací na univerzální cestu.
- Hybridní probuzení napříč jádry: `LinuxWake` drží příznak bdělosti, `eventfd` a deskriptor cílového prstence; pokud cílové jádro nespí, systémové volání se neprovádí, napříč pracovními jádry se dává přednost bezúchytové odeslance `IORING_OP_MSG_RING`, běžná vlákna se vrací na `eventfd`.
- Asynchronní zrušení a úklid osiřelých: `OpFuture` při zahození v letícím stavu předá vlastnictví bufferů slotovému kontextu a zařadí asynchronní zrušení, po zpožděném vrácení jádra se uvolňují buffere, zapůjčené bloky prstence bufferů nebo nové příjmové deskriptory.
- Jednorázové odeslání s čekáním: rozbuzení pollů i odložené odeslání společně s jediným `submit_and_wait(1, ...)` vstupují do jádra; čekací kolo již neplatí za odeslání navíc jedno systémové volání.
- Opětivé použití dočasného bufferu: otevírání krátké cesty i malé operace scatter-gather sdílejí `ScratchPool` v ovladači; buffer cesty i tabulka `iovec` se opakovaně používají v každém kole, při nečinnosti se uvolňují s omezením dle limitu výdrže.
- Jednorázové vyhledání slotu: události dokončení jedním `get_checked_mut` zároveň ověří generaci a získají slot; uvolněné či expirované dokončení se okamžitě zahodí, bez opakování dotazu v tabulce.
- Synchronní destrukce: `LinuxFile` a `LinuxSock` sdílejí jedno `Rc<OwnedFd>`; každá probíhající operace drží klon. `Drop` přes výchozí `file_drop` / `sock_drop` v volajícím vlákně uvolní způsobem bezpečným vůči ukončení operací, bez zařazení úlohy do fronty.
- Podmíněné uvolnění při nečinnosti: `has_dirty_reclaim` se nastaví na pravdivo pouze, pokud se v slabu objeví uvolnitelné stránky, jsou-li registrovány hooky pro uvolnění, nebo překročí dočasné buffery limit výdrže; smyčka nečinnosti tak může neomezeně blokovat, aniž by se marně točila.
- Ortogonální feature řezy: `uring`, `poll` a `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` se každé samostatně řídí kompilačními bránami; ne-Linux cíle se kompilují do prázdné knihovny, takže horní workspace může dokončit křížplatformní kontrolu.
- Detekce hardwaru a prostředí: modul `tune` čte `topology/core_type` a `cpu_capacity` k odlišení jader Perf/Eff (chybějící soubory nebo neznámé hodnoty se považují vše za Perf), podél řetězce předků cgroup v2 aktuálního procesu (`cpu.max`, případně `cpu.cfs_quota_us` pod mountem v1 `cpu,cpuacct`) určí CPU kvótu a z profilu ACPI platformy nebo stavu baterie určí režim nízkého výkonu; `profile_env` sestaví výsledky do `ProfileEnv`. `probe_eff_cpu_li` v rámci téže detekce vyperve seznam efekturních jader, `confine_eff_cpu` omezí blokovací workery na danou množinu, `bind_local_numa` nastaví `MPOL_PREFERRED` pro NUMA uzel prvního povoleného jádra; volající s již držanou topologií přepouští na `bind_local_numa_node` pro přímé určení uzlu; v případě, že jádro nepodporuje, oprávnění nedostávají nebo uzel je mimo rozsah, vrátí `false` bez selhání.
- Sdílené Linux prvoznaky: topologie, hodiny, signálový engine, hromadné skenování adresářů, start procesů, sdílená paměť, sledování souborů a jaderný TLS jsou centralizovaně implementovány v [hio_linux_sys](https://docs.rs/hio_linux_sys); tento crate pouze vazí smlouvy a přeexportuje.

## Bránění vlastností

| Feature  | Spropojené zapnutí   | Nové schopnosti                                                                              |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Výchozí feature | `uring`, `poll` | Výběr mezi dvěma backendy                                                                    |
| `uring`  | –                     | Kompletační smyčka `io_uring`, raw ring opkód `op_code`                                      |
| `poll`   | `hio_epoll`           | Ready smyčka `epoll`                                                                          |
| `net`    | –                     | `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` sdílené pro oba backends; tabulka pevných souborových slotů `io_uring` |
| `tcp`    | `net`                 | `TcpDriver`; `io_uring` buferová smyčka pro managed příjem (včetně `ENOBUFS` doplňování) a `SEND_ZC`, `epoll` readiness řízený odesílání/příjem |
| `ktls`   | –                     | Instalace klíčů `SOL_TLS` / `TCP_ULP`; při současném zapnutí `tcp` implementuje `LinuxSock` `AsKtlsFd` |
| `udp`    | `net`                 | `UdpDriver`, batch 64 paketů odesílání/příjem a neblokující burst fast path; `io_uring` navíc GSO/GRO segment aggregation |
| `uds`    | `net`                 | Implementace `UdsDriver`, asynchronní přípoj a přenosy po cestách `AF_UNIX` a abstraktních soketech |
| `fs`     | –                     | `LinuxFile`, `FsDriver` s polohovým čtením/zápisem, `O_DIRECT`, `fsync`/`fdatasync`, předalokace a správa adresářů |
| `signal` | –                     | `SignalDriver`, `LinuxSignal`; oba backends sdílejí `sigaction` handler a probuzovací deskriptor slot |
| `shm`    | –                     | `ShmDriver` a `LinuxShm`                                                                       |
| `proc`   | –                     | `ProcSpawnDriver`, `proc_spawn` a `proc_kill`                                                   |
| `tty`    | –                     | `TtyDriver` a `LinuxRawGuard`                                                                    |
| `watch`  | –                     | `WatchDriver`, sledování adresářů, čekání na ukončení procesu a čekání na raw deskriptory       |

Vyžaduje se alespoň jeden z `uring` nebo `poll`, jinak selže kompilace pro Linux cíl. Při současném zapnutí `fs` a `tcp` navíc `LinuxDriver` implementuje `SendFileDriver`: `io_uring` používá pipe pool `splice`, `epoll` používá `sendfile`.

## Rozložení souborů

Tento crate drží pouze vrstvu výběru backendu a portabilní handlery; implementace obou událostních smyček se nachází v příslušných backend cratech.

- `src/lib.rs`: organizace modulů, bránění vlastností a veřejné exporty kořene crate.
- `src/tune.rs`: typy jader P/E a seznam efekturních jader, cgroup CPU kvóta, stav nízkého výkonu a detekce lokálního NUMA vazby.
- `src/select/mod.rs`: výběr `LinuxBackend`, jednorázová detekce, forward smluv `LinuxDriver` / `LinuxWake` / `LinuxPlatform` a jednotlivých handle enumeračí.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` sdílené pro oba backends, včetně klíčové instalace `AsKtlsFd` pro `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: forward smluv jednotlivých driverů podle aktuálního backendu do `io_uring` nebo `epoll`.
- Topologie, hodiny, signálový engine, hromadné skenování adresářů, start procesů, sdílená paměť, sledování souborů a jaderný TLS implementuje hio_linux_sys; kořen crate pouze přeexportuje `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` a kTLS rozhraní.
- Kompletační implementace `io_uring` (jaderná ABI, smyčka, zrušení, probuzení, sockety, buferová smyčka a souborové prvoznaky) se nachází v [hio_uring](https://docs.rs/hio_uring).
- Ready implementace `epoll` se nachází v [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: demonstrace probuzení napříč vlákny, asynchronních no-op a vrácení bufferů s časovým limitem.

## Použití a rozhraní

Níže uvedený kompletně spustitelný příklad odpovídá `examples/wake_cancel.rs`:

```rust
//! Smíšené probuzení, asynchronní NOP a vrácení buferu s expirací na jedné Linux událostní smyčce.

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

  /// Spuštění dema.
  pub fn run() -> io::Result<()> {
    // Raw NOP a expirační sloty existují pouze v kompletačním backendu.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Běžná systémová vlákna neudrží smyčku, takže mohou pouze zvýšit událostní počítadlo.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asynchronní NOP se dokončí přes tutéž smyčku.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Expirace podrží bufer v životě, po uplynutí se vrátí bez změny.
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

### Výběr backendu

- `LinuxBackend::Auto` výchozí automatická detekce: proměnná prostředí `HIO_LINUX_BACKEND` má prioritu, dále se čte `/proc/sys/kernel/io_uring_disabled`, nakonec se ověří jedním reálným `io_uring_setup`; úspěšně vytvořená smyčka se rovnou uvede do provozu, nevytvoří se žádná navíc detekční smyčka.
- `HIO_LINUX_BACKEND` přijímá `auto`, `uring`, `io_uring`, `epoll` a `poll`, ostatní hodnoty vracejí `InvalidInput`.
- `LinuxDriver::with_backend` umožňuje explicitní nucení backendu; požadování nekompilovaného backendu vrátí `Unsupported`.
- `LinuxDriver::backend` vrací skutečně používané `IoUring` nebo `Epoll`.
- `LinuxPlatform::new_driver` je ekvivalent `LinuxDriver::new`, používá automatický režim.

### Základní ovladač a probuzení napříč jádry

- `LinuxPlatform` implementuje `Platform`, prostřednictvím `new_driver` vytváří `Rc<LinuxDriver>` vázané na aktuální vlákno a `LinuxWake` přenosný napříč vlákny.
- `LinuxDriver` implementuje `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) a poskytuje `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` i metody stavy pozorování (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). Backend `epoll` nemá raw smyčkové sloty, tyto pozorovací metody vracejí nulu nebo `false`, submit metody vracejí `Unsupported`.
- `LinuxWake` implementuje `RemoteWake`; `wake` pro běžná vlákna, `wake_from_core` preferuje přímé doručení přes message smyčku, když volající vlákno drží driver a oba konce jsou `io_uring`, jinak přepadne na `eventfd`.
- `op_code` vystavuje konstanty operátorových kódů `io_uring` používané vnitřními sondami.

### Detekce topologie a hodiny

- `LinuxTopo` implementuje `Topology`, čte systémová CPU, NUMA uzly, hyperthreading skupiny a omezení cpuset/cgroup a poskytuje jádrové vázání podle afinity.
- `LinuxClock` implementuje `Clock`, `mono_now_ns` vrací monotonní nanosekundové časové razítko.
- `platform::IS_NATIVE` označuje, zda aktuální build je cílen na linuxovou platformu.

### Všeobecné sockety a pevná tabulka souborů

Vyžaduje zapnutí vlastnosti `net`.

- `UnboundSock` encapsuluje základní deskriptor socketu ještě nepřiřazeného konkrétní událostní smyčce (implementuje `AsRawFd` a `AsFd`, `domain` / `sock_type` zobrazí protokolovou rodinu a typ); přes `sock_adopt` lze migrovat na cílové jádro.
- `LinuxSock` se skládá z variant `io_uring` nebo `epoll`, poskytuje `raw_fd`, `domain`, `sock_type` a `detach_fd`; varianta `io_uring` má navíc index pevného souborového slotu `fixed_idx`, při destrukci vlastnictví se slot automaticky odregistrová a deskriptor zavře.
- `LinuxBufPool` a `LinuxManagedBuf` poskytují příjmové buffery řízené po stránkových arénách; pozorovatelné `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; varianta `io_uring` navíc `pbuf_active`, `enobuf_cnt` a přímý `alloc`, varianta `epoll` poptává podle byte hintů jádra na požadavec.
- Oba backends `LinuxDriver` implementují `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, výchozí `sock_drop`); pozorování pevné souborové tabulky (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) pod `epoll` vrací nulu.

### TCP přenos a jádrové šifrování

- Po zapnutí vlastnosti `tcp` implementuje `LinuxDriver` `TcpDriver`, pokrývající `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (podpora TFO vytváření spojení), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`.
- Při současném zapnutí `tcp` a `ktls` se exportují `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` konstanty a série struktur `TlsCryptoInfo`, `LinuxSock` poskytuje implementaci `AsKtlsFd` pro injektaci příjmových a odesílacích klíčů do jádra.

### UDP dávkování a agregace segmentů

Vyžaduje zapnutí vlastnosti `udp`.

- `LinuxDriver` implementuje `UdpDriver`, včetně synchronní konfigurace (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynchronního jednobalíkového i dávkového odesílání a příjmu (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) a neblokující fast-path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Horní limit na dávku je 64 datagramů, GSO horní limit platby na balíček se podle protokolové rodiny konverguje na IPv4 65507 bajtů / nativní IPv6 65487 bajtů (sonda `gso_max_seg` při selhání nebo degradaci vrátí 1); při nepodpoře `UDP_SEGMENT` jádrem nebo při překročení limitu s chybou se automaticky dělí nebo přepíná na cestu `sendmmsg`.

### Unix doménové sockety

Vyžaduje zapnutí vlastnosti `uds`.

- `LinuxDriver` implementuje `UdsDriver`, poskytuje `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`, podpora socketů s cestičkou i abstraktním namespace.

### Souborové operace a zero-copy odesílání

- Po zapnutí feature `fs` se exportuje `LinuxFile` (`raw_fd` a `AsRawFd`), `LinuxDriver` implementuje `FsDriver`, `Cap::direct_io` je pravdivé, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (pod `io_uring` `SyncMode::Data` i `SyncMode::Barrier` jdou přes `IORING_FSYNC_DATASYNC`, pod `epoll` odpovídá `fdatasync`, `SyncMode::Full` jde přes `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, výchozí `file_drop`, dále `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Při současném zapnutí `fs` a `tcp` `LinuxDriver` implementuje `SendFileDriver::send_file_raw`: `io_uring` cachuje v jádru spárované pipe a přes `splice` asynchronně přenáší souborový interval do stream socketu, `epoll` používá `sendfile(2)` pro totožné zero-copy odesílání.
- `io_uring` podporuje pevné buffery: `register_buf_li` registruje `IORING_REGISTER_BUFFERS` jako seznam `IoSliceRaw`, `file_read_fixed_at` a `file_write_fixed_at` jdou podle indexu slotu přes `READ_FIXED` / `WRITE_FIXED`, což eliminuje při každém přenosu overhead lockování stránek; `unregister_buf_li` odregistruje, při destrukci driveru se automaticky odregistruje i před zavřením smyčky.
- `register_buf_li` je `unsafe` metoda: v průběhu registrace musí adresa a délka bufferů zůstat validní, nesmí se uvolnit ani realokovat. Backend `epoll` nemá pevnou buferovou tabulku, registrace vrací `Unsupported`, odregistrace je no-op.

### Nelinuxové křížové buildy

Pod ne-Linux cíli se driver, síťové ani souborové typy neexportují; tělo crate je prázdné, což zajišťuje, že horní workspace může dokončit křížplatformní kompilaci a kontrolu v macOS, Windows a jiných prostředích.
