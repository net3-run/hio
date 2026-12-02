# hio_queue

Låsefrie køer og komponenter for delt minne på tvers av prosesser i hio-kjøretiden. Den tilbyr begrensede ringer, overlevering med kapasitet 1, ubegrensede segmenterte køer, intrusive lenkelister samt ringer og sidestøttede slab-er over delte minneavbildninger. Vekkesiden tilbyr et tretilstandsflagg, topologibevisst backoff, prosessintern adresseventing samt futex- og wait-on-address-drivere på tvers av prosesser.

Køene bruker bare atomiske operasjoner og plattformens systemkall, og har ingen globale låser. De prosessinterne ringene, køene med én plass og de segmenterte køene implementerer alle `RawQueue`-grensesnittet, slik at velgeren og ventelogikken ikke trenger å skille mellom konkrete køtyper.

## Ytelsesmålinger

${ ./bench.md }

## Kjerneegenskaper

- Isolering av hurtigbufferlinjer: `CachePad` justeres etter målarkitekturens hurtigbufferlinje (128 byte for x86_64、aarch64、arm64ec og powerpc64), og produsent- og forbrukermarkørene ligger på ulike linjer for å unngå falsk deling.
- Begrensede ringer: Plassarrayene i `SpscRing`、`MpscRing` og `MpmcRing` er lagt ut etter logisk kapasitet, billettnumrene hopper over ubrukte plasser i halen for hver runde, og produsenten leser ikke forbrukermarkøren i hurtigstien. `SpscRing` og `LazySpscRing` støtter satsvis innsetting og uthenting, mens `MpscRing` støtter satsvis uthenting. `LazySpscRing` allokerer ikke plassminne før første skriving.
- Overlevering via én plass: `OneSpsc` bruker én plass og et atomisk statusord, mens `OneMpsc` og `OneMpmc` bruker to plasser og billettnumre. Den logiske kapasiteten er fastsatt til 1, lagringen er innebygd, og det allokeres ikke minne på heapen.
- Segmenterte køer: `SpscSeg`、`MpscSeg` og `MpmcSeg` har ubegrenset kapasitet. SPSC- og MPSC-blokkene har 128 plasser, mens MPMC-blokkene har 63 plasser. Fullt utleste blokker legges i reservepoolen, slik at allokatoren ikke kalles gjentatte ganger i stabil tilstand. Hver MPMC-plass har tilstandene `WRITE`、`READ` og `DESTROY`, og den siste leseren gjenvinner hele blokken. Produsenter reserverer billettnumre med CAS, produsenten som har den siste tilgjengelige plassen installerer etterfølgerblokken før verdien skrives, og forbrukere henter bare publiserte plasser. Dermed kan ikke en treg produsent som leter etter en blokk, passere en blokk som allerede er gjenvunnet. Ubegrenset MPMC har også `MpmcShardSeg` med separate baner per produsenttråd: 16 uavhengige `MpmcSeg`-baner beholder hver hele gjenvinningsprotokollen, slik at produsenter og forbrukere ikke lenger konkurrerer om samme billettnummerlinje. Forbrukeren bruker `used`-bitmappen til bare å skanne baner som har vært i bruk. De fragmenterte banene installeres ved behov, og hver bane hurtigbufrer bare 1 / 2 reserveblokker. En tom kanal med `MpscShardSeg` / `MpmcShardSeg` bruker ca. 1.2 KB / 0.9 KB (`u64`-nyttelast), mens en `SegFifo` med én bane bruker ca. 2.0 KB / 1.4 KB. Ubrukte baner allokerer ingen meldingsblokker. Hver bane som tas i bruk, allokerer først baneskallet og den første blokken ved første sending (med `u64` er skallet 512 byte og blokken 2072 / 1024 byte).
- Intrusiv MPSC: `IntrusiveMpsc` bygger `MpscNode` inn i forretningsobjektet. Innsetting i køen utføres med én `swap`, uthenting returnerer `PopRes::Item`、`PopRes::Empty` eller `PopRes::Busy`, og `drain_batch` behandler nodene satsvis.
- Vekkeflagg: `AwakeFlag` opprettholder de tre tilstandene `IDLE`、`NOTIFIED` og `AWAKE`. `mark_notified` returnerer direkte når målet allerede er våkent. Hvis den oppdager at en annens vekking fortsatt er underveis, venter den først til reservasjonen er avgjort. Ved tilbaketrekking reserverer den på nytt og utfører systemkallet. `reset_to_idle` returnerer vekkinger som konkurrerer med innsovingen, slik at ingen vekkinger går tapt.
- Samlet søvnport: `SleepGate` samler porttilstand, hurtigbufferlinjeutfylling og pardannelsen mellom `light_barrier` / `heavy_barrier` på ett sted, til felles bruk for velgere, kjøretidskjernen og UI-sløyfer. Tilstandene er `IDLE`、`ARMED`、`PENDING` og `SIGNALED`: Etter reservasjon stoppes den først i `PENDING`, `SIGNALED` settes først når vekkingen lykkes, og ved feil går den tilbake til `ARMED`. Den som ser en reservasjon underveis, venter derfor til den er avgjort i stedet for å behandle en ulevert vekking som et mottatt varsel. `AwakeFlag` trekker tilbake `NOTIFIED`-biten når vekking mislykkes, slik at nye forsøk ikke blokkeres av sin egen forrige markering.
- Engangsoverlevering: `oneshot` bruker én `fetch_or` til å publisere både verdien og vekkingen, slik at mottakeren kan hente den med én lesing. Blokkering, asynkron bruk, tidsavbrudd og kansellering støttes.
- Backoff og parkering: `Backoff` og `BackoffCfg` følger et budsjett i to trinn for spinning og yielding. Standardverdiene velges etter arkitektur og antall tilgjengelige CPU-er, og `set_cfg` kan overstyre den globale konfigurasjonen. `park`-modulen tilbyr prosessinterne `wait`、`wait_timeout`、`wake_one` og `wake_all` samt `Doorbell`, som danner par med de asymmetriske barrierene.
- Rått køgrensesnitt: `RawQueue` samler innsetting, uthenting og spørringer etter lengde og kapasitet. `RawSelectQueue` bruker `try_select` til å hente et token og `read_token` til å flytte elementer. MPMC-implementasjonen reserverer plass i select-fasen.
- Layoutfingeravtrykket i delaminnehodet beregnes med lokal FNV-1a, og verken delte ringer eller slab-er bruker hash-bibliotek. `ihash` brukes bare til hurtigbufferen for ventetabellen for navngitte semaforer i Windows.
- Venting på tvers av prosesser: `OsSharedPark` implementerer `SharedPark` fra [hio_trait](https://atomgit.com/net3/hio/blob/main/trait/src/shm.rs). macOS bruker `os_sync_wait_on_address`, mens Linux bruker `FUTEX_WAIT_BITSET` og en frist basert på monoton klokke. `ShmParkTable` og `ShmParkCtx` plasserer ventetellingstabellen i den delte avbildningen og regner om forskyvninger etter avbildningens basisadresse.
- Ringer og slab-er i delt minne: `ShmSpscRing` og `ShmMpscRing` representerer interne pekere som byteforskyvninger relativt til avbildningens basisadresse, slik at de kan kobles til på ulike virtuelle adresser i ulike prosesser. `ShmPagedSlab` bruker faste sider, bitmap-er og generasjons-seqlock til å tilby lesing av øyeblikksbilder.

## Styring av funksjoner

| Funksjonsnavn | Aktiverer også | Ny funksjonalitet |
| --------- | --------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `default` | `std`、`shm`                      | Aktiverer begge punktene nedenfor samtidig |
| `std`     | `hio_trait/std`、`thiserror?/std`、`libc`、`ihash`（bare Windows） | Prosessintern adresseventing og dørklokke (`park`、`Doorbell`、`OsSharedPark`), engangsoverlevering med `Oneshot`, konvertering fra `ShmError` til `std::io::Error` samt probing av backoff-konfigurasjon etter CPU-antall. Ventetabellen for navngitte semaforer på Windows-mål bruker `ihash` |
| `shm`     | Introduserer `thiserror` | `ShmSpscRing`、`ShmMpscRing`、`ShmPagedSlab`、`ShmHandle`、`ShmError`、`ShmSlabHdr` og konstantene `TAG_LIVE` / `TAG_RETIRED` / `GEN_MAX` |

Når `std` slås av (`--no-default-features`), kompileres hele pakken som `#![no_std]` + `alloc`: Prosessinterne ringer, køer med én plass, segmenterte køer, intrusiv MPSC、`Backoff`、`AwakeFlag` og `ShmParkTable`/`ShmParkCtx` er fortsatt tilgjengelige. Yield-fasen i backoff reduseres til `core::hint::spin_loop()`, og barrierene bruker ren maskinvare-`fence`. `park`、`Doorbell`、`OsSharedPark` og konverteringen til `std::io::Error` fjernes. Hvis `shm` også slås av, fjernes ringene og slab-ene i delt minne, `ShmError` og avhengigheten til `thiserror`. Da inneholder ikke avhengighetstreet `std`、`libc` eller `windows-sys`.

## Filstruktur

Bare implementasjoner som refereres til eksternt via stier, beholder `pub mod` (`backoff`、`barrier`、`park`、`spin_stats`). Resten av modulene er private, og offentlige elementer eksporteres flatt fra crate-roten.

- `src/lib.rs`: Modulerklæringer, funksjonsstyring og offentlige eksporter.
- `src/raw.rs`: `RawQueue`- og `RawSelectQueue`-traitene.
- `src/pad.rs`: `CachePad`, en wrapper justert etter hurtigbufferlinjen.
- `src/lap.rs`: Billettnummerberegning og plassavbildning for begrensede ringer.
- `src/spsc_ring.rs`: Begrenset SPSC-ring og variant med lat allokering.
- `src/mpsc_ring.rs`: Begrenset MPSC-ring.
- `src/mpmc_ring.rs`: Begrenset MPMC-ring.
- `src/one.rs`: SPSC-, MPSC- og MPMC-køer med kapasitet 1.
- `src/seg_spsc.rs`: Ubegrenset segmentert SPSC-kø.
- `src/seg_mpsc.rs`: Ubegrenset segmentert MPSC-kø med én billettnummerkjede og global FIFO på tvers av produsenter.
- `src/seg_shard.rs`: Banemekanismen som deles av MPSC- og MPMC-køene med separate baner: hurtigbuffer for trådbaner, tabell med 16 plasser for lat installasjon, konkurranse ved første installasjon, gjenvinning av reserveblokker, bitmapskanning og destruksjon (`std`-funksjonen).
- `src/seg_mpsc_shard.rs`: Variant av ubegrenset MPSC med separate baner per produsenttråd og 16 uavhengige `MpscSeg`-baner. FIFO innen samme tråd og ingen rekkefølge på tvers av tråder (`std`-funksjonen).
- `src/seg_mpmc.rs`: Ubegrenset segmentert MPMC-kø med én billettnummerkjede og global FIFO på tvers av produsenter.
- `src/seg_mpmc_shard.rs`: Variant av ubegrenset MPMC med separate baner per produsenttråd og 16 uavhengige `MpmcSeg`-baner. Forbrukeren skanner alle banene. FIFO innen samme tråd og ingen rekkefølge på tvers av tråder (`std`-funksjonen).
- `src/intrusive.rs`: Intrusiv MPSC-kø og noder.
- `src/awake.rs`: Vekkeflagg med tre tilstander.
- `src/sleep_gate.rs`: Søvnporten `SleepGate`, inkludert tilstanden `PENDING` for reservasjoner underveis.
- `src/oneshot.rs`: Engangsoverlevering av én verdi med `OneshotTx`、`OneshotRx` og `oneshot` (`std`-funksjonen).
- `src/backoff.rs`: Backoff med spinning og yielding.
- `src/park.rs`: Prosessintern adresseventing, vekking og dørklokke (`std`-funksjonen).
- `src/barrier.rs`: Minnebarrierer ved vekkegrensene. `light_barrier` / `heavy_barrier` utgjør et asymmetrisk par (når Linux registrerer expedited `membarrier`, har hurtigstien ingen maskinvarebarrierer, mens Windows bruker `compiler_fence` + `FlushProcessWriteBuffers` i den kalde stien). `sc_fence` er den enkelte harde barrieren i den symmetriske SC-protokollen. `light_barrier_free` rapporterer om den lette halvdelen av plattformens asymmetriske protokoll kan brukes uten maskinvarebarriere (kalleren bruker dette til å velge side mellom de to protokollene).
- `src/park_shared.rs`: `SharedPark`-driver på tvers av prosesser (`std`-funksjonen) og en delt ventetabell som kan brukes uten `std`.
- `src/shm_ring.rs`: SPSC- og MPSC-ringer i delt minne (`shm`-funksjonen).
- `src/shm_slab.rs`: Sidestøttet slab i delt minne (`shm`-funksjonen).
- `src/error.rs`: `ShmError` (`shm`-funksjonen).

## Bruk og grensesnitt

Alle prosessinterne ringer, køer med én plass og segmenterte køer implementerer `hio_queue::RawQueue`. Etter at traiten er importert, brukes `try_push` og `try_pop`. `LazySpscRing` implementerer bare `RawQueue`. De øvrige begrensede ringene, køene med én plass og de segmenterte køene implementerer også `RawSelectQueue`, slik at velgeren kan hente data i to faser.

### Begrensede ringer

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
ring.try_push(1_u32).unwrap();
assert_eq!(ring.try_pop(), Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(ring.push_batch(&mut src), 2);
```

`SpscRing::new(cap)`、`LazySpscRing::new(cap)`、`MpscRing::new(cap)` og `MpmcRing::new(cap)` oppretter en kø med logisk kapasitet `cap`.

`SpscRing` og `LazySpscRing` tilbyr `push_batch` og `pop_batch`, mens `MpscRing` tilbyr `pop_batch`. `LazySpscRing` allokerer ikke plassarrayet før første skriving, og `is_allocated` rapporterer denne tilstanden.

`MpscRing` og `MpmcRing` bruker `Release`-plassstempler til å publisere elementer og asymmetriske barrierer (lett barriere på produsentsiden og tung barriere på parkeringssiden), som danner par med velgerens sondering etter tom kø. Forbrukersiden i `MpscRing` skriver bare til sitt eget hurtigbufferord og utfører ingen CAS.

### Overlevering via én plass og segmenterte køer

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
seg.push(2_u32);
assert_eq!(seg.try_pop(), Some(2));
```

`OneSpsc::new()`、`OneMpsc::new()` og `OneMpmc::new()` tar ikke imot kapasitet. Den logiske kapasiteten er fastsatt til 1, og tilstand og plass er innebygd i strukturen.

`SpscSeg::new()`、`MpscSeg::new()` og `MpmcSeg::new()` oppretter ubegrensede køer. `push` kan ikke mislykkes. `trim_spare` frigjør blokker i reservepoolen og returnerer antallet. De tre køtypene har henholdsvis 1, 8 og 4 reserveblokker.

### Intrusiv kø

```rust
use core::ptr::NonNull;
use hio_queue::{IntrusiveMpsc, MpscNode, PopRes};

let queue = IntrusiveMpsc::new();
let mut node = MpscNode::new();
// SAFETY: noden eies eksklusivt, og adressen forblir gyldig frem til den tas ut av køen
unsafe { queue.push(NonNull::from(&mut node)) };
match unsafe { queue.try_pop() } {
  PopRes::Item(_) => {}
  PopRes::Empty => {}
  PopRes::Busy => {}
}
```

`IntrusiveMpsc::new` allokerer en stub-node på heapen. `push` lenker noden med én `swap`. `try_pop` returnerer `PopRes::Busy` når produsenten ennå ikke har fullført lenkingen. `drain_batch(limit, on_item)` spinner på `Busy` og returnerer antallet etter satsvis uthenting under begrensningen om én forbruker.

### Vekking, backoff og parkering

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Sender: returnerer true når målet er våkent, uten behov for systemkall; hvis en vekking underveis ikke er avgjort, utfører den selv systemkallet
let already_awake = flag.mark_notified();
// Målsløyfe: publiserer IDLE og returnerer om det finnes en konkurrerende vekking
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

`new` i `AwakeFlag` returnerer tilstanden `AWAKE`. `set_awake` fjerner ventende varsler, og `reset_to_idle` publiserer `IDLE` før innsoving. `mark_notified` registrerer vekkingen og rapporterer om det denne gangen kreves et systemkall: Den returnerer sann når målet er våkent. Hvis bare `NOTIFIED`-biten er satt, betyr det at et systemkall fra en annen sender fortsatt er underveis. Den venter da først med avgrenset spinning og yielding til dette er avgjort. Hvis målet går over til `AWAKE`, anses vekkingen som levert. Hvis reservasjonen trekkes tilbake, reserverer den på nytt og returnerer usann, slik at kalleren utfører systemkallet.

`BackoffCfg::new(spin_limit, yield_limit)` angir budsjettet. `Backoff::new` bruker gjeldende global konfigurasjon, `with_cfg` bruker en eksplisitt konfigurasjon, `with_profile` tar imot spinn- og yield-dybder utledet fra `HardwareProfile`, og `for_selector_wait` brukes til blokkerende venting i velgere. `spin`、`snooze` og `yield_now` fører sekvensen videre, `is_done` rapporterer at budsjettet er oppbrukt, og `reset` starter på nytt. `set_cfg` overstyrer konfigurasjonen på prosessnivå, og `active_cfg` returnerer den aktive konfigurasjonen.

`wait`、`wait_timeout`、`wake_one` og `wake_all` i modulen `hio_queue::park` opererer på `AtomicU32`. `Doorbell` tilbyr `arm`、`ring`、`disarm`、`is_armed`、`wait_if_armed` og `park_until`.

### Rått køgrensesnitt

`RawQueue` definerer `Item` og `IS_BOUNDED` og tilbyr følgende metoder:

- `unsafe try_push_ptr`: Flytter ett element fra en peker. Ved suksess overføres eierskapet til køen.
- `try_push`、`try_push_one`: Setter inn etter verdi og returnerer den opprinnelige verdien ved feil. `try_push_one` sonderer bare én gang: En full ring mislykkes umiddelbart, uten den ekstra spinningen ved full ring som en blokkerende sender bruker. Dette lar asynkron sending og `try_send` selv styre budsjettet for nye forsøk.
- `try_pop`、`try_pop_final`、`try_pop_cached`: Henter ut elementer. De to siste brukes til etterkontroll i vente- og velgerstier.
- `len`、`cap`、`is_empty`、`is_full`: Spør etter lengde og kapasitet. `cap` returnerer `None` for ubegrensede køer.

`RawSelectQueue` legger til `Token` og `CLAIM_ON_SELECT` og tilbyr:

- `try_select`: Forsøker å velge neste lesbare element og returnerer et token. Når `CLAIM_ON_SELECT` er true, reserveres plassen samtidig.
- `unsafe read_token`: Flytter elementet ut i henhold til tokenet.
- `unsafe drop_token`: Kaster et ulest token med reservert plass. Må kalles når `CLAIM_ON_SELECT` er true.

`CLAIM_ON_SELECT` er true for `MpmcRing`、`OneMpmc` og `MpmcSeg`, og false for de øvrige implementasjonene.

`CachePad<T>` justerer verdien etter hurtigbufferlinjen. `CachePad::new` konstruerer den, og `into_inner` henter ut den indre verdien.

### Venting på tvers av prosesser

`OsSharedPark` implementerer `wait_u32`、`wake_one` og `wake_all` fra `hio_trait::SharedPark`. macOS slår opp `os_sync_wait_on_address` med `dlsym`, Linux bruker `FUTEX_WAIT_BITSET` og en frist basert på monoton klokke, og Miri bruker en prosessintern tabell. Andre systemer returnerer `Unsupported`.

`ShmParkTable<BUCKET>` er en ventetellingstabell i hodet på det delte området og inneholder `magic`、`region_hash` og `wait_cnt_li`. `init_in_place(region_hash)` utfører initialiseringen. Ordet i hver bøtte legger den roterende epoken i de 16 høye bitene og ventetellingen for gjeldende epoke i de 16 lave bitene. `waiter_epoch` og `waiter_count` leser de respektive halvdelene, og `pack_waiter(epoch, cnt)` pakker etter dette oppsettet. Venting på tvers av prosesser i Windows roterer 16 navngitte semaforer etter `epoch & 15`, slik at ulike adresser i samme bøtte ikke stjeler vekkinger fra hverandre.

`ShmParkCtx { table, base_addr }` binder ventetabellen til basisadressen for gjeldende prosess' avbildning, og `rel_offset` regner en atomisk adresse om til en forskyvning i avbildningen.

### Ringer og sidestøttede strukturer i delt minne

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

Basisadressen til det delte området for `ShmSpscRing` og `ShmMpscRing` må være justert til minst 128 byte. `ShmRingHdr`、`ShmProducerLine` og `ShmConsumerLine` ligger henholdsvis på forskyvning 0, 128 og 256. Elementtypene til begge ringene og `ShmPagedSlab` må være `Copy`.

Konstruksjon og tilknytning:

- `required_byte_len(cap)` returnerer det nøyaktige antallet byte.
- `init_in_slice` initialiserer innenfor en skrivbar slice.
- `unsafe init_raw` initialiserer på en rå avbildningspeker.
- `unsafe attach_raw` og `unsafe attach_shm` kobler til en allerede initialisert avbildning. `attach_shm` tar imot `hio_trait::ShmRegion`.

`ShmSpscRing` tilbyr `try_push`、`push_batch`、`try_pop`、`pop_batch`、`len`、`is_empty`、`is_full` og `cap`. `ShmMpscRing` tilbyr `try_push`、`try_pop`、`len`、`is_empty` og `cap`.

SPSC-ringen isolerer produsent- og forbrukertilstand og egner seg for én ring per arbeidsprosess-PID. MPSC-ringen forutsetter at produsentene stoler på hverandre: Hvis en produsent krasjer etter å ha reservert `tail`, men før `slot.turn` er publisert, stopper forbrukeren ved denne ufullstendige plassen.

`ShmPagedSlab` allokerer plasser innenfor et fast, forhåndsavbildet område og tilbyr `required_byte_len(page_cnt, slot_per_page)`、`init_in_slice`、`unsafe init_raw`、`unsafe attach_raw`、`capacity`、`alloc`、`update`、`free`、`try_read_snapshot` og `for_each_live`.

Plasstilstander merkes med `TAG_FREE`、`TAG_WRITING`、`TAG_LIVE` og `TAG_RETIRED`, og når generasjonen når `GEN_MAX`, pensjoneres den permanent. `ShmHandle` pakker sidetall, plassnummer og generasjon og tilbyr `new`、`page_idx`、`slot_idx`、`r#gen`、`to_u64` og `from_u64`.

`ShmError` inneholder `BadMagic`、`VersionMismatch`、`KindMismatch`、`LayoutMismatch`、`Unaligned`、`BufferTooSmall`、`InvalidCap` og `SlabFull`. `ShmSlabHdr` og `ShmSlabSlot` er de eksporterte strukturene for slab-hode og plass.

## Detaljer om ytelsesmålinger

${ ./bench/detail.md }
