# hio_queue

Bezklúčové fronty a komponent zdieľanej pamäte medzi procesmi pre runtime hio. Ponúka ohraničené prstence, odovzdanie kapacity 1, neohraničené segmentované fronty, invázne spúsané zoznamy, ako aj prstence a stránkované slabové bloky v zdieľaných mapovaniach pamäte. Strana prebudenia ponúka trojtátové vlajky, topológiou riadené spätné ustupovanie, čakanie na adresu v procese a medziprocesové ovládanie futex a wait-on-address.

Fronty používajú iba atómové operácie a platformové systémové volania, neudržiavajú globálne zámocky. Prstence, jedno-slotové a segmentované fronty v procese sa jednotne pripájajú k rozhraniu `RawQueue`; selektor a čakacia logika nemusí rozlišovať konkrétny typ fronty.

## Vyhodnotenie výkonu

${ ./bench.md }

## Kľúčové vlastnosti

- Izolácia cache riadkov: `CachePad` zarovna podľa veľkosti cache riadku cieľovej architektúry (x86_64, aarch64, arm64ec, powerpc64 = 128 B), kurzory výrobcu a spotrebiteľa sú umiestnené v rôznych riadkoch, aby sa predišlo falošnému zdieľaniu.
- Ohraničené prstence: pole slotov `SpscRing`, `MpscRing`, `MpmcRing` je rozvrhnuté podľa logickej kapacity, čísla lístkov preskakujú nepoužité koncové pozície v každom kole, výrobca na rýchlej ceste nečíta kurzor spotrebiteľa. `SpscRing` a `LazySpscRing` podporujú hromadné vkladanie a vyberanie, `MpscRing` podporuje hromadné vyberanie; `LazySpscRing` nealokuje pamäť slotov pred prvým zápisom.
- Jedno-slotové odovzdanie: `OneSpsc` používa jeden slot a atómové stavové slovo, `OneMpsc` a `OneMpmc` používajú dva sloty a čísla lístkov; logická kapacita je fixná na 1, úložisko je inline, nealokuje sa heapová pamäť.
- Segmentované fronty: kapacita `SpscSeg`, `MpscSeg`, `MpmcSeg` je neohraničená. Blok SPSC a MPSC má 128 slotov, blok MPMC má 63 slotov; prečítané bloky vstupujú do zásobného poolu, v stabilnom stave sa alokátor nevolá opakovaně. Každý slot MPMC má stavy `WRITE`, `READ`, `DESTROY`, celý blok recykluje posledný čitateľ; výrobca si cez CAS uzna číslo lístka, posledný výrobca s dostupným slotom nainštuje nasledujúci blok pred zápisom hodnoty, spotrebiteľ berie len publikované sloty, preto pomalý výrobca pri vyhľadávaní bloku nepreskočí už recyklované bloky. Neohraničený MPMC má navyše `MpmcShardSeg` rozdelený podľa vlákna výrobcu: 16 nezávislých pruhov `MpmcSeg`, každý so svojím kompletným protokolom recyklácie, výrobcovia a spotrebitelia sa už nehrabia o ten istý riadok lístkov; spotrebiteľ podľa bitového obrazu `used` skenuje len použité pruhy. Rozštiepené pruhy sa inštalujú na zážados, každý si udržiava len 1 / 2 zásiobné bloky, prázdny kanál `MpscShardSeg` / `MpmcShardSeg` cca 1,2 kB / 0,9 kB (plod `u64`), jednoprúdový `SegFifo` cca 2,0 kB / 1,4 kB; nepoužité pruhy nealokujú bloky správ, každý použitý pruh alokuje obal pruhu a prvý blok až pri prvom odoslaní (pri `u64` obal 512 B, blok 2072 / 1024 B).
- Invázny MPSC: `IntrusiveMpsc` zabuduje `MpscNode` do obchodného objektu, vloženie do fronty je jeden `swap`, vyberanie vráta `PopRes::Item`, `PopRes::Empty` alebo `PopRes::Busy`, `drain_batch` spracúva uzly po dávkach.
- Vlajka prebudenia: `AwakeFlag` udržiava tri stavy `IDLE`, `NOTIFIED`, `AWAKE`; `mark_notified` priamo vráta, keď je cieľ už vzbudený, ak zistí, že prebudenie iného je stále v preprave, najprv čaká na dokončenie uznania, pri odvolaní sa znova uzna a spustí systémové volanie; `reset_to_idle` vráta prebudenie, ktoré súťažilo so spánkom, čím sa predíde strate prebudenia.
- Jednotná spacia brána: `SleepGate` zoskupuje bránkový stav, výplň cache riadku a pár `light_barrier` / `heavy_barrier` na jednom mieste, zdieľané selektorom, jadrom runtime-u a UI slučkou. Stavy sú `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: po uznaní najprv stojí na `PENDING`, pri úspešnom prebudení sa nastaví `SIGNALED`, pri neúspechu sa vráti na `ARMED`, preto strana, ktorá vidí uznanie v preprave, bude čakať na jeho dokončenie a nebudú považovať nedostavené prebudenie za už notifikované. `AwakeFlag` pri neúspešnom prebudení odvolá bit `NOTIFIED`, opakovanie tak nebude blokované vlastnou predchádzajúcou znacou.
- Jednorazové odovzdanie: `oneshot` publikuje hodnotu aj prebudenie jedným `fetch_or`, prijímač ju zoberie jediným čítaním; podporuje blokujúci, asynchrónny, časovanie a zrušenie.
- Spätné ustupovanie a parkovanie: `Backoff` a `BackoffCfg` postupujú podľa dvoch úrovní rozpočtu – rotácie a predania, predvolené hodnoty sa vyberajú podľa architektúry a počtu dostupných CPU, `set_cfg` môže prepísať globálnu konfiguráciu. Modul `park` ponúka v procese `wait`, `wait_timeout`, `wake_one`, `wake_all` a `Doorbell` s párovanou asymetrickou bariérou.
- Rozhranie surovej fronty: `RawQueue` jednotne vkladanie, vyberanie, dĺžku a pýtanie kapacity; `RawSelectQueue` používa `try_select` na získanie tokenu a `read_token` na presunutie prvku, implementácia MPMC obsadzuje slot v fáze select.
- Otlačok rozloženia hlavičky zdieľanej pamäte sa počíta lokálnym FNV-1a, zdieľané prstence a slab nepoužívajú hašovaciu knižnicu; `ihash` sa používa iba pre cache čakacej tabuľky pomenovaných semáforov v Windows.
- Medziciprocesové čakanie: `OsSharedPark` implementuje `SharedPark` z [hio_trait](https://atomgit.com/net3/hio/blob/main/trait/src/shm.rs), macOS používa `os_sync_wait_on_address`, Linux používa `FUTEX_WAIT_BITSET` s monotónnym hodínom a časným limitom. `ShmParkTable` a `ShmParkCtx` umiestňujú tabuľku počítadiel čakania do zdieľaného mapovania a prevádzajú offset podľa základnej adresy mapovania.
- Zdieľané prstence a slab v zdieľanej pamäti: `ShmSpscRing` a `ShmMpscRing` vyjadrujú vnútorné ukazovatele ako bájtový offset relatívny k základnej adrese mapovania, môžu sa pripojiť na rôznych virtuálnych adresách v rôznych procesoch; `ShmPagedSlab` ponúka snímkové čítanie pomocou fixných strán, bitového obrazu a generovaného seqlocku.

## Bránkovanie vlastností

| Meno vlastnosti | Spoluzapnuté | Nové schopnosti |
| --------- | --------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `default` | `std`, `shm` | Zapolí obe nižšie uvedené |
| `std` | `hio_trait/std`, `thiserror?/std`, `libc`, `ihash` (iba Windows) | Čakanie na adresu v procese a dverák (`park`, `Doorbell`, `OsSharedPark`), jednorazové odovzdanie `Oneshot`, prevod `ShmError` na `std::io::Error`, detekcia spätného ustupovania podľa počtu CPU; čakacia tabuľka pomenovaných semáforov pre Windows používa `ihash` |
| `shm` | Pripája `thiserror` | `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmError`, `ShmSlabHdr` a konštanty `TAG_LIVE` / `TAG_RETIRED` / `GEN_MAX` |

Po vypnutí `std` (`--no-default-features`) sa celý balík kompiluje s `#![no_std]` + `alloc`: prstence v procese, jedno-slotové fronty, segmentované fronty, invázny MPSC, `Backoff`, `AwakeFlag` a `ShmParkTable`/`ShmParkCtx` zostávajú použiteľné, fáza predania spätného ustupovania degeneruje na `core::hint::spin_loop()`, bariéry bežia cez čistý hardvérový `fence`; `park`, `Doorbell`, `OsSharedPark` a prevod na `std::io::Error` sa odstránia. Vypnutím `shm` sa navyše odstránia zdieľané prstence, zdieľaný slab, `ShmError` a závislosť na `thiserror`, v tomto prípade strom závislostí neobsahuje `std`, `libc` ani `windows-sys`.

