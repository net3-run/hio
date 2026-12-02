# hio_bare

Bare-metal i unikernel backend za hio. Umjesto poziva operativnog sustava koristi `BarePlatHook` koji osigurava kod razine ploče: monotonski sat, kratka čekanja `sevl`/`wfe`, dugi san `wfi` i međuprocesorski prekid, te dva prstena dovršetka za blok uređaje i mrežne kartice. Domenske mogućnosti poput enumeracije volumena, praćenja montaže, djeljene memorije, izolacije zadataka, konzole i signala priključuju se putem modulnih domenskih kuka, bez potrebe da se svi uređaji natjere u isto sučelje.

Upravitelj ovisi samo o `core` i `alloc`, a na `target_os = "none"` može se izravno prevesti. Slanje i dalje vodi niti petlje: runtime preuzima opisnike iz reda slanja i programira uređaj; nakon završetka uređaja vraća `BareDoneItem` u prsten završetka hooka, a hook izvodi samo operacije na strani prekida bez dodjele i bez blokirajućih zaključavanja. Domaenski hookovi sinkrono se izvršavaju na vlasničkoj jezgri, mogu kratko držati pločni zaključaj, ali ne smiju blokirati ili spavati.

## Osnovne značajke

- Dva prstena slanja i dva prstena završetka: zahtjevi za blokovske uređaje i mrežu redaju se odvojeno, pločna koda preuzima opisnike po redovima, a na strani prekida završetak se vraća prema ključu slot-a.
- Rast tablice slot-ova po potrebi: pri pokretanju upravitelja nema rezerviranih slot-ova, kapacitet raste po stranicama s prvim zapisom do gornje granice `sq_cap`, adresa slot-a ostaje stabilna tijekom cijelog životnog ciklusa opisnika.
- Generacija sprječava ponovno korištenje: pri oslobađanju slot-a generacija se uvećava, kasni završetak nakon poništavanja zadatka računa se kao zastarjeli završetak jer generacija ne odgovara, pa ne pogoduje ponovno korištenom slot-u.
- Buđenje bez gubitka: oznaka buđenja i brojač dovršetaka spakirani su u jedan `AtomicU64`; jednim CAS-om preuzima se obavijest i unapređuje generacija; prije spavanja provjerava se u istoj kritičnoj sekciji; kratko čekanje koristi `sevl`/`wfe`, a dugo čekanje `wfi` uz međuprocesorski prekid.
- Orogonalne značajke: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` – svaka neovisna; zadano su sve isključene, a mogu se proizvoljno kombinirati za prevodnju na `aarch64-unknown-none` i `x86_64-unknown-none`.
- Plugabilni domenski hookovi: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` priključuju se putem `BareDriver::set_*_hook`; ako hook nedostaje, odgovarajuća sposobnost vraća `Unsupported`, a `cap()` također isključuje tu sposobnost.
- Provjera vlasništva ručki: ručke za nadzor montiranja i nadzor signala nose oznaku vlasnika; kad se predoče drugom upravitelju, vraća se `InvalidInput`, pa se ne događa pogrešno djelovanje na nepovezane slot-ove.
- Bez ovisnosti o standardnoj biblioteci: interne pogreške upravitelja implementiraju ručno napisanu `Display` implementaciju i pretvaraju se u `hio_trait::IoError`, čuvajući izvorne statusne kodove uređaja; domenske kuke izravno vraćaju `IoResult`, a javno sučelje ne izlaže interne enumeracije pogreške.

## Kontrola značajki

