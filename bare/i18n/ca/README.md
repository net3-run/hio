# hio_bare

El backend de matriu nua i unikernel de hio. Substitueix les crides del sistema operatiu per una `BarePlatHook` proporcionada pel codi del nivell de placa: rellotge monòton, esperes curtes amb `sevl`/`wfe`, son llarg amb `wfi` i interrupcions entre nuclis, així com dos anelles de completament per a dispositius de bloc i targetes de xarxa. Les capacitats de domini com l'enumeració de volums, la vigilància de muntatges, la memòria compartida, l'aïllament de tasques, la consola i els senyals s'integren mitjançant ganxos de domini connectables, sense necessitat de forçar tots els dispositius en una sola interfície.

El motor depèn només de `core` i `alloc`, i es pot compilar directament amb `target_os = "none"`. El procés d'enviament continua sent gestionat pel fil de bucle: en temps d'execució recull els descriptors de la cua d'enviament i programa el dispositiu; quan el dispositiu finalitza, reomple `BareDoneItem` a l'anell de finalització de la ganxa; la ganxa només executa operacions costat d'interrupció sense assignacions ni petxes bloquejants. Les ganxes de domini s'executen de manera síncrona al nucli propietari i poden retenir breument una petxa de placa, però no han de bloquejar ni entrar en repòs.

## Característiques principals

- Dos anells d'enviament i dos anells de finalització: les sol·licituds de dispositius de bloc i de xarxa s'encuaen per separat; el codi de placa recull els descriptors de la cua i el costat d'interrupció reomple les finalitzacions segons la clau de ranura.
- Crecement sota demanda de la taula de ranures: en arrencar el motor no es reserven ranures; la capacitat creix per pàgines en la primera escriptura fins al límit de `sq_cap`, i l'adreça de la ranura es manté estable durant tot el cicle de vida del descriptor.
- Prevenció de reutilització mitjançant codi de generació: en alliberar una ranura, el codi de generació s'incrementa; les finalitzacions tardanes després de cancel·lar una tasca, que no coincideixen amb el codi, es compten com a finalitzacions obsoletes i no afecten les ranures reutilitzades.
- Despertar sense pèrdues: el codi de despertar i el comptador de complecions s'empaqueten en un `AtomicU64`, i amb un únic CAS es reclama la notificació i s'avança la generació; abans de dormir es valida dins de la mateixa secció crítica, les esperes curtes fan servir `sevl`/`wfe` i les esperes llargues fan servir `wfi` més una interrupció entre nuclis.
- Característiques ortogonals: `fs`, `net`, `watch`, `shm`, `proc`, `tty` i `signal` són independents entre si; per defecte totes estan desactivades i es poden combinar lliurement per compilar per a `aarch64-unknown-none` i `x86_64-unknown-none`.
- Ganxos de domini endollables: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook` i `BareSignalHook` es munten mitjançant `BareDriver::set_*_hook`; si falta un ganxo, la capacitat corresponent retorna `Unsupported` i `cap()` també desactivarà aquesta capacitat com a conseqüència.
- Validació de propietat dels tirants: els tirants d'observació de muntatge i d'observació de senyals porten un identificador de propietari; si se'ls passa a un altre motor, es retorna `InvalidInput` per evitar operacions errònies sobre ranures no relacionades.
- Sense dependència de la biblioteca estàndard: els errors interns del controlador implementen manualment `Display` i es converteixen a `hio_trait::IoError`, preservant el codi d'estat brut del dispositiu; els ganxos de domini tornen directament un `IoResult` i les interfícies públiques no exposeixen l'enumeració d'errors interna.

## Portes de característiques

| Nom de la característica | S'habilita amb | Capacitats afegides |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Buit per defecte | Cap | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` i `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Cap | `ShmDriver`, `BareShmRegion`, `BareShmHook` i constants d'alineació |
| `proc` | Cap | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` només s'introdueix en les slices que necessiten taules de slots reciclables; `shm` i `proc` es basen completament en hooks de domini i no arrosseguen aquesta dependència.

