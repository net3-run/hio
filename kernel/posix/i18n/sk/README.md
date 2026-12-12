# hio_posix

POSIX spoločný základ runtime hio, ktorý obsahuje bežné Unix schopnosti zdieľané backendmi Linux a macOS: opakovanie systémových volaní, adresy a možnosti soketov, Unix domain sokety, systémové volania súborového systému a mapovanie signálov. Špecificky pre Linux – topologické snímanie, signálový engine, hromadné skenovanie directorií, odvodzovanie procesov a monitorovanie súborov – zabezpečuje [hio_linux_sys](https://docs.rs/hio_linux_sys); portovateľná časť mapovania zdieľanej pamäte a kódovania prostredia detského procesu zostáva tu; blokový súborový pool a univerzálna súborová zmluva zabezpečuje [hio_fsblock](https://docs.rs/hio_fsblock).

Hotovostné slučky dvoch systémových backendov sa líšia, ale základné systémové volania sú takmer rovnaké. Tieto kódy sú umiestnené na jednom mieste, backends si ponechávajú iba vlastný mechanizmus dokončenia; rozdiely v prispôsobení jadra vyjadruje centralizovaný `cfg` odbočka.

## Hlavné vlastnosti

- Jedno kódovanie adresy soketu: `SockAddrBuf` podporuje zároveň fixnú dĺžku adresy Linux a `sin_len` prefix Darwin, zdieľaný pre bind, connect, accept a dopyt názvu.
- Eliminácia troch kopíí Unix domain soketu: `SockAddrUn`, `bind_fd`, `reclaim_stale` jednotne spracúvajú cestu súboru, Linux abstrakčný namespace a detekciu reziduálneho soketu.
- Jednotné mapovanie signálov: prevod medzi číslom POSIX signálu a `SignalKind` sa udržiava len na jednom mieste. `sigaction` handler, sloty spúšťacieho deskriptora a procesná registrácia Linux nesie hio_linux_sys; macOS `kqueue` si ponecháva vlastný mechanizmus inštalácie a prenosu.
- Portovateľná zdieľaná pamäť: `PosixShm` jednotne spracúva `MAP_SHARED` mapovanie, kontrolu dĺžky zázemného objektu, absorpciu a uvoľnenie deskriptora; spôsob vytvorenia stále zabezpečujú jednotlivé backends.
- Základ detského procesu: `encode_env_pair` / `build_envp` dokončí kódovanie prostredia pred fork alebo `posix_spawn`, `proc_kill` jednotne odosiela štandardné signály.
- Registrácia slabých hákov: `AuxList` ukladá vyprázdňovacie háky do `WeakHookList` z [hio_slab](https://docs.rs/hio_slab), každé kolo aktualizuje živé háky na `Rc` a odovzdá volajúcemu; spätné volanie sa spúšťa po ukončení požičania, je reentrantné do slučky, mŕtve háky sa odstrihnú pri rovnakej vyprázdňovacej operácii.

## Ovládanie vlastností

| Názov vlastnosti | Spájane zapnuté | Nové schopnosti |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Predvolaný prázdny trait | Žiadne | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec` |
| `net` | Žiadne | `SockAddrBuf`, `sock_name`, celočíselné možnosti soketu, neblokovacia konfigurácia, pomoc pri počúvaní a explicitné `sock_fionread` |
| `tcp` | `net` | `iov_dst` a `class_for_hint` |
| `udp` | `net` | Príjmová možnosť triedy datagramového toku |
| `uds` | `net` | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale` |
| `fs` | Žiadne | POSIX otvorenie/synchronizácia/predalokácia/doporučenie/zámoček rozsahu/pomocné odkazy |
| `signal` | Žiadne | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind` |
| `shm` | Žiadne | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd` |
| `proc` | Žiadne | `encode_env_pair`, `build_envp`, `proc_kill` |

Ne-Unix cieľ neprekompiluje žiadny modul, crate sa stále správne zostaví, čo uľahčuje kontrolu celého rezu pracoviska.

## Štruktúra súborov

- `src/lib.rs`: Organizácia modulov a ovládanie vlastností.
- `src/err.rs`: Zachytenie chýb, opakovanie po signálovom prerúšení a konštrukcia neplatných parametrov.
- `src/aux.rs`: Registrácia pomocných dokončovacích hákov `AuxList` (základ je `hio_slab::WeakHookList`) a opätovné získanie zoznamu spúšťania.
- `src/guard.rs`: Pomocníka pre surový deskriptor `check_raw_fd` a `set_cloexec`.
- `src/net.rs`: Adresy soketu, dopyt názvu, celočíselné možnosti a triedenie veľkosti odosielania/príjmu.
- `src/uds.rs`: Adresa Unix domain soketu, otvorenie, viazanie a opätovné získanie reziduálneho súboru.
- `src/fs.rs`: Pomocníka pre systémové volania POSIX súborov a directorií.
- `src/signal.rs`: Mapovanie čísla POSIX signálu na druh signálu, zdieľaný medzi backendmi a hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED` mapovanie a absorpcia deskriptora zdieľanej pamäte.
- `src/proc.rs`: Kódovanie prostredia detského procesu a odosielanie signálov.

## Použitie a rozhranie

Nasledujúce príklady vyžadujú zapnutú vlastnosť `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Jedno kódovanie adresy IPv4 a IPv6, bind, connect, accept zdieľajú rovnaký buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Ak systémové volanie preruší signál, opaková sa; iné chyby sa vracajú bez zmeny.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Odmietne zavretý deskriptor, aby sa -1 neprepisalo do jadra.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Adresa soketu

`SockAddrBuf` obsahuje zároveň fixnú dĺžku adresy Linux a `sin_len` prefix Darwin, `from_addr`, `as_ptr`, `addr_len` a `to_addr` pokrývajú bind, connect, accept a dopyt názvu.

### Opakovanie systémových volaní

`retry_eintr` pri návrate `EINTR` prebeží closure, `retry_eintr_size` spracúva systémové volania vracejúce `isize`; iné chyby sa okamžite vrátia ako `IoError`, `interrupted` a `would_block` rozlišujú opakovanie a hotovosť.

### Pomocníka pre deskriptory

`check_raw_fd` pred odovzdáním do jadra odmieta zavretý deskriptor, `set_cloexec` označí deskriptor na uvoľnenie pri zavretí.

### Registrácia slabých hákov

`AuxList` registruje vyprázdňovacie háky cez `Weak<dyn AuxDrain>`, `register` pridá, `reclaim_idle` podľa kapacity odstrihne mŕtve položky, `has_idle_capacity` slúži slučke udalostí na rozhodnutie, či je potrebná vyprázdňovanie.
