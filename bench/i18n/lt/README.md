# hio_bench

hio komponento tarp vykdymo aplinkų etaloninių matavimų rinkinys. 14 etaloninių grupių – `buf`, `slab`, `queue`, `spawn` (įskaitant tarppagrindinį tinklelio pažadinimą ir blokuojantį iškėlimą), `timer`, `sync`, `signal`, `chan`, `net`, `fs`, `req`, `tls`, `dns`, `mock` – jau įtrauktos į hio įgyvendinimą ir lyginamos su konkurentais toje pačioje mašinoje.

Kiekviena tikslinė mašina veikia natyviai tikroje aparatinėje įrangoje, nenaudojant heterogeninių emuliatorių: mašinos, galinčios kompiliuoti, kompiliuoja ir vykdo vietoje; grynai vykdymo įrenginius su `build: false` (pvz., `6t`) `build.js` nurodyta kūrimo mašina sukompiliuoja kryžminiu būdu, o sukurti artefaktai paskirstomi į tikras mašinas ir ten vykdomi natyviai. Rezultatai surenkami pagal mašiną kaip JSON; sujungiant tikrinamas deterministinis pirštų atspaudas; galiausiai jie atvaizduojami dokumento našumo skyriuje.

${ ./bench/overview.md }

## Teisingumas ir metaduomenys

Kiekviena rezultato eilutė turi `meta`: įgyvendinimo bibliotekos versiją, kompiliavimo požymius, vykdymo metu naudojamų gijų skaičių, apatinio lygio įvykių reaktorių (`io_uring` / `epoll` / `kqueue` / `iocp` / `hio_exec` / `none`), ar naudojamas Direct I/O, ar SIMD, praleidimo priežastį, taip pat `meta.profile` – `hio` vykdymo aplinkos faktiškai taikomos aparatinės įrangos pakopos santrauką.

Jei Linux mašinos branduolys nepalaiko `io_uring` (pvz., `6t` su Linux 4.9), visi `hio` scenarijai vykdomi automatinio `epoll` atsarginio kelio režimu; `compio` ir `monoio` toje mašinoje praleidžiami, ir tai neturi įtakos Linux pirštų atspaudui. Praleistos eilutės neapsimeta 0: neapdorotame JSON yra `meta.skip_reason`; detalioji lentelė rodo tik faktiškai išmatuotas eilutes, o praleistos eilutės neįtraukiamos į suvestinę. Tik vykdymo metu pasireiškiantys gedimai taip pat praranda tik vieną eilutę: kai testinis atvejis išmeta klaidą matavimo gijoje (pavyzdžiui, branduolys atmeta lizdą), vertinimo sistema pagauna šią paniką, pažymi visą eilutę kaip praleistą ir nurodo priežastį, likusios eilutės išmatuojamos iki galo, o kelių mašinų rinkimas netampa negaliojantis dėl vienos aplinkos problemos.

Direct I/O eilutės registracijos metu realiai išmatuoja tikslinį katalogą: `HIO_BENCH_DIRECT_DIR` nurodytas katalogas turi prioritetą ir yra išimtinis; kai jis nenustatytas, iš eilės tikrinami sistemos laikinas katalogas, `/var/tmp` ir dabartinis katalogas; jei nepavyksta bent viena `O_DIRECT` (Linux) / `F_NOCACHE` (macOS) / `FILE_FLAG_NO_BUFFERING` (Windows) operacija, eilutė praleidžiama, ir jokiu būdu netyliai negrąžinama prie puslapių podėlio, vis tiek žymint `direct = true`. `compio` Linux `reactor` laukas žymimas `io_uring`.

`meta.profile` fiksuoja `Runtime::profile()` ir `Runtime::cap()` praneštas faktiškai veikiančias reikšmes, `preset` atskirai fiksuoja prašomą profilį. Laukai apima `preset` (`balanced` / `latency` / `throughput` / `low_memory`), `page_byte` ir `io_align`, `perf_cpu_cnt` / `eff_cpu_cnt`, `max_blocking`, `sq_cap`, `poll_mode` ir `poll_us`, `net_busy_poll_us`, `napi`, bei gebėjimų bitus `cap_sqpoll` / `cap_iopoll` / `cap_napi`. Branduolio atmetamos ar degrafuotos `SqPoll` / `IoPoll` / NAPI pasirodo kaip atgalinio kelio `interrupt` ir `napi = false`, prašomos reikšmės nrašomos kaip faktas.

