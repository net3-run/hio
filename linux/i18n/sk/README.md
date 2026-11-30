# hio_linux

Linuxový backend pre hio runtime, ktorý súčasne poskytuje dokončovačnú slučku udalostí `io_uring` a pripravenostnú slučku udalostí `epoll` a pre jednajadrový cyklus vykonávania dodáva detekciu topológie, prevláknaové budenie, fixné súborové sloty, TCP, jadrový TLS, UDP dávkovanie a agregáciu segmentov, sokety v Unix doméne a asynchrónne súborové primitívy.

Jeden release artefakt si podľa vykonávacieho prostredia automaticky vyberá backend: nové jadro používa `io_uring`, staršie jadro alebo obmedzený kontajner prepína na `epoll`. Obe slučky zdieľajú rovnaký súbor verejných typov; `LinuxDriver` aj jednotlivé úchyty sú kompilačné enumy backendu, protocolová vrstva nemusí vedieť o skutočnej implementácii.

Komplecionašné jadrové požiadavky pred návratom stále držia buffer aj popisový stav, bežné systémové vlákno nepatrí žiadnemu prstencu. `hio_linux` fixuje inštanciu prstencu, in-flight sloty a buffer pool na jedno pracovné jadro a medzi vláknami zdieľa len budiaci úchyt `LinuxWake`; budenie priorituje zdieľanú atómovú bdeľovú flagu, pracovné jadro v tom istom procese môže dokončujúce udalosti priamo odosielať cez messaging prstenec.

## Hlavné vlastnosti

