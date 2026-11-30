[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Kiungo cha nyuma cha Linux kwa hio runtime, limetengenezwa moja kwa moja kulingana na kiti cha kernel cha `io_uring`, likitoa kwa mzunguko wa kutumwa kwenye kiini kimoja utambuzi wa topolojia, utawazishaji mchanganyiko, nafasi zisizobadilika za faili, TCP, TLS ya kernel, usambazaji wa UDP kwa makundi na uunganishaji wa sehemu, soketi za eneo la Unix na vifungo vya asinkroni vya faili.

Demandi za kernel za aina ya kumaliza hurudi na kuendelea kubeba buffer na hali ya maelezo hadi kutolewa, na nyuklia za mfumo za kawaida hazitajili kwenye pete yeyote. `hio_linux` inaandaa pete, nafasi zilizopo na poili ya buffer kwenye kiini kimoja cha kazi, na kushiriki tu kiti cha kutawazisha `LinuxWake` kati ya nyuklia; utawazishaji unapendelea alama ya atomiki ya kutulia iliyoshirikiwa, na kiini cha kazi cha mfululo huo kinaweza kutuma tukio la kumaliza moja kwa moja kupitia pete ya ujumbe.

## Sifa kuu

- Kiti cha kernel kisicho na uvumbuzi: vipengele vya kundi la mzaa, vipengele vya kundi la kumaliza na kichwa cha pete kilichoshirikiwa vinaandikishwa kwa bajeti ya ABI ya kernel, vilivyothibitishwa na maamukani ya ukubwa na mwingiliano wa wakati wa kutumwa, bila kutumia maktaba za uvumbuzi za wingu.
- Ushauriano wa sifa kwa hatua: kuanzishwa kwa pete linaondoka kwa alama ya `EINVAL` kulingana na kipimo cha msaada wa toleo la kernel; utambuzi wa maelezo na usajili wa vigezo vya pete vinajaribiwa kuwazi na kutoroka kwenye njia ya jumla kama vikiwepo.
- Utawazishaji mchanganyiko kati ya nyuklia: `LinuxWake` inabeba alama ya kutulia, `eventfd` na kigezo cha pete ya dhumu; kiini cha dhumu chikichakaa hakitoi system call, nyuklia za kazi zinazofanana zinapendelea kutumia `IORING_OP_MSG_RING` bila kiti cha kutuma, na nyuklia za kawaida zinarudi kwenye `eventfd`.
- Ukaguzi wa asinkroni na uokeshaji wa vitu visivyo na mwenyelezi: `OpFuture` inahamishia haki ya buffer kwenye muktadha wa nafasi na kuingiza ukaguzi wa asinkroni kwenye kundi, na baada ya kernel kutorudia polepole, buffer, sehemu za pete ya buffer au kigezo kipya cha kupokea hutolewa.
- Kusubiri kwa uwasilishaji mmoja: kuamsha uchunguzi wa mara kwa mara na uwasilishaji uliowekwa kando huingia kerneli pamoja kupitia `submit_and_wait(1, ...)`; duru za kusubiri hazihitaji tena simu ya mfumo ya ziada kwa ajili ya uwasilishaji.
- Kutumia tena vitaliazi vya muda: kufungua kwa njia fupi na operesheni ndogo za scatter-gather hushiriki `ScratchPool` ndani ya kidereva; vitaliazi vya njia na majedwali ya `iovec` hutumika tena kati ya duru, na wakati havitumiki hurejeshwa kwa kiwango kilichodhibitiwa kulingana na kikomo cha uhifadhi.
- Utafutaji wa sloti mara moja: tukio la ukamilishaji hutumia `get_checked_mut` mara moja ili kuthibitisha kizazi na kupata sloti kwa wakati mmoja; ukamilishaji uliotolewa au ulio pitwa na wakati hutupwa moja kwa moja, bila kutafuta tena kwenye jedwali.
- Uvunjaji wa usawaziri: `LinuxFile` na `LinuxSock` hushiriki `Rc<OwnedFd>` ya thread moja; kila operesheni inayoendelea inashikilia clone; `Drop` kupitia `file_drop` / `sock_drop` chaguo-msingi hughairi na kuachilia kwa usalama kwenye thread inayotoa wito, bila kuweka kazi kwenye foleni.
- Urejeshaji wa masharti wakati bila shughuli: `has_dirty_reclaim` huwekwa kuwa kweli tu ikiwa slab ina kurasa zinazoweza kurejeshwa, ndoano ya urejeshaji imesajiliwa, au kitaliazi cha kuweka muda kimezidi kikomo cha uhifadhi; kwa hiyo, kitanzi cha kutofanya kazi kinaweza kuzuia kwa muda usio na kikomo badala ya kuzunguka bure.
- Sektia za sifa zenye mstari: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` zote zinaunganishwa kwa utengenezi wa siku nyingine; lengo lisilo Linux linaweza bado kutengenezwa kwa kawaida, na kutoa tu `LinuxError`.

## Mida ya sifa

| Jina la sifa               | Inapoingizwa                    | Mwezo mpya                                                                                                                                          |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Sifa tupu ya chaguo-msingi | Hakuna                          | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                                |
| `net`                      | Hakuna                          | Jedwali la nafasi zisizobadilika za faili taa, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                        |
| `tcp`                      | `net`                           | Utelemkezaji wa `TcpDriver`, kupokea kwa buffer iliyoshikiliwa na pete (ikiwa na `ENOBUFS` kutakaidi) na kutoka kwa `SEND_ZC` bila nukuu            |
| `ktls`                     | Hakuna (inahitaji `tcp` kuwemo) | Uwekaji wa kaa za `SOL_TLS` / `TCP_ULP` na `AsKtlsFd`                                                                                               |
| `udp`                      | `net`                           | Utelemkezaji wa `UdpDriver`, kupokea na kutuma kwa makundi ya pakiti 64, uunganishaji wa sehemu GSO/GRO na njia ya haraka isiyo na uzuizaji         |
| `uds`                      | `net`                           | Utelemkezaji wa `UdsDriver`, njia za `AF_UNIX` na soketi za abstract ambazo zinajenga muunganisho wa asinkroni kwa kupokea na kutuma                |
| `fs`                       | Hakuna                          | `LinuxFile`, `FsDriver` ya kusoma na kuandika katika nafasi maalum, `O_DIRECT`, `fsync`/`fdatasync`, uwakala wa mfululizo na usimamizi wa vidirisha |

Wakati `fs` na `tcp` zinapoingizwa pamoja, `LinuxDriver` inatelemka `SendFileDriver` kwa ziada, ikitumia poili ya mabomba kupitia `splice` kufanya usafirishaji wa faili kwenda kwenye soketi bila nukuu.

## Mpangilio wa faili

- `src/lib.rs`: mpangilio wa moduli, mida ya sifa na kutoa awali la msingi wa crate.
- `src/error.rs`: `LinuxError` na kubadilika kwake kufikilia `io::Error`.
- `src/topo.rs`: uchambuzi wa topolojia ya `LinuxTopo` (ukiangalia mipaka ya cgroup/cpuset) na `LinuxClock`.
- `src/uring/abi.rs`: vifaa vya kernel ya `io_uring`, vigezo, `op_code` na uvumbuzi wa system calls.
- `src/uring/ring.rs`: mpangilio wa kumbukumi ya pete, mzunguko wa kumaisha na uendeshaji wa vichwa vya kumaliza.
- `src/uring/mod.rs`: utelemkezaji wa mzunguko wa matukio wa `LinuxPlatform` na `LinuxDriver`.
- `src/wake.rs`: alama ya atomiki ya kutulia, `eventfd` na utelemkezaji wa utawazishaji kwa pete ya ujumbe `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` mashine ya hali ya ukaguzi na vifungo vya muda wa kupita.
- `src/net.rs`: nafasi zisizobadilika za faili taa, `LinuxSock`, `UnboundSock`, `LinuxBufPool` na `NetDriver`.
- `src/bufring.rs`: pete ya buffer `PbufRing` iliyosajiliwa na kernel na uokeshaji wa nafasi.
- `src/tcp.rs`: `TcpDriver`, kupokea na kutuma kwa vector na kujenga muunganisho wa `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: kupokea kwa buffer iliyoshikiliwa, uzalishaji wa kiumbe cha `ENOBUFS` wa pete ya buffer na kutuma kwa `SEND_ZC` bila nukuu.
- `src/ktls.rs`: muundo wa kaa za `SOL_TLS` na `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, eneo na ukandizi wa ujumbe wa usimamizi wa GSO/GRO na kutoroka kwa kiotomati kwa kernel isiyo wezekanayo.
- `src/uds.rs`: `UdsDriver` na uokeshaji wa vigezo vya kupokea vya muunganisho usiowa na mwenyelezi.
- `src/fs.rs`: `LinuxFile` na `FsDriver` vifungo vyote vya asinkroni vya faili, vidirisha na usawazishaji.
- `src/splice.rs`: usimamizi wa poili ya mabomba na `SendFileDriver`.
- `examples/wake_cancel.rs`: mfano wa utawazishaji kati ya nyuklia, vitendo tupu vya asinkroni na uokeshaji wa buffer baada ya muda kupita.

## Matumizi na kiti cha kurudi

Mfano kamili unaoweza kutumwa hapa chini unalingana na `examples/wake_cancel.rs`:

```rust
//! Hybrid wake, async no-op and buffer-returning timeout on one Linux loop.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::LinuxPlatform;
  use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let (driver, wake) = LinuxPlatform::new_driver(&DriverCfg::new())?;

    // A plain operating-system thread owns no ring, so it raises the counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // The async no-op resolves through the same loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // The timeout keeps the buffer alive and hands it back on expiry.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Dira ya msingi na utawazishaji kati ya nyuklia

- `LinuxPlatform` inatelemka `Platform`, ikitengeneza kwa `new_driver` `Rc<LinuxDriver>` iliyoimba kwa nyuklia ya sasa na `LinuxWake` inayoweza kupitishwa kati ya nyuklia.
- `LinuxDriver` hutekeleza `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), na hutoa `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` pamoja na mbinu za kuchunguza hali (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` inatelemka `RemoteWake`; `wake` inatumika na nyuklia za kawaida, na `wake_from_core` inapendelea kutuma moja kwa moja kupitia pete ya ujumbe wakati nyuklia inayoitisha ina diria.
- `op_code` inatoa vigezo vya maelezo ya `io_uring` ambavyo tumika na viprobe vya ndani.

### Utambuzi wa topolojia na saa

- `LinuxTopo` inatelemka `Topology`; inasoma CPU za mfumo, nodi za NUMA, vikundi vya hyperthreading na mipaka ya cpuset/cgroup, na kutoa kuimba kiini kwa ushirikiano.
- `LinuxClock` inatelemka `Clock`; `mono_now_ns` inarudisha alama ya muda ya nanosekundi isiyo na mwingiliano.
- `platform::IS_NATIVE` inaonyesha ikiwa ujenzi wa sasa unalenga mstari wa Linux.

### Soketi za jumla na jedwali la faili lisilo badilika

Inahitaji sifa ya `net` iwe wezeshe.

- `UnboundSock` inavumbua kigezo cha soketi ya chini ambacho hakijaimbikwa kwenye pete maalum ya `io_uring` (inatelemka `AsRawFd` na `AsFd`; `domain` / `sock_type` kuona familia ya protokoli na aina), na inaweza kuhamishwa kwenye kiini cha dhumu kupitia `sock_adopt`.
- `LinuxSock` ina index ya nafasi ya faili isiyobadilika ambayo inaweza kuwa wazi (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`); wakati haki ya umiliki inainuliwa, nafasi hutolewa na kufungwa kigezo kiotomati.
- `LinuxBufPool` na `LinuxManagedBuf` hutoa buffer za kupokea zilizosimamiwa kwa arena za kurasa; zinapenda kusakinisha pete ya buffer ya kernel (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` hutekeleza `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` chaguo-msingi), na hutoa violesura vya kuchunguza jedwali la faili zilizowekwa na vya polling (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### Usafirishaji wa TCP na usimbishaji wa kernel

- Baada ya kuziwa sifa ya `tcp`, `LinuxDriver` inatelemka `TcpDriver`, ikiwa na `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (ikiwa na TFO ya kujenga), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` na `tcp_shutdown`.
- Wakati `tcp` na `ktls` zinapoziwa pamoja, huunda `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, vigezo vya `TLS_CIPHER_*` na muundo wa mfululizo wa `TlsCryptoInfo`; `LinuxSock` inatoa `AsKtlsFd` ili inaweza kuweka kaa za kupokea na kutuma kwenye kernel.

### Usambazaji wa UDP na uunganishaji wa sehemu

Inahitaji sifa ya `udp` iwe wezeshe.

- `LinuxDriver` inatelemka `UdpDriver`, ikiwa na usambazaji wa sync (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), kupokea na kutuma kwa pakiti moja na makundi kwa asinkroni (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) na njia za haraka isiyo na uzuizaji (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Kikomo cha kundi moja ni datagrami 64; kikomo cha mzuani wa pakiti moja ya GSO kulingana na familia ya protokoli ni IPv4 65507 baite / IPv6 asilia 65487 baite (baada ya `gso_max_seg` kushindwa au kudowngrade, inarudisha 1); kernel isikiwezekanayo kuitumia `UDP_SEGMENT` au hitia kikomo inaweza kugawanya kiotomati au kubadilisha kwenye njia ya `sendmmsg` kumtumia.

### Soketi za eneo la Unix

Inahitaji sifa ya `uds` iwe wezeshe.

- `LinuxDriver` inatelemka `UdsDriver`, ikiwa na `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` na `uds_shutdown`, ikikita soketi za njia na abstract namespace.

### Vitendo vya faili na kutuma bila nukuu

- Kipengele `fs` kikiwashwa, `LinuxFile` (`raw_fd` na `AsRawFd`) husafirishwa nje, `LinuxDriver` hutekeleza `FsDriver`, na hutoa uchunguzi wa `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` na `SyncMode::Barrier` hutumia `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` chaguo-msingi, pamoja na `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Wakati `fs` na `tcp` zinapoziwa pamoja, `LinuxDriver` inatelemka `SendFileDriver::send_file_raw`, ikibeba mabomba yaliyopangiwa kati ya nyuklia na kusafirisha eneo la faili kwenye soketi ya msogoro kwa asinkroni kupitia `splice`.

### Ujenzi wa cross-build ambao sio Linux

Kwenye lengo lisilo Linux, hakuwezi kutoa diria, mtandao na aina za faili; inabaki na `LinuxError` na `From<LinuxError> for io::Error` tu, na kuhakikisha kwamba maeneo ya juu yanaweza kukamilisha ujenzi na uhakiki wa mstari wa pamoja kwenye mazingira kama macOS, Windows, n.k.
