# hio

සහ-ප්‍රතිදාන, න්‍යෂ්ටියකට තනි රේඛාවක්, අඩු-මතක අසමාන්‍ය ධාවක — තත්ත්වය යන්ත්‍ර සහ බහු-පුන්‍ය ජාල ආන්ත්‍රිකයන් සඳහා විශේෂයෙන් නිර්මාණය කරන ලද.

ධාවන න්‍යෂ්ටියක් එක් එක් ආන්තරික වේගය-චක්‍රය සහ මතක-කූඩය ස්වාධීනව ධාවනය කරයි; ඉවිදිති මාර්ගය තුළ පරමාණුක ක්‍රියා සහ අවයව-ප්‍රතිවර්තනය ඉවත් කරන අතර, ඉහළ-සමුපත්තීකරණ ශිඛරය අවම වූ පසු ස්වයංක්‍රීයව නිදහස් භෞතික මතකය මූලික ක්‍රමයට ආපසු යවයි.

## කාර්ය සම්පාදන මනිනී

භෞතික යන්ත්‍ර 11 ක් මත ස්වදේශීයව සම්පාදනය කර, `tokio`, `smol`, `compio`, `monoio` සහ විවිධ චැනල්, පෝලිම් හා බයිට්-බෆර් පුස්තකාල සමඟ එම යන්ත්‍රයේම සංසන්දනය කරන ලදී. Linux (x86_64, aarch64), macOS සහ Windows ආවරණය වන අතර, සංසන්දනය කළ හැකි අවස්ථා 103 ක් ඇත. සියලු අවස්ථාවල ජ්‍යාමිතීය මධ්‍යන්‍ය වේග වර්ධන අනුපාතය ×1.4 වේ (1 ට වඩා විශාල අගයක් hio වේගවත් බව දක්වයි):

| ප්ලාට්ෆෝම් | ට්‍රූ ගණන | ජ්‍යාමිතික සාමාන්‍ය ත්වරණ අනුපාතය |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

