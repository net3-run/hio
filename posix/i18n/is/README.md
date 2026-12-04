# hio_posix

POSIX sameiginlegur grunnur hio-keyrslutímans, sem geymir algengar Unix-getur sem Linux- og macOS-afurendarnir deila: endurraðun kerlakalla, sokkurlýsingar og valmöguleikar, Unix-svæðisokkur, skráakerfiskallar og boðavíxlun. Linux-eiginleg topólofræðigreining, boðavél, talsmagnsmálaskýring, ferlismyndun og skráavakt eru veitt af [hio_linux_sys](https://docs.rs/hio_linux_sys); flytjanlegir hlutar sameiginlegs minnismyndunar og barnferlis umhverfiskóðunar eru hýst hér; lokandi skráapoll og algengar skráasamningur eru veittir af [hio_fsblock](https://docs.rs/hio_fsblock).

Afurendarnir tveir hafa mismunandi tilbúningshringja, en undirliggjandi kerlakallar eru nær samir. Með því að leggja þessa kóða á einn stað halda afurendarnir eingönnu sínum lúkværktökum; kjarnafrámunir eru taldir miðlæglega með `cfg`-greindum.

## Kjarna eiginleikar

- Sokkurlýsing kóðuð einu sinni: `SockAddrBuf` styðgir bæði fasta stærð Linux-lýsinga og `sin_len`-forskröðun Darwin; bind, connect, accept og nafnaupplýsingar deila sömu búningi.
- Engin þríföldun Unix-svæðisokka: `SockAddrUn`, `bind_fd`, `reclaim_stale` meðhöndla einn skráarstíla, Linux-fræðileg nafnrými og uppgögn á leifar sokkla.
- Samhæfð boðapeningur: breyting á POSIX boðanúmerum og `SignalKind` er viðhaldið einu sinni. Linux-`sigaction`-höndlar, vekjuaðgerðir lýsara og ferlislaga skrá eru borin af hio_linux_sys; macOS `kqueue` heldur sínum eigin setningar- og sendikerfum.
- Flytjanlegt sameiginlegt minni: `PosixShm` samhæfir `MAP_SHARED`-myndun, lengdarákvörðun viðbótarhluta, tekju- og frelsun lýsara; myndunarleiðir eru samt veittar af hverju afturenda.
- Grunnur barnferla: `encode_env_pair` / `build_envp` klára umhverfiskóðun áður en fork eða `posix_spawn`; `proc_kill` sendir stálla boð samhæft.
- Veikt leggjaskrá: `AuxList` notar `WeakHookList` frá [hio_slab](https://docs.rs/hio_slab) til að geyma tömla-leggja; hver hringur uppgræðir lifandi leggja í `Rc` og skilar til kalla; skökin klára eftir láni, endurteigjanlegt; dauðir leggjar eru skorðir í sama tömuli.

## Eiginleikahleðslur

| Eiginleikanafn       | Opna aða | Nýjar getur                                                                   |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Sjálfgefinn (tómur)   | Enginn   | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | Enginn   | `SockAddrBuf`, `sock_name`, tölulegir sokkurvalmöguleikar, ólokin stilling, hljóðvöðuhjálpur og bein `sock_fionread` |
| `tcp`        | `net`    | `iov_dst` og `class_for_hint`                                              |
| `udp`        | `net`    | Móttökuvalmöguleiki fyrir flutningsflokka dátagramma                                                     |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | Enginn   | POSIX opnun/synkronisering/fyrirpásýning/ráð/sviðlæs/tengingar hjálpur                                |
| `signal`     | Enginn   | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | Enginn   | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | Enginn   | `encode_env_pair`, `build_envp`, `proc_kill`                               |

Á ó-Unix markmörkum eru engir hlutar kompiðaðir, kristillinn byggist samt eðlilega, auðveldar skurðgreiningu á heila vinnusviðinu.

## Skráarröðun

- `src/lib.rs`: Hólur-skipanir og eiginleikahleðslur.
- `src/err.rs`: Viltameðhöndlun, endurraðun við boðarökun og ólgildra ráðgerða mykun.
- `src/aux.rs`: Hjálparleggjaskrá `AuxList` (undirliggjandi `hio_slab::WeakHookList`) og skera vektalýsara.
- `src/guard.rs`: Frumlýsarahjálp `check_raw_fd` og `set_cloexec`.
- `src/net.rs`: Sokkurlýsingar, nafnaupplýsingar, tölulegir valmöguleikar og sendingar/móttöku stærðaflokkun.
- `src/uds.rs`: Unix-svæðisokkurlýsingar, opnun, festing og endurupptaka leifarfruma.
- `src/fs.rs`: POSIX skrá- og málkerfiskallar hjálpur.
- `src/signal.rs`: POSIX boðanúmer og tegundir boða, sameiginlegt fyrir afurendana og hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED`-myndun og endurupptaka sameiginlegs minnis lýsara.
- `src/proc.rs`: Barnferlis umhverfiskóðun og boðsending.

## Notkun og gagnflutningur

Dæmið hér undir krefst þess að `net` eiginleiki sé opnaður:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Kóða IPv4- og IPv6-lýsingar einu sinni; bind, connect og accept deila sömu búningi.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Kerlakall sem rofið er af boði er endurraðað; aðrar villur skilaðar sem staðan er.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Hata lokaða lýsara til að forðast að skila -1 kjarnanum.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Sokkurlýsingar

`SockAddrBuf` rými bæði fasta stórar Linux-lýsinga og `sin_len`-forskröðun Darwin; `from_addr`, `as_ptr`, `addr_len` og `to_addr` hvelja bind, connect, accept og nafnaupplýsingar.

### Kerlakalla endurraðun

`retry_eintr` endurraðar lúkjunni við `EINTR`; `retry_eintr_size` meðhöndlar kerlakalla sem skila `isize`; aðrar villur skilaðar strax sem `IoError`; `interrupted` og `would_block` greina á milli endurraðunar og tilbúnings.

### Lýsarahjálp

`check_raw_fd` hatar lokaða lýsara áður en sent í kjarnann; `set_cloexec` merkir lýsara sem loka-þegar-opnað.

### Veikt leggjaskrá

`AuxList` skráir tömla-leggja með `Weak<dyn AuxDrain>`; `register` bætir við, `reclaim_idle` skorði dauða staka eftir stærð, `has_idle_capacity` gefur til kynna hvort tilboðshringur þurfi tömun.
