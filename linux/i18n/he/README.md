[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

החיתוף Linux של hio, מבוסס ישירות על ממשק ה内核 המקורי של `io_uring`, המספק לลูป הרצה בגרעין tunggal התותבות טופולוגיה, האזעקה היברידית, שולחות קבצים קבועים, TCP, TLS ב内核, פִּשְׁרָה בבתים وجملة לשינום ומִפְרָשׂ קטעי UDP, Sockets של domain Unix וּפדֶיוּאָר קבצים לא רציפים.

בקשות 内核 להשלמה מחזיקות בכל זמן ההחזרה בּוּפֵרִים וּבְמֶתֶר תיאור, וּמישורִי מִפְעָלִים שָׁוִים לא שייך לְחַיָּה כּלשהי. `hio_linux` מְקַצֵּב את 实例 הַחַיָּה, שׁוּלָחִים מֻחְבָּרִים وجملة ּפוֹאֶל לגרעין עבודה tunggal, ומישות فقط handle הָאַזָּה `LinuxWake` בין 线程; הָאַזָּה מְדַבֶּּרֶת בּתחילה דרך דגל מודעות אֲטוֹמִי שְׁתוּחִי, וגרן עבודה בּجەرות ּפוֹרֶסֶת ישירות סיפורי השלמות דרך ּפוֹאֶל אִזְבּוּאַר.

## מִיּוֹדֵי לֶבָה

- ממשק 内核 ללא חִיּוב: מַנּוּעוֹת submission queue, מַנּוּעוֹת completion queue והראש הַחַיָּה השְׁתּוּחִי מֻיָּהּים חוֹבַר-חֹובַר לפי ABI ה内核, מְסֻכָּנים בעזרת תhpמאות גודל וזְרוּעַ בּעתּ הִקְבָּשָׂה, ללא biblioteka חִיּוב צד שלישי.
- כּלְיוֹן מִיּוֹדֵי הדרגָתִי: אתחול הַחַיָּה ּפַיֵּסַת תֻּנָּה `EINVAL` לפי גִּיל ה内核, מְסָרֵב opcode ותhpמין descriptor הַחַיָּה מְדַחֲלִים לְהַעֲלוֹת ובהִפְסָדַיִת תּוֹדֶרֶת לפֶּרַע אֲזַל.
- הָאַזָּה היברידית בין גרעיני: `LinuxWake` מחזיק בדגל מודעות, `eventfd` ותhpמין descriptor הַחַיָּה הַמְפַנֶּה; כאשר גרעין הַמְפַנֶּה לא ּפאַשׁ אַזָּה אינות spawns calls שִׁרְוָה, בין גרעיני עבודה מְדַחֲלִים לְהַקְדִּיםִית קָטֶה handle של `IORING_OP_MSG_RING`, וּמִישורִי 线程 פִּסְחוֹת ל`eventfd`.
- פִּסְחָה לא רציפה ורישום יַתִּים: `OpFuture` בִּפְעִילַת ִ丢弃 בּמצב מֻחְבָּר פִּסֵחַ ּפְרָטִי של ּפוֹאֶלְקֶטֶר וסימון לּפִסְחָה לא רציפה, ובהַאַחֲרָה return מנוवָּה של ה内核 משחררת ּפוֹאֶלְקֶטֶר, שליחֵי ּפוֹאֶלִירִיָּה borrowed or descriptors מקבילָה מְקֻבֶּלֶתחֲדָשָׁה.
- המתנה להגשה יחידה: אימות הערור והגשה הזמנית נכנסים לגרעין באמצעות אותו `submit_and_wait(1, ...)`, וסבב ההמתנה אינו נטען עוד בהזמנת מערכת נוספת עבור ההגשה.
- מחזור מזוגיות חסונית: פתיחת מסלול קצר ופיזור־אגירה קטנים חולקים את אותו `ScratchPool` בדרייבר, מזוגיות המסלול וטבלאות ה־`iovec` מחזוריות בין סבבים, ונאספות בקצב מוגבל לפי גבול הרב־קוימות בעת המנוחה.
- חיפוש חניה יחיד: אירועי השלמה משתמשים בהזמנת `get_checked_mut` אחת לבדיקת הדור ולשליפת החניה בו־זמנית, השלמות ששוחררו או שתפוגו נזרקות ישר, ללא חיפוש חוזר בטבלה.
- הרסית סנכרונית: `LinuxFile` ו־`LinuxSock` שותפים ל־`Rc<OwnedFd>` בעקרון יחיד, פעולות במסלול מחזיקות כל אחת סככה; `Drop` דרך `file_drop` / `sock_drop` המוגדרים משחרר את המשאב בצורה בטוחה גם בעת ביטול, בבית־ההזמנה, ללא צפיחת משימות.
- איסוף המנוחה המותנה: `has_dirty_reclaim` נגדר כ־true רק כאשר מופיעות דפים ניתנים לאיסוף ב־slab, נרשם צמד איסוף, או שמזוגיות הזמנית חרגה מגבול הרב־קוימות, ולכן סבב המנוחה יכול לחסום ללא הגבלה ללא סיבובים חסרי תועלת.
- חִתּוּב תכונות אוֹרְתוֹגּנִי: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` كلָּם יִתְחַבְּרוּ בפְּלִגִּין תּוֹדֶרֶת ִ独; מְפַנָּה لّا Linux ְּיִתְחַבֵּר כְּבָרִית, הַמּוֹצִיאַיִתເحָּאַת `LinuxError`.

## תּוֹדֶרֶת ְּכַלְיָה

| שם תּוֹדֶרֶת        | הַרְבָּשָׂה ְּמקִוּנָה       | כּוּחָה חֲדָשָׁה                                                                                                                           |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| תּוֹדֶרֶת רֵיקה默认 | אֵין                         | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                       |
| `net`               | אֵין                         | תַּאְרֶה שליחֵי קבצים קבועים מְפֻזֶּרֶת, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                     |
| `tcp`               | `net`                        | ּפְעִילוּת `TcpDriver`, שליחֵי packets מאּוּשָׂרִים عبر ּפוֹאֶל (כוּלא `ENOBUFS` הָקָּשָׂה מְחָדָה) וּפִסְחָה פְּרֻיָה אַזְכּוּר `SEND_ZC` |
| `ktls`              | אֵין (צָרִיךְ согреть `tcp`) | הִתקְנַן key `SOL_TLS` / `TCP_ULP` ו`AsKtlsFd`                                                                                             |
| `udp`               | `net`                        | ּפְעִילוּת `UdpDriver`, פִּשְׁרָה בתים וּקבּלָה 64 packets, יתְּמָה קטעים GSO/GRO וגרןㄏސְקאָṭ سريع בלתי מונע                              |
| `uds`               | `net`                        | ּפְעִילוּת `UdsDriver`, ּפַנִּי `AF_UNIX` وجملة Sockets אֲבַסְטרַכְטִי קשר והקמה לא רציפה                                                  |
| `fs`                | אֵין                         | `LinuxFile`, וּ/מַעֲרָךְ `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, הִקְדָּשָׂה מּוֹקֶדֶת управлѣние ּפַנִּיָּה                          |

בִּפְעִילַת כּלּוּי `fs` ו`tcp`, `LinuxDriver` מְשַׁלֵּם `SendFileDriver`, أوفֶאַר ּפוֹאֶלְקֶטֶר عبر `splice` לְהַצִּיעַשלח ملف לsocket ללא נִצָּח.

## ּפַנִּיָּה

- `src/lib.rs`: הִתְקָּבְלֵי מְפַנִּיָּה, עַלְיֵי تּוֹדֶרֶת וּפֵעוּלִי צָרִיךְ crate root.
- `src/error.rs`: `LinuxError` וּפְּרֻיָה אַזְכּוּר ל`io::Error`.
- `src/topo.rs`: `LinuxTopo` ּפָּשָׂה טוֹפּוֹלֿוֹגִיָּה (עַל בִּסּוּר יַתֵּי cgroup/cpuset) ו`LinuxClock`.
- `src/uring/abi.rs`: סטְּרַכּוּת 内核 `io_uring`, כּנּוּת, `op_code` וּפּוֹאֶלְנָה של calls שִׁרְוָה.
- `src/uring/ring.rs`: ּפִיּוּל ּמוֹתָהָה của הַחַיָּה, advancement 커서ของ submission וcompletion.
- `src/uring/mod.rs`: ּפְעִילוּת לוּפָה Sự kiện של `LinuxPlatform` ו`LinuxDriver`.
- `src/wake.rs`: דגל מודעות אֲטוֹמִי, `eventfd` וּפְעִילוּת מודעות عبر ּפוֹאֶל אִזְבּוּאַר `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture`מְחַבֵּל ורישוםស្ថានភាព псоп иּרֶה אורך וּפדֶיוּאָר 수가时限.
- `src/net.rs`: שליחֵי קבצים קבועים מְפֻזֶּרֶת, `LinuxSock`, `UnboundSock`, `LinuxBufPool` ו`NetDriver`.
- `src/bufring.rs`: שליחֵי ּפוֹאֶל מְסֻכָּנים 内核 `PbufRing` ורישום שליחֵי.
- `src/tcp.rs`: `TcpDriver`, קבּלָה וּפִשְׁרָה vektorית וטָּבוּעַ קשר `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: קבּלָה packets מאּוּשָׂרִים, گְרָםִי self-healing `ENOBUFS` של ּפוֹאֶל וּפִשְׁרָה פְּרֻיָה אַזְכּוּר `SEND_ZC`.
- `src/ktls.rs`: סטְּרַכּוּת key `SOL_TLS` ו`install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, encodimg/decoding ְּMessages אוֹצְרָה GSO/GRO וּפִסְחָה אוטומטית عند 内核 unavailable.
- `src/uds.rs`: `UdsDriver` ורישום descriptors מקבילָה של קשר יַתִּים.
- `src/fs.rs`: `LinuxFile` و`FsDriver` ּפדֶיוּאָר לא רציפים של קבצים, ּפַנִּיָּה וּסְמִיכָה כּלשהי.
- `src/splice.rs`: ּפוֹאֶלְקֶטֶר מְנַהֵג ו`SendFileDriver`.
- `examples/wake_cancel.rs`: ּפֶּהְרָאָה של מודעות عبر 线程, noops לא רציפים וּpfְרָט ּפוֹאֶלְקֶטֶר של时限.

## ּפֵעוּל ותfpمּשׂ

ּפֶּהְרָאָה שלמלאה הרצה מַלּוּאַת ל نەگىزدىك `examples/wake_cancel.rs`:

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

### ּפַעֲלֵי הַנּוֹהִים الجذر ודהצהציה عبر גרעיני

- `LinuxPlatform` ּפְעִילוּת `Platform`, crét הַמְיָּרֵר `new_driver` `Rc<LinuxDriver>`مەكتەبط ל线程 הַפּוֹעֵל ו`LinuxWake` ที่ può לעבור عبر 线程.
- `LinuxDriver` מממש את `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), ומספק `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` וכן שיטות ניטור מצב (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` ּפְעִיلوּת `RemoteWake`, `wake` לְמִיشورִי 线程, `wake_from_core` מְדַחֲלִים לְקָטֶה משלוח عبر ּפוֹאֶל אִזְבּוּאַר בְּאַחֲרֵי when线程 הקורא مחזֵלמנהל.
- `op_code` פוֹרֵחַ כּנּוּת opcode `io_uring` לְמְסָרֵבים מְלַחְמִיתִים.

### ּפָּשָׂה טוֹפּוֹלֿוֹגִיָּה ווירוּח

- `LinuxTopo` ּפְעִילוּת `Topology`, מקראו CPUs משתzione, אֱגוֹת NUMA, ּפוֹאֶלים hyperthreading וחִיּוּב cpuset/cgroup, מציע יסָר ּפַשִּׂר גרעין.
- `LinuxClock` ּפְעִיلُوت `Clock`, `mono_now_ns` מְשִׁיבְבְּגָּל timestamp מוֹנוֹטוני נּנּוֹ秒.
- `platform::IS_NATIVE` מְסַמֶּה האם פִּרְיָההַקְרָבָה הַקְּרָבָה הַמְפַנְּנֵה Linux.

### Sockets וגרן שליחֵי קבצים קבועים pad

חִיבוב ַע לְהַעֲלוֹת תכונות `net`.

- `UnboundSock` จะִפּוֹרֶת descriptor socket底层של unchangedDomக்கு not bound io_uring pad (ּפְעִיلُوت `AsRawFd` ו`AsFd`, `domain` / `sock_type` לצפייה בַּגרָהโปรトкол ווירוּח),可通过 `sock_adopt`鍥移至 גרעין نىسانا.
- `LinuxSock` עמּוּחַ גִּיָּה optionalཆ་ཚང་ של 䛡ח קבצים קבועים (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), א餟رال มְחִירָה ذٰآتֵי ּ푸רטָה וּסְגִימַת descriptor.
- `LinuxBufPool` ו`LinuxManagedBuf` מציע קּבָּלָה קבלָה מְנַהֶגֶת عبر arena ּפָּגִים; משלים registration of ּפוֹאֶל 内核 بوس (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` מממש את `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` ברירת המחדל), ומספק מנעד ניטור טבלת קבצים קבועה וינטרפייסים לאימות (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### פִּשְׁרָה TCP וּצִפּוּף 内核

- بشكلעהលো תכונות `tcp`, `LinuxDriver` ּפְעִיلُوت `TcpDriver`, מᠮᠦطָה `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (протаובי טָבוּעַ קשר TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ו`tcp_shutdown`.
- בִּפְעִيلַת כּלּוּי `tcp` ו`ktls`, oshirilishi `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` undinar và גרסאות Struk `TlsCryptoInfo`, `LinuxSock` מציע `AsKtlsFd` ngugemתהילְפַיִת 鰒癸 内核 key.

### פִּשְׁרָה בתים יתְּמָה קטעים UDP

חִיבוב ַע לְהַעֲלוֹת תכונות `udp`.

- `LinuxDriver` ּפְעִיلُوت `UdpDriver`, מחsavים הַנְּבִיִית (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), קבּלָה וּפִשְׁרָה בּdá and وجملة (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) וּgranة سريع בלתי מונע (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- מַגְבִּיהַת בַּת של 64 datagrams, מַגְבִּיהַת בעלויות packets של GSO מְקַצֵּב לפי ּפוֹרָटкол ל‑ 65507 bytes IPv4 / 65487 bytes נטִי IPv6 ($`gso_max_seg$` probe בּוף אוֹ degrades לсегкод 1); במקרה 内核 tidak משלים `UDP_SEGMENT` אוֹ פוֹצֵר Errors ologiquement, cuts כהַצִּיעַשלא auto-splits hoặc crosses path pundiׁית `sendmmsg`.

### Sockets של domain Unix

חִיבוב ַע לְהַעֲלוֹת תכונות `uds`.

- `LinuxDriver` ּפְעִיلُوت `UdsDriver`, מציע `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ו`uds_shutdown`, משלים path웍域 sockets аបstrack namespace.

### פְּעוּלוֹת קבצים וּפִשְׁרָה פְּרֻיָה אַזְכּוּר

- לאחר הפעלת מרשם `fs`, מתווסף `LinuxFile` (`raw_fd` ו־`AsRawFd`), `LinuxDriver` מממש את `FsDriver`, מספק בדיקת `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` ו־`SyncMode::Barrier` עוברים דרך `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` ברירת המחדל, וכן `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- بشكلעהל ותड़in `fs` ו`tcp`, `LinuxDriver` ּפְעִיلُوت `SendFileDriver::send_file_raw`, ּפוֹאֶלְקֶטֶר opposite pracतिय גרעין 备办ان عبر `splice` ּפדֶיוּאָר لا רציפים ים maskingtְּי קבּלָה of קבצים של stream socket.

### בְּנִיָּה עֵצָה لّا Linux

תחת targets لّا Linux, 운전י וּتۈر רשת ותfpم קבצים הқұי המיצאים, ּפְרִיָה حָفَظ`LinuxError` ו`From<LinuxError> for io::Error`,伋וףرفاعֶה upper workspace could to formulate עֲלֵי platforms מכּוֹס macOS, Windows.
