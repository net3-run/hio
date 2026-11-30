[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio રનટાઇમનું Linux બેકએન્ડ, સીધું `io_uring` રો કર્નલ ઇન્ટરફેસ પર આધારિત અમલીકરણ, જે સિંગલ-કોર એક્ઝિક્યુશન લૂપને ટોપોલોજી પ્રોબિંગ, હાઇબ્રિડ વેકઅપ, ફિક્સ્ડ ફાઇલ સ્લોટ્સ, TCP, કર્નલ TLS, UDP બેચિંગ અને સેગમેન્ટેશન એગ્રિગેશન, Unix ડોમેન સોકેટ્સ તથા ફાઇલ એસિન્ક પ્રિમિટિવ્સ પૂરા પાડે છે.

પૂર્ણ થયેલ કર્નલ રિક્વેસ્ટ્સ પરત થાય તે પહેલાં સુધી બફર અને ડિસ્ક્રિપ્શન સ્થિતિ ધારણ કરે છે, જ્યારે સામાન્ય સિસ્ટમ થ્રેડ્સ કોઈપણ રિંગ સાથે સંબંધિત નથી. `hio_linux` રિંગ ઇન્સ્ટન્સ, ઇન-ફ્લાઇટ સ્લોટ્સ અને બફર પૂલને એક જ વર્કર કોર પર પિન કરે છે, અને ફક્ત થ્રેડ-ક્રોસ શેર્ડ વેક હેન્ડલ `LinuxWake` રાખે છે; વેકઅપ પ્રથમ શેર્ડ એટોમિક જાગૃત ફ્લેગ દ્વારા જાય છે, અને સમાન-પ્રોસેસ વર્કર કોર સીધું મેસેજ રિંગ દ્વારા કમ્પ્લીશન ઇવેન્ટ્સ પહોંચાડી શકે છે.

## મુખ્ય લક્ષણો

- ઝીરો-રેપર કર્નલ ઇન્ટરફેસ: સબમિશન ક્યુ એન્ટ્રી, કમ્પ્લીશન ક્યુ એન્ટ્રી અને શેર્ડ રિંગ હેડ કર્નલ ABI મુજબ બાઇટ-દર-બાઇટ મેપ થાય છે, જે કમ્પાઇલ-ટાઇમ સાઇઝ અને ઑફસેટ એસર્શન દ્વારા ચકાસાય છે, અને તૃતીય-પક્ષ રેપર લાઇબ્રેરીનો ઉપયોગ થતો નથી.
- પ્રોગ્રેસિવ ફીચર નેગોશિયેશન: રિંગ ઇનિશિયલાઇઝેશન કર્નલ વર્ઝનના સપોર્ટ સ્તર મુજબ `EINVAL` ફ્લેગ્સ પર બેકઓફ કરે છે, ઑપકોડ પ્રોબિંગ અને રિંગ ડિસ્ક્રિપ્ટર નોંધણી બંને શક્ય તેટલી સક્ષમ કરવામાં આવે છે અને ગેરહાજર હોય ત્યારે સામાન્ય પાથ પર પાછા ફરે છે.
- હાઇબ્રિડ ક્રોસ-કોર વેકઅપ: `LinuxWake` જાગૃત ફ્લેગ, `eventfd` અને લક્ષ્ય રિંગ ડિસ્ક્રિપ્ટર ધરાવે છે; લક્ષ્ય કોર સૂતું ન હોય ત્યારે સિસ્ટમ કૉલ ટ્રિગર થતો નથી, ક્રોસ-વર્કર-કોર માટે પ્રાથમિકતાએ `IORING_OP_MSG_RING` શૂન્ય-હેન્ડલ ડિલિવરી વાપરવામાં આવે છે, અને સામાન્ય થ્રેડ `eventfd` પર પાછા ફરે છે.
- એસિન્ક્રોનસ કેન્સલેશન અને ઓર્ફન રિક્લેમેશન: જ્યારે `OpFuture` ઇન-ફ્લાઇટ સ્થિતિમાં છોડી દેવાય છે, ત્યારે તે બફરની માલિકી સ્લોટ સંદર્ભને પરિવર્તિત કરે છે અને એસિન્ક કેન્સલેશન કતારબદ્ધ કરે છે; કર્નલ મોડી પરત થયા પછી જ બફર, બફર રિંગમાંથી ઉધાર લીધેલો બ્લોક અથવા નવો પ્રાપ્ત ડિસ્ક્રિપ્ટર પરત કરે છે.
- એક-વાર સબમિટ-વેઇટ: વેક પોલિંગ અને સ્ટેજેડ સબમિશન એક જ `submit_and_wait(1, ...)` માંથી કિર્નલમાં પ્રવેશે છે, જેથી વેઇટ રાઉન્ડ હવે સબમિશન માટે વધારાનો એક સિસ્ટમ કૉલ ચૂકવતો નથી.
- ટેમ્પ બફર પુનઃવિનિયોગ: શોર્ટ-પાથ ઓપન અને નાનું સ્કેટર-ગેઠર ડ્રાઇવર-આંતરિક `ScratchPool` શેર કરે છે; પાથ બફર અને `iovec` ટેબલ રાઉન્ડ-દર-માટે પુનઃવિનિયોગિત થાય છે, આઈડલ હોય ત્યારે રિઝર્વ્ડ કેપ પ્રમાણે થ્રોટલેડ રિક્લેમ થાય છે.
- એક-વાર સ્લોટ લુકઅપ: કંપ્લેશન ઈવેન્ટ એક જ `get_checked_mut` થી સમકાળે જનરેશન વેલિડેટ કરીને સ્લોટ મેળવે છે; મુક્ત અથવા એક્સપાયર્ડ કંપ્લેશન સીધા ફેલાય છે, ટેબલમાં પુનરાવર્તિત લુકઅપ નથી.
- સિંક્રનિસ ડિસ્ટ્રક્શન: `LinuxFile` અને `LinuxSock` એક સિંગલ-કોર `Rc<OwnedFd>` શેર કરે છે; ઇન-ફ્લાઇટ ઓપરેશન દરેકે ક્લોન રાખે છે; `Drop` ડિફોલ્ટ `file_drop` / `sock_drop` મારફતે કૉલિંગ થ્રેડ પર કેન્સલ-સેફ રીતે મુક્ત કરે છે, કોઈ ટાસ્ક ક્યૂ નથી.
- કન્ડિશનલ આઈડલ રિક્લેમ: `has_dirty_reclaim` ત્યારે જ ટ્રૂ થાય છે જ્યારે slab માં રિક્લેમેબલ પેજ દેખાય, રિક્લેમ હૂક રિજિસ્ટર્ડ હોય અથવા સ્ટેજેડ બફર રિઝર્વ્ડ કેપ માતબર થઈ જાય; આથી બઝી-વેઇટ લૂપ અનંત સમય સુધી બ્લોક થઈ રહી શકે છે, સ્પિનિંગ વિના.
- ઓર્થોગોનલ ફીચર સ્લાઇસીસ: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` દરેક સ્વતંત્ર રીતે ફીચર-ગેટેડ કમ્પાઇલ થાય છે; બિન-Linux લક્ષ્યો પણ સામાન્ય રીતે કમ્પાઇલ થઈ શકે છે, ફક્ત `LinuxError` એક્સપોર્ટ થાય છે.

## ફીચર ગેટિંગ

| ફીચર નામ          | સાથે સક્ષમ થાય                          | ઉમેરાયેલી ક્ષમતા                                                                                                  |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| ડિફોલ્ટ ખાલી ફીચર | કોઈ નહીં                                | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                              |
| `net`             | કોઈ નહીં                                | સ્પાર્સ ફિક્સ્ડ ફાઇલ સ્લોટ ટેબલ, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                    |
| `tcp`             | `net`                                   | `TcpDriver` અમલીકરણ, બફર રિંગ મેનેજ્ડ રિસીવ (`ENOBUFS` પુનઃભરણ સહિત) અને `SEND_ZC` ઝીરો-કૉપી રાઇટ ફૉલબૅક          |
| `ktls`            | કોઈ નહીં (`tcp` સાથે સક્ષમ કરવું જરૂરી) | `SOL_TLS` / `TCP_ULP` કી ઇન્સ્ટોલેશન અને `AsKtlsFd`                                                               |
| `udp`             | `net`                                   | `UdpDriver` અમલીકરણ, 64-પેકેટ બેચ સેન્ડ/રિસીવ, GSO/GRO સેગમેન્ટ એગ્રિગેશન અને નોન-બ્લોકિંગ બર્સ્ટ ફાસ્ટ પાથ       |
| `uds`             | `net`                                   | `UdsDriver` અમલીકરણ, `AF_UNIX` પાથ અને એબ્સ્ટ્રેક્ટ સોકેટ એસિન્ક કનેક્શન સ્થાપન/સેન્ડ/રિસીવ                       |
| `fs`              | કોઈ નહીં                                | `LinuxFile`, `FsDriver` પોઝિશન્ડ રીડ/રાઇટ, `O_DIRECT`, `fsync`/`fdatasync`, પ્રી-એલોકેશન અને ડિરેક્ટરી મેનેજમેન્ટ |

જ્યારે `fs` અને `tcp` સાથે સક્ષમ કરવામાં આવે છે, ત્યારે `LinuxDriver` વધુમાં `SendFileDriver` લાગુ કરે છે, જે પાઇપ પૂલની મદદથી `splice` દ્વારા ફાઇલથી સોકેટ સુધીનું ઝીરો-કૉપી ટ્રાન્સફર પૂર્ણ કરે છે.

## ફાઇલ લેઆઉટ

- `src/lib.rs`: મોડ્યુલ ગોઠવણી, ફીચર ગેટિંગ અને ક્રેટ રૂટ પબ્લિક એક્સપોર્ટ્સ.
- `src/error.rs`: `LinuxError` અને `io::Error` તરફનું કન્વર્ઝન.
- `src/topo.rs`: `LinuxTopo` ટોપોલોજી પાર્સિંગ (cgroup/cpuset ક્વોટાનું પાલન કરે છે) અને `LinuxClock`.
- `src/uring/abi.rs`: `io_uring` કર્નલ સ્ટ્રક્ચર્સ, કન્સ્ટન્ટ્સ, `op_code` અને સિસ્ટમ કૉલ રેપર્સ.
- `src/uring/ring.rs`: રિંગ મેમરી મેપિંગ, સબમિશન અને કમ્પ્લીશન કર્સર એડવાન્સમેન્ટ.
- `src/uring/mod.rs`: `LinuxPlatform` અને `LinuxDriver` ઇવેન્ટ લૂપ અમલીકરણ.
- `src/wake.rs`: એટોમિક જાગૃત ફ્લેગ, `eventfd` અને મેસેજ રિંગ વેકઅપ `LinuxWake` નું અમલીકરણ.
- `src/cancel.rs`: `UringOp`, `OpFuture` કેન્સલ/રિક્લેમ સ્ટેટ મશીન અને ટાઇમઆઉટ પ્રિમિટિવ.
- `src/net.rs`: સ્પાર્સ ફિક્સ્ડ ફાઇલ સ્લોટ્સ, `LinuxSock`, `UnboundSock`, `LinuxBufPool` અને `NetDriver`.
- `src/bufring.rs`: કર્નલ-રજિસ્ટર્ડ બફર રિંગ `PbufRing` અને સ્લોટ રિક્લેમેશન.
- `src/tcp.rs`: `TcpDriver`, વેક્ટર સેન્ડ/રિસીવ અને `MSG_FASTOPEN` કનેક્શન સ્થાપન.
- `src/tcp_zc.rs`: મેનેજ્ડ રિસીવ, બફર રિંગ `ENOBUFS` સેલ્ફ-હીલિંગ અને `SEND_ZC` ઝીરો-કૉપી સેન્ડ.
- `src/ktls.rs`: `SOL_TLS` કી સ્ટ્રક્ચર્સ અને `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO કંટ્રોલ મેસેજ એન્કોડિંગ/ડિકોડિંગ અને અનુપલબ્ધ કર્નલ માટે ઑટોમેટિક ફૉલબૅક.
- `src/uds.rs`: `UdsDriver` અને ઓર્ફન કનેક્શન રિસીવ ડિસ્ક્રિપ્ટર રિક્લેમેશન.
- `src/fs.rs`: `LinuxFile` અને `FsDriver` નો સંપૂર્ણ એસિન્ક ફાઇલ, ડિરેક્ટરી અને સિંક પ્રિમિટિવ્સ સેટ.
- `src/splice.rs`: પાઇપ પૂલ મેનેજમેન્ટ અને `SendFileDriver`.
- `examples/wake_cancel.rs`: ક્રોસ-થ્રેડ વેકઅપ, એસિન્ક નોપ ઑપરેશન અને ટાઇમઆઉટ બફર રિટર્નનું ડેમો.

## ઉપયોગ અને ઇન્ટરફેસ

નીચેનું સંપૂર્ણ રન-કરી શકાય તેવું ઉદાહરણ `examples/wake_cancel.rs` ને અનુરૂપ છે:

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

### મૂળભૂત ડ્રાઇવર અને ક્રોસ-કોર વેકઅપ

- `LinuxPlatform` એ `Platform` લાગુ કરે છે, `new_driver` દ્વારા વર્તમાન થ્રેડ સાથે બંધાયેલ `Rc<LinuxDriver>` અને થ્રેડ-ક્રોસ પાસ કરી શકાય તેવું `LinuxWake` બનાવે છે.
- `LinuxDriver` `IoDriver` ઇમ્પ્લીમેન્ટ કરે છે (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), અને `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` તથા સ્ટેટસ નિરીક્ષણ મેથડ્સ (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) પૂરા પાડે છે.
- `LinuxWake` એ `RemoteWake` લાગુ કરે છે; `wake` સામાન્ય થ્રેડ્સ માટે છે, અને જ્યારે કૉલ કરતો થ્રેડ ડ્રાઇવર ધરાવે છે ત્યારે `wake_from_core` પ્રાથમિકતાએ મેસેજ રિંગ દ્વારા સીધું ડિલિવર કરે છે.
- `op_code` આંતરિક પ્રોબ્સ દ્વારા વપરાતા `io_uring` ઓપરેશન-કોડ કન્સ્ટન્ટ્સ એક્સપોઝ કરે છે.

### ટોપોલોજી પ્રોબિંગ અને ક્લોક

- `LinuxTopo` એ `Topology` લાગુ કરે છે, જે સિસ્ટમ CPU, NUMA નોડ્સ, હાઇપરથ્રેડિંગ ગ્રુપ્સ અને cpuset/cgroup મર્યાદાઓ વાંચે છે તથા કોર એફિનિટી બાઇન્ડિંગ પ્રદાન કરે છે.
- `LinuxClock` એ `Clock` લાગુ કરે છે, `mono_now_ns` મોનોટોનિક નેનોસેકન્ડ ટાઇમસ્ટેમ્પ પરત કરે છે.
- `platform::IS_NATIVE` દર્શાવે છે કે વર્તમાન બિલ્ડ Linux પ્લેટફોર્મ માટે છે કે નહીં.

### સામાન્ય સોકેટ્સ અને ફિક્સ્ડ ફાઇલ ટેબલ

`net` ફીચર સક્ષમ કરવું જરૂરી છે.

- `UnboundSock` ચોક્કસ `io_uring` રિંગ સાથે બિનબંધાયેલ અંતર્ગત સોકેટ ડિસ્ક્રિપ્ટરને રેપ કરે છે (`AsRawFd` અને `AsFd` લાગુ કરે છે; `domain` / `sock_type` પ્રોટોકોલ ફેમિલી અને પ્રકાર જોવા માટે), અને `sock_adopt` દ્વારા લક્ષ્ય કોર પર સ્થળાંતર કરી શકાય છે.
- `LinuxSock` વૈકલ્પિક ફિક્સ્ડ ફાઇલ સ્લોટ ઇન્ડેક્સ (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`) ધરાવે છે, અને માલિકીના વિનાશ સાથે આપમેળે સ્લોટ નોંધણી રદ કરે તેમજ ડિસ્ક્રિપ્ટર બંધ કરે છે.
- `LinuxBufPool` અને `LinuxManagedBuf` પેજ-એરેના આધારે મેનેજ થતા રિસીવ બફર્સ પ્રદાન કરે છે; તે કર્નલ બફર રિંગ નોંધણીને સપોર્ટ કરે છે (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` `NetDriver` ઇમ્પ્લીમેન્ટ કરે છે (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, ડિફોલ્ટ `sock_drop`), અને ફિક્સ્ડ ફાઇલ ટેબલ નિરીક્ષણ તથા પોલિંગ ઇન્ટરફેસ (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`) પૂરા પાડે છે.

### TCP ટ્રાન્સપોર્ટ અને કર્નલ એન્ક્રિપ્શન

- `tcp` ફીચર સક્ષમ કર્યા પછી, `LinuxDriver` એ `TcpDriver` લાગુ કરે છે, જેમાં `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO કનેક્શન સ્થાપન સપોર્ટ કરે છે), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` અને `tcp_shutdown` નો સમાવેશ થાય છે.
- જ્યારે `tcp` અને `ktls` સાથે સક્ષમ કરવામાં આવે છે, ત્યારે `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` કન્સ્ટન્ટ્સ અને `TlsCryptoInfo` શ્રેણીના સ્ટ્રક્ચર્સ એક્સપોર્ટ થાય છે; `LinuxSock` ઉપલબ્ધ `AsKtlsFd` અમલીકરણ પ્રદાન કરે છે જેથી કર્નલમાં સેન્ડ/રિસીવ કી ઇન્જેક્ટ કરી શકાય.

### UDP બેચિંગ અને સેગમેન્ટ એગ્રિગેશન

`udp` ફીચર સક્ષમ કરવું જરૂરી છે.

- `LinuxDriver` એ `UdpDriver` લાગુ કરે છે, જેમાં સિંક્રોનસ કન્ફિગરેશન (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), એસિન્ક સિંગલ-પેકેટ અને બેચ સેન્ડ/રિસીવ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) તથા નોન-બ્લોકિંગ ફાસ્ટ પાથ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) નો સમાવેશ થાય છે.
- એક બેચની ઉપરની મર્યાદા 64 ડેટાગ્રામ છે; GSO સિંગલ-પેકેટ પેલોડ મર્યાદા પ્રોટોકોલ ફેમિલી મુજબ IPv4 65507 બાઇટ્સ / મૂળ IPv6 65487 બાઇટ્સ સુધી ઘટે છે (`gso_max_seg` પ્રોબ નિષ્ફળ થાય અથવા ડિગ્રેડ થાય ત્યારે 1 પરત કરે છે); જ્યારે કર્નલ `UDP_SEGMENT` ને સપોર્ટ કરતું ન હોય અથવા મર્યાદા ઓળંગવાની ભૂલ આપે ત્યારે આપમેળે વિભાજન કરે છે અથવા `sendmmsg` પાથ પર સ્વિચ કરીને મોકલે છે.

### Unix ડોમેન સોકેટ્સ

`uds` ફીચર સક્ષમ કરવું જરૂરી છે.

- `LinuxDriver` એ `UdsDriver` લાગુ કરે છે, જે `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` અને `uds_shutdown` પ્રદાન કરે છે, તથા પાથ અને એબ્સ્ટ્રેક્ટ નેમસ્પેસ સોકેટ્સને સપોર્ટ કરે છે.

### ફાઇલ ઑપરેશન્સ અને ઝીરો-કૉપી સેન્ડ

- `fs` ફીચર ચાલુ કર્યા બાદ `LinuxFile` (`raw_fd` અને `AsRawFd`) ઇક્સપોર્ટ થાય છે, `LinuxDriver` `FsDriver` ઇમ્પ્લીમેન્ટ કરે છે, અને `direct_supported` પ્રોબ, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` અને `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` વાટે), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ડિફોલ્ટ `file_drop`, તેમજ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir` પૂરા પાડે છે.
- જ્યારે `fs` અને `tcp` સાથે સક્ષમ કરવામાં આવે છે, ત્યારે `LinuxDriver` એ `SendFileDriver::send_file_raw` લાગુ કરે છે, જે કર્નલમાં જોડીના પાઇપ્સ કેશ કરે છે અને `splice` દ્વારા ફાઇલના વિસ્તારોને એસિન્ક રીતે સ્ટ્રીમિંગ સોકેટમાં ખસેડે છે.

### બિન-Linux ક્રોસ-બિલ્ડ

બિન-Linux લક્ષ્યો પર ડ્રાઇવર, નેટવર્ક અને ફાઇલ પ્રકારો એક્સપોર્ટ થતા નથી; ફક્ત `LinuxError` અને `From<LinuxError> for io::Error` રાખવામાં આવે છે, જેથી ઉપરનું વર્કસ્પેસ macOS, Windows વગેરે પર ક્રોસ-પ્લેટફોર્મ કમ્પાઇલ અને ચકાસણી પૂર્ણ કરી શકે.