## Struktúra súborov

Iba implementácie referované zvonku podľa cesty si zachovávajú `pub mod` (`backoff`, `barrier`, `park`, `spin_stats`); zvyšné moduly sú súkromné, verejné položky sa jednotne exportujú plochou cestou od koreňa crate.

- `src/lib.rs`: deklarácie modulov, bránkovanie vlastností a verejné exporty.
- `src/raw.rs`: trait `RawQueue` a `RawSelectQueue`.
- `src/pad.rs`: zabalenie pre zarovnanie na cache riadok `CachePad`.
- `src/lap.rs`: výpočet čísel lístkov a mapovanie pozícií slotov pre ohraničené prstence.
- `src/spsc_ring.rs`: ohraničený prstenc SPSC a lazká alokačná varianta.
- `src/mpsc_ring.rs`: ohraničený prstenc MPSC.
- `src/mpmc_ring.rs`: ohraničený prstenc MPMC.
- `src/one.rs`: fronty SPSC, MPSC, MPMC s kapacitou 1.
- `src/seg_spsc.rs`: neohraničená segmentovaná fronta SPSC.
- `src/seg_mpsc.rs`: neohraničená segmentovaná fronta MPSC, jednotný reťazec lístkov, globálne FIFO naprieč výrobmi.
- `src/seg_shard.rs`: mechanizmus pruhov spoločný pre rozštiepené fronty MPSC a MPMC: cache pruhov vlákna, lenivá inštalačná tabuľka 16 slotov, závod pri prvej inštalácii, recyklácia zásiobných blokov, skenovanie bitového obrazu a zničenie (vlastnosť `std`).
- `src/seg_mpsc_shard.rs`: rozštiepená varianta neohraničenej MPSC podľa vlákna výrobcu, 16 nezávislých pruhov `MpscSeg`, FIFO v rámci istého vlákna, bez poradia naprieč vláknami (vlastnosť `std`).
- `src/seg_mpmc.rs`: neohraničená segmentovaná fronta MPMC, jednotný reťazec lístkov, globálne FIFO naprieč výrobmi.
- `src/seg_mpmc_shard.rs`: rozštiepená varianta neohraničenej MPMC podľa vlákna výrobcu, 16 nezávislých pruhov `MpmcSeg`, spotrebiteľ skenuje všetky pruhy; FIFO v rámci istého vlákna, bez poradia naprieč vláknami (vlastnosť `std`).
- `src/intrusive.rs`: invázna fronta MPSC a uzol.
- `src/awake.rs`: trojtátová vlajka prebudenia.
- `src/sleep_gate.rs`: spacia brána `SleepGate`, vrátane stavu `PENDING` pre uznanie v preprave.
- `src/oneshot.rs`: jednorazové odovzdanie jednej hodnoty `OneshotTx`, `OneshotRx` a `oneshot` (vlastnosť `std`).
- `src/backoff.rs`: spätné ustupovanie rotáciou a predaním.
- `src/park.rs`: čakanie na adresu v procese, prebudenie a dverák (vlastnosť `std`).
- `src/barrier.rs`: pamäťové bariéry na hranici prebudenia. `light_barrier` / `heavy_barrier` tvoria asymetrický pár (ak Linux registruje urýchlený `membarrier`, horúca cesta má nula hardvérových zábradlí, Windows ide cez `compiler_fence` + chladná cesta `FlushProcessWriteBuffers`), `sc_fence` je jedno pevné zábradlie pre symetrický protokol SC, `light_barrier_free` hlási, či ľahká polovica lokálneho asymetrického protokolu je bez hardvérového zábradlia (volajúci podľa toho vyberá medzi dvoma protokolami).
- `src/park_shared.rs`: ovládanie `SharedPark` naprieč procesmi (vlastnosť `std`) a zdieľaná čakacia tabuľka bez `std`.
- `src/shm_ring.rs`: prstence SPSC a MPSC v zdieľanej pamäti (vlastnosť `shm`).
- `src/shm_slab.rs`: stránkovaný slab v zdieľanej pamäti (vlastnosť `shm`).
- `src/error.rs`: `ShmError` (vlastnosť `shm`).