| Naziv značajke | Povlači i | Dodatne mogućnosti |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Zadano prazno | Ništa | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` i `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Ništa | `ShmDriver`, `BareShmRegion`, `BareShmHook` i konstante poravnanja |
| `proc` | Ništa | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` uvodi se samo u dijelovima kojima je potrebna tablica utora koja se može reciklirati; `shm` i `proc` u cijelosti pokrivaju domenski hookovi i ne uvlače tu ovisnost.

## Raspored datoteka

| Datoteka                | Sadržaj                                                              |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Izvoz modula i javni sučelje.                                        |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` i prenosiv `BareNullHook`.            |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, red čekanja deskriptora i tablica utora koja raste prema potrebi. |
| `src/future.rs`          | Operativni zadaci za čekanje završetka: stanje, rezultati fiksne duljine, čitana i pisana spremišta. |
| `src/error.rs`           | Klasifikacija unutarnjih pogreški i dekodiranje stanja završetka.     |
| `src/event_queue.rs`     | Zajednički red događaja za montiranje, direktorije i konzolu.        |
| `src/op.rs`              | Operativni kodovi opisnika, bitovi opcija i bitovi oznaka završetka. |
| `src/fs.rs`              | Implementacija `FsDriver` i `BareFile`.                               |
| `src/fs_bulk.rs`         | Implementacija `FsBulkDirDriver`: grupno nabrajanje direktorija i informacije o zapisima. |
| `src/net.rs`             | Implementacija `NetDriver`, `BareSock`, `BareUnboundSock` i `BareBufPool`. |
| `src/watch.rs`           | Implementacija `WatchDriver`, `BareDirWatch` i red događaja direktorija. |
| `src/mount.rs`           | Implementacija `MountWatchDriver`, `BareMountWatch` i red događaja toplog ubacivanja/izvlačenja. |
| `src/shm.rs`             | Implementacija `ShmDriver` i `BareShmRegion`.                          |
| `src/proc.rs`            | Implementacija `ProcSpawnDriver` i upit o stanju završetka.           |
| `src/tty.rs`             | Implementacija `TtyDriver`, `BareRawGuard` i red događaja konzole.    |
| `src/signal.rs`          | Implementacija `SignalDriver`, `BareSignal` i isporuka prekida putem bitnih mapa. |
| `tests/bare_sim.rs`      | Deterministička simulacija: ubacivanje završetaka, međujezgrinski prekidi, istek vremena i poništavanje. |
| `tests/bare_ext_sim.rs`  | Simulacija domenskih hookova: nabrajanje zapisa, montiranje, zajedničke stranice, zadaci, konzola i signali. |

## Upotreba i sučelje

Pločna koda prvo implementira hook, zatim predaje upravitelj niti petlje:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Skelet pločnog hooka: svaka metoda čita ili pokreće odgovarajući hardver.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // čitanje pločnog tajmera
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // potičanje sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // ponovna provjera generacije probuđenja, zatim wfi ili hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // potičanje međujezgrinskog prekida
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // premještaj zaleglog završetka bloka u out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // premještaj zaleglog završetka mreže u out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Niti petlje prvo isprazni privremene opisnike, njima programira uređaje, zatim čeka završetak ili probuđenje s druge jezgre.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programiranje blokovskog uređaja pomoću item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` prihvaća `Arc<dyn BarePlatHook>`, pločna koda može zadržati ručku istog hooka za ubacivanje prekida, dok niti petlje i dalje drži `Rc<BareDriver>`.

### Upravitelj

- `new` / `new_on`: stvara upravitelj i ručku za probuđenje prema `DriverCfg`, logička jezgra zadano je nula.
- `with_shared_hook`: stvara upravitelj s podijeljenim hookom, olakšavajući pločnoj strani zadržavanje ulaza za prekid.
- `now_ns`: čita pločni monoton sat, istovremeno zadovoljava `Clock`.
- `flush_submit`: premješta privremene opisnike u dopremivi red slanja; kad je `submit_all` lažno, premješta najviše 32 po putu.
- `drain_blk_submit_li` / `drain_net_submit_li`: izvlači opisnike po kategoriji uređaja, vraća broj upisanih stavki.
- `submit_wait`: prvo šalje, zatim ispražnjava dva prstena završetka; nema li završetka, prema isteku vremena ulazi u kratko čekanje ili `wfi`, kad ga međujezgrinski prekid probudi vraća nulu.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: brojevi utora u obradi, zastarjelih dovršetaka, siročadi koju dovršenje oslobodi nakon otkazivanja, privremeno pohranjenih deskriptora i deskriptora koji čekaju preuzimanje.
- `local_wake`: vraća `BareWake` koji pokazuje na ovu petlju.
- `BareQueue` razlikuje blokovske i mrežne redove za predaju; `slot_leak_cnt` izvješćuje o utorima koji nisu vraćeni pri uništenju drivera, za provjeru curenja u testovima na razini ploče.

