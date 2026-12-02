# hio_posix

hio exekutatzailearen POSIX oinarri orokorra; Linux eta macOS atzeko epeek partekatzen dituzten Unix gaitasun arrunten bilduma: sistema deien berrirrikuslea, soketa helbideak eta aukerak, Unix domeinuaren sokoetak, fitxategi-sistemaren deiak eta seinale mapaketa. Linux-eko topologia detekzioa, seinale motorra, partekatutako direktorio eskaneaketa, prozesu jaiotza eta fitxategi entzunak [hio_linux_sys](https://docs.rs/hio_linux_sys)-ek ematen ditu; partekatutako memoriaren mapaketa eta haur-prozesuen ingurune-enkodieraren portagarri zatia hemen mantentzen da; blokeatutako fitxategi-ontzia eta fitxategi kontratu orokorra [hio_fsblock](https://docs.rs/hio_fsblock)-ek ematen du.

Bi sistema atzeko epen prestutasun-zikloak desberdinak dira, baina oinarrizko sistema deiek ia berdinak dira. Kode hau leku batean jartzean, atzeko epe bakoitzak bere osagai-mekanismoa soilik mantentzen du, eta nukleoko egokitzapen desberdintasunak `cfg` adarretan zentralizatuta adierazten dira.

## Ezaugarri nagusiak

- Soketa helbideak behin bakarrik enkodatu: `SockAddrBuf` Linux-eko finko luzerako helbideak eta Darwin-eko `sin_len` aurrarria aldi berean eusten die, eta bind, connect, accept eta izen-bilatzeak buffer berean partekatzen dute.
- Unix domeinuaren sokoetarako hiru kopiak ezabatu: `SockAddrUn`, `bind_fd`, `reclaim_stale` fitxategi bideak, Linux-eko abstraktu izendapen-tarteak eta hondatutako sokoetaren detekzioa bateratzen dituzte.
- Seinale mapaketa batzea: POSIX seinale zenbakiak eta `SignalKind` bihurketa bakarrik mantentzen da. Linux-eko `sigaction` kudeatzailea, pizte-deskribadun slotak eta prozesu-leroko erregistroa hio_linux_sys-ek darama; macOS-eko `kqueue`-k bere instalazio eta pasatze mekanismoa mantentzen du.
- Portagarri partekatutako memoria: `PosixShm`-k `MAP_SHARED` mapaketa, atzeko objektuaren luzera egiaztapena, deskribadun biltzea eta askatzea bateratzen ditu; sortze modua atzeko epe bakoitzak ematen du oraindik.
- Haur-prozesu oinarria: `encode_env_pair` / `build_envp` fork edo `posix_spawn` aurretik ingurune-enkodieroa burutzen du, eta `proc_kill`-k seinale estandarrak bat-batean bidaltzen du.
- Gailu ahul erregistroa: `AuxList`-k [hio_slab](https://docs.rs/hio_slab)-en `WeakHookList`-ki huts-egiteko gailuak gordetzen ditu; ziklo bakoitzean, biziko gailuak `Rc`-raigozten dira eta deitzaileari ematen zaizkie; itzulera-kudeatzaileak mailekua amaitu ondoren exekutatzen dira eta berrisartzeko zikloa baimentzen dute, hillite gailuak kaskara berailean ebakitzen dira.

## Ezaugarri kontrol-mekua

| Ezaugarri izena       | Elkarrekin aktibatutakoa | Gaitasun berria                                                                   |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Defauzta huts-ezaugarria   | Ezta       | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | Ezta       | `SockAddrBuf`, `sock_name`, osoko soketa-aukerak, ez-blokeantze konfigurazioa, entzun-laguntzak eta espritziko `sock_fionread` |
| `tcp`        | `net`    | `iov_dst` eta `class_for_hint`                                              |
| `udp`        | `net`    | Datu-pakete fluxu-motaren jasotze aukerak                                                     |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | Ezta       | POSIX irekitze/sinkronizazio/auzlagapena/aholku/hesi-tarte/esteka laguntza                                |
| `signal`     | Ezta       | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | Ezta       | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | Ezta       | `encode_env_pair`, `build_envp`, `proc_kill`                               |

Unix ez diren helburuen batek ez du modulurik konpilatzen, baina crate-ak normaldu eraikitzen jarraitzen du, osasun-espazio osoaren ebaketa egiteko erraz.

## Fitxategi antolaketa

- `src/lib.rs`: modular erakustapena eta ezaugarri kontrol-mekua.
- `src/err.rs`: akatsak harrapatzea, seinale etendurako berrirrikuslea eta baliogabeko argudiak eraikitzea.
- `src/aux.rs`: laguntza-osagai gailu erregistroa `AuxList` (oinarrizkoa `hio_slab::WeakHookList` delarik) eta pizte zerrendaren berreskuratzea.
- `src/guard.rs`: zuhurtzako deskribadun laguntzak `check_raw_fd` eta `set_cloexec`.
- `src/net.rs`: soketa helbideak, izen-bilaketak, osoko aukerak eta bidatu/jaso tamaina mailakatzea.
- `src/uds.rs`: Unix domeinuaren soketa helbideak, irekitzea, lotzea eta gerora fitxategien berreskuratzea.
- `src/fs.rs`: POSIX fitxategi eta direktorioen sistema deien laguntza.
- `src/signal.rs`: POSIX seinale zenbakiak eta seinale motak mapaketa, atzeko epe guztiek eta hio_linux_sys-ek partekatzeko.
- `src/shm.rs`: `MAP_SHARED` mapaketa eta partekatutako memoriaren deskribadun biltzea.
- `src/proc.rs`: haur-prozesuen ingurune-enkodieraketa eta seinale bidaltzea.

## Erabilerak eta interfazeak

Hona hemen adibidea, `net` ezaugarria gaituta behar da:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // IPv4 eta IPv6 helbideak behin bakarrik enkodatu, bind, connect eta accept buffer berean partekatzen dute.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Sistema deia seinale batez etendutakoan berrirrikusi; beste akatsak zuzenean itzuli.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Itxitutako deskribadunak baztertu, -1 nukleora pasatu ez dadin.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Soketa helbideak

`SockAddrBuf` Linux-eko finko luzerako helbideak eta Darwin-eko `sin_len` aurrarria aldi berean gordetzen ditu; `from_addr`, `as_ptr`, `addr_len` eta `to_addr` bind, connect, accept eta izen-bilaketak estaltzen dituzte.

### Sistema deien berrirrikuslea

`retry_eintr`-k `EINTR` itzulten denean itzula berriz exekutatzen du; `retry_eintr_size`-k `isize` itzultzen duten sistema deiek kudeatzen dituzte; beste akatsak berehala `IoError` moduan itzultzen dira, eta `interrupted` eta `would_block` berrirrikuslea prestutasunetik bereizteko erabiltzen dira.

### Deskribadun laguntzak

`check_raw_fd`-k nukleora emate aurretik itxitutako deskribadunak baztertzen ditu; `set_cloexec`-k deskribadunak ixtean askatuko den moduan markatzen du.

### Gailu ahul erregistroa

`AuxList`-k `Weak<dyn AuxDrain>`-rekin huts-egiteko gailuak izendatzen ditu; `register` sartzen du, `reclaim_idle` gaitasunaren arabera hillite gaiak ebakitzen ditu, eta `has_idle_capacity` gertaera-zikloak huts egitea behar den ikusteko erabiltzen du.
