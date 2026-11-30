[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio ሪዌከ የLinux ባክ-ኤንድ፣ በ`io_uring` የምብራራ ከርኔል መዋቅር ላይ በቀጥታ የተገነባ፤ ለአንድ-ኒውክሊስ ፈጸመ-ሌፕ የቶፖሎጂ መገምገም፣ ሙላቅ አውጪ፣ ቋሚ የፋይል ክፍሎች፣ TCP፣ የከርኔል TLS፣ UDP ጥቅልት ክፍፍልና ክፍፍል ማጥላት፣ Unix ጋብታ ሶክትፕ እና የፋይል አሲንክሮነስ መሠረታዊ ቁልፎች ይሰጣል።

የተጠናቀቁ የከርኔል ጠይቆች ገና መመለስ፣ የማከማቻና የመግለጫ ነብር ይይዛሉ፤ የመደበኛ ሲስተም ንጽሆች ምንም ሉጅ ጋር አይዛመዱም። `hio_linux` የሉጅ አቅራቢያ፣ በእንቅብ ላይ ያሉ ክፍሎችና የማከማቻ ጋሪ በአንድ የሥራ ኒውክሊስ ላይ ይጠጋሉ፤ በኖሪ ንጽሆች መካከል የሚጋራው አውጪ መቆጣጠሪያ `LinuxWake` ብቻ ነው፤ አውጭ በመጀመሪያ የተጋራ አቶምክ የግንባታ ቅጣት ይጠቀማል፣ የአንደኛ ፕሮሰስ የሥራ ኒውክሊሶች በግላ ሉጅ ልዩነት ኃደረ-ክፍያ ማድረስ ይችላሉ።

## ዋና መኖያ ክፍሎች

- ያለ መጨቀለያ ከርኔል መዋቅር፡ የቅረጽ ዝርዝር ክፍሎች፣ የተጠናቀቁ ዝርዝር ክፍሎችና የተጋራ ሉጅ ጫፎች በከርኔል አቢ-አይ-አይ በቫይት-ቫይት የተስማሙ፣ በኮምፒል-ታይም መጠንና አግድ ውጥረት የሚፈተሹ፣ በማናፈሻ መጨቀለያ ልብ አይደሉም።
- ተደጋጋም ስልጠና ውይይት፡ የሉጅ መነሻ በከርኔል ውግዛት ደረጃ መሠረት `EINVAL` ቅጣት ይመለሳል፤ ኦፐሬሽን ኮድ ፍለጋና የሉጅ መግለጫ መገልገል ሁሉም ይሞከራሉ እና ሲጠፉ ወደ ሁሉም-ሰው መንገድ ይመለሳሉ።
- ሙላቅ ኮር-ማሻገሪ አውጪ፡ `LinuxWake` የግንባታ ቅጣት፣ `eventfd` እና የግብይት ሉጅ መግለጫ ይይዛል፤ ግብይት ኮር ጫፍ ላይ ሲሆን የሲስተም ጠቋሚ አይነካም፣ ኮር-ማሻገሪ የሥራ ኮሮች በ`IORING_OP_MSG_RING` ያለ ሚሽን ማስገባት ይፈላጊ ይሸማላሉ፣ የመደበኛ ንጽሆች ወደ `eventfd` ይመለሳሉ።
- አሲንክሮነስ ማቋረጥና አትኩር መመለስ፡ `OpFuture` በእንቅብ ውጥረት ሲተባበስ የማከማቻ ባህሪን ወደ ክፍል አገልጋይ ያስገራ እና አሲንክሮነስ ማቋረጥ ይቀርጻል፣ ከርኔል ግድፍ መመልሱ ከተፈጸመ በኋላ የማከማቻ፣ የማከማቻ ሉጅ ማስተዋወቅ ወይም አዲስ የመቀበያ መግለጫ ይፈታግባል።
- የአንድ ጊዜ ማስገባት መጠበቅ፡ የማስታወቂያ ማጭማጭ እና የተዘጋጀ ማስገባት በአንድ `submit_and_wait(1, ...)` ውስጥ ወደ ኩርነል ይገባሉ፣ የመጠበቅ ዙር ለማስገባት ተጨማሪ የስርዓት ጥያቄ አይከፍልም።
- የጊዜያዊ መጋጠሚያ እንደገና ጠቀም፡ የታራራ መንገድ ክፍት እና ንክኪ የተሳሰረ-ተጠቃለለ በአኪተሩ ውስጥ `ScratchPool` ይካፈላሉ፣ የመንገድ መጋጠሚያ እና `iovec` ሰንጠባ ለአብዛኛዎቹ ዙሮች እንደገና ይጠቀማሉ፣ ሲቆዩም በመጠቀም ገደብ መከፋፋሊያ መመልሰ ይከናወናል።
- አንድ ሴት ፍለጋ፡ የተጠናቀቀ ውጤት በአንድ `get_checked_mut` ጊዜ በአንድ ጊዜ ትውድርን ይረዳል እና ሴቱን ይገኛል፣ ቀድሞ ተቆጥሮ ወይም ያልፈ ውጤቶች በቀጥታ ይገድላሉ፣ እንደገና ፍለጋ አይደለም።
- ተዛማጅ ፈራሽ፡ `LinuxFile` እና `LinuxSock` አንድ-አምሳሊ `Rc<OwnedFd>` ይካፈላሉ፣ በጊዜ ውስጥ ያሉ ተግባራት እያንዳንዳቸው ክሊኦን ይይዛሉ፤ `Drop` በጠቀሜታ ጊዜ በማሳሰቢያ ንጥረ ነገር ላይ የማሰቀሚያ ደህንነት ያለው ክፈት በ `file_drop` / `sock_drop` ይከናወናል፣ ማስጀመሪያ ሥርዓት አይጨምርም።
- ሁኔታ-ዝምድና የፈራሽ መመልሰ፡ `has_dirty_reclaim` `slab` ውስጥ መመለስ ይቻላሉ ገጻት ሲኖሩ፣ የመመለሻ መስጠት ክፍት ሲሆን ወይም የተዘጋጀ መጋጠሚያ በመጠቀም ገደብ ሲገፋ እንጂ ብቻ እውነት ይሆናል፣ ባዶ ዙር ስለዚህ ያለመዞር ገድ ሊጠብቅ ይችላል።
- ተለዋዋጭ ክፍል ሽግግግ፡ `net`፣ `tcp`፣ `udp`፣ `uds`፣ `fs`፣ `ktls` ሁሉም በየቻሉ ወድቀ-ኮምፒል ይከፈታሉ፤ ከ-Linux ውጪ ግብይቶች ጎንጂግ ኮምፒል ይችላሉ፣ `LinuxError` ብቻ ይረጋላሉ።

## የክፍል መቆጣጠሪያ

| የክፍል ስም  | ተያዘ ክፈታ                         | አዲስ ችሎታ                                                                                     |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| ትናንሽ ክፍል | ምንም                             | `LinuxPlatform`፣ `LinuxDriver`፣ `LinuxWake`፣ `LinuxTopo`፣ `LinuxClock`፣ `LinuxError`        |
| `net`    | ምንም                             | ቀጣይ-ቋሚ የፋይል ክፍል ገበገባ፣ `UnboundSock`፣ `LinuxSock`፣ `LinuxBufPool`፣ `LinuxManagedBuf`         |
| `tcp`    | `net`                           | `TcpDriver` ማረጋገጫ፣ የማከማቻ ሉጅ ተከታታይ የመቀበያ (ማካካኒያ `ENOBUFS` ተመሳሳይ) እና `SEND_ZC` ዜሮ-ኮፒ ውጭኛ መመለሻ |
| `ktls`   | ምንም (ከ`tcp` ጋር አብሮ መክፈት ያስፈልጋል) | `SOL_TLS` / `TCP_ULP` የመግቢያ ኪ ቁልፍ ማስገባት እና `AsKtlsFd`                                       |
| `udp`    | `net`                           | `UdpDriver` ማረጋገጫ፣ 64 ጥቅልት ክፍፍልና ማስገባት፣ GSO/GRO ክፍፍል ማጥላት እና ያልተጠበቀ ተከታታይ ፈጣር መንገድ          |
| `uds`    | `net`                           | `UdsDriver` ማረጋገጫ፣ `AF_UNIX` መንገድ እና አብስትራክት ሶክትፕ አሲንክሮነስ ግንኝት-ክፍፍል                         |
| `fs`     | ምንም                             | `LinuxFile`፣ `FsDriver` ተከታታይ ንቁ-መጻጫ፣ `O_DIRECT`፣ `fsync`/`fdatasync`፣ ማስፋትና የዶረር አስተዳደር    |

`fs` እና `tcp` በአንድ ጊዜ ሲከፈቱ፣ `LinuxDriver` ተጨማሪ `SendFileDriver` ያረጋግጣል፣ በፒፕ-ጋሪ በ`splice` ከፋይል ወደ ሶክትፕ ዜሮ-ኮፒ ሽግግር ያከናወናል።

## የፋይል ስርጭት

- `src/lib.rs`፡ የሞዱል ድርጅት፣ የክፍል መቆጣጠሪያና ክሬት ጫፍ መጋረጃ ኃሪጋ።
- `src/error.rs`፡ `LinuxError` እና ወደ `io::Error` ለውጥ።
- `src/topo.rs`፡ `LinuxTopo` ቶፖሎጂ ፈቃድ (ከ cgroup/cpuset ዋጋት ጋር) እና `LinuxClock`።
- `src/uring/abi.rs`፡ `io_uring` የከርኔል ቅብሎች፣ ቋሚዎች፣ `op_code` እና የሲስተም ጠቋሚ መጨቀላዊያ።
- `src/uring/ring.rs`፡ የሉጅ የማከማቻ መጋባት፣ የቅረጽና የማጠናከሪያ ኳርሶር ፈጸሚያ።
- `src/uring/mod.rs`፡ `LinuxPlatform` እና `LinuxDriver` ኤቨንት-ሌፕ ማረጋገጫ።
- `src/wake.rs`፡ የአቶምክ የግንባታ ቅጣት፣ `eventfd` እና የግላ ሉጅ አውጪ ማረጋገጫ `LinuxWake`።
- `src/cancel.rs`፡ `UringOp`፣ `OpFuture` ማቋረጥ-መመለስ ነብር ዋጋ እና የጊዜ ማቆየት መሠረታዊ ቁልፎች።
- `src/net.rs`፡ ቀጣይ-ቋሚ የፋይል ክፍሎች፣ `LinuxSock`፣ `UnboundSock`፣ `LinuxBufPool` እና `NetDriver`።
- `src/bufring.rs`፡ በከርኔል የተመዘገበ የማከማቻ ሉጅ `PbufRing` እና የክፍል መመለሻ።
- `src/tcp.rs`፡ `TcpDriver`፣ ቫክተር ክፍፍልና ማስገባት እና `MSG_FASTOPEN` ግንኝት።
- `src/tcp_zc.rs`፡ ተከታታይ የመቀበያ፣ የማከማቻ ሉጅ `ENOBUFS` ተሠራ እና `SEND_ZC` ዜሮ-ኮፒ ማስገባት።
- `src/ktls.rs`፡ `SOL_TLS` የመግቢያ ኪ ቅብሎች እና `install_ktls_key`።
- `src/udp.rs`፡ `UdpDriver`፣ GSO/GRO የመቆጣጠሪያ መልዋወጫ ኮድ-ዴኮድ እና ያልተቻለ ከርኔል ተነሳሽ መመለሻ።
- `src/uds.rs`፡ `UdsDriver` እና አትኩር ግንኝት የመቀበያ መግለጫ መመለሻ።
- `src/fs.rs`፡ `LinuxFile` እና `FsDriver` ሙሉ የፋይል፣ የዶረርና የማስተጋጃጀት መሠረታዊ ቁልፎች።
- `src/splice.rs`፡ የፒፕ ጋሪ ክፍያ አስተዳደር እና `SendFileDriver`።
- `examples/wake_cancel.rs`፡ ኮር-ማሻገሪ አውጪ፣ አሲንክሮነስ ነፍስተ-ጥበቃ እና የጊዜ ማቆየት የማከማቻ መመለሻ መርሐፍጻ።

## መጠቀምና መዋቅር

ከታች ባለው ሙሉ ተግባራዊ ምሳሌ `examples/wake_cancel.rs` ይመሳሰላል፦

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

### መሠረታዊ ጌጋ እና ኮር-ማሻገሪ አውጪ

- `LinuxPlatform` `Platform` ያረጋግጣል፣ በ`new_driver` ምስጢርን በአሁኑ ንጽህ ጋር የተያያዘ `Rc<LinuxDriver>` እና ኮር-ማሻገሪ `LinuxWake` ይፈጥራል።
- `LinuxDriver` `IoDriver` ይሥራል (`submit_wait`፣ `flush_submit`፣ `reclaim_idle`፣ `has_dirty_reclaim`፣ `local_wake`)፣ እና `nop`፣ `timeout_with_buf`፣ `submit_nop`፣ `submit_poll_in`፣ `take_slot_res` እንዲሁም የሁነት ክፍት ዘንድሬያሟ (ረፌያሟ፣ `setup_flag`፣ `feat_flag`፣ `supports_op`፣ `ring_registered`፣ `no_iowait`፣ `live_slot_cnt`፣ `live_page_cnt`፣ `msg_wake_cnt`፣ `event_wake_cnt`) ይሰጣል።
- `LinuxWake` `RemoteWake` ያረጋግጣል፣ `wake` የመደበኛ ንጽሆች ላይ ይጠቀማል፣ `wake_from_core` ጠቋሚ ንጽህ ጌጋ ሲይዝ በግላ ሉጅ ልዩነት ይፈላጊ ይሸማላል።
- `op_code` ውስጣዊ ፍለጋ የሚጠቀሙትን `io_uring` ኦፐሬሽን ኮድ ቋሚዎች ያብራራል።

### ቶፖሎጂ ፍለጋና ሰዓት

- `LinuxTopo` `Topology` ያረጋግጣል፣ የሲስተም CPU፣ NUMA ኖድፁ፣ ሐጃ-ትሬድ ጥቅሎችንና cpuset/cgroup ገደቦችን ያነባው እና ኮር-ጣልቅ ማያያዝ ይሰጣል።
- `LinuxClock` `Clock` ያረጋግጣል፣ `mono_now_ns` ተከታታይ ናኖ-ሰከንድ ጊዜ ትዕዛዝ ይመልሳል።
- `platform::IS_NATIVE` አሁን ግንባታ ወደ Linux ፕላትፎርም እንደሆነ ያሳያል።

### ሁሉም-ሰው ሶክትፕ እና ቋሚ የፋይል ገበገባ

`net` ክፍል መክፈት ያስፈልጋል።

- `UnboundSock` ወደ ቋሚ `io_uring` ሉጅ ገና ያልተያያዘ መሠረታዊ ሶክትፕ መግለጫ ያጠራብቃል (`AsRawFd` እና `AsFd` ማረጋገጫ፣ `domain` / `sock_type` የፕሮቶኮል ቤተ-ሰብና ዓይነት ይመለከታል)፣ በ`sock_adopt` ወደ ግብይት ኮር ሊሸጋገር ይችላል።
- `LinuxSock` አማራጭ ቋሚ የፋይል ክፍል ኢንዴክስ ባላት መጋባት አላቸው (`fixed_idx`፣ `raw_fd`፣ `detach_fd`፣ `domain`፣ `sock_type`)፣ በባህሪ ውግዛት ገና ክፍሉን ይመዘግባል እና መግለጫውን ይዝጋል።
- `LinuxBufPool` እና `LinuxManagedBuf` በፌ-ጀ ገበገባ የተካፈለ የመቀበያ ማከማቻ ይሰጣሉ፤ የከርኔል የማከማቻ ሉጅ መገልገል ይችላሉ (`pbuf_active`፣ `enobuf_cnt`፣ `alloc`፣ `live_buf_cnt`፣ `live_arena_cnt`፣ `mapped_byte_cnt`፣ `buf_cap`፣ `buf_len`)።
- `LinuxDriver` `NetDriver` ይሥራል (`sock_open`、`sock_adopt`、`sock_from_std_tcp`、`sock_from_std_udp`、`buf_pool_new`、`sock_close`、የቅድመ `sock_drop`)፣ እና የቋሚ ፋይል መገልገያ ክፍት ፍተሻ እና ማጭማጭ መረጃ (`fixed_fd_cap`、`fixed_fd_live_cnt`、`fixed_fd_active`、`submit_poll_sock`) ይሰጣል።

### TCP ግብነትና የከርኔል ማጥበብ

- `tcp` ክፍል ሲከፈት፣ `LinuxDriver` `TcpDriver` ያረጋግጣል፣ `tcp_bind`፣ `tcp_listen`፣ `tcp_local_addr`፣ `tcp_peer_addr`፣ `tcp_set_nodelay`፣ `tcp_accept_unbound`፣ `tcp_connect`፣ `tcp_connect_with` (TFO ግንኝት ይደግፋል)፣ `tcp_recv`፣ `tcp_recv_managed`፣ `tcp_recv_vec`፣ `tcp_send`፣ `tcp_send_zc`፣ `tcp_send_vec` እና `tcp_shutdown` ያካትታል።
- `tcp` እና `ktls` በአንድ ጊዜ ሲከፈቱ፣ `install_ktls_key`፣ `SOL_TLS`፣ `TCP_ULP`፣ `TLS_TX`/`TLS_RX`፣ `TLS_1_2_VERSION`/`TLS_1_3_VERSION`፣ `TLS_CIPHER_*` ቋሚዎች እና `TlsCryptoInfo` ቅብል-ጥቅሎች ይረጋላሉ፣ `LinuxSock` ተገቢ `AsKtlsFd` ባህሪ በከርኔል ውስጥ የላክ-መቀበያ ኪ ቁልፎች ማስገባት ያብራራል።

### UDP ጥቅልት ክፍፍልና ክፍፍል ማጥላት

`udp` ክፍል መክፈት ያስፈልጋል።

- `LinuxDriver` `UdpDriver` ያረጋግጣል፣ የሲንክሮኒስ ማስተኛ (`udp_bind`፣ `udp_connect`፣ `udp_local_addr`፣ `set_gro`፣ `gso_max_seg`፣ `set_tos_ecn`)፣ አሲንክሮነስ ራራ-ጠባብና ጥቅልት ክፍፍል (`udp_recv_from`፣ `udp_send_to`፣ `udp_recv_batch`፣ `udp_send_batch`፣ `udp_send_gso`) እና የልተጠበቀ ፈጣር መንገድ (`try_recv_from`፣ `try_send_to`፣ `try_recv_batch`፣ `try_send_batch`፣ `try_send_gso`) ያካትታል።
- ጥቅልት ግደ-ገዢ 64 ድገፎች ናቸው፣ GSO ራራ-ጠባብ ይግዜ-ገዢ በፕሮቶኮል ቤተ-ሰብ ተከፍፍሎ IPv4 65507 ባይት / አፈፃ፝-IPv6 65487 ባይት ይሆናል (`gso_max_seg` ፍለጋ ሲያፋል ወይም ሲወላ ግድፍ 1 ይመልሳል)፤ ከርኔል `UDP_SEGMENT` ሲያገዛ ወይም ግደ-ገዢ ግጭት ሲፈጠር በቀስታቀስ ማካፈል ወይም `sendmmsg` መንገድ ወደ ቀሪ ማስገባት ይቆጥራል።

### Unix ጋብታ ሶክትፕ

`uds` ክፍል መክፈት ያስፈልጋል።

- `LinuxDriver` `UdsDriver` ያረጋግጣል፣ `uds_bind`፣ `uds_listen`፣ `uds_accept_unbound`፣ `uds_connect`፣ `uds_recv`፣ `uds_send` እና `uds_shutdown` ይሰጣል፣ የመንገድና አብስትራክት ንጥረ-ግዕዝ ሶክትፕ ይደግፋል።

### የፋይል ግብርና ዜሮ-ኮፒ ማስገባት

- `fs` ተግባር ሲከፈት `LinuxFile` (`raw_fd` እና `AsRawFd`) ይወጣል፣ `LinuxDriver` `FsDriver` ይሥራል፣ `direct_supported` ፍለጋ፣ `file_open`፣ `file_read_at`፣ `file_write_at`፣ `file_sync` (`SyncMode::Data` እና `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` ይጠቀማሉ)፣ `file_set_len`፣ `file_alloc`፣ `file_advise`፣ `file_stat`፣ `file_close`፣ የቅድመ `file_drop`፣ እንዲሁም `fs_stat`፣ `fs_mkdir`፣ `fs_mkdir_all`፣ `fs_unlink`፣ `fs_rmdir`፣ `fs_rename`፣ `fs_sync_dir`፣ `fs_read_dir` ይሰጣል።
- `fs` እና `tcp` በአንድ ጊዜ ሲከፈቱ፣ `LinuxDriver` `SendFileDriver::send_file_raw` ያረጋግጣል፣ ኮር-ውስጥ በጥቅልት የተፈጠሩ ፒፕ-ጋሪዎችን በመጠቀም በ`splice` የፋይል ክፍልን ወደ ፍሰት-ሶክትፕ ዜሮ-ኮፒ ሽግግር ያከናወናል።

### ከ-Linux ውጭ ቀል-ግኒት ግንባታ

ከ-Linux ውጪ ግብይቶች ጌጋ፣ ማርከትና የፋይል ቅጥፎች አይረጉም፣ `LinuxError` እና `From<LinuxError> for io::Error` ብቻ ይቀራሉ፣ ላይ-ክፍል ሥራ-ግዙፍ macOS፣ Windows ወዘተ አካባቢዎች ላይ ቀል-ፕላትፎርም ኮምፒልና ማረጋገጫ እንዲሰከት ያረጋግጣል።