## Estructura de fitxers

| Fitxer                   | Contingut                                                          |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Exportació de mòduls i interfície pública.                          |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` i la portàvel `BareNullHook`.       |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, cua de descriptors i taula de slots que creix sota demanda. |
| `src/future.rs`          | Tasques operatives en espera de finalització: estat, resultat de longitud fixa, búfer de lectura i búfer d'escriptura. |
| `src/error.rs`           | Classificació d'errors interns i decodificació de l'estat de finalització. |
| `src/event_queue.rs`     | Cua d'esdeveniments compartida per a muntatges, directoris i consola. |
| `src/op.rs`              | Cods d'operació del descriptor, bits d'opció i bits de marcador de finalització. |
| `src/fs.rs`              | Implementació de `FsDriver` i `BareFile`.                           |
| `src/fs_bulk.rs`         | Implementació de `FsBulkDirDriver`: directoris massius i informació de volums. |
| `src/net.rs`             | Implementació de `NetDriver`, `BareSock`, `BareUnboundSock` i `BareBufPool`. |
| `src/watch.rs`           | Implementació de `WatchDriver`, `BareDirWatch` i cua d'esdeveniments de directori. |
| `src/mount.rs`           | Implementació de `MountWatchDriver`, `BareMountWatch` i cua d'esdeveniments d'insertció/eliminació en calent. |
| `src/shm.rs`             | Implementació de `ShmDriver` i `BareShmRegion`.                     |
| `src/proc.rs`            | Implementació de `ProcSpawnDriver` i consulta de l'estat de finalització. |
| `src/tty.rs`             | Implementació de `TtyDriver`, `BareRawGuard` i cua d'esdeveniments de consola. |
| `src/signal.rs`          | Implementació de `SignalDriver`, `BareSignal` i lliurament mitjançant mapa de bits d'interrupció. |
| `tests/bare_sim.rs`      | Simulació determinista: injecció de finalitzacions, interrupcions inter-nucli, caducitat i cancel·lació. |
| `tests/bare_ext_sim.rs`  | Simulació de ganxes de domini: enumeració de volums, muntatges, pàgines compartides, tasques, consola i senyals. |

## Ús i interfície

El codi de placa primer implementa la ganxa i després entrega el motor al fil de bucle:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Estructura de la ganxa de placa: cada mètode llegeix o controla el hardware corresponent.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Llegeix el temporitzador de la placa
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Dispara sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Revalida el codi de despertar i després executa wfi o hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Dispara una interrupció inter-nucli
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Mou les finalitzacions de bloc pendents a out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Mou les finalitzacions de xarxa pendents a out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // El fil de bucle primer buida els descriptors en espera, els utilitza per programar el dispositiu i després espera finalitzacions o un despertar inter-nucli.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programa el dispositiu de bloc amb item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` accepta un `Arc<dyn BarePlatHook>`; el codi de placa pot mantenir el tirant de la mateixa ganxa per a la injecció d'interrupcions, mentre que el fil de bucle continua tenint un `Rc<BareDriver>`.

### Motor

- `new` / `new_on`: crea el motor i el tirant de despertar segons `DriverCfg`; el processador lògic per defecte és zero.
- `with_shared_hook`: crea el motor amb una ganxa compartida, de manera que el costat de placa pugui conservar una entrada per a la injecció d'interrupcions.
- `now_ns`: llegeix el rellotge monotònic de la placa i alhora satisfà `Clock`.
- `flush_submit`: mou els descriptors en espera a la cua d'enviament accessible; quan `submit_all` és fals, es mouen com a màxim 32 per vegada.
- `drain_blk_submit_li` / `drain_net_submit_li`: extreu els descriptors segons la categoria de dispositiu i retorna el nombre de descriptors escrits.
- `submit_wait`: primer envia i després buida els dos anells de finalització; si no hi ha finalitzacions, entra en espera curta o `wfi` segons la caducitat; si es desperta per una interrupció inter-nucli, retorna zero.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: recomptes de slots en vol, complecions obsoletes, orfes alliberats per complecions després d'una cancel·lació, descriptors emmagatzemats temporalment i descriptors pendents de recollir.
- `local_wake`: retorna un `BareWake` que apunta al bucle actual.
- `BareQueue` distingeix les cues de tramesa de dispositius de blocs i de xarxa; `slot_leak_cnt` informa dels slots que encara no s'han retornat en destruir-se el controlador, perquè les proves a nivell de placa puguin verificar fuites.

