# hio_bare

Backend-ul hio pentru bare-metal și unikernel. Înlocuiește apelurile de sistem printr-un `BarePlatHook` furnizat de codul la nivel de placă: ceas monoton, așteptare scurtă `sevl`/`wfe`, somn lung `wfi` și întreruperi inter-nucleu, precum și două inele de completare pentru dispozitive de bloc și interfețe de rețea. Capacitățile de domeniu precum enumerarea volumeslor, supravegherea montărilor, memoria partajată, izolarea sarcinilor, consola și semnalele se conectează prin hook-uri modulare de domeniu, fără a impune îngrămădirea tuturor dispozitivelor într-o singură interfață.

Driverul depinde doar de `core` și `alloc` și poate fi compilat direct cu `target_os = "none"`. Trimiterea rămâne în responsabilitatea thread-ului de ciclu: la runtime se preia descriptorii din coada de trimitere și se programează dispozitivul; la finalizare se completează inelul de al cârligului cu `BareDoneItem`. Cârligul execută doar operații pe partea de întrerupere, fără alocare și fără lockuri blocante. Cârligele de domeniu se execută sincron pe nucleul deținător, pot deține un lock la nivel de placă pe durată scurtă, dar nu pot bloca sau adormi.

## Funcții principale

- Două inele de trimitere și două inele de completare: cererile pentru dispozitive de bloc și rețea sunt în cozi separate; codul la nivel de placă ia descriptorii pe cozi, iar partea de întrerupere completează pe cheia de slot.
- Creștere la cerere a tabelului de sloturi: la pornire driverul nu rezervă sloturi, capacitatea crește pe pagini la prima scriere până la limita `sq_cap`, iar adresele de slot rămân stabile pe toată durata de viață a descriptorului.
- Protejare anti-reutilizare prin generație: la eliberarea slotului, generația se incrementează; completările întârziate după anularea unui task sunt marcate ca expirate datorită neconcordanței de generație și nu lovesc slotul reutilizat.
- Trezire fără pierderi: generația de trezire și contorul de finalizări sunt împachetate într-un `AtomicU64`, notificarea este revendicată printr-un singur CAS și generația este avansată; înainte de somn se validează în aceeași secțiune critică, așteptările scurte folosesc `sevl`/`wfe`, iar cele lungi folosesc `wfi` plus întrerupere între nuclee.
- Funcții ortogonale: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` sunt independente; toate sunt dezactivate implicit și pot fi combinate liber pentru compilare pe `aarch64-unknown-none` și `x86_64-unknown-none`.
- Hook-uri de domeniu plug-in: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` sunt montate prin `BareDriver::set_*_hook`; în lipsa hook-ului, capacitatea corespunzătoare returnează `Unsupported`, iar `cap()` dezactivează în consecință acea capacitate.
- Verificare de apartenență a mânerului: mânerii de monitorizare a montării și a semnalelor conțin un identificator de deținător; dacă sunt utilizați de un alt driver, se returnează `InvalidInput`, prevenind operații pe sloturi neconexe.
- Fără dependențe de biblioteca standard: erorile interne ale driverului implementează un `Display` scris manual și sunt convertite în `hio_trait::IoError`, păstrând codurile de stare originale ale dispozitivului; hook-urile de domeniu returnează direct `IoResult`, iar interfața publică nu expune enumerația internă de erori.

## Gating de funcționalități

