# hio_queue

hio se runtime lock-vryste stoele en oor-proses gedeelde-geheue-komponent. Dit bied begrensde ringe, kapasiteit-1 oordrag, onbegrensde segmentstoele, invasiewe lyse, asook ringe en geblaaide slabs op gedeelde-geheue-kaartings. Die opwekking-kant bied driedruk-vlagge, topologie-bewuste uitstallings, binne-proses adres-wagte, sowel as oor-proses futex- en wag-op-adres-drywers.

Stoele gebruik slegs atomaire operasies en platform-stelselaanroepes en hou geen globale sleutels nie. Binne-proses ringe, enkelspoel- en segmentstoele word uniform in die `RawQueue`-koppelvlak geïmplementeer; selektores en waglogika hoef nie spesifieke stooletipes te verskil nie.

## Prestasie-evaluering

${ ./bench.md }

## Kernkenmerke

- Kasry-afskakeling: `CachePad` lyn op volgens die teikenargitektuur se kasry (x86_64, aarch64, arm64ec, powerpc64 is 128 byte); produkent- en verbruikerkoerses is op verskillende ry geplaas om valse deelname te voorkom.
- Begrensde ringe: Die spoelarrays van `SpscRing`, `MpscRing`, `MpmcRing` word volgens logiese kapasiteit gelê uit; ticketnommers skuif onbenutte stertposisies per omloop oor; produsentes lees op die vinnige pad nie die verbruiker-kopies. `SpscRing` en `LazySpscRing` ondersteun bondel-gestoorde en -ontstoorde, `MpscRing` ondersteun bondel-ontstoorde; `LazySpscRing` allokereer geen spoelgeheue vóór die eerste skryf nie.
- Enkelspoel-oordrag: `OneSpsc` gebruik 'n enkelspoel met 'n atomaire statuswoord; `OneMpsc` en `OneMpmc` gebruik 'n dubbelspoel met ticketnommers; logiese kapasiteit is vas op 1, stoor is ingebou, geen hoopgeheue word toegewys nie.
- Segmentstoele: Die kapasiteit van `SpscSeg`, `MpscSeg`, `MpmcSeg` is onbegrens. SPSC- en MPSC-blokke het 128 spoele; MPMC-blokke het 63 spoele. Blokies wat uitgelees is, gaan na die reservatiereserwe; in stabiele toestand word die allokator nie herhaaldelik aangeroep nie. Elke MPMC-spoel het `WRITE`, `READ`, `DESTROY`-state; die laaste leser herwin die hele blok. Produsentes gebruik CAS om ticketnommers te bewaar; die produisent van die laaste beskikbare spoel instaleer die opvolgblok vóór die waarde geskryf word; verbruikers pak slegs gepubliseerde spoele op, dus oorloop 'n stadige produisent nie reeds herwonne blokke nie. Onbegrens MPMC het addisioneel 'n per-produsentdraad-geshardde `MpmcShardSeg`: 16 onafhanklike `MpmcSeg`-bane, elkeen behou die volle herwinningsprotokol; produsentes en verbruikers verdeel nie meer dieselfde ticketnommer-ry nie. Verbruikers skandeer slegs gebruikte bane via die `used`-bitkaart. Geshardde bane word by die vereiste geïnstalleer; elkeen bewaar slegs 1 / 2 reserweblokke. Leë kanale se `MpscShardSeg` / `MpmcShardSeg` is sowas 1.2 KB / 0.9 KB (`u64`-lading); 'n enkele baan se `SegFifo` is sowas 2.0 KB / 1.4 KB. Ongebruikte bane allokereer geen boodskapblokke nie; elke gebruikte baan allokereer sy baan-hul en eerste blok eers by die eerste stuur (`u64`: hul 512 byte, blok 2072 / 1024 byte).
- Invasiewe MPSC: `IntrusiveMpsc` bedel `MpscNode` in besigheidsvoorwerpe; inry is 'n enkele `swap`; uity gee `PopRes::Item`, `PopRes::Empty` of `PopRes::Busy` terug; `drain_batch` verwerk knoppies in bondels.
- Opwekkingsvlag: `AwakeFlag` handhaaf die `IDLE`, `NOTIFIED`, `AWAKE` driedruk; `mark_notified` keer onmiddellik terug wanneer die teiken wakker is; as 'n ander stuur se opwekking nog onderweg is, wag eers tot die bewaring beslis is; word dit teruggetrek, word dit herbeë en 'n stelselaanroep geïnisieer; `reset_to_idle` gee opwekkings wat met inslaap kompeteer terug om opwekkings te voorkom om verlore te gaan.
- Gevoeide slaaphek: `SleepGate` bring hekstas, kasry-vulling en die `light_barrier` / `heavy_barrier`-paring in een plek bymekaar, gemeen deur selektores, runtime-kern en UI-lusse. State is `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: na bewaring staan dit eers by `PENDING`; net as opwekking suksesvol is, word dit `SIGNALED`; mislukking trek terug na `ARMED`. Dit verseker dat die party wat 'n onderweg-bewaring sien, wag tot dit beslis is, in plaas daarvan om 'n nie-gelewe-oplegting as reeds verwag te behandel. `AwakeFlag` trek die `NOTIFIED`-bit terug op opwekking-mislukking, sodat 'n herproef nie deur sy eie vorige merk geblokkeer word nie.
- Eenvoudige oordrag: `oneshot` publiseer die waarde en opwekking met 'n enkele `fetch_or`; die ontvanger lees een keer om dit te ontvang. Ondersteun blokkerende, asinchroniese, tydsverloop- en kansellasie-modusse.
- Uitstalling en parkering: `Backoff` en `BackoffCfg` bevorder op spin- en oopdraai-begrotings; standaardwaardes word volgens argitektuur en beskikbare CPU-aantal gekies; `set_cfg` kan die globale konfigurasie oorskryf. Die `park`-module verskaf binne-proses `wait`, `wait_timeout`, `wake_one`, `wake_all` en `Doorbell` met gepaarde onsimmetriese sperrings.
- Rou stooel-koppelvlak: `RawQueue` uniformiseer instoor, uittrek, lengte- en kapasiteitsnavrae; `RawSelectQueue` gebruik `try_select` om 'n token te kry, `read_token` om elemente te verplaas; MPMC-implementasies beset spoele in die seleksiefase.
- Die uitleg-vingerafdruk van gedeelde-geheue-klasse word plaaslik met FNV-1a bereken; gedeelde ringe en slabs gebruik geen hash-biblioteek nie; `ihash` word slegs vir die Windows-gebreekte signal-wagtafel-buffertoegang gebruik.
- Oor-proses wagte: `OsSharedPark` implementeer [hio_trait](https://atomgit.com/net3/hio/blob/main/trait/src/shm.rs) se `SharedPark`; macOS gebruik `os_sync_wait_on_address`, Linux gebruik `FUTEX_WAIT_BITSET` met monotonieke klok-tydstempels. `ShmParkTable` en `ShmParkCtx` plaas die wag-tellingstafel in die gedeelde kartering en bereken verskuiwings relatief aan die kartering-basis.
- Gedeelde-geheue ringe en slabs: `ShmSpscRing` en `ShmMpscRing` stel binnepunte as byte-verskuiwings relatief aan die kartering-basis voor; dit kan aan verskillende virtuele adresse in verskillende prosesse gekoppel word. `ShmPagedSlab` bied snaappunt-lees via vasblaaie, bitkaarte en generasie-seqlocks.

## Eienskapsbeheer

| Eienskapsnaam    | Gekoppelde aktivering                          | Nuwe vermoëns                                                                                                             |
| --------- | --------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `default` | `std`, `shm`                      | Aktiveer albei hieronder gelyktydig                                                                                                     |
| `std`     | `hio_trait/std`, `thiserror?/std`, `libc`, `ihash` (slegs Windows) | Binne-proses adres-wagte en deurklok (`park`, `Doorbell`, `OsSharedPark`), eenmalige oordrag `Oneshot`, `ShmError` na `std::io::Error`-omskakeling, asook CPU-aantal-gedrewe uitstallingskonfigurasie; Windows-gebreekte signal-wagtafel gebruik `ihash` |
| `shm`     | Voer `thiserror` in | `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmError`, `ShmSlabHdr` en `TAG_LIVE` / `TAG_RETIRED` / `GEN_MAX`-konstantes |

Wanneer `std` afgeskakel word (`--no-default-features`), word die hele pakket as `#![no_std]` + `alloc` gekompileer: binne-proses ringe, enkelspoelstoele, segmentstoele, invasiewe MPSC, `Backoff`, `AwakeFlag` en `ShmParkTable`/`ShmParkCtx` breek beskikbaar; die oopdraai-fase van uitstalling word teruggeslaan na `core::hint::spin_loop()`, sperrings volg suiwer hardeware `fence`; `park`, `Doorbell`, `OsSharedPark` en `std::io::Error`-omskakeling word verwyder. Wanneer `shm` ook afgeskakel word, word gedeelde-geheue ringe, gedeelde-geheue slab, `ShmError` en die `thiserror`-afhanklikheid verwyder; die afhanklikheidsboom bevat dan nie `std`, `libc` of `windows-sys` nie.