Vienoje mašinoje pagreičio santykis pirmiausia skaičiuojamas grupėse, kuriose `direct`, gijų skaičius, `preset`, `page_byte`, `poll_mode` / `poll_us`, `net_busy_poll_us`, `napi`, galimybių bitai, `sq_cap` ir `max_blocking` yra visiškai vienodi; draudžiama Direct I/O ir puslapių podėlio, vienos gijos ir kelių gijų ar skirtingų aparatinės įrangos pakopų eilutes dėti į tą patį vidurkį.

Kelių mašinų suvestinė toliau jungiama pagal nuo mašinos nepriklausomus ketinimo raktus (scenarijus, `direct`, gijų skaičių, `preset`, apklausos strategiją, NAPI ir galimybių bitus), o `page_byte`, `sq_cap`, `max_blocking` galioja tik šios mašinos teisingumo rakte; todėl skirtingų mašinų puslapių dydžiai ar žiedų gyliai gali būti sujungti į vieną geometrinį vidurkį, o ne suskaidyti į kelias tarpusavyje nesudedamas grupes. Konkurentų eilutės be `profile` paveldi to paties scenarijaus numatytos `hio` eilutės grupavimą, kad kontrolinė grupė išliktų pagrįsta; istorinės podėlio eilutės, visiškai be `meta`, atskirai priskiriamos senųjų duomenų grupei ir nėra maišomos su jokiais išmatuotais pakopais. `reqwest` ir `hyper` kiekvienas atskirai sudaro eilutę ir nėra sujungiami į vieną aukštojo/žemojo lygio klientą. Neapdorota detali informacija išsaugo visas eilutes ir metaduomenis, kad būtų galima patikrinti pagal sąlygas.

### Aparatiniai profiliai ir NAPI palyginimas

`net/tcp_echo_64b` be numatyto `hio` eilutės, registruoja tris eksplicitinius profilio palyginimus ir vieną NAPI palyginimą, visi naudoja atskirą įgyvendinimo sufiksą, todėl esamos numatytos eilutės ID ir semantika nesikeičia, jos neįtraukiamos į numatytą vidurkį:

- `hio-latency`: `.preset(ProfilePreset::Latency)`, sutrumpina laiko rato žingsnius ir suveržia in-flight biudžetą; presetas nederina polinkavimo režimo.
- `hio-throughput`: `.preset(ProfilePreset::Throughput)`, gilesnis žiedo gylis ir didesnis skrydžio biudžetas.
- `hio-lowmem`: `.preset(ProfilePreset::LowMemory)`, suspaustas žiedo gylis ir blokuojančio baseino viršijimas.
- `hio-napi`: nuskaito zondavimo vykdymo aplinkos pakopą, nustato `napi = true` ir pateikia lizdo busy-poll biudžetą, kurį tvarkyklė registruoja NAPI faktinio kompiliavimo metu. Matuojama tik Linux ir kai branduolys priima registraciją (`Runtime::profile().napi` yra true); kitu atveju toje eilutėje įrašoma priežastis `meta.skip_reason` ir ji nepatenka į detalioją lentelę.

Minėti palyginimo eilutės rodomos šalia numatytos `hio` eilutės detalių lentelėje; santraukos geometrinis vidurkis skaičiuoja tik numatytas eilutes toje pačioje grupėje su konkurentais, profilio ir NAPI eilutės neįtraukiamos į numatytą vidurkį.

Santrauka pirmiausia pateikia visų palyginamų scenarijų ir kategorijų geometrinį vidutinį greitėjimo daugiklį, tada kiekvieniui scenarijui išvardija greičiausią hio įgyvendinimą, geriausią konkurentą ir abiejų pus_medianų laiką. Tik vienos mašinos rezultatas tiesiogiai žymima kaip išmatuota mašina, nepretenduojama į daugiamasių suvestę.

NAPI pagal numatymą išjungtas, o aiški pakopa veikia tik kontrolinėse eilutėse; numatytasis `RuntimeBuilder::new()` vis tiek naudoja `Balanced` pakopą. Pridėjus naujas kontrolines eilutes pasikeičia registro pirštų atspaudas, todėl sujungiant rezultatus būtina iš naujo visiškai paleisti visose mašinose su tuo pačiu kompiliavimu.

