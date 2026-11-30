[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Linuxový backend běhového prostředí hio, implementovaný přímo na syrovém jádrovém rozhraní `io_uring`, poskytující smyčce provádění na jednom jádru detekci topologie, hybridní probuzení, pevné sloty souborů, TCP, jádrové TLS, UDP dávkování a agregaci segmentů, unixové doménové sockety a asynchronní souborové prvooperace.

Jádrové požadavky typu completion drží buffere i stav deskriptorů až do svého dokončení, běžné systémové vlákna však nepatří žádnému prstenci. `hio_linux` připíná instance prstenců, letící sloty a pooly bufferů na jediné pracovní jádro a mezi vlákny sdílí pouze úchyt probuzení `LinuxWake`; probuzení dává přednost sdílenému atomickému příznak bdělosti, pracovní jádra ve stejném procesu mohou dokončené události odesílat přímo přes zpravovací prstenec.

## Klíčové vlastnosti

- Jádrové rozhraní bez obalu: položky fronty odesílání, položky fronty dokončení a sdílené záhlaví prstence jsou po bajt mapovány podle jádrového ABI, ověřovány kompilačními tvrzeními o velikosti a posunech, bez obalovacích knihoven třetích stran.
- Postupná dohoda o vlastnostech: inicializace prstence se podle míry podpory dané verze jádra vrací na flagy `EINVAL`, detekce operátorů a registrace deskriptorů prstence se usilovně povolují a při nedostupnosti se vrací na univerzální cestu.
- Hybridní probuzení napříč jádry: `LinuxWake` drží příznak bdělosti, `eventfd` a deskriptor cílového prstence; pokud cílové jádro nespí, systémové volání se neprovádí, napříč pracovními jádry se dává přednost bezúchytové odeslance `IORING_OP_MSG_RING`, běžná vlákna se vrací na `eventfd`.
- Asynchronní zrušení a úklid osiřelých: `OpFuture` při zahození v letícím stavu předá vlastnictví bufferů slotovému kontextu a zařadí asynchronní zrušení, po zpožděném vrácení jádra se uvolňují buffere, zapůjčené bloky prstence bufferů nebo nové příjmové deskriptory.
- Jednorázové odeslání s čekáním: rozbuzení pollů i odložené odeslání společně s jediným `submit_and_wait(1, ...)` vstupují do jádra; čekací kolo již neplatí za odeslání navíc jedno systémové volání.
- Opětivé použití dočasného bufferu: otevírání krátké cesty i malé operace scatter-gather sdílejí `ScratchPool` v ovladači; buffer cesty i tabulka `iovec` se opakovaně používají v každém kole, při nečinnosti se uvolňují s omezením dle limitu výdrže.
- Jednorázové vyhledání slotu: události dokončení jedním `get_checked_mut` zároveň ověří generaci a získají slot; uvolněné či expirované dokončení se okamžitě zahodí, bez opakování dotazu v tabulce.
- Synchronní destrukce: `LinuxFile` a `LinuxSock` sdílejí jedno `Rc<OwnedFd>`; každá probíhající operace drží klon. `Drop` přes výchozí `file_drop` / `sock_drop` v volajícím vlákně uvolní způsobem bezpečným vůči ukončení operací, bez zařazení úlohy do fronty.
- Podmíněné uvolnění při nečinnosti: `has_dirty_reclaim` se nastaví na pravdivo pouze, pokud se v slabu objeví uvolnitelné stránky, jsou-li registrovány hooky pro uvolnění, nebo překročí dočasné buffery limit výdrže; smyčka nečinnosti tak může neomezeně blokovat, aniž by se marně točila.
- Ortogonální řezy vlastností: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` se při kompilaci samostatně ovládají; nelinuxové cíle se stále správně kompilují, exportuje se pouze `LinuxError`.

## Bránění vlastností

| Název vlastnosti          | Souvisle zapnuté                | Nové možnosti                                                                                                                    |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Výchozí prázdná vlastnost | Žádné                           | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                             |
| `net`                     | Žádné                           | Rídka tabulka pevných slotů souborů, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                               |
| `tcp`                     | `net`                           | Implementace `TcpDriver`, příjem řízený prstencem bufferů (včetně doplnění při `ENOBUFS`) a fallback zero-copy zápisu `SEND_ZC`  |
| `ktls`                    | Žádné (vyžaduje současně `tcp`) | Instalace klíčů `SOL_TLS` / `TCP_ULP` a `AsKtlsFd`                                                                               |
| `udp`                     | `net`                           | Implementace `UdpDriver`, dávkové odesílání a příjem 64 datagramů, GSO/GRO agregace segmentů a neblokující burst fast-path       |
| `uds`                     | `net`                           | Implementace `UdsDriver`, asynchronní vytváření spojení a odesílání/příjem socketů s cestičkou `AF_UNIX` a abstraktním namespace |
| `fs`                      | Žádné                           | `LinuxFile`, `FsDriver` bodové čtení/zápis, `O_DIRECT`, `fsync`/`fdatasync`, předalokace a správa adresářů                       |

Při současném zapnutí `fs` a `tcp` navíc `LinuxDriver` implementuje `SendFileDriver`, pomocí poolu rour přenáší data ze souboru do socketu zero-copy prostřednictvím `splice`.

## Rozložení souborů

- `src/lib.rs`: organizace modulů, bránění vlastností a veřejné exporty kořene crate.
- `src/error.rs`: `LinuxError` a konverze do `io::Error`.
- `src/topo.rs`: `LinuxTopo` analýza topologie (s ohledem na kvóty cgroup/cpuset) a `LinuxClock`.
- `src/uring/abi.rs`: jádrové struktury `io_uring`, konstanty, `op_code` a obaly systémových voleb.
- `src/uring/ring.rs`: paměťové mapování prstence, posun kurzorů odesílání a dokončení.
- `src/uring/mod.rs`: implementace událostní smyčky `LinuxPlatform` a `LinuxDriver`.
- `src/wake.rs`: atomický příznak bdělosti, `eventfd` a implementace probuzení přes zpravovací prstenec `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` – stavový automat pro úklid zrušení a prvooperace časového limitu.
- `src/net.rs`: řídké pevné sloty souborů, `LinuxSock`, `UnboundSock`, `LinuxBufPool` a `NetDriver`.
- `src/bufring.rs`: jádrově registrovaný prstenec bufferů `PbufRing` a recyklace slotů.
- `src/tcp.rs`: `TcpDriver`, vektorové odesílání a příjem a `MSG_FASTOPEN` vytváření spojení.
- `src/tcp_zc.rs`: příjem řízený prstencem bufferů, self-healing při `ENOBUFS` a `SEND_ZC` zero-copy odesílání.
- `src/ktls.rs`: struktury klíčů `SOL_TLS` a `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, kódování a dekódování ovládacích zpráv GSO/GRO a automatický fallback při nepodpíraném jádře.
- `src/uds.rs`: `UdsDriver` a recyklace deskriptorů příjmu osiřelých spojení.
- `src/fs.rs`: `LinuxFile` a `FsDriver` – kompletní sada asynchronních souborových, adresářových a synchronizačních prvooperací.
- `src/splice.rs`: správa poolu rour a `SendFileDriver`.
- `examples/wake_cancel.rs`: demonstrace probuzení napříč vlákny, asynchronních no-op a vrácení bufferů s časovým limitem.

## Použití a rozhraní

Níže uvedený kompletně spustitelný příklad odpovídá `examples/wake_cancel.rs`:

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

### Základní ovladač a probuzení napříč jádry

- `LinuxPlatform` implementuje `Platform`, prostřednictvím `new_driver` vytváří `Rc<LinuxDriver>` vázané na aktuální vlákno a `LinuxWake` přenosný napříč vlákny.
- `LinuxDriver` implementuje `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) a nabízí `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` i metody pro sledování stavu (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` implementuje `RemoteWake`, `wake` slouží běžným vláknům, `wake_from_core` při držení ovladače volajícím vláknem dává přednost přímé odeslance přes zpravovací prstenec.
- `op_code` vystavuje konstanty operátorových kódů `io_uring` používané vnitřními sondami.

### Detekce topologie a hodiny

- `LinuxTopo` implementuje `Topology`, čte systémová CPU, NUMA uzly, hyperthreading skupiny a omezení cpuset/cgroup a poskytuje jádrové vázání podle afinity.
- `LinuxClock` implementuje `Clock`, `mono_now_ns` vrací monotonní nanosekundové časové razítko.
- `platform::IS_NATIVE` označuje, zda aktuální build je cílen na linuxovou platformu.

### Všeobecné sockety a pevná tabulka souborů

Vyžaduje zapnutí vlastnosti `net`.

- `UnboundSock` zabalí podsoketový deskriptor nezvázaný na konkrétní prstenec `io_uring` (implementuje `AsRawFd` a `AsFd`, `domain` / `sock_type` zobrazují protokolovou rodinu a typ), lze migrovat na cílové jádro prostřednictvím `sock_adopt`.
- `LinuxSock` nese volitelný index pevného slotu souboru (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), při destrukci vlastnictví automaticky odregistruje slot a uzavře deskriptor.
- `LinuxBufPool` a `LinuxManagedBuf` poskytují správu příjmových bufferů podle stránkové arény; podporují registraci jádrového prstence bufferů (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` implementuje `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, výchozí `sock_drop`) a nabízí rozhraní pro sledování pevné tabulky souborů i polls (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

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

- Po zapnutí funkce `fs` se exportuje `LinuxFile` (`raw_fd` i `AsRawFd`), `LinuxDriver` implementuje `FsDriver` a nabízí detekci `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` i `SyncMode::Barrier` přes `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, výchozí `file_drop` a `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Při současném zapnutí `fs` a `tcp` implementuje `LinuxDriver` `SendFileDriver::send_file_raw`, mezipaměťuje párové roury v jádře a asynchronně přenáší souborové rozmezí do streamového socketu pomocí `splice`.

### Nelinuxové křížové buildy

U nelinuxových cílů se neexportují ovladače, síťové ani souborové typy, zachovává se pouze `LinuxError` a `From<LinuxError> for io::Error`, čímž se zajišťuje, že horní workspace může dokončit křížplatformové kompilace a kontroly v prostředí macOS, Windows atd.
