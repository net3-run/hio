[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio რთაბრუნების Linux ბექენდი, პირდაპირ `io_uring`-ის შეუხლებელი ბირთვული ინტერფეისის სავარცხელზე აშენებული, რომელიც ერთკერულ შესრულების ციკლს უზრუნველყოფს ტოპოლოგიის აღმოჩენას, სიმურ გამოღვიძებას, ფიქსირებულ ფაილის სლოტებს, TCP-ს, ბირთვულ TLS-ს, UDP-ის პარტიულ გადამუშავებასა და სეგმენტის აგრიგაციას, Unix დომენის სოკეტებსა და ფაილის ასინქრონულ პრიმიტივებს.

დასრულებული ბირთვული მოთხოვნები დაბრუნებამდე მუდმივად ინარჩუნებს ბუფერებსა და დესკრიპტორის მდგომარეობას, ხოლო ჩვეული სისტემური წრფები არ ეკუთვნის არცერთ ბორს. `hio_linux` ბორის ინსტანტებს, მოგზაურობაში მყოფ სლოტებსა და ბუფერის რეზერვებს ფიქსირებს ერთ სამუშაო კერზე და მხოლოდ მრავალწრფივად სივლულობს გამოღვიძების ხელსაწყოთ `LinuxWake`-ს; გამოღვიძება უპირატესობას ანიჭებს საერთო ატომურ გამოღვიძებულობის მანიერს, ერთი პროცესის სამუშაო კერებს შეუძლიათ პირდაპირ გადასცენ დასრულების მოვლენები შეტყობენათა ბორის გავლით.

## მთავარი მახასიათებლები

- ნულოვანი კაფსულაციის ბირთვული ინტერფეისი: შემოტანის კუერტის ელემენტები, დასრულების კუერტის ელემენტები და საერთო ბორის თავი ბაიტ-შე-ბაიტია გამოსახული ბირთვული ABI-ის მიხედვით, კომპილაციის დროის ზომისა და წანაცვლების არაწარმოებებით დადასტურებული, მესამე მხარის კაფსულაციის ბიბლიოთეკების გარეშე.
- პროგრესული მახასიათებლების მოლაპარაკება: ბორის ინიციალიზაცია ბირთვული ვერსიის მხარდაჭერის ხარისხის მიხედვით უკან იხევს `EINVAL` მანიერს; ოპერატორული კოდის აღმოჩენა და ბორის დესკრიპტორის რეგისტრაცია მაქსიმალურად ცდილობენ ჩართვას და არარსებობისას უბრუნდებიან უნივერსალურ ტრაექტორიაზე.
- სიმურ მრავალკერული გამოღვიძება: `LinuxWake` ინარჩუნებს გამოღვიძებულობის მანიერს, `eventfd`-ს და სამიზნე ბორის დესკრიპტორს; სამიზნე კერის დაუღალავად არ ყოფნისას სისტემური გამოძახება არ იწვევება, სამუშაო კერებს შორის გადაცემა უპირატესობას ანიჭებს `IORING_OP_MSG_RING` ნულოვანი ხელსაწყოთი გადაცემას, ჩვეულებრივ წრფებში კი `eventfd`-ზე უბრუნდება.
- ასინქრონული გაქარშობა და ეზოს გათავისუფლება: `OpFuture` მოგზაურობაში მყოფ მდგომარეობაში დაღვრილად, ბუფერის ღირშესანიშნაობას გადასცემს სლოტის კონტექსტს და რიგში ჯდება ასინქრონული გაქარშობისთვის; ბირთვული დაყოფილი დაბრუნების შემდეგ გამოიყოფა ბუფერები, ბუფერ-ბორის უპოვები ან ახალი მიღების დესკრიპტორები.
- ერთი წარდგენის დასადგენი დაყოვნება: გამოღვიძების პოლინგი და შერიგებული წარდგენები ერთსა და იმავე `submit_and_wait(1, ...)` მოწოდებით ერთდროულად შედიან ბირთვში; დაყოვნების რაუნდი აღარ ქმნის დამატებით სისტემურ მოწოდებას წარდგენისთვის.
- დროებითი ბუფერის ხელახლა გამოყენება: მოკლე მარშრუტის გახსნა და მცირე სკეტერ-გეტერი ერთად იყენებენ გაგზავნის `ScratchPool`-ს; მარშრუტის ბუფერი და `iovec` ცხრილი რაუნდებს შორის ხელახლა იყენდება, ხოლო დაცლის დროს ამოხსნა რეზერვული ზღვრის მიხედვით მორეგულირდება.
- ერთი სლოტის ძიება: დასრულების ღონისძიება ერთი `get_checked_mut` მოწოდებით ერთდროულად ადგენს მონაწილობას (generation) და იღებს სლოტს; გათავისუფლებული ან ვადადაღმული დასრულებები პირდაპირ უარყოფილ იქნება, განმეორებითი ცხრილის შეკვლას გარეშე.
- სინქრონური განადგურება: `LinuxFile` და `LinuxSock` ერთად იყენებენ ერთსვალურ `Rc<OwnedFd>`-ს; განხორციელებაში მყოფი ოპერაციები თითოეული მარკობს კლონს; `Drop` ნაგულისხმები `file_drop` / `sock_drop`-ის გავლით, ოტმენას უსაფრთხოდ გამოუყენებია დასმის სვალზე, მუხტის დალაგების გარეშე.
- პირობითი დაცლის ამოხსნა: `has_dirty_reclaim` მართლმყოფვას მხოლოდ მაშინ იღებს, როდესაც slab-ში გათავისუფლებადი გვერდები გამოჩნდება, ამოხსნის hook-ი დასარეგისტრირება, ან შერიგებული ბუფერი რეზერვულ ზღვარს აგვაბავს; spin-ციკლი ამიტომ უსაზღვროდ დაბლოკავს და არ ბიზი-სპინდის.
- ორთოგონალური მახასიათებლების ნაწილები: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls` ცალკე-ცალკე აქვთ დამოუკიდებელი კომპილაციის კარიბჭე; არა-Linux მიზნები მაინც მუშაობს კომპილაციისას, ვალზე `LinuxError`-ს სივლულობს.

## მახასიათებლების კარიბჭე

| მახასიათებლის სახელი               | ერთდროული ჩართვა                              | ახალი შესაძლებლობები                                                                                                                        |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| ნაგულისხმობი ცარიელი მახასიათებელი | არავითარი                                     | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                        |
| `net`                              | არავითარი                                     | ზვენიანი ფიქსირებული ფაილის სლოტების ცხრილი, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                  |
| `tcp`                              | `net`                                         | `TcpDriver`-ის რეალიზაცია, ბუფერ-ბორის მართვით მიღება (ჩართულია `ENOBUFS`-ის თავდადება) და `SEND_ZC` ნულოვანი კოპიის ჩაწერის უკან დაბრუნება |
| `ktls`                             | არავითარი (საჭიროა `tcp`-ის ერთდროული ჩართვა) | `SOL_TLS` / `TCP_ULP` გასავლელის ინსტალაცია და `AsKtlsFd`                                                                                   |
| `udp`                              | `net`                                         | `UdpDriver`-ის რეალიზაცია, 64 პაკეტის პარტიული გადაცემა-მიღება, GSO/GRO სეგმენტის აგრიგაცია და არაბლოქი მდუღარის სწრაფი ტრაექტორია          |
| `uds`                              | `net`                                         | `UdsDriver`-ის რეალიზაცია, `AF_UNIX`-ის ტრაექტორიისა და აბსტრაქტული სოკეტის ასინქრონული კონექციის დამყარება და გადაცემა                     |
| `fs`                               | არავითარი                                     | `LinuxFile`, `FsDriver`-ის განსაზღვრულ წერტილში კითხვა/ჩაწერა, `O_DIRECT`, `fsync`/`fdatasync`, წინასწარი გამოყოფა და დირექტორიის მართვა    |

`fs` და `tcp`-ის ერთდროული ჩართვისას, `LinuxDriver` დამატებით რეალიზებს `SendFileDriver`-ს და მილწმიმას რეზერვის სავარცხელზე `splice`-ით უზრუნველყოფს ფაილიდან სოკეტამდე ნულოვანი კოპიის გადაცემას.

## ფაილის სტრუქტურა

- `src/lib.rs`: მოდულების ორგანიზება, მახასიათებლების კარიბჭე და crate-ის ფესვზე სივლულობა.
- `src/error.rs`: `LinuxError` და `io::Error`-ზე გადაყვანა.
- `src/topo.rs`: `LinuxTopo` ტოპოლოგიის გარდაქმნა (cgroup/cpuset კვოტის დაცვით) და `LinuxClock`.
- `src/uring/abi.rs`: `io_uring`-ის ბირთვული სტრუქტურები, მუდმივები, `op_code` და სისტემური გამოძახებების გაფორმება.
- `src/uring/ring.rs`: ბორის მეხსიერების გადმოტანა, შემოტანისა და დასრულების კურსორის წინსვლა.
- `src/uring/mod.rs`: `LinuxPlatform` და `LinuxDriver` მოვლენათა ციკლის რეალიზაცია.
- `src/wake.rs`: ატომური გამოღვიძებულობის მანიერი, `eventfd` და შეტყობენათა ბორის გამოღვიძების რეალიზაცია `LinuxWake`.
- `src/cancel.rs`: `UringOp`, `OpFuture` გაქარშობის-გათავისუფლების მდგომარეობის მანქანა და ბოროწარმავალი პრიმიტივები.
- `src/net.rs`: ზვენიანი ფიქსირებული ფაილის სლოტები, `LinuxSock`, `UnboundSock`, `LinuxBufPool` და `NetDriver`.
- `src/bufring.rs`: ბირთვში რეგისტრირებული ბუფერ-ბორი `PbufRing` და სლოტების გათავისუფლება.
- `src/tcp.rs`: `TcpDriver`, ვექტორული გადაცემა-მიღება და `MSG_FASTOPEN` კონექციის დამყარება.
- `src/tcp_zc.rs`: მართვით მიღება, ბუფერ-ბორის `ENOBUFS`-ის სელფთავადაზუსტება და `SEND_ZC` ნულოვანი კოპიის გაგზავნა.
- `src/ktls.rs`: `SOL_TLS` გასავლელის სტრუქტურა და `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, GSO/GRO სარეგულაციო შეტყობენათა კოდირება-დეკოდირება და გამოუყენებელი ბირთვის ავტომატური უკან დაბრუნება.
- `src/uds.rs`: `UdsDriver` და ეზო კონექციის მიღების დესკრიპტორის გათავისუფლება.
- `src/fs.rs`: `LinuxFile` და `FsDriver` - მთელი ასინქრონული ფაილის, დირექტორიისა და სინქრონიზაციის პრიმიტივების სიზუსტე.
- `src/splice.rs`: მილწმიმას რეზერვის მართვა და `SendFileDriver`.
- `examples/wake_cancel.rs`: მრავალწრფივი გამოღვიძება, ასინქრონული ცარიელი ოპერაცია და ბოროწარმავალი ბუფერის დაბრუნების დემო.

## გამოყენება და ინტერფეისი

ქვემო მოცემული სრული სამუშაო მაგალითი შეესაბამება `examples/wake_cancel.rs`-ს:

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

### საბაზო დრაივერი და მრავალკერული გამოღვიძება

- `LinuxPlatform` რეალიზებს `Platform`-ს, `new_driver`-ით ქმნის `Rc<LinuxDriver>`-ს, რომელიც დაკავშირებულია მიმდინარე წრფესთან, და `LinuxWake`-ს, რომელიც გადასაბამია წრფეებს შორის.
- `LinuxDriver` ახორციელებს `IoDriver`-ს (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) და მოწოდებს `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` და სტატუსის დაკვირვების მეთოდებს (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` რეალიზებს `RemoteWake`-ს; `wake` განკუთვნილია ჩვეულებრივი წრფებისთვის, `wake_from_core` კი მარტივწრფეში დრაივერის მატებისას უპირატესობას ანიჭებს შეტყობენათა ბორის პირდაპირ გადაცემას.
- `op_code` ხილავს `io_uring` ოპერატორული კოდის მუდმივებს, რომლებიც შიდა მხედველი გამოიყენებს.

### ტოპოლოგიის აღმოჩენა და საათი

- `LinuxTopo` რეალიზებს `Topology`-ს; კითხულობს სისტემის CPU-ს, NUMA კვანძებს, ჰიპერთრედის ჯგუფებს და cpuset/cgroup შეზღუდვებს, უზრუნველყოფს კერის აფინიურობის დაკავშირებას.
- `LinuxClock` რეალიზებს `Clock`-ს; `mono_now_ns` დაბრუნებს მონოტონურ ნანომწამიან დროის მანიერს.
- `platform::IS_NATIVE` მიუთითებს, მიმდინარე კომპილაცია ეკუთვნის თუ არა Linux პლატფორმას.

### უნივერსალური სოკეტები და ფიქსირებული ფაილის ცხრილი

საჭიროა `net` მახასიათებლის ჩართვა.

- `UnboundSock` გარგაბს დაბალი დონის სოკეტის დესკრიპტორს, რომელიც არ არის დაკავშირებული კონკრეტულ `io_uring` ბორზე (რეალიზებულია `AsRawFd` და `AsFd`; `domain` / `sock_type` საშუალებას იძლევა ნახოს პროტოკოლის ოჯახი და ტიპი), `sock_adopt`-ით შესაძლებელია სამიზნე კერზე გადატანა.
- `LinuxSock` ატარებს ვალაპილო ფიქსირებული ფაილის სლოტის ინდექსს (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`); ღირშესანიშნაობის დეკონსტრუქციისას ავტომატურად მონიშნავს სლოტს და იხურავს დესკრიპტორს.
- `LinuxBufPool` და `LinuxManagedBuf` უზრუნველყოფს სტრატკის არენაზე მართულ მიღების ბუფერებს; მხარდაჭერს ბირთვული ბუფერ-ბორის რეგისტრაციას (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` ახორციელებს `NetDriver`-ს (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, ნაგულისხმევი `sock_drop`) და მოწოდებს ფიქსირებული ფაილის ცხრილის დაკვირვებისა და პოლინგის ინტერფეისს (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### TCP გადაცემა და ბირთვული კრიპტოგრაფია

- `tcp` მახასიათებლის ჩართვის შემდეგ, `LinuxDriver` რეალიზებს `TcpDriver`-ს, რომელიც მოიცავს `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO კონექციის მხარდაჭერით), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` და `tcp_shutdown`.
- `tcp` და `ktls`-ის ერთდროული ჩართვისას, სივლულია `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` მუდმივები და `TlsCryptoInfo` სერია სტრუქტურები; `LinuxSock` სთავაზობს `AsKtlsFd` რეალიზაციას, რათა ბირთვში გადაცემისა და მიღების გასავლელი ჩაწოდდეს.

### UDP პარტიული გადამუშავება და სეგმენტის აგრიგაცია

საჭიროა `udp` მახასიათებლის ჩართვა.

- `LinuxDriver` რეალიზებს `UdpDriver`-ს, მათ შორის სინქრონული კონფიგურაცია (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ასინქრონული ერთპაკეტური და პარტიული გადაცემა-მიღება (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) და არაბლოქი სწრაფი ტრაექტორიები (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- ერთი პარტიის ზედასრული ლიმიტია 64 დატაგრამა; GSO ერთი პაკეტის მუხის ზედა ზღვარი პროტოკოლის ოჯახის მიხედვით შემცირებულია: IPv4 - 65507 ბაიტი / ირიბი IPv6 - 65487 ბაიტი (`gso_max_seg` მხედველის ჩავარდნის ან დაქვეითების შემდეგ 1-ის დაბრუნების შემთხვევაში); ბირთვში `UDP_SEGMENT`-ის მხარდაჭერის არარსებობას ან ზღვრის დარღვევის ცდუნდისას ავტომატურად იყოფა ან `sendmmsg` ტრაექტორიაზე გადის.

### Unix დომენის სოკეტები

საჭიროა `uds` მახასიათებლის ჩართვა.

- `LinuxDriver` რეალიზებს `UdsDriver`-ს, მისაწვდომია `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` და `uds_shutdown`; მხარდაჭერს ტრაექტორიისა და აბსტრაქტული ნაზვალური სივრცის სოკეტებს.

### ფაილის ოპერაციები და ნულოვანი კოპიის გაგზავნა

- `fs` ფუნქციონალის გახსნის შემდეგ ექსპორტირდება `LinuxFile` (`raw_fd` და `AsRawFd`); `LinuxDriver` ახორციელებს `FsDriver`-ს და მოწოდებს `direct_supported` დაკვლევას, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` და `SyncMode::Barrier` `IORING_FSYNC_DATASYNC`-ის გავლით), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ნაგულისხმევი `file_drop`, ასევე `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `fs` და `tcp`-ის ერთდროული ჩართვისას, `LinuxDriver` რეალიზებს `SendFileDriver::send_file_raw`-ს; კერში იქაჭება წყვილი მილწმიმები და `splice`-ით ასინქრონულად იტანს ფაილის რუხს ნაკადულ სოკეტში.

### არა-Linux ჯვარედინი კომპილაცია

არა-Linux მიზნებზე არ სივლულდება დრაივერები, ქსელის და ფაილის ტიპები; მხოლოდ `LinuxError` და `From<LinuxError> for io::Error` რჩება, რაც უზრუნველყოფს ზედა დონის სამუშაო სივრცის ღვაროვანი კომპილაციისა და შემოწმების შესაძლებლობას macOS, Windows და სხვა გარემოებებში.
