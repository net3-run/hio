# hio_posix

hio izpildlaika POSIX kopīgais pamats, kurā apvienotas Linux un macOS backend kopīgās parastās Unix spējas: sistēmu izsaukumu atkārtošana, ligzdu adreses un opcijas, Unix domēna ligzdas, failu sistēmas izsaukumi un signālu karti. Linux specīfiskā topoloģijas noteikšana, signālu dzinējs, masveida katalogu skenēšana, procesu atdalīšana un failu uztveršana tiek nodrošināta ar [hio_linux_sys](https://docs.rs/hio_linux_sys); kopīgās atmiņas kartēšana un apakšprocesu vides kodēšanas portablie daļas paliek šeit; bloķējošais failu krājums un vispārīgais failu līgums tiek nodrošināts ar [hio_fsblock](https://docs.rs/hio_fsblock).

Abu sistēmu backend gatavības cikli ir atšķirīgi, bet pamatā esošie sistēmu izsaukumi ir gandrīz vienādi. Šīs kodu daļas tiek sakopotas vienā vietā; backend saglabā tikai savus pabeigšanas mehānismus, bet kodola pielāgošanas atšķirības tiek centralizēti izteiktas ar `cfg` zari.

## Galvenās īpašības

- Viena kodēta ligzdu adrese: `SockAddrBuf` vienlaikus atbalsta Linux fiksētā garuma adreses un Darwin `sin_len` priekšstāvu; bind, connect, accept un nosaukuma vaicājumi lieto kopīgu.
- Tiek likvidētas trīs Unix domēna ligzdu kopijas: `SockAddrUn`, `bind_fd`, `reclaim_stale` vienoti apstrādā faila ceļus, Linux abstrakto vārdtelpu un atlikušo ligzdu noteikšanu.
- Vienota signālu atbilstība: POSIX signālu numuru un `SignalKind` pārvēršana tiek uzturēta tikai vienu reizi. Linux `sigaction` apstrādātājs, uzmudināšanas deskriptoru sloti un procesa līmeņa reģistrs tiek nes ar hio_linux_sys; macOS `kqueue` saglabā savus instalēšanas un nodošanas mehānismus.
- Portablā kopīgā atmiņa: `PosixShm` vienoti apstrādā `MAP_SHARED` kartēšanu, rezerves objekta garuma pārbaudi, deskriptoru iekļaušanu un atbrīvošanu; izveides veidus joprojām nodrošina katra backend.
- Apakšprocesu pamats: `encode_env_pair` / `build_envp` pārzēdē vidi pirms fork vai `posix_spawn`; `proc_kill` vienoti nosūta standarta signālus.
- Vājais hooku reģistrs: `AuxList` izmanto [hio_slab](https://docs.rs/hio_slab) `WeakHookList`, lai glabātu iztukšošanas hookus; katrā iterācijā dzīvos hookus pārvērš par `Rc` un nodod izsaukējam; atpakaļsauces izpilda pēc aizdevuma beigām un atbalsta atkārtotu ienākšanu cilpā, mirstuši hooki tiek izdzēsti tajā pašā iztukšošanas darbā.

## Funkciju vārti

| Funkcijas nosaukums | Līdzi iedarbināts | Jaunās spējas |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Noklusējuma tukša funkcija | Nav | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec` |
| `net` | Nav | `SockAddrBuf`, `sock_name`, veselu skaitļu ligzdu opcijas, nebloķējoša konfigurācija, klausīšanās palīgi un eksplicīts `sock_fionread` |
| `tcp` | `net` | `iov_dst` un `class_for_hint` |
| `udp` | `net` | datagramu plūsmas klases saņemšanas opcija |
| `uds` | `net` | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale` |
| `fs` | Nav | POSIX atvēršanas/sinhronizācijas/priekšatlikošanas/ieteikuma/diapazona bloķēšanas/sajūgu palīgi |
| `signal` | Nav | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind` |
| `shm` | Nav | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd` |
| `proc` | Nav | `encode_env_pair`, `build_envp`, `proc_kill` |

Ne-Unix mērķi nekompilē nevienu moduli; crate joprojām tiek veiksmīgi izveidots, kas atvieglo visu darbvietas sagriešanas pārbaudes.

## Failu izkārtojums

- `src/lib.rs`: moduļu organizācija un funkciju vārti.
- `src/err.rs`: kļūdu fiksēšana, signāla pārtraukuma atkārtošana un neatbilstīgu parametru kļūdu veidošana.
- `src/aux.rs`: palīgs pabeigšanas hooku reģistrs `AuxList` (pamatslānis ir `hio_slab::WeakHookList`) un uzmudināšanas saraksta atgriešana.
- `src/guard.rs`: neapstrādātu deskriptoru palīgi `check_raw_fd` un `set_cloexec`.
- `src/net.rs`: ligzdu adreses, nosaukumu vaicājumi, veselu skaitļu opcijas un sūtīšanas/pieņemšanas izmēru pakāpšana.
- `src/uds.rs`: Unix domēna ligzdu adreses, atvēršana, piesaiste un atlikušo failu atgriešana.
- `src/fs.rs`: POSIX failu un katalogu sistēmu izsaukumu palīgi.
- `src/signal.rs`: POSIX signālu numuri un signālu veidu atbilstība, kopīgai lietošanai visiem backend un hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED` kartēšana un kopīgās atmiņas deskriptoru iekļaušana.
- `src/proc.rs`: apakšprocesu vides kodēšana un signālu nodošana.

## Lietošana un saskarne

Šajā piemērā jāieslēg `net` funkcija:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Vienu kodētu IPv4 un IPv6 adresi; bind, connect, accept lieto kopīgu buferi.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Sistēmu izsaukums tiek atkārtots, ja signāls to pārtrauc; citas kļūdas tiek atgrieztas nemainītas.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Noraida aizvērtus deskriptorus, lai izvairītos no -1 nodošanas kodolam.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Ligzdu adreses

`SockAddrBuf` vienlaikus satur Linux fiksētā garuma adreses un Darwin `sin_len` priekšstāvu; `from_addr`, `as_ptr`, `addr_len` un `to_addr` sega bind, connect, accept un nosaukumu vaicājumus.

### Sistēmu izsaukumu atkārtošana

`retry_eintr` pārkļauj slēgumu, kad tiek atgriezta `EINTR`; `retry_eintr_size` apstrādā sistēmu izsaukumus, kas atgriež `isize`; citas kļūdas tūlītēji tiek atgrieztas kā `IoError`; `interrupted` un `would_block` izmanto, lai atšķirtu atkārtošanu no gatavības.

### Deskriptoru palīgi

`check_raw_fd` pirms nodošanas kodolam noraida aizvērtus deskriptorus; `set_cloexec` zīmē deskriptoram close-on-exec rīku.

### Vājais hooku reģistrs

`AuxList` izmanto `Weak<dyn AuxDrain>` iztukšošanas hooku reģistrēšanai; `register` pievieno, `reclaim_idle` pēc ietilpības nokārto mirstus ierakstus, `has_idle_capacity` palīdz notikumu cīklai noteikt, vai ir nepieciešama iztukšošana.
