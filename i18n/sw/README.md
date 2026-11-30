# hio

Muda wa asinkroni wa kumbukumbu ya chini, kiufundi mmoja kwa kila kiufundi, wa mizunguko, ulioandaliwa mahususan kwa injini za uhifadhi na usafirishaji wa mtandao wa njia nyingi.

Kila kiufundi cha utelezi kinazungusha mzunguko wa matukio na poo ya kumbukumbu ya kibinafsi, njia za kasi hutoa operesheni za atomiki na mgogoro wa vidungi, na baada ya wimbi la utaratibu wa juu kupona, hawarudisha kikumbukumbu cha kimwili cha bure kwa mfumo wa operesheni kiotomatiki.

## Sifa za Kuu

- Usiriadisho wa kiini kimoja: kichwa cha kazi chenye hesabu ya upanuzi ya mabaiti 56, mzunguko thabiti wa tayari wa KB 2 pamoja na orodha ya kuongezeka ya kuingiliwa, duara la wakati la taratibu la ramani ya biti ya KB 4, kumbukumbu ya kudumu ya kiini kimoja chini ya KB 64, njia ya moto yenye sifuri ya maagizo ya atomiki.
- Ukusanyaji wa kurududia wa kurasa za kimwili: jedwali la sloti la bitimu la tabaka mbili la kurasa ndogo za KB 4 pamoja na mpaka chini wa kijeraha cha kurudi ili kuzuia mapigano ya usahihi, poo ya bufaa ya kusawazisha kurasa ya ngazi tano inarudisha kikumbukumbu cha kimwili kiotomatiki kwa kiasi cha mawimbi ya kuzunguka, kikumbukumbu cha hali ya mtumiaji cha muunganisho 100,000 za bure chini ya MB 13.
- Drivua ya asili ya vyombo vyote: Linux kwenye kiini cha kisasa (5.1+) hutumia `io_uring` kwa msingi na kuhifadhi offloading ya kiini, kwenye viini vya kale au komba zilizo linganywa hurudi kwenye `epoll` kiotomatiki, inaweza kusababishwa kwa `RuntimeBuilder::backend` / `Backend` au `HIO_LINUX_BACKEND`, na kutathminiwa kwenye `Runtime::backend()`; macOS hufaa kiwango cha huduma ya vichanga vikubwa na vidogo na ishara za baiti za matukio; Windows huchanganya ukaguzi wa haii wa byuri sifuri na mzunguko wa I/O usio na uga. Kila eneo la vyombo lina kura yake ya kujenga tofauti.
- Utaratibu wa kutegemea vyombo: wakati wa ujenzi hutambua nishati ndogo, kodi ya CPU ya cgroup, na nodi ya ndani ya NUMA, husubiri kwa maingizo kiotomatiki, hupinga uga wa kutazama kiini, na kuweka mstari mzunguko kwenye nodi ya ndani; uga wa kukata hupungua kulingana na vyombo (macOS kiwango cha huduma ya nyuma, Windows EcoQoS, Linux ikawa na kikomo kwenye seti ya vichanga vya ufanisi wa nishati), inaweza kubadilishwa kwa `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Vizio vya uwezo vya kutengwa: msingi wa mtandao, usafirishaji wa mtiririko, datagrami, soketi za eneo la ndani, kusoma na kuandika faili, ufafanuzi wa majina ya eneo, usafirishaji wa usiri, na maombi ya haitikineti havijengwa kwenye mwingiliano mmoja, sifa zinawashwa kulingana na mahitaji, sehemu zisizotumika hazina gharama ya kukusanya.
- Kukodisha usawa wa mamlaka: jumla ya stack iliundwa kwenye ukodishaji wa mamlaka na modeli ya kufuta sifuri ya dirisha la uongozi, mtiririko wa usiri hutumia usiri na utupu sifuri wa mahali pale bila bufaa mbili na unakubali kuhamisho wa kiini, injini ya maombi hutumia vitufe vya tovuti vya ndani na utambuzi wa vekta ya upana wa neno.

## Kipimo cha Mwangaliko

Ulinganisho na `tokio`, `smol`, `compio`, `monoio` na maabaza ya matambarare, mizunguko na kumbukumbu ya mabaiti kwenye vifaa halisi 11 vya kufanana, ikiwa na Linux (x86_64, aarch64), macOS na Windows, jumla ya majukuu 100 ya kulinganishwa.

Uwiano wa kasi wa wastani wa kijiometri ukilinganishwa na ushindani bora (zaidi ya 1 inamaanisha hio inakuzwa):

| Jukwaa | Idadi ya vifaa | Uwiano wa kasi |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Nyenzo za ushirikiano, utambuzi wa majina ya tovuti, ishara, takamati za wakati na kutengeneza kazi zinaongoza kwa uwazi; kupinduka kwa pakiti ndogo za mtandao na jadweli ya nafasi bado zikicheka, tofauti na vitu vya kuboresha vimekumbushwa katika [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Muhtasari wa kielelezo, ulinganisho wa kila jukuu na taarifa za kifaa kwa kifaa ziko katika [ripoti ya kipimo](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Muundo wa Tabaka ya Paki

Uhandisi huu unajumuisha wanachama 31 wa eneo la kazi: tabaka sita pamoja na msingi wa POSIX jumla crate 30 za msingi, pamoja na seti ya ukaguzi wa mbinu tofauti `hio_bench`.

1. Tabaka la mikataba: `hio_trait` (protokoli ya kuchanganua buffa, topolojia ya hardware, kufungua vichanga vya nje na sifa za drivua orthogonal).
2. Tabaka la msingi: `hio_slab` (mstari wa kuingilia na jedwali la nafasi za kurasa ndogo), `hio_buf` (kuchanganua pointer ya nje, buffa ya vipande ambavyo si atomiki, mabaka mitano ya kumbukumbu na mchanganyiko wa mizunguko ya kawaida), `hio_queue` (mzunguko wa kumbukumbu ya pamoja bila lock kati ya miradi, jedwali la nafasi za lock ya mfululizo na mwingiliano wa kusubiri anwani).
3. Tabaka la msingi la POSIX: `hio_posix` (kuunganisha POSIX ya pamoja kwa drivua za Linux na macOS), `hio_linux_sys` (mifumo ya msingi ya pamoja kwa mizunguko mbili ya matukio ya Linux), `hio_fsblock` (injini ya faili inayokata), `hio_reactor` (injini ya ukojo ya pamoja kwa mizunguko mbili ya matukio ya POSIX).
4. Tabaka la drivua: `hio_uring` (muungano wa moja kwa moja usio na uzio kwenye mzunguko wa `io_uring`), `hio_linux` (kufaa kiotomatiki kati ya `io_uring` na `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, drivua ya ukaguzi wa chaosi inayotegemea kumbukumbu peke yake `hio_mock` na drivua ya bare-metal `hio_bare`.
5. Tabaka la mpanga: `hio_exec` (mzunguko wa matukio ya kiini kimoja na mazinga ya kukata ya kuanza polepole), `hio_sync` (mifumo ya mwingiliano inayowekwa kwenye stack bila kuweka kwenye heap), `hio_mesh` (mkondo wa mifumo ya nje unaowekwa polepole kwa mahitaji), `hio_chan` (mifumo ya kukata na ya async isiyo na lock).
6. Tabaka la uwandani: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls`, na `hio_req`.
7. Tabaka la njia: `hio_macro` (makro ya mchakato yanayotegemea standard library peke yake bila ughatika) na njia ya mbinu ya kati inayofunga `hio`.
8. Seti ya ukaguzi: `hio_bench` (ukaguzi wa msingi wa mbinu tofauti).

## Matumizi na Kikamilisho

Ugawanyaji wa kazi na mawasiliano ya muundo ziko katika [issue](https://atomgit.com/net3/hio/tree/main/issue). Jina la kejetu la fasadi ni `hio_runtime`, jina la maktaba ni `hio`.

Umbizo la ngozi kwa chaguo-msingi huwezesha `macro` tu; mfano wa kiini kimoja hapasi chini unahitaji kufungua kichocheo `req` (kinakuleta `tcp`, `dns`, `tls`, `fs` kwenye mwingiliano), mfano wa viini vingi unahitaji kufungua kichocheo `tcp`.

Mfano wa kuendesha kwa kiufundi mmoja mdogo zaidi:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Unda mteja fanya ombi la HTTPS, soma nguzo kamili ya jibu
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

Mfano wa kusikiliza usawa wa kiufundi kadhaa (gharama sifuri ya uthangakamuu wa kufikia kiufundi):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Unganisha na rudisha kutumia anwani ya kusikiliza
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Pokea kwenye dirisho la kusimamiwa, kisha andika tena kwa usafirishaji sifuri bila kunakili
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
