# hio_queue

Komponenta lock-free redova i međuprocesne zajedničke memorije u hio runtimeu. Pruža ograničene prstenove, prenos kapaciteta 1, neograničene segmentirane redove, intruzivne popisove, te prstenove i paginirane slabove na mapiranoj zajedničkoj memoriji. Mehанизam buđenja pruža trofazijsku zastavicu, topološki prilagođeno povlačenje, čekanje na adresi unutar procesa te međuprocesne futex i wait-on-address pokretače.

Redovi koriste isključivo atomarne operacije i pozive sustava platforme, ne drže globalne brave. Prstenovi, jedni slotovi i segmentirani redovi unutar procesa ujedinjuju se u sučelje `RawQueue`, a selektor i logika čekanja ne moraju razlikovati konkretne vrste redova.

## Procjena performansi

${ ./bench.md }

## Ključne karakteristike

- Izolacija keš-redaka: `CachePad` poravnava prema veličini keš-redaka ciljne arhitekture (x86_64, aarch64, arm64ec, powerpc64 = 128 B), kursori proizvođača i konzumenta nalaze se u različitim redcima, čime se izbjegava lažno dijeljenje.
- Ograničeni prstenovi: Niz slotova za `SpscRing`, `MpscRing`, `MpmcRing` raspoređen je prema logičkom kapacitetu, brojači preskaču nepokršene pozicije na kraju svakog kruga, proizvođač na brzoj putanji ne čita kursor konzumenta. `SpscRing` i `LazySpscRing` podržavaju grupni push i pop, `MpscRing` podržava grupni pop; `LazySpscRing` ne dodjeljuje memoriju za slotove prije prvog zapisa.
- Prenos jednog slota: `OneSpsc` koristi jedan slot i atomarsku stanjnu riječ, `OneMpsc`, `OneMpmc` koriste dva slotova i brojače; logički kapacitet fiksiran je na 1, pohrana je inline, bez dodjele memorije na hrpi.
- Segmentirani redovi: Kapacitet `SpscSeg`, `MpscSeg`, `MpmcSeg` nema gornju granicu. Blokovi SPSC i MPSC imaju 128 slotova, blokovi MPMC 63 slotova; pročitani blokovi ulaze u spremnišni bazen, u stabilnom stanju se ne ponavljano poziva dodjelnik. Svaki slot MPMC nosi stanja `WRITE`, `READ`, `DESTROY`, zadnji čitatelj oporavlja cijeli blok; proizvođač koristi CAS za preuzimanje brojača, proizvođač zadnjeg dostupnog slota instalira sljedeći blok prije pisanja vrijednosti, konzument uzima samo objavljene slotove, pa spor proizvođač pri traženju bloka ne preskače već oporavljene blokove. Neograničeni MPMC ima dodatno fragmentiranu varijantu po niti proizvođača `MpmcShardSeg`: 16 neovisnih `MpmcSeg` traka svaka zadržava cijeli protokol oporavka, proizvođači i konzumenti više se ne bore za isti red brojača; konzumenti prema `used` bitmapi skeniraju samo korištene trake. Fragmentirane trake instaliraju se po potrebi, svaka kešira samo 1 / 2 spremnišna bloka, prazna kanala `MpscShardSeg` / `MpmcShardSeg` zauzima cca 1,2 KB / 0,9 KB (`u64` opterećenje), pojedinačna traka `SegFifo` cca 2,0 KB / 1,4 KB; neiskorištene trake ne dodjeljuju blokove poruka, svaka korištena traka dodjeljuje košuljku trake i prvi blok tek pri prvom slanju (`u64` košuljka 512 B, blok 2072 / 1024 B).
- Intruzivni MPSC: `IntrusiveMpsc` ugrađuje `MpscNode` u poslovni objekt, stavljanje u red je jedan `swap`, izvlačenje vraća `PopRes::Item`, `PopRes::Empty` ili `PopRes::Busy`, `drain_batch` obrađuje čvorove po skupinama.
- Zastavica buđenja: `AwakeFlag` održava tri stanja `IDLE`, `NOTIFIED`, `AWAKE`; `mark_notified` odmah vraća ako je cilj već budan, ako se otkrije da tuđe buđenje još nije završeno prvo čeka da se preuzimanje uspostavi, povlačenje ponovno preuzima i pokreće poziv sustava, `reset_to_idle` vraća buđenje koje se natječe s uspavavanjem, izbjegavajući izgubljeno buđenje.
- Ujednačena vrata za spavanje: `SleepGate` grupira stanje vrata, popunu keš-redaka i parove `light_barrier` / `heavy_barrier` na jednom mjestu, za korištenje selektora, runtime jezgre i UI petlje. Stanja su `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: nakon preuzimanja prvo staje na `PENDING`, uspješno buđenje postavlja `SIGNALED`, neuspjeh vraća na `ARMED`, pa strana koja vidi preuzimanje u tijeku čeka da se uspostavi, umjesto da nedoručenog buđenja tretira kao već obavijesćeno. `AwakeFlag` pri neuspješnom buđenju povlači `NOTIFIED` bit, ponovni pokušaj ne bude zaustavljen vlastitom prethodnom oznakom.
- Jednokratni prenos: `oneshot` jednim `fetch_or` objavljuje vrijednost i buđenje, primatelj uzima jednim čitanjem; podržava blokiranje, asinkrono, istek vremena i otkazivanje.
- Povlačenje i stajanje: `Backoff` i `BackoffCfg` napreduju prema dvoternom proračunu za prsten i prepustanje, zadane vrijednosti odabrane prema arhitekturi i broju dostupnih CPU-jeva, `set_cfg` može prekriti globalnu konfiguraciju. Modul `park` pruža unutar-procesne `wait`, `wait_timeout`, `wake_one`, `wake_all` te `Doorbell` s pariranim asimetričnim barijerama.
- Sirova sučelja redova: `RawQueue` ujedinjuje push, pop, upit duljine i kapaciteta; `RawSelectQueue` uzima token s `try_select`, pomiče element s `read_token`, MPMC implementacija zauzima slot u fazi selekta.
- Uzorak rasporeda zaglavlja zajedničke memorije izračunava lokalni FNV-1a, zajednički prstenovi i slabovi ne koriste hash biblioteke; `ihash` koristi se samo za keš tabele čekanja imenovanih semafora na Windowsu.
- Međuprocesno čekanje: `OsSharedPark` implementira `SharedPark` iz [hio_trait](https://atomgit.com/net3/hio/blob/main/trait/src/shm.rs), macOS koristi `os_sync_wait_on_address`, Linux koristi `FUTEX_WAIT_BITSET` i monoton sat za krajnji rok. `ShmParkTable` i `ShmParkCtx` stavljaju tablu brojača čekanja u zajedničko mapiranje i preračunavaju pomake prema osnovnoj adresi mapiranja.
- Zajednički prstenovi i slabovi u memoriji: `ShmSpscRing`, `ShmMpscRing` predstavljaju unutarnje pokazivače kao bajtni pomak od osnovne adrese mapiranja, mogu se vezati na različitim virtualnim adresama u različitim procesima; `ShmPagedSlab` koristi fiksne stranice, bitmapu i generacijski seqlock za čitanje snapshota.

## Zastavice značajki

| Ime značajke    | Povezano uključuje                          | Nove mogućnosti                                                                                                             |
| --------- | --------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `default` | `std`, `shm`                      | Istovremeno uključuje donje dvije                                                                                                     |
| `std`     | `hio_trait/std`, `thiserror?/std`, `libc`, `ihash` (samo Windows) | Čekanje na adresi unutar procesa i vrana (`park`, `Doorbell`, `OsSharedPark`), jednokratni prenos `Oneshot`, pretvorba `ShmError` u `std::io::Error` te detekcija konfiguracije povlačenja prema broju CPU-jeva; tabele čekanja imenovanih semafora za Windows ciljanje koriste `ihash` |
| `shm`     | Uvodi `thiserror` | `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmError`, `ShmSlabHdr` te konstante `TAG_LIVE` / `TAG_RETIRED` / `GEN_MAX` |

Isključenje `std` (`--no-default-features`) kompiliruje cijeli paket s `#![no_std]` + `alloc`: unutrašnji prstenovi, jedni slot redovi, segmentirani redovi, intruzivni MPSC, `Backoff`, `AwakeFlag` i `ShmParkTable`/`ShmParkCtx` i dalje su dostupni, faza prepustanja povlačenja se degenerira u `core::hint::spin_loop()`, barijere idu preko čistog hardverskog `fence`; `park`, `Doorbell`, `OsSharedPark` i pretvorba `std::io::Error` uklanjaju se. Daljnje isključenje `shm` uklanja zajedničke prstenove u memoriji, zajedničke paginirane slabove u memoriji, `ShmError` i ovisnost `thiserror`, tada drvo ovisnosti ne sadrži `std`, `libc` ni `windows-sys`.

