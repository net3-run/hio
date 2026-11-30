[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio võrgustaki ühine aluskiht. See paneb kõikide transporditaustendite jagatud osad samasse kihti: aadressilitsimaalide kohapealne lahendamine, tuuma kaupa lühhilistult loodavad puhveripood, soketi valikute ehitaja ning lineaarsed soketi käepidemad, mida veel ühtegi tuma pole üle võtnud.

Liides on ühttuuma sündmustsükli ümber projekteeritud. `NetCore<D>` hoiab üht juhi ja üht puhverit, `Unbound<D>` tähistab seadistatud, kuid registreerimata soketit, `ToSockAddr` lahendab ainult numbrilisi aadresse ega tee määramenimede päringuid.

## Põhiomadused

- Nulleraldusega aadressilahendamine: `ToSockAddr` funktsioonid `to_sock_addr` ja `first_sock_addr` lahendavad teksti paigal paigal `SocketAddr`i, ilma määramenimede lahendamata. `SingleAddrIter` salvestab tulemuse stakil asuva `Option<SocketAddr>` sees, `size_hint`, `count` ja `ExactSizeIterator::len` tuletatakse kõik ühest selle väljast. Rakendatud tüüpide kohta: `str`, `String`, `SocketAddr`, `SocketAddrV4`, `SocketAddrV6`, `(IpAddr, u16)`, `(Ipv4Addr, u16)`, `(Ipv6Addr, u16)`, `([u8; 4], u16)`, `([u8; 16], u16)`, `(&str, u16)`, `(String, u16)`, `[SocketAddr; N]` ja `&T`; vigane tekst tagastab `NetError::InvalidAddr`, tühi allikas tagastab `NetError::EmptyAddr`.
- Lühhiline puhveripood: `NetBufPool<D>` kasutab kahte `OnceCell`i, et salvestada juhi haldatud pood ja lokaalne areenipood. `NetBufPool::new` ja `NetCore::new` loovad ainult tühjad pesad, ei eralda puhvreid; `driver_pool` palub `NetDriver::buf_pool_new`-ilt esimesel kutserul, ebaedu korral tulemust cache't ei salvesta, järgmine kuts üritab uuesti; `local_pool` loob poe `BufPool::with_cfg` abil esimesel kutserul. `alloc(size)` valib `size` mahutavate väikseima `SizeClass`i, `alloc_class(class)` võtab otse antud suurusklassi.
- 1 Hz vabastamishark: lokaalne pood registreerib ennast `ReclaimHook`iks läbi `hio_exec::try_register_reclaim`-i, kui loomise hetkel juba `hio_exec::CoreContext` sees, ja eksekutoori igasekundiline vabastamistiki kutsub seejärel `on_reclaim`i, et vabastada kasutamata areen. `is_reclaim_registered` teavitab registreerimise tulemusest; kui konteksti sisse ei ole, jääb pood registreerimata, seda saab luua enne sündmustsüklit. `trim_idle_rss(now_ns)` käivitab käsitsi sama vabastusprotsessi, kui pood juba olemas on; loomata poodi sellest ei looda; `NetBufPool` hävitamisel hark de-registreeritakse.
- Lineaarne sidumata käepide: `Unbound<D>` ümbritseb `NetDriver::UnboundSock`i, salvestab `Domain`i ja `SockType`i ning liigub väärtuse järgi läbi lõimingute. `adopt` tarbib käepea ja kutsub sihtmärgituuma `NetDriver::sock_adopt`i, seega sama deskriptorit ei saa kaks korda registreerida. `SockOpt` on `SockCfg`-i kopeeritav ehitaja, pakkudes `with_reuse_addr`, `with_reuse_port`, `with_reuse_addr_port`, `with_nodelay`, `with_snd_buf`, `with_rcv_buf`, `with_buf_size` ja `with_v6_only`. `NetCore<D>` jagab juhi ja poodi kahe `Rc`-i kaudu, `clone` tõstab ainult viidete loendit.
- Madal seotus ja ilma lõimete sünkroonimiseta: kraat sõltub lisaks `thiserror`-ile ainult `hio_trait`ist, `hio_buf`ist ja `hio_exec`ist, mitte `hio_sync`ist, `hio_dns`-st ega protokoli kraadidest. `NetBufPool` hoiab `PhantomData<*mut ()>` kaudu `!Send + !Sync`, `NetCore<D>` pärib sama piirangut oma `Rc<NetBufPool<D>>` kaudu; lõimete vahel liigub ainult `Unbound<D>` omand. Poole seisund organiseeritakse `Rc`-i, `Cell`i ja `RefCell`-i kaudu, ilma aatomoperatsioonideta ega lukudeta.

## Moodulite struktuur

- `src/lib.rs`: moodulide deklaratsioonid, kraadi-tasandi dokumentatsioon, globaalsed lint piirangud ja kraadi juure uueksport.
- `src/error.rs`: `NetError` ebaõnnestumise variandid, `Result<T>` alias ja teisendus `std::io::Error`iks.
- `src/addr.rs`: `ToSockAddr`, `SingleAddrIter` ja kõik aadressiallikate rakendused.
- `src/pool.rs`: `NetBufPool`, `NetBufPoolCfg`, `DEFAULT_DRIVER_BUF_CAP` ja `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`, `Unbound<D>` ja `NetCore<D>`.
- `examples/net_base.rs`: täielik demonstratsioon aadressilahendamisest, lühhilistest puhveripoodidest ja sidumata soketidest.

## Kasutusnäited

Järgnev täielik töötlev näidis vastab `examples/net_base.rs`-ile:

```rust
//! Parse socket addresses in place, borrow lazily created pool buffers and
//! adopt a linear unbound socket on one core.

use std::{
  error::Error,
  net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

use hio_buf::SizeClass;
use hio_exec::CoreContext;
use hio_mock::MockDriver;
use hio_net::{DEFAULT_DRIVER_BUF_CAP, DEFAULT_DRIVER_BUF_LEN, NetCore, SockOpt, ToSockAddr};
use hio_trait::{Domain, DriverCfg, SockType};

/// Parses text and value sources without touching the heap.
fn parse_demo() -> Result<(), Box<dyn Error>> {
  // A text literal is parsed in place: no DNS lookup and no intermediate
  // string. IPv4 and IPv6 literals share the same entry point.
  let v4 = "127.0.0.1:8080".first_sock_addr()?;
  let v6 = "[::1]:443".first_sock_addr()?;
  assert_eq!(v4.to_string(), "127.0.0.1:8080");
  assert_eq!(v6.to_string(), "[::1]:443");

  // An address value plus a port is already in memory, so the tuple source
  // only wraps it into a `SocketAddr`.
  let pair4 = (IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 9000).first_sock_addr()?;
  let pair6 = (IpAddr::V6(Ipv6Addr::LOCALHOST), 9001).first_sock_addr()?;
  assert_eq!(pair4.to_string(), "10.0.0.1:9000");
  assert_eq!(pair6.to_string(), "[::1]:9001");

  println!("v4={v4} v6={v6} pair4={pair4} pair6={pair6}");
  Ok(())
}

/// Creates both pools on first use and adopts one unbound socket.
fn core_demo() -> Result<(), Box<dyn Error>> {
  let cfg = DriverCfg::new();
  let (driver, _wake) = MockDriver::new(&cfg)?;
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  let core = NetCore::new(driver);

  // `NetCore::new` wraps an uninitialised pool: neither backing pool exists
  // yet, so constructing the core allocates no buffer storage.
  assert!(!core.pool().is_driver_init());
  assert!(!core.pool().is_local_init());
  assert!(!core.pool().is_reclaim_registered());

  // The first local borrow creates the arena pool. Because this runs inside an
  // entered core context, the pool also registers its 1 Hz reclaim hook.
  let block = core.pool().alloc_class(SizeClass::K1);
  assert_eq!(block.class(), SizeClass::K1);
  assert_eq!(block.cap(), SizeClass::K1.block_size());
  assert_eq!(block.len(), 0);
  assert!(core.pool().is_local_init());
  assert!(core.pool().is_reclaim_registered());

  // `alloc` picks the smallest class that holds the requested size.
  let sized = core.pool().alloc(3000).expect("3000 fits a size class");
  assert_eq!(sized.class(), SizeClass::K4);
  assert_eq!(sized.cap(), SizeClass::K4.block_size());

  // The driver-owned receive pool is created by the backend on its first
  // borrow and cached afterwards; a failed creation would not be cached.
  let pool = core.pool().driver_pool(core.driver())?;
  assert_eq!(pool.total_cap(), usize::from(DEFAULT_DRIVER_BUF_CAP));
  assert_eq!(pool.buf_len(), DEFAULT_DRIVER_BUF_LEN as usize);
  assert!(core.pool().is_driver_init());

  // Options are a copyable builder over the contract's `SockCfg`.
  let opt = SockOpt::new()
    .with_reuse_addr_port()
    .with_nodelay(true)
    .with_buf_size(64 * 1024, 32 * 1024);
  let unbound = core.open_unbound(Domain::V4, SockType::Stream, &opt)?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);

  // `Unbound` is a linear handle: adoption consumes it and registers it on
  // this core, so the same descriptor cannot be adopted twice.
  let sock = unbound.adopt(core.driver())?;
  println!("adopted socket: {sock:?}");
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  parse_demo()?;
  core_demo()?;
  Ok(())
}
```

## Disainitaust

Standardraamistiku `ToSocketAddrs` suunab teksti määramenimede lahendajale, mis võib eraldada, võib blokeerida ning seob numbrilise ja nimelise lahendamise samasse teekonda. `hio_net` kannab ainult numbrilisi aadresse: tekst antakse paigal paigal `SocketAddr::parse`-ile, määramenimede sünumed jäävad ülemise kihil `hio_dns`-le. `ToSockAddr` ühendab traiti kaudu teksti, `SocketAddr`i, aadressi-pordi korid ja massiivid, protokollikood ei pea eristama, millist tüüpi kutsuv küsib; `SingleAddrIter` võimaldab üht tulemust tagastada iteraatorina, ilma kastimata ega `Vec`-i eraldamata.

Puhveripoed valik sõltub sellest, kas ühendused tegelikult kasutavad juhitud vastuvõttu. Programmid, mis ainult edastavad ja vastuvõtavad tavalisi soketeid, ei vaja juhi poe, ja programmid, mis teevad ainult kerge protokollilahendust, ei vaja suuri areene. Kaks `OnceCell`-i edastavad loomise esimesele laenule, `NetBufPool::new` ise ei toota kope eraldust, `NetCore::new` eraldab jagatud käepideks ainult ühe `Rc`-i; `driver_pool` ebaedukad tulemused ei kirjuta pesadesse, et üks ajutine viga ei teeks poodi püsivalt kasutamatut. Juhi pood jaotatakse taustendi poolt kindla blokkide arvuga, lokaalne pood kaardistab areene suurusklasside järgi, nende otstarve erineb, seega ei käivita kumbki teist.

Areen kasvab liikluspursete korral, pärast purske lõppu hoiavad kasutamata blokid endiselt kaardistatud lehti. Igal tummal on juba eksekutoori vabastamistiki, pood peab lihtsalt registreerima end `ReclaimHook`iks, ei vaja oma aegurit ega taustalõimit; ühe sekundi graanul on piisav kasutamata mäluvabastamiseks, ilma et vabastamine ise koormaks. Vabastamine ripub eksekutooris, mitte pooles: vabatuse määramine saab ühtse ajakirje allika, pood ise ei hoi aegurit ega eelda, et on käimasolevas tsüklis.

Soketi deskriptorit saab registreerida ainult üks kord, `Unbound` kasutab tarvitavat `adopt`i, et see piirang kirjutada tüübisüsteemi: käepide liigub väärtusena, üle võtmise järel algväärtust enam ei eksista. Poole seisund kuulub ühele tuma, `NetBufPool`-i `!Send + !Sync` teeb lõimete vahelise jagamise kokkupeedevigaks; lõimete vahel liigub ainult `Unbound`, mille toort käepide on `Send`. Siis ei ole vaja aatomarvureid ega lukke, õigsus on garanteeritud omandiga, mitte sünkroonimisprimitiividega.
