# hio

Muda wa asinkroni wa kumbukumbu ya chini, kiufundi mmoja kwa kila kiufundi, wa mizunguko, ulioandaliwa mahususan kwa injini za uhifadhi na usafirishaji wa mtandao wa njia nyingi.

Kila kiufundi cha utelezi kinazungusha mzunguko wa matukio na poo ya kumbukumbu ya kibinafsi, njia za kasi hutoa operesheni za atomiki na mgogoro wa vidungi, na baada ya wimbi la utaratibu wa juu kupona, hawarudisha kikumbukumbu cha kimwili cha bure kwa mfumo wa operesheni kiotomatiki.

## Kipimo cha Mwangaliko

Mifumo 11 halisi ikikusanywa kwa asili, ikilinganishwa na `tokio`, `smol`, `compio`, `monoio` na maktaba ya njia, vipangilio, na hifadhi ya baiti kwenye mifumo ile ile, ikifunika Linux (x86_64, aarch64), macOS na Windows, jumla ya majukumu 103 ya kulinganisha. Wastani wa jiometri wa uwiano wa kasi kwa majukumu yote ni ×1.3 (kuzidi 1 kunasema hio inapatana haraka):

| Jukwaa | Idadi ya mifumo | Wastani wa jiometri wa uwiano wa kasi |
|---|---:|---:|
| Linux x86_64 | 5 | 1.1 |
| Linux aarch64 | 2 | 1.3 |
| macOS aarch64 | 2 | 1.6 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Vyanzo vya ushirikiano (×6.6), utafatishaji wa majina ya eneo (×4.4), saa za muda (×3.5), ishara (×3) na utoaji wa majukumu (×2.7) wako mbele; njia (×0.8), maelezo ya kipande kidogo cha mtandao na jedwali la nafasi (×0.6) bado yako nyuma, maadili ya kuboresha yameandikwa kwenye [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Muhtasari wa kundi, ulinganisho wa kila jukumu, na maelezo ya kila mfumo yanaonekana kwenye [ripoti ya uchunguzi](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Sifa za Kuu

- Usiriadisho wa kiini kimoja: kichwa cha kazi chenye hesabu ya upanuzi ya mabaiti 56, mzunguko thabiti wa tayari wa KB 2 pamoja na orodha ya kuongezeka ya kuingiliwa, duara la wakati la taratibu la ramani ya biti ya KB 4, kumbukumbu ya kudumu ya kiini kimoja chini ya KB 64, njia ya moto yenye sifuri ya maagizo ya atomiki.
- Ukusanyaji wa kurududia wa kurasa za kimwili: jedwali la sloti la bitimu la tabaka mbili la kurasa ndogo za KB 4 pamoja na mpaka chini wa kijeraha cha kurudi ili kuzuia mapigano ya usahihi, poo ya bufaa ya kusawazisha kurasa ya ngazi tano inarudisha kikumbukumbu cha kimwili kiotomatiki kwa kiasi cha mawimbi ya kuzunguka, kikumbukumbu cha hali ya mtumiaji cha muunganisho 100,000 za bure chini ya MB 13.
- Drivua ya asili ya vyombo vyote: Linux kwenye kiini cha kisasa (5.1+) hutumia `io_uring` kwa msingi na kuhifadhi offloading ya kiini, kwenye viini vya kale au komba zilizo linganywa hurudi kwenye `epoll` kiotomatiki, inaweza kusababishwa kwa `RuntimeBuilder::backend` / `Backend` au `HIO_LINUX_BACKEND`, na kutathminiwa kwenye `Runtime::backend()`; macOS hufaa kiwango cha huduma ya vichanga vikubwa na vidogo na ishara za baiti za matukio; Windows huchanganya ukaguzi wa haii wa byuri sifuri na mzunguko wa I/O usio na uga. Kila eneo la vyombo lina kura yake ya kujenga tofauti.
- Utaratibu wa kutegemea vyombo: wakati wa ujenzi hutambua nishati ndogo, kodi ya CPU ya cgroup, na nodi ya ndani ya NUMA, husubiri kwa maingizo kiotomatiki, hupinga uga wa kutazama kiini, na kuweka mstari mzunguko kwenye nodi ya ndani; uga wa kukata hupungua kulingana na vyombo (macOS kiwango cha huduma ya nyuma, Windows EcoQoS, Linux ikawa na kikomo kwenye seti ya vichanga vya ufanisi wa nishati), inaweza kubadilishwa kwa `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Vizio vya uwezo vya kutengwa: msingi wa mtandao, usafirishaji wa mtiririko, datagrami, soketi za eneo la ndani, kusoma na kuandika faili, ufafanuzi wa majina ya eneo, usafirishaji wa usiri, na maombi ya haitikineti havijengwa kwenye mwingiliano mmoja, sifa zinawashwa kulingana na mahitaji, sehemu zisizotumika hazina gharama ya kukusanya.
- Kukodisha usawa wa mamlaka: jumla ya stack iliundwa kwenye ukodishaji wa mamlaka na modeli ya kufuta sifuri ya dirisha la uongozi, mtiririko wa usiri hutumia usiri na utupu sifuri wa mahali pale bila bufaa mbili na unakubali kuhamisho wa kiini, injini ya maombi hutumia vitufe vya tovuti vya ndani na utambuzi wa vekta ya upana wa neno.

## Muundo wa Tabaka ya Paki

Mradi una wanachama 32 wa eneo la kazi: crate 30 kuu zimegawanywa katika makundi saba ya mikataba, msingi, misingi ya POSIX, backend, upangaji, domain na facade, pamoja na kifurushi cha kupima utendaji katika mazingira mbalimbali ya utekelezaji `hio_bench` na crate ya adapta ya Ctrl+C `hio_ctrl_c`.

1. Tabaka la mikataba: `hio_trait` (protokoli ya kuchanganua buffa, topolojia ya hardware, kufungua vichanga vya nje na sifa za drivua orthogonal).
2. Tabaka la msingi: `hio_slab` (mstari wa kuingilia na jedwali la nafasi za kurasa ndogo), `hio_buf` (kuchanganua pointer ya nje, buffa ya vipande ambavyo si atomiki, mabaka mitano ya kumbukumbu na mchanganyiko wa mizunguko ya kawaida), `hio_queue` (mzunguko wa kumbukumbu ya pamoja bila lock kati ya miradi, jedwali la nafasi za lock ya mfululizo na mwingiliano wa kusubiri anwani).
3. Tabaka la msingi la POSIX: `hio_posix` (usafirishaji wa POSIX unaoshirikiwa na kibaba za Linux na macOS), `hio_linux_sys` (vyanzo vya mfumo vilivyoshirikiwa na mizunguko mbili ya matukio ya Linux), `hio_fsblock` (injini ya faili zinazozunguka, inayotengeneza usafirishaji wa drayiva za faili kwa `fs_driver_impl!`), `hio_reactor` (injini ya uhai inayoshirikiwa na mizunguko mbili ya matukio ya POSIX, inayotengeneza usafirishaji wa drayiva za soketi kwa `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` na `uds_driver_impl!`).
4. Tabaka la kibaba: `hio_uring` (ushirikiano wa moja kwa moja na `io_uring` bila usafirishaji wowote, waiters za multiple-shot zinaendeshwa pamoja na mfumo wa hali wa `multishot`), `hio_linux` (mpangilio wa kiotomatiki wa `io_uring` na `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, kibaba cha uchunguzi wa kushindwana cha kumbukumbu safi `hio_mock` na kibaba cha bare-metal `hio_bare`. Drayiva za soketi na faili za `hio_epoll` na `hio_mac` zinatengenezwa na makro ya tabaka la msingi, zikibakiza mizunguko ya matukio, mikono ya umma na maingizi ya mfumo wa jukwaa.
5. Tabaka la mpanga: `hio_exec` (mzunguko wa matukio ya kiini kimoja na mazinga ya kukata ya kuanza polepole), `hio_sync` (mifumo ya mwingiliano inayowekwa kwenye stack bila kuweka kwenye heap), `hio_mesh` (mkondo wa mifumo ya nje unaowekwa polepole kwa mahitaji), `hio_chan` (mifumo ya kukata na ya async isiyo na lock).
6. Tabaka la uwandani: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls`, na `hio_req`.
7. Tabaka la uso: `hio_macro` (makro ya mchakato bila utegemeo wowote, ikitumia maktaba ya kawaida pekee) na uso wa usafirishaji wa kimuundo wa kiwango cha juu `hio` (jina la kiti na jina la kitabu ni `hio` pamoja, alama za usafirishaji na usambazaji wa ndani zimewekwa chini ya `#[doc(hidden)]`).
8. Seti ya ukaguzi: `hio_bench` (ukaguzi wa msingi wa mbinu tofauti).

## Matumizi na Kikamilisho

Mgawanyo wa majukumu na mageuko ya muundo, angalia [issue](https://atomgit.com/net3/hio/tree/main/issue). Jina la pakeji ya lala ni `hio`, jina la maktaba ni `hio`.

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

### Interface rahisi za mtandao na buffer

Facade ya `hio::tcp` imeongeza function rahisi zinazotumia core ya sasa, na kuondoa haja ya kuunda `NetCore` kwa mkono:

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

- `listen` / `listen_reused`: hufunga anwani ya kusikiliza kwenye core ya runtime ya sasa, huku ya pili ikiwezesha matumizi tena ya anwani.
- `connect`: huunganisha na anwani ya nambari.
- `connect_host`: huunganisha moja kwa moja kwa literal za IP; majina ya domain huchanganuliwa kwa kuingiliza rekodi za A/AAAA na kila anwani hushindanishwa kwa kuanzisha majaribio kwa muda uliopangwa tofauti, hivyo familia yenye hitilafu au anwani iliyokufa hupoteza sehemu ndogo tu ya RTT moja.
- `hio::dns::current_resolver` / `try_current_resolver`: hupata resolver ya ndani ya thread kwa core ya sasa.

Interface mbili mpya zimeongezwa kwa buffer na faili:

- `hio::buf::ReadRentExt::append(buf)`: husoma moja kwa moja kwenye uwezo uliobaki wa `Vec` na kuongeza urefu wake; uwezo wa ziada ukiwa sifuri, hurejesha `Ok(0)` bila kufanya ugawaji wa kumbukumbu wa kati.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: uandishi kwa nafasi maalum sasa unatumia mpokeaji wa pamoja; backend huwasilisha kwa kutumia offset iliyoainishwa wazi, na operesheni nyingi za kuandika kwenye masafa yasiyokatana zinaweza kuwa zinaendelea kwa wakati mmoja.

Kwa uchunguzi wa mara kwa mara wa `Ctrl+C` / `SIGTERM`, angalia crate ya kujitegemea [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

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
