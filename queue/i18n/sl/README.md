# hio_queue

Lock-free vrste in komponenta medprocesnega skupnega pomnilnika v hio runtime-u. Zagotavlja omejene obroče, izmenjavo s kapaciteto 1, neomejene segmentirane vrste, invazivno verigo ter obroče in slab s stranicami na skupnem pomnilniškem preslikavi. Na strani prebujanja ponuja trostansko zastavico, odlašanje z upoštevanjem topologije, procesno čakanje na naslov ter medprocesne gonilnike futex in wait-on-address.

Vrste uporabljajo izključno atomarne operacije in sistemskate klice platforme ter ne držijo globalnih kljuk. Procesni obroči, enoredne in segmentirane vrste so v celoti vključene v vmesnik `RawQueue`; izbirec in logika čakanja ne morata razlikovati posameznih tipov vrst.

## Zmogljivostna ocena

${ ./bench.md }

## Ključne lastnosti

- Izolacija predpomnilniške vrstice: `CachePad` poravnava na velikost predpomnilniške vrstice ciljne arhitekture (x86_64, aarch64, arm64ec, powerpc64 = 128 B); kazalca proizvajalca in potrošnika sta na ločenih vrsticah, kar prepreči navidezno skupno uporabo.
- Omejeni obroči: polje rež v `SpscRing`, `MpscRing` in `MpmcRing` je razporejeno po logični kapaciteti; številke vozovk preskakujejo neuporabljene zaključne lege na vsakem krogu; proizvajalec na hitri poti ne bere kazalca potrošnika. `SpscRing` in `LazySpscRing` podpirata pošiljanje in izvlečenje po paketih, `MpscRing` podpira paketno izvlečenje; `LazySpscRing` pred prvim zapisom ne dodeli pomnilnika za reže.
- Enoredna izmenjava: `OneSpsc` uporablja eno režo in atomarno stanje besede, `OneMpsc` in `OneMpmc` uporabljata dve reži in vozovke; logična kapaciteta je fiksno 1, shranjevanje je vgrajeno (inline), brez dodelitve kopita.
- Segmentirane vrste: kapaciteta `SpscSeg`, `MpscSeg` in `MpmcSeg` ni omejena. Bloki SPSC in MPSC imajo 128 rež, bloki MPMC pa 63 rež; prebrani bloki vstopijo v rezervni bazen, v stabilnem stanju se alokator ne kliče ponovno. Vsaka reža MPMC nosi stanja `WRITE`, `READ`, `DESTROY`; celoten blok odklene zadnji berec; proizvajalec s CAS prevzame vozovko, proizvajalec zadnje uporabljene rež namesti naslednji blok pred zapisom vrednosti, potrošnik vzame samo objavljene reže, zato počasni proizvajalec pri iskanju bloka ne prečka že odklenjenih blokov. Neomejen MPMC vključuje še `MpmcShardSeg`, razdeljen po nizih proizvajalcev: 16 neodvisnih `MpmcSeg` kanalov, vsak s celotnim protokolom odklanjanja; proizvajalci in potrošniki se ne več borijo za isto vrsto vozovk; potrošniki po `used` bitnem naboru pregledujejo samo uporabljene kanale. Razdeljeni kanali se namestijo po potrebi, vsak kešira le 1 / 2 rezervna bloka; prazen kanal `MpscShardSeg` / `MpmcShardSeg` znaša približno 1,2 KB / 0,9 KB (`u64` obremenitev), enokanalni `SegFifo` približno 2,0 KB / 1,4 KB; neuporabljeni kanali ne dodelijo blokov sporočil, vsak uporabljeni kanal dodeli ovoj kanala in prvi blok šele ob prvem pošiljanju (`u64`: ovoj 512 B, blok 2072 / 1024 B).
- Invazivni MPSC: `IntrusiveMpsc` vgradi `MpscNode` v poslovni objekt; vstavljanje v vrsto je en `swap`, izvlečenje vrne `PopRes::Item`, `PopRes::Empty` ali `PopRes::Busy`; `drain_batch` obdeluje vozlišča po paketih.
- Zastavica prebujanja: `AwakeFlag` vzdržuje trostansko stanje `IDLE`, `NOTIFIED`, `AWAKE`; `mark_notified` se takoj vrne, ko je cilj že buden; če je tuje prebujanje še v teku, najprej počaka, da se prevzem dokonča; ob razveljavitvi ponovno prevzame in sproži sistemski klic. `reset_to_idle` vrne prebujanje, ki se tekmuje s spanjem, da se prepreči izguba prebujanja.
- Združena miza za spanje: `SleepGate` združi stanje upravljanja, izpolnitev predpomnilniške vrstice in par `light_barrier` / `heavy_barrier` na enem mestu, skupno za izbirca, jedro runtime-a in UI zanko. Stanja so `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: po prevzemu najprej stoji na `PENDING`, ob uspešnem prebujanju postavi `SIGNALED`, ob neuspehu se vrne na `ARMED`; zato stran, ki vidi v-teku prevzem, počaka na njegovo dokončanje, namesto da nedokončano prebujanje obravnava kot obveščeno. `AwakeFlag` ob neuspešnem prebujanju razveljavi bit `NOTIFIED`, ponovni poskusi pa ne bodo ovirani s prejšnjo lastno oznako.
- Enkratna izmenjava: `oneshot` z enim `fetch_or` objavi vrednost in prebudi; prejemnik jo s samim enim prebranjem odvzame. Podpira blokiranje, asinhrono, rok in preklic.
- Odlašanje in parkiranje: `Backoff` in `BackoffCfg` napredujeta po dvojnem proračunu vrtenja in odstopa; privzete vrednosti se izberejo po arhitekturi in številu razpoložljivih CPU-jev, `set_cfg` lahko prepisuje globalno nastavitev. Modul `park` ponuja procesno `wait`, `wait_timeout`, `wake_one`, `wake_all` ter `Doorbell` s pariranimi asimetričnimi ogradami.
- Vmesnik surove vrste: `RawQueue` združuje pošiljanje, izvlečenje, dolžino in poizvedbo kapacitete; `RawSelectQueue` s `try_select` pridobi žeton, s `read_token` premakne elemente; MPMC izvedba prevzame režo v fazi izbire.
- Otišček postavitve glave skupnega pomnilnika se izračuna s lokalnim FNV-1a; skupni obroči in slab ne uporabljajo knjižnice za raščanje; `ihash` se uporablja samo za keš čakalne tabele poimenovanih semaforjev na Windowsu.
- Medprocesno čakanje: `OsSharedPark` izvede `SharedPark` iz [hio_trait](https://atomgit.com/net3/hio/blob/main/trait/src/shm.rs); macOS uporablja `os_sync_wait_on_address`, Linux pa `FUTEX_WAIT_BITSET` z rokom na monotono uri. `ShmParkTable` in `ShmParkCtx` postavita čakalno številčno tablo v skupno preslikavo in po osnovnem naslovu preslikave izračunata odmike.
- Skupni pomnilniški obroči in slab: `ShmSpscRing` in `ShmMpscRing` notranje kazalnike izražata kot odmike bajtov od osnovnega naslova preslikave, kar omogoča pripne na različnih virtualnih naslovih v različnih procesih; `ShmPagedSlab` s fiksnimi stranicami, bitnim naborom in generacijskim seqlock omogoča branje posnetkov.

## Upravljanje lastnosti

| Ime lastnosti    | Aktivirano skupaj                          | Nove zmogljivosti                                                                                                             |
| --------- | --------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `default` | `std`, `shm`                      | Hkrati vklopi spodnji dve                                                                                                     |
| `std`     | `hio_trait/std`, `thiserror?/std`, `libc`, `ihash` (samo Windows) | Procesno čakanje na naslov in zvonček (`park`, `Doorbell`, `OsSharedPark`), enkratna izmenjava `Oneshot`, pretvorba `ShmError` v `std::io::Error` ter odkrivanje konfiguracije odlašanja po številu CPU-jev; čakalna tabela poimenovanih semaforjev za ciljno platformo Windows uporablja `ihash` |
| `shm`     | Uvedba `thiserror` | `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmError`, `ShmSlabHdr` in konstante `TAG_LIVE` / `TAG_RETIRED` / `GEN_MAX` |

Ko je `std` izklopljeno (`--no-default-features`), se celoten paket prevaja z `#![no_std]` + `alloc`: procesni obroči, enoredne vrste, segmentirane vrste, invazivni MPSC, `Backoff`, `AwakeFlag` in `ShmParkTable`/`ShmParkCtx` ostanejo na voljo; faza odstopa odlašanja se zmanjša na `core::hint::spin_loop()`, ograde pa uporabljajo čisto strojno `fence`; `park`, `Doorbell`, `OsSharedPark` in pretvorba v `std::io::Error` se odstranijo. Izklop `shm` odstrani še skupne pomnilniške obroče, skupni slab, `ShmError` in odvisnost od `thiserror`; odvisnostno drevo takrat ne vsebuje `std`, `libc` niti `windows-sys`.