| Nume funcționalitate | Activează împreună | Capabilități adăugate |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Implicit gol | Niciuna | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` și `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Niciuna | `ShmDriver`, `BareShmRegion`, `BareShmHook` și constante de aliniere |
| `proc` | Niciuna | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` este introdus doar în slice-urile care necesită o tabelă de sloturi recuperabile; `shm` și `proc` sunt acoperite în întregime de cârlige de domeniu și nu aduc această dependență.

## Structura fișierelor

| Fișier                   | Conținut                                                             |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Export de module și interfață publică.                                |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` și `BareNullHook` portabil.           |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, cozi de descriptori și o tabelă de sloturi care crește la cerere. |
| `src/future.rs`          | Task de operație așteptând finalizarea: stare, rezultat de lungime fixă, buffer de citire și buffer de scriere. |
| `src/error.rs`           | Clasificarea erorilor interne și decodificarea stării de finalizare. |
| `src/event_queue.rs`     | Coadă de evenimente comună pentru montare, director și consolă.      |
| `src/op.rs`              | Opcode-uri ale descriptorului, biți de opțiuni și biți de flag de finalizare. |
| `src/fs.rs`              | Implementarea `FsDriver` și `BareFile`.                              |
| `src/fs_bulk.rs`         | Implementarea `FsBulkDirDriver`: director în lot și informații de volum. |
| `src/net.rs`             | Implementarea `NetDriver`, `BareSock`, `BareUnboundSock` și `BareBufPool`. |
| `src/watch.rs`           | Implementarea `WatchDriver`, `BareDirWatch` și coada de evenimente a directorului. |
| `src/mount.rs`           | Implementarea `MountWatchDriver`, `BareMountWatch` și coada de evenimente hot-plug. |
| `src/shm.rs`             | Implementarea `ShmDriver` și `BareShmRegion`.                        |
| `src/proc.rs`            | Implementarea `ProcSpawnDriver` și interogarea stării de ieșire.     |
| `src/tty.rs`             | Implementarea `TtyDriver`, `BareRawGuard` și coada de evenimente a consolei. |
| `src/signal.rs`          | Implementarea `SignalDriver`, `BareSignal` și livrarea bitmap-ului de întrerupere. |
| `tests/bare_sim.rs`      | Simulare deterministă: injectare completări, întrerupere inter-nucleu, timeout și anulare. |
| `tests/bare_ext_sim.rs`  | Simulare cârlige de domeniu: enumerare volumuri, montare, pagini partajate, taskuri, consolă și semnale. |

## Utilizare și interfață

Codul la nivel de placă implementează mai întâi cârligul, apoi îi încredințează driverul thread-ului de ciclu:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Schelet de cârlig la nivel de placă: fiecare metodă citește sau pilotează hardware-ul corespunzător.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Citește timer-ul la nivel de placă
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Declanșează sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Re-verifică eticheta de trezire, apoi wfi sau hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Declanșează întrerupere inter-nucleu
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Mută completările de bloc în așteptare în out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Mută completările de rețea în așteptare în out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Thread-ul de ciclu mai întâi eliberează descriptorii din stadiu, îi folosește pentru programarea dispozitivului, apoi așteaptă finalizarea sau trezirea inter-nucleu.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programează dispozitivul de bloc cu item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` acceptă un `Arc<dyn BarePlatHook>`; codul la nivel de placă poate păstra un mâner al aceluiași cârlig pentru injectarea de întreruperi, în timp ce thread-ul de ciclu deține în continuare `Rc<BareDriver>`.

### Driver

- `new` / `new_on`: creează driverul și mânerul de trezire conform `DriverCfg`; procesorul logic implicit este zero.
- `with_shared_hook`: creează driverul cu un cârlig partajat, permitând menținerea intrării de întrerupere pe partea de placă.
- `now_ns`: citește ceasul monoton la nivel de placă, îndeplinind totodată `Clock`.
- `flush_submit`: mută descriptorii din stadiu în coada de trimitere accesibilă; dacă `submit_all` este fals, se mută cel mult 32 pe o singură operație.
- `drain_blk_submit_li` / `drain_net_submit_li`: extrage descriptorii pe categoria de dispozitiv și returnează numărul de intrări scrise.
- `submit_wait`: mai întâi trimite, apoi golește cele două inele de completare; la absența completărilor intră în așteptare scurtă sau `wfi` conform timeout-ului; trezirea prin întrerupere inter-nucleu returnează zero.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: contoare pentru sloturile în curs, finalizările învechite, orfanii eliberați de finalizare după anulare, descriptorii în stagiu și descriptorii în așteptare de preluare.
- `local_wake`: returnează un `BareWake` care indică acest ciclu.
- `BareQueue` distinge cozile de trimitere pentru dispozitive bloc și rețea; `slot_leak_cnt` raportează sloturile încă nerevenite la distrugerea driverului, pentru ca testele la nivel de placă să verifice scurgerile.

### Platformă și topologie

- `BarePlatform<H>` implementează `Platform`: `probe_topo` returnează un `BareTopo` monoclic, `new_driver` construiește cârligul cu `H::default()`; plăcile care necesită parametri de runtime folosesc direct `BareDriver::new_on`.
- `BareTopo::new` (și `Default`) construiește o topologie de performanță omogenă cu un singur nucleu, `with_cpu_li` acceptă tabelul de procesoare al plăcii; `pin_current` înregistrează nucleul curent, `pin_verify` verifică înregistrarea.
- `BareWake` implementează `RemoteWake`: `wake` incrementează eticheta de trezire și declanșează o întrerupere inter-nucleu; `wake_from_core` folosește `sev` când nucleul sursă este nucleul deținător.

### Sistem de fișiere

Cu `fs` activat se implementează `FsDriver`; tipul mânerului este `BareFile`, iar `Cap::direct_io` este adevărat.

- Deschiderea, citirea, scrierea, sincronizarea, redimensionarea, prealocarea, sugestii de acces și închiderea trec toate prin coada de trimitere de bloc; bufferele și căile sunt deținute de task până la finalizare.
- `file_stat` și `fs_stat` copiază `FileStat` scris înapoi de dispozitiv din bufferul de rezultat al slotului; bufferul de rezultat are o dimensiune fixă de 128 de octeți.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` și `fs_sync_dir` completează doar starea.
- `fs_read_dir` returnează `Unsupported`: înregistrările de director conțin nume de fișiere de lungime variabilă, iar ABI-ul de descriptor de lungime fixă nu le poate exprima; placa trebuie să-și definească propriul format de înregistrări.