## Raspored datoteka

Samo implementacije vanjski referencirane po putanji zadržavaju `pub mod` (`backoff`, `barrier`, `park`, `spin_stats`); ostali moduli su privatni, javni elementi se ravno izvoze iz korijena crate-a.

- `src/lib.rs`: Deklaracije modula, zastavice značajki i javni izvozovi.
- `src/raw.rs`: `RawQueue` i `RawSelectQueue` traitovi.
- `src/pad.rs`: Keš-redak poravnanje omotač `CachePad`.
- `src/lap.rs`: Računanje brojača i mapiranje slotova za ograničene prstenove.
- `src/spsc_ring.rs`: Ograničeni SPSC prsten i lenja dodjela varijanta.
- `src/mpsc_ring.rs`: Ograničeni MPSC prsten.
- `src/mpmc_ring.rs`: Ograničeni MPMC prsten.
- `src/one.rs`: SPSC, MPSC, MPMC redovi kapaciteta 1.
- `src/seg_spsc.rs`: Neograničeni SPSC segmentirani red.
- `src/seg_mpsc.rs`: Neograničeni MPSC segmentirani red, jedina lanac brojača, globalni FIFO između proizvođača.
- `src/seg_shard.rs`: Mehanizam traka zajedničkih za MPSC i MPMC fragmentirane redove: keš nitkih traka, 16-slotovna lenja instalacija tabele, natjecanje prve instalacije, oporavak spremnišnih blokova, bitmapa skeniranje i uništenje (značajka `std`).
- `src/seg_mpsc_shard.rs`: Fragmentirana varijanta neograničenog MPSC-a po niti proizvođača, 16 neovisnih `MpscSeg` traka, FIFO unutar iste niti, neuređeno između nitiju (značajka `std`).
- `src/seg_mpmc.rs`: Neograničeni MPMC segmentirani red, jedina lanac brojača, globalni FIFO između proizvođača.
- `src/seg_mpmc_shard.rs`: Fragmentirana varijanta neograničenog MPMC-a po niti proizvođača, 16 neovisnih `MpmcSeg` traka, konzument skenira sve trake; FIFO unutar iste niti, neuređeno između nitiju (značajka `std`).
- `src/intrusive.rs`: Intruzivni MPSC red i čvorovi.
- `src/awake.rs`: Trofazijska zastavica buđenja.
- `src/sleep_gate.rs`: Spavačka vrata `SleepGate`, uključujući stanje preuzimanja u tijeku `PENDING`.
- `src/oneshot.rs`: Jednokratni prenos jedne vrijednosti `OneshotTx`, `OneshotRx` i `oneshot` (značajka `std`).
- `src/backoff.rs`: Povlačenje prstena i prepustanja.
- `src/park.rs`: Čekanje na adresi unutar procesa, buđenje i vrana (značajka `std`).
- `src/barrier.rs`: Memorija barijere na granici buđenja. `light_barrier` / `heavy_barrier` čine asimetrični par (Linux registrira expedited `membarrier` s toplim putem bez hardverskih ograde, Windows koristi `compiler_fence` + hladni put `FlushProcessWriteBuffers`), `sc_fence` je jedina tvrdi ograde za simetrični SC protokol, `light_barrier_free` izvještava da li lagana polovica lokalnog asimetričnog protokola zahtijeva hardversku ogradu (pozivatelj prema tome odabire između dva protokola).
- `src/park_shared.rs`: Međuprocesni `SharedPark` pokretač (značajka `std`) i zajednička tabela čekanja dostupna bez `std`.
- `src/shm_ring.rs`: Zajednički prstenovi u memoriji SPSC i MPSC (značajka `shm`).
- `src/shm_slab.rs`: Zajednički paginirani slab u memoriji (značajka `shm`).
- `src/error.rs`: `ShmError` (značajka `shm`).

