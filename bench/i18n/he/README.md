# hio_bench

סט בנצ'מרק רב־ראנטטיים לרכיבי hio. ארבע־עשרה קבוצות בנצ'מרק — `buf`, `slab`, `queue`, `spawn` (כולל מעוררות mesh בין־ליבות ושחרור חסימה), `timer`, `sync`, `signal`, `chan`, `net`, `fs`, `req`, `tls`, `dns`, `mock` — כולן מחוברות ליישום hio, עם השוואה למתחרים באותה מכונה.

כל host יעד מריץ את הבדיקות בצורה ילידית על חומרה אמיתי, ללא שימוש בסימולטור היטרוגני: host בעל יכולת קומפילציה מקומית מקומפל ומריץ על־ידי עצמו; מכשירי ריצוי בלבד עם `build: false` (כגון `6t`) נבנים באופן cross־compile על ידי host הקומפילציה המצוין ב־`build.js`, והפלט מפוזר לhost האמיתי ומורץ שם בצורה ילידית. התוצאות נאספות per host כ־JSON, בעת שילוב נבדקת טביעת האצבע הדטרמיניסטית, ולבסוף מוצגות כקטע הביצועים בתיעוד.

במכונות Linux שבהן ההרץ אינו תומך ב־`io_uring` (כגון `6t` עם Linux 4.9), כל תרחיסי `hio` נבצ'מרים דרך `epoll` חלופי אוטומטי; `compio` ו־`monoio` מדולגים על המכונה, ללא השפעה על `parity` של Linux. שורות מדולגות אינן מוצגות כ־0 — הן נושאות `meta.skip_reason` בתוצאות, ומפורט הדוקומנטיה מציג "לא מיושם" עם ציון הסיבה. תקלות החושפות רק בריצה אף הן פוגעות בשורה בודדת: כאשר מקרה בדיקה זורק שגיאה בסליל המדידה (למשל, ההרץ דוחה סוכט), מרחב הבנצ'מרק תופס את ה־panic הזה, מסמן את השורה כולה כמדולגת עם ציון הסיבה, ושאר השורות ממשיכות כשורה. איסוף רב־מכונות לא יבוטל בגלל תקלה סביבתית בודדת. שורות Direct I/O נמדדות בפועל בשלב ההרשמה: ה־directory המצוין ב־`HIO_BENCH_DIRECT_DIR` קודם ובלעדי; בהעדר הגדרה, נבדקים בוד סדרת ה־temp של המערכת, `/var/tmp` וה־directory הנוכחי; כישלון בכל אחד מ־`O_DIRECT` (Linux) / `F_NOCACHE` (macOS) / `FILE_FLAG_NO_BUFFERING` (Windows) גורם ל־`reg.skip` — מעולם לא חזרה שקטה למטמון העמודות תוך סימון `direct = true`. meta של `compio` עבור Linux נרשם כ־`io_uring`, ולא עוד כ־`epoll`.

## הגינות ומטא־דאטה

לכל שורת תוצאה מצורף `meta`: גרסת ספריית הביצועים, תכונות קומפילציה, מספר סלילים בריצה, ה־reactor התחתוני (`io_uring` / `epoll` / `kqueue` / `iocp` / `hio_exec` / `none`), האם Direct I/O, האם SIMD, סיבת הדילוג, וכן סיכום רמת החומרה האפקטיבית של `hio` — `meta.profile`.

`meta.profile` מקליט את הערכים האפקטיביים המדווחים על־ידי `Runtime::profile()` ו־`Runtime::cap()`; `preset` מקליט בנפרד את הרמה שנבקשה. השדות כוללים: `preset` (`balanced` / `latency` / `throughput` / `low_memory`), `page_byte` ו־`io_align`, `perf_cpu_cnt` / `eff_cpu_cnt`, `max_blocking`, `sq_cap`, `poll_mode` ו־`poll_us`, `net_busy_poll_us`, `napi`, וביתי יכולת `cap_sqpoll` / `cap_iopoll` / `cap_napi`. `SqPoll` / `IoPoll` / NAPI שדווחו או שהורדו על־ידי הגרעין מופיעים כ־`interrupt` במצב הנסיגה עם `napi = false` — הערך שנבקר לא נרשם כעובדה.