## Použitie a rozhrania

Prstence, jedno-slotové a segmentované fronty v procese implementujú `hio_queue::RawQueue`. Po importovaní trait sa používajú `try_push` a `try_pop`. `LazySpscRing` implementuje len `RawQueue`; ostatné ohraničené prstence, jedno-slotové fronty a segmentované fronty súčasne implementujú `RawSelectQueue` pre dvojštádiový zber selektora.

### Ohraničené prstence

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
ring.try_push(1_u32).unwrap();
assert_eq!(ring.try_pop(), Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(ring.push_batch(&mut src), 2);
```

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` vytvorí frontu s logickou kapacitou `cap`.

`SpscRing` a `LazySpscRing` ponúkajú `push_batch` a `pop_batch`, `MpscRing` ponúka `pop_batch`. `LazySpscRing` pred prvým zápisom nealokuje pole slotov, `is_allocated` hlási tento stav.

`MpscRing` a `MpmcRing` publikujú prvky razítkom slotu `Release` so sprievodnou asymetrickou bariérou (ľahká bariéra po strane výrobcu, ťažká po strane čakajúceho), párované s detekciou prázdnej fronty selektorom; spotrebiteľská strana `MpscRing` píše len do vlastného cache slova, bez CAS.

### Jedno-slotové odovzdanie a segmentované fronty

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
seg.push(2_u32);
assert_eq!(seg.try_pop(), Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` neprijímajú kapacitu, logická kapacita je fixná na 1, stav a slot sú inline vo štruktúre.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` vytvorí neohraničenú frontu. `push` nevráta zlyhanie; `trim_spare` uvoľní bloky zo zásobného poolu a vráta ich počet. Počet zásiobných blokov pre tri typy fronty je 1, 8 a 4.

### Invázne fronty

```rust
use core::ptr::NonNull;
use hio_queue::{IntrusiveMpsc, MpscNode, PopRes};

let queue = IntrusiveMpsc::new();
let mut node = MpscNode::new();
// SAFETY: uzol je exkluzívny a jeho adresa zostáva platná do vybrania z fronty
unsafe { queue.push(NonNull::from(&mut node)) };
match unsafe { queue.try_pop() } {
  PopRes::Item(_) => {}
  PopRes::Empty => {}
  PopRes::Busy => {}
}
```

`IntrusiveMpsc::new` alokuje na kópe stub uzol. `push` prepojí uzol jedným `swap`; `try_pop` vráti `PopRes::Busy`, ak výrobca ešte nedokončil prepojenie, `drain_batch(limit, on_item)` rotuje na `Busy` a v režime s jedným spotrebiteľom hromadne vyberie a vráti počet.

### Prebudenie, spätné ustupovanie a parkovanie

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Odosielateľ: ak je cieľ už vzbudený, vráti true, bez systémového volania; ak je prebudenie v preprave nedokončené, sám spustí systémové volanie
let already_awake = flag.mark_notified();
// Cieľová slučka: publikuje IDLE, vráti, či existuje prebudenie v súťaži s ním
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

`new` pre `AwakeFlag` vráti stav `AWAKE`; `set_awake` odstráni čakajúcu notifikáciu, `reset_to_idle` pred spánkom publikuje `IDLE`. `mark_notified` zaznamená prebudenie a hlási, či je tento raz potrebné systémové volanie: keď je cieľ vzbudený, vráti pravdu; ak je nastavený len bit `NOTIFIED`, znamená to, že volanie iného odosielateľa je stále v preprave – najprv ohraničená rotácia s predaním čaká na jeho dokončenie, ak cieľ prejde do `AWAKE`, považuje sa za dostavené, ak sa uznanie odvolá, znova sa uzna a vráti sa falošné, odosielateľ spustí systémové volanie.

`BackoffCfg::new(spin_limit, yield_limit)` určí rozpočet; `Backoff::new` používa aktuálnu globálnu konfiguráciu, `with_cfg` používa explicitnú konfiguráciu, `with_profile` prijíma hĺbku rotácie a predania odvodenú z `HardwareProfile`, `for_selector_wait` slúži na blokujúce čakanie selektora. `spin`, `snooze`, `yield_now` posúvajú sériu, `is_done` hlási vyčerpanie rozpočtu, `reset` začína odznova. `set_cfg` prepíše procesovú konfiguráciu, `active_cfg` vráti aktuálne platnú konfiguráciu.

`wait`, `wait_timeout`, `wake_one`, `wake_all` modulu `hio_queue::park` operujú s `AtomicU32`. `Doorbell` ponúka `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` a `park_until`.

### Rozhranie surovej fronty

`RawQueue` definuje `Item` a `IS_BOUNDED` a ponúka tieto metódy:

- `unsafe try_push_ptr`: presunie prvek z ukazovateľa, pri úspechu vlastníctvo prejde na frontu.
- `try_push`, `try_push_one`: vloženie podľa hodnoty, pri zlyhaní vráta pôvodnú hodnotu. `try_push_one` detekuje len raz: plný prstenc okamžite zlyhá, nebeží tolerančná rotácia plného prstenca pre blokujúci odosielateľa, aby asynchrónne odosielanie a `try_send` si sami ovládali rozpočet opakovania.
- `try_pop`, `try_pop_final`, `try_pop_cached`: vyberie prvek; posledné dve slúžia na opätovnú kontrolu čakacou a selekčnou cestou.
- `len`, `cap`, `is_empty`, `is_full`: pýtanie dĺžky a kapacity, `cap` pre neohraničenú frontu vráti `None`.

`RawSelectQueue` pridáva `Token` a `CLAIM_ON_SELECT` a ponúka:

- `try_select`: skúsi zvoliť ďalší čitateľný prvek a vráti token; ak je `CLAIM_ON_SELECT` true, zároveň obsadí slot.
- `unsafe read_token`: vyberie prvek podľa tokenu.
- `unsafe drop_token`: zahodí nečítaný token so obsadeným slotom; pri `CLAIM_ON_SELECT` true je volanie nevyhnutné.

`CLAIM_ON_SELECT` pre `MpmcRing`, `OneMpmc` a `MpmcSeg` je true, pre ostatné implementácie false.

`CachePad<T>` zarovna hodnotu na cache riadok, `CachePad::new` vytvorí, `into_inner` vyzvočí vnútornú hodnotu.

### Medziciprocesové čakanie

`OsSharedPark` implementuje `wait_u32`, `wake_one` a `wake_all` z `hio_trait::SharedPark`. macOS rozbalí `os_sync_wait_on_address` cez `dlsym`, Linux používa `FUTEX_WAIT_BITSET` s monotónnym hodínom a časným limitom, Miri používa vprocesnú tabuľku; ostatné systémy vráti `Unsupported`.

`ShmParkTable<BUCKET>` je tabuľka počítadiel čakania v hlavičke zdieľanej oblasti, obsahuje `magic`, `region_hash` a `wait_cnt_li`, `init_in_place(region_hash)` dokončí inicializáciu. Každé slovo v koši umiestňuje rotujúci epoch do horných 16 bitov a počet čakajúcich v aktuálnom epochu do dolných 16 bitov, `waiter_epoch` a `waiter_count` čítajú svoje polovice, `pack_waiter(epoch, cnt)` zabali podľa tohto rozvrhu. Medziciprocesové čakanie v Windows rotuje 16 pomenovaných semáforov podľa `epoch & 15`, rôzne adresy v tom istom koši si navzájom neschytajú prebudenia.

`ShmParkCtx { table, base_addr }` spája čakaciu tabuľku so základnou adresou mapovania aktuálneho procesu, `rel_offset` prevádza atómovú adresu na offset v mapovaní.

### Zdieľané prstence a stránkované štruktúry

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

`ShmSpscRing` a `ShmMpscRing` majú základnú adresu zdieľanej oblasti zarovnanú aspoň na 128 B, `ShmRingHdr`, `ShmProducerLine`, `ShmConsumerLine` sa nachádzajú v offsetoch 0, 128, 256. Typ prvku pre obe prstence aj `ShmPagedSlab` vyžaduje `Copy`.

Konštrukcia a pripojenie:

- `required_byte_len(cap)` vráti presný počet bajtov.
- `init_in_slice` inicializuje v zapisovateľnom výbere (slice).
- `unsafe init_raw` inicializuje na surovom ukazovateli mapovania.
- `unsafe attach_raw` a `unsafe attach_shm` pripojia na inicializované mapovanie; `attach_shm` prijíma `hio_trait::ShmRegion`.

`ShmSpscRing` ponúka `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap`. `ShmMpscRing` ponúka `try_push`, `try_pop`, `len`, `is_empty`, `cap`.

Prstenc SPSC izoluje stav výrobcu a spotrebiteľa, vhodný na použitie jedného prstenca na PID pracovného procesu. Prstenc MPSC predpokladá vzájomnú dôveru výrobcov: ak výrobca zlyhá po uznaní `tail` a pred publikáciou `slot.turn`, spotrebiteľ sa zastaví na tomto nedokončenom sloti.

`ShmPagedSlab` alokuje sloty v pevnej predmapovanej oblasti, ponúka `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` a `for_each_live`.

Stav slotov označujú `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, `TAG_RETIRED`; po dosiahnutí generácie `GEN_MAX` je slot trvalo vyradený. `ShmHandle` zabalení číslo stránky, číslo slotu a generáciu, ponúka `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` a `from_u64`.

`ShmError` obsahuje `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` a `SlabFull`. `ShmSlabHdr` a `ShmSlabSlot` sú exportované hlavička a slotová štruktúra slabu.

## Podrobnosti hodnotenia výkonu

${ ./bench/detail.md }