## Scenarijai

- `buf`: priskyrimas/leidimas (64B–1MB keturiais lygiais), rankenos kopijavimas, intervalo vaizdas, užpildo rašymas. `hio_buf` palyginamas su `Vec` ir `bytes`. Priskyrimas, baseino paimimas, intervalo vaizdas ir `bytes`/`hio_buf` rankenos kopijavimas nekelia baityų, tik ataskaituoja operacijų dažnį per sekundę; tik `Vec` viso bloko kopijavimas ir užpildo rašymas ataskaituoja baityų srautą.
- `slab`: vienetų registravimas/šalinimas ir karšto rakto paieška. `hio_slab` tankus `Slab` palyginamas su be kartos patikros `slab`; kartos turinti `GenSlab` ir puslapinė `PagedSlab` atskirai palyginama su tą pačią kartos patikrą turinčiu `slotmap`, apsauginio sluoksnio savas kaštas ir konkurento kartos saugumo kaina matoma atskirai.
- `queue`: vienos gijos ėjimas pirmyn-atgal, tarppagrindinis vieno gamintojo ir vieno vartotojo bei keturių gamintojų ir keturių vartotojų išskirstymas. 1024 talpos `SpscRing`, `MpmcRing`, `OneSpsc` lyginami su `crossbeam-queue` `ArrayQueue`, vieno gamintojo ir vieno vartotojo žiedas papildomai lyginamas su `rtrb`; neribotos segmentinės `SpscSeg`, `MpmcSeg` lyginamos su `SegQueue`. Tarppagrindiniame scenarijuje kiekviena partija po 65536 pranešimų, matuojama pagal fiksuotas partijas; lentelėje vienkartinė trukmė ir uodegos vėlinimas yra šios partijos trukmė, o pralaidumas jau perskaičiuotas į pranešimų skaičių per sekundę. Tarppagrindinės partijos į nuolatinį darbuotojų telkinį tik pateikia užduotis, gijų neperkuria.
- `spawn`: tuščios užduoties generavimas ir sujungimas, užleidimo ėjimas pirmyn-atgal, 64 užduočių paketinė generacija, tarppagrindinis tinklelio nuotolinis pažadinimas, vienkartinis ir 64 lygiagretus blokuojantis iškėlimas. `hio_exec` lyginamas su `tokio` (vienos gijos ir kelių gijų), `smol`, `compio`, Linux dar su `monoio`; `spawn/remote_wake` `hio_mesh::Sharded` rotacijos tvarka pateikia per keturis nuolatinius fragmentus; `spawn/blocking_round` ir `spawn/blocking_batch64` `hio_exec::spawn_blocking` lyginami su `tokio::task::spawn_blocking`, abiejuose išlaikomas numatytasis vykdymo aplinkos blokuojančio telkinio plotis (hio numatytasis limitas 16, tokio numatytasis 512). Kelių gijų `tokio` eilutėse per `tokio::spawn` paketinės užduotys tikrai pateikiamos work-stealing darbinėms gijoms, o ne sukamos tuščiai `LocalSet` viduje.
- `timer`: miego paruošimo atšaukimas, tūkstantinio lygio lygiagrečių miegų paketinio termino pabaiga, jau paruoštų užklausų timeout spartusis kelias. Virtualaus laikrodžio scenarijuje (`timer/fire_batch_virtual`, hio ir pristabdyto laiko tokio) bei realaus sieninio laikrodžio scenarijuje (`timer/fire_batch`, kitos vykdymo aplinkos) naudojami skirtingi scenarijų ID; ataskaitoje abu laikrodžiai nelyginami tame pačiame palyginime; kiekvieno scenarijaus `Work::Op` paketų skaičius (partijos × lygiagretumas) išlieka toks pat visose vykdymo aplinkose.
- `sync`: be konfliktų mutex, skaitymo-rasymo spynos bendras skaitymas ir išskirtinis rašymas, sementė, oneshot, ribotas mpsc, pranešimo ping-pong. `hio_sync` ir `tokio::sync` kiekvienas su savo vykdomuoju tuo pačiu stogu palyginami.
- `signal`: kiekviename rate saučiai patsi siunčia signalą ir laukia pranešimo, matuojamas branduolio pristatymas ir vykdomojo prabudimo kelias. `hio_signal` naudoja `SIGUSR1`, `tokio::signal` naudoja `SIGUSR2`, abi apdorotojos gali egzistuoti toje pačioje procese; scenarijus registruojamas tik Unix.
- `chan`: blokavimo pilnoji matrica ir to paties dėklo asinchroninė matrica.
  - Blokavimo matrica: talpa 1, ribota 100, neribota, apima `spsc`, `mpscitz` (1/2/4/8/16 gamintojų) ir `mpmc` (2/4/8/16 simetriškas išskirstymas), taip pat `select` (ciklinis/atsitiktinis/šališkas), svertinį multipleksavimą (`multiplex`), laukimo grupę ir asinchroninį `oneshot`.
  - Konkurentai: `std`, `crossbeam-channel`, `flume`, `crossfire`, `kanal`, `async-channel`; `hio_chan` įtrauktas visur. Blokuojančiose partijose gamintojai/vartotojai yra nuolatiniai procesų lygio darbuotojų telkinio nariai; partijos viduje tik pateikiamos užduotys.
  - Asinchroninė matrica `chan/rt_*`: `rt_spsc_b100`, `rt_mpsc4_b100`, `rt_mpmc4_b100`, `rt_select4_rr`, `rt_select4_typed_rr`, `rt_multiplex4`, `rt_oneshot`, `rt_spsc_local_b100`, `rt_mpsc4_local_b100`, taip pat talpos 1 sustojimo eilutės `rt_spsc_park`, `rt_mpsc4_park` ir priverstinai asimetrinės kontrolinės eilutės `rt_spsc_park_asym`, `rt_mpsc4_park_asym` (įgyvendinimo pavadinimas `hio-chan-asym`), pralaidumo eilučių priverstinė SC kontrolė `rt_spsc_b100_sc`, `rt_mpsc4_b100_sc` (įgyvendinimo pavadinimas `hio-chan-sc`).
  - Pasirinkimo pusės taisyklė: kai talpa 1, `bounded_async` pagal numatymą naudoja simetrinį SC, o sustojimo eilučių `_asym` kontrolė priverčia kitą pusę; `./tool/benchGuard.js` nustato regresijos slenksnį pagal dviejų grupių medianų santykį. `rt_select4_typed_rr` ir `rt_select4_rr` turi tą patį protokolą ir parametrus, tik selektorius pakeistas monomorfiniu `TypedSelect`; `rt_*_local_b100` naudoja `!Send` vietinius galinius taškus ir registruojamas tik vienos gijos `HioCore`.
  - Konkurentų konfigūracija: `hio_chan` asinchroniniai galiniai taškai veikia ant `hio_exec`, `select` naudoja `SelectMode::Rr`, `multiplex` naudoja `Multiplex` su keturiais nepriklausomais žiedais, `oneshot` naudoja natyvią įgyvendinimą; `tokio` spsc/mpsc naudoja `tokio::sync::mpsc`, `rt_select4_rr` ir `rt_multiplex4` abu yra `tokio::select!`, kuris keturiuose nepriklausomuose kanaluose kaitalioja pradžią (atšaukimui saugus, nepraranda pranešimų), `rt_oneshot` naudoja `tokio::sync::oneshot`, `rt_mpmc4_b100` praleidžiama, nes mpsc imtuvo negalima klonuoti; `async-channel`, `kanal` ir `crossfire` neturi natyvaus keturių krypčių asinchroninio select/multiplex, jų atitinkamose eilutėse naudojamas tikrai sustabdantis teisingas `select`, `rt_oneshot` varomas atskiros siuntimo užduoties, kuri sustabdo imtuvą, o `async-channel`/`kanal` oneshot imituojamas su `bounded(1)` vienkartiniam perdavimui.