במכונה בודדת, יחס האצה מחושב תחילה בתוך קבוצות שבהן `direct`, מספר סלילים, `preset`, `page_byte`, `poll_mode` / `poll_us`, `net_busy_poll_us`, `napi`, סימני יכולות, `sq_cap` ו־`max_blocking` זהים לחלוטין. איסור מוחלט על הכללה בממוצע אחד של שורות Direct I/O מול page cache, סליל בודד מול רב־סלילים, או רמות חומרה שונות. סיכום בין־מכונות מצטרף לפי מפתח כוונה בלתי־תלוי במכונה (תרחיש, direct, מספר סלילים, preset, אסטרטגיית גלילה, NAPI וסימני יכולות); `page_byte`, `sq_cap` ו־`max_blocking` פועלים רק במפתח ההגינות המקומי; לכן גם אם גודל עמודה או עומק טבעת שונים בין מכונות, התוצאות מצטרפות לממוצע גאומטרי בודד ולא נפרדות לקבוצות שאינן נצברות. שורות מתחרה ללא `profile` ממשיכות את קבוצת שורת `hio` ברירת־המחדל באותו תרחיש, כדי שהקבוצה השוואתית נשמרת; מטמון היסטורי ללא `meta` במלואו מוצמד לקבוצת נתונים ישנים בלבד, ולא מתערבב עם שום מידה בפועל. `reqwest` ו־`hyper` כל אחד בשורה נפרדת, ללא מיזוג ללקוח עליון/תחתון אחד. מפורט הדוקומנטיה המלא שומר את כל השורות ואת ה־meta, לאימות לפי תנאים.

### פרופילי חומרה והקבלה ל־NAPI

ל־`net/tcp_echo_64b` מלבד שורת `hio` ברירת־המחדל, נרשמות גם שלוש רמות השוואה מפורשות ושורת NAPI בודדת, כולן עם ספיפי יישום בלתי־תלויים — כך ש־ID וסמנטיקה של שורת ברירת־המחדל נשמרים כישנם ואינם נכללים בממוצע ברירת־המחדל:

- `hio-latency`：`.preset(ProfilePreset::Latency)` – מקצר את פס גלגל הזמן ומחמיר את התקציב לפעולות בפיזור; הפרזנט אינו מעלה מצב סקירה.
- `hio-throughput`: `.preset(ProfilePreset::Throughput)` — מעמיק עומק טבעת ומגדיל תקציב מעבר.
- `hio-lowmem`: `.preset(ProfilePreset::LowMemory)` — מצמצם עומק טבעת וגבול בריכת חסימה.
- `hio-napi`: קורא את רמת הראנטטיים במעבד, מגדיר `napi = true` ומעניק תקציב socket busy-poll; ה־driver מרשם NAPI בשלבי בנייה בפועל. מדידה רק ב־Linux שבה ההרץ מקבל הרשמה (`Runtime::profile().napi` הוא אמת); אחרת השורה מסומנת עם `meta.skip_reason` עם ציון הסיבה ומוצגת "לא מיושם" במפורט, ולא מפילה את כל הבנצ'מרק.

שורות ההשוואה הנ"ל מוצגות לצד שורת `hio` ברירת־המחדל במפורט הדוקומנטיה; ממוצע גאומטרי בעמודת התצוגה סופרת רק שורות ברירת־המחדל באותה קבוצה עם המתחרים; שורות רמות ו־NAPI אינן מתערבבות בממוצע ברירת־המחדל.

העמודה הסופית מציגה תחילה את הממוצע הגאומטרי של יחס האצה לכל התרחישים והקטגוריות המשווים, ואז לכל תרחיש: יישום hio המהיר ביותר, המתחרה הטוב ביותר, ו־median lat של שני הצדדים. תוצאה ממכונה בודדת מסומנת במפורש עם המכונה שנבדקה, ולא מוצגת כסיכום רב־מכונות.

