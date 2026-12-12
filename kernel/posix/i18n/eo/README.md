# hio_posix

La POSIXa komuna bazo de la hio-rulumo, kiu enhavas la ĝenerajn Unix-ablojn komunan al la Linux- kaj macOS-malantaŭaĵoj: reprovado de sistemvokoj, soketaj adresoj kaj opcioj, Unix-domajnaj soketoj, dosiersistemaj vokoj kaj signala mapado. Al Linux apartaj topologiaj detektoj, signala motoro, grupigaj katalogo-senoj, procezaj ekzistigoj kaj dosieraj observoj estas provataj de [hio_linux_sys](https://docs.rs/hio_linux_sys); la portablej de komuna-memoria mapado kaj filproceza medio-ĉifrado restas ĉi tie; la blokema dosierpuro kaj ĝenerala dosierkontrakto estas provataj de [hio_fsblock](https://docs.rs/hio_fsblock).

La pretaj cikloj de la du sistemaj malantaŭaĵoj malsamas, sed la subaj sistemvokoj estas proksimume samaj. Metante ĉi tiun kodanĵon en unu loko, la malantaŭaĵoj retenas nur siajn proprajn kompletigaĵojn; la kernaj adapt-diferencoj estas kongrue esprimitaj per `cfg`-branĉoj.

## Ĉefaj trajtoj

- Unufoja ĉifrado de soketa adreso: `SockAddrBuf` samtempe subtenas la fiks-longan adreson de Linux kaj la `sin_len`-prefikson de Darwin; bind, connect, accept kaj nomo-ekzamenado estas komune uzataj.
- Eliminado de tri kopioj de Unix-domajnaj soketoj: `SockAddrUn`, `bind_fd`, `reclaim_stale` unue traktas dosier-vojojn, Linux-abstraktajn nomspacojn kaj restajn soketajn detektojn.
- Unuigita signala mapado: la konverto inter POSIX-signalaj numeroj kaj `SignalKind` estas nur unue prizorgata. La Linux-aj `sigaction`-traktantoj, vekaj priskribilaj lokoj kaj procea registaro estas portataj de hio_linux_sys; macOS `kqueue` retenas siajn proprajn instalajn kaj transdonajn mekanismojn.
- Portable komuna memo: `PosixShm` unue traktas `MAP_SHARED`-mapojn, fona-objekta longan kontrolon, priskribilan enigon kaj librigon; la kremanieron daŭre provas ĉiu malantaŭaĵo.
- Filproceza bazo: `encode_env_pair` / `build_envp` kompletigas la medio-ĉifradon antaŭ fork aŭ `posix_spawn`; `proc_kill` unue sendas standardajn signalojn.
- Malforta hoka registaro: `AuxList` uzas la `WeakHookList` de [hio_slab](https://docs.rs/hio_slab) por stoki malplenigajn hokojn; ĉiu rondo promocias vivantajn hokojn al `Rc` kaj transdonas al la vokanto; rikojeblas funkcii post pruntfino, reenirebla rondo, kaj mortitaj hokoj estas tranĉitaj per la sama malplenigo.

## Trajta pordo

| Trajna nomo     | Kunaktiveco | Nova kapablo                                                             |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Defaŭta nula trajto | ne      | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | ne       | `SockAddrBuf`, `sock_name`, entaj soketaj opcioj, neblokemaj agordoj, aŭskultaj helpiloj kaj eksplicia `sock_fionread` |
| `tcp`        | `net`    | `iov_dst` kaj `class_for_hint`                                              |
| `udp`        | `net`    | datogramaj flusa-kategoriaj ricevaj opcioj                                 |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | ne       | POSIX- malfermo/sinkronigo/antaŭarigo/sugesto/intervala ŝlosilo/ligo helpiloj                        |
| `signal`     | ne       | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | ne       | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | ne       | `encode_env_pair`, `build_envp`, `proc_kill`                               |

Ne-Unix-celoj ne kompilas iujn modulojn; la crate daŭre povas normale konstruiĝi, kio faciligas tutan laborspaca kontrolon.

## Dosiera aranĝo

- `src/lib.rs`: modula organizado kaj trajta pordo.
- `src/err.rs`: erara kapto, signala interrompa reprovado kaj nevalida parametro-ekstrukturo.
- `src/aux.rs`: helpa kompletiga hoka registaro `AuxList` (sube `hio_slab::WeakHookList`) kaj vek-lista rekuperado.
- `src/guard.rs`: krudaj priskribilaj helpiloj `check_raw_fd` kaj `set_cloexec`.
- `src/net.rs`: soketaj adresoj, nomaj ekzamenoj, entaj opcioj kaj send-ricev-dimensiaj niveloj.
- `src/uds.rs`: Unix-domajnaj soketaj adresoj, malfermo, ligado kaj restantaj dosieraj rekuperadoj.
- `src/fs.rs`: POSIX- dosieraj kaj katalogaj sistemvokaj helpiloj.
- `src/signal.rs`: POSIX- signalaj numeroj kaj signalaj tipoj mapado, komune uzebla de ĉiuj malantaŭaĵoj kaj hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED`-mapoj kaj komuna-memoria priskribila enigo.
- `src/proc.rs`: filproceza medio-ĉifrado kaj signala sendado.

## Uzado kaj interfaco

La sekvantaj ekzemploj postulas la aktivan `net`-trajton:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Unufoje ĉifri IPv4- kaj IPv6-adresojn; bind, connect, accept komune uzas saman bufron.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Kiam sistemvoko estas interrompita de signalo, reprovi; aliaj eraroj estas redonitaj netaŭgite.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Refuzi fermitajn priskribilojn, evite transdoni -1 al la kerno.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Soketaj adresoj

`SockAddrBuf` samtempe enhavas la fiks-longan adreson de Linux kaj la `sin_len`-prefikson de Darwin; `from_addr`, `as_ptr`, `addr_len` kaj `to_addr` kovras bind, connect, accept kaj nomaj ekzamenadoj.

### Sistemvoka reprovado

`retry_eintr` rerekuratas la fermitan funkcion kiam `EINTR` estas redonita; `retry_eintr_size` traktas sistemvokojn redontajn `isize`; aliaj eraroj estas tuj redonitaj kiel `IoError`; `interrupted` kaj `would_block` distinktigas reprovadon de preteco.

### Priskribilaj helpiloj

`check_raw_fd` refuzas fermitajn priskribilojn antaŭ ol transdoni ilin al la kerno; `set_cloexec` markas la priskribilon por aŭtomata librigado ĉe ekzekuto.

### Malforta hoka registaro

`AuxList` registras malplenigajn hokojn per `Weak<dyn AuxDrain>`; `register` aldonas, `reclaim_idle` tranĉas mortitajn erojn laŭ kapacito, `has_idle_capacity` helpas la eventan cirkon decidi ĉu malplenigo necesas.