- Automatická adaptácia dvoch backendov: `LinuxBackend` rozlišuje automatický režim, nútený `io_uring` a nútený `epoll`; automatický režim ukladá výsledok detekcie do procesového tri-stavového cache (neznámy, dostupný, nedostupný). Pri neznámych sa najprv skontroluje `io_uring_disabled` a následne sa skutočne vytvorí prstenec – úspech sa zaznamená ako dostupný, odmietnutie capability ako nedostupný; pri dostupnom sa prstenec vytvorí priamo, ak je počas runtime zakažený, zmení sa na nedostupný; pri nedostupnom sa priamo použije `epoll`. Dočasné nedostatky zdrojov len prepínajú, nezmenia cache.
- Zlyhanie znamená okamžité prepínanie: ak `io_uring_setup` vráti `ENOSYS`, `EPERM`, `EACCES` alebo `EINVAL`, zaznamená sa trvalá nedostupnosť a prepne sa na `epoll`; systémy s `io_uring_disabled=2` sa netestujú. Ostatné chyby okrem dočasnych nedostatkov zdrojov sa propagujú bez zmien a nekachujú sa.
- Úchyt naopak backend vráti chybu okamžite: ak sa socket alebo súbor z `epoll` slučky odovzdá `io_uring` driveru, vráti sa `InvalidInput`; nedôjde k dotknutiu deskriptora, ktorý nepatrí tejto slučke.
- Jadrové rozhranie bez obaľovacej vrstvy: položky fronty odovzdávania, položky fronty dokončovania a hlavičky zdieľaného kruhu sú mapované bajt po bajte podľa ABI jadra, pričom sa kontrolujú tvrdeniami o veľkostiach a posunutiach počas kompilácie, bez obaľovacej knižnice tretej strany.
- Postupné vyjednávanie funkcií: inicializácia kruhu podľa miery podpory vo verzii jadra postupne odstraňuje príznaky pri chybe `EINVAL`; detekcia operačných kódov aj registrácia deskriptorov kruhu sa pokúšajú o aktiváciu v maximálnej možnej miere a pri chýbajúcej podpore prejdú na všeobecnú cestu.
- Hybridné prebúdzanie medzi jadrami: `LinuxWake` drží príznak bdelosti, `eventfd` a deskriptor cieľového kruhu; ak cieľové jadro nespí, nevykoná sa systémové volanie, medzi pracovnými jadrami sa uprednostňuje doručenie bez popisovača prostredníctvom `IORING_OP_MSG_RING` a bežné vlákna použijú záložný `eventfd`.
- Asynchrónne rušenie a uvoľňovanie osirelých prostriedkov: ak sa `OpFuture` zahodí počas prebiehajúcej operácie, odovzdá vlastníctvo vyrovnávacej pamäte kontextu slotu a zaradí asynchrónne zrušenie do fronty; až po oneskorenom návrate z jadra uvoľní vyrovnávaciu pamäť, požičaný blok z kruhu vyrovnávacích pamätí alebo novo prijatý deskriptor.
- Čakanie pri jednorazovom odovzdaní: prebúdzenie a opytovanie spolu s odloženým odovzdáním vstupujú do jadra cez ten istý `submit_and_wait(1, ...)`, takže kolo čakania už neplatí dodatočné systémové volanie pre odovzdanie.
- Opätovné použitie dočasných bufferov: krátke cesty otvorenia aj malé rozptýleno-sústrede prúdenie zdieľajú `ScratchPool` v ovládacom prvku; buffer cesty aj tabuľky `iovec` sa opäť používajú medzi kolami, a uvoľňovanie pri nečinnosti sa tlmití podľa limitu retencie.
- Jednorazové vyhľadávanie slotu: udalosti dokončenia použijú jeden `get_checked_mut` na súčasné overenie generácie a získanie slotu; uvoľnené alebo expirované dokončenia sa okamžite zahodia bez opätovného prehľadávania tabuľky.
- Synchronná deštrukcia: `LinuxFile` aj `LinuxSock` zdieľajú jednojadrový `Rc<OwnedFd>`, operácie v behu majú každý vlastnú kópiu; `Drop` cez predvolené `file_drop` / `sock_drop` bezpečne uvoľní v volajúcom vlákne bez zaradenia úloh do fronty.
- Podmienené uvoľňovanie pri nečinnosti: `has_dirty_reclaim` sa nastaví na pravdu iba vtedy, keď v slab blockoch objavia sa uvoľniteľné stránky, je registrovaný hook pre uvoľňovanie, alebo dočasný buffer prekročí limit retencie, takže slučka čkania môže neobmedzene blokovať bez krúženia.
- Ortogonálne feature rezy: `uring`, `poll` a `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` sú každé nezávisle gateované pre kompiláciu; cieľ iný ako Linux sa kompiluje do prázdnej knižnice, čím sa zaručí, že horný workspace môže dokončiť cross-platform kontrolu.
- Detekcia hardvéru a prostredia: modul `tune` číta `topology/core_type` a `cpu_capacity` na rozlíšenie Perf/Eff jadier (chýbajúci súbor alebo neznáma hodnota sa považuje za Perf), pozdĺh ancestor chain procesu cgroup v2 `cpu.max` (alebo v1 `cpu,cpuacct` mount `cpu.cfs_quota_us`) určí CPU kvótu a z ACPI platform tier alebo stavu batérie určí low-power mód; `profile_env` výsledky zozbierá do `ProfileEnv`. `probe_eff_cpu_li` v tom istom detekčnom prechode vráti zoznam energeticky efektívnych jadier, `confine_eff_cpu` obmedzuje blocking worker na túto množinu, `bind_local_numa` pre prvé povolené jadro nastaví `MPOL_PREFERRED` pre jeho NUMA uzol; volajúci, ktorý už vlastní topológiu, prechádza na `bind_local_numa_node` s priamym určením uzla; ak jadro nepodporuje, nie je dostatočná oprávnenosť alebo je uzol out-of-range, vráti sa `false` bez zlyhania.
- Zdieľané Linux primitívy: topológia, hodiny, signálna engine, dávkové skenovanie adresára, spawnovanie procesu, zdieľaná pamäť, sledovanie súborov a jadrový TLS sú centralizovane implementované v [hio_linux_sys](https://docs.rs/hio_linux_sys), tento crate vykonáva len viazanie kontraktu a re-export.

## Podmienená kompilácia funkcií

| Názov feature | Prepojené zapnutie | Nové kapacity |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| Predvolené feature | `uring`, `poll` | Dva backends na výber |
| `uring` | Žiadne | `io_uring` komplecionašná slučka, raw prstenec opcode `op_code` |
| `poll` | `hio_epoll` | `epoll` pripravenostná slučka |
| `net` | Žiadne | `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` pre oba backends; `io_uring` fixná tabuľka súborových slotov |
| `tcp` | `net` | `TcpDriver`; `io_uring` buffer prstenec riadený príjem paketov (vrátane `ENOBUFS` doplnenia) a `SEND_ZC`, `epoll` readiness-driven send/receive |
| `ktls` | Žiadne | Inštalácia kľúčov `SOL_TLS` / `TCP_ULP`; pri zapnutom `tcp` `LinuxSock` implementuje `AsKtlsFd` |
| `udp` | `net` | `UdpDriver`, 64-packet dávkovaný send/receive a neblokujúca burst fast-path; `io_uring` navyše GSO/GRO agregácia segmentov |
| `uds` | `net` | Implementácia `UdsDriver`, `AF_UNIX` cesta a abstraktné sokety, asynchrónne connect a send/receive |
| `fs` | Žiadne | `LinuxFile`, `FsDriver` prístup na presný offset, `O_DIRECT`, `fsync`/`fdatasync`, prealokácia a správa adresára |
| `signal` | Žiadne | `SignalDriver`, `LinuxSignal`; oba backends zdieľajú `sigaction` handler a budiaci deskriptor slot |
| `shm` | Žiadne | `ShmDriver` a `LinuxShm` |
| `proc` | Žiadne | `ProcSpawnDriver`, `proc_spawn` a `proc_kill` |
| `tty` | Žiadne | `TtyDriver` a `LinuxRawGuard` |
| `watch` | Žiadne | `WatchDriver`, sledovanie adresára, čakanie na ukončenie procesu a čakanie na raw deskriptor |

Aj aspoň jedno z `uring` alebo `poll` je povinné, inak Linuxový cieľ zlyhá pri kompilácii. Pri súčasnom zapnutí `fs` a `tcp` `LinuxDriver` navyše implementuje `SendFileDriver`: `io_uring` používa pipe pool `splice`, `epoll` používa `sendfile`.

## Usporiadanie súborov

Tento crate uchováva len výber backendu a portabilnú vrstvu úchytov, implementácie oboch slučiek udalostí sa nachádzajú v ich príslušných backend crate.

- `src/lib.rs`: organizácia modulov, podmienená kompilácia podľa funkcií a verejné exporty koreňa crate.
- `src/tune.rs`: P/E jadro typy a zoznam energeticky efektívnych jadier, cgroup CPU kvóta, low-power stav a NUMA lokálna detekcia viazania.
- `src/select/mod.rs`: Výber `LinuxBackend`, jednorazová detekcia, kontraktové forwardy `LinuxDriver` / `LinuxWake` / `LinuxPlatform` a jednotlivých úchytov enumov.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` pre oba backends, ako aj `AsKtlsFd` inštalácia podľa kľúča pre `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: forwardujú jednotlivé driver kontrakty podľa aktuálneho backendu do `io_uring` alebo `epoll`.
- Topológia, hodiny, signálna engine, dávkové skenovanie adresára, spawnovanie procesu, zdieľaná pamäť, sledovanie súborov a jadrový TLS sú implementované v hio_linux_sys, koreň crate len re-exportuje `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` a kTLS rozhranie.
- Komplecionašná implementácia `io_uring` (jadrové ABI, prstenec, zrušenie, budenie, sokety, buffer prstenec a súborové primitívy) sa nachádza v [hio_uring](https://docs.rs/hio_uring).
- Readiness implementácia `epoll` sa nachádza v [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: ukážka prebúdenia medzi vláknami, asynchrónnej prázdnej operácie a vrátenia vyrovnávacích pamätí po časovom limite.

## Používanie a rozhrania

Nasledujúci úplný spustiteľný príklad zodpovedá `examples/wake_cancel.rs`:

```rust
//! Zmiešané budenie, asynchrónny nop a timeout buffer return na jednej Linux slučke udalostí.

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

  /// Spusti demo.
  pub fn run() -> io::Result<()> {
    // Raw nop a timeout slot existujú len v komplementnom backendi.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Bežné systémové vlákno ne vlastní prstenec, preto môže len inkrementovať event count.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asynchrónny nop sa dokončí cez rovnakú slučku.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Timeout udržiava buffer nažive, po expirácii sa vráti bez zmien.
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

### Výber backendu

- `LinuxBackend::Auto` predvolene automaticky deteguje: environmentálna premenná `HIO_LINUX_BACKEND` má prioritu, potom sa prečíta `/proc/sys/kernel/io_uring_disabled`, napokon sa overí skutočným `io_uring_setup`; úspešne vytvorený prstenec sa priamo použije, nevytvára sa dodatočný detekčný prstenec.
- `HIO_LINUX_BACKEND` akceptuje `auto`, `uring`, `io_uring`, `epoll` a `poll`, iné hodnoty vrátia `InvalidInput`.
- `LinuxDriver::with_backend` môže explicitne nútiť backend; požiadavka na nekompilovaný backend vráti `Unsupported`.
- `LinuxDriver::backend` vráti skutočne používaný `IoUring` alebo `Epoll`.
- `LinuxPlatform::new_driver` je ekvivalentné `LinuxDriver::new`, používa automatický režim.

### Základný ovládač a prebúdzanie medzi jadrami

- `LinuxPlatform` implementuje `Platform` a prostredníctvom `new_driver` vytvára `Rc<LinuxDriver>` viazaný na aktuálne vlákno a `LinuxWake`, ktorý možno prenášať medzi vláknami.
- `LinuxDriver` implementuje `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) a poskytuje `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` a metódy stavového monitorovania (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`). `epoll` backend nemá raw prstenec sloty, tieto monitorovacie metódy vrátia nulu alebo `false`, submit metódy vrátia `Unsupported`.
- `LinuxWake` implementuje `RemoteWake`, `wake` je pre bežné vlákna, `wake_from_core` pri držaní drivera volajúcim vláknom a keď obe strany sú `io_uring` priorituje messaging prstenec direct-delivery, inak fallback na `eventfd`.
- `op_code` sprístupňuje konštanty operačných kódov `io_uring`, ktoré používajú interné sondy.

### Zisťovanie topológie a hodiny

- `LinuxTopo` implementuje `Topology`, číta systémové CPU, uzly NUMA, skupiny hyperthreadingu a obmedzenia cpuset/cgroup a umožňuje naviazanie na jadrá podľa afinity.
- `LinuxClock` implementuje `Clock` a `mono_now_ns` vracia monotónnu nanosekundovú časovú pečiatku.
- `platform::IS_NATIVE` označuje, či aktuálne zostavenie cieli na platformu Linux.

### Všeobecné sokety a tabuľka pevných súborov

Vyžaduje zapnutú funkciu `net`.

- `UnboundSock` inkapsuluje podkladový socket deskriptor ešte neviazaný na konkrétnu slučku udalostí (implementuje `AsRawFd` a `AsFd`, `domain` / `sock_type` zobrazuje protokolovú rodinu a typ), je možné ho migrovať na cieľové jadro cez `sock_adopt`.
- `LinuxSock` sa skladá z `io_uring` alebo `epoll` variantu, poskytuje `raw_fd`, `domain`, `sock_type` a `detach_fd`; `io_uring` variant navyše má fixný súborový slot index `fixed_idx`, pri destrukcii vlastníctva sa slot automaticky odhlási a deskriptor sa zavrie.
- `LinuxBufPool` a `LinuxManagedBuf` poskytujú riadenie príjmového bufferu podľa page arény, monitorujú `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; `io_uring` variant navyše `pbuf_active`, `enobuf_cnt` a priamy `alloc`, `epoll` variant požičiava on-demand cez kernel byte hints.
- Oba backends `LinuxDriver` implementujú `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, default `sock_drop`); fixná tabuľka deskriptorov (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) pod `epoll` vráti nulu.

### Prenos TCP a šifrovanie v jadre

- Po zapnutí funkcie `tcp` `LinuxDriver` implementuje `TcpDriver`, ktorý zahŕňa `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (podporuje nadviazanie spojenia pomocou TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`.
- Pri súčasnom zapnutí `tcp` a `ktls` sa exportujú `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, konštanty `TLS_CIPHER_*` a rad štruktúr `TlsCryptoInfo`; `LinuxSock` poskytuje funkčnú implementáciu `AsKtlsFd` na vloženie kľúčov pre odosielanie a príjem do jadra.

### Dávkové spracovanie UDP a agregácia segmentov

Vyžaduje zapnutú funkciu `udp`.

- `LinuxDriver` implementuje `UdpDriver`, ktorý zahŕňa synchrónnu konfiguráciu (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynchrónny príjem a odosielanie jednotlivých paketov a dávok (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) a neblokujúce rýchle cesty (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Maximálna veľkosť jednej dávky je 64 datagramov a maximálne užitočné zaťaženie jedného paketu GSO sa podľa rodiny protokolov zjednotí na 65507 bajtov pre IPv4 / 65487 bajtov pre natívne IPv6 (po zlyhaní alebo degradácii sondy `gso_max_seg` sa vracia 1); ak jadro nepodporuje `UDP_SEGMENT` alebo nahlási chybu prekročenia limitu, automaticky rozdelí pakety alebo prepne odosielanie na cestu `sendmmsg`.

### Sokety domény Unix

Vyžaduje zapnutú funkciu `uds`.

- `LinuxDriver` implementuje `UdsDriver`, poskytuje `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown` a podporuje sokety s cestou aj sokety abstraktného menného priestoru.

### Súborové operácie a odosielanie s nulovým kopírovaním

- Po zapnutí feature `fs` sa exportuje `LinuxFile` (`raw_fd` a `AsRawFd`), `LinuxDriver` implementuje `FsDriver`, `Cap::direct_io` je true, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (pod `io_uring` `SyncMode::Data` a `SyncMode::Barrier` idú cez `IORING_FSYNC_DATASYNC`, pod `epoll` zodpovedajú `fdatasync`, `SyncMode::Full` ide cez `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, ako aj `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Pri súčasnom zapnutí `fs` a `tcp` `LinuxDriver` implementuje `SendFileDriver::send_file_raw`: `io_uring` cache párový pipe na jadre a asynchrónne prenáša súborový rozsah na stream socket cez `splice`, `epoll` používa `sendfile(2)` na rovnaký zero-copy send.
- `io_uring` podporuje fixné buffery: `register_buf_li` registruje `IORING_REGISTER_BUFFERS` s `IoSliceRaw` listou, `file_read_fixed_at` a `file_write_fixed_at` idú podľa slot indexu cez `READ_FIXED` / `WRITE_FIXED`, čím sa šetrí lock page overhead pri každom transferi; `unregister_buf_li` odhlasuje, driver deštrukcia tiež automaticky odhlasuje pred uzavretím prstencu.
- `register_buf_li` je `unsafe` metóda: počas registrácie musia adresa a dĺžka bufferu zostať platné, nesmú sa uvoľniť ani re-allocovať. `epoll` backend nemá fixnú buffer tabuľku, registrácia vráti `Unsupported`, odhlásenie je no-op.

### Krížové zostavenie pre systémy iné než Linux

Na cieľoch iných ako Linux sa driver, network a file typy neexportujú, samotné jadro crate je prázdne, čím sa zaručí, že horný workspace môže dokončiť cross-platform kompiláciu a kontrolu na macOS, Windows a iných prostrediach.