NAPI כבוי ברירת מחדל, ופרופיל מפורש פועל רק על שורות ההקבלה; ברירת המחדל `RuntimeBuilder::new()` עדיין עוברת דרך פרופיל `Balanced`, ומזהה וסמנטיקת שורת ברירת המחדל אינם משתנים. שורות הקבלה חדשות משנות את טביעת האצבע של ה־registry; בעת שילוב תוצאות יש לבצע ריצוי מלא מחדש בכל ה־hosts תחת אותו בנייה.

${ ./bench/overview.md }

## תרחישים

- `buf`: יצירה ושחרור (ארבע רמות 64B–1MB), שכפול מטען, צפיין טווח, כתיבת מילוי. `hio_buf` בהשוואה ל־`Vec` ול־`bytes`. יצירה, לקיחה מבריכה, צפיין טווח ושכפול מטען של `bytes`/`hio_buf` אינם מעבירים בתים — מדווחים בלבד מספר פעולות לשנייה; רק העתקה כוללת של `Vec` וכתיבת מילוי מדווחים קצב בתים.
- `slab`: הרשמה וביטול של סלים וחיפוש מפתח חם. `Slab` צפוף של `hio_slab` בהשוואה ל־`slab` ללא בדיקת דור; `GenSlab` עם דורות ו־`PagedSlab` דף־בסיס בהשוואה ל־`slotmap` גם כן עם בדיקת דורות — עלויות שכבת הגנה עצמית ועלויות שמתחרים משלמים לבטיחות דורות מופיעות בנפרד.
- `queue`: הלוך ושוב ברדפה יחידה, יחיד־מייצר־יחיד־צרכן בין־ליבות ופיזור 4 מייצרים / 4 צרכנים. `SpscRing`, `MpmcRing`, `OneSpsc` (קיבול 1024) בהשוואה ל־`ArrayQueue` של `crossbeam-queue`; טבעת SPSC נוספת בהשוואה ל־`rtrb`; `SpscSeg` ו־`MpmcSeg` בלתי־מוגבלים ומסולסלים בהשוואה ל־`SegQueue`; תרחישים בין־ליבות עם 65536 הודעות לסדרה, נמדדים בסדרה קבועה — השתהיה־מבצע וזנב בטבלה הם של הסדרה, והדריכה מומרה להודעות לשנייה. סדרות בין־ליבות שולחות משימות לבריכת עבודה מתמדת בלבד, לא בונות רדפות מחדש.
- `spawn`: יצירה והצתקה של משימה ריקה, round-trip של התוויית, יצירה של 64 משימות במספרה, מעוררת mesh מרחוק בין־ליבות, ושחרור חסימה בודד ו־64 משימות חסומות במקביל. `hio_exec` בהשוואה ל־`tokio` (סליל בודד ורב־סלילים), `smol`, `compio`; ב־Linux גם `monoio`; `spawn/remote_wake` מגובה על ידי `hio_mesh::Sharded` במעביר 4 shards קבועים; `spawn/blocking_round` ו־`spawn/blocking_batch64` משוויקים `hio_exec::spawn_blocking` מול `tokio::task::spawn_blocking` — שני הצדדים שומרים על רוחב בריכת החסימה ברירת־המחדל של הראנטטיים (hio גבול ברירת־המחדל 16, tokio ברירת־המחדל 512). שורת `tokio` רב־סלילים משלחת משימות במספרה באמת ל־work-stealing worker threads דרך `tokio::spawn`, ולא מסתובבת ריקה ב־`LocalSet`.
- `timer`: ביטול טימת after אסיור, batch של אלפי טימות במקביל, fast path של timeout לבקשות מוכנות. תרחיש שעון וירטואלי (`timer/fire_batch_virtual`, hio ו־tokio מוקפא) ותרחיש שעון אמיתי (`timer/fire_batch`, שאר הראנטטיים) נעשים עם ID תרחיש שונה; הדוח לא מערב שני שעונים בהשוואה אחת; ספירת `Work::Op` batch (batch × מספר מקבילים) זהה בכל הראנטטיים.
- `sync`: נעל ללא ריבוי, קריאה משותפת וכתיבה בלעדית של read-write lock, סמפור, oneshot, mpsc מוגבל, ping-pong של התראה. `hio_sync` מול `tokio::sync` — סטאק שונה לכל ראנטטיים.
- `signal`: בכל סיבוב נשלח אות אחד לעצמנו וממתין למסירה, מודד מסירה מהרץ ונתיב מעוררות הראנטטיים. `hio_signal` משתמש ב־`SIGUSR1`, `tokio::signal` משתמש ב־`SIGUSR2`; שתי פונקציות מתוך רצה יכולות לרוץ בתהליך אחד. התרחיש מרשם רק ב־Unix.
- `chan`: מטריצת חסימה מלאה — קיבולת 1 (spsc) וגבול 100, ללא גבול × `spsc`, `mpsc` (1/2/4/8/16 מיוצרים), `mpmc` (2/4/8/16 סנאן סימטרי), עם `select` (שלוש אסטרטגיות: גלילה/אקראי/הטיה), `multiplex` משוקלל, קבוצת המתנה של עשרת אלפים שומר, oneshot אסינכרוני; השוואה אסינכרונית עם סטאק זהה מרוצה בסליל הנוכחי של tokio. מתחרים: `std`, `crossbeam-channel`, `flume`, `crossfire`, `kanal`, `async-channel`; `hio_chan` מחובר. יצרנים/צרכנים של batch חסום רצים בבריכת סלילים תהליךית קבועה; בתוך batch רק מועברים משימות, לא נוצר `pthread_create` לכל סיבוב. ל־`chan/rt_*` יש גם מטריצה אסינכרונית עם סטאק זהה: `rt_spsc_b100`, `rt_mpsc4_b100`, `rt_mpmc4_b100`, `rt_select4_rr`, `rt_select4_typed_rr`, `rt_multiplex4`, `rt_oneshot`, `rt_spsc_local_b100`, `rt_mpsc4_local_b100`, park כבד `rt_spsc_park`, `rt_mpsc4_park` (קיבולת 1, כל מסה חייב park) ו־asymmetry protocol השוואתי `rt_spsc_park_asym`, `rt_mpsc4_park_asym` (שם יישום `hio-chan-asym`; בקיבולת 1 `ASYNC_SC_MAX_BOUND` כבר בוחר SC סימטרי — שורת ההשוואה חייבת לאכוף את הצד השני כדי לחסר); ושורת throughput SC חזקה `rt_spsc_b100_sc`, `rt_mpsc4_b100_sc` (שם יישום `hio-chan-sc`); מספר מסות, קיבולת וטופולוגיית יצרן/צרכן תואמים למטריצת החסימה, ושורת החסימה הקיימת אינה משתנה. `rt_select4_typed_rr` ו־`rt_select4_rr` אותו פרוטוקול ואותם פרמטרים, רק ה־selector מתחלף ל־`TypedSelect` mono; `rt_*_local_b100` משתמשים בקצוות מקומיים `!Send`, מרשמים רק ב־`HioCore` סליל־בודד; שורות park ושורות throughput `_sc` שומרים יחד על הכלל "קיבולת קטנה → SC סימטרי, קיבולת גדולה וללא גבול → אסימטרי"; `./tool/benchGuard.js` נותן סף רגרסיה נבדק לפי יחס ה־median של שניהם. מתודולוגיה המתחרים: async endpoints של `hio_chan` פועלים על `hio_exec`, `select` עם `SelectMode::Rr`, `multiplex` עם ארבעה ring בלתי־תלויים, `oneshot` נטבעי; `tokio` spsc/mpsc עם `tokio::sync::mpsc`, `rt_select4_rr` ו־`rt_multiplex4` שניהם `tokio::select!` על ארבעה channel בלתי־תלויים עם סיבוב קצוות (ביטול־בטוח, לא מאבד מסות), `rt_oneshot` עם `tokio::sync::oneshot`, `rt_mpmc4_b100` מדלג עם `skip_reason` כי receptor של mpsc אינו clonable; `async-channel`, `kanal` ו־`crossfire` ללא select/multiplex אסינכרוני טבעי של ארבעה, לכן `rt_select4_rr`/`rt_multiplex4` שלהם משתמשים בארבעה channel מוגבלים בלתי־תלויים עם `select` הוגן מותקן באמת (סיבוב קצוות דרך ארבעה `recv` future, כשאף אחד לא מוכן — מרשמים את כל ה־wakers ומחזירים `Pending`, לא `try_recv` + `yield` שמסתתר כחסימה); `rt_oneshot` מונע על ידי משימת שליחה נפרדת עם receptor מותקן באמת; oneshot של `async-channel`/`kanal` מדמה `bounded(1)` להעברה חד־פעמית.
- `net`：הד 64B, הד מקביל של 64 חיבורים, פרוקסי שכבה 4 בגודל 4KiB, זרמי צנרת 64KiB, קצב הקמת חיבורים, פונג-פינג UDP, מצבור של 64 חבילות UDP, `net/udp_managed_64` (השוואה בין קבלת חבילות מנוהלת ממאגר מול קבלה בזיכרון הקורא הקלאסי – שני הצדדים על אותו שרת לופבק), הד תחום Unix ו-mesh הד של ארבע ליבות. השוואה באותה תרחיש בין `std::net`, `tokio`, `smol`, `compio` (ב-Linux גם `monoio`) לבין `hio_tcp`/`hio_udp`/`hio_uds`; חיבורי `hio` נמצלים שוב בין צבורים, על כל הסוקטים TCP מופעל `TCP_NODELAY`, `write_all` מלא, בדיקת `got == 0` ב-EOF וניקוי סגירה. תרחישים שבהם כל פונג-פינג או כל הפגה של זיכרון הסוקט דורשים העשרה של הצד השני (הד חיבור יחיד, פרוקסי שכבה 4 בגודל 4KiB, פונג-פינג UDP, מצבור של 64 חבילות UDP וקצב הקמת חיבורים, כלומר `net/tcp_echo_64b`, `net/tcp_proxy_4k`, `net/udp_pingpong`, `net/udp_batch_64`, `net/tcp_conn_rate`) וכן שני תרחישי צנרת (`net/tcp_pipe_64k`, `net/uds_echo_64k`) – משימות הלקוח והשרת משותפות באותו חוט ראנטיים, תואם למודל הצד השני של `tokio`/`smol`/`compio`, על מנת להימנע משילוב עיכוב תזמון בין-חוטים בעלות העברה. הד 64 חיבורים (`net/tcp_echo_multi_64`) ושתי שורות מנוהל/קלאסי ב-`net/udp_managed_64` עדיין משאירים את השרת בחוט ראנטיים נפרד: כל העשרה של הלקוח נושאת עשרות פעולות בפיזור, וההעשרה הבודדת מתפזרת על פני כל הצבור. התנהגות `hio` בשורה `net/tcp_echo_multi_64` משתמשת ב-2 חוטים (לקוח 1 + שרת 1), התנהגות `std` משתמשת בחוט לכל חיבור – סך הכול 64 חוטים, שורה זו מודדת רק את מודל האסינכרוני על ליבה בודדת, ואינה נחשבת במודל בעל מספר ליבות זהה. שורות multi/proxy/udp-batch שלא יושמו ב-`compio`/`monoio` מסומנות כלא-מבוססות באמצעות `skip_reason`.
- `fs`: 64MiB קריאה רצופה (1MiB blocks), 4KiB קריאה אקראית (page cache חם), 64MiB כתיבה רצופה (1MiB blocks), open/close קובץ, 4×4KiB batch vector write, ועבור hio: 4KiB Direct random read, 4KiB Direct random write ו־QD=16 Direct read בעומק queue גבוה. `std::fs`, `tokio::fs`, `smol::fs`, `compio::fs` ו־`hio_fs` מושווים באותה מכונה; buffers מוקצים מחוץ ללולאה ומומצ'ים בין־batch, write יעד עם `truncate` מפורש. קבצים זמניים נמחקים על ידי RAII guard: write יעד נמחק עם release של המקרה; shared data files נמחקים בסוף כל הריצה (כולל panic unwinding). `1m`, `4k` בשם התרחיש = גודל block; קריאה רצופה וכתיבה רצופה מעבירות 64MiB כל אחת.
- `req`: HTTP/1.1 ו־HTTPS עם Keep-Alive connection reuse, 16 בקשות במקביל ו־64KiB response body; server קבוע מחוץ למדידה ו־async `reqwest`/`hyper` clients אינם נופלים ל־blocking API. clients הם `hio::req`, async גבוה `reqwest` (`resp.bytes().await`) ו־`hyper 1.x` בסיס. `hyper` עם שורת tokio current-thread (`hyper-ct`) ושורת 4-worker multi-thread (`hyper-mt`), באותו loopback server, אותו HTTP/1.1 connection reuse, אותו TLS provider (rustls + ring) עם session ticket כבוי; `reqwest` ו־`hyper` מסומנים בנפרד, ללא מיזוג. הדוח מדווח lat שעת־שעון per-request (`ns_med`) ו־req/s; שורות response body גדול מודדות throughput בבתים.
- `tls`: TLS 1.3 handshake מלא (`tls/handshake_full`), session resumption handshake (`tls/handshake_resume`), 4KiB echo, 16MiB one-way stream. `hio_tls` על `hio_tcp` מול `tokio-rustls`; server על סליל ו־ראנטטיים נפרד; handshake מלא עם session ticket כבוי, resumption עם server issuing ticket ו־client reusing אותו session store; echo ו־one-way stream reusing hot connections אחרי batch הראשון — מודד transfer בלבד, לא מערב handshake בכל דגימה. כל sockets עם `TCP_NODELAY`.
- `dns`: static record hit, loopback UDP full-path query, 64 parallel same-name queries, codec encode/decode microbenchmark. `hio_dns` מול `tokio` baseline מינימלי: hit scene עם bare hash table lower bound, query scene ללא cache — מודד רק encode/decode/receive/transfer actual overhead; `dns/singleflight_64` מאמת ש־hio מקבץ 64 waiters ל־in-flight query בודד, בעוד baseline tokio שולח 64 datagrams. `dns/codec_encode_query` ו־`dns/codec_decode_reply_a4` עם אותו שם ואותם ארבע A records; משווה stack encoding/decoding של `hio_dns` מול `hickory-proto` 0.25. `hickory-resolver` מוסיף סט DNS async מלא עם cache/transport/singleflight שונים לחלוטין — אינו מחובר.
- `mock`: `hio_mock` full-path echo regression ו־chaos overhead ratio, ללא מתחרים.

