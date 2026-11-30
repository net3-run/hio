# hio

პლატფორმოუფრო, ბირთვის ერთ-ძაბრტყეული, დაბალმეხსიერის ასინქრონული რუნტაიმ, რომელიც სპეციალურად შექმნილია სტოქარაჟის ძრავებისა და მრავალმარშრუტიანი ქსელური ტრანსფერისთვის.

ყოველი შესრულების ბირთვი ავტონომიურად სწრაფავს საკუთარ მოვლენების ციკლსა და მეხსიერის აკვარას; აქტიურ მარშრუტზე ატომური ოპერაციები და დაბრკალებების კონკურენცია გამორიცხულია, ხოლო მაღალკონკურენტული ნაკადის შემდეგ თავისუფალი ფიზიკური მეხსიერა ავტომატურად ბრუნდება ოპერაციულ სისტემაში.

## მთავარი მახასიათებლები

- ერთცილიანი გან调: 56 ბაიტიანი გადახრილი სმენტიანი დავალების სათაური, 2 კბ ფიქსირებული მზადყოფნის ბორტი ჩანგრეული გადასვლიანი დასკვნითი ჯაჭვთან, 4 კბ ბიტური რუკის სტრატული დროის ქარი; ერთცილიანი მუდმივი მეხსიერება 64 კბ-ზე ნაკლებია, ცხელ ხედზე ნული ატომური ინსტრუქცია.
- ფიზიკური გვერდის ელასტიკური აღდგენა: 4 KB მიკროგვერდის ორენრიანი ბიტმაპიანი ღიობის ცხრილი, რომელიც მონოტონური თაობის ქვედა ზღვართან ერთად არასწორი მატვრისგან იხსნება, ხუთსტეპიანი გვერდზე მორგებული ბაფერის აკვაზრები მოძრაო წყალით ფიზიკურ მეხსიერას ავტომატურად ბრუნავს; ასი ათასი თავისუფალი კავშირის ღია მდგომარეობის მეხსიერა 13 MB-ზე ნაკლებია.
- ნატივეული ყველა პლატფორმის driver: Linux თანამედროვე კერნელებში (5.1+) ნაგულისხმევად იყენებს `io_uring`-ს და ინარჩუნებს kernel offload-ს, ძველ კერნელებში ან შეზღუდულ კონტეინერებში კი ავტომატურად უკან უბრუნდება `epoll`-ზე; მითითება შესაძლოა `RuntimeBuilder::backend` / `Backend` ან `HIO_LINUX_BACKEND`-ით, ხოლო ფაქტური ბექენდის დასადასტურებლად — `Runtime::backend()`-ით; macOS-ში მორგებულია big.LITTLE core-ების service level-სა და event byte hints-ზე; Windows-ში გააერთიანებულია zero-byte liveness probe და threadless I/O rings. ყველა პლატფორმა ცალ-ცალკე პაკეტებადაა დაყოფილი და იზოლირებით კომპილდება.
- პლატფორმისადაპტაციური მორგება: კომპილაციისას ავტომატურად იკვლევა low-power რეჟიმს, cgroup CPU quota-სა და NUMA ლოკალურ ნოდას; ავტომატურად გადართვის interrupt-based waiting-ზე, kernel polling threads-ის თავიდან იკვალის და ლოკალურ ნოდაზე ring queues-ს განათავსებს; blocking threads პლატფორმის მიხედვით degrade-დ (macOS-ში background service level, Windows-ში EcoQoS, Linux-ში energy-efficient core set-ზე შეზღუდვა); გადაფარვა შესაძლოა `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`-ით.
- ურთიერთობრივი უნარების დნაწილება: ქსელური საფუძვლა, სტრიალური ტრანსფერი, დაგრამები, ლოკალური დომენის სოკეტები, ფაილების წაკითხვა და ჩაწერა, დომენის წყვეტა, დაშიფრული გადაცემა და ჰიპერტექსტური მოთხოვნები ერთმანეთისგან ჩამოშლილია; მახასიათებლები საჭიროებისამებრ იწევა, ჩავშვებული მოდულები ნულოვანი კომპილაციის ხარჯით მუშაობს.
- სრული მფლობელობის სესია: მთელი სტეკი მფლობელობის სესიისა და მართული ფანჯრის ნულოვანი ასლების მოდელზეა აწყობილი, დაშიფრული სტრიალები ორბაფერის გარეშე ადგილზე დაშიფრვა-ამშიფრვას იყენებს და ბირთვისგან გადატვირთვას მხარდაჭერს, მოთხოვნების ძრავი ინლაინური საიტის კოდებსა და სიტის ფართის ვექტორულ გაშვებას იყენებს.

## შესრულების შეფასება