- `net`: loopback TCP, UDP ir Unix domeno scenarijai.
  - Scenarijai: 64B aidas, 64 lygiagrečių jungčių aidas, 4 KiB keturių sluoksnių proxy, 64 KiB vamzdžio srautas, jungčių užmezgimo sparta, UDP ping-pongas, 64 paketų UDP partinė siunta, `net/udp_managed_64` (tame pačiame loopback serveryje lyginamas valdomo telkinio paketų priėmimas su klasikiniu kviečiančiojo buferio paketų priėmimu), Unix domeno aidas ir keturių branduolių aido tinklelis.
  - Konkurentai: `std::net`, `tokio`, `smol`, `compio` (Linux dar `monoio`) ir `hio_tcp`/`hio_udp`/`hio_uds`.
  - Vienos gijos modelis: vienos jungties aidas, keturių sluoksnių proxy, UDP ping-pongas, 64 paketų UDP partinė siunta, jungčių užmezgimo sparta (`net/tcp_echo_64b`, `net/tcp_proxy_4k`, `net/udp_pingpong`, `net/udp_batch_64`, `net/tcp_conn_rate`) ir du vamzdžio srautus (`net/tcp_pipe_64k`, `net/uds_echo_64k`) leidžia kliento ir serverio užduotims dalytis tuo pačiu vykdymo aplinkos siūlu, atitinkant `tokio`/`smol`/`compio` porinį modelį, kad tarpsriūninio pažadinimo planavimo vėlinimas nepatektų į perdavimo sąnaudas. `net/udp_batch_64` hio eilutė naudoja tik 1 giją, abu galai naudoja neblokuojantį partinį paketų priėmimą su užleidimu, nepatena į tvarkyklės parkavimą.
  - Dviejų gijų modelis: 64 lygiagrečių jungčių aidas (`net/tcp_echo_multi_64`) ir `net/udp_managed_64` valdomos/klasikinės dvi eilutės išlaiko atskirą serverio giją; pirmosios hio eilutė naudoja 2 gijas (kliento 1 + serverio 1), `std` eilutė naudoja po vieną giją kiekvienai jungčiai, iš viso 64 gijas, matuojamas tik vieno branduolio asinchroninis modelis ir nemaišomas su to paties branduolių skaičiaus modeliu.
  - Protokolo detalės: hio jungtys naudojamos pakartotinai tarp partijų, visiems TCP lizdams įjungtas `TCP_NODELAY`, atliekamas pilnas `write_all`, EOF tikrinama su `got == 0` ir išvalomas uždarymas. `compio`/`monoio` neįgyvendintos lygiagretaus aido, proxy ir UDP paketinės eilutės žymimos `skip_reason`.
