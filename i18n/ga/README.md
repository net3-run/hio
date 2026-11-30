# hio

Rénit asionach trasphláta, íseal-imheánach, le léaránt amháin in aghaidh an nuaicéil, a dearadh go sonrach don inneall stórála agus do iompar iolraisteach ar an líonra.

Gníomhaíonn gach núicéal rith go neamhspleách a lúib ghéartha phríobháideach agus a phull íon; scriostar oibríochtaí adamhacha agus comhphlé glais ar na cosáin te, agus máirítear cuimhne fhísiciúil saor don chóras oibriúcháin go huathoibríoch nuair a fhágann creig na comhghabhála airde.

## Príomhghnéithe

- Sceidealú aonchroí: ceanntásc tasc 56 beart le comhaireamh claonta, fáinne réidh sheasta 2 KB in éineacht le liosta nasctha ionrach do róshreabhadh, agus roth ama ordlathach 4 KB bunaithe ar mhapa giotán; cuimhne chónaitheach in aghaidh an chroí faoi 64 KB, gan aon treoracha adamhacha ar an chonair the.
- Athghabháil ghníomhach leathanach fisiciúil: tábla bolgán le leabhar bit dúbailte do leathanacha beaga 4 KB in éineacht le teorainn íocht gnéine monatóineach chun buartha mícheart a sheachaint; pull cúrscaigh cúig-ghrád le comhcheangal leathanach a mháireann cuimhne fhísiciúil go huathoibríoch de réir leibhéil ghluaiseacha; níos lú ná 13 MB cuimhne stáit úsáideora do cheanglaí saor 100,000.
- Tuarthóirí réamhshocraithe trasplatfoirm: úsáideann Linux `io_uring` go réamhshocraithe i gcarnáin nua-aimseartha (5.1+) agus coinníonn sé dí-uchtaíocht chearnach; téann sé ar ais go huathoibríoch go `epoll` i gcarnáin shanna nó i gcomhriainneacha teoranta; is féidir an cúlra a shainiú le `RuntimeBuilder::backend` / `Backend` nó `HIO_LINUX_BACKEND`, agus é a cheistiú le `Runtime::backend()` chun an cúlra fíor a aithint; oiriúnaíonn macOS do leibhéil sheirbhíse na nGCA mhóra/bheaga agus do leideanna bít tharlóide; cuimsíonn Windows tástáil bheo nialas-bít agus fáinní I/O gan snáithíní. Déanann gach platfoirm comhpháirteacht neamhspleách agus comhéagar aonair.
- Uathoiriúint de réir platfoirm: ag an gcineáil, aithníonn sé deargaíocht íseal, cuótaí CPU cgroup, agus nódanna NUMA áitiúla; athraíonn sé go huathoibríoch chun fanacht ar ghearrtha a úsáid, seachnaíonn sé snáithíní cearnach a throid agus aluaíonn sé fáinní cuimhne ar an nód áitiúil; aluaíonn sé na snáithíní gafa de réir platfoirm (leibhéal seirbhíse cúl ar macOS, EcoQoS ar Windows, srianta ar an ngrúpa éifeachtaí fuinnimh ar Linux); is féidir iad a dhéanamh de le `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Sliogání inbhéartaithe cumaisce: bunbhonn an líonra, iompar sruthach, pacáistí, soicéid an fhorais áitiúil, léamh/scribhadh comhad, réiteach ainmneacha, iompar criptiúcháin agus iarraidh hiperteacs scartha óna chéile; gnóthú gnéithe de réir éigeandála, nialas costais tógála do mhódúla neamhghnóthaithe.
- Iasachd úinéireachta glan: bunaithe ar an stuic iomlán ar mhodhaill iasachta úinéireachta agus seandach díobháilte gan cóipeáil; úsáideann an sruth criptiúcháin chriptiú/dí-chriptiú in-áit gan dáthull agus tacaíonn le dí-uchtú núicéil; úsáideann an innéall iarraidh eochracha áite inniu agus scanadh veictear fancháith.

## Measúnú feidhmíochta

Rinneadh comparáid ar an meaisín céanna le `tokio`, `smol`, `compio`, `monoio` agus le leabharlanna éagsúla cainéal, scuaine agus maolán beart ar 11 meaisín fisiceach, ag clúdach Linux (x86_64, aarch64), macOS agus Windows, le 100 cás inchomparáide san iomlán.

Meán geoiméadrach an chóimheasa bhrostaithe i gcomparáid leis an iomaitheoir is fearr (ciallaíonn luach níos mó ná 1 go bhfuil hio níos tapúla):

| Ardán | Líon na n-óstach | Cóimheas brostaithe |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Tá buntáiste soiléir againn i bprimitíbhí sioncronaithe, i réiteach ainmneacha fearainn, i gcomharthaí, in amadóirí agus i gcruthú tascanna; táimid fós chun deiridh i macalla beagphacáistí líonra agus sa tábla sliotán. Tá na difríochtaí agus na mír feabhsúcháin taifeadta sa [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Tá achoimre de réir catagóirí, comparáidí in aghaidh an cháis agus mionsonraí in aghaidh an mheaisín sa [tuarascáil mheastóireachta](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Struchtúr scagtha phacáiste

Cuimsíonn an tionscadal 31 ball oibreacháin: 30 crate lárnúil trasna na sé chuid agus an bhunscéal POSIX, in éineacht le suíte meáchain idir-rithiúnach `hio_bench`.

1. Sraith chonradh: `hio_trait` (prótacal mionaithe bunachraí, toipeolaíocht an bhuidnéir, éirí as codladh idirghaird agus tréithe tuarthóirí dronadhach).
2. Sraith bhonn: `hio_slab` (slisíní isteachtacha agus táblaí cluaisíní mearbhéin), `hio_buf` (mionú comhadán gáire, bunachraí sliseadh neamhathraitheacha, cúig leibhéal pobail chuimhne agus comhéifeachtaí sreabh coitianta), `hio_queue` (fáinní cuimhne roinnte gan chlúin idirphróiseach, táblaí cluaisíní seicheamhchlúin agus sioncronú fanada ar theagaird).
3. Sraith bhunscéal POSIX: `hio_posix` (an chomhghabháil POSIX a roinntonn na cúlra Linux agus macOS), `hio_linux_sys` (príomhghnéithe córais a roinntonn an dá lúib tharlóide Linux), `hio_fsblock` (inneall comhad gafa), `hio_reactor` (inneall réiteachta a roinntonn an dá lúib tharlóide POSIX).
4. Sraith chúlra: `hio_uring` (ceangal díreach gan chlúin le fáinní `io_uring`), `hio_linux` (uathoiriúint idir `io_uring` agus `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, cúlra tástála dronnach uathúil ar chumhne íon `hio_mock` agus cúlra ábhair gháire `hio_bare`.
5. Sraith shcaideála: `hio_exec` (lúib tharlóide amháin ghaire agus pobal gafa le tosú mall), `hio_sync` (príomhghnéithe sioncronaithe isteachtacha gan aon alúchán cú), `hio_mesh` (gréasán cainéal idirghaird le halúchán ar an ábhar), `hio_chan` (cainéil gafa agus asionnach gan chlúin).
6. Sraith réimse: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` agus `hio_req`.
7. Sraith aghaidhe: `hio_macro` (maircraicseal próisis gan aon spleáchas ar an leabharlann ghinearálta) agus aghaidh chomhdháilte staitseach barr `hio`.
8. Suíte meáchain: `hio_bench` (meáchain idir-rithiúnacha).

## Úsáid agus eangair

Féach [issue](https://atomgit.com/net3/hio/tree/main/issue) le haghaidh miondealú na dtascanna agus éabhlóid na hailtireachta. Is é `hio_runtime` ainm phacáiste an chrsata facáide, agus is é `hio` ainm na leabharlainne.

Ní chumasaíonn an façád ach `macro` de réir réamhshocraithe; teastaíonn gné `req` ón sampla aonchroí thíos (tagann `tcp`, `dns`, `tls` agus `fs` isteach go hintuigthe léi), agus teastaíonn `tcp` ón sampla ilchroí.

Sampla rith íonchúnta aon-chnúicéil:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Cruthaigh cliant agus cuir iarratas HTTPS ar siúl, agus léigh corp iomlán na freagartha
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

Sampla éisteachta shibléadaigh iol-chnúicéil (nialas costais cuairt trasnúicéil):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Ceangail an seoladh éisteachta agus athúsáid é
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Glac isteach i bhfuinneog bhainistithe é, ansin scríobh ar ais é mar atá sé gan aon chóipeáil
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