සමමුහුර්ත මූලික පද්ධති（×6.6）、ඩොමේන් නාම විසඳුම（×4.4）、නියතිකාලක（×3.8）、සංඥා（×3）සහ කාර්ය උප්පත්තිය（×2.6）ඉදිරියෙන් පවතී，සංවාහ、ජාල සහ ඉල්ලීම් අන්තර්ගතාකරු මූලාශ්‍රයට（×1）සමාන වී ඇත，ස්ලොට් ටේබල්（×0.7）පමණක් තවමත් පසුපස පවතී，වඩා හොඳ කාර්ය [issue](https://atomgit.com/net3/hio/tree/main/issue/todo) හි සටහන් කර ඇත。වර්ග අනුව සාරාංශ、දර්ශන එකින් එක සංසන්දනය සහ යන්ත්‍ර අනුව විස්තර [පරීක්ෂණ වාර්තාව](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md) හි බැලිය හැකිය。

## ප්‍රධාන විශේෂතා

- ඒක-නියුක්ලියස් ස්කේජුලිං: 56 බයිට් බයස් කායිටිං ටාස්ක් හිඩ්, 2 KB නියත ඔත්තීකරණ වළ සහ ආක්‍රමණාත්මක අධිකාරී ලිස්ට්, 4 KB බිට්මැප් ස්ථරීකරණ තායිම් වියුල, ඒක-නියුක්ලියස් පිරිනැගූ මතකය 64 KB ට වඩා අඩු, උණුසුම් මාර්ගයේ පරමාණුක අණ ශුන්‍ය.
- භෞතික පිට්ටි නම්‍ය යළි අත්පත්: 4 KB මයික්‍රෝ පිට්ටි ද්වි-ස්තර බිට්මැප් ස්ලොට් මාතෘකාව සහ ශුන්‍ය පෙරවර්තක `PagedGenSlab` ඒකාබද්ධව, ඒකකෝෂී ජන ඉහළ මානයෙන් වැරදුම් ඉලක්ක වළක්වා; පංච-ත්‍රාඩම් පිට්ටි සූජක බෆර් පුස්තකාලය සලිද්‍ය උතුරාමුලය අනුව භෞතික මතකය ස්වයංක්‍රීයව ආපසු ලබාදේ; ස්වාධින crate `hio_idle` සමඟ, Linux මත නිලම් TCP සම්බන්ධතා 20,000 සඳහා සම්බන්ධතාවකට හීප් භාවිතය බයිට් 15 පමණි (මුළු හීප් මතකය 311.2 KiB, විස්තර සඳහා [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) සහ [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) බලන්න).
- නිවාඩු සම්පූර්ණ උපාංග ධාවක: Linux මාතෘ පෙළ 5.1+ හි `io_uring` මූලිකව භාවිතා කරන අතර කේරනල් offload පවත්වා ගනී; පැරණි පෙළ හෝ සීමිත ඛද්‍යවලදී `epoll` ට ස්වයංක්‍රීයව ආපසු පනී; `RuntimeBuilder::backend` / `Backend` හෝ `HIO_LINUX_BACKEND` මගින් නියම කළ හැක, `Runtime::backend()` මගින් ව්‍යාවහාරික backend එක විමසාගත හැක; macOS විශාල/පුඩි න්‍යූලි සේව මට්ටම් සහ ආවකාශික බයිට දැනුම්දීම් සඳහා අනුකූලයි; Windows ශුන්‍ය බයිට සජීවීතාව පරීක්ෂාව සහ ත්‍රෛඩය රහිත I/O වෘත්ත එකතු කරයි. සෑම උපාංගයක්ම ස්වාධීන පැකේජයක් ලෙස වෙන් වී උඩ්‍යාපනය කරයි.
- උපාංග-අඳුරුකූල සුසුම්: ගොඩනැගුමේදී අඩු-බලශක්ති, cgroup CPU භාරකය සහ NUMA ස්ථානීය නෝඩ් අර්ධිකරණය කරයි; ස්වයංක්‍රීයව interrupt-based wait භාවිතා කර, කේරනල් polling ත්‍රෛඩයෙන් ඈත් වී, ring queue ස්ථානීය නෝඩ් වලට ව්‍යාප්ත කරයි; blocking ත්‍රෛඩ උපාංගය අනුව degrade කරයි (macOS පසුබිම් සේව මට්ටම, Windows EcoQoS, Linux ඉරියදු-හිස් න්‍යූලි සමූහයට සීමා); `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL` මගින් ආධාරක කළ හැක.
- සෞඛ්‍ය-ඛණ්ඩ-ඛණ්ඩ: ජාල-මූලික-තලය, ප්‍රවාහ-ප්‍රයුක්තය, දත්ත-පෝපත්, ස්ථානීය-ක්ෂේත්‍ර-සෝකෙට්, ගොඩනැගීම/පිරිමැදීම, දූත-සචිතා-කිරීම, ආරක්ෂිත-ප්‍රයුක්තය සහ HTML-ඉල්ලුම් එකිනෙකින් වෙන්; අවශ්‍යතාවයට අනුව විශේෂතා සක්‍රීය, අක්‍රීය ඒකක ශුන්‍ය සම්පාදන-වියදම.
- ශුද්ධ හිමිකම්-ඉෂ්ටය: සම්පූර්ණ-තලය හිමිකම්-ඉෂ්ටය සහ සුරක්ෂිත-වින්ඩෝ ශුන්‍ය-පිටපත් ආභාසය මත පදනම්; ආරක්ෂිත-ප්‍රවාහ ද්වි-බෆර්-රහිත ස්ථානීය වේදනා/ප්‍රතිවේදනය + න්‍යෂ්ටි-පරිත්‍රාණය සහතික; ඉල්ලුම්-යන්ත්‍රය ඇතුළත් ස්ථාන-පුද්‍යා + වාක්‍ය-පළල දෘශ්‍ය-පරීක්ෂණය.

## තල-පද්ධති පැකේජ-ව්‍යුහය

නිර්මාණය workspace සාල 33කින් සමන්විත වේ: ඉවැරැම, පාදක, POSIX පාදක, පසුපස, සැලසුම්, ප්‍රදේශ සහ මුහුණත යන කල්පූරු 7කට බෙදුණු න්‍යාය crate 30, අතර-runtime ඇස්වැමීම කට්ටය `hio_bench`, ස්වාධින නිලම් මතක සංසන්දන මානකය `hio_bench_mem` සහ Ctrl+C ගැළපුම් පැකේජය `hio_ctrl_c`.

1. ගිවිසුම් ස්ථරය: `hio_trait` (buffer ඛණ්ඩ කිරීම protocol, hardware topology, cross-core wake-up සහ orthogonal driver traits).
2. මූලික ස්ථරය: `hio_slab` (intrusive linked list සහ micro-page slot table), `hio_buf` (raw pointer ඛණ්ඩ කිරීම, non-atomic slice buffer, 5-මට්ටම් memory pool සහ generic stream combinators), `hio_queue` (cross-process lock-free shared memory ring, sequence lock slot table සහ address wait synchronization).
3. POSIX පදනම් ස්ථරය: `hio_posix` (Linux සහ macOS backend සංයෝජනයෙන් බෙදාගන්නා POSIX wrapper), `hio_linux_sys` (Linux event loop දෙකට සමභාවි system primitive), `hio_fsblock` (blocking file engine, `fs_driver_impl!` මගින් file driver forwarding උලුත්සැක), `hio_reactor` (POSIX event loop දෙකට සමභාවි readiness engine, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` සහ `uds_driver_impl!` මගින් socket driver forwarding උලුත්සැක).
4. backend ස්ථරය: `hio_uring` (zero-wrapper direct connection `io_uring` ring, multi-shot waiters `multishot` state machine බෙදාගනිමින්), `hio_linux` (`io_uring` සහ `epoll` auto-adaptation), `hio_epoll`, `hio_mac`, `hio_win`, pure-memory deterministic chaos test backend `hio_mock` සහ bare-metal backend `hio_bare`. `hio_epoll` සහ `hio_mac` socket සහ file drivers පදනම් ස්ථර macro මගින් උලුත්සැක වන අතර, event loops, public handles සහ platform system calls පමණක් ඉතිරි වේ.
5. Scheduling ස්ථරය: `hio_exec` (single-core event loop සහ lazy-start blocking pool), `hio_sync` (stack-inlined zero-heap-allocation synchronization primitives), `hio_mesh` (on-demand lazy-allocated cross-core channel mesh), `hio_chan` (blocking සහ async lock-free channel).
6. ප්‍රදේශ ස්ථරය: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` සහ `hio_req`.
7. මුහුණත ස්ථරය: `hio_macro` (සුද්ධ ස්ථන්දර්භ පුස්තකාල, ශුන්‍ය රිසයුක්තක process macro) සහ මුල්-තලා ස්ථිතික සංයෝජන මුහුණත `hio` (පැකේජ නාමය සහ පුස්තකාල නාමය දෙකම `hio`, අභ්‍යන්තර සකසුම් සහ රඳවන සිංහනාම `#[doc(hidden)]` මගින් වසා ඇත, `idle-poll` විශේෂාංගය මෙම මුහුණත ස්ථරයේ පමණක් සංරක්ෂිතයි).
8. අනුවර්තන ස්තරය: `hio_ctrl_c` (ෆැසඩයට ඉහළින් ඇති `Ctrl+C` පෝලිං ලැචය, `hio` හි `signal` විශේෂාංගය මත රඳා පවතී).
9. ඇස්වැමීම කට්ටය: `hio_bench` (අතර-runtime උර්මාර්ධතා මානක) සහ `hio_bench_mem` (පරිනිෂ්ඪිත process නිලම් සම්බන්ධතා මතක සාධකය).

## භාවිතය සහ අතුරුප්‍රවේෂ

කාර්ය බෙදීම සහ ගෘහ නිර්මාණ පරිණාමය පිළිබඳ විස්තර [issue](https://atomgit.com/net3/hio/tree/main/issue) හි බලන්න. ෆසේඩ් පැකේජයේ පැකේජ නාමය `hio` වන අතර, පුස්තකාල නාමය `hio` වේ.

මුහුණත අභ්‍යන්තරයෙන් `macro` පමණක් උපරිම කරයි; පහත එක-න්‍යෂ්ටි නිදානු සඳහා `req` විශේෂාංගය උපරිම කළ යුතුයි (අභ්‍යන්තරව `tcp`, `dns`, `tls`, `fs` එකතු), බහු-න්‍යෂ්ටි නිදානු සඳහා `tcp` උපරිම කළ යුතුයි.

න්‍යෂ්ටි-ඒකක අල්ප-ධාවන උදාහරණය:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // ග්‍රාහකයෙක් නිර්මාණය කර HTTPS ඉල්ලුමක් කළමනාකරණය කර, සම්පූර්ණ ප්‍රතිචාර ශරීරය කියවයි
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### නව අතුරුමුහුණත

`hio::tcp` facade එකට වත්මන් core එක මත පදනම් වූ පහසු functions එක් කර ඇති බැවින්, `NetCore` අතින් සාදා ගැනීමට අවශ්‍ය නැත:

```rust
#[hio::main]
async fn main() -> std::io::Result<()> {
    let listener = hio::tcp::listen("127.0.0.1:8080")?;
    let stream = hio::tcp::connect_host("example.com", 443).await?;
    // ...
    drop((listener, stream));
    Ok(())
}
```

- `listen` / `listen_reused`: වත්මන් runtime core එකේ සවන්දීමේ ලිපිනයක් බන්ධනය කරයි; දෙවැන්න ලිපින නැවත භාවිතය සක්‍රීය කරයි.
- `connect`: සංඛ්‍යාත්මක ලිපිනයකට සම්බන්ධ වේ.
- `connect_host`: IP වචනාරූප වලට සෘජුවම සම්බන්ධ වේ; වසම් නාම A/AAAA වාර්තා අන්තර්සංයුක්තව විසඳන අතර, සෑම ලිපිනයක් සඳහාම ආරම්භය පියවරෙන් පියවර ප්‍රමාද කරමින් තරඟයක් සිදු කරයි. නුසුදුසු ලිපින පවුලක් හෝ ක්‍රියා විරහිත ලිපිනයක් නිසා අහිමි වන්නේ RTT එකක කුඩා කොටසක් පමණි.
- `hio::dns::current_resolver` / `try_current_resolver`: වත්මන් core එකේ thread-local resolver එක ලබා ගනී.

බෆර සහ ගොනු පැත්තට අතුරුමුහුණත් දෙකක් අලුතින් එක් කර ඇත:

- `hio::buf::ReadRentExt::append(buf)`: `Vec` එකේ ඉතිරි ධාරිතාවට කෙලින්ම කියවා එහි දිග වැඩි කරයි; ඉතිරි ධාරිතාව ශුන්‍ය වූ විට `Ok(0)` ලෙස ආපසු දී, අතරමැද මතක වෙන්කිරීමක් සිදු නොකරයි.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: ස්ථානගත ලිවීම දැන් බෙදාගත් receiver එකක් භාවිත කරයි; backend විසින් පැහැදිලි offset එකක් සහිතව ඉදිරිපත් කරන අතර, එකිනෙක නොඅතික්‍රමණය වන ප්‍රදේශ කිහිපයකට ලිවීම් එකවර ක්‍රියාත්මක විය හැක.

`Ctrl+C` / `SIGTERM` polling සඳහා ස්වතන්ත්‍ර crate [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) එක බලන්න.

බහු-න්‍යෑෂ්ටි සමමිතික-සවන් උදාහරණය (න්‍යෂ්ටි-පරිහීන පෙට්ටි-වියදම ශුන්‍ය):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // ශ්‍රවණ ලිපිපත්‍රය බැඳ ආපසු භාවිතා කරයි
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // පරිපාලිත කවචයකින් ලබා ගනී, පසුව ශුන්‍ය-පිටපත් මුල්-රූපයෙන් ආපසු ලේඛනා කරයි
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