- `fs`: 64 MiB nuoseklus skaitymas (1 MiB blokais), 4 KiB atsitiktinis skaitymas (karštas puslapių podėlis), 64 MiB nuoseklus rašymas (1 MiB blokais), failo atidarymas/uždarymas, 4×4 KiB paketinis vektorinis rašymas, papildomai hio pusėje 4 KiB Direct atsitiktinis skaitymas, 4 KiB Direct atsitiktinis rašymas ir QD=16 didelio eilės gylio Direct skaitymas.
  - Konkurentai: `std::fs`, `tokio::fs`, `smol::fs`, `compio::fs` ir `hio_fs` lyginami toje pačioje mašinoje.
  - Buferiai ir valymas: buferiai iš anksto skiriami už matavimo ciklo ribų ir pakartotinai naudojami tarp partijų, rašymo taikinys aiškiai `truncate`. Laikini failai pašalinami RAII sargo: rašymo taikinys atlaisvinamas kartu su testiniu atveju, bendri duomenų failai ištrinami pasibaigus visam bėgimui (įskaitant `panic` išskleidimą). Scenarijų pavadinimuose `1m`, `4k` reiškia bloko ilgį; nuoseklus skaitymas ir nuoseklus rašymas kiekvienas perkelia po 64 MiB.
- `req`: HTTP/1.1 ir HTTPS ilgųjų jungčių pakartotinis naudojimas, 16 lygiagrečių užklausų ir 64 KiB atsakymo turinys.
  - Klientas: `hio::req`, aukšto lygio asinchroninis `reqwest` (`resp.bytes().await`) ir žemo lygio `hyper 1.x`; serveris reziduoja už matavimo partijos ribų, asinchroninis klientas nenusileidžia į blokuojančią sąsają.
  - Teisingumas: `hyper` turi dvi eilutes – tokio vienos gijos (`hyper-ct`) ir 4 worker'ų kelių gijų (`hyper-mt`); naudojamas tas pats loopback serveris, tas pats HTTP/1.1 jungčių pakartotinis naudojimo režimas, tas pats TLS tiekėjas (rustls + ring) ir išjungtas sesijos bilietas; `reqwest` ir `hyper` žymimi atskirai, nesujungiami. Ataskaitoje pateikiama kiekvienos užklausos realaus laiko trukmė (`ns_med`) ir užklausų per sekundę skaičius, didelio atsakymo turinio eilutėse – statistika pagal baitų pralaidumą.
