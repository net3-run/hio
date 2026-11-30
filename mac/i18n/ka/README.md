[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio runtime-ის macOS ბექენდი, პირდაპირ `kqueue`-ის `kevent64` ინტერფეისზე აშენებული; ერთკერიან შესრულების ციკლს უზრუნველყოფს ტოპოლოგიასა და QoS-ის მართვას, ინტერ-ტრადაქულურ გამოღვიძებას, სოკეტების მზადყოფნის ქეშს, TCP, UDP, Unix-სფეროვან სოკეტებსა და სვას შესაბამისად გაშვებად ფაილების პულის.

macOS-ში `eventfd` არ არსებობს, ასევე სოკეტებისთვის ასინქრონული სუბმისია შეუძლებელია. `hio_mac` ციკლს ერთი `kqueue` დისკრიპტორით ატარებს; სუბმისია, რეპირება და გამოღვიძება ყველა ერთსა და იმავე გზაზე კონვერგირდება; ჩვეულებრივი ფაილები `kqueue`-ით მართვადი არ არის — გადაეცემა სვას შესაბამისად გაშვებად ფაილების პულის ტრადს.

## ძირითადი მახასიათებლები

- ერთ-დესკრიპტორიანი მოვლენათა ციკლი: submit, შედეგების შეგროვება და გაღვიძება ერთ საერთო `kqueue`-ს იზიარებს; ცვლილებები 128-ის ზომის პარტიებით გადაეცემა ბირთვს და იკითხება `EV_ERROR` ქვითარი; მოვლენათა პარტიის ზედა ზღვარიც 128-ია.
- კიდეზე დაფუძნებული მზადყოფნა: პირველადი გამოყენებისას დროებით ბაფერდება `EVFILT_READ` და `EVFILT_WRITE` (`EV_CLEAR`), შემდეგი `submit_wait` ციკლში მასობრივად რეგისტრირდება; სტაბილური მდგომარეობის დროს მოწავილე/გამოგზავნა ცვლილებებს აღარ სუბმირებს; თითოეული სოკეტი პირდაპირ დაკავშირებულია `Rc<SockReady>` ერთკერიან ქეშთან — ცხელი გზა ლოკის გარეშე.
- ნაკადთაშორისი გაღვიძება: `MacWake` ფლობს საზიარო გამოფხიზლების დროშასა და უკვე დარეგისტრირებულ `EVFILT_USER`-ს; სამიზნე ციკლის გაშვებისას მხოლოდ დროშა იცვლება, ხოლო როცა სამიზნე ძილშია ან მალე დაიძინებს, მხოლოდ მაშინ ხდება ბირთვში შესვლა `NOTE_TRIGGER`-ით.
- მომსახურების ხარისხის განთავსება: `MacTopo` `hw.perflevel*`-იდან ამუშავებს წარმადობისა და ეფექტურობის ბირთვებს; განთავსებისას აყენებს `pthread`-ის მომსახურების ხარისხის კლასს და ამატებს Mach-ის კეშური აფინიტეტის მინიშნებას.
- პარალური დისკის პული: `FsPool` პირველი ფაილის ოპერაციისას იწყება; მუშა ტრადი `QOS_CLASS_USER_INITIATED` QoS-ით პერფორმანსის ბირთვში იმყოფება, რითაც სინქრონული ზრდილის დროს ინტერ-კლასტერული გამოღვიძების დაყოვნების გადახდის თავიდან არიდებს; ბირთვი და მუშა ტრადი ორ 128-ბაიტიან ერთწამყვან–ერთმხარე რინგით იკავშირებენ, რინგის სლოტები შეზღუდულია ერთი ქეში-ღერძით (`FsOp` ≤ 48 ბაიტი, `SubJob` და `DoneJob` ≤ 64 ბაიტი); ცარიელი `OpenPath` და `IovSet` ლარები პულის დაუბრუნდება გადასაყენებლად.
- სინქრონული დესტრუქცია: `MacFile`-ისა და `MacSock`-ის `Drop` პირდაპირ, მოწოდებლის ტრადში, დეფოლტური `file_drop` / `sock_drop` გზით ათავისუფლებს დისკრიპტორსა და მზადყოფნის რეგისტრაციას — ამობილდება არ ინიშნება და ციკლის რგებაზე არაა დამოკიდებული.
- ორთოგონალური ფუნქციის ნაჭრები: `net`, `tcp`, `udp`, `uds`, `fs` ცალ-ცალკე იკარება; შესაბამისი პრიმიტივები საჭიროებისამებრ ერთვება.

## მახასიათებლების გეითინგი

| ფუნქციის სახელი | ერთად გასრთება | ახალი შესაძლებლობები                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| მიმღლულო ცარიელი ფუნქცია | არა | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError`  |
| `net`      | არა | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、სოკეტების მზადყოფნის ცხრილი                                |
| `tcp`      | `net`    | `TcpDriver`-ის რეალიზაცია、`connectx`-ით დაკავშირება、ვექტორული გაზიება/გაგზავნა、`kevent64_s::data`-ზე დაყრდნობით მართული მიღება                    |
| `udp`      | `net`    | `UdpDriver`-ის რეალიზაცია、64 პაკეტის მასობრივი გაზიება/გაგзავნა、ECN-ის გაზიება/გაგзავნა、დაკავშირებული სოკეტის მიმართულების დადასტურება                                        |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS`-ით რამდენიმე ხელშეკმავლის ატომური გადაცემა）                                    |
| `fs`       | არა | `MacFile`、`FsOp`、`FsPool`、სრული ასინქრონური ფაილოვანი ოპერაციები და `FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`）    |
| `watch`    | არა | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/მაგისტრალი）და `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | არა | `ShmDriver` და `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | არა | `ProcSpawnDriver`（`posix_spawnp`-ის დაშვების სიაზე დაფუძნებული მემკვიდრეობა、`Suspend`/`Resume`/`Kill`）                            |
| `tty`      | არა | `TtyDriver` და `MacRawGuard`                                                                         |
| `signal`   | არა | `SignalDriver` და `MacSignal`（`EVFILT_SIGNAL`）                                                     |

`fs`-ისა და `tcp`-ის ერთდროულად ჩართვისას `MacDriver` დამატებით ახორციელებს `SendFileDriver`-ს და Darwin-ის `sendfile`-ის მეშვეობით ფაილის ინტერვალს სოკეტში აგზავნის.

## ფაილური განლაგება

- `src/lib.rs`: მოდულების ორგანიზება, მახასიათებლების გეითინგი და crate-ის ძირეული საჯარო ექსპორტი.
- `src/error.rs`: `MacError` და მისი კონვერტაცია `io::Error`-ად.
- `src/topo.rs`: `MacTopo` ტოპოლოგიის ანალიზი და მომსახურების ხარისხის განთავსება, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: საზიარო გამოფხიზლების დროშა და `EVFILT_USER`-ის გაღვიძების იმპლემენტაცია `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, `AuxDrain` და `kevent64` მოვლენათა ციკლი.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, სოკეტის მისამართის კოდირება და მზადყოფნის ლოდინი.
- `src/tcp.rs`: `TcpDriver`, `connectx`-ით კავშირის დამყარება, ვექტორული მიღება-გაგზავნა, მართული მიღება და `sendfile`.
- `src/udp.rs`: `UdpDriver`, `MsghdrX`, `recvmsg_x`/`sendmsg_x`-ის პარტიული დამუშავება და პაკეტ-პაკეტური უკუგდება.
- `src/uds.rs`: `UdsDriver`, Unix დომენის მისამართის კოდირება და მოძველებული ბილიკის გადამუშავება.
- `src/fs_pool.rs`: `FsPool`, ერთმწარმოებლიანი-ერთმომხმარებლური რგოლი, `FsOp`, `FsFuture`, `FsOutcome`.
- `src/fs.rs`: `MacFile`, `FsDriver` და `SendFileDriver`.
- `examples/wake_cancel.rs`: ნაკადთაშორისი გაღვიძების, დამხმარე დაცლის, დროებითი submit-ისა და უსაქმური მდგომარეობის გადამუშავების დემონსტრაცია.

## გამოყენება და ინტერფეისი

ქვემოთ მოცემული სრულად გაშვებადი მაგალითი შეესაბამება `examples/wake_cancel.rs`-ს:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one macOS loop.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS cannot pin a thread id, so placement asks for the QoS class of the
    // chosen core instead and adds a Mach cache-affinity hint beside it.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel event, so the sender keeps
    // ringing until one wake event was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // A base build stages no kernel change, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation releases the buffers a drained burst left behind.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### საბაზო დრაივერი და ნაკადთაშორისი გაღვიძება

- `MacPlatform` ახორციელებს `Platform`-ს, `probe_topolok` აბრუნებს `MacTopo`-ს, `new_driver` ქმნის მიმდინარე ნაკადზე მიბმულ `Rc<MacDriver>`-სა და ნაკადთაშორისად გადაცემად `MacWake`-ს. ექვივალენტურად შესაძლებელია `MacDriver::new`-ის გამოყენება.
- `MacDriver` ახორციელებს `IoDriver`-ს და აწვდის `flush_submit`, `submit_wait`, `reclaim_idle` და `local_wake` მეთოდებს. `submit_wait(None)` ელოდება დასრულებას, გაღვიძებას ან სიგნალს; `Some(d)` ზღუდავს ლოდინის ხანგრძლივობას; `i32::MAX` წამზე მეტი ტაიმაუტი შეიჭრება.
- `MacDriver`-ს ასევე აქვს `cfg`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` და `register_aux_drain`. `net`-ის ჩართვის შემდეგ ხმარობაში მოდის `ready_live_cnt`, `ready_seg_cnt`; `fs`-ის ჩართვის შემდეგ — `fs_pool_started` და `fs_pool`.
- `AuxDrain::drain` აბრუნებს მიმდინარე რაუნდში დამუშავებული ჩანაწერების რაოდენობას. `submit_wait` ძილის დაწყებამდე და დაბრუნების შემდეგ თითო-თითოდ აცარიელებს რეგისტრირებულ წყაროებს, ამიტომ ბირთვული ნაკადიდან ჩასმული ჩანაწერები ტაიმერის ლოდინს არ საჭიროებს; სხვა ნაკადიდან ჩასმული ჩანაწერები კი გაღვიძებასთან ერთად ჩამოდის.
- `MacWake` ახორციელებს `RemoteWake`-ს; `wake` ნებისმიერი ნაკადიდან შეიძლება გამოიძახოს. სახელურის დახურვის შემდეგ გამოძახება უმოქმედო ოპერაციად იქცევა; თუ სამიზნე ციკლი გაშვებულია, მხოლოდ საზიარო დროშა ისმება, ხოლო თუ სამიზნე უსაქმურია, მხოლოდ მაშინ ირთვება `EVFILT_USER`.

### ტოპოლოგიის გამოკვლევა და საათი

- `MacTopo` ახორციელებს `Topology`-ს და კითხულობს `hw.nperflevels`-ს, ასევე `hw.perflevel{level}.logicalcpu`-სა და `hw.perflevel{level}.physicalcpu`-ს; დონე ნული მონიშნავს როგორც წარმადობის ბირთვებს, დანარჩენს — როგორც ეფექტურობის ბირთვებს; ამ ხის არარსებობისას უკან იბრუნებს `hw.logicalcpu`-ს, `hw.ncpu`-სა და `hw.physicalcpu`-ს.
- `pin_current` ბირთვის ტიპის მიხედვით აყენებს `QOS_CLASS_USER_INTERACTIVE`-ს ან `QOS_CLASS_UTILITY`-ს და `thread_affinity_policy`-ით წერს კეშური აფინიტეტის ეტიკეტს; `pin_verify` კითხულობს აფინიტეტის პოლიტიკას; თუ ბირთვი მოთხოვნას არ უჭერს მხარს, იყენებს მიმდინარე ნაკადის მომსახურების ხარისხის მინიშნებას.
- `MacClock` ახორციელებს `Clock`-ს; `now_ns` და `mono_now_ns` ორივე კითხულობს `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`-ს. ეს საათი commpage-ით მოწოდებულია, სემპლირება სისტემური გამოძახების გარეშე ხდება და პროცესის სიცოცხლის განმავლობაში მონოტონური რჩება.
- `platform` მოდული არსებობს მხოლოდ macOS-ის აწყობაში; `IS_NATIVE` ყოველთვის ჭეშმარიტია.

### ზოგადი სოკეტები და ბუფერები

საჭიროა `net` მახასიათებლის ჩართვა.

- `UnboundSock` გარს უვლის დესკრიპტორს, რომელიც ჯერ არ ეკუთვნის არცერთ ციკლს; ახორციელებს `AsRawFd`-სა და `AsFd`-ს; `domain`-ითა და `sock_type`-ით შეიძლება პროტოკოლის ოჯახისა და ტიპის ნახვა; ბირთვებს შორის მნიშვნელობით მიგრირებადია.
- `MacSock` არის ციკლის მიერ უკვე შვილად აყვანილი სოკეტი; აწვდის `raw_fd`-ს, `domain`-ს, `sock_type`-სა და `AsRawFd`-ს. ეს ტიპი ნაკადთაშორისი არ არის; დესტრუქტორის დროს აბრუნებს მზადყოფნის სლოტს.
- `MacBufPool` აწვდის `buf_cap`-ს, `buf_len`-ს, `live_block_cnt`-ს, `total_arena_cnt`-სა და `mapped_byte_cnt`-ს; `MacManagedBuf` აწვდის `len`-ს, `cap`-ს, `is_empty`-ს, `class`-ს, `as_slice`-ს და ახორციელებს `Deref<[u8]>`-ს, `AsRef<[u8]>`-ს, `IoBuf`, `IoBufMut` და `SetLen`-ს.
- `MacDriver` `NetDriver`-ს ახორციელებს და უზრუნველყოფს `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` და დეფოლტურ `sock_drop`-ს. ახალი დისკრიპტორები სტანდარტულად არაბლოკირებადია, `FD_CLOEXEC` და `SO_NOSIGPIPE`-ით, ხოლო `SockCfg`-ის მიხედვით იყენება მისამართის გადაყენება, `TCP_NODELAY`, გაგზავნა/მისაღები ბაფერები და `IPV6_V6ONLY`.
- მისამართის კოდირება იწერება `sin_len`-ში ან `sin6_len`-ში; დეკოდირებისას ჯერ მოწმდება, რომ სიგრძე საკმარისია მისამართის ოჯახისა და შესაბამისი ვარიანტის დასაფარად, შემდეგ იკითხება ველები.

### TCP ტრანსპორტი და ფაილის გაგზავნა

- `tcp` მახასიათებლის ჩართვის შემდეგ `MacDriver` ახორციელებს `TcpDriver`-ს: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` და `tcp_shutdown`.
- `tcp_connect_with` პირველ რიგში იძახებს `connectx`-ს და პირველ პაკეტს SYN-თან ერთად აგზავნის; როცა ბირთვი ამ გამოძახებას უარყოფს, უბრუნდება ჩვეულებრივ `connect`-ს გაგზავნით. ასინქრონული კავშირის დამყარების დასრულების შემდეგ `SO_ERROR`-ით განარჩევს წარმატებასა და უარყოფას.
- ვექტორული მიღება-გაგზავნა იყენებს `readv`-სა და `writev`-ს; 16-მდე `iovec` სტეკზეა განთავსებული, ამაზე მეტი — გროვაზე გადადის და ექვემდებარება `IOV_MAX`-ის შეზღუდვას. `tcp_send_zc`-ს Darwin-ზე ნულოვანი კოპირების გზა არ აქვს და `tcp_send`-ის იდენტურია.
- `tcp_recv_managed` კითხულობს მზადყოფნის მოვლენასთან მოყოლილ ბაიტების მინიშნებას; საჭიროებისას `FIONREAD`-ითა და ერთი `MSG_PEEK`-ით ხელახლა ამოწმებს, შემდეგ კი მინიშნებაზე დაყრდნობით სესხულობს უმცირესი ზომის პულის ბლოკს; თუ მინიშნება არ გამართლდა, პულის ბლოკი ბრუნდება და ციკლი კვლავ იძინებს.
- `fs`-ისა და `tcp`-ის ერთდროულად ჩართვისას `MacDriver::send_file_fd` და `SendFileDriver::send_file_raw` `sendfile`-ს იყენებენ ფაილის ინტერვალის გადასატანად. ბირთვი `EAGAIN`-ის ან სიგნალით შეწყვეტის შემთხვევაშიც კი წერს უკვე გაწეულ ბაიტებს და ციკლი ამის მიხედვით წევს ოფსეტს; ნულოვანი სიგრძის მოთხოვნა გამოძახებამდე პირდაპირ ბრუნდება.

### UDP პარტიული დამუშავება და ECN

საჭიროა `udp` მახასიათებლის ჩართვა.

- `MacDriver` ახორციელებს `UdpDriver`-ს, რომელიც მოიცავს სინქრონულ კონფიგურაციას (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ასინქრონულ ერთპაკეტურ და პარტიულ მიღება-გაგზავნას (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) და არაბლოკირებად სწრაფ გზას (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- ერთი პარტიის ზედა ზღვარი — 64 დატაგრამა. `recvmsg_x` და `sendmsg_x` პირველ გამოყენებისას იხსნება `dlsym(RTLD_DEFAULT, ...)`-ით და კეშირდება პროცესის მასშტაბით; სიმბოლოს არარსებობისას ან `ENOSYS`, `ENOTSUP`, `EOPNOTSUPP`-ის დაბრუნებისას ხდება პაკეტ-პაკეტური უკუგდება `recvmsg`-სა და `sendmsg`-ზე. დებაგ აწყობაში `HIO_MAC_UDP_NO_MSG_X` გარემოს ცვლადის დაყენება აიძულებს უკუგდების გზის გამოყენებას.
- `MsghdrX` XNU-ის `struct msghdr_x`-ის მიხედვით არის გამოცხადებული; კომპილაციის დროს assert-ები საჯარო `msghdr`-ის თითოეულ ველის ოფსეტსა და მთლიანი სტრუქტურის ზომასა და გასწორებას ამ სტრუქტურას ამაგრებს.
- მიმღები მხარე `IP_RECVTOS`-ის ან `IPV6_RECVTCLASS`-ის მეშვეობით კითხულობს თითოეული პაკეტის ტრაფიკის კლასს და ქვედა ორ ბიტს ECN კოდურ წერტილად იღებს; `set_tos_ecn` შესაბამისად წერს `IP_TOS`-სა და `IPV6_TCLASS`-ს.
- დაკავშირებული სოკეტის პარტიული გაგზავნისას ჯერ `getpeername`-ით იკითხება კონტრაგენტი და პაკეტ-პაკეტურად შედარება ხდება; შეუთავსებლობისას ბრუნდება `EISCONN`, რათა თავიდან იქნას აცილებული `sendmsg_x`-ის მიერ დანიშნულების ჩუმად უგულებელყოფა კავშირის სწრაფ გზაზე.
- `set_gro` მოთხოვნას იღებს, მაგრამ გაერთიანებას არ ასრულებს; `gso_max_seg` აბრუნებს 1-ს; `udp_send_gso` თითოეულ სეგმენტს დამოუკიდებელ დატაგრამად გადასცემს პარტიულ გამოძახებას.

### Unix დომენის სოკეტები

საჭიროა `uds` მახასიათებლის ჩართვა.

- `MacDriver` ახორციელებს `UdsDriver`-ს და აწვდის `uds_bind`-ს, `uds_listen`-ს, `uds_accept_unbound`-ს, `uds_connect`-ს, `uds_recv`-ს, `uds_send`-სა და `uds_shutdown`-ს.
- ბილიკი უნდა იყოს არაცარიელი ფაილური სისტემის ბილიკი: პირველი ბაიტით NUL-ით დაწყებული აბსტრაქტული სახელი უარყოფილია; შიდა NUL და ბილიკის სიგრძე დასრულების NUL-ითურთ, რომელიც `sun_path`-ში არ ჯდება, ასევე შეცდომად ბრუნდება; კოდირებისას იწერება `sun_len`, რომელიც მოიცავს მისამართის ოჯახს, ბილიკსა და დასრულების NUL-ს.
- `uds_bind`-ის `EADDRINUSE`-ის შემთხვევაში ჯერ დატაგრამული პრობით უკავშირდება ამ ბილიკს: მხოლოდ ის მოძველებული ჩანაწერები, რომლებიც ჯერ კიდევ სოკეტის ფაილია და `ECONNREFUSED`-ს აბრუნებს, იშლება და ხელახლა სცდება; აქტიური მსმენელები, ჩვეულებრივი ფაილები, დირექტორიები და სიმბოლური ბმულები უცვლელად რჩება.

### ფაილური ოპერაციები და დისკური პული

საჭიროა `fs` მახასიათებლის ჩართვა.

- `MacFile` აწვდის `raw_fd`-ს, `AsRawFd`-სა და `Debug`-ს. დესკრიპტორი ინახება `Rc<OwnedFd>`-ად; მიმდინარე ოპერაციები ფლობს საკუთარ კლონს; future-ის გაუქმებისა და სახელურის მიტოვების შემდეგ მაინც ბოლო მფლობელი დახურავს.
- `FsPool` იწყებს მუშაობას `MacDriver::fs_pool`-ის მიერ მოთხოვნისამებრ. `submit` აბრუნებს `FsFuture`-ს, ხოლო `submit_batch` — შემავალი მიმდევრობის მიხედვით დალაგებულ `Vec<FsFuture<R>>`-ს, რომელთა გამოსავალიც არის `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` და `worker_qos` დაკვირვებისთვისაა განკუთვნილი.
- `FsOp` აწვდის `nop`-სა და `callback`-ს, ასევე არაუსაფრთხო კონსტრუქტორებს `read_at` და `write_at`, რომლებიც მოძახების მხარეს მოეთხოვება დესკრიპტორისა და ბუფერის სიცოცხლისუნარიანობის გარანტია. future-ის ნაადრევი მიტოვებისას რგოლის სლოტის გაუქმების დროშით მოკლდება; მიტოვებული ტვირთი სლოტის გვერდით თავსდება და ბირთვული ნაკადის მიერ დასრულების მოვლენების დაცლისას თავისუფლდება.
- ბირთვულ და სამუშაო ნაკადებს შორის ორი 256-სლოტიანი ერთმწარმოებლიანი-ერთმომხმარებლური რგოლია; ორივე ინდექსი ცალკე 128-ბაიტიან კეშურ ხაზს იკავებს; სამუშაო ნაკადი ძილში შესვლამდე და ბირთვული ნაკადი კარზე დარეკვამდე ასრულებს `SeqCst` ღობეს, რათა ARM64-ზე შენახვისა და ჩატვირთვის გადალაგებამ გაღვიძება არ დაკარგოს. სამუშაო ნაკადი იჭერს ოპერაციის panic-ს და აქვეყნებს შეცდომიან დასრულებას, რაც რგოლის სლოტის სამუდამოდ დაკარგვას თავიდან იცილებს.
- `MacDriver` `FsDriver`-ს ახორციელებს: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, დეფოლტური `file_drop`, ისევე როგორც `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin-ს არ აქვს `O_DIRECT`; `direct_supported` აბრუნებს ჭეშმარიტს; გახსნისას `F_NOCACHE`-ით გამორთულია ამ დესკრიპტორის ერთიანი ბუფერული კეში, და ამ მინიშნების უარყოფა გახსნის წარუმატებლობას იწვევს; `no_cache` მხოლოდ მაქსიმალურად ცდილობს კეშის გამორთვას. ჩვეულებრივი კითხვა-წერა შესაბამისად `pread`-ითა და `pwrite`-ით გადაეცემა სამუშაო ნაკადებს, ერთჯერადი სიგრძე არ აღემატება `i32::MAX`-ს; `O_APPEND`-ის მქონე სახელურები იყენებენ `write`-ს, ვინაიდან XNU `pwrite`-ზე დანართის სემანტიკას ყრის.
- `file_sync`-ის `SyncMode::Data` და `SyncMode::Barrier` იყენებს `F_BARRIERFSYNC`-ს, `SyncMode::Full` — `F_FULLFSYNC`-ს; როცა ტომი შესაბამის ბრძანებას არ უჭერს მხარს, ხდება უკუგდება `fsync`-ზე. `fs_sync_dir` დირექტორიას `O_DIRECTORY`-ით ხსნის და შემდეგ ასრულებს `F_FULLFSYNC`-ს.
- `file_alloc` `F_PREALLOCATE`-სა და `F_PEOFPOSMODE`-ს იყენებს სამიზნე დასასრულამდე წინასწარ გამოყოფისთვის; ჯერ უწყვეტობას მოითხოვს, წარუმატებლობისას კი უწყვეტობას აშორებს და თავიდან სცდის; `file_advise` `F_RDAHEAD`-ით რთავს/თიშავს თანმიმდევრულ წინასწარ კითხვას; `Advise::DontNeed` პირდაპირ ბრუნდება.

### არა-macOS სამიზნეებზე კროს-კომპილაცია

არა-macOS სამიზნეებზე დრაივერი, ქსელი და ფაილური მოდულები არ კომპილირდება; გაიხსნება მხოლოდ `MacError` და `From<MacError> for io::Error`; `platform` მოდულიც არ არსებობს. ამის წყალობით ზედა სამუშაო სივრცე Linux-სა და Windows-სა და სხვა გარემოებშიც შეძლებს კროსპლატფორმული კომპილაციისა და შემოწმების დასრულებას.