## חיבור בדיקות

trait הוא ממשק החיבור: תרחישים סנכרוניים מיישמים `SyncCase`; תרחישים אסינכרוניים נכתבים פעם אחת על מתאם `Drive` ומיושמים בכל הריינטיימים; ספריות תעלות מיושמות לפי טופולוגיה: `ChanLib` (חוסם), `MpmcLib` (רבים־צרכנים) או `RtLib` משותף (נקודות־קצה אסינכרוניות, מטריצות החסימה ו־`rt` שותפות flavour אחת — לא מקיימים שני עותקים). מתחרים מעוקרים בנפרד לפי תכונת `bench-שם־ספרייה`, תכונת `bench` כוללת הכול; `monoio` נבנית רק תחת תכונת `bench-monoio` ב־Linux, אינה נכנסת לתרשים התלויות של Darwin/Windows.

איטרציה מהירה מקומית:

```sh
cargo run --profile bench -p hio_bench --example bench -- --filter slab
cargo run --profile bench -p hio_bench --example bench -- --filter chan/mpsc8 --imp hio
cargo run --profile bench -p hio_bench --example bench -- --list
```

הבינרי ל־bench נבנה עם פרופיל `bench`: `panic = "unwind"` תואם לספריית הסטנדרט הפר־מאופתת, ואילו `immediate-abort` בפרופיל `release` מחייב בנייה מחודשת של `core`.

