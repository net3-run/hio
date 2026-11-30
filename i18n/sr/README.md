# hio

Krosplatformski asinhroni runtime sa jednom niti po jezgru i malom potrošnjom memorije, specijalno dizajniran za storidžine i mrežni prenos putem više putanja.

Svako izvršno jezgro nezavisno pokreće privatnu petlju događaja i memorijski bazen, eliminišući atomske operacije i takmičenje za brave na vrućoj putanji, i automatski vraća neiskorišćenu fizičku memoriju operativnom sistemu nakon što se slegne talas visokog obima konkurentnosti.

## Ključne karakteristike

- Једнојезгашко распоређивање: заглавље задатка са помакнутим бројачем од 56 бајтова, фиксни прст спремних од 2 KB у комбинацији са интрузивним списком прелива, хијерархијско временско кочање са битмапом од 4 KB, резидентна меморија једне језгре испод 64 KB, нула атомских инструкција на топлом путу.
- Elastično prikupljanje fizičkih stranica: 4 KB tabela slota za mikrostraniče sa dvostrukom bitmapom uz monotonu donju granicu generacije za sprečavanje pogrešnih pogodaka, petostepeni bazen bafera sa poravnanjem stranica automatski vraća fizičku memoriju prema kliznom nivou, korisnička memorija za sto hiljada neiskorišćenih konekcija manja od 13 MB.
- Нативни драјвери за све платформе: Linux на савременим кернелима (5.1+) подразумевано користи `io_uring` и задржава пребацивање посла на кернел, док се на старијим кернелима или у ограниченим контејнерима аутоматски враћа на `epoll`; бекенд се може задати помоћу `RuntimeBuilder::backend` / `Backend` или `HIO_LINUX_BACKEND`, а стварни бекенд проверити помоћу `Runtime::backend()`; macOS се прилагођава нивоима услуге за велика и мала језгра и наговештајима броја бајтова догађаја; Windows обједињује пробе одзива нулте дужине и прстен улаза/излаза без нити. Свака платформа има засебан пакет и изоловану компилацију.
- Аутоматско подешавање према платформи: при изградњи се откривају режим мале потрошње, cgroup CPU квота и локални NUMA чвор, па се аутоматски прелази на чекање прекида, избегавају кернелске нити за пулинг, а кружни редови се алоцирају на локалном чвору; блокирајуће нити се пребацују у штедљивији режим према платформи (позадински ниво услуге на macOS-у, EcoQoS на Windows-у, ограничавање на скуп енергетски ефикасних језгара на Linux-у), а ова подешавања се могу преиначити помоћу `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA` и `HIO_NO_NUMA_LOCAL`.
- Ortogonalna projekcija kapaciteta: mrežna osnova, striminši prenos, datogrami, lokalni domenski soketi, čitanje i pisanje fajlova, rezolucija domena, šifrovani prenos i hypertekst zahtevi dekupljuju se međusobno, karakteristike se uključuju po potrebi, nula overheada pri compile-u za module koji nisu aktivirani.
- Čista zakupanja vlasništva: celokupan stek se zasniva na modelu zakupanja vlasništva i upravljanog prozora sa nula kopiranja, šifrovani tokovi koriste enkripciju i dekripciju u mestu bez dvostrukog bafera i podržavaju istovar u jezgro, zahtevni endžin koristi inline ključe sajta i pregled vektora širine reči.

## Бенчмарк перформанси

Упоредимо са `tokio`, `smol`, `compio`, `monoio` и библиотекама за канале, редове и бајтовске буфере на 11 стварним машинама, покривајући Linux (x86_64, aarch64), macOS и Windows, укупно 100 упоредивих сценарима.

Геометријска просечна убрзања у односу на најбољу конкуренцију (веће од 1 значи да је hio брже):

| Платформа | Број машина | Убрзање |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Синхронизационе примитиве, резолуција доменских имена, сигнали, тајмери и изведу задатака имају јасну предност; мрежни ехо малих пакета и табела слотова и даље заостају, разлике и ставки за унапређење забележене су у [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Класификовани збирни преглед, упоређење по сценарију и детаљи по машини доступни су у [Извештају о бенчмарку](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Hijerarhijska struktura paketa

Пројекат обухвата 31 члана радног простора: шест слојева и основни POSIX слој чине укупно 30 основних крејтова, а ту је и пакет за бенчмарк тестирање различитих окружења извршавања `hio_bench`.

1. Уговорни слој: `hio_trait` (протокол растављања бафера, хардверска топологија, буђење између језгара и ортогонални трејтови драјвера).
2. Темељни слој: `hio_slab` (интрузивне повезане листе и табеле слотова микространица), `hio_buf` (растављање сирових показивача, неатомички бафери исечака, меморијски базени у пет нивоа и општи комбинатори токова), `hio_queue` (кружни бафери у дељеној меморији без закључавања, за рад између процеса, табеле слотова са секвенцијским закључавањем и синхронизација чекањем на адресу).
3. Основни POSIX слој: `hio_posix` (POSIX омотаци заједнички за Linux и macOS бекенде), `hio_linux_sys` (системске примитиве заједничке за две Linux петље догађаја), `hio_fsblock` (механизам за блокирајуће операције над датотекама), `hio_reactor` (механизам за обраду спремности заједнички за две POSIX петље догађаја).
4. Слој бекендова: `hio_uring` (директан приступ `io_uring` прстеновима без омотача), `hio_linux` (аутоматско прилагођавање `io_uring` и `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, бекенд `hio_mock` за детерминистичко хаос-тестирање искључиво у меморији и бекенд `hio_bare` за рад директно на хардверу.
5. Слој распоређивања: `hio_exec` (петља догађаја на једном језгру и базен блокирајућих нити са лењим покретањем), `hio_sync` (синхронизационе примитиве уграђене у стек, без алокација на гомили), `hio_mesh` (мрежа канала између језгара са лењом алокацијом по потреби), `hio_chan` (блокирајући и асинхрони канали без закључавања).
6. Доменски слој: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` и `hio_req`.
7. Фасадни слој: `hio_macro` (процедурални макро који користи искључиво стандардну библиотеку и нема зависности) и фасада највишег нивоа за статичко састављање `hio`.
8. Пакет за евалуацију: `hio_bench` (бенчмарк тестирање различитих окружења извршавања).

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
