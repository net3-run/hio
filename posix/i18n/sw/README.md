# hio_posix

Msingi wa pamoja wa POSIX wa runtime ya hio, unaoandaa uwezo wa kawaida wa Unix kati ya backend za Linux na macOS: kujaribu tena maagizo ya mfumo, mabano na chaguo za soketi, soketi za eneo la Unix, maagizo ya mfumo wa faili na ramani ya ishara. Utambuzi wa topolojia wa Linux peke yake, injini ya ishara, uchunguzi wa directory nyingi kwa mkusanyiko, kuzaliwa kwa mchakato na usikilizi wa faili hutolewa na [hio_linux_sys](https://docs.rs/hio_linux_sys); sehemu zinazoweza kutumika mahali pamoja za ramani ya kumbukumbu ya pamoja na unakataji wa mazingira ya mchakato wa mtoto zimesherekea hapa; pwani ya faili zinazostahimili na mkataba wa jumla wa faili hutolewa na [hio_fsblock](https://docs.rs/hio_fsblock).

Mzunguko wa utayari wa backend mbili za mfumo si sawa, lakini maagizo ya mfumo ya msingi ni karibu sawa. Weka msimbo huu mahali pamoja, kila backend inaashiria tu mwendo wake wa kumaliza; tofauti za ulinganisho na kernel huonyeshwa kwa pamoja kwa tawi la `cfg`.

## Sifa za Msingi

- Unakataji mmoja wa mabano ya soketi: `SockAddrBuf` inaruhusu pamoja mabano ya urefu thabiti ya Linux na utangi wa `sin_len` wa Darwin; bind, connect, accept na utafutaji jina hutumika pamoja.
- Kutoa nakala tatu za soketi za eneo la Unix: `SockAddrUn`, `bind_fd`, `reclaim_stale` hushughulikia kwa pamoja njia za faili, utengano wa jina la Linux ambao si wazi na utambuzi wa soketi zilizobaki.
- Uwasilishaji wa ishara unaofanana: mabadiliko kati ya namba za ishara za POSIX na `SignalKind` huumaliwa mara moja tu. Kiendeshaji cha `sigaction` cha Linux, nafasi za kielelezi za kusegesha na rejistari ya mchakato huendeshwa na hio_linux_sys; `kqueue` ya macOS inahifadhi mwendo wake wa kubuni na kuletuma.
- Kumbukumbu ya pamoja inayoweza kutumika mahali pamoja: `PosixShm` hushughulikia kwa pamoja ramani ya `MAP_SHARED`, ukaguzi wa urefu wa kitu cha msingi, ukusanyaji na kutolewa kwa kielelezi; njia ya kubuni bado hutolewa na kila backend.
- Msingi wa mchakato wa mtoto: `encode_env_pair` / `build_envp` hufunga unakataji wa mazingira kabla ya fork au `posix_spawn`; `proc_kill` hutuma ishara ya kawaida kwa pamoja.
- Rejistari ya kichujio kuu: `AuxList` hutumia `WeakHookList` ya [hio_slab](https://docs.rs/hio_slab) kuhifadhi kichujio cha usukumo; kila zunguko, kichujio hai hupandishwa kuwa `Rc` na kupa mtumizi; marejeo hufanyika baada ya mkopesho kuisha, yanaweza kuingia tena kwenye zunguko, kichujio ambapo kimekufa hukaushwa pamoja na usukumo huo huo.

## Udhibiti wa Sifa

| Jina la sifa       | Inavyowezesha pamoja | Uwezo mpya                                                                   |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Hakuna sifa (chaguo-msingi)   | Halipo       | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | Halipo       | `SockAddrBuf`, `sock_name`, chaguo za kiasi za soketi, usanidi usiothibitishaji, msaada wa kusikiliza na `sock_fionread` wazi |
| `tcp`        | `net`    | `iov_dst` na `class_for_hint`                                              |
| `udp`        | `net`    | Chaguo za kupokea aina ya msafuu wa datagram                                                     |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | Halipo       | Msaada wa POSIX: kufungua/kusawazisha/ugawi wa mbele/ondokezo/vidhibiti vya eneo/vyungo                                |
| `signal`     | Halipo       | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | Halipo       | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | Halipo       | `encode_env_pair`, `build_envp`, `proc_kill`                               |

Mabukuko yasiyo ya Unix haitengenezi moduli yoyote; crate bado hujengwa kwa kawaida, inayoruhusu ukaguzi wa vipu vya eneo zote la kazi.

## Ushikiliaji wa Faili

- `src/lib.rs`: usanifishaji wa moduli na udhibiti wa sifa.
- `src/err.rs`: umeuzi wa makosa, kujaribu tena kwa kati-kati cha ishara na uundaji wa parameters isiyo sawa.
- `src/aux.rs`: rejistari ya kichujio cha kumaliza kwa msaada `AuxList` (msingi ni `hio_slab::WeakHookList`) na marejesheo ya orodha ya kusegesha.
- `src/guard.rs`: msaada wa kielelezi asilia `check_raw_fd` na `set_cloexec`.
- `src/net.rs`: mabano ya soketi, utafutaji jina, chaguo za kiasi na vipimo vya ukubwa wa kupokea na kutuma.
- `src/uds.rs`: mabano ya soketi za eneo la Unix, kufungua, kuunganisha na marejesheo ya faili zilizobaki.
- `src/fs.rs`: msaada wa maagizo ya mfumo ya faili na directory za POSIX.
- `src/signal.rs`: ramani ya namba za ishara za POSIX na aina ya ishara, kwa pamoja na backend zote na hio_linux_sys.
- `src/shm.rs`: ramani ya `MAP_SHARED` na ukusanyaji wa kielelezi za kumbukumbu ya pamoja.
- `src/proc.rs`: unakataji wa mazingira ya mchakato wa mtoto na utoaji wa ishara.

## Matumizi na Kiingilio

Mifano zifuatazo huhitaji sifa ya `net` kuwashwa:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Unakataji mmoja wa mabano ya IPv4 na IPv6; bind, connect, accept hutumia buffer moja.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Maagizo ya mfumo yanapotwa na ishara hupitishwa tena; makosa mengine hurejea kama yaliyo.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Kukataa kielelezi ambayo imefungwa, kuepesha kutoa -1 kwa kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Mabano ya Soketi

`SockAddrBuf` huchukua pamoja mabano ya urefu thabiti ya Linux na utangi wa `sin_len` wa Darwin; `from_addr`, `as_ptr`, `addr_len` na `to_addr` hufikisha bind, connect, accept na utafutaji jina.

### Kujaribu Tena Maagizo ya Mfumo

`retry_eintr` hurejesha kufungua kifungo wakati `EINTR` inarudishwa; `retry_eintr_size` hushughulikia maagizo ya mfumo yanayorudisha `isize`; makosa mengine hurudishwa mara moja kama `IoError`; `interrupted` na `would_block` hutumika kutambua tofauti kati ya kupitisha tena na kutayari.

### Msaada wa Kielelezi

`check_raw_fd` hukataa kielelezi ambayo imefungwa kabla ya kuitolewa kwa kernel; `set_cloexec` hualamini kielelezi kama kufungwa kwa kutolewa.

### Rejistari ya Kichujio Kuu

`AuxList` hutumia `Weak<dyn AuxDrain>` kuskirinisha kichujio cha usukumo; `register` huongeza, `reclaim_idle` hukausha vitu vimekufa kwa kulinganisha na uwezo, `has_idle_capacity` hutoa data kwa mzunguko wa tukio kubaini ikiwa usukumo unahitajika.