## Postavitev datotek

Samo izvedbe, na katere se zunanje klicanje sklicuje po poti, ohranjajo `pub mod` (`backoff`, `barrier`, `park`, `spin_stats`); ostali moduli so zasebni, javne postavke se izvozijo ravno iz korena crate-a.

- `src/lib.rs`: deklaracije modulov, upravljanje lastnosti in javni izvozi.
- `src/raw.rs`: traita `RawQueue` in `RawSelectQueue`.
- `src/pad.rs`: ovitek `CachePad` za poravnavo na predpomnilniško vrstico.
- `src/lap.rs`: aritmetika vozovk in preslikava rež za omejene obroče.
- `src/spsc_ring.rs`: omejen SPSC obroč in varianta s leno dodelitvijo.
- `src/mpsc_ring.rs`: omejen MPSC obroč.
- `src/mpmc_ring.rs`: omejen MPMC obroč.
- `src/one.rs`: SPSC, MPSC in MPMC vrste s kapaciteto 1.
- `src/seg_spsc.rs`: neomejena SPSC segmentirana vrsta.
- `src/seg_mpsc.rs`: neomejena MPSC segmentirana vrsta, enovita veriga vozovk, medproizvajalčevo globalno FIFO.
- `src/seg_shard.rs`: mehanizem kanalov, skupen MPSC in MPMC razdeljenim vrstam: keš niznih kanalov, lena namestitvena tabela s 16 režami, tekmovalna prva namestitev, odklanjanje rezervnih blokov, raziskovanje z bitnim naborom in uničenje (`std` lastnost).
- `src/seg_mpsc_shard.rs`: neomejena MPSC, razdeljena po nizih proizvajalcev, 16 neodvisnih `MpscSeg` kanalov, FIFO v istem nizu, neposredovano med nizi (`std` lastnost).
- `src/seg_mpmc.rs`: neomejena MPMC segmentirana vrsta, enovita veriga vozovk, medproizvajalčevo globalno FIFO.
- `src/seg_mpmc_shard.rs`: neomejena MPMC, razdeljena po nizih proizvajalcev, 16 neodvisnih `MpmcSeg` kanalov, potrošniki pregledujejo vse kanale; FIFO v istem nizu, neposredovano med nizi (`std` lastnost).
- `src/intrusive.rs`: invazivna MPSC vrsta in vozlišče.
- `src/awake.rs`: trostanska zastavica prebujanja.
- `src/sleep_gate.rs`: spanja miza `SleepGate` s stanjem v-teku prevzema `PENDING`.
- `src/oneshot.rs`: enkratna enovrednostna izmenjava `OneshotTx`, `OneshotRx` in `oneshot` (`std` lastnost).
- `src/backoff.rs`: odlašanje z vrtenjem in odstopom.
- `src/park.rs`: procesno čakanje na naslov, prebujanje in zvonček (`std` lastnost).
- `src/barrier.rs`: pomnilniške ograde na mejah prebujanja. `light_barrier` / `heavy_barrier` tvorita asimetrični par (Linux: registracija hitrega `membarrier` → na vroči poti brez strojnih ograj; Windows: `compiler_fence` + hladna pot `FlushProcessWriteBuffers`); `sc_fence` je enojna trda ograja za simetrični SC protokol; `light_barrier_free` poroča, ali je svetla polovica lokalnega asimetričnega protokola prostostrojna (poklicatelj po tem izbere med obema protokoloma).
- `src/park_shared.rs`: medprocesni gonilnik `SharedPark` (`std` lastnost) in skupne čakalne tabele, uporabne brez `std`.
- `src/shm_ring.rs`: skupni pomnilniški SPSC in MPSC obroči (`shm` lastnost).
- `src/shm_slab.rs`: skupni pomnilniški slab s stranicami (`shm` lastnost).
- `src/error.rs`: `ShmError` (`shm` lastnost).