`--filter` מסנן לפי שם תרחיש, `--imp` לפי שם ביצוע — סינון חלקי־מחרוג, ניתן לשילוב. ריצוי ביצוע יחיד קל לשילוב עם `sample` ו־`perf` לניקור. `--exact` מחליף את שניהם לשוויון מחרוג מלא: לחלק משמות תרחיש יש שם תרחיש־אחווה שהם קידום־מחרוג שלהם (למשל `chan/rt_spsc_b100` וההקבלה SC הכפויה שלו `chan/rt_spsc_b100_sc`); סינון חלקי־מחרוג תמיד יבחר שתי שורות, ואי־אפשר לפרק ספירה ברמת התהליך לשורה בודדת — רק התאמה מחרוגית מלאה בוחרת שורה יחידה. `--sec` קובע שניות יעד לדגימת מדידה יחידה; מקבל רק ערכים בין 0.001 ל־1, חריגה מיד שגיאה ויציאה — ללא צננה שקטה; אם אחרי הסינון אין מקרי בדיקה ניתנים למדידה — יציאה בקוד לא־אפס, עם הצעה להרחיב את `--filter` ולנסות שוב.

קובע הדוח המוגדר ב־`--out` נכתב מחדש עם כל מקרה שהושלם; כאשר מקרה בודד תקוע, המקרים שהושלמו נשמרים בקובע — ניתן לשלב עם תוצאות ריצוי חוזר לפי קטגוריה. רק יציאה תקינה מסמנת סבב מלא; המאסף עדיין קובע תקפות לפי קוד יציאה וטביעת אצבע ה־registry.