## Korištenje i sučelja

Unutrašnji prstenovi, jedni slot redovi i segmentirani redovi implementiraju `hio_queue::RawQueue`. Nakon uvođenja traita koriste se `try_push` i `try_pop`. `LazySpscRing` implementira samo `RawQueue`; ostali ograničeni prstenovi, jedni slot redovi i segmentirani redovi implementiraju i `RawSelectQueue`, za selektor dvofazno učitavanje.

### Ograničeni prstenovi

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
ring.try_push(1_u32).unwrap();
assert_eq!(ring.try_pop(), Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(ring.push_batch(&mut src), 2);
```

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` kreiraju red s logičkim kapacitetom `cap`.

`SpscRing` i `LazySpscRing` pružaju `push_batch` i `pop_batch`, `MpscRing` pruža `pop_batch`. `LazySpscRing` ne dodjeljuje niz slotova prije prvog zapisa, `is_allocated` izvještava to stanje.

`MpscRing` i `MpmcRing` objavljuju elemente s `Release` pečatom slota i asimetričnim barijerama (lagana barijera proizvođača, teška barijera na strani čekanja), u paru s detekcijom praznog redova selektora; potrošna strana `MpscRing` piše samo vlastiti kešni registar, ne radi CAS.

### Prenos jednog slota i segmentirani redovi

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
seg.push(2_u32);
assert_eq!(seg.try_pop(), Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` ne primaju kapacitet, logički kapacitet fiksiran je na 1, stanje i slotovi inline u strukturi.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` kreiraju neograničene redove. `push` ne vraća pogrešku; `trim_spare` oslobađa blokove iz spremnišnog bazena i vraća broj. Broj spremnišnih blokova za tri vrste redova je redom 1, 8, 4.

### Intruzivni redovi

```rust
use core::ptr::NonNull;
use hio_queue::{IntrusiveMpsc, MpscNode, PopRes};

let queue = IntrusiveMpsc::new();
let mut node = MpscNode::new();
// SIGURNOST: node je isključivo i adresa ostaje valjana prije izvlačenja iz reda
unsafe { queue.push(NonNull::from(&mut node)) };
match unsafe { queue.try_pop() } {
  PopRes::Item(_) => {}
  PopRes::Empty => {}
  PopRes::Busy => {}
}
```

`IntrusiveMpsc::new` dodjeljuje stub čvor na hrpi. `push` povezuje čvor jednim `swap`; `try_pop` vraća `PopRes::Busy` ako proizvođač još nije dovršio povezivanje, `drain_batch(limit, on_item)` prstena na `Busy` i izvlači grupno pod jednim konzumentom vraćajući broj.

### Buđenje, povlačenje i stajanje

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Pošiljalac: vraća true ako je cilj već budan, bez poziva sustava; ako tuđe buđenje još nije završeno sam pokreće poziv sustava
let already_awake = flag.mark_notified();
// Petlja cilja: objavljuje IDLE, vraća postoji li buđenje koje se natječe s uspavavanjem
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

`new` za `AwakeFlag` vraća stanje `AWAKE`; `set_awake` briše neočekivane obavijesti, `reset_to_idle` objavljuje `IDLE` prije spavanja. `mark_notified` bilježi buđenje i izvještava treba li ovaj put poziv sustava: ako je cilj budan vraća istinu; samo `NOTIFIED` bit znači da poziv drugog pošiljaoca još traje, prvo ograničeni prsten prepusti čekajući da se uspostavi, ako se cilj prebacio na `AWAKE` smatra se da je isporučeno, ako je preuzimanje povučeno ponovno se preuzme i vraća laž, pozivatelj pokreće poziv sustava.

`BackoffCfg::new(spin_limit, yield_limit)` specificira proračun; `Backoff::new` koristi trenutnu globalnu konfiguraciju, `with_cfg` koristi eksplicitnu konfiguraciju, `with_profile` prima izvedene dubine prstena i prepustanja iz `HardwareProfile`, `for_selector_wait` za blokirano čekanje selektora. `spin`, `snooze`, `yield_now` napreduju niz, `is_done` izvještava iscrpljen proračun, `reset` ponovno počinje. `set_cfg` prekriva procesnu konfiguraciju, `active_cfg` vraća aktivnu konfiguraciju.

Modul `hio_queue::park` `wait`, `wait_timeout`, `wake_one`, `wake_all` operiraju na `AtomicU32`. `Doorbell` pruža `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` i `park_until`.

### Sirova sučelja redova

`RawQueue` definira `Item` i `IS_BOUNDED`, te pruža sljedeće metode:

- `unsafe try_push_ptr`: Pomakne jedan element iz pokazivača, kod uspjeha vlasništvo prelazi na red.
- `try_push`, `try_push_one`: Push po vrijednosti, kod neuspjeha vraća originalnu vrijednost. `try_push_one` detektira samo jednom: pun prsten odmah neuspješi, ne pokreće prsten za odgodu (grace spin) punog prstena za blokiranu stranu slanja, za asinkrono slanje i `try_send` da sami upravljaju proračunom ponovnih pokušaja.
- `try_pop`, `try_pop_final`, `try_pop_cached`: Izvlači element; zadnja dva za ponovnu provjeru na putanjama čekanja i selekta.
- `len`, `cap`, `is_empty`, `is_full`: Upit duljine i kapaciteta, `cap` za neograničene redove vraća `None`.

`RawSelectQueue` dodaje `Token` i `CLAIM_ON_SELECT`, te pruža:

- `try_select`: Pokušava odabrati sljedeći čitljiv element i vraća token; ako je `CLAIM_ON_SELECT` true, istovremeno zauzima slot.
- `unsafe read_token`: Izvlači element prema tokenu.
- `unsafe drop_token`: Odbacuje nezabranjen zauzet token; zahtijeva se kad je `CLAIM_ON_SELECT` true.

`MpmcRing`, `OneMpmc` i `MpmcSeg` imaju `CLAIM_ON_SELECT` true, ostale implementacije false.

`CachePad<T>` poravnava vrijednost prema keš-redku, `CachePad::new` konstruira, `into_inner` izvlači unutrašnju vrijednost.

### Međuprocesno čekanje

`OsSharedPark` implementira `wait_u32`, `wake_one` i `wake_all` iz `hio_trait::SharedPark`. macOS preko `dlsym` rešava `os_sync_wait_on_address`, Linux koristi `FUTEX_WAIT_BITSET` i monoton sat za krajnji rok, Miri koristi unutrašnju tablu; ostali sustavi vraćaju `Unsupported`.

`ShmParkTable<BUCKET>` je tabela brojača čekanja u zaglavlju zajedničke regije, sadrži `magic`, `region_hash` i `wait_cnt_li`, `init_in_place(region_hash)` dovršava inicijalizaciju. Svaka riječ u košarici stavlja rotirajući epoch u gornjih 16 bitova, brojač čekanja tekućeg epoha u donjih 16, `waiter_epoch` i `waiter_count` čitaju dva polu odvojeno, `pack_waiter(epoch, cnt)` pakira prema tom rasporedu. Međuprocesno čekanje na Windowsu rotira 16 imenovanih semafora po `epoch & 15`, različite adrese u istom košarici se ne ukrađaju međusobno buđenje.

`ShmParkCtx { table, base_addr }` veže tablu čekanja s osnovnom adresom mapiranja trenutnog procesa, `rel_offset` preračunava atomarnu adresu na pomak unutar mapiranja.

### Zajednički prstenovi u memoriji i paginirane strukture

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

Osnovna adresa zajedničke regije za `ShmSpscRing` i `ShmMpscRing` poravnana je barem na 128 B, `ShmRingHdr`, `ShmProducerLine`, `ShmConsumerLine` nalaze se na pomacima 0, 128, 256. Tip elemenata za oba prstena i `ShmPagedSlab` zahtijeva `Copy`.

Konstrukcija i vezanje:

- `required_byte_len(cap)` vraća točan broj bajtova.
- `init_in_slice` inicijalizira u pisanju slici.
- `unsafe init_raw` inicijalizira na sirovom pokazivaču mapiranja.
- `unsafe attach_raw` i `unsafe attach_shm` vezu na inicijalizirano mapiranje; `attach_shm` prima `hio_trait::ShmRegion`.

`ShmSpscRing` pruža `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap`. `ShmMpscRing` pruža `try_push`, `try_pop`, `len`, `is_empty`, `cap`.

SPSC prsten izola stanje proizvođača i konzumenta, prikladan za korištenje jednim prstenom po PID radnog procesa. MPSC prsten pretpostavlja međusobno povjerenje proizvođača: ako proizvođač padne nakon što preuzme `tail` ali prije objavljivanja `slot.turn`, konzument će se zaustaviti na tom nedovršenom slota.

`ShmPagedSlab` dodjeljuje slotove u fiksnoj predmapiranoj regiji, pruža `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` i `for_each_live`.

Stanje slotova označavaju `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, `TAG_RETIRED`, generacija doseže `GEN_MAX` i trajno se povlači. `ShmHandle` pakira broj stranice, broj slota i generaciju, pruža `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` i `from_u64`.

`ShmError` sadrži `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` i `SlabFull`. `ShmSlabHdr` i `ShmSlabSlot` su izvođeni zaglavlje i slot strukture slab-a.

## Detalji procjene performansi

${ ./bench/detail.md }