- `tls`: TLS 1.3 pilnas rankos paspaudimas (`tls/handshake_full`), sesijos atnaujinimo rankos paspaudimas (`tls/handshake_resume`), 4 KiB aidas, 16 MiB vienkryptis srautas. `hio_tls` veikia ant `hio_tcp` ir lyginamas su `tokio-rustls`; serveris naudoja atskirą giją ir vykdymo aplinką, pilno rankos paspaudimo grupėje sesijos bilietai išjungti, atnaujinimo grupėje serveris išduoda bilietus, o klientas naudoja tą pačią sesijos saugyklą; aido ir vienkrypčio srauto atveju po pirmos partijos užmezgamos jungtys pakartotinai naudojamos tarp partijų, matuojamas tik perdavimas, o rankos paspaudimas neįmaišomas į kiekvieną ėminį. Visiems lizdams įjungtas `TCP_NODELAY`.
- `dns`: statinio įrašo pataikymas, loopback UDP viso kelio užklausa, 64 lygiagrečios to paties pavadinimo užklausos ir gryno kodavimo/dekodavimo mikrobenchmarkas. `hio_dns` lyginamas su minimalistiniu `tokio` pradiniu: pataikymo scenarijuje naudojama plikoji maišos lentelė kaip apatinė riba, užklausos scenarijuje išjungiamas podėlis, matuojamos tik tikrosios kodavimo, siuntimo/priėmimo ir dekodavimo sąnaudos; `dns/singleflight_64` patikrina, kad hio sujungia 64 laukiančiuosius į vieną vykdomą užklausą, o tokio pradinis išsiunčia 64 datagramas. `dns/codec_encode_query` ir `dns/codec_decode_reply_a4` naudoja tą patį vardą ir tą patį keturių A įrašų pranešimą, lygindami `hio_dns` kodavimą/dekodavimą ant steko su `hickory-proto` 0.26. `hickory-resolver` įtrauktų antrą pilną asinchroninį DNS steką su visiškai skirtingais podėlio/perdavimo/single-flight numatytaisiais nustatymais, todėl vis dar neįtraukiamas.
- `mock`: `hio_mock` pilnos grandinės atspindžio atgalinis atitikmas ir chaoso kašto daugiklis, konkurentų nėra.

## Benchmark'ų prijungimas

Trait'as yra integravimo sąsaja: sinchroniniuose scenarijuose įgyvendinamas `SyncCase`, asinchroniniuose – vieną kartą rašoma ant `Drive` adapterio ir instancijuojama visose vykdymo aplinkose; kanalų bibliotekos pagal topologiją įgyvendina `ChanLib` (blokuojantį), `MpmcLib` (keli vartotojai) arba bendrą `RtLib` (asinchroniniai galiniai taškai; blokuojančioji ir `rt` matricos naudoja tą patį flavour). Konkurentai atskirai apkarpomi pagal `bench-库名` požymį, `bench` požymis apima viską; `monoio` kompiliuojamas tik Linux `bench-monoio` požymyje ir nepatenka į Darwin/Windows priklausomybių grafą.

Greita iteracija vietinėje mašinoje:

```sh
cargo run --profile bench -p hio_bench --example bench -- --filter slab
cargo run --profile bench -p hio_bench --example bench -- --filter chan/mpsc8 --imp hio
cargo run --profile bench -p hio_bench --example bench -- --list
```

Vertinimo dvejetainis failas naudoja `bench` kompiliavimo profilį: Cargo bench tikslui priverstinai nustato `panic = "unwind"`, o `release` profilyje naudojamas `panic = "abort"`.

`--filter` pagal scenarijaus pavadinimą, `--imp` pagal įgyvendinimo pavadinimą – dalinio raktinio žodžio filtravimas, galima sluoksniuoti. Atskiras vieno įgyvendinimo paleidimas patogus derinant su `sample`, `perf` profiliavimu. `--exact` abu pakeičia į pilną eilutės tapatybę: kai kurie scenarijaus pavadinimai yra bendrų scenarijaus prefiksai (`chan/rt_spsc_b100` ir jo priverstinis SC palyginimas `chan/rt_spsc_b100_sc`), dalinis raktinis žodis būtinai parenka dvi eilutes, o proceso lygio skaičiavimas negali būti suskaidytas į eilutes – tik pilna eilutės atitiktimi galima atskirai pasirinkti vieną. `--sec` nustato vieno laiko matavimo pavyzdžio tikslines sekas, priima tik reikšmes nuo 0.001 iki 1, perkrova tiesiog klysta ir išeina, nebučiama; filtravus, kai išmatuojamų testų nėra, taip pat išeina su neneigiu kodu ir pagal priminimą pataria naudoti platesnį `--filter` ir kartoti.