### Rețea

Cu `net` activat se implementează `NetDriver`.

- `sock_open` alocă un număr de socket și trimite un descriptor de control în coada de trimitere de rețea; biții de opțiuni se găsesc în modulul `op`; `sock_adopt` convertește un mâner nebinderit într-un `BareSock` deținut de ciclu.
- `buf_pool_new` returnează un `BareBufPool`, înregistrând numărul de bucăți și octeții pe bucată; se refuză dacă numărul de bucăți sau octeții pe bucată sunt zero. `ManagedBuf` este `Vec<u8>`.
- `sock_close` trece prin inelul de completare de rețea; la finalizare se returnează mânerul.

### Monitorizare

Cu `watch` activat se implementează `WatchDriver`.

- `dir_watch_open` păstrează calea și biții de filtrare, refuzând filtrul vid; placa, după detectarea unei modificări a directorului pe thread-ul de ciclu, apelează `inject_dir_event`; driverul latch-uiește evenimentul și trezește taskul corespunzător.
- La destructurarea mânerului de monitorizare se șterg evenimentele și așteptătorii proprii; chiar și fără un `dir_watch_close` explicit, nu rămân resturi.
- `dir_watch_next` preia o singură dată toate evenimentele respectivului monitor; la anularea taskului se șterg doar așteptătorii, fără a lăsa evenimente în urmă.
- `dir_watch_close` este idempotent; evenimentele după închidere sunt aruncate, iar așteptările ulterioare returnează `Closed`.
- `proc_wait_exit` și `raw_fd_wait` trec prin inelul de finalizare al rețelei, decodificând respectiv starea de ieșire și indicatorul de disponibilitate; handle-ul de monitorizare pentru descriptorul brut este `BareRawHandle`. Dacă `proc` este activat simultan și este montat un cârlig, `proc_wait_exit` întreabă mai întâi `BareProcHook::wait_exit`, iar când cârligul returnează `Unsupported`, se revine la inelul de finalizare.

### Cârlige de domeniu