### Platforma i topologija

- `BarePlatform<H>` implementira `Platform`: `probe_topo` vraća `BareTopo` s jednim jezgrom, `new_driver` gradi hook s `H::default()`; ploče koje trebaju parametre u vrijeme rada koriste izravno `BareDriver::new_on`.
- `BareTopo::new` (i `Default`) konstruira jednojezgrenu homogenu topologiju performansi, `with_cpu_li` prihvaća tablicu procesora koju donosi ploča; `pin_current` bilježi trenutnu jezgru, `pin_verify` provjerava zapis.
- `BareWake` implementira `RemoteWake`: `wake` uvećava generaciju probuđenja i potiče međujezgrinski prekid, `wake_from_core` koristi `sev` kad izvorna jezgra i jest vlasnička jezgra.

### Datotečni sustav

Kad je `fs` aktiviran, implementira se `FsDriver`, vrsta ručke je `BareFile`, `Cap::direct_io` je istinito.

- Otvorivanje, čitanje, pisanje, sinhronizacija, prilagodba duljine, predodjela, preporuka pristupa i zatvaranje idu kroz red slanja bloka; spremišta i putanje zadržava zadatak do završetka.
- `file_stat` i `fs_stat` kopiraju `FileStat` koji uređaj upiše iz spremišta rezultata slot-a; spremište rezultata je fiksno 128 bajtova.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` i `fs_sync_dir` vraćaju samo stanje.
- `fs_read_dir` vraća `Unsupported`: zapisi direktorija nose varijabilne duljine imena datoteka, ABI s fiksnom duljinom opisnika to ne može izraziti, ploča treba svoj format zapisa.

### Mreža

Kad je `net` aktiviran, implementira se `NetDriver`.

- `sock_open` dodjeljuje broj utičnice i dostavlja upravljački opisnik u mrežni red slanja, bitovi opcija vidi u modulu `op`; `sock_adopt` pretvara nevezanu ručku u `BareSock` u vlasništvu petlje.
- `buf_pool_new` vraća `BareBufPool`, bilježi broj blokova i broj bajtova po bloku; odbija kad je broj blokova ili bajtova po bloku nula. `ManagedBuf` je `Vec<u8>`.
- `sock_close` ide kroz mrežni prsten završetka, nakon završetka vraća ručku.

### Nadzor

Kad je `watch` aktiviran, implementira se `WatchDriver`.

- `dir_watch_open` čuva putanju i bitove filtriranja, odbija prazan filter; ploča na niti petlje dobi promjenu direktorija pozove `inject_dir_event`, upravitelj zabilježi događaj i probudi odgovarajući zadatak.
- Ručka nadzora pri uništenju briše svoje događaje i čekače; čak i bez eksplicitnog `dir_watch_close` ništa se ne zadržava.
- `dir_watch_next` jednomput preuzme sve događaje tog nadzora; pri poništavanju zadatka brišu se samo čekači, događaji ostaju.
- `dir_watch_close` je idempotentno, događaji nakon zatvaranja se odbacuju, kasnija čekanja vraćaju `Closed`.
- `proc_wait_exit` i `raw_fd_wait` idu kroz mrežni prsten dovršetaka, redom dekodiraju izlazni status i zastavice spremnosti; ručka za promatranje sirovog deskriptora je `BareRawHandle`. Ako je istodobno omogućen `proc` i hook je postavljen, `proc_wait_exit` najprije pita `BareProcHook::wait_exit`, a kad hook vrati `Unsupported`, vraća se na prsten dovršetaka.

### Domaenski hookovi

Domenski hookovi svi se čuvaju u driveru u obliku `&'static dyn` i postavljaju se pomoću `set_*_hook`. Nepostavljeni hookovi uzrokuju da odgovarajući poziv vrati `Unsupported`, `IoDriver::cap()` će očistiti odgovarajući bit; konstanta `CAP` i dalje odražava značajke u vrijeme kompilacije. `BareNullHook` je potpuno prazna implementacija platformskih hookova, za testove i podizanje ploče koja još nije povezana sa sklopovljem.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` i `volume_info` podržavaju `FsBulkDirDriver`; `mount_list` osigurava početnu snimku za nadzor montiranja. Zapisi direktorija izravno proizvodi sloj samo za čitanje zapisa na ploči, ne prolaze kroz blokovske opisnike.
- `MountWatchDriver` (`watch`): `mount_watch_open` pri prvom otvaranju sije snimku putem hooka; ploća javlja toplo ubacivanje/izvlačenje s `inject_mount_event`, upravitelj ažurira snimku i budi čekajući zadatak. Kad jedan nadzor ima više od 8 zaleglosti, sklapa se u jedan `Overflow`, pozivač treba ponovno pročitati `mount_list`. Ručka nosi oznaku vlasnika, predočena drugom upravitelju vraća `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` iz skupa rezerviranih fizičkih stranica vraća osnovu izravnog preslikavanja i fizičku ručku; driver provjerava poravnanje i duljinu, a `BareShmRegion` pri uništenju preko `shm_free` vraća kvotu. Zadano poravnanje je 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` podržava do 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` preko `shm_adopt` preuzima već prenesenu regiju, a zadano vraća `Unsupported`.
- `BareProcHook` (`proc`): `spawn` vraća pid i ručke standardnih tokova, `signal` dostavlja `ProcSignal`, `wait_exit` javlja `ProcExitStatus`; `proc_wait_status` izlaže upit o stanju završetka.
- `BareConsoleHook` (`tty`): `info` vraća `TtyInfo`, `set_raw` vraća sirovo stanje prije prebacivanja; `BareRawGuard` pri uništenju točno vraća to stanje i može se sigurno ugnježđivati. Ploča pomoću `inject_tty_event` prijavljuje pritisak tipke, prekidnu tipku ili promjenu veličine prozora, a `tty_next_event` budi zadatke koji čekaju; gornja granica za jedan događaj je `BARE_TTY_EVENT_MAX`, a vrste događaja su `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): rutinski program prekida samo postavlja bitove atomarne bitne mape, `take_pending` ispražnjava na jezgri petlje; upravitelj bilježi svaki signal na nadzoru koji ga je zatražio i budi zadatak, ponavljajući signali se spajaju. `inject_signal`/`inject_signal_set` omogućavaju niti petlje izravnu isporuku. Ručke nadzora također provjeravaju vlasništvo, vanjska ručka vraća `InvalidInput`.

## ABI opisnika

`BareSubmitItem` je opisnik s 12 polja `#[repr(C)]` (uključujući eksplicitno polje za punjenje `_pad`), `slot_key` nula znači samo upravljanje bez opoziva završetka. Modul `op` daje stabilne operativne kodove:

- Operacije datotečnih sustava od 1 do 16, mrežne operacije 32 i 33, operacije nadzora 48 i 49.
- `flag` nosi opcije otvaranja, razinu sinhronizacije, preporuku pristupa ili smjer spremnosti; `handle` je ručka datoteke, utičnice, nadzora ili procesa; `off` uz `arg0` i `arg1` nose odsjeki i dodatne skalare; `addr` i `len` opisuju ulaz, `out_addr` i `out_len` opisuju izlaz fiksne duljine.

`BareDoneItem` je zapisa od 16 bajtova `#[repr(C)]`: `slot_key` ukazuje natrag na slot, `res` je broj bajtova, ručka ili negativno stanje, `flag` je oznaka spremnosti ili završetka. Negativno stanje preslikava se na `IoError`, izvorni kôd se čuva.

