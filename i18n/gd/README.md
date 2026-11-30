# hio

Ruith asincronach eadar-phlatafaraim, aon theaglais gach niùclais le cuimhne ìosal, air a dhealbhadh gu sònraichte airson ean stòrachais is cur seachad lìonra ioma-shlighe.

Bidh gach niùclais chur-ruith a' cur lùb-tachartain is puil cuimhne prìobhaideach an gnìomh gu neo-eisimeileach, bidh slighean teth a' cur às do thrùpa atamach is farpais ghearrainn, agus nuair a bhriseas an smàl àrd-chomharrachd a-mach, bidh cuimhne fhisigeach saor air a chur air ais don t-siostam obrachaidh gu fèin-ghluasadach.

## Prìomh fheartan

- Sgiobadh aon-chridhe: ceann tasgaidh àireamhaireachd chlach 56 bhiot, feansa deiseil stèidhichte 2 KB a' cur an àrd sèine sùbailte tuiteamach, roth-ùine roinneil le mìnap 4 KB, cuimhne cunbhalach aon-chridhe nas lugha na 64 KB, gun stairn àtomach air an t-slighe teth.
- Lùthachadh ath-tharraing duilleagan fhisigeach: clàr slot bitmap dà-shrath duilleag-mhicro 4 KB còmhla ri crìoch-ìosal ginealaich aon-ùdarach gus buillean ceàrr a sheachnadh, bidh puil bhàffair chruinneach duilleag co-ionann còig-ìre a' cur cuimhne fhisigeach air ais a-rèir comas gluasadach gu fèin-ghluasadach, cuimhne stàit-chleachdaiche deich mìle ceangal saor fo 13 MB.
- Dràibhear saoraidh air gach seata: Tha Linux a' cleachdadh `io_uring` gu dearfadh ann an kernelan ùr-nodha (5.1+) le toirt-kernel air a chumail; air kernelan còrr no ann an cothroman cuingichte, thilleas e gu `epoll` gu fèin-ghluasadach. Faodar a sònrachadh le `RuntimeBuilder::backend` / `Backend` no `HIO_LINUX_BACKEND`, is faodar an cùl fìor a lorg le `Runtime::backend()`; tha macOS a' cur an sàs ìrean-seirbheis nan còraichean mòra is bheaga le comharrachadh bayt-tachartais; tha Windows a' cur a-steach sgrùdadh-beatha null-bhaidh is cearcall-innput/ais-thoirt gun snàithlean. Tha gach seata air a roinn ann am pàigean sònraichte is air an iomairt faobrach.
- Fèin-cheangail seata: aig àm togail, sgrùdadh cùis-ìosal, cunntas CPU cgroup is nodal NUMA ionadail; gu fèin-ghluasadach, atharraich gu feitheamh-sgearran, seachain snàithleanan-criochnachadh-kernel is roinn cearcall-buifearan air an nodal ionadail; tha snàithleanan bacadh a' falbh a-rèir seata (ìre-seirbheis cùil macOS, EcoQoS Windows, cuingeachadh còraichean-innleachd Linux), is faodar `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL` a chur an sàs.
- Mòran cumhachd ceàrnanach: bun-ùrlar lìonra, cur seachad sreathach, pacaidhean dàta, seòladairean roinneil-àite, leughadh/sgrìobhadh faidhle, fuasgladh ainm-loidhne, cur seachad crioptaichte is iarrtasan hipeartheacs, gach tè air a dèanta ceàrnanach bho a chèile, feartan a' toirt a-steach air feum, fo chosgais co-dhàimh gun mhoduil nach eil air a chur an gnìomh.
- Leasa dhreach glan: stac iomlan stèidhichte air leasa dhreach is modh gun-choipe uinneag stiùirichte, bidh sreathan crioptaichte a' cleachdadh crioptachadh/fosgladh anns an àite gun dà phuilleag-bhàffair le taic airson falamhachadh niùclas, bidh ean iarrtasan a' cleachdadh iuchraichean làraich a-staigh is scan bheactair leud-facail.

## Mion-sgrùdadh leasachaidh

Coimeasadh air an aon inneal ri `tokio`, `smol`, `compio`, `monoio` agus leabharan eile de chainnleagan, cuairtean, agus bhuaisbhir bhiot air 11 inneal fìor, a' còmhdach Linux (x86_64, aarch64), macOS agus Windows, le 100 suidheachadh coimeasach gu lèir.

Meadhan geoimeadrach luathsachaidh an aghaidh an fharpaisiche as fheàrr (nas àirde na 1 a' ciallachadh gu bheil hio nas luaithe):

| Clàr-innleachd | Àireamh inneal | Luathsachadh |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Tha prìomh-fhaclan co-ùine, mìneachadh ainmean làrach, comharran, mionaidichean agus gineadh tasgaidh nas fheàrr gu mòr; tha freagairt pacaid beag lìonra agus clàr slot fhathast air ais, tha na briseadh agus na puingean leasachaidh air an clàradh ann an [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Faighnich cunntas roinneil, coimeas suidheachadh-gu-suidheachadh agus mion-àireamhan gach inneal sa [rapaid mion-sgrùdaidh](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Structar pacaid sèitheamhach

Tha 31 ball oisean-obrach aig an obair: 30 crate niùclasach a thaobh siath ìrean is an ìre bunasach POSIX, is seata-measaidh eadar-runn `hio_bench`.

1. Ìre-chonainn: `hio_trait` (prothaid briseadh-buifearan, toposgaidh luing, cuairt-eadar-còraich is comasan dràibhraidh onarach).
2. Ìre-bunais: `hio_slab` (sreap-ionnsaigheach is clàr-slota micro-page), `hio_buf` (briseadh-phointear cruaidh, buifearan gearraidh neo-ath-mhaidhnic, còig ìre pòla cuimhne is combinadair sruth coitcheann), `hio_queue` (cearall cuimhne-roinnadh eadar-chnamhach gun chlaon, clàr-slota sreath-luach is co-ionannachd feitheamh-aidhir).
3. Ìre bunasach POSIX: `hio_posix` (cuimseachadh POSIX air a roinn eadar cùlaichean Linux is macOS), `hio_linux_sys` (prìomh-chanan siostaim co-roinnte eadar dà chuairt-thachartais Linux), `hio_fsblock` (inneal-faidhle bacadh), `hio_reactor` (inneal-làidir-deise co-roinnte eadar dà chuairt-thachartais POSIX).
4. Ìre-chùil: `hio_uring` (ceangal dìreach gu cearcall `io_uring` gun chòmhdach), `hio_linux` (cothlamadh fèin-ghluasadach `io_uring` is `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, cùl dràibhraidh dearbhte chaosach ann an cuimhne `hio_mock` is cùl dràibhraidh cruaidh `hio_bare`.
5. Ìre-sgrìobhaidh: `hio_exec` (cuairt-thachartais aon-choireach is bogsa bacadh lùb-dhealaichte), `hio_sync` (prìomh-chanan co-ionannachaidh stac-innleadach gun dhòigheachd stac), `hio_mesh` (lìonra cluich eadar-choireach ro-mheasgte a rèir feum), `hio_chan` (cluich bacadh is neo-shinkilte gun chlaon).
6. Ìre raoinn: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` is `hio_req`.
7. Ìre-bhràis: `hio_macro` (maca-process gun eadar-theachd le stòras coitcheann) is bràis stac-sguirteach stac-taobh `hio`.
8. Seata-measaidh: `hio_bench` (measadh-bun eadar-runn).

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