## Uporaba in vmesniki

Procesni obroči, enoredne vrste in segmentirane vrste vsi izvajajo `hio_queue::RawQueue`. Po uvozu traita uporabite `try_push` in `try_pop`. `LazySpscRing` izvaja samo `RawQueue`; ostali omejeni obroči, enoredne vrste in segmentirane vrste izvajajo tudi `RawSelectQueue` za dvostopenjsko izbiranje.

### Omejeni obroči

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
ring.try_push(1_u32).unwrap();
assert_eq!(ring.try_pop(), Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(ring.push_batch(&mut src), 2);
```

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` ustvarijo vrsto z logično kapaciteto `cap`.

`SpscRing` in `LazySpscRing` ponujata `push_batch` in `pop_batch`; `MpscRing` ponuja `pop_batch`. `LazySpscRing` pred prvim zapisom ne dodeli polja rež; `is_allocated` poroča o tem stanju.

`MpscRing` in `MpmcRing` objavita elemente s stombom `Release` in asimetričnima ogradama (svetla ograja na strani proizvajalca, težka ograja na strani parkiranega), parirano z detekcijo prazne vrste izbiralca; potrošniška stran `MpscRing` piše samo v lastno keširano besedo, brez CAS.

### Enoredna izmenjava in segmentirane vrste

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
seg.push(2_u32);
assert_eq!(seg.try_pop(), Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` ne sprejemajo kapacitete; logična kapaciteta je fiksno 1, stanje in reže so vgrajene v strukturo.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` ustvarijo neomejene vrste. `push` ne vrne neuspeha; `trim_spare` sprosti bloke v rezervnem baze in vrne število. Trije tipi vrst imajo številke rezervnih blokov oziroma 1, 8 in 4.

### Invazivna vrsta

```rust
use core::ptr::NonNull;
use hio_queue::{IntrusiveMpsc, MpscNode, PopRes};

let queue = IntrusiveMpsc::new();
let mut node = MpscNode::new();
// VARNOST: vozlišče je izključno in naslov ostane veljaven do izvlečenja iz vrste
unsafe { queue.push(NonNull::from(&mut node)) };
match unsafe { queue.try_pop() } {
  PopRes::Item(_) => {}
  PopRes::Empty => {}
  PopRes::Busy => {}
}
```

`IntrusiveMpsc::new` na kopitu dodeli eno stubno vozlišče. `push` sproti vozlišče z enim `swap`; `try_pop` vrne `PopRes::Busy`, ko proizvajalec še ni dokončal sprota; `drain_batch(limit, on_item)` pri `Busy` vrte in pod enojno-potrošniško omejitvijo izvleče po paketih ter vrne število.

### Prebujanje, odlašanje in parkiranje

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Pošiljatelj: vrne true, ko je cilj že buden, brez sistema klica; če je v-teku prebujanje nedokončano, pošlje sistemski klic sam
let already_awake = flag.mark_notified();
// Ciljna zanka: objavi IDLE, vrne, ali obstaja prebujanje v konfliktu z njo
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

`new` v `AwakeFlag` vrne stanje `AWAKE`; `set_awake` počisti čakajoča obvestila; `reset_to_idle` pred spanjem objavi `IDLE`. `mark_notified` zabeleži prebujanje in poroča, ali je tokratni sistemski klic nujen: ko je cilj buden, vrne pravo; ko je nastavljen samo bit `NOTIFIED`, pomeni, da je klic drugega pošiljatelja še v teku — najprej omejeno vrtenje z odstopom, dokler se dokonča; če cilj preide v `AWAKE`, se šteje kot dostavljeno; če pa se prevzem razveljavi, se ponovno prevzame in vrne napač, da poklicatelj sproži sistemski klic.

`BackoffCfg::new(spin_limit, yield_limit)` določi proračun; `Backoff::new` uporabi trenutno globalno nastavitev, `with_cfg` uporabi eksplicitno nastavitev, `with_profile` sprejme globine vrtenja in odstopa, izpeljane iz `HardwareProfile`; `for_selector_wait` služi za blokno čakanko izbiralca. `spin`, `snooze`, `yield_now` napredujejo zaporedje; `is_done` poroča o izčrpanosti proračuna; `reset` ponovno začne. `set_cfg` prepisuje procesno nastavitev; `active_cfg` vrne veljavno nastavitev.

`wait`, `wait_timeout`, `wake_one`, `wake_all` v modulu `hio_queue::park` delujejo na `AtomicU32`. `Doorbell` ponuja `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` in `park_until`.

### Vmesnik surove vrste

`RawQueue` določa `Item` in `IS_BOUNDED` ter ponuja naslednje metode:

- `unsafe try_push_ptr`: premakne element iz kazalca; ob uspehu se lastnost prenese v vrsto.
- `try_push`, `try_push_one`: pošiljanje po vrednosti, ob neuspehu vrne izvirno vrednost. `try_push_one` preiskuje samo enkrat: poln obroč takoj neuspe, ne poganja pa odstopa vrtenja za blokirajočega pošiljatelja pri polnem obroču, da asinhrono pošiljanje in `try_send` lahko sama upravljalata proračun ponovnih poskusov.
- `try_pop`, `try_pop_final`, `try_pop_cached`: izvleče element; zadnji dve služita ponovni preverki na poteh čakanja in izbire.
- `len`, `cap`, `is_empty`, `is_full`: poizvedba dolžine in kapacitete; `cap` neomejene vrste vrne `None`.

`RawSelectQueue` doda `Token` in `CLAIM_ON_SELECT` ter ponuja:

- `try_select`: poskusi izbrati naslednji berljiv element in vrne žeton; ko je `CLAIM_ON_SELECT` pravo, hkrati prevzame režo.
- `unsafe read_token`: po žetonu odstrani element.
- `unsafe drop_token`: zavre neprebran žeton prevzete rež; potreben, ko je `CLAIM_ON_SELECT` pravo.

`MpmcRing`, `OneMpmc` in `MpmcSeg` imajo `CLAIM_ON_SELECT` nastavljeno na pravo, vse ostale izvedbe na napač.

`CachePad<T>` vrednost poravna na predpomnilniško vrstico; `CachePad::new` konstruira, `into_inner` izvleče notranjo vrednost.

### Medprocesno čakanje

`OsSharedPark` izvaja `wait_u32`, `wake_one` in `wake_all` vmesnika `hio_trait::SharedPark`. macOS s `dlsym` razrešuje `os_sync_wait_on_address`; Linux uporablja `FUTEX_WAIT_BITSET` z rokom na monotono uri; Miri uporablja procesno tablo; ostali sistemi vrnejo `Unsupported`.

`ShmParkTable<BUCKET>` je čakalna številčna tabela, locirana v glavi skupnega območja, s `magic`, `region_hash` in `wait_cnt_li`; `init_in_place(region_hash)` dokonča inicializacijo. Vsaka beseda košarice v zgornjih 16 bitih nosi vrteči epoh, v spodnjih 16 pa število čakalcev za tekoči epoh; `waiter_epoch` in `waiter_count` vsak bere svojo polovico; `pack_waiter(epoch, cnt)` spakuje po tej postavitvi. Medprocesno čakanje na Windowsu vrte 16 poimenovanih semaforjev po `epoch & 15`; različni naslovi v isti košarici si ne jemljejo prebujenja drug drugemu.

`ShmParkCtx { table, base_addr }` veže čakalno tablo na osnovni naslov preslikave trenutnega procesa; `rel_offset` atomarni naslov pretvori v odmik znotraj preslikave.

### Skupni pomnilniški obroči in slab s stranicami

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

Osnovni naslov skupnega območja za `ShmSpscRing` in `ShmMpscRing` je poravnan vsaj na 128 B; `ShmRingHdr`, `ShmProducerLine`, `ShmConsumerLine` ležijo na odmikih 0, 128 in 256. Tip elementa za oba obroča in `ShmPagedSlab` zahteva `Copy`.

Konstrukcija in pripne:

- `required_byte_len(cap)` vrne točno število bajtov.
- `init_in_slice` inicializira v zapestnem rezku.
- `unsafe init_raw` inicializira na sirovem kazalcu preslikave.
- `unsafe attach_raw` in `unsafe attach_shm` pripnejo na že inicializirano preslikavo; `attach_shm` sprejme `hio_trait::ShmRegion`.

`ShmSpscRing` ponuja `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap`. `ShmMpscRing` ponuja `try_push`, `try_pop`, `len`, `is_empty`, `cap`.

SPSC obroč loči stanje proizvajalca in potrošnika, primeren je za en obroč na delavni proces (PID). MPSC obroč predpostavlja medproizvajalsko zaupanje: če proizvajalec po prevzemu `tail`, a pred objavo `slot.turn` pade, potrošnik ostane na nepopolnjeni reži.

`ShmPagedSlab` reže dodeli v fiksno vnaprej preslikanem območju; ponuja `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` in `for_each_live`.

Stanje rež označujejo `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, `TAG_RETIRED`; ko generacija doseže `GEN_MAX`, se trajno upokoji. `ShmHandle` spakuje številko stranice, številko rež in generacijo; ponuja `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` in `from_u64`.

`ShmError` vsebuje `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` in `SlabFull`. `ShmSlabHdr` in `ShmSlabSlot` sta izvojeni glava slabu in struktura rež.

## Podrobnosti zmogljivostne ocene

${ ./bench/detail.md }