## Lê-uitleg

Slegs eksterne implementasies wat per pad verwys word, behou `pub mod` (`backoff`, `barrier`, `park`, `spin_stats`); oorblywende module is privaat; openbare items word uniform vanaf die crate-wortel plat geëksporteer.

- `src/lib.rs`: Modulverklarings, eienskapsbeheer en openbare eksportasies.
- `src/raw.rs`: `RawQueue` en `RawSelectQueue`-treit.
- `src/pad.rs`: Kasry-opliningsverpakker `CachePad`.
- `src/lap.rs`: Begrensde-ring ticketnommer-berekenings en spoelposisie-kaart.
- `src/spsc_ring.rs`: Begrensde SPSC-ring en versuimde toewysing-variant.
- `src/mpsc_ring.rs`: Begrensde MPSC-ring.
- `src/mpmc_ring.rs`: Begrensde MPMC-ring.
- `src/one.rs`: Kapasiteit-1 SPSC-, MPSC- en MPMC-stoele.
- `src/seg_spsc.rs`: Onbegrensde SPSC-segmentstoel.
- `src/seg_mpsc.rs`: Onbegrensde MPSC-segmentstoel, enkelticket-ketting, globale FIFO oor produsentes.
- `src/seg_shard.rs`: Geskubde-voertuigmeganisme gedeel deur MPSC- en MPMC-voertuigstoele: draad-voertuig-buffertoegang, 16-spooel-versuimde installasietafel, eerste-installasie-kompetisie, reserweblok-herwinnings, bitkaart-skanseer en ontmanteling (`std`-eigenskap).
- `src/seg_mpsc_shard.rs`: Per-produsentdraad-geskubde onbegrensde MPSC-variant, 16 onafhanklike `MpscSeg`-voertuie, FIFO binne dieselfde draad, ongesorteerd oor drade (`std`-eigenskap).
- `src/seg_mpmc.rs`: Onbegrensde MPMC-segmentstoel, enkelticket-ketting, globale FIFO oor produsentes.
- `src/seg_mpmc_shard.rs`: Per-produsentdraad-geskubde onbegrensde MPMC-variant, 16 onafhanklike `MpmcSeg`-voertuie, verbruikers skandeer alle voertuie; FIFO binne dieselfde draad, ongesorteerd oor drade (`std`-eigenskap).
- `src/intrusive.rs`: Invasiewe MPSC-stoel en -knoppies.
- `src/awake.rs`: Driedruk-opwekkingsvlag.
- `src/sleep_gate.rs`: Slaaphek `SleepGate`, met onderweg-bewaringsstatus `PENDING`.
- `src/oneshot.rs`: Eenmalige enkelwaarde-oorhaling `OneshotTx`, `OneshotRx` en `oneshot` (`std`-eigenskap).
- `src/backoff.rs`: Spin- en oopdraai-uitstalling.
- `src/park.rs`: Binne-proses adres-wagte, opwekking en deurklok (`std`-eigenskap).
- `src/barrier.rs`: Geheue-serrings op opwekkingsgrense. `light_barrier` / `heavy_barrier` vorm 'n onsimmetriese paring (op Linux met geregistreerde versnelde `membarrier` het die warm pad nul hardeware-serrings; op Windows volg dit `compiler_fence` + koue pad `FlushProcessWriteBuffers`); `sc_fence` is die enkele hardeware-serring vir simmetriese SC-protokol; `light_barrier_free` rapporteer of die ligte helfte van die plaaslike onsimmetriese protokol hardeware-serrings bespaar (die aanroeper kies op grond daarvan tussen die twee protokole).
- `src/park_shared.rs`: Oor-proses `SharedPark`-drywer (`std`-eigenskap) en gedeelde wagtafelloos `std`.
- `src/shm_ring.rs`: Gedeelde-geheue SPSC- en MPSC-ring (`shm`-eigenskap).
- `src/shm_slab.rs`: Gedeelde-geheue geblaai slab (`shm`-eigenskap).
- `src/error.rs`: `ShmError` (`shm`-eigenskap).

