# hio

Rhedfa amhos ardduol sy'n un ffaith ar y craidd, amres isel, wedi'i dylunio ar gyfer rhwyddi storio a thransmisiwn rhwydwaith llwybr aml.

Mae pob craidd gweithredu yn rhedeg cylch digwyddiadau a phwmp amres preifat yn annibynnol, mae'r llwybr poeth yn dileu gweithrediadau atomig a gwrthdaro clwydau, ac yn awtomatig yn dychwelyd amres ffisigol wag i'r system weithredol ar ôl i donnau cydamserol uchel foddi.

## Adnabod Perfformiad

11 dyfais go wedi'u codi'n brodorol, wedi'u cymhariaf ar yr un ddynais gyda `tokio`, `smol`, `compio`, `monoio` a llyfrgelloedd sianelau, cerddedion a bwyfferi bythyn amrywiol, gan gynnwys Linux (x86_64, aarch64), macOS a Windows, gydag 103 senario gymharadwy i gyd. Mae cyfartaledd geofedrig cyflymiad ar draws yr holl senarios yn ×1.4 (mae gwerth uwch na 1 yn golygu bod hio yn gyflymach):

| Platfform | Nifer y peiriannau | Cymedr geometrig y gymhareb cyflymu |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Primitiveau cydweddu (×6.6), datrys enwau meysydd (×4.4), amserwyr (×3.8), signaliau (×3) a deillio tasgau (×2.6) yn arwain; sianeli, rwydwaith a chleient ceisiadau wedi cyrraedd y llinell sylfaen (×1); dim ond y dabl slotoedd (×0.7) yn dal i fod yn ôl; recordir eitemau gwelliant yn [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Gweler crynodeb dosbarthiol, cymhariaeth scen wrth scen a manylion peiriant wrth feiriant yn [adroddiad prawf](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Nodweddion craidd

- Uned-dalchadu sengl: pen tasg gyda chyfrif golygiad 56 beit, cylch parod sefydlog 2 KB gyda rhestr gollwng ymddisgynol, olwyn amser haenog 4 KB â map bitiau, atgof presennol uned-dalchadu is na 64 KB, llwybr poeth heb unrhyw gorchymyn atomig.
- Adferiad hylifol tudau ffisegol: dewislen slotau map bit dwbl-haen tudau micro 4 KB, gyda `PagedGenSlab` gwahanydd sero a therfyn isaf genhedigaeth monotoneg i atal canfod gwall; poel pfffr pump lefel wedi'u hymalio i dudau, yn dychwelyd cynhes ffisegol yn awtomatig yn ôl marc dŵr llithro; gyda'r crate annibynnol `hio_idle`, ar Linux, defnydd cynhes fesul cysylltiad TCP gwag yw dim ond 15 beit (311.2 KiB o gynhes gyfannol, gwelwch [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) a [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Gyrrwr brodorol ar bob platfform: mae Linux, ar gnewyllyn modern (5.1+), yn defnyddio `io_uring` yn ddiofyn ac yn cadw dadlwytho cnewyllyn; ar gnewyllyn hŷn neu mewn cynwysyddion cyfyngedig mae'n cwympo'n ôl yn awtomatig i `epoll`, gellir ei nodi gyda `RuntimeBuilder::backend` / `Backend` neu `HIO_LINUX_BACKEND`, ac ymholir am y gwir gefnyn trwy `Runtime::backend()`; mae macOS yn addasu lefelau gwasanaeth craidd mawr/bach ac awgrymiadau beit digwyddiad; mae Windows yn cyfuno profi byw beit-sero â chylchfa mewnbwn/allbwn heb edafau. Mae pob platfform yn cael ei becynnu ar wahân ac yn ei gwblhau ar wahân.
- Tiwneiddio ymaddasol i'r platfform: yn ystod y gwaith adeiladu, canfyddir pŵer isel, cwota CPU cgroup a nodau lleol NUMA, a newidir yn awtomatig i aros am dorcyr, osgoi edafau arolygu cnewyllyn, a dosrannu ciwiau cylch ar nodau lleol; mae edafau blocio yn diraddio yn ôl platfform (lefel gwasanaeth cefndir macOS, EcoQoS Windows, cyfyngu Linux i set o gnewyll effeithlonrwydd ynni), gellir eu golysgu gyda `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Torriadau cydraddol gallu: sylfaen rhwydwaith, trosglwyddiad strffnol, datagramau, cysylltiadau dolen lleol, darllen/ysgrifennu ffeiliau, datrys enwau parth, trosglwyddiad amgueddig a chais hyp-testun yn bwerus gennw, nodweddion yn gallu eu gweithgynu ar ofyniad, dim cost cyfuno ar gyfer modwledd heb eu gweithgynu.
- Gwrandal perthynas pur: yr haen cyfan yn seiliedig ar fodel gwrandal perthynas a phwmp bfffrud gweithredol sero, mae strffnau amgueddig yn defnyddio amgueddu/dad-amgueddu mewn lle heb bfffrud dwbl ac yn cefnogi gollwng craidd, mae peiriant cais yn defnyddio allweddion safle mewn-llinell a sganio fector lled-geir.

## Cynllun pecynnau haenog

Mae'r prosiect yn cynnwys 33 aelod gweithgarter: 30 crate craidd wedi'u rhannu'n saith grŵp (cymeriad, sylfaen, sylfaen POSIX, cefndr, cyfathrebu, maes a ffasiwn), yn ogystal â set adolygu cross-runtime `hio_bench`, sylfaen cymhariaeth cynhes wag annibynnol `hio_bench_mem` a phacyn cyfaddasu Ctrl+C `hio_ctrl_c`.

1. Haen cytundeb: `hio_trait` (protocol dadansoddi byffer, topoleg caledwedd, deffroad traws-graidd a nodweddion gyrrwr orthogonal).
2. Haen sylfaen: `hio_slab` (rhestr gysylltiedig ymwthiol a thabl slot microdudalen), `hio_buf` (dadansoddi pwyntydd noeth, byffer toriad annatomaidd, pŵl cof pum lefel a chyfuniadau ffrwd cyffredinol), `hio_queue` (cylch cof a rannir heb glo traws-broses, tabl slot clo dilyniant a chysoni aros ar gyfeiriad).
3. Haen seilwaith POSIX: `hio_posix` (amlen POSIX a rennir gan gefnfeydd Linux a macOS), `hio_linux_sys` (primitifau system a rennir gan y ddwy ddolen ddigwyddiadau Linux), `hio_fsblock` (peiriant ffeiliau sy'n blocio, sy'n defnyddio `fs_driver_impl!` i gynhyrchu anfon ymlaen ar gyfer gyrrwyr ffeiliau), `hio_reactor` (peiriant parodrwydd a rennir gan y ddwy ddolen ddigwyddiadau POSIX, sy'n defnyddio `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` ac `uds_driver_impl!` i gynhyrchu anfon ymlaen ar gyfer gyrrwyr socedi).
4. Haen y cefnfeydd: `hio_uring` (cysylltiad uniongyrchol â'r cylch `io_uring` heb unrhyw amlen, gydag aroswyr aml-shot yn rhannu peiriant cyflwr `multishot`), `hio_linux` (addasu awtomatig rhwng `io_uring` ac `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, cefn pen profi anrhefn pendant yn y cof yn unig `hio_mock` a chefn pen metel noeth `hio_bare`. Cynhyrchir gyrrwyr socedi a ffeiliau `hio_epoll` a `hio_mac` gan facros yr haen sylfaen, ac ni chadwir ond y dolenni digwyddiadau, y handlenni cyhoeddus a galwadau system y platfform.
5. Haen amserlennu: `hio_exec` (dolen ddigwyddiad un-graidd a phŵl blocio sy'n cychwyn yn ddiog), `hio_sync` (cynsailfoned cysoni â chofnod mewnlin ar y pentwr heb ddynamu ar y pentwr), `hio_mesh` (grid sianeli traws-graidd a ddyrennir yn ddiog yn ôl y galw), `hio_chan` (sianeli blocio ac async heb glo).
6. Haen y maes: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` a `hio_req`.
7. Haen y ffasiwn: `hio_macro` (macrod proses safonol pur, dim dibyniaeth) a ffasiwn casglu statig top-lefel `hio` (enw'r pacyn ac enw'r llyfrgell yw `hio` ddwywaith; symbolau addasu a gwylio mewnol wedi'u cymryd â `#[doc(hidden)]`; a nodwedd `idle-poll` dim ond yn cadw yn y haen ffasiwn hon).
8. Haen addasydd: `hio_ctrl_c` (latch polio `Ctrl+C` uwchben y ffasâd, yn dibynnu ar nodwedd `signal` `hio`).
9. Set adolygu: `hio_bench` (sylfaen gweithredu cross-runtime) a `hio_bench_mem` (tystiolaeth cynhes cysylltiadau gwag mewn broses ynysedig).

## Defnydd a rhyngwyneb

Rhannu tasgau a esblygiad y golyddfa: gweler [issue](https://atomgit.com/net3/hio/tree/main/issue). Mae enw pecyn Menmianbao yn `hio`, ac mae enw'r llyfrgell yn `hio`.

Mae'r fasad yn galluogloi dim ond `macro` yn ddiofyn; mae'r enghraifft un craidd isod yn angenrhaid i `req` arall (yn cyflwyno'n awtomatig `tcp`, `dns`, `tls`, `fs`); mae'r enghraifft lluosog craidd yn angenrhaid i `tcp`.

Enghraiftr rhedeg eithaf syml craidd sengl:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Creu cleient ac anfon cais HTTPS, darllen y corff ateb cyflawn
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Ychwanegu Rhyngwyneb

Mae ffasad `hio::tcp` bellach yn cynnwys swyddogaethau hwylus sy'n defnyddio'r craidd cyfredol, gan osgoi'r angen i greu `NetCore` â llaw:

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

- `listen` / `listen_reused`: yn rhwymo cyfeiriad gwrando ar graidd yr amser rhedeg cyfredol; mae'r olaf yn galluogi ailddefnyddio cyfeiriadau.
- `connect`: yn cysylltu â chyfeiriad rhifol.
- `connect_host`: yn cysylltu'n uniongyrchol â literolau IP; mae enwau parth yn cael eu datrys gydag ymholiadau A/AAAA rhyngblethig ac mae'r cyfeiriadau yn cael eu rasio gydag amseroedd cychwyn wedi'u gwasgarnu; mae teulu cyfeiriadau diffygiol neu gyfeiriad marw ond yn costio ffracsiwn bach o un RTT.
- `hio::dns::current_resolver` / `try_current_resolver`: yn adfer datryswyd lleol yr edafedd ar gyfer y craidd cyfredol.

Ychwanegwyd dau ryngwyneb newydd ar yr ochr byffro a ffeiliau:

- `hio::buf::ReadRentExt::append(buf)`: yn darllen yn uniongyrchol i gapasiti gweddilliol y `Vec` ac yn ymestyn ei hyd; pan fo'r capasiti sbâr yn sero, mae'n dychwelyd `Ok(0)`, heb unrhyw ddyraniadau canolradd.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: mae ysgrifennu safleol bellach yn defnyddio derbynnydd a rennir; mae'r ôl-ben yn cyflwyno gydag offset penodol, a gall ysgrifenniadau i sawl ystod anorgyffwrdd fod ar y gweill ar yr un pryd.

Gweler y crate annibynnol [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) am fanylion pwylio `Ctrl+C` / `SIGTERM`.

Enghraiftr strwyngwyliad cymesur craidd lluosog (dim cost dorym craidd am dorym):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Rhwymo ac ailddefnyddio cyfeiriad gwrando
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Derbyn drwy ffenestr gofrestru, yna ysgrifennu'n ôl ar y cyfaint heb gopi
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