`--out` nurodytas ataskaitos failas perrašomas po kiekvieno užbaigto testinio atvejo; jei vienas testinis atvejis užstringa, jau užbaigti atvejai lieka faile ir juos galima sujungti su rezultatais, gautais perleidus pagal kategoriją; tik normalus išėjimas reiškia, kad visas ciklas baigtas, o rinkėjas vis tiek sprendžia apie rezultatų tinkamumą pagal išėjimo kodą ir registro pirštų atspaudą.

Vieno mygtuko vertinimas ir dokumentacijos atvaizdavimas (mašinų sąrašas yra `~/.config/action/bench.js` eksportuotame masyve):

```sh
./bench/bench/bench.js                 # visos mašinos
./bench/bench/bench.js --local         # tik ši mašina
./bench/bench/bench.js --host n1,sea   # nurodytos mašinos
./bench/bench/bench.js --render --offline
```

Kiekvienas hostas veikia nepriklausomai: vieno hosto nesėkmė neveikia likusių hostų; nepavydę hostai neatrodo ataskaitoje su senais rezultatais; skriptas po atvaizdavimo išvardija nesėkmių priežastis ir baigia darbą ne nulišku baigties kodu.

## Procesų lygio įrodymai

`./tool/perfAudit.js` renka įrodymus, kurių stabilios medianos atsakymas negali atlikti, išvedimas fiksuojamas į `target/perf/<run_id>/<host>/`, išeinant ar gaunant signalą valomi laikini katalogai:

```sh
./tool/perfAudit.js hyperfine   # šaltas startas: net/tcp_conn_rate ir fs/open_close
./tool/perfAudit.js asm --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js mca --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js strace --scene net/tcp_conn_rate --imp hio
```

`hyperfine` pirmiausia naudoja `sync; echo 3 > /proc/sys/vm/drop_caches` kaip `--prepare`; kai branduolys atsisako, pereina prie ilgesnio pašildymo; `asm` sukompiliuoja `hio_runtime --bench audit_atomic` produktą, tada `objdump` išgauna nurodyto simbolio mašininį kodą (tikslą galima keisti su `--package`/`--bench`/`--example`); `mca` perduoda tą patį simbolį `llvm-mca`, kuri išveda kliūčių lentelę; `strace` skaičiuoja sisteminių iškvietimų, tokių kaip `epoll_wait`/`io_uring_enter`/`read`/`write`, skaičių. `--runs` tikrinama, ar tai teigiamas sveikasis skaičius, `--warmup` – ar neneigiamas sveikasis skaičius, o po `--symbol` filtravimo kableliais turi likti bent vienas simbolis; tik faktiškai vykdomi subkomandos sukuria atitinkamą išvesties poapkatalogį. Įrankis reikalauja vietinio natyvaus kompiliavimo; nuotolinėms mašinoms šiuo metu dar nėra vieningo maršrutizavimo, tad šį scenarijų galima savarankiškai vykdyti tikslinėje mašinoje natyviai per SSH (tokie vykdymo apvalkalai kaip `tool/testRun.js` kol kas neintegruoti į `perfAudit.js`, bus prijungti vėliau).

## Darbo apkrovai nepriklausomas vienetinis darbas

`./tool/insBench.js` per `perf stat` skaičiuoja, kiek darbo atlieka vienas scenarijus, o ne kiek laiko jis sunaudoja: kaimyniniai procesai, turbino ir dažnio riba pastumia `ns_med` keliomis dešimtimis procentų, o nurodymų skaičius nesikeičia. Todėl sprendžiant, ar pakeitimas tikrai taupesnis, naudojamas jis, o sprendžiant, kiek laiko vartotojas laukia, – `ns_med`.

```sh
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --repeat 3
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --base ./target/release/examples/bench
./tool/insBench.js --check
```