Cârligele de domeniu sunt păstrate în driver sub forma `&'static dyn` și se montează cu `set_*_hook`. Cârligele nemontate fac ca apelul corespunzător să returneze `Unsupported`, iar `IoDriver::cap()` elimină bitul corespunzător; constanta `CAP` reflectă în continuare funcționalitățile din timpul compilării. `BareNullHook` este implementarea complet vidă a cârligelor de platformă, folosită pentru teste și pentru pornirea la nivel de placă înainte de conectarea hardware-ului.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` și `volume_info` susțin `FsBulkDirDriver`; `mount_list` furnizează un instantaneu inițial pentru monitorizarea montării. Înregistrările de director sunt produse direct de stratul de volumi read-only la nivel de placă, fără a trece prin descriptori de bloc.
- `MountWatchDriver` (`watch`): la prima deschidere, `mount_watch_open` semănează un instantaneu prin cârlig; placa raportează evenimentele hot-plug cu `inject_mount_event`, iar driverul actualizează instantaneul și trezește taskurile așteptătoare. Dacă un monitor are un backlog de peste 8 evenimente, se colapsează într-un singur `Overflow`; apelantul trebuie să recitească `mount_list`. Mânerul conține un identificator de deținător; înmânarea unui altui driver returnează `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` returnează din pool-ul de pagini fizice rezervate adresa de bază mapată direct și handle-ul fizic; driverul validează alinierea și lungimea, iar `BareShmRegion` returnează cota prin `shm_free` la distrugere. Alinierea implicită este 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` acceptă până la 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` preia prin `shm_adopt` regiunea deja transferată, iar implicit returnează `Unsupported`.
- `BareProcHook` (`proc`): `spawn` returnează pid-ul și mânerul pipe-urilor de flux standard; `signal` livrează un `ProcSignal`; `wait_exit` raportează un `ProcExitStatus`; `proc_wait_status` expune interogarea stării de ieșire.
- `BareConsoleHook` (`tty`): `info` returnează `TtyInfo`, `set_raw` returnează starea brută de dinainte de comutare; `BareRawGuard` restaurează exact această stare la distrugere și poate fi imbricat în siguranță. Placa folosește `inject_tty_event` pentru a raporta apăsări de taste, tasta de întrerupere sau modificări ale dimensiunii ferestrei, iar `tty_next_event` trezește sarcinile în așteptare; limita pentru un singur eveniment este `BARE_TTY_EVENT_MAX`, iar tipurile de eveniment sunt `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): handler-ul de întrerupere setează doar biții unui bitmap atomic; `take_pending` golește pe nucleul de ciclu. Driverul latch-uiește fiecare semnal pe monitorul care l-a solicitat și trezește taskul; semnalele repetate se fuzionează. `inject_signal`/`inject_signal_set` permit thread-ului de ciclu să livreze direct. Mânerul de monitorizare verifică de asemenea apartenența; un mâner extern returnează `InvalidInput`.

## ABI a descriptorului

`BareSubmitItem` este un descriptor `#[repr(C)]` cu 12 câmpuri (inclusiv câmpul de padding explicit `_pad`); `slot_key` zero înseamnă doar control, fără reciclare a completării. Modulul `op` definește opcode-uri stabile:

- operații de fișier 1–16, operații de rețea 32 și 33, operații de monitorizare 48 și 49.
- `flag` poartă opțiuni de deschidere, nivel de sincronizare, sugestie de acces sau direcție de gata; `handle` este mânerul fișierului, socket-ului, monitorului sau procesului; `off` împreună cu `arg0`, `arg1` poartă deplasarea și scalarii adiționali; `addr` și `len` descriu intrarea, `out_addr` și `out_len` descriu ieșirea de lungime fixă.

`BareDoneItem` este un record `#[repr(C)]` de 16 octeți: `slot_key` indică înapoi slotul, `res` este numărul de octeți, mânerul sau starea negativă, `flag` este flag-ul de gata sau de ieșire. Starea negativă se mapează în `IoError`, păstrând codul original.

