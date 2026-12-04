# hio

Ruith asincronach eadar-phlatafaraim, aon theaglais gach niùclais le cuimhne ìosal, air a dhealbhadh gu sònraichte airson ean stòrachais is cur seachad lìonra ioma-shlighe.

Bidh gach niùclais chur-ruith a' cur lùb-tachartain is puil cuimhne prìobhaideach an gnìomh gu neo-eisimeileach, bidh slighean teth a' cur às do thrùpa atamach is farpais ghearrainn, agus nuair a bhriseas an smàl àrd-chomharrachd a-mach, bidh cuimhne fhisigeach saor air a chur air ais don t-siostam obrachaidh gu fèin-ghluasadach.

## Mion-sgrùdadh leasachaidh

Compàdadh tùsail air 11 inneal fìor, a' dèanamh coimeas air an aon inneal ri `tokio`, `smol`, `compio`, `monoio` agus canalan, cuairtearan, agus leabharlannan bhuinn-bhityo de gach seòrsa; a' còmhdach Linux (x86_64, aarch64), macOS agus Windows, le 103 sgeulachd coimeas. Is e ×1.4 am meadhan gheo-matamataigeach air an astar-àrdachadh airson gach sgeulachd (nas àirde na 1 a' ciallachadh gu bheil hio nas luaithe):

| Plataform | Àireamh òsan | Luathachadh mheadhanach geoimeatrach |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Tha prìomhachdan co-chur (×6.6), fuasgladh ainmean dharaind (×4.4), cunntadairean (×3.8), comharran (×3) is gineadh tasgan (×2.6) a' gabhail buais; tha cainnealan, lìon is teagmhadaichean tagraidh air bun-stannard (×1) a ruighinn, ach tha clàr slotan (×0.7) fhathast air an taobh eile. Tha nithe leasachaidh air an clàradh ann an [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Airson geàrr-chunntas roinneil, coimeas rèit gu rèit is mion-fiosrachadh gach inneal, faic an [rapuairt deuchainn](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Prìomh fheartan

- Sgiobadh aon-chridhe: ceann tasgaidh àireamhaireachd chlach 56 bhiot, feansa deiseil stèidhichte 2 KB a' cur an àrd sèine sùbailte tuiteamach, roth-ùine roinneil le mìnap 4 KB, cuimhne cunbhalach aon-chridhe nas lugha na 64 KB, gun stairn àtomach air an t-slighe teth.
- Re-clàim shùbailte duilleagan fiosaigeach: tha clàr stàitean bitmap dà-shreath do mhiòn-dhuilleagan 4 KB ri neoni-dhealbhar `PagedGenSlab` a' cur crìoch as ìsle shlaghdach ginealachd ris gus buail bhuairteil a sheachnadh, is tha linn bhùcraidh duilleag-cheangailte ciad-ìre a' tille cuimhne fiosaigeach gu fèin-ghnìomhach a rèir ìre slith; còmhla ris an crate euslainteach `hio_idle`, air Linux, tha 20,000 ceangla TCP fhalamh a' caitheamh dìreach 15 bhiot gach ceangal air an heap (311.2 KiB de chuimhne heap iomlan, faic [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) is [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Dràibhear saoraidh air gach seata: Tha Linux a' cleachdadh `io_uring` gu dearfadh ann an kernelan ùr-nodha (5.1+) le toirt-kernel air a chumail; air kernelan còrr no ann an cothroman cuingichte, thilleas e gu `epoll` gu fèin-ghluasadach. Faodar a sònrachadh le `RuntimeBuilder::backend` / `Backend` no `HIO_LINUX_BACKEND`, is faodar an cùl fìor a lorg le `Runtime::backend()`; tha macOS a' cur an sàs ìrean-seirbheis nan còraichean mòra is bheaga le comharrachadh bayt-tachartais; tha Windows a' cur a-steach sgrùdadh-beatha null-bhaidh is cearcall-innput/ais-thoirt gun snàithlean. Tha gach seata air a roinn ann am pàigean sònraichte is air an iomairt faobrach.
- Fèin-cheangail seata: aig àm togail, sgrùdadh cùis-ìosal, cunntas CPU cgroup is nodal NUMA ionadail; gu fèin-ghluasadach, atharraich gu feitheamh-sgearran, seachain snàithleanan-criochnachadh-kernel is roinn cearcall-buifearan air an nodal ionadail; tha snàithleanan bacadh a' falbh a-rèir seata (ìre-seirbheis cùil macOS, EcoQoS Windows, cuingeachadh còraichean-innleachd Linux), is faodar `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL` a chur an sàs.
- Mòran cumhachd ceàrnanach: bun-ùrlar lìonra, cur seachad sreathach, pacaidhean dàta, seòladairean roinneil-àite, leughadh/sgrìobhadh faidhle, fuasgladh ainm-loidhne, cur seachad crioptaichte is iarrtasan hipeartheacs, gach tè air a dèanta ceàrnanach bho a chèile, feartan a' toirt a-steach air feum, fo chosgais co-dhàimh gun mhoduil nach eil air a chur an gnìomh.
- Leasa dhreach glan: stac iomlan stèidhichte air leasa dhreach is modh gun-choipe uinneag stiùirichte, bidh sreathan crioptaichte a' cleachdadh crioptachadh/fosgladh anns an àite gun dà phuilleag-bhàffair le taic airson falamhachadh niùclas, bidh ean iarrtasan a' cleachdadh iuchraichean làraich a-staigh is scan bheactair leud-facail.

## Structar pacaid sèitheamhach

Tha 33 balla obrachaidh aig an phròiseact: 30 crate cridhe air an roinn thairis air seachd buidhnean — conract, bonnach, bunait POSIX, cùlaib, planaigeadh, raon, is aghaidh — còmhla ri seata mheacaidh eadar-ruidim `hio_bench`, bun-lìon coimeas cuimhne fhalamh euslainteach `hio_bench_mem`, agus paca freagarrachaidh Ctrl+C `hio_ctrl_c`.

1. Ìre-chonainn: `hio_trait` (prothaid briseadh-buifearan, toposgaidh luing, cuairt-eadar-còraich is comasan dràibhraidh onarach).
2. Ìre-bunais: `hio_slab` (sreap-ionnsaigheach is clàr-slota micro-page), `hio_buf` (briseadh-phointear cruaidh, buifearan gearraidh neo-ath-mhaidhnic, còig ìre pòla cuimhne is combinadair sruth coitcheann), `hio_queue` (cearall cuimhne-roinnadh eadar-chnamhach gun chlaon, clàr-slota sreath-luach is co-ionannachd feitheamh-aidhir).
3. Seata bon-PXIX: `hio_posix` (cuairt-PXIX a tha còrr aig cùl-thaobh Linux is macOS), `hio_linux_sys` (prìomh-atharrachaidhean siostam a tha còrr aig dà chuairt-thachartais Linux), `hio_fsblock` (innleag fhaidhle blocaichte, a' gineadh stiùiriche faidhle-leasachaidh le `fs_driver_impl!`), `hio_reactor` (innleag deiseil a tha còrr aig dà chuairt-thachartais PXIX, a' gineadh stiùiriche suigheadh-leasachaidh le `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` is `uds_driver_impl!`).
4. Cùl-thaobh: `hio_uring` (ceangal dìreach gun chuingeachan gu cearcall `io_uring`, cuairt-thachartais ioma-shot a' cur `multishot` stàit-mheacainn ann an còrr), `hio_linux` (auto-aiste `io_uring` is `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, cùl-thaobh deuchainn chaos dearbhach cuimhne glan `hio_mock` is cùl-thaobh mionaid `hio_bare`. Tha stiùirichean suigheadh is faidhle aig `hio_epoll` is `hio_mac` air an gineadh le maoch seata bon, dìreach a' cumail na cuairt-thachartais, làimhsean fosgaichte is gairm siostam na platairime.
5. Ìre-sgrìobhaidh: `hio_exec` (cuairt-thachartais aon-choireach is bogsa bacadh lùb-dhealaichte), `hio_sync` (prìomh-chanan co-ionannachaidh stac-innleadach gun dhòigheachd stac), `hio_mesh` (lìonra cluich eadar-choireach ro-mheasgte a rèir feum), `hio_chan` (cluich bacadh is neo-shinkilte gun chlaon).
6. Sreath raon: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` is `hio_req`.
7. Sreath aghaidh: `hio_macro` (proc-macro stèidhichte gu tur air an leabharlann stannardach gun dhìreach) agus aghaidh cruinneachaidh staitigeach àrd-ìre `hio` (is e `hio` ainm a' phaca agus ainm na leabharlann dachaigh; glèidhidh na comharran riarachaidh is ceanglachaidh a-staigh le `#[doc(hidden)]`; chan eil feart `idle-poll` air a chumail ach anns an t-sreath aghaidh seo a-mhàin).
8. Sleas aogaireachd: `hio_ctrl_c` (lann pollaidh `Ctrl+C` os cionn an aodhain, le eisimeil air an fheart `signal` aig `hio`).
9. Seata mheacaidh: `hio_bench` (bun-lìon perfoirmans eadar-ruidim) is `hio_bench_mem` (deallachadh cuimhne ceangla fhalamh ann am pròiseas faoinnte).

## Cleachdadh is Eadar-aghaidh

Airson sgaradh nan tasgaidhean agus leasachadh an structair, faic [issue](https://atomgit.com/net3/hio/tree/main/issue). Is e `hio` ainm a' phacaid fhacadh, agus is e `hio` ainm a' leabhair.

Tha an t-aghaidh a' cur an gnìomh `macro` a-mhàin gu àbhaisteach; feumaidh an eisimpleir aon-chnern gu h-ìosal am feart `req` a chur an gnìomh (a' toirt a-steach gu fèin-mhìnic `tcp`, `dns`, `tls`, `fs`); feumaidh an eisimpleir iomadh-chnern `tcp` a chur an gnìomh.

Eisimpleir ruith aon-niùclais aon-èifeachd:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Cruthaich eòlaiche is dèan iarrtas HTTPS, leugh an corp freagairt gu lèir
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Eadar-aghaidh ùr

Chaidh gnìomhan goireasach stèidhichte air a’ chridhe làithreach a chur ris an fhaçade `hio::tcp`, gun fheum tuilleadh air `NetCore` a chruthachadh le làimh:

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

- `listen` / `listen_reused`: ceanglaidh iad seòladh èisteachd ris a’ chridhe runtime làithreach; cuiridh am fear mu dheireadh ath-chleachdadh seòlaidh an comas.
- `connect`: dèan ceangal ri seòladh àireamhach.
- `connect_host`: dèan ceangal dìreach ri seòladh IP litreachail; thèid ainmean fearainn fhuasgladh le rannsachaidhean A/AAAA eadar-shnaighte agus thèid gach seòladh a chur dhan rèis le tòiseachaidhean air an sgapadh. Cha bhithear a’ call ach earrann bheag de RTT air droch theaghlach no seòladh marbh.
- `hio::dns::current_resolver` / `try_current_resolver`: faigh fuasglaiche a’ chridhe làithrich a tha ionadail dhan t-snàthan.

Chaidh dà eadar-aghaidh ùr a chur ri taobh nam bufaran is nam faidhlichean:

- `hio::buf::ReadRentExt::append(buf)`: leugh gu dìreach dhan chomas a tha air fhàgail ann an `Vec` agus leudaich an fhaid aige; till `Ok(0)` nuair a bhios an comas saor neoni, gun riarachaidhean eadar-mheadhanach sam bith.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: tha sgrìobhaidhean a-rèir suidheachaidh a-nis a’ cleachdadh glacadair co-roinnte; cuiridh am backend a-steach iad aig an offset a tha air a thoirt seachad gu soilleir, agus faodaidh grunn sgrìobhaidhean air raointean nach eil a’ dol thar a chèile a bhith air an rathad aig an aon àm.

Airson pòlaidh `Ctrl+C` / `SIGTERM`, faic an crate neo-eisimeileach [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

Eisimpleir faighneachd chumharrach ioma-niùclais (gun chosgais sreabhaidh eadar-niùclais):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Ceangail is ath-chleachd seòladh a' nasgaidh
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Gabhail tron bhonn làimh-sgrìobhte, an uair sgrìobh air ais gun chopa mar a bha e
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