בדיקת ביצועים רב־host על חומרה אמיתי (רשימת ה־hosts במערך המיוצא ב־`~/.config/action/bench.js`):

```sh
bunx rs.bench            # כל המארחים
bunx rs.bench -H local   # מקומי בלבד
```

בדיקה ורינדור תיעוד בלחיצה אחת (כולל אימות טביעת אצבע, העלאת SVG, רינדור מחדש אופליין):

```sh
./bench/bench/bench.js                 # כל המכונות
./bench/bench/bench.js --local         # מכונה מקומית בלבד
./bench/bench/bench.js --host n1,sea   # מכונות מוגדרות
./bench/bench/bench.js --render --offline
```

כל מארח פועל בנפרד: כשל באחד לא משפיע על האחרים, מארח שנכשל לא מופיע בדו"ק עם תוצאות ישנות; הסקריפט מציין את סיבות הכשל לאחר השלמת הצגת הדוח ויוצא עם קוד לא-אפס.

## הוכחות ברמת תהליך

`./tool/perfAudit.js` מאסף הוכחות שממוצעים במצב יציב לא יכולים לענות, הפלט קבוע ל־`target/perf/<run_id>/<host>/`; ביציאה או קליטת אות — ניקוי תיקיית הזמניות:

```sh
./tool/perfAudit.js hyperfine   # הפעלה קרירה: net/tcp_conn_rate ו־fs/open_close
./tool/perfAudit.js asm --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js mca --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js strace --scene net/tcp_conn_rate --imp hio
```