`perf stat` apima visą etaloninio matavimo procesą: pašildymas, kalibravimas ir matavimo ėminiai vykdomi toje pačioje eilutėje, todėl įrankis pagal `hio_bench` mėginių struktūrą (`iter`, `lat_iter`, `retry_cnt`) atkuria faktinį proceso apdorotų vienetų skaičių ir perskaičiuoja jį į instrukcijų, ciklų, šakų, šakų neteisingo numatymo atvejų ir L1 praleidimų skaičių vienam pranešimui (arba vienam baitui, vienai operacijai). `--repeat` ima medianą ir pateikia variantų koeficientą tarp pakartojimų; to paties kompiliavimo instrukcijų skaičiaus pakartotinių matavimų sklaida labai maža, o tarp sesijų dėl skirtingos kalibravimo laiptų dalies atsiranda šiek tiek sisteminio nuokrypio. `--base` leidžia bazinę liniją ir dabartinį dvejetainį failą matuoti pakaitomis kiekvieną ciklą, todėl tai labiau atsparu dreifui nei vienkartinis nuoseklus paleidimas.

`--check` paleidžia įmontuotą savikontrolę. Kryptis: monomorfinis `TypedSelect` turėtų atlikti mažiau darbo nei heterogeninis `Select`; optimizavus selektoriaus pažadinimo kelią, instrukcijų ir ciklų skaičius turėtų proporcingai mažėti ir keistis ta pačia kryptimi kaip `ns_med`.

Palyginimo filtravimo numatyta dalinis raktinis žodis, o skaičiavimas – viso proceso, todėl vienu metu galima matuoti tik vieną eilutę: kai atsitinka kelios eilutės pataisymas, įrankis automatiškai perjungia į `--exact` ir bando iš naujo; tik vis tiek nepataisius – klaida, o ne praskiestas klaidingas skaičius. Per didelis `perf_event_paranoid` taip pat duoda klaidą ir išeina, nebučiama grąžindamas 0.

## Metrikos

Kiekvienam įrašui pirmiausia kalibruojamas iteracijų skaičius, kol partija užpildo pavyksmo langą, po to matuojami penkiolika pavyzdžių, pranešama mediana, medianos absoliutus nuokrypis, P05, P95 bei P50 / P99 / P999 uodegos uždelsmai, gauti iš atskiro 128 vienetinių veiksmų žvalgymo; kai vienas veiksmas trumpesnis už platformos laikrodžio grūdeliškumą, žvalgymas automatiškai matuojamas per keletą veiksmų partijoje ir konvertuojamas, partija fiksuojama `lat_iter`, kad nanosekundžių veiksmas nebūtų sukvantintas iki 0. Fiksuotoje partijoje scenarijuose (pvz., viso failo nuskaitymas) vienetinio veiksmo padalinti neįmanoma, todėl naudojama visos partijos pavyzdžių viršutinė uodega, laukai lieka kompletiški (`lat_iter` lygus 0). Pralaidumas išvedamas `Work` vienetais: baitų eilutėms – pralaidumas, žinučių eilutėms – msg/s, veiksmų eilutėms nefiksuojamas baitų greitis. Kai pavyzdžio absoliutus nuokrypis viršija 10 % medianos arba P95 viršija 1,5 karto medianą (epizodiniai sustojimai), maksimaliai permatuojamos dvi grupės ir pasirenkama mažesnės sklaidos grupė; permatajimų skaičius fiksuojamas eilutėje, kad bendro kompiuterio laikinas užimtumas neiškreiptų santraukos. Kai tame pačiame scenarijuje užregistruota keli hio įgyvendinimai, santraukoje imamas greičiausias iš jų ir lyginamas su geriausiu konkurentu. Progresas transliuojamas per standartinę klaidų srautą, standartinė išvestis lieka grynu JSON duomenų rinkėjui skaityti.

Skirtingų branduolių blokuojančio kanalo scenarijuose gūdų tvarkaraščio valdymas priklauso operacinei sistemai; tas pats surinkimas gali stabiliai atitikti du skirtingus pabudimo režimus, vieno rato mediana atitinkamai keičiasi keliomis kartomis. Mažesniam nei 2 kartų skirtumui išvadą vien iš vieno rato daryti nepatikslinga; pakartotinai surinkti arba padidinus `--sec` palyginti.

${ ./bench/detail.md }
