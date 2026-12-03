# hio

Krosplatformski asinhroni runtime sa jednom niti po jezgru i malom potrošnjom memorije, specijalno dizajniran za storidžine i mrežni prenos putem više putanja.

Svako izvršno jezgro nezavisno pokreće privatnu petlju događaja i memorijski bazen, eliminišući atomske operacije i takmičenje za brave na vrućoj putanji, i automatski vraća neiskorišćenu fizičku memoriju operativnom sistemu nakon što se slegne talas visokog obima konkurentnosti.

## Бенчмарк перформанси

Nativno kompajliranje na 11 pravim mašinama; upoređenje na istoj mašini sa `tokio`, `smol`, `compio`, `monoio` i raznim bibliotekama za kanale, redove i baferove bajtova. Pokriveno Linuxom (x86_64, aarch64), macOS i Windowsom, ukupno 103 uporediva scenarija. Geometrijska srednja vrednost ubrzanja za sve scenarije iznosi ×1.4 (veće od 1 znači da je hio brži):

| Platforma | Broj hostova | Geometrijska sredina ubrzanja |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Sinkronizacijske primitive (×6.6), rešavanje domena (×4.4), tajmeri (×3.8), signali (×3) i izvođenje zadataka (×2.6) vode, kanali, mreža i klijent za zahtev izjednačili su bazu (×1), jedino tabela slotova (×0.7) još zaostaje, a stavke za poboljšanje zabeležene su u [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Grupisani pregled, upoređenje po scenima i detalji po jedinici vidi se u [izveštaju o merenju](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Ključne karakteristike

- Једнојезгашко распоређивање: заглавље задатка са помакнутим бројачем од 56 бајтова, фиксни прст спремних од 2 KB у комбинацији са интрузивним списком прелива, хијерархијско временско кочање са битмапом од 4 KB, резидентна меморија једне језгре испод 64 KB, нула атомских инструкција на топлом путу.
- Elastično oslobađanje fizičkih stranica: dvostruka tablica slotova bitmapa za 4 KB mikro-stranice u kombinaciji sa nultodiskriminativnim `PagedGenSlab` i monotonom donjom granicom generacije radi sprečavanja lažnih pogrešaka; pet nivoa bufer poola poravnatih na stranicu automatski oslobađaju fizičku memoriju po kliznom nivou; u saradnji sa nezavisnim crate-om `hio_idle`, na Linuxu 20.000 neaktivnih TCP veza zauzima svega 15 bajtova heap-a po vezi (ukupno 311,2 KiB heap memorije, vidi [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) i [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Нативни драјвери за све платформе: Linux на савременим кернелима (5.1+) подразумевано користи `io_uring` и задржава пребацивање посла на кернел, док се на старијим кернелима или у ограниченим контејнерима аутоматски враћа на `epoll`; бекенд се може задати помоћу `RuntimeBuilder::backend` / `Backend` или `HIO_LINUX_BACKEND`, а стварни бекенд проверити помоћу `Runtime::backend()`; macOS се прилагођава нивоима услуге за велика и мала језгра и наговештајима броја бајтова догађаја; Windows обједињује пробе одзива нулте дужине и прстен улаза/излаза без нити. Свака платформа има засебан пакет и изоловану компилацију.
- Аутоматско подешавање према платформи: при изградњи се откривају режим мале потрошње, cgroup CPU квота и локални NUMA чвор, па се аутоматски прелази на чекање прекида, избегавају кернелске нити за пулинг, а кружни редови се алоцирају на локалном чвору; блокирајуће нити се пребацују у штедљивији режим према платформи (позадински ниво услуге на macOS-у, EcoQoS на Windows-у, ограничавање на скуп енергетски ефикасних језгара на Linux-у), а ова подешавања се могу преиначити помоћу `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` и `HIO_NO_NUMA_LOCAL`.
- Ortogonalna projekcija kapaciteta: mrežna osnova, striminši prenos, datogrami, lokalni domenski soketi, čitanje i pisanje fajlova, rezolucija domena, šifrovani prenos i hypertekst zahtevi dekupljuju se međusobno, karakteristike se uključuju po potrebi, nula overheada pri compile-u za module koji nisu aktivirani.
- Čista zakupanja vlasništva: celokupan stek se zasniva na modelu zakupanja vlasništva i upravljanog prozora sa nula kopiranja, šifrovani tokovi koriste enkripciju i dekripciju u mestu bez dvostrukog bafera i podržavaju istovar u jezgro, zahtevni endžin koristi inline ključe sajta i pregled vektora širine reči.

## Hijerarhijska struktura paketa

Projekat obuhvata 33 člana radnog prostora: 30 jezgrskih crate-ova podeljenih u sedam grupa (ugovori, baza, POSIX osnove, backend, rasporeda, domena i fasada), uz dodatni međuruntime evaluacioni paket `hio_bench`, nezavisnu referencu za poređenje slobodne memorije `hio_bench_mem` i Ctrl+C adaptivni paket `hio_ctrl_c`.

1. Уговорни слој: `hio_trait` (протокол растављања бафера, хардверска топологија, буђење између језгара и ортогонални трејтови драјвера).
2. Темељни слој: `hio_slab` (интрузивне повезане листе и табеле слотова микространица), `hio_buf` (растављање сирових показивача, неатомички бафери исечака, меморијски базени у пет нивоа и општи комбинатори токова), `hio_queue` (кружни бафери у дељеној меморији без закључавања, за рад између процеса, табеле слотова са секвенцијским закључавањем и синхронизација чекањем на адресу).
3. POSIX osnovni sloj: `hio_posix` (POSIX omotač zajednički za Linux i macOS backendove), `hio_linux_sys` (sistemski primarni zajednički za dve Linux event petlje), `hio_fsblock` (blokujuci fajl engine, generisanje preusmeravanja fajl drajvera putem `fs_driver_impl!`), `hio_reactor` (engine spremnosti zajednički za dve POSIX event petlje, generisanje preusmeravanja socket drajvera putem `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` i `uds_driver_impl!`).
4. Backend sloj: `hio_uring` (nulto omotače, direktno povezivanje na `io_uring` prsten, višestruki shot čekaoci dele `multishot` mašinu stanja), `hio_linux` (automatska adaptacija `io_uring` i `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, čisto memorijski deterministički haotični testni backend `hio_mock` i bare-metal backend `hio_bare`. Socket i fajl drajveri za `hio_epoll` i `hio_mac` generisu makroi osnovnog sloja; zadržani su samo event petlja, javni ručke i platformski sistemski pozivi.
5. Слој распоређивања: `hio_exec` (петља догађаја на једном језгру и базен блокирајућих нити са лењим покретањем), `hio_sync` (синхронизационе примитиве уграђене у стек, без алокација на гомили), `hio_mesh` (мрежа канала између језгара са лењом алокацијом по потреби), `hio_chan` (блокирајући и асинхрони канали без закључавања).
6. Domenski sloj: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` i `hio_req`.
7. Fasadni sloj: `hio_macro` (proceduralni makro sa nulom zavisnosti, isključivo standardna biblioteka) i vrhovni statički sastavni fasadni modul `hio` (naziv paketa i naziv biblioteke su oba `hio`, unutrašnji simboli za podešavanje i povezivanje su skriveni pomoću `#[doc(hidden)]`, karakteristika `idle-poll` zadržana je isključivo u ovom fasadnom sloju).
8. Адаптерски слој: `hio_ctrl_c` (закључавање анкетирања `Ctrl+C` изнад фасаде, зависи од `signal` функције `hio`).
9. Evaluacioni paket: `hio_bench` (međuruntime referentni testovi performansi) i `hio_bench_mem` (dokaz memorije slobodnih veza u izolovanom procesu).

## Korišćenje i interfejsi

Декомпозицију задатака и еволуцију архитектуре погледајте у [issue](https://atomgit.com/net3/hio/tree/main/issue)。Назив фасадног пакета је `hio`, а назив библиотеке је `hio`。

Фасада подразумано омогућава само `macro`; једно-језгро пример испод захтева омогућавање `req` карактеристике (имплицитно доноси `tcp`, `dns`, `tls`, `fs`), много-језгро пример захтева омогућавање `tcp`.

Jednostavni primer pokretanja na jednom jezgru:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Креира клијента и покреће HTTPS захтев, чита комплетно тело одговора
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Нови интерфејс

Фасада `hio::tcp` доноси нове корисне функције засноване на тренутном језгру, без ручног стварања `NetCore`-а:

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

- `listen` / `listen_reused`: везује адресу за слушање на тренутном језгру, други омогућава поновно коришћење адресе.
- `connect`: везивање на нумеричку адресу.
- `connect_host`: директно везивање на IP литерал; доменски назив се резолвира интерлевираним A/AAAA упитима, а свака адреса учествује у трци са временским офсетом — неисправна фамилија или мртва адреса коштају само дио једног RTT-а.
- `hio::dns::current_resolver` / `try_current_resolver`: преузимање линијског резолвера тренутног језгра.

На страни бафера и фајлова додата су два нова сучеља:

- `hio::buf::ReadRentExt::append(buf)`: директно читање у преостали капацитет `Vec`-а и проширење дужине; када је преостали капацитет нула, врати се `Ok(0)` без интермедијарне алокације.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: писање са позиционирањем пребацује се на заједничког примача, бекенд се подноси на експлицитни офсет, тако да више писања на непреклапајуће интервале може истовремено бити у току.

За `Ctrl+C` / `SIGTERM` опсервирање погледајте посебан crate [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c).

Primer simetričnog nadgledanja na više jezgara (nula overheada za redove preko jezgara):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Везује и поново користи слушајућу адресу
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Управљање прозором пријема, затим нула-копија повратно писање без промене
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```