`hyperfine` מעדיף `sync; echo 3 > /proc/sys/vm/drop_caches` כ־`--prepare`; בעת דחיית ההרץ — fallback ל־warmup ארוך יותר; `asm` compiles `hio --bench audit_atomic` artifact ומשחיל `objdump` למכונה של symbol מוגדר (ניתן לשנות יעד עם `--package/--bench/--example`); `mca` מעביר את אותו symbol ל־`llvm-mca` ליצירת bottleneck table; `strace` סופר מספר syscall של `epoll_wait`/`io_uring_enter`/`read`/`write` וכו'. `--runs` נבדק כמספר שלם חיובי, `--warmup` כמספר שלם אי־שלילי; `--symbol` לאחר סינון עם פסיק חייב להשאיר לפחות symbol אחד; רק sub-commands שבאמת רצים יוצרים תת־קטלוג output מתאים. הכלי דורש compille מקומי נטיב; remote hosts עדיין ללא unified routing — ניתן להריץ את הסקריפט הנטיבי ב־SSH על המכונה היעד (`tool/testRun.js` וכו' עדיין לא מחוברים ל־`perfAudit.js`, י

## עבודה ליחידה ללא תלות בעומס

`./tool/insBench.js` משתמש ב־`perf stat` לספירת כמה עבודה תרחיש מבצע — ולא כמה זמן הוא לקח: תהליכי שכנים, turbo boost וגבולות תדר יכולים לדחוף את `ns_med` בעשרות אחוזים, אבל מספר הפקודות נשאר. לכן לפסיקת "האם השינוי באמת חוסך" — משתמשים בו; לפסיקת "כמה זמן הממתיין" — רק `ns_med`.

```sh
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --repeat 3
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --base ./target/release/examples/bench
./tool/insBench.js --check
```