`tokio`, `smol`, `compio`, `monoio`-სთან და სხვადასხვა არხის, სიშუბტის, ბაიტური ბუფერის ბიბლიოთეკასთან ერთსა და იმავე 11 რეალურ მანქანაზე შედარებით; ფარავს Linux-ს (x86_64, aarch64), macOS-სა და Windows-ს — სულ 100 შედარებად სცენარი.

უკეთესი კონკურენტის მიმართ გეომეტრიული საშუალო გასწრაფების მაჩვენებელი (1-ზე მეტი ნიშნავს, რომ hio სწრაფია):

| პლატფორმა | მასპინძლების რაოდენობა | გასწრაფება |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

სინქრონიზაციის პრაიმერები, DNS-ის განსახსენება, სიგნალები, ტაიმერები და დავალების სქევეტი მნიშვნელოვნად წინააღმდეგობრივია; ქსელის მცირე პაკეტების ექო და სლოტების ცხრილი კვლავ ჩამოუვარდება — სხვაობა და გაუმჯობსებლები [issue](https://atomgit.com/net3/hio/tree/main/issue/todo)-შია. კატეგორიული სრულად, სცენარობრივი შედარება და მანქანასპეციფიკური დეტალები [შეფასების რაპორტში](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md) ხაზივს.

## მრავალსიბრტყეა პაკეტური სტრუქტურა

პროექტი შეიცავს 31 workspace წევრს: ექვსი საფენი და POSIX საბაზისო საფენი ერთად შეადგენს 30 ბირთვულ crate-ს, დამატებით კი cross-runtime evaluation suite-ია `hio_bench`.

1. კონტრაქტის საფენი: `hio_trait` (buffer decomposition protocol, hardware topology, cross-core wakeup და orthogonal driver traits).
2. საბაზისო საფენი: `hio_slab` (intrusive linked list და micro page slot table), `hio_buf` (raw pointer decomposition, non-atomic slice buffers, five-tier memory pool და generic stream combinators), `hio_queue` (cross-process lock-free shared memory ring, sequence lock slot table და address wait synchronization).
3. POSIX საბაზისო საფენი: `hio_posix` (POSIX wrapper, რომელსაც Linux და macOS ბექენდები საერთოა), `hio_linux_sys` (system primitives, რომლებსაც ორი Linux event loop საერთოა), `hio_fsblock` (blocking file engine), `hio_reactor` (ready engine, რომელსაც ორი POSIX event loop საერთოა).
4. ბექენდის საფენი: `hio_uring` (zero-wrapper, უშუალოდ `io_uring` ring-ზე), `hio_linux` (`io_uring` და `epoll` ავტომატური ადაპტაცია), `hio_epoll`, `hio_mac`, `hio_win`, pure-memory deterministic chaos test backend `hio_mock` და bare-metal backend `hio_bare`.
5. სქედულერის საფენი: `hio_exec` (single-core event loop და lazy-start blocking pool), `hio_sync` (stack inline, zero-heap-allocation synchronization primitives), `hio_mesh` (on-demand lazy allocation cross-core channel mesh), `hio_chan` (blocking და async lock-free channels).
6. დომენის საფენი: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` და `hio_req`.
7. facade საფენი: `hio_macro` (pure stdlib, zero-dependency procedural macros) და top-level static assembly facade `hio`.
8. შეფასების სუიტი: `hio_bench` (cross-runtime benchmarks).

## გამოყენება და ინტერფეისი

დავალების დაშლა და არქიტექტურის ევოლუცია [issue](https://atomgit.com/net3/hio/tree/main/issue)-ში ხაზივს. კარის პაკეტის სახელია `hio_runtime`, ბიბლიოთეკის სახელია `hio`.

ფასადი ნაგულისხმევად მხოლოდ `macro`-ს რთავს; ქვემოთ მოყვანილ ერთბირთვიან მაგალითს `req` მახასიათებლის ჩართვა სჭირდება (იმპლიციტურად მოაქვს `tcp`, `dns`, `tls`, `fs`), მრავალბირთვიან მაგალითს კი — `tcp`-ის ჩართვა.

ერთი ბირთვის მინიმალური გაშვების მაგალითი:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // კლიენტის შექმნა და HTTPS მოთხოვნის გაგზავნა, პასუხის სრული სხეულის წაკითხვა
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

მრავალბირთვიანი სიმეტრიული მონიტორინგის მაგალითი (ბირთვთაშორისი რიგის ნულოვანი ხარჯით):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // მოსმენის მისამართის მიბმა და ხელახალი გამოყენება
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // მართული ფანჯრით მიღება, შემდეგ ნულოვანი კოპირებით უცვლელად უკან ჩაწერა
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