## Gebruik en koppelvlakke

Binne-proses ringe, enkelspoelstoele en segmentstoele implementeer almal `hio_queue::RawQueue`. Na treit-import gebruik `try_push` en `try_pop`. `LazySpscRing` implementeer slegs `RawQueue`; die oorblywende begrensde ringe, enkelspoelstoele en segmentstoele implementeer gelyktydig `RawSelectQueue` vir die selektor se tweefase-ontneming.

### Begrensde ringe

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
ring.try_push(1_u32).unwrap();
assert_eq!(ring.try_pop(), Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(ring.push_batch(&mut src), 2);
```

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` skep 'n stoel met logiese kapasiteit `cap`.

`SpscRing` en `LazySpscRing` bied `push_batch` en `pop_batch`; `MpscRing` bied `pop_batch`. `LazySpscRing` allokereer geen spoelarray vóór die eerste skryf nie; `is_allocated` rapporteer die toestand.

`MpscRing` en `MpmcRing` publiseer elemente met `Release`-spoolstempels en onsimmetriese serrings (ligte serring vir produserer, swaar serring vir die parkerende kant), gepaar met die selektor se leë-stoel-ondersoek; die verbruiker-kant van `MpscRing` skryf slegs sy eie bufferwoorde, doen geen CAS nie.

### Enkelspoel-oorhaling en segmentstoele

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
seg.push(2_u32);
assert_eq!(seg.try_pop(), Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` ontvang nie 'n kapasiteit nie; logiese kapasiteit is vas op 1; status en spoel is ingebou in die struktuur.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` skep onbegrensde stoele. `push` gee nie 'n mislukking terug nie; `trim_spare` onttrek blokke uit die reserwe-pool en gee die aantal terug. Die reserweblok-aantale vir die drie stooletipes is onderskeidelik 1, 8, 4.

### Invasiewe stoele

```rust
use core::ptr::NonNull;
use hio_queue::{IntrusiveMpsc, MpscNode, PopRes};

let queue = IntrusiveMpsc::new();
let mut node = MpscNode::new();
// VEILHED: node word eksklusief besit en die adres bly geldig totdat dit uit die stoel getrek word
unsafe { queue.push(NonNull::from(&mut node)) };
match unsafe { queue.try_pop() } {
  PopRes::Item(_) => {}
  PopRes::Empty => {}
  PopRes::Busy => {}
}
```

`IntrusiveMpsc::new` allokereer 'n stub-knoop op die hoop. `push` koppel die knoop met 'n enkele `swap`; `try_pop` gee `PopRes::Busy` terug wanneer die produisent die koppel nog nie voltooi het nie; `drain_batch(limit, on_item)` spin op `Busy` en gee die aantal terug ná bondel-uittrek onder die enkelverbruiker-beperking.

### Opwekking, uitstalling en parkering

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Stuurder: gee true terug wanneer die teiken reeds wakker is, geen stelselaanroep nodig nie; as 'n onderwek opwekking nog nie beslis is nie, word die stelselaanroep self geïnisieer
let already_awake = flag.mark_notified();
// Teikenlus: publiseer IDLE, gee terug of daar 'n opwekking is wat daarmee komp
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

`AwakeFlag` se `new` gee `AWAKE`-status terug; `set_awake` skoon uitstaande kennisgewings; `reset_to_idle` publiseer `IDLE` vóór inslaap. `mark_notified` noteer opwekking en rapporteer of 'n stelselaanroep nodig is: as die teiken wakker is, gee dit werklik terug; slegs die `NOTIFIED`-bit beteken 'n ander stuurder se aanroep is nog onderwek, spin begrens en draai oop tot dit beslis is; as die teiken na `AWAKE` oorgee, word dit as gelewer beskou; as die bewaring teruggetrek word, word dit herbewaak en vals teruggegee, sodat die aanroeper die stelselaanroep kan inisieer.

`BackoffCfg::new(spin_limit, yield_limit)` spesifiseer begrotings; `Backoff::new` gebruik die huidige globale konfigurasie, `with_cfg` gebruik 'n eksplisiete konfigurasie, `with_profile` ontvang `HardwareProfile`-afgeleide spin- en oopdraai-dieptes, `for_selector_wait` is vir selektor-blokkerende wagte. `spin`, `snooze`, `yield_now` bevorder die reeks; `is_done` rapporteer begroting-uitputting; `reset` begin voor. `set_cfg` skryf proseskategorie-konfigurasie oor; `active_cfg` gee die effektiewe konfigurasie terug.

`hio_queue::park`-module se `wait`, `wait_timeout`, `wake_one`, `wake_all` opereer op `AtomicU32`. `Doorbell` bied `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` en `park_until`.

### Rou stooel-koppelvlak

`RawQueue` definieer `Item` en `IS_BOUNDED` en bied die volgende metodes:

- `unsafe try_push_ptr`: Verplaas 'n element vanaf 'n wyser; op sukses oorgaan eienaard aan die stoel.
- `try_push`, `try_push_one`: Stoort per waarde; op mislukking gee dit die oorspronklike waarde terug. `try_push_one` soek slegs een keer: 'n vol ring faal onmiddellik, loop nie die blokkerende stuurder se vol-ring genade-spin nie; dit laat asinchroniese stuur en `try_send` hul eie herproef-begroting bestuur.
- `try_pop`, `try_pop_final`, `try_pop_cached`: Trek elemente uit; die laaste twee is vir wag- en selekspaat-hersiening.
- `len`, `cap`, `is_empty`, `is_full`: Vra lengte en kapasiteit na; `cap` vir onbegrensde stoele gee `None` terug.

`RawSelectQueue` voeg `Token` en `CLAIM_ON_SELECT` by en bied:

- `try_select`: Probeer die volgende leesbare element selekteer en gee 'n token terug; wanneer `CLAIM_ON_SELECT` waar is, beset dit gelyktydig 'n spoel.
- `unsafe read_token`: Verplaas 'n element per token.
- `unsafe drop_token`: Gooi 'n ongelees besette-spoel token weg; moet aangeroep word wanneer `CLAIM_ON_SELECT` waar is.

`MpmcRing`, `OneMpmc` en `MpmcSeg` se `CLAIM_ON_SELECT` is waar; die oorblywende implementasies is vals.

`CachePad<T>` lyn 'n waarde op by 'n kasry; `CachePad::new` konstrueer; `into_inner` onttrek die binnewaarde.

### Oor-proses wagte

`OsSharedPark` implementeer `hio_trait::SharedPark` se `wait_u32`, `wake_one` en `wake_all`. macOS los `os_sync_wait_on_address` via `dlsym` op; Linux gebruik `FUTEX_WAIT_BITSET` met monotonieke klok-tydstempels; Miri gebruik 'n binne-proses tabel; ander stelsels gee `Unsupported` terug.

`ShmParkTable<BUCKET>` is 'n wag-tellingstafel in die kop van die gedeelde area, wat `magic`, `region_hash` en `wait_cnt_li` bevat; `init_in_place(region_hash)` voltooi die initialisering. Elke bak se woord plaas die rotasie-epoch in die hoë 16 bits en die huidige-epoch se wag-telling in die lae 16 bits; `waiter_epoch` en `waiter_count` lees die twee helftes apart; `pack_waiter(epoch, cnt)` pak volgens daardie uitleg. Windows se oor-proses wagte roteer 16 gebreekte signale volgens `epoch & 15`; verskillende addresse binne dieselfde bak steel nie mekaar se opwekkings nie.

`ShmParkCtx { table, base_addr }` bind die wagtafel aan die huidige proses se kartering-basis; `rel_offset` bek die atomaire adres om na 'n intra-kartering-verskuiwing.

### Gedeelde-geheue ringe en geblaaide strukture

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

`ShmSpscRing` en `ShmMpscRing` se gedeelde-area-basis word ten minste op 128 byte gealigneer; `ShmRingHdr`, `ShmProducerLine`, `ShmConsumerLine` is op verskuiwings 0, 128, 256. Beide ringe en `ShmPagedSlab` se elementtipe vereis `Copy`.

Konstruksie en koppel:

- `required_byte_len(cap)` gee die presiese bytelengte terug.
- `init_in_slice` inisieer binne 'n skryfbare skyf.
- `unsafe init_raw` inisieer op 'n rou karteringswyser.
- `unsafe attach_raw` en `unsafe attach_shm` koppel aan 'n reeds geïnisialiseerde kartering; `attach_shm` ontvang `hio_trait::ShmRegion`.

`ShmSpscRing` bied `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap`. `ShmMpscRing` bied `try_push`, `try_pop`, `len`, `is_empty`, `cap`.

SPSC-ring skei produksie- en verbruikerstate; dit is geskik vir een ring per werkproses-PID. MPSC-ring aanvaar wedersydse vertroue tussen produsentes: as 'n produisent ná `tail`-bewaring maar vóór `slot.turn`-publikasie crash, sal die verbruiker by daardie onvoltooide spoel stagneer.

`ShmPagedSlab` allokeer spoele binne 'n vas voorgemappingte area; dit bied `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` en `for_each_live`.

Spoelstate word met `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, `TAG_RETIRED` gemerk; na `GEN_MAX` generasie word dit permanent ontslaan. `ShmHandle` pak blaaigenummer, spoolnommer en generasie; dit bied `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` en `from_u64`.

`ShmError` bevat `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` en `SlabFull`. `ShmSlabHdr` en `ShmSlabSlot` is die geëksporteerde slab-kop- en -spoolstrukture.

## Prestasie-evaluering besonderhede

${ ./bench/detail.md }