### Plataforma i topologia

- `BarePlatform<H>` implementa `Platform`: `probe_topo` retorna un `BareTopo` de nucli únic i `new_driver` construeix la ganxa amb `H::default()`; les plaques que necessiten paràmetres en temps d'execució utilitzen directament `BareDriver::new_on`.
- `BareTopo::new` (i `Default`) construeix una topologia de rendiment homogènia d'un sol nucli; `with_cpu_li` accepta la taula de processadors pròpia de la placa; `pin_current` registra el nucli actual i `pin_verify` en comprova el registre.
- `BareWake` implementa `RemoteWake`: `wake` incrementa el codi de despertar i dispara una interrupció inter-nucli; `wake_from_core`, quan el nucli d'origen és el nucli propietari, utilitza `sev`.

### Sistema de fitxers

Activant `fs`, s'implementa `FsDriver` amb el tipus de tirant `BareFile` i `Cap::direct_io` és cert.

- L'obertura, la lectura, l'escriptura, la sincronització, l'ajust de longitud, la preassignació, el suggeriment d'accés i el tancament transiteixen per la cua d'enviament de blocs; els búfers i les rutes es mantenen a la tasca fins a la finalització.
- `file_stat` i `fs_stat` copien el `FileStat` que el dispositiu ha escrit des del búfer de resultat de la ranura; el búfer de resultat té una mida fixa de 128 bytes.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` i `fs_sync_dir` només reomplen l'estat.
- `fs_read_dir` retorna `Unsupported`: els registres de directori porten noms de fitxer de longitud variable i la interfície ABI de descriptors de longitud fixa no pot expressar-los; la placa necessita un format de registre propi.

### Xarxa

Activant `net`, s'implementa `NetDriver`.

- `sock_open` assigna un número de sòcol i lliura un descriptor de control a la cua d'enviament de xarxa; els bits d'opció es troben al mòdul `op`; `sock_adopt` converteix un tirant no lligat en un `BareSock` propietari del bucle.
- `buf_pool_new` retorna un `BareBufPool` i registra el nombre de fragments i el nombre de bytes per fragment; es rebutja si el nombre de fragments o els bytes per fragment són zero. `ManagedBuf` és `Vec<u8>`.
- `sock_close` transita per l'anell de finalització de xarxa; un cop finalitzat, es lliura el tirant.

### Observació

Activant `watch`, s'implementa `WatchDriver`.

- `dir_watch_open` desa la ruta i els bits de filtratge i rebutja un filtratge buit; quan la placa detecta un canvi de directori en el fil de bucle, crida `inject_dir_event`; el motor captura l'esdeveniment i desperta la tasca corresponent.
- En desestructurar el tirant d'observació, es neteja els propis esdeveniments i expectants; fins i tot sense cridar explícitament `dir_watch_close`, no queden residus.
- `dir_watch_next` recull tots els esdeveniments d'aquesta observació en una sola crida; en cancel·lar la tasca només es netegen els expectants, sense deixar esdeveniments pendents.
- `dir_watch_close` és idempotent; els esdeveniments generats després del tancament es descarten i les esperes posteriors retornen `Closed`.
- `proc_wait_exit` i `raw_fd_wait` passen per l'anell de complecions de xarxa i descodifiquen, respectivament, l'estat de sortida i l'indicador de disponibilitat; el handle de supervisió de descriptors raw és `BareRawHandle`. Si `proc` està habilitat i s'hi ha instal·lat un hook, `proc_wait_exit` pregunta primer a `BareProcHook::wait_exit`; si el hook retorna `Unsupported`, es retrocedeix a l'anell de complecions.

### Ganxes de domini

Els hooks de domini es desen dins del controlador com a `&'static dyn` i es munten amb `set_*_hook`. Els hooks no muntats fan que la crida corresponent retorni `Unsupported`, i `IoDriver::cap()` esborra el bit corresponent; la constant `CAP` continua reflectint les característiques de compilació. `BareNullHook` és la implementació completament buida dels hooks de plataforma, per a proves i per a l'arrencada de plaques que encara no tenen maquinari connectat.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` i `volume_info` donen suport a `FsBulkDirDriver`; `mount_list` proporciona una instantània inicial per a l'observació de muntatge. Els registres de directori es generen directament per la capa de volum només lectura de la placa, sense passar pels descriptors de bloc.
- `MountWatchDriver` (`watch`): la primera vegada que s'obre `mount_watch_open`, s'embriga una instantània mitjançant la ganxa; la placa notifica insercions/eliminacions en calent amb `inject_mount_event` i el motor actualitza la instantània i desperta les tasques en espera. Quan una observació acumula més de 8 esdeveniments, es redueixen a una sola `Overflow` i el crident ha de rellegir `mount_list`. El tirant porta un identificador de propietari i, si es passa a un altre motor, es retorna `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` retorna l'adreça base de mapatge directe i el handle físic des d'un pool de pàgines físiques reservades; el controlador valida l'alineació i la longitud, i `BareShmRegion` retorna la quota mitjançant `shm_free` en destruir-se. L'alineació per defecte és de 4 KiB (`BARE_SHM_ALIGN`) i `shm_create_aligned` admet fins a 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` pren el control d'una regió ja transferida mitjançant `shm_adopt`; per defecte retorna `Unsupported`.
- `BareProcHook` (`proc`): `spawn` retorna el pid i els tirants de conducte per als fluxos estàndard, `signal` lliura un `ProcSignal` i `wait_exit` informa de l'`ProcExitStatus`; `proc_wait_status` exposa la consulta de l'estat de finalització.
- `BareConsoleHook` (`tty`): `info` retorna `TtyInfo`; `set_raw` retorna l'estat raw anterior al canvi; `BareRawGuard` restaura exactament aquest estat en destruir-se i es pot niar de manera segura. La placa fa servir `inject_tty_event` per informar de pulsacions de tecles, tecles d'avortament o canvis de mida de la finestra, i `tty_next_event` desperta les tasques en espera; el límit per esdeveniment és `BARE_TTY_EVENT_MAX` i els tipus d'esdeveniment són `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): el gestor d'interrupció només posa a un el mapa de bits atòmic i `take_pending` el buida al nucli del bucle; el motor captura cada senyal a l'observació que el sol·licita i desperta la tasca, fusionant senyals duplicats. `inject_signal`/`inject_signal_set` permeten al fil de bucle lliurar senyals directament. Els tirants d'observació també validen el propietari i un tirant extern retorna `InvalidInput`.

## ABI del descriptor

`BareSubmitItem` és un descriptor de 12 camps amb `#[repr(C)]` (incloent-hi el camp explícit de reompliment `_pad`); un `slot_key` a zero indica només control, sense recollida de finalització. El mòdul `op` defineix codis d'operació estables:

- Operacions de fitxer de l'1 al 16, operacions de xarxa 32 i 33, operacions d'observació 48 i 49.
- `flag` porta opcions d'obertura, nivell de sincronització, suggeriment d'accés o direcció de disponibilitat; `handle` és el tirant d'un fitxer, sòcol, observació o procés; `off` i `arg0`, `arg1` porten desplaçaments i escalars addicionals; `addr` i `len` descriuen la entrada i `out_addr` i `out_len` descriuen la sortida de longitud fixa.

`BareDoneItem` és un registre de 16 bytes amb `#[repr(C)]`: `slot_key` apunta de retorn a la ranura, `res` és el nombre de bytes, un tirant o un estat negatiu, i `flag` és un marcador de disponibilitat o finalització. Els estats negatius es mapegen a `IoError` i es conserva el codi original.

