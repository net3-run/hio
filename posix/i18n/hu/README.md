# hio_posix

A hio futtatókörnyezetének közös POSIX alapja, amely a Linux és a macOS backendek által megosztott szerves Unix-képességeket fogja össze: rendszerhívás-újrapróbálás, socket-címek és -opciók, Unix-domén socketek, fájlrendszer-hívások és jel-térképezés. A Linuxra sajátos topológia-észlelés, jel-motor, tömbös könyvtár-keresés, folyamat-szűlés és fájlmegfigyelés a [hio_linux_sys](https://docs.rs/hio_linux_sys) biztosítja; a megosztott memória-mappázás és a gyermekfolyamat-környezet-kódolás hordozható részei itt maradnak; a blokkoló fájl-poolt és az általános fájl-szerződést a [hio_fsblock](https://docs.rs/hio_fsblock) biztosítja.

A két rendszerbackend készenléti hurka különbözik, de az alaphelyzetű rendszerhívások szinte azonosak. Ezen kódok egyetlen helyre koncentrálásával a backendek csupán a saját teljesítési mechanizmusukat őrzik meg; a mag-illesztés eltéréseit a `cfg` ágak központilag fejezik ki.

## Főbb jellemzők

- Socket-cím egyetlen kódolása: a `SockAddrBuf` egyszerre támogatja a Linux rögzített hosszúságú címeit és a Darwin `sin_len` előtagját; a bind, connect, accept és a névkérdezés közös használatra.
- Három Unix-domén socket másolat eliminálása: a `SockAddrUn`, a `bind_fd` és a `reclaim_stale` egységesen kezeli a fájl-útvonalakat, a Linux absztrakt névtérét és az elavult socket-ek észlelését.
- Egyesített jel-térképezés: a POSIX jel-sorszámok és a `SignalKind` közötti átalakítás egyetlen példányban tartandó. A Linux `sigaction` kezelője, a felébresztő leíró helyei és a folyamat-szintű nyilvántartás a hio_linux_sys viseli; a macOS `kqueue` megtartja saját telepítési és továbbítási mechanizmusát.
- Hordozható megosztott memória: a `PosixShm` egységesíti a `MAP_SHARED` mappázást, a háttér-objektum hossz-ellenőrzését, a leíró befogadását és felszabadítását; a létrehozási módot továbbra is a backendek szolgáltatják.
- Gyermekfolyamat-alap: az `encode_env_pair` / `build_envp` a fork vagy `posix_spawn` előtt befejezi a környezet kódolását, a `proc_kill` egységesen kézbesíti a szabványos jeleket.
- Gyenge hook-nyilvántartás: az `AuxList` a [hio_slab](https://docs.rs/hio_slab) `WeakHookList`-jét használja a kiürítő hookok tárolására; minden körben a megmaradt hookokat `Rc`-ként emelve adja át a hívónak; a visszahívások a kölcsönzés lezárása után, újrabemethető ciklusban futnak le, a meghalt hookokat ugyanazon a kiürítésen kivágják.

## Feature-átjárás

| Feature név       | Együtt bekapcsolva | Új képesség    |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Alapértelmezett üres feature   | Nincs       | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | Nincs       | `SockAddrBuf`, `sock_name`, egész socket-opciók, nem blokkoló beállítás, figyelési segéd és explicit `sock_fionread` |
| `tcp`        | `net`    | `iov_dst` és `class_for_hint`                                              |
| `udp`        | `net`    | Datagram forgalom-osztály fogadási opciói                                  |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | Nincs       | POSIX megnyitás/szinkronizálás/előrefoglalás/javaslat/tartományos-zár/link-segéd    |
| `signal`     | Nincs       | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | Nincs       | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | Nincs       | `encode_env_pair`, `build_envp`, `proc_kill`                               |

Nem Unix célplatformokon egyetlen modul sem kerül fordításra; a crate normálisan felépíthető, ami a teljes workspace szelet-ellenőrzését könnyíti.

## Fájl-elrendezés

- `src/lib.rs`: modul-szervezés és feature-átjárás.
- `src/err.rs`: hiba-fogadás, jel-megszakítás újrapróbálása és érvénytelen paraméter-konstrukció.
- `src/aux.rs`: segítő teljesítési hook-nyilvántartás `AuxList` (alrétegen a `hio_slab::WeakHookList`) és a felébresztő lista felszabadítása.
- `src/guard.rs`: nyers leíró segédei: `check_raw_fd` és `set_cloexec`.
- `src/net.rs`: socket-címek, névkérdezés, egész opciók és küldési/fogadási méret-losztályozás.
- `src/uds.rs`: Unix-domén socket-címek, megnyitás, kötése és maradék fájl felszabadítása.
- `src/fs.rs`: POSIX fájl- és könyvtár-rendszerhívás segédei.
- `src/signal.rs`: POSIX jel-sorszámok és jel-típusok térképezése, a backendek és a hio_linux_sys közös használatára.
- `src/shm.rs`: `MAP_SHARED` mappázás és megosztott memória leíró befogadása.
- `src/proc.rs`: gyermekfolyamat-környezet kódolása és jel kézbesítése.

## Használat és interfész

Az alábbi példákhoz a `net` feature engedélyezése szükséges:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // IPv4 és IPv6 címek egyetlen kódolása; a bind, connect, accept ugyanazon a pufon osztozik.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Rendszerhívás jel által megszakítva újrapróbálva, egyéb hiba eredeti formában visszaküldve.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Zárt leíró elutasítása, hogy a -1 ne kerüljön át a magba.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Socket-címek

A `SockAddrBuf` egyszerre befogadja a Linux rögzített hosszúságú címeit és a Darwin `sin_len` előtagját; a `from_addr`, `as_ptr`, `addr_len` és `to_addr` a bind, connect, accept és a névkérdezés lefedését biztosítja.

### Rendszerhívás-újrapróbálás

A `retry_eintr` `EINTR` visszatérés esetén újrafuttatja a bezárkózást, a `retry_eintr_size` az `isize`-t visszaadó rendszerhívásokat kezeli; egyéb hiba azonnal `IoError` formában tért vissza, az `interrupted` és a `would_block` az újrapróbálás és a készenlét megkülönböztetésére szolgál.

### Leíró segédek

A `check_raw_fd` a mag átadása előtt elutasítja a zárt leírókat, a `set_cloexec` a leírókat bezárás-azonnal-felszabadítás jelöléssel látja el.

### Gyenge hook-nyilvántartás

Az `AuxList` `Weak<dyn AuxDrain>`-ként jegyzi a kiürítő hookokat, a `register` felveszi, a `reclaim_idle` kapacitás szerint kivágja a meghalt elemeket, a `has_idle_capacity` az eseményciklusnak adja meg, szükséges-e kiürítés.
