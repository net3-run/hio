# hio_posix

POSIX společný základ pro běhové prostředí hio, obsahující běžné Unixové schopnosti sdílené mezi backendy Linux a macOS: opakování systémových volání, adresy a volby socketů, unixové doménové sokety, volání souborového systému a mapování signálů. Vyskytující se pouze v Linuxu detekce topologie, signálový engine, dávkové skenování adresářů, generování procesů a monitorování souborů zajišťuje [hio_linux_sys](https://docs.rs/hio_linux_sys); přenositelné části mapování sdílené paměti a kódování prostředí dceřiných procesů zůstávají zde; blokující souborový pool a obecná souborová smlouva zajišťuje [hio_fsblock](https://docs.rs/hio_fsblock).

Smyčky hotovosti obou systémových backendů se liší, ale podkladová systémová volání jsou téměř totožná. Uložení tohoto kódu na jednom místě umožňuje backendům ponechat si pouze vlastní mechanismy dokončení; rozdíly v adaptaci jádra jsou vyjádřeny centralizovaně prostřednictvím `cfg` odvětví.

## Klíčové vlastnosti

- Jednorázové kódování socketové adresy: `SockAddrBuf` zároveň podporuje adresy pevné délky v Linuxu i prefix `sin_len` v Darwinu; bind, connect, accept a dotazy na jméno jej sdílejí.
- Eliminace tří kopií unixových doménových socketů: `SockAddrUn`, `bind_fd` a `reclaim_stale` jednotně zpracovávají souborové cesty, abstraktní namespaces Linuxu a detekci reziduálních socketů.
- Unifikovaná mapace signálů: konverze mezi čísly POSIX signálů a `SignalKind` se udržuje pouze na jednom místě. Průvodce `sigaction` v Linuxu, sloty buzení deskriptorů a procesní registr zajišťuje hio_linux_sys; `kqueue` v macOS si zachovává vlastní mechanismus instalace a přenosu.
- Přenositelná sdílená paměť: `PosixShm` unifikuje mapování `MAP_SHARED`, validaci délky záložního objektu, inkorporaci a uvolnění deskriptorů; způsob vytvoření stále zajišťují jednotlivé backends.
- Základ pro dceřiné procesy: `encode_env_pair` / `build_envp` dokončí kódování prostředí před fork nebo `posix_spawn`; `proc_kill` jednotně doručí standardní signály.
- Registr slabých háčků: `AuxList` využívá `WeakHookList` z [hio_slab](https://docs.rs/hio_slab) pro uložení vyprazdňovacích háčků; každý cyklus žijící háčky povýší na `Rc` a předá volajícímu; kallbacky se spouštějí po ukončení vypůjčení, jsou reentrantní a zesnulé háčky jsou ořezány v téže fázi vyprazdňování.

## Brány vlastností

| Název vlastnosti | Související aktivace | Nové schopnosti |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Výchozí prázdná vlastnost | žádné | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec` |
| `net` | žádné | `SockAddrBuf`, `sock_name`, celočíselné volby socketů, neblokující konfigurace, asistence naslouchání a explicitní `sock_fionread` |
| `tcp` | `net` | `iov_dst` a `class_for_hint` |
| `udp` | `net` | Příjmová volba třídy datagramového provozu |
| `uds` | `net` | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale` |
| `fs` | žádné | Volby POSIX pro otevírání/synchronizaci/předalokování/doporučení/rozptylové zámkování/symboles |
| `signal` | žádné | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind` |
| `shm` | žádné | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd` |
| `proc` | žádné | `encode_env_pair`, `build_envp`, `proc_kill` |

Neunixové cíle nezkompilují žádný modul; crate se stále správně sestaví, což usnadňuje kontrolu řezů celého workspace.

## Rozvržení souborů

- `src/lib.rs`: Organizace modulů a brány vlastností.
- `src/err.rs`: Zachycení chyb, opakování při přerušení signálem a konstrukce neplatných parametrů.
- `src/aux.rs`: Registr auxiliary dokončovacích háčků `AuxList` (podklad `hio_slab::WeakHookList`) a úklid seznamu buzení.
- `src/guard.rs`: Asistence surových deskriptorů `check_raw_fd` a `set_cloexec`.
- `src/net.rs`: Adresy socketů, dotazy na jméno, celočíselné volby a kategorizace velikostí pro odesílání a příjem.
- `src/uds.rs`: Adresy unixových doménových socketů, otevírání, vazba a úklid reziduálních souborů.
- `src/fs.rs`: Volání systémových funkcí POSIX pro soubory a adresáře.
- `src/signal.rs`: Mapování čísel POSIX signálů a druhů signálů, sdílená mezi backendy a hio_linux_sys.
- `src/shm.rs`: Mapování `MAP_SHARED` a inkorporace deskriptorů sdílené paměti.
- `src/proc.rs`: Kódování prostředí dceřiných procesů a doručování signálů.

## Použití a rozhraní

Následující příklad vyžaduje aktivaci vlastnosti `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Jednorázové kódování IPv4 a IPv6 adres; bind, connect, accept sdílejí tutéž bufu.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Systémová volání přerušená signálem se opakují; ostatní chyby se vracejí nezměněné.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Zamítnutí uzavřeného deskriptoru, aby se -1 nedostalo do jádra.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Adresy socketů

`SockAddrBuf` obsáhne jak adresy pevné délky v Linuxu, tak prefix `sin_len` v Darwinu; `from_addr`, `as_ptr`, `addr_len` a `to_addr` pokrývají bind, connect, accept a dotazy na jméno.

### Opakování systémových volání

`retry_eintr` při návratu `EINTR` zavolá uzavření znovu; `retry_eintr_size` zpracovává systémová volání vracící `isize`; ostatní chyby se okamžitě vrací jako `IoError`; `interrupted` a `would_block` slouží k rozlišení opakování a hotovosti.

### Asistence deskriptorů

`check_raw_fd` před odevzdáním do jádra zamítne uzavřené deskriptory; `set_cloexec` označí deskriptor jako uvolnit při zavření.

### Registr slabých háčků

`AuxList` registruje vyprazdňovací háčky pomocí `Weak<dyn AuxDrain>`; `register` přidá, `reclaim_idle` ořezá zesnulé položky podle kapacity, `has_idle_capacity` slouží smyčce událostí pro určení, zda je nutno vyprazdňovat.