`perf stat` מכסה את כל תהליך הבנצ'מרק: warmup, כיול ודגימות מדידה רצים בשורה אחת, ולכן הכלי שוחזר לפי מבנה הדגימה של `hio_bench` (`iter`, `lat_iter`, `retry_cnt`) את מספר היחידות שעבד בפועל התהליך, וממיר ל־instructions/cycles/branches/branch-misses/L1 cache-misses לכל message (או לכל byte, לכל operation). `--repeat` לוקח median ומציג coefficient of variation בין הריצות: באותו build, סטיית instructions בדרך כלל מתחת ל־1%; בין sessions, בשל חלוקת שלבי כייל שונה, ייתכן סטיית מערכת של כ־2%. `--base` מחליף בין baseline לבין הבנייני הנוכחי סיבוב־אחרי־סיבוב — עמיד יותר לדריפט מול ריצה סדרתית בודדת.

`--check` מריץ אימות עצמי פנימי. הכיוון: `TypedSelect` מונו־מורפי חייב לבצע פחות עבודה מ־`Select` היטרוגני (מקומית: 409.7 מול 452.0 פקודות/הודעה, יחס 0.907). הנאה ידועה: לפני ואחרי תיקון מעוררות הבוחר, שני הבינאריים ב־3 סיבובים חלופיים — פקודות ירדו מ־541–553 ל־458–462 (−16.6%), מחזורים −19.0%, באותו כיוון של `ns_med` (−23%); מקדם וריאציה של חזרות תחת אותו בנייה: 0.02%–1.1%.

סינון הבדיקה ברירת־הבררת הוא התאמה חלקית והספירה היא תהליך־שלם, לכן בכל רגע נמדדת שורה אחת בלבד: כשמרוב שורות מצויות, הכלי מחליף אוטומטית ל־`--exact` לניסיון חוזר; רק אם עדיין לא נבחרה שורה — שגיאה, ולא מספר שגוי מדולל. `perf_event_paranoid` גבוה מדי — גם כאן שגיאה ויציאה, לא 0 בשקט.

## מדדים

כל entry קודם כל מכויל את מספר האיטרציות עד ש־batch מלא את חלון הדגימה, ואז מודד 15 דגימות; הדוח מציג median, median absolute deviation, P05, P95, וכן tail latency של P50 / P99 / P999 מתוך 128 probes של single-operation בנפרד; כאשר single operation קצר מ־granularity השעון של הפלטפורמה, probe מודד אוטומטית batch של מספר פעולות ומחלק, batch נרשם ב־`lat_iter` — למניעת עיגול פעולות ברמת הננו־שנייה ל־0. תרחישי batch קבוע (כגון סריקת קובץ שלם) אינם ניתנים לפרק ל־single operation; במקום זה tail העליון של batch שלם משמש תחליף ושדה `lat_iter` נשאר שלם (ערך 0). Throughput יוצא ביחידות `Work`: שורות bytes מודדות bandwidth, שורות messages מודדות msg/s, שורות operations אינן מזייפות byte rate. כאשר absolute deviation של sample חורג ב־10% מ־median, או P95 חורג ב־1.5× מ־median (הפסקות נדירות), מתבצעים עד 2 retests ומבחרים את הקבוצה עם ה־dispersion הנמוכה; מספר ה־retests נרשם בשורה, כדי שה־occupancy momentaria של מכונה משותפת לא תזוהם את הסיכום. כאשר באותו תרחיש רשומים מספר יישומי hio, הסיכום לוקח את המהיר שבהם להשוואה עם המתחרה המיטבי. התקדמות יוצאת ל־stderr; stdout נשאר JSON טהור לקורא.

בתרחישי ערוץ חסימה בין־ליבה, סידור הרזרדים בידי מערכת ההפעלה; אותו בנייה עשוי להתיישב באופן יציב באחת משתי תבניות ערות שונות, והחציון של סיבוב בודק משתנה מכפלות בהתאם. פער של פחות מ־2 מכפלות אינו ראוי להחלטה על בסיס סיבוב בודק; יש לבצע דגימה חוזרת או להגביר את `--sec` לפני השוואה.

${ ./bench/detail.md }
