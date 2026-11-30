[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Linuxový backend behového prostredia hio, implementovaný priamo na základe surového jadrového rozhrania `io_uring`, poskytuje jednojadrnému vykonávaciemu cyklu zisťovanie topológie, hybridné prebúdzanie, sloty pevných súborov, TCP, TLS v jadre, dávkové spracovanie UDP s agregáciou segmentov, sokety domény Unix a asynchrónne primitívy pre prácu so súbormi.

Požiadavky jadra založené na dokončení držia až do návratu vyrovnávacie pamäte a stav deskriptorov a bežné systémové vlákna nepatria žiadnemu kruhu. `hio_linux` viaže inštancie kruhov, sloty prebiehajúcich operácií a fondy vyrovnávacích pamätí na jediné pracovné jadro a medzi vláknami zdieľa iba handle prebúdenia `LinuxWake`; prebúdenie uprednostňuje zdieľaný atomický príznak bdelosti a pracovné jadrá v rovnakom procese môžu udalosť dokončenia odovzdať priamo prostredníctvom kruhu správ.

## Hlavné vlastnosti

- Jadrové rozhranie bez obaľovacej vrstvy: položky fronty odovzdávania, položky fronty dokončovania a hlavičky zdieľaného kruhu sú mapované bajt po bajte podľa ABI jadra, pričom sa kontrolujú tvrdeniami o veľkostiach a posunutiach počas kompilácie, bez obaľovacej knižnice tretej strany.
- Postupné vyjednávanie funkcií: inicializácia kruhu podľa miery podpory vo verzii jadra postupne odstraňuje príznaky pri chybe `EINVAL`; detekcia operačných kódov aj registrácia deskriptorov kruhu sa pokúšajú o aktiváciu v maximálnej možnej miere a pri chýbajúcej podpore prejdú na všeobecnú cestu.
- Hybridné prebúdzanie medzi jadrami: `LinuxWake` drží príznak bdelosti, `eventfd` a deskriptor cieľového kruhu; ak cieľové jadro nespí, nevykoná sa systémové volanie, medzi pracovnými jadrami sa uprednostňuje doručenie bez popisovača prostredníctvom `IORING_OP_MSG_RING` a bežné vlákna použijú záložný `eventfd`.
- Asynchrónne rušenie a uvoľňovanie osirelých prostriedkov: ak sa `OpFuture` zahodí počas prebiehajúcej operácie, odovzdá vlastníctvo vyrovnávacej pamäte kontextu slotu a zaradí asynchrónne zrušenie do fronty; až po oneskorenom návrate z jadra uvoľní vyrovnávaciu pamäť, požičaný blok z kruhu vyrovnávacích pamätí alebo novo prijatý deskriptor.
- Čakanie pri jednorazovom odovzdaní: prebúdzenie a opytovanie spolu s odloženým odovzdáním vstupujú do jadra cez ten istý `submit_and_wait(1, ...)`, takže kolo čakania už neplatí dodatočné systémové volanie pre odovzdanie.
- Opätovné použitie dočasných bufferov: krátke cesty otvorenia aj malé rozptýleno-sústrede prúdenie zdieľajú `ScratchPool` v ovládacom prvku; buffer cesty aj tabuľky `iovec` sa opäť používajú medzi kolami, a uvoľňovanie pri nečinnosti sa tlmití podľa limitu retencie.
- Jednorazové vyhľadávanie slotu: udalosti dokončenia použijú jeden `get_checked_mut` na súčasné overenie generácie a získanie slotu; uvoľnené alebo expirované dokončenia sa okamžite zahodia bez opätovného prehľadávania tabuľky.
- Synchronná deštrukcia: `LinuxFile` aj `LinuxSock` zdieľajú jednojadrový `Rc<OwnedFd>`, operácie v behu majú každý vlastnú kópiu; `Drop` cez predvolené `file_drop` / `sock_drop` bezpečne uvoľní v volajúcom vlákne bez zaradenia úloh do fronty.
- Podmienené uvoľňovanie pri nečinnosti: `has_dirty_reclaim` sa nastaví na pravdu iba vtedy, keď v slab blockoch objavia sa uvoľniteľné stránky, je registrovaný hook pre uvoľňovanie, alebo dočasný buffer prekročí limit retencie, takže slučka čkania môže neobmedzene blokovať bez krúženia.
- Ortogonálne členenie funkcií: `net`, `tcp`, `udp`, `uds`, `fs` a `ktls` sa kompilujú nezávisle na základe vlastných podmienok; ciele iné než Linux sa stále dajú normálne kompilovať a exportujú iba `LinuxError`.

## Podmienená kompilácia funkcií

| Názov funkcie             | Súčasne aktivuje                        | Nové schopnosti                                                                                                                                                                            |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Predvolene žiadne funkcie | Žiadne                                  | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                                                                       |
| `net`                     | Žiadne                                  | Riedka tabuľka slotov pevných súborov, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                                                                       |
| `tcp`                     | `net`                                   | Implementácia `TcpDriver`, spravovaný príjem paketov prostredníctvom kruhu vyrovnávacích pamätí (vrátane dopĺňania po `ENOBUFS`) a záložná cesta pre zápis `SEND_ZC` s nulovým kopírovaním |
| `ktls`                    | Žiadne (vyžaduje súčasne zapnutý `tcp`) | Inštalácia kľúčov `SOL_TLS` / `TCP_ULP` a `AsKtlsFd`                                                                                                                                       |
| `udp`                     | `net`                                   | Implementácia `UdpDriver`, dávkový príjem a odosielanie 64 paketov, agregácia segmentov GSO/GRO a rýchla cesta pre neblokujúce série operácií                                              |
| `uds`                     | `net`                                   | Implementácia `UdsDriver`, asynchrónne nadväzovanie spojení, príjem a odosielanie pre sokety `AF_UNIX` s cestou aj abstraktným názvom                                                      |
| `fs`                      | Žiadne                                  | `LinuxFile`, pozičné čítanie a zápis cez `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, predbežná alokácia a správa adresárov                                                                |

Pri súčasnom zapnutí `fs` a `tcp` `LinuxDriver` navyše implementuje `SendFileDriver` a pomocou fondu rúr a `splice` realizuje prenos súboru do soketu s nulovým kopírovaním.

## Usporiadanie súborov

- `src/lib.rs`: organizácia modulov, podmienená kompilácia podľa funkcií a verejné exporty koreňa crate.
- `src/error.rs`: `LinuxError` a konverzia na `io::Error`.
- `src/topo.rs`: analýza topológie `LinuxTopo` (rešpektuje kvóty cgroup/cpuset) a `LinuxClock`.
- `src/uring/abi.rs`: jadrové štruktúry `io_uring`, konštanty, `op_code` a obaľovacie funkcie systémových volaní.
- `src/uring/ring.rs`: mapovanie pamäte kruhu a posúvanie kurzorov odovzdávania a dokončovania.
- `src/uring/mod.rs`: implementácia udalostného cyklu `LinuxPlatform` a `LinuxDriver`.
- `src/wake.rs`: `LinuxWake` implementuje atómový príznak bdelosti a prebúdzanie cez `eventfd` a kruh správ.
- `src/cancel.rs`: stavový automat rušenia a uvoľňovania pre `UringOp` a `OpFuture` a primitívy časových limitov.
- `src/net.rs`: riedke sloty pevných súborov, `LinuxSock`, `UnboundSock`, `LinuxBufPool` a `NetDriver`.
- `src/bufring.rs`: kruh vyrovnávacích pamätí registrovaný v jadre `PbufRing` a recyklácia slotov.
- `src/tcp.rs`: implementácia `TcpDriver`, vektorový príjem a odosielanie a nadväzovanie spojení pomocou `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: spravovaný príjem paketov, samooprava kruhu vyrovnávacích pamätí po `ENOBUFS` a odosielanie s nulovým kopírovaním `SEND_ZC`.
- `src/ktls.rs`: štruktúry kľúčov `SOL_TLS` a `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, kódovanie a dekódovanie riadiacich správ GSO/GRO a automatický prechod na záložnú cestu pri jadrách bez podpory.
- `src/uds.rs`: `UdsDriver` a uvoľňovanie deskriptorov prijatých pre osirelé spojenia.
- `src/fs.rs`: `LinuxFile` a kompletná sada asynchrónnych primitív `FsDriver` pre súbory, adresáre a synchronizáciu.
- `src/splice.rs`: správa fondu rúr a `SendFileDriver`.
- `examples/wake_cancel.rs`: ukážka prebúdenia medzi vláknami, asynchrónnej prázdnej operácie a vrátenia vyrovnávacích pamätí po časovom limite.

## Používanie a rozhrania

Nasledujúci úplný spustiteľný príklad zodpovedá `examples/wake_cancel.rs`:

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

### Základný ovládač a prebúdzanie medzi jadrami

- `LinuxPlatform` implementuje `Platform` a prostredníctvom `new_driver` vytvára `Rc<LinuxDriver>` viazaný na aktuálne vlákno a `LinuxWake`, ktorý možno prenášať medzi vláknami.
- `LinuxDriver` implementuje `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) a poskytuje `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` ako aj metódy pozorovania stavu (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` implementuje `RemoteWake`, `wake` je určená bežným vláknam a `wake_from_core` uprednostní priame odoslanie kruhom správ, ak volajúce vlákno vlastní ovládač.
- `op_code` sprístupňuje konštanty operačných kódov `io_uring`, ktoré používajú interné sondy.

### Zisťovanie topológie a hodiny

- `LinuxTopo` implementuje `Topology`, číta systémové CPU, uzly NUMA, skupiny hyperthreadingu a obmedzenia cpuset/cgroup a umožňuje naviazanie na jadrá podľa afinity.
- `LinuxClock` implementuje `Clock` a `mono_now_ns` vracia monotónnu nanosekundovú časovú pečiatku.
- `platform::IS_NATIVE` označuje, či aktuálne zostavenie cieli na platformu Linux.

### Všeobecné sokety a tabuľka pevných súborov

Vyžaduje zapnutú funkciu `net`.

- `UnboundSock` obaluje deskriptor podkladového soketu neviazaného na konkrétny kruh `io_uring` (implementuje `AsRawFd` a `AsFd`, `domain` / `sock_type` umožňujú zistiť rodinu protokolov a typ) a pomocou `sock_adopt` ho možno migrovať na cieľové jadro.
- `LinuxSock` má pripojený voliteľný index slotu pevného súboru (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`) a pri uvoľnení vlastneného objektu automaticky odregistruje slot a zavrie deskriptor.
- `LinuxBufPool` a `LinuxManagedBuf` poskytujú prijímacie vyrovnávacie pamäte spravované stránkovými arénami; podporujú registráciu kruhu vyrovnávacích pamätí v jadre (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` implementuje `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, predvolené `sock_drop`) a poskytuje rozhranie pre pozorovanie a opytovanie pevnej tabuľky súborov (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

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

- Po zapnutí funkcie `fs` sa exportuje `LinuxFile` (`raw_fd` a `AsRawFd`), `LinuxDriver` implementuje `FsDriver` a poskytuje detekciu `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` aj `SyncMode::Barrier` využívajú `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, predvolené `file_drop`, ako aj `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Pri súčasnom zapnutí `fs` a `tcp` `LinuxDriver` implementuje `SendFileDriver::send_file_raw`, ukladá do medzipamäte páry rúr pre jednotlivé jadrá a prostredníctvom `splice` asynchrónne prenáša rozsah súboru do prúdového soketu.

### Krížové zostavenie pre systémy iné než Linux

V cieľových systémoch iných než Linux sa neexportujú typy ovládačov, sietí ani súborov; zachované sú iba `LinuxError` a `From<LinuxError> for io::Error`, čo zaručuje, že nadradený pracovný priestor možno v prostrediach macOS, Windows a podobne skompilovať a skontrolovať naprieč platformami.
