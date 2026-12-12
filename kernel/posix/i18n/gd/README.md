# hio_posix

Bun-bhonn POSIX coitcheann do runtime hio, a' cruinneachadh cumhachdan Unix choitcheann co-roinnte eadar na cùlaich Linux is macOS: ath-ghlacadh glaoch siostam, seòlaidhean is roghainnean soicseal, soicseal raon Unix, glaoch siostam-fhaidhlichean agus mapaichean comharran. Tha lorg toipeolaids sònraichte do Linux, eangal comharran, sganadh fo-luchan, cruthachadh pròiseis is ùidh fhaidhlichean air an toirt le [hio_linux_sys](https://docs.rs/hio_linux_sys); tha pàirt iom-churachdail na mapaiche cuimhne choitcheann is co-dhàimheadh àrainn fo-phròiseis an seo fhathast; tha pool fhaidhlichean blocaichte is conrach fhaidhle coitcheann air an toirt le [hio_fsblock](https://docs.rs/hio_fsblock).

Tha cearcall deiseil nan cùlaichan siostam eadar-dhealaichte, ach tha na glaochan siostam fo-inntinn cha mhòr co-ionann. Le bhith a' cur nan còd sin an aon àite, chan fheum na cùlaich ach an meacanaism crìochnachaidh aca fhèin a chumail, agus tha eadar-dhealachaidean inntinne air an cur an solas le earrannan `cfg` aonair.

## Prìomh fheartan

- Co-dhàimh aonair seòlaidhean soicseal: tha `SockAddrBuf` a' taiceachd seòlaidhean fad-sheasmhach Linux is ro-ràta `sin_len` Darwin, air a roinn eadar bind, connect, accept is sgrùdadh ainm.
- Sguabadh a-mach trì leth-bhreugan soicseal raon Unix: tha `SockAddrUn`, `bind_fd`, `reclaim_stale` a' làimhseachadh slighean-faidhliche, spàs-ainmeadh abstactaich Linux is lorg soicsealan fàgailte gu aonair.
- Mapaichean comharran coitcheann: chan eil an tionndadh eadar àireamhan comharran POSIX agus `SignalKind` air a chumail ach aon uair. Tha earrann `sigaction` Linux, suidheachan dearbhair aibh is clàr aghaidh pròiseis air an cur air hio_linux_sys; tha `kqueue` macOS a' cumail an dòigh stàlaidh is cur-a-steach fhèin.
- Cuimhne choitcheann iom-churachdail: tha `PosixShm` a' cur a rèir `MAP_SHARED` mapaiche, dearbhadh fad oibricht a' cur às, cruinneachadh is sgaradh dearbhair, le dòighean cruthachaidh fhathast air an toirt seachad leis na cùlaich.
- Bun-bhonn fo-phròiseis: tha `encode_env_pair` / `build_envp` a' co-dhàimheadh an àrainn mus tèid fork no `posix_spawn`, `proc_kill` a' cur comharra stannardach gu aonair.
- Clàr nan ceanglaichean laig: tha `AuxList` a' cleachdadh `WeakHookList` bho [hio_slab](https://docs.rs/hio_slab) airson ceanglaichean slaodaidh a shuidheachadh, gach cuairt a' fàs na ceanglaichean beò gu `Rc` air an toirt don luchdaiche; tha na glacadh a' ruith às deidh iomradh a dhol às, ri-re-eadar-ghlacadh cearroll, agus ceanglaichean marbh air an gearradh sa bhiadh slaodaidh aonair.

## Geataichean feartan

| Ainm an fheart | A' fosgladh a' buntainn | Cumhachd ùr |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Feart bàn dìreach | Gun aon | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec` |
| `net` | Gun aon | `SockAddrBuf`, `sock_name`, roghainnean soicseal slàn-àireamh, suidheachadh neo-bhlocaichte, cabhag lorg is `sock_fionread` soilleir |
| `tcp` | `net` | `iov_dst` is `class_for_hint` |
| `udp` | `net` | Roghainn ghabhail roinne srutha dàta-phàirt |
| `uds` | `net` | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale` |
| `fs` | Gun aon | Cabhag fosgladh/co-thàthadh/ro-ghlanadh/moladh/sgioblaid-raon/ceangal POSIX |
| `signal` | Gun aon | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind` |
| `shm` | Gun aon | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd` |
| `proc` | Gun aon | `encode_env_pair`, `build_envp`, `proc_kill` |

