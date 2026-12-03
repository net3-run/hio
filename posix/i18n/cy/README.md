# hio_posix

Yr adeilad POSX cyffredin ar gyfer gweithredfa hio, yn cydgraffau galluoedd Unix cyffredin a rannir gan y bannau cefn Linux a macOS: ailarchwilio galwadau system, cyfeiriadau a opsiynau sôcet, sôcetau parth Unix, galwadau system ffeil a mapio signalau. Targanu topoleg unigol i Linux, engine signalau, rhoi cyflymiad cyfeiriadur, deilliad proses a gwyliwyr ffeil sydd yn cael eu darparu gan [hio_linux_sys](https://docs.rs/hio_linux_sys); mae'r rhannau trosglwyddadwy o fapio cof rhannol a chodio amgylchedd sub-proses yn cael eu cadw yma; mae pâr ffeil gwrthdaliwyr a chytundeb ffeil cyffredin yn cael eu darparu gan [hio_fsblock](https://docs.rs/hio_fsblock).

Mae cylchoedd parhad y ddau fan cefn system yn wahanol, ond mae'r galwadau system isefn yn agos at anghyffredinol. Mae rhoi'r cod hyn mewn lle unig, gan gadw i bob ban cefn ei fecanwaith gorffen ei hun, a chynrychioli gwahaniaethau addasu'r cnewyllyn mewn gangennau `cfg` ganolbwyntiol.

## Nodweddion craidd

- Codio cyfeiriad sôcet unwaith: mae `SockAddrBuf` yn cefnogaeth cyfeiriadau hyfer Linux a pherffex `sin_len` Darwin ar y cyd, ac yn defnyddio ar gyfer bind, connect, accept a holi enwau.
- Dileu tri copïau sôcet parth Unix: mae `SockAddrUn`, `bind_fd`, `reclaim_stale` yn trin llwybrau ffeil, gofod enwau cyfochrog Linux a darganfod sôcetau a thorodd ar eu hidlo.
- Mapio signalau unedig: dim ond un copïau o newid rhifau signalau POSIX a `SignalKind`. Mae proseswr `sigaction` Linux, slotau gollyngiad a chofrestr lefel proses yn cael eu cario gan hio_linux_sys; mae `kqueue` macOS yn dal i gadw ei fecanwaith gosod a chymryd ei hun.
- Cof rhannol trosglwyddadwy: mae `PosixShm` yn uno mapio `MAP_SHARED`, dilysuo hyd gwrthlythrennol, casglu a rhyddhau dodescribwr, ond mae'r ffordd o greu yn parhau i'w darparu gan y bannau cefn.
- Adeilad sub-proses: mae `encode_env_pair` / `build_envp` yn gorffen codio amgylchedd cyn fork neu `posix_spawn`, mae `proc_kill` yn lwytho signalau safonol yn unedig.
- Cofrestr croci gwan: mae `AuxList` yn defnyddio `WeakHookList` [hio_slab](https://docs.rs/hio_slab) i storio croci drain, gan uwchraddio croci byw i `Rc` bob tro i'w roi i'r alwdd; mae croci yn gweithredu ar ôl i boriad orfodol dychwelyd, yn gael cylchdroi mewnol, ac mae croci marw yn cael eu tynnu ar yr un drafod.

## Gatoiadau nodweddion

| Enw nodwedd       | Agor ynghyd | Galluoedd newydd                                                                   |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Nodwedd ddewin wag   | Dim       | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | Dim       | `SockAddrBuf`, `sock_name`, opsiynau sôcet rhif, ffurfweddiad di-wrthdaloedd, cynorthwyywr gwrando a `sock_fionread` clir |
| `tcp`        | `net`    | `iov_dst` a `class_for_hint`                                              |
| `udp`        | `net`    | Opsiwn derbyn dosbarth llif datagrammau                                                     |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | Dim       | Cynorthwyydd agor/cydraddwyo/parhau/argymell/llwch ystod/dolen POSIX                                |
| `signal`     | Dim       | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | Dim       | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | Dim       | `encode_env_pair`, `build_envp`, `proc_kill`                               |

Nid yw targeddi sydd dim yn Unix yn cyfrifo unrhyw foddol, mae'r crate yn parhau i godi'n normal, gan roi cyfle i wirio slice ar gyfer y gweithle gyfan.

## Trefn ffeiliau

- `src/lib.rs`: trefnu modlau a gatoiadau nodweddion.
- `src/err.rs`: dal gwallau, ailarchwilio torri signalau a chynllunio parametrau gwan.
- `src/aux.rs`: cofrestr croci gorffenolaid cynorthwyydd `AuxList` (yn seiliedig ar `hio_slab::WeakHookList`) a chadarnhau rhestr gollyngiad.
- `src/guard.rs`: cynorthwyydd dodescribwr craidd `check_raw_fd` a `set_cloexec`.
- `src/net.rs`: cyfeiriadau sôcet, holi enwau, opsiynau rhif a graddio maint anfon/derbyn.
- `src/uds.rs`: cyfeiriadau sôcet parth Unix, agor, parhau a chasglu ffeiliau sydd wedi goroesi.
- `src/fs.rs`: cynorthwyydd galwadau system ffeil a chyfeiriadur POSIX.
- `src/signal.rs`: mapio rhifau signalau POSIX a math signalau, ar gyfer pob ban cefn a hio_linux_sys.
- `src/shm.rs`: mapio `MAP_SHARED` a chasglu dodescribwr cof rhannol.
- `src/proc.rs`: codio amgylchedd sub-proses a lwytho signalau.

## Defnydd a rhyngwyneb

Mae'r enghreifftiau canlynol yn gofyn i `net` fod wedi'i agor:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Codio cyfeiriad IPv4 a IPv6 unwaith, defnyddio'r un buffer ar gyfer bind, connect, accept.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Ailarchwilio pan fydd galwad system wedi'i thorri gan signal, dychwelyd gwallau eraill fel y maen nhw.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Gwrthod dodescribwr sydd wedi'i cau, i osgoi rhoi -1 i'r cnewyllyn.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Cyfeiriadau sôcet

Mae `SockAddrBuf` yn cynnwys cyfeiriadau hyfer Linux a pherffex `sin_len` Darwin ar y cyd, mae `from_addr`, `as_ptr`, `addr_len` a `to_addr` yn amgylchynu bind, connect, accept a holi enwau.

### Ailarchwilio galwadau system

Mae `retry_eintr` yn ail-ran glosb pan fydd `EINTR` wedi'i dychwelyd, mae `retry_eintr_size` yn trin galwadau system sy'n dychwelyd `isize`; gwallau eraill yn cael eu dychwelyd yn syth fel `IoError`, defnyddir `interrupted` a `would_block` i wahanu rhwng ailarchwilio a pharhad.

### Cynorthwyydd dodescribwr

Mae `check_raw_fd` yn gwrthod dodescribwr sydd wedi'i cau cyn ei roi i'r cnewyllyn, mae `set_cloexec` yn nodi dodescribwr fel "cau ar gau".

### Cofrestr croci gwan

Mae `AuxList` yn defnyddio `Weak<dyn AuxDrain>` i dylifa croci drain, mae `register` yn ychwanegu, mae `reclaim_idle` yn torri eitemau marw yn ôl cynhwysedd, mae `has_idle_capacity` yn rhoi i'r cylch digwyddiadau beth i benderfynu a oes angen drain neu na.
