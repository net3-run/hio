# hio_posix

Basa hevpar a POSIX-a hio runtime, hêzên Unix ên asayî yên di navbera backendên Linux û macOS de hevpar de li vir tên berhevkirin: dubarekirina bîlêkerên sîstemê, adres û hilbijartinên soketê, soketên qada Unix, bîlêkerên sîstema pelan û nêzîkbûna sînyalan. Anîna topolojiya tenê ya Linux, motorê sînyalan, skannkirina berhemî ya pelikan, çêkirina per-procês û lûtandina pelan ji [hio_linux_sys](https://docs.rs/hio_linux_sys) tên peydakirin; beşa veguherbar a nêzîkbûna bîra hevpar û kodkirina hawîra per-procês li vir tên bimandin; koma pelan a asteng û peymana pelan a gehankî ji [hio_fsblock](https://docs.rs/hio_fsblock) tên peydakirin.

Xelekên amadebûnê yên du backendên sîstemê cuda ne, lê bîlêkerên sîstemê yên binîn hema heman in. Ev kod li yek cih tên danîn, backend tenê mekanîzma temamkirina xwe ya taybet dihêlin, cudaîya guncandina kernekê bi serşoya `cfg` bi navendî tê xuyakirin.

## Taybetmendiyên bingehîn

- Yek car kodkirina adresa soketê: `SockAddrBuf` hem adresa dirêjî-sabit a Linux û hem pêşgirta `sin_len` a Darwin piştgirî dike, bind, connect, accept û pirsên navê bi hev re tên bikaranîn.
- Jêbirina sê kopyaya soketên qada Unix: `SockAddrUn`, `bind_fd`, `reclaim_stale` bi yekgirtî rêyên pelan, qada navê abstrakt a Linux û lûtandina soketên mayî bi hev ve birêve dibin.
- Yekkirina nêzîkbûna sînyalan: Veguherandina hejmara sînyalên POSIX bo `SignalKind` tenê yek car tê parastin. Destnîşankerê `sigaction` a Linux, cihê nîşandewerên jiyandinê û qeyda asta procêsê ji hio_linux_sys tên bar kirin; `kqueue` ya macOS mekanîzma sazkirin û veguhastina xwe dihêlê.
- Bîra hevpar a veguherbar: `PosixShm` nêzîkbûna `MAP_SHARED`, sînîfkirina dirêjîya objektê paşerojî, girtin û berdana nîşandeweran bi yekgirtî dike, awayê çêkirinê hîn jî ji hêla her backend ve tên peydakirin.
- Basa per-procêsê: `encode_env_pair` / `build_envp` kodkirina hawîrê berî fork an `posix_spawn` temam dike, `proc_kill` sînyalên standart bi yekgirtî dihîne.
- Qeyda lêzgîn-dest: `AuxList` bi `WeakHookList` ya [hio_slab](https://docs.rs/hio_slab) lêzgînên valakirinê dihêle, her xelekê lêzgînên zindî bilind dike bo `Rc` û dide aliyê bîlêker; callbacks piştî dawîbûna veqetandinê tên çalakkirin, dikarin vegerin xelekê, lêzgînên mirî bi heman valakirinê tên jêbirin.

## Deryanên taybetmendiyê

| Navê taybetmendî | Wekî hev vedibire | Hêzên nû                                                                      |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Taybetmendîya bijînî ya vala | Na | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | Na       | `SockAddrBuf`, `sock_name`, hilbijartinên soketê yên hejmarî, ceribandina ne-asteng, alîkariya girtinê û `sock_fionread` ya vekinî |
| `tcp`        | `net`    | `iov_dst` û `class_for_hint`                                              |
| `udp`        | `net`    | Hilbijartina wergirtina cureya herikînê ya datagram                       |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | Na       | Alîkarîyên vebûn/hevsengî/peşveqetandin/şîret/girtina berevî/girêdan a POSIX |
| `signal`     | Na       | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | Na       | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | Na       | `encode_env_pair`, `build_envp`, `proc_kill`                               |

Armanca ne-Unix tu modûlê nakompîl dike, crate hîn jî bi asayî tên çêkirin, ji bo kontrolkirina parçeyî ya tevahî qeraxa karê hêsan e.

## Ralçandina pelan

- `src/lib.rs`: Rêzkirina modûlan û deryanên taybetmendiyê.
- `src/err.rs`: Girtina xelean, dubarekirina qutbûna sînyalê û çêkirina argumentên ne-destûr.
- `src/aux.rs`: Qeyda lêzgînên temamkirina alîkar `AuxList` (binyat `hio_slab::WeakHookList`) û vegerandina lîsteya jiyandinê.
- `src/guard.rs`: Alîkarîyên nîşandewerên xeterîn `check_raw_fd` û `set_cloexec`.
- `src/net.rs`: Adresên soketê, pirsên navê, hilbijartinên hejmarî û pûçandina mezinahîya şandin-wergirtinê.
- `src/uds.rs`: Adresên soketên qada Unix, vebûn, girêdan û vegerandina pelên mayî.
- `src/fs.rs`: Alîkarîyên bîlêkerên sîstemê yên pel û pelikên POSIX.
- `src/signal.rs`: Nêzîkbûna hejmara sînyalên POSIX bi cureya sînyalan, ji bo bikaranîna hevpar a her backend û hio_linux_sys.
- `src/shm.rs`: Nêzîkbûna `MAP_SHARED` û girtina nîşandewerên bîra hevpar.
- `src/proc.rs`: Kodkirina hawîra per-procêsê û hînandina sînyalan.

## Bikaranîn û rûyê

Nerînên jêrîn hewceya vekirina taybetmendîya `net` e:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Yek car kodkirina adresa IPv4 û IPv6, bind, connect, accept heman bufferê bi hev re bikar tînin.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Dema bîlêkerê sîstemê ji aliyê sînyal ve tê qutkirin, dubare dike; xeleanên din wekî heman vedigerin.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Nîşandewerên girtî neqabûl dike, da ku -1 neyê dayîna kernekê.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Adresa soketê

`SockAddrBuf` hem adresa dirêjî-sabit a Linux û hem pêşgirta `sin_len` a Darwin dihêle, `from_addr`, `as_ptr`, `addr_len` û `to_addr` bind, connect, accept û pirsên navê distên.

### Dubarekirina bîlêkerên sîstemê

`retry_eintr` dema `EINTR` vedigere, klozûrê dubare dike; `retry_eintr_size` bîlêkerên sîstemê yên ku `isize` vedigerin dike; xeleanên din bi serê xwe bi `IoError` vedigerin, `interrupted` û `would_block` ji bo cudakirina dubarekirin û amadebûnê tên bikaranîn.

### Alîkarîyên nîşandewerê

`check_raw_fd` berî dayîna kernekê nîşandewerên girtî neqabûl dike, `set_cloexec` nîşandewerê wekî "girtin-dem-çalak" nîşan dike.

### Qeyda lêzgîn-dest

`AuxList` bi `Weak<dyn AuxDrain>` lêzgînên valakirinê qeyd dike, `register` zêde dike, `reclaim_idle` bi kapasîteyê termên mirî jê dike, `has_idle_capacity` ji bo xeleka bûyeran dîtin ma hewceya valakirinê heye.