Chan eil spionnadan neo-Unix a' co-dhàimheadh sam bith, faodar am crate a thogail gu nòrmail fhathast, furasta deuchainn slice air an òrain-obrach gu lèir.

## Dèalamh fhaidhlichean

- `src/lib.rs`: Eagrachadh moduilean is geataichean feartan.
- `src/err.rs`: Gabhail mhearachd, ath-ghlacadh briseadh comharran is togail argamaidean mì-dhligheach.
- `src/aux.rs`: Clàr ceanglaichean crìochnachaidh taiceil `AuxList` (bun-bhonn `hio_slab::WeakHookList`) is cruinneachadh liosta aibh.
- `src/guard.rs`: Cabhag dearbhair bunait `check_raw_fd` is `set_cloexec`.
- `src/net.rs`: Seòlaidhean soicseal, sgrùdadh ainm, roghainnean slàn-àireamh is rangachadh meud sgaoilidh.
- `src/uds.rs`: Seòlaidhean soicseal raon Unix, fosgladh, ceangal is cruinneachadh fhaidhlichean fàgailte.
- `src/fs.rs`: Cabhag glaoch siostam fhaidhlichean is fo-luchan POSIX.
- `src/signal.rs`: Mapaichean àireamhan comharran POSIX is seòrsan comharran, ri roinn le na cùlaich is hio_linux_sys.
- `src/shm.rs`: Mapaichean `MAP_SHARED` is cruinneachadh dearbhair cuimhne choitcheann.
- `src/proc.rs`: Co-dhàimheadh àrainn fo-phròiseis is cur comharran.

## Cleachdadh is eadar-aghaidh

Feumaidh na h-eisimpleadan gu h-ìosal an feart `net` a bhith air a chur air:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // A' co-dhàimheadh seòlaidhean IPv4 is IPv6 aon uair, a' cleachdadh an aon bhùfar airson bind, connect, accept.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Nuair a bhuaileas comharra glaoch siostam, ath-a' ruith; mhearachdan eile air an till a-mach mar a thà.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // A' ciontadh dearbhair a tha mu thràth dùinte, gus -1 a chur gu inntinn a sheachnadh.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Seòlaidhean soicseal

Tha `SockAddrBuf` a' gabhail seòlaidhean fad-sheasmhach Linux is ro-ràta `sin_len` Darwin, `from_addr`, `as_ptr`, `addr_len` is `to_addr` a' còmhdhach bind, connect, accept is sgrùdadh ainm.

### Ath-ghlacadh glaoch siostam

Tha `retry_eintr` a' re-run a' chunnt nuair a thilleas `EINTR`, `retry_eintr_size` a' làimhseachadh glaochan siostam a thilleas `isize`; mhearachdan eile air an till a-mach sa bhad le `IoError`, `interrupted` is `would_block` air an cleachdadh airson eadar-dhealachadh ath-ghlacadh is deiseil.

### Cabhag dearbhair

Tha `check_raw_fd` a' ciontadh dearbhair a tha mu thràth dùinte mus tèid a chur do inntinn, `set_cloexec` a' comharrachadh dearbhair mar sgaoil nuair a thathar a' dùnadh.

### Clàr nan ceanglaichean laig

Tha `AuxList` a' clàradh `Weak<dyn AuxDrain>` airson ceanglaichean slaodaidh, `register` a' toirt a-steach, `reclaim_idle` a' gearradh eileamaidean marbh a rèir comas, `has_idle_capacity` air a chleachdadh leis a' chearroll-tachartais gus faicinn a bheil feum slaodaidh.
