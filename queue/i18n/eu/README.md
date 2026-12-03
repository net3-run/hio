# hio_queue

hio exekuzio-denborako blokeo-gabeen ilarak eta prozesuen arteko partekatutako memoriaren osagaiak. Mugatutako eraztunak, 1eko kapasitateko elkargunak, ilara segmentatu mugalari gabekoak, zerrenda inbasiboak, eta partekatutako memoriaren mapaketan eraztunak eta orri-plakoiak ematen ditu. Abandikatze aldetik, hiru-egoerako banderak, topologia-hartutako atzerapenak, prozesu-barneko helbide-egonda, eta prozesuen arteko futex eta wait-on-address mugitzaileak ematen ditu.

Iларak soilik eragiketa atomikoak eta plataformaren sistemarietako deiak erabiltzen ditu, ez du blokeo orokorrik. Prozesu-barneko eraztunak, tarte bakarrak eta ilara segmentatuak `RawQueue` interfazi batera lotzen dira; hautatzailea eta egonda logikak ez du ilara mota desberdinak bereizteko behar.

## Prestazio-ebaluazioa

${ ./bench.md }

## Ezaugarri nagusiak

- Cache-lerro bereizketa: `CachePad` helburu arkitektura baten cache-lerrotara lerratzen da (x86_64, aarch64, arm64ec, powerpc64 kasuan 128 byte), ekoizlearen eta kontsumidorearen kursorrak lerro desberdinetan daude, benekotze partekatua saihesteko.
- Eraztun mugatuak: `SpscRing`, `MpscRing`, `MpmcRing` tarte-erroak logika kapasitatearen arabera kokatuta daude, zenbakia birka bakoitzean erabiltzen ez diren bukaera posizioak saltatzen ditu, ekoizleak bide bizkorrean ez du kontsumidorearen kursorra irakurten. `SpscRing` eta `LazySpscRing` baten-erremata sartze eta ateratzea onartzen dute, `MpscRing` baten-erremata ateratzea onartzen du; `LazySpscRing` lehen idazketan tarte memoria ez du banatzen.
- Tarte bakarreko elkarguna: `OneSpsc` tarte bakarra eta egoera-erro atomikoa erabiltzen ditu, `OneMpsc`, `OneMpmc` tarte bikoitza eta zenbakia erabiltzen dute; logika kapasitatea 1 finkoa da, biltegiratze inlines da, ez du stack memoria banatzen.
- Ilara segmentatuak: `SpscSeg`, `MpscSeg`, `MpmcSeg` ilaren kapasitatea mugarik gabea da. SPSC eta MPSC blokeak 128 tarte dituzte, MPMC blokeak 63 tarte; irakurritako blokeak erreserba poolera sartzen dira, egoera egonkorrean ez da banatzailea berriz ere deitzen. MPMCe-tako tarte bakoitzak `WRITE`, `READ`, `DESTROY` egoera ditu, irakurle azkenak bloke osorra berreskuratzen du; ekoizleak CAS erabiltzen du zenbakia bereizteko, erabilgarri dagoen azken tarteko ekoizleak balioa idatzi aurretik jarraipen blokea instalatzen du, kontsumidoreak argitaratutako tarteak bakarrik hartzen ditu, beraz ekoizle mendantuak blokea bilatzean ez du berreskuratutako blokeak gainditzen. MPMCe mugalari gabekoa du gainera ekoizle thread-aren arabera bereizitako `MpmcShardSeg`: 16 `MpmcSeg` kanala independente berreskuratze protoiko osoa mantentzen dute, ekoizleak eta kontsumidoreak ez dute zenbaki lerro berean lehian; kontsumidoreak `used` mapa-bittaren arabera erabilitako kanalak bakarrik eskanatzen ditu. Zati kanalak beharrezkoa denean instalatzen dira, bakoitzak 1 / 2 erreserba bloke soil cacheatzen ditu, huts kanal `MpscShardSeg` / `MpmcShardSeg` gutxi gorabehera 1.2 KB / 0.9 KB da (`u64` karga), kanala bakar `SegFifo` gutxi gorabehera 2.0 KB / 1.4 KB da; erabiltzen ez den kanalak ez du mezuen bloke banatzen, erabiltzen den kanala bakoitzak lehen bidalketan kanala zutabea eta lehen blokea banatzen ditu (`u64` kasuan zutabea 512 byte, blokea 2072 / 1024 byte).
- MPSC inbasiboa: `IntrusiveMpsc` `MpscNode` negozio objektu barnean sartzen du, ilaran sartzea `swap` bakarra da, ilaratik ateratzean `PopRes::Item`, `PopRes::Empty` edo `PopRes::Busy` itzultzen du, `drain_batch` baten-errematan nodoak prozesatzen ditu.
- Abandikatze bandera: `AwakeFlag` `IDLE`, `NOTIFIED`, `AWAKE` hiru egoera mantentzen ditu; `mark_notified` helburua piztuta dagoenean zuzenean itzultzen da, beste baten abandikatzea bidean badago lehen bereizketa onartu arte egon ohi da, atzera eramatea bada berriro bereizten du eta sistema deia abiarazten du, `reset_to_idle` lo egitera lehiakide abandon itzultzen du, abandikatzea galtzea saihesteko.
- Lo atea batua: `SleepGate` atezko egoera, cache-lerroa bete eta `light_barrier` / `heavy_barrier` bikoteak toki bakarrean biltzen ditu, hautatzailearentzat, exekuzio-denboraren nukleoarentzat eta UI zikloarentzat partekatzeko. Egoerak `IDLE`, `ARMED`, `PENDING`, `SIGNALED`: bereizketa egin ondoren lehen `PENDING`-ean gelditzen da, abandikatze arrakastatsua bada `SIGNALED` jartzen da, porerikoa bada `ARMED`-era itzultzen da, beraz bidean dagoen bereizketa ikusten duen aldea onartu arte egon egiten da, ez du iritsi gabeko abandikatzea jakinarazitakotzat hartzen. `AwakeFlag` abandikatze porerikoa bada `NOTIFIED` bita atzera eraman du, saioko berriro ez du bere aurreko markaketa blokeatuko.
- Elkargun bakana: `oneshot` `fetch_or` deia bakarrik erabiliz balioa eta abandikatzea argitaratzen ditu, jaso aldea irakurketa bakar batekin balioa hartu dezake; blokeoa, asinkronoa, denbora-muga eta eztabaidatzea onartzen ditu.
- Atzerapena eta aparkalekua: `Backoff` eta `BackoffCfg` biraketa eta utzera bi mailako aurrekontutan aurreratzen dute, balio lehenetsiak arkitektura eta erabilgarri dauden CPU kopuruaren arabera hautatzen dira, `set_cfg` konfigurazio orokorra ordezteko balio du. `park` modulua prozesu-barneko `wait`, `wait_timeout`, `wake_one`, `wake_all` ematen ditu, eta hesi asimetrikoen bikotearekin `Doorbell`.
- Ilara mentzoko interfazea: `RawQueue` sartzea, ateratzea, luzera eta kapasitatea bilatzea batera bateratzen ditu; `RawSelectQueue` `try_select` tokena hartzeko, `read_token` elementua mugitzeko, MPMC implementazioak select fazean tarte okupatzen du.
- Partekatutako memoriaren buruko kokapen harkaitza lokal FNV-1a kalkuluarekin lortzen da, partekatutako eraztunek eta plankoek ez dute hash liburutegirik erabiltzen; `ihash` Windows izendaturiko semafonoen egon taularen cache-rako soilik erabiltzen da.
- Prozesuen arteko egonda: `OsSharedPark` [hio_trait](https://atomgit.com/net3/hio/blob/main/trait/src/shm.rs) `SharedPark` implementatzen du, macOS `os_sync_wait_on_address` erabiltzen du, Linux `FUTEX_WAIT_BITSET` eta monotono orologiaren muga denbora erabiltzen ditu. `ShmParkTable` eta `ShmParkCtx` egon zenbaketa taula partekatutako mapaketan jartzen dute, eta mapaketa oinarriaren arabera desplazamendu bihurtzen dute.
- Partekatutako memoriaren eraztunak eta plankoak: `ShmSpscRing`, `ShmMpscRing` barne pointerak mapaketa oinarriarekiko byte desplazamendu gisa adierazten dituzte, prozesu desberdinetako helbide birtual desberdinetan lotu daitezke; `ShmPagedSlab` orri finkoak, mapa-bitarra eta belaun seqlock erabiliz irudikapen irakurketa ematen du.

## Ezaugarri kontrola

| Ezaugarri izena | Bateran zabaldu                  | Gaitasun berriak                                                                                                      |
| --------- | --------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `default` | `std`, `shm`                     | Beheko biak batera zabaldu                                                                                          |
| `std`     | `hio_trait/std`, `thiserror?/std`, `libc`, `ihash` (Windows soilik) | Prozesu-barneko helbide-egonda eta soinu-eragilea (`park`, `Doorbell`, `OsSharedPark`), elkargun bakana `Oneshot`, `ShmError` `std::io::Error` bihurketa, eta CPU kopuruaren arabera atzerapen konfigurazioa detektatzea; Windows helburu izendaturiko semafonoen egon taulak `ihash` erabiltzen du |
| `shm`     | `thiserror` sartzen | `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmError`, `ShmSlabHdr` eta `TAG_LIVE` / `TAG_RETIRED` / `GEN_MAX` konstanteak |

`std` itxitean (`--no-default-features`), pakete osokoa `#![no_std]` + `alloc` konpilatzen da: prozesu-barneko eraztunak, tarte bakarreko ilarak, ilara segmentatuak, MPSC inbasiboa, `Backoff`, `AwakeFlag` eta `ShmParkTable`/`ShmParkCtx` erabilgarri jarraitzen dute, atzerapenaren utzera fasea `core::hint::spin_loop()` delakotik erortzen da, hesiak hardware `fence` garbia jarraitzen du; `park`, `Doorbell`, `OsSharedPark` eta `std::io::Error` bihurketa kendu egiten dira. `shm` ere itxitean partekatutako memoriaren eraztunak, partekatutako memoriaren plankoak, `ShmError` eta `thiserror` menpekua kentzen dira, uneko menpeko zuhaitzan ez daude `std`, `libc` eta `windows-sys`.

## Fitxategi kokapena

Kanpotik bidea erreferentziaz erabiltzen diren implementazioek bakarrik `pub mod` mantentzen dute (`backoff`, `barrier`, `park`, `spin_stats`); gainerako moduluek pribatuak dira, elementu publikoak guztiak crate errota lauan esportatuta daude.

- `src/lib.rs`: moduluen deklarazioak, ezaugarri kontrola eta esportazio publikoak.
- `src/raw.rs`: `RawQueue` eta `RawSelectQueue` traitak.
- `src/pad.rs`: cache-lerro lerratzearen balia `CachePad`.
- `src/lap.rs`: eraztun mugatuen zenbaki kalkulua eta tarte mapaketa.
- `src/spsc_ring.rs`: eraztun SPSC mugatua eta banaketa malguren aldaera.
- `src/mpsc_ring.rs`: eraztun MPSC mugatua.
- `src/mpmc_ring.rs`: eraztun MPMC mugatua.
- `src/one.rs`: 1eko kapasitateko SPSC, MPSC, MPMC ilarak.
- `src/seg_spsc.rs`: ilara SPSC segmentatu mugalari gabekoa.
- `src/seg_mpsc.rs`: ilara MPSC segmentatu mugalari gabekoa, zenbaki kate bakarra, ekoizleen arteko FIFO globala.
- `src/seg_shard.rs`: MPSC eta MPMC kanal bereizitako ilarak partekatzen duten kanala mekanismoa: thread kanala cachea, 16 tarteeko instalazio malgu taula, lehen instalazio lehiaketa, erreserba bloke berreskuratzea, mapa-bitarra eskanatzea eta suntsitzea (`std` ezaugarria).
- `src/seg_mpsc_shard.rs`: ilara MPSC mugalari gabeen ekoizle thread-aren arabera bereizitako aldaera, 16 `MpscSeg` kanala independente, thread berean FIFO, thread artean ordenatuta gabe (`std` ezaugarria).
- `src/seg_mpmc.rs`: ilara MPMC segmentatu mugalari gabekoa, zenbaki kate bakarra, ekoizleen arteko FIFO globala.
- `src/seg_mpmc_shard.rs`: ilara MPMC mugalari gabeen ekoizle thread-aren arabera bereizitako aldaera, 16 `MpmcSeg` kanala independente, kontsumidoreak kanala guztiak eskanatzen ditu; thread berean FIFO, thread artean ordenatuta gabe (`std` ezaugarria).
- `src/intrusive.rs`: zerrenda MPSC inbasiboa eta nodoak.
- `src/awake.rs`: hiru-egoerako abandikatze bandera.
- `src/sleep_gate.rs`: lo atea `SleepGate`, bidean dagoen bereizketa egoera `PENDING` barne.
- `src/oneshot.rs`: balio bakarreko elkargun bakana `OneshotTx`, `OneshotRx` eta `oneshot` (`std` ezaugarria).
- `src/backoff.rs`: biraketa eta utzera atzerapena.
- `src/park.rs`: prozesu-barneko helbide-egonda, abandikatzea eta soinu-eragilea (`std` ezaugarria).
- `src/barrier.rs`: abandon mugako memori hesiak. `light_barrier` / `heavy_barrier` bikote asimetrikoa osatzen dute (Linux expedited `membarrier` erregistratuta badu, bide beroak hardware hesia zer da, Windows `compiler_fence` + bide hotza `FlushProcessWriteBuffers` erabiltzen du), `sc_fence` SC protoiko simetrikoaren hardware hesia bakarra da, `light_barrier_free` honako protoiko asimetrikoaren zati arina hardware hesiarik gabe dagoen jakinarazten du (deilekua bi protoiken artean aldea aukeratzeko balio du).
- `src/park_shared.rs`: prozesuen arteko `SharedPark` mugitzailea (`std` ezaugarria) eta `std` gabe erabilgarri dagoen partekatutako egon taula.
- `src/shm_ring.rs`: partekatutako memoriaren SPSC eta MPSC eraztunak (`shm` ezaugarria).
- `src/shm_slab.rs`: partekatutako memoriaren orri-plakoa (`shm` ezaugarria).
- `src/error.rs`: `ShmError` (`shm` ezaugarria).

## Erabilera eta interfazea

Prozesu-barneko eraztunak, tarte bakarrak eta ilara segmentatuak guztiak `hio_queue::RawQueue` implementatzen dute. Trait-a inportatu ondoren `try_push` eta `try_pop` erabiltzen dira. `LazySpscRing` `RawQueue` soilik implementatzen du; gainerako eraztun mugatuak, tarte bakarreko ilarak eta ilara segmentatuak `RawSelectQueue` ere implementatzen dute, hautatzaileak bi-etapakako datu hartzeko balio du.

### Eraztun mugatuak

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
ring.try_push(1_u32).unwrap();
assert_eq!(ring.try_pop(), Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(ring.push_batch(&mut src), 2);
```

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)`, `MpmcRing::new(cap)` `cap` logika kapasitateko ilarak sortzen ditu.

`SpscRing` eta `LazySpscRing` `push_batch` eta `pop_batch` ematen dituzte, `MpscRing` `pop_batch` ematen du. `LazySpscRing` lehen idazketan tarte-erroa ez du banatzen, `is_allocated` egoera hori jakinarazten du.

`MpscRing` eta `MpmcRing` `Release` tarte karpelak elementuak argitaratzeko eta hesi asimetrikoak erabiltzen ditu (ekoizle hesi arina, egoera hesi astuna), hautatzailearen ilara hutsaren detekzioarekin parekatuta; `MpscRing` kontsumidore aldea bere cache-erroa soilik idazten du, ez du CAS egiten.

### Tarte bakarreko elkargunak eta ilara segmentatuak

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
seg.push(2_u32);
assert_eq!(seg.try_pop(), Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()`, `OneMpmc::new()` ez dute kapasiterik jaso, logika kapasitatea 1 finkoa da, egoera eta tarteak egitura barnean inlines daude.

`SpscSeg::new()`, `MpscSeg::new()`, `MpmcSeg::new()` ilara mugalari gabeak sortzen ditu. `push` ez du porerikoa itzultzen; `trim_spare` erreserba poolako blokeak askatzen ditu eta kopurua itzultzen du. Ilera mota hauen erreserba bloke kopuruak hurrenkera: 1, 8, 4.

### Ilara inbasiboak

```rust
use core::ptr::NonNull;
use hio_queue::{IntrusiveMpsc, MpscNode, PopRes};

let queue = IntrusiveMpsc::new();
let mut node = MpscNode::new();
// SAFETY: nodoa bereiztua da eta helbidea ilaratik ateratze arte baliodun mantentzen da
unsafe { queue.push(NonNull::from(&mut node)) };
match unsafe { queue.try_pop() } {
  PopRes::Item(_) => {}
  PopRes::Empty => {}
  PopRes::Busy => {}
}
```

`IntrusiveMpsc::new` stack banaketan stub nodo bat banatzen du. `push` `swap` batekin nodoak lotzen ditu; `try_pop` ekoizleak lotura oraindik osatu gabe bada `PopRes::Busy` itzultzen du, `drain_batch(limit, on_item)` `Busy`-etan biraka egiten du, eta kontsumidore bakarreko murrizketan baten-erremata ateratze ondoren kopurua itzultzen du.

### Abandikatzea, atzerapena eta aparkalekua

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// Bidaltzailea: helburua piztuta badago, true itzultzen da, sistema deia ez da behar; abandon bidea onartu gabe bada, bere sistema deia abiarazten du
let already_awake = flag.mark_notified();
// Helburu zikloa: IDLE argitaratu, helburuarekin lehiakide abandon dagoen jakinarazi
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

`AwakeFlag` `new` `AWAKE` egoera itzultzen du; `set_awake` prozesatuko adispenak ezabatzen ditu, `reset_to_idle` lo egitera joan aurretik `IDLE` argitaratzen du. `mark_notified` abandikatzea gogoratzen du eta ea orain sistema deia behar den jakinarazten du: helburua piztuta dagoenean egia itzultzen du; `NOTIFIED` bita soilik badago, beste bidaltzailerako deia bidean dagoela adierazten du, mugatutako biraketa utzera egon onartu arte, helburua `AWAKE` bihurtzen bada iritsitako bezala hartzen da, bereizketa atzera eramatea bada berriro bereizten du eta gezia itzultzen du, deilekua sistema deia abiarazteko.

`BackoffCfg::new(spin_limit, yield_limit)` aurrekontua zehazten du; `Backoff::new` gauriko konfigurazio orokorra erabiltzen du, `with_cfg` konfigurazio esplizitua erabiltzen du, `with_profile` `HardwareProfile`-tik deribatutako biraketa eta utzera sakonera jaso egiten du, `for_selector_wait` hautatzailearen blokeo egonda-rako balio du. `spin`, `snooze`, `yield_now` sekuentzia aurreratzen dute, `is_done` aurrekontua agortu dela jakinarazten du, `reset` hasi berri egiten du. `set_cfg` prozesu mailako konfigurazioa ordezten du, `active_cfg` efektuko konfigurazioa itzultzen du.

`hio_queue::park` moduluko `wait`, `wait_timeout`, `wake_one`, `wake_all` `AtomicU32` eragiketak dira. `Doorbell` `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` eta `park_until` ematen ditu.

### Ilara mentzoko interfazea

`RawQueue` `Item` eta `IS_BOUNDED` definitzen ditu, eta hurrengo metodoak ematen ditu:

- `unsafe try_push_ptr`: pointerretik elementu bat mugitzen du, arrakastan jabetza ilarari transferitzen zaio.
- `try_push`, `try_push_one`: balioz sartu, porerikoa balioa itzultzen du. `try_push_one` behin bakarrik detektatzen du: eraztuna beteta berehala porerikoa da, bidaltzailerako eraztun-beteta tolerantzia biraketa ez da exekutatzen, asinkrono bidalketak eta `try_send` berriro saioko aurrekontua berez kudeatzeko balio du.
- `try_pop`, `try_pop_final`, `try_pop_cached`: elementuak ateratzen ditu; azken biak egonda eta hautatu bideetarako berriro egiaztatzeko balio dute.
- `len`, `cap`, `is_empty`, `is_full`: luzera eta kapasitatea bilatzen dira, ilara mugalari gabekoen `cap` `None` itzultzen du.

`RawSelectQueue` `Token` eta `CLAIM_ON_SELECT` gehitzen ditu, eta hauek ematen ditu:

- `try_select`: hurrengo irakurri daitekeen elementua hautatzen saiatzen da eta tokena itzultzen du; `CLAIM_ON_SELECT` egia bada, aldi berean tarte okupatzen du.
- `unsafe read_token`: tokenaren arabera elementua kanpora ateratzen du.
- `unsafe drop_token`: irakurri gabeko tarte okupazio tokena baztertzen du; `CLAIM_ON_SELECT` egia bada deia behar da.

`MpmcRing`, `OneMpmc` eta `MpmcSeg` `CLAIM_ON_SELECT` egia da, gainerako implementazioetan gezia da.

`CachePad<T>` balioa cache-lerrotara lerratzen du, `CachePad::new` konstruitzen du, `into_inner` barruko balioa ateratzen du.

### Prozesuen arteko egonda

`OsSharedPark` `hio_trait::SharedPark` `wait_u32`, `wake_one` eta `wake_all` implementatzen ditu. macOS `dlsym` bidez `os_sync_wait_on_address` analizatzen du, Linux `FUTEX_WAIT_BITSET` eta monotono orologiaren muga denbora erabiltzen ditu, Miri prozesu-barneko taula erabiltzen du; beste sistemek `Unsupported` itzultzen dute.

`ShmParkTable<BUCKET>` partekatutako eremu buruan dagoen egon zenbaketa taula da, `magic`, `region_hash` eta `wait_cnt_li` ditu, `init_in_place(region_hash)` inicializazioa osatzen du. Zoto bakoitzeko erroak biraketa epoch goiko 16 bitean jartzen ditu, gauriko epoch-eko egon zenbaketa beherako 16 bitean, `waiter_epoch` eta `waiter_count` bi erdiak banan-banan irakurten dituzte, `pack_waiter(epoch, cnt)` kokapen horretan paketatzen du. Windows prozesuen arteko egonda `epoch & 15` arabera 16 izendaturiko semafono birakatzen ditu, zoto berean helbide desberdinek ez dute elkarrostea abandikatze lapur.

`ShmParkCtx { table, base_addr }` egon taula eta prozesu uneko mapaketa oinarria lotzen ditu, `rel_offset` erro helbidea mapaketa barruko desplazamendu bihurtzen du.

### Partekatutako memoriaren eraztunak eta orri-egiturak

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

`ShmSpscRing` eta `ShmMpscRing` partekatutako eremuen oinarria gutxienez 128 byte lerratuta dago, `ShmRingHdr`, `ShmProducerLine`, `ShmConsumerLine` deskaldirik 0, 128, 256 daude banaka. Bi eraztunek eta `ShmPagedSlab`-ek elementu motak `Copy` eskatzen dute.

Konstruktzioa eta lotzea:

- `required_byte_len(cap)` zehazki byte kopurua itzultzen du.
- `init_in_slice` idazteko tartean inicializatzen du.
- `unsafe init_raw` mapaketa pointer mentzoan inicializatzen du.
- `unsafe attach_raw` eta `unsafe attach_shm` inicializatutako mapaketa gainean lotzen dute; `attach_shm` `hio_trait::ShmRegion` jaso egiten du.

`ShmSpscRing` `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full`, `cap` ematen ditu. `ShmMpscRing` `try_push`, `try_pop`, `len`, `is_empty`, `cap` ematen ditu.

SPSC eraztunak ekoizle eta kontsumidore egoera bereizten ditu, lan-prozesu bakoitzaren PID-entzat eraztun bakarra erabiltzeko egokia da. MPSC eraztunek ekoizle elkar-trust aipatzen dute: ekoizleak `tail` bereizi ondoren, `slot.turn` argitaratu aurretik erorita bada, kontsumidorea amaitu gabeko tarte horretan geldituko da.

`ShmPagedSlab` aurre-mapa orri finkoan tarte banatzen ditu, eta `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` eta `for_each_live` ematen ditu.

Tarte egoerak `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE`, `TAG_RETIRED` markak adierazten dituzte, belauna `GEN_MAX` lortzen duenean irrikera irrotzera pasatzen da. `ShmHandle` orri zenbakia, tarte zenbakia eta belauna paketatzen ditu, eta `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` eta `from_u64` ematen ditu.

`ShmError` `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` eta `SlabFull` barne hartzen ditu. `ShmSlabHdr` eta `ShmSlabSlot` esportatutako planko burua eta tarte egitura dira.

## Prestazio-ebaluazioaren xehetasunak

${ ./bench/detail.md }
