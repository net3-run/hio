[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Linux backend hio runtimea, izravno implementiran na sirovom sučelju jezgre `io_uring`, pruža jednobjedrnoj izvršnoj petlji detekciju topologije, hibridno buđenje, fiksne datotečne slotove, TCP, TLS u jezgri, UDP obradu u serijama i agregaciju segmenata, Unix domenske utike te asinkronske datotečne primitive.

Dovršavajuće upitve jezgre drže stanje bufera i deskriptora sve dok se ne vrate, dok obični sustavni prozori ne pripadaju nijednom prstenu. `hio_linux` fiksira instanciju prstena, slotove u toku i bazen bufera na jednu radnu jezgru, dijeleći među prozorima isključivo ručku za buđenje `LinuxWake`; buđenje prioritetno prolazi kroz dijeljeni atomska zastavu probuđenosti, a radne jezgre istog procesa mogu izravno dostaviti događaje dovršetka putem prstena poruka.

## Ključna značajka

- Sučelje jezgre bez omota: stavke reda za slanje, stavke reda za dovršetak i zajedničke zaglavlja prstena mapirane su bajt-po-bajt prema ABI jezgre, provjerene kompilacijskim assertionima veličine i pomaka, bez korištenja omotnih biblioteka trećih strana.
- Postupno pregovaranje značajki: inicijalizacija prstena vraća se na `EINVAL` zastave prema razini podrške verzije jezgre; otkrivanje operacijskih kodova i registracija deskriptora prstena aktiviraju se najbolje moguće te se u nedostatku vraćaju na opću stazu.
- Hibridno međujezgrno buđenje: `LinuxWake` drži zastavu probuđenosti, `eventfd` i deskriptor ciljanog prstena; ako ciljna jezgra ne spava, ne aktivira se poziv sustava, a dostava između radnih jezgri prioritetno koristi `IORING_OP_MSG_RING` dostavu bez ručke, dok obični prozori vraćaju se na `eventfd`.
- Asinkrono poništavanje i prikupljanje osiđenih: `OpFuture` u stanju u toku priprema vlasništvo nad buferom u kontekst slotova i postavlja asinkrono poništavanje na red; nakon kasnijeg povratka jezgre oslobađaju se bufri, posuđeni blokovi prstena bufera ili novi primljeni deskriptori.
- Jedna predaja s čekanjem: cikličko ispitivanje buđenja i privremeno pohranjene predaje ulaze u jezgru istim pozivom `submit_and_wait(1, ...)`, pa krug čekanja više ne zahtijeva dodatni sistemski poziv za predaju.
- Ponovna upotreba privremenih međuspremnika: otvaranje kratkih putanja i male operacije raspršenog prijenosa zajednički koriste `ScratchPool` unutar upravljačkog programa; međuspremnici putanja i tablice `iovec` ponovno se upotrebljavaju kroz krugove, a u mirovanju se višak postupno oslobađa do gornje granice zadržavanja.
- Jedno traženje slota: događaj završetka jednim pozivom `get_checked_mut` istodobno provjerava generaciju i dohvaća slot; završetci za oslobođene ili zastarjele slotove izravno se odbacuju, bez ponovljenog pretraživanja tablice.
- Sinkrona destrukcija: `LinuxFile` i `LinuxSock` dijele `Rc<OwnedFd>` za rad na jednoj jezgri, a svaka operacija u tijeku drži vlastiti klon; `Drop` putem zadanih `file_drop` / `sock_drop` u niti pozivatelja otkazuje i sigurno oslobađa, bez stavljanja zadataka u red čekanja.
- Uvjetni povrat resursa u mirovanju: `has_dirty_reclaim` postavlja se na istinito samo kada u slabu postoje stranice pogodne za povrat, kada je registriran hook za povrat ili kada privremeno pohranjeni međuspremnici premaše gornju granicu zadržavanja; petlja u mirovanju stoga može blokirati neograničeno dugo, a da se pritom ne vrti u prazno.
- Ortogonalni rezovi značajki: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` — svaki neovisno kontroliran kompilacijskim flagom; ciljevi van Linuxa i dalje se ispravno kompiliraju, izvozeći samo `LinuxError`.

## Kontrola značajki

| Ime značajke           | Uz to uključeno                      | Novi kapaciteti                                                                                                                           |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Zadana prazna značajka | Nijedan                              | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                      |
| `net`                  | Nijedan                              | Rjeđaka fiksna datotečna slot tablica, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                      |
| `tcp`                  | `net`                                | Implementacija `TcpDriver`, upravljanje primanjem prstena bufera (uključujući `ENOBUFS` dopunu) i `SEND_ZC` zero-copy pisanje s povratkom |
| `ktls`                 | Nijedan (potrebno uključiti i `tcp`) | Instalacija ključeva `SOL_TLS` / `TCP_ULP` i `AsKtlsFd`                                                                                   |
| `udp`                  | `net`                                | Implementacija `UdpDriver`, serijsko slanje/primanje 64 paketa, GSO/GRO agregacija segmenata i neblokirajući brzi put za burstove         |
| `uds`                  | `net`                                | Implementacija `UdsDriver`, asinkrono povezivanje i slanje/primanje putem `AF_UNIX` staza i apstraktnih imenih prostora utika             |
| `fs`                   | Nijedan                              | `LinuxFile`, `FsDriver` s pozicijskim čitanjem/pisanjem, `O_DIRECT`, `fsync`/`fdatasync`, prealokacija i upravljanje direktorijima        |

Kada se istovremeno uključe `fs` i `tcp`, `LinuxDriver` dodatno implementira `SendFileDriver`, koristeći bazen cijevi za zero-copy prijenos datoteke do utika putem `splice`.

## Raspored datoteka

- `src/lib.rs`: organizacija modula, kontrola značajki i javni izvozi korijena cratea.
- `src/error.rs`: `LinuxError` i konverzija u `io::Error`.
- `src/topo.rs`: `LinuxTopo` analiza topologije (poštivanje kvota cgroup/cpuset) i `LinuxClock`.
- `src/uring/abi.rs`: strukture jezgre `io_uring`, konstante, `op_code` i omotavanje poziva sustava.
- `src/uring/ring.rs`: memorijsko mapiranje prstena, napredak pokazivača za slanje i dovršetak.
- `src/uring/mod.rs`: implementacija petlje događaja za `LinuxPlatform` i `LinuxDriver`.
- `src/wake.rs`: atomska zastava probuđenosti, `eventfd` i implementacija buđenja prstena poruka `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` — automati stanja za poništavanje i prikupljanje te primitive za istek vremena.
- `src/net.rs`: rjeđki fiksni datotečni slotovi, `LinuxSock`, `UnboundSock`, `LinuxBufPool` i `NetDriver`.
- `src/bufring.rs`: prsten bufera registriran u jezgri `PbufRing` i povratak slotova.
- `src/tcp.rs`: `TcpDriver`, vektorsko slanje/primanje i povezivanje putem `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: upravljanje primanjem paketa, samo-iscjeljivanje `ENOBUFS` prstena bufera i `SEND_ZC` zero-copy slanje.
- `src/ktls.rs`: strukture ključeva `SOL_TLS` i `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, kodiranje/dekodiranje GSO/GRO kontrolnih poruka i automatski povlak na neupotrebljivom jezgri.
- `src/uds.rs`: `UdsDriver` i povratak deskriptora za primanje osiđenih veza.
- `src/fs.rs`: `LinuxFile` i `FsDriver` — kompletan set asinkronih datotečnih, direktorijskih i sinkronizacijskih primitiva.
- `src/splice.rs`: upravljanje bazenom cijevi i `SendFileDriver`.
- `examples/wake_cancel.rs`: demo međuprozorskog buđenja, asinkronog praznog opsega i povratka bufera pri isteku vremena.

## Korištenje i sučelje

Sljedeći potpuni pokretljivi primjer odgovara `examples/wake_cancel.rs`:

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

### Osnovni driver i međujezgrno buđenje

- `LinuxPlatform` implementira `Platform`, putem `new_driver` stvara vezu s trenutnim prozorom `Rc<LinuxDriver>` i `LinuxWake` koji se može prenijeti između prozora.
- `LinuxDriver` implementira `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) te pruža `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` i metode za uvid u stanje (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` implementira `RemoteWake`; `wake` namijenjen je običnim prozorima, dok `wake_from_core` pri držanju drivera u pozivnom prozoru prioritetno koristi izravnu dostavu prstena poruka.
- `op_code` izlaže konstante `io_uring` operacijskih kodova koje koristi unutarnja sonda.

### Detekcija topologije i satnica

- `LinuxTopo` implementira `Topology`, čita CPU sustava, NUMA čvorove, skupove hyperthreadinga te ograničenja cpuset/cgroup i pruža vezanje afinosti jezgri.
- `LinuxClock` implementira `Clock`; `mono_now_ns` vraća monotonu nanosekundnu vremensku oznaku.
- `platform::IS_NATIVE` označava je li trenutna izgradnja namijenjena Linux platformi.

### Opći utici i fiksna datotečna tablica

Potrebno uključiti značajku `net`.

- `UnboundSock` omota bazijski deskriptor utika koji nije vezan na konkretni `io_uring` prsten (implementira `AsRawFd` i `AsFd`; `domain` / `sock_type` za uvid u obitelj protokola i tip); može se premijestiti na ciljanu jezgru putem `sock_adopt`.
- `LinuxSock` nosi opcioni indeks fiksne datotečne slotove (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`); s destrukcijom vlasništva automatski poništava slot i zatvara deskriptor.
- `LinuxBufPool` i `LinuxManagedBuf` pružaju upravljanje primjima bufera po stranici turnira; podržava registraciju prstena bufera jezgri (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` implementira `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, zadani `sock_drop`) te pruža sučelja za uvid u tablicu fiksnih datoteka i za cikličko ispitivanje (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### TCP prijenos i šifriranje jezgre

- Nakon uključivanja značajke `tcp`, `LinuxDriver` implementira `TcpDriver`, pokrivajući `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (podrška za TFO povezivanje), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`.
- Kada se istovremeno uključe `tcp` i `ktls`, izvoze se `install_ktls_key`, konstante `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` te strukture serije `TlsCryptoInfo`; `LinuxSock` omogućuje upotrebu `AsKtlsFd` za ugradnju ključeva za slanje/primanje u jezgru.

### UDP obrada u serijama i agregacija segmenata

Potrebno uključiti značajku `udp`.

- `LinuxDriver` implementira `UdpDriver`, uključujući sinkrono podešavanje (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinkrono slanje/primanje pojedinačnih i serijskih paketa (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) i neblokirajući brzi put (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Gornja granica po seriji je 64 datagrama; GSO gornja granica opterećenja po paketu konvergira po obitelji protokola na 65507 bajtova za IPv4 / 65487 bajtova za nativni IPv6 (nakon neuspjeha sonde `gso_max_seg` ili eskalacije vraća 1); kada jezgra ne podržava `UDP_SEGMENT` ili prijavljuje pogrešku prekoračenja, automatski se dijeli ili prebacuje na put `sendmmsg`.

### Unix domenski utici

Potrebno uključiti značajku `uds`.

- `LinuxDriver` implementira `UdsDriver`, pružajući `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`, s podrškom za staze i apstraktne imenske prostore utika.

### Operacije s datotekama i zero-copy slanje

- Kad je omogućena značajka `fs`, izvozi se `LinuxFile` (`raw_fd` i `AsRawFd`), `LinuxDriver` implementira `FsDriver` i pruža provjeru `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` i `SyncMode::Barrier` koriste `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, zadani `file_drop`, te `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` i `fs_read_dir`.
- Kada se istovremeno uključe `fs` i `tcp`, `LinuxDriver` implementira `SendFileDriver::send_file_raw`, kešira parne cijevi unutar jezgre i putem `splice` asinkrono prenosi datotečni raspon do stream utika.

### Kroz-platformska izgradnja van Linuxa

Na ciljima van Linuxa ne izvoze se driveri, mrežni ni datotečni tipovi; čuvaju se samo `LinuxError` i `From<LinuxError> for io::Error`, osiguravajući da viši radni prostori mogu dovršiti kroz-platformsko kompiliranje i provjere u okruženjima poput macOS i Windows.
